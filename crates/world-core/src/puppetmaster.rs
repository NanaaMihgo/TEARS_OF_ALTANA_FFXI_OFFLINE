//! Authored pre-June2010 automaton policy. Historical identities are retained;
//! capacities, combat coefficients, AI cadence and burden math are authored.
//! PUP1 never grants assembly ownership or repairs resources during decoding.
use crate::{
    jobs::{Career, Job},
    pets,
};

pub const RECORD_SIZE: usize = 1024;
pub const SOURCE: &str = include_str!("../content/campaign/puppetmaster.txt");
pub const MANEUVER_DURATION: u16 = 3600;
pub const OVERDRIVE_DURATION: u16 = 3600;
pub const MAX_TIMER: u32 = 432000;
pub const FIRST_PROFILE: u16 = 38;
pub fn identity() -> u64 {
    let mut bytes = SOURCE.as_bytes().to_vec();
    for head in Head::ALL {
        for frame in Frame::ALL {
            bytes.extend(capacities(head, frame));
            for level in [1, 75] {
                for cap in skill_caps(head, frame, level) {
                    bytes.extend(cap.to_le_bytes());
                }
            }
        }
    }
    for attachment in ATTACHMENTS {
        bytes.extend(attachment.id.to_le_bytes());
        bytes.extend([
            attachment.element,
            attachment.capacity,
            attachment.frame.map_or(255, |f| f as u8),
            u8::from(attachment.proven),
        ]);
    }
    for action in Action::ALL {
        bytes.extend((*action as u16).to_le_bytes());
        bytes.extend(action.mp().to_le_bytes());
        bytes.extend(action.windup().to_le_bytes());
    }
    crate::area::fingerprint(&bytes)
}
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.starts_with("FFXI_PUPPETMASTER 1\n")
        || ATTACHMENTS.len() != 54
        || ATTACHMENTS.iter().filter(|a| a.proven).count() != 13
    {
        return Err("Unknown Puppetmaster authored policy".into());
    }
    Ok(())
}

macro_rules! named_enum {
    ($name:ident, $offset:expr, [$first:ident => $first_label:literal $(,$variant:ident => $label:literal)* $(,)?]) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u8)]
        pub enum $name { $first = $offset, $($variant),* }
        impl $name {
            pub const ALL: [Self; 1 + [$(stringify!($variant)),*].len()] = [Self::$first,$(Self::$variant),*];
            pub fn decode(n:u8)->Result<Self,String> { Self::ALL.get(usize::from(n.checked_sub($offset).ok_or("Invalid automaton enum")?)).copied().ok_or_else(||"Unknown automaton enum".into()) }
            pub fn label(self)->&'static str { match self {Self::$first=>$first_label, $(Self::$variant => $label),* } }
        }
    }
}
named_enum!(Head,0,[Harlequin=>"Harlequin",Valoredge=>"Valoredge",Sharpshot=>"Sharpshot",Stormwaker=>"Stormwaker",Soulsoother=>"Soulsoother",Spiritreaver=>"Spiritreaver"]);
named_enum!(Frame,0,[Harlequin=>"Harlequin",Valoredge=>"Valoredge",Sharpshot=>"Sharpshot",Stormwaker=>"Stormwaker"]);
named_enum!(Ability,1,[Activate=>"Activate",Deactivate=>"Deactivate",Deploy=>"Deploy",Retrieve=>"Retrieve",Repair=>"Repair",Overdrive=>"Overdrive",FireManeuver=>"Fire Maneuver",IceManeuver=>"Ice Maneuver",WindManeuver=>"Wind Maneuver",EarthManeuver=>"Earth Maneuver",ThunderManeuver=>"Thunder Maneuver",WaterManeuver=>"Water Maneuver",LightManeuver=>"Light Maneuver",DarkManeuver=>"Dark Maneuver",RoleReversal=>"Role Reversal",Ventriloquy=>"Ventriloquy"]);
impl Ability {
    pub fn code(self) -> u8 {
        self as u8
    }
    pub fn level(self) -> u8 {
        match self {
            Self::Retrieve => 10,
            Self::Repair => 15,
            Self::RoleReversal | Self::Ventriloquy => 75,
            _ => 1,
        }
    }
    pub fn element(self) -> Option<usize> {
        let n = self as usize;
        (7..15).contains(&n).then(|| n - 7)
    }
    pub fn main_only(self) -> bool {
        matches!(
            self,
            Self::Overdrive | Self::RoleReversal | Self::Ventriloquy
        )
    }
    pub fn recast(self, m: Merits) -> u32 {
        match self {
            Self::Activate => (1200 - 40 * u32::from(m.activate)) * 60,
            Self::Deactivate => 60 * 60,
            Self::Deploy | Self::Retrieve => 10 * 60,
            Self::Repair => (180 - 3 * u32::from(m.repair)) * 60,
            Self::Overdrive => MAX_TIMER,
            Self::RoleReversal => (300 - 30 * u32::from(m.role_reversal.saturating_sub(1))) * 60,
            Self::Ventriloquy => (60 - 5 * u32::from(m.ventriloquy.saturating_sub(1))) * 60,
            _ => 10 * 60,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Merits {
    pub melee_skill: u8,
    pub ranged_skill: u8,
    pub magic_skill: u8,
    pub activate: u8,
    pub repair: u8,
    pub role_reversal: u8,
    pub ventriloquy: u8,
    pub fine_tuning: u8,
    pub optimization: u8,
}
impl Merits {
    pub fn valid(self) -> bool {
        [
            self.melee_skill,
            self.ranged_skill,
            self.magic_skill,
            self.activate,
            self.repair,
            self.role_reversal,
            self.ventriloquy,
            self.fine_tuning,
            self.optimization,
        ]
        .into_iter()
        .all(|n| n <= 5)
    }
}
pub fn effective_level(c: Career) -> u8 {
    if c.main() == Some(Job::Puppetmaster) {
        crate::melee_skills::career_level(c)
    } else {
        crate::job_content::rules_for(c)
            .ok()
            .and_then(|r| c.support_level_for_selected(r).ok())
            .flatten()
            .filter(|(j, _)| *j == Job::Puppetmaster)
            .map_or(0, |(_, l)| l)
    }
}
impl Head {
    pub fn bit(self) -> u8 {
        1 << self as u8
    }
}
impl Frame {
    pub fn bit(self) -> u8 {
        1 << self as u8
    }
}
pub fn profile(head: Head, frame: Frame) -> u16 {
    FIRST_PROFILE + frame as u16 * 6 + head as u16
}
pub fn assembly_from_profile(id: u16) -> Option<(Head, Frame)> {
    let n = id.checked_sub(FIRST_PROFILE)?;
    (n < 24).then(|| {
        (
            Head::decode((n % 6) as u8).unwrap(),
            Frame::decode((n / 6) as u8).unwrap(),
        )
    })
}
pub fn profile_definition(id: u16) -> Result<pets::Definition, String> {
    let (h, f) = assembly_from_profile(id).ok_or("Unknown PUP profile")?;
    let row = format!(
        "PUP-envelope1:{id}:{}:{}:hp300+30:mp200+15:damage10:cycle240:authored",
        h as u8, f as u8
    );
    Ok(pets::Definition {
        reference: pets::ProfileReference {
            id,
            revision: 1,
            fingerprint: crate::area::fingerprint(row.as_bytes()),
        },
        label: f.label(),
        kind: pets::Kind::Automaton,
        hp: 300,
        hp_growth: 30,
        mp: 200,
        mp_growth: 15,
        damage: 10,
        cycle: 240,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attachment {
    pub id: u16,
    pub label: &'static str,
    pub element: u8,
    pub capacity: u8,
    pub frame: Option<Frame>,
    pub proven: bool,
}
macro_rules! attachment {
    ($id:literal,$label:literal,$el:literal,$cap:literal,$frame:expr,$proven:expr) => {
        Attachment {
            id: $id,
            label: $label,
            element: $el,
            capacity: $cap,
            frame: $frame,
            proven: $proven,
        }
    };
}
pub const ATTACHMENTS: [Attachment; 54] = [
    attachment!(2238, "Strobe", 0, 1, None, true),
    attachment!(2239, "Tension Spring", 0, 1, None, false),
    attachment!(2240, "Inhibitor", 0, 1, None, false),
    attachment!(2241, "Tension Spring II", 0, 2, None, false),
    attachment!(2242, "Mana Booster", 1, 1, None, false),
    attachment!(2243, "Loudspeaker", 1, 1, None, false),
    attachment!(2244, "Scanner", 1, 1, None, false),
    attachment!(2245, "Loudspeaker II", 1, 2, None, false),
    attachment!(2246, "Accelerator", 2, 1, None, false),
    attachment!(2247, "Scope", 2, 1, Some(Frame::Sharpshot), false),
    attachment!(2248, "Pattern Reader", 2, 1, None, false),
    attachment!(2249, "Accelerator II", 2, 2, None, false),
    attachment!(2250, "Shock Absorber", 3, 1, None, false),
    attachment!(2251, "Armor Plate", 3, 1, None, true),
    attachment!(2252, "Analyzer", 3, 1, None, false),
    attachment!(2253, "Armor Plate II", 3, 2, None, true),
    attachment!(2254, "Stabilizer", 4, 1, None, false),
    attachment!(2255, "Volt Gun", 4, 1, None, false),
    attachment!(2256, "Heat Seeker", 4, 1, None, false),
    attachment!(2257, "Stabilizer II", 4, 2, None, false),
    attachment!(2258, "Mana Jammer", 5, 1, None, false),
    attachment!(2259, "Heatsink", 5, 1, None, false),
    attachment!(2260, "Stealth Screen", 5, 1, None, true),
    attachment!(2261, "Mana Jammer II", 5, 2, None, false),
    attachment!(2262, "Auto-Repair Kit", 6, 1, None, true),
    attachment!(2263, "Flashbulb", 6, 1, None, false),
    attachment!(2264, "Damage Gauge", 6, 1, None, false),
    attachment!(2265, "Auto-Repair Kit II", 6, 2, None, true),
    attachment!(2266, "Mana Tank", 7, 1, None, true),
    attachment!(2267, "Mana Converter", 7, 1, None, false),
    attachment!(2268, "Mana Conserver", 7, 1, None, false),
    attachment!(2269, "Mana Tank II", 7, 2, None, true),
    attachment!(2322, "Attuner", 0, 2, None, true),
    attachment!(2323, "Tactical Processor", 1, 2, None, false),
    attachment!(2324, "Drum Magazine", 2, 2, Some(Frame::Sharpshot), false),
    attachment!(2325, "Equalizer", 3, 2, None, false),
    attachment!(2326, "Target Marker", 4, 2, None, true),
    attachment!(2327, "Mana Channeler", 5, 2, None, false),
    attachment!(2328, "Eraser", 6, 2, None, false),
    attachment!(2329, "Smoke Screen", 7, 2, None, false),
    attachment!(2347, "Reactive Shield", 0, 2, None, false),
    attachment!(2348, "Tranquilizer", 1, 2, None, false),
    attachment!(2349, "Turbo Charger", 2, 2, None, false),
    attachment!(2350, "Schurzen", 3, 2, None, false),
    attachment!(2351, "Dynamo", 4, 2, None, false),
    attachment!(2352, "Condenser", 5, 2, None, false),
    attachment!(2353, "Optic Fiber", 6, 2, None, true),
    attachment!(2354, "Economizer", 7, 2, None, false),
    attachment!(2409, "Flame Holder", 0, 2, None, true),
    attachment!(2410, "Ice Maker", 1, 2, None, true),
    attachment!(2411, "Replicator", 2, 2, None, false),
    attachment!(2412, "Hammermill", 3, 2, Some(Frame::Valoredge), false),
    attachment!(2413, "Coiler", 4, 2, None, false),
    attachment!(2414, "Steam Jacket", 5, 2, None, false),
];
pub fn attachments() -> &'static [Attachment] {
    &ATTACHMENTS
}
pub fn attachment_index(id: u16) -> Option<usize> {
    ATTACHMENTS.iter().position(|a| a.id == id)
}
pub fn attachment(id: u16) -> Option<&'static Attachment> {
    attachment_index(id).map(|i| &ATTACHMENTS[i])
}
pub fn capacities(head: Head, frame: Frame) -> [u8; 8] {
    // Authored post-2006 matrices; these are not reconstructed retail tables.
    let mut c = [
        [3; 8],
        [5, 2, 3, 5, 4, 3, 3, 2],
        [4, 2, 5, 3, 5, 2, 3, 2],
        [2, 5, 3, 2, 3, 4, 4, 5],
    ][frame as usize];
    let bonus = [
        [1; 8],
        [2, 0, 0, 2, 1, 0, 0, 0],
        [1, 0, 2, 0, 2, 0, 0, 0],
        [0, 2, 0, 0, 0, 1, 1, 2],
        [0, 1, 0, 0, 0, 2, 3, 1],
        [0, 3, 0, 0, 1, 0, 0, 3],
    ][head as usize];
    for i in 0..8 {
        c[i] += bonus[i];
    }
    c
}
pub fn skill_caps(head: Head, frame: Frame, level: u8) -> [u16; 3] {
    let l = u16::from(level.min(crate::post75::MAX_LEVEL));
    let mut c = match frame {
        Frame::Harlequin => [3 * l, 2 * l, 2 * l],
        Frame::Valoredge => [4 * l, l, 0],
        Frame::Sharpshot => [3 * l, 4 * l, 0],
        Frame::Stormwaker => [2 * l, l, 4 * l],
    };
    if head == Head::Valoredge {
        c[0] += l / 3;
    }
    if head == Head::Sharpshot {
        c[1] += l / 3;
    }
    if matches!(
        head,
        Head::Stormwaker | Head::Soulsoother | Head::Spiritreaver
    ) && c[2] > 0
    {
        c[2] += l / 3;
    }
    c
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Maneuver {
    pub element: u8,
    pub remaining: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Repair {
    pub remaining: u16,
    pub phase: u16,
    pub power: u16,
    pub oil: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum Action {
    Melee = 400,
    Ranged = 401,
    Slapstick = 402,
    Knockout = 403,
    MagicMortar = 404,
    ChimeraRipper = 405,
    StringClipper = 406,
    CannibalBlade = 407,
    Arcuballista = 408,
    Daze = 409,
    ArmorPiercer = 410,
    Cure = 420,
    CureII = 421,
    CureIII = 422,
    CureIV = 423,
    CureV = 424,
    PoisonCleanse = 425,
    BlindCleanse = 426,
    ParalyzeCleanse = 427,
    Protect = 428,
    Shell = 429,
    Haste = 430,
    Slow = 431,
    Paralyze = 432,
    Blind = 433,
    Silence = 434,
    Fire = 435,
    Blizzard = 436,
    Aero = 437,
    Stone = 438,
    Thunder = 439,
    Water = 440,
    Drain = 441,
    Aspir = 442,
    Strobe = 460,
    Flash = 461,
    Shield = 462,
    Erase = 463,
    Converter = 464,
    Economizer = 465,
}
impl Action {
    pub const ALL: &'static [Self] = &[
        Self::Melee,
        Self::Ranged,
        Self::Slapstick,
        Self::Knockout,
        Self::MagicMortar,
        Self::ChimeraRipper,
        Self::StringClipper,
        Self::CannibalBlade,
        Self::Arcuballista,
        Self::Daze,
        Self::ArmorPiercer,
        Self::Cure,
        Self::CureII,
        Self::CureIII,
        Self::CureIV,
        Self::CureV,
        Self::PoisonCleanse,
        Self::BlindCleanse,
        Self::ParalyzeCleanse,
        Self::Protect,
        Self::Shell,
        Self::Haste,
        Self::Slow,
        Self::Paralyze,
        Self::Blind,
        Self::Silence,
        Self::Fire,
        Self::Blizzard,
        Self::Aero,
        Self::Stone,
        Self::Thunder,
        Self::Water,
        Self::Drain,
        Self::Aspir,
        Self::Strobe,
        Self::Flash,
        Self::Shield,
        Self::Erase,
        Self::Converter,
        Self::Economizer,
    ];
    pub fn decode(n: u16) -> Option<Self> {
        Self::ALL.iter().copied().find(|a| *a as u16 == n)
    }
    pub fn spell(self) -> bool {
        (420..=442).contains(&(self as u16))
    }
    pub fn weapon_skill(self) -> bool {
        (402..=410).contains(&(self as u16))
    }
    pub fn ranged(self) -> bool {
        matches!(
            self,
            Self::Ranged | Self::Arcuballista | Self::Daze | Self::ArmorPiercer
        )
    }
    pub fn mp(self) -> u16 {
        match self {
            Self::Cure => 8,
            Self::CureII => 24,
            Self::CureIII => 46,
            Self::CureIV => 88,
            Self::CureV => 135,
            Self::Protect | Self::Shell => 15,
            Self::Haste => 40,
            Self::Drain | Self::Aspir => 20,
            a if a.spell() => 12,
            _ => 0,
        }
    }
    pub fn friendly(self) -> bool {
        (420..=430).contains(&(self as u16))
            || matches!(
                self,
                Self::Shield | Self::Erase | Self::Converter | Self::Economizer
            )
    }
    pub fn range(self) -> f32 {
        if self.spell() || self.ranged() || matches!(self, Self::Strobe | Self::Flash) {
            20.
        } else {
            2.5
        }
    }
    pub fn windup(self) -> u16 {
        if self.spell() {
            120
        } else if self.ranged() {
            60
        } else {
            15
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub action: Action,
    pub target: pets::Target,
    pub generation: u32,
    pub scene: u64,
    pub population: u64,
    pub assembly: u64,
    pub mp: u16,
    pub tp: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Actor {
    pub generation: u32,
    pub maneuvers: [Maneuver; 3],
    pub burdens: [u16; 8],
    pub decay: u16,
    pub overload: u16,
    pub overdrive: u16,
    pub repair: Repair,
    pub spell_clock: u16,
    pub ranged_clock: u16,
    pub attachment_clock: u16,
    pub pulse: u16,
    pub pending: Option<Receipt>,
}
impl Actor {
    pub fn stacks(self, e: usize) -> u16 {
        self.maneuvers
            .into_iter()
            .filter(|m| m.remaining > 0 && usize::from(m.element) == e)
            .count() as u16
    }
    pub fn bind(&mut self, generation: u32) {
        if self.generation != generation {
            *self = Self {
                generation,
                ..Self::default()
            };
            self.burdens = [45; 8];
        }
    }
    pub fn maneuver(&mut self, element: usize, heatsink: bool) -> bool {
        if element >= 8 || self.generation == 0 || self.overload > 0 {
            return false;
        }
        let gain = if heatsink { 15 } else { 25 };
        self.burdens[element] = self.burdens[element].saturating_add(gain).min(1000);
        if self.overdrive == 0 && self.burdens[element] > 100 {
            self.overload = (self.burdens[element] - 100)
                .saturating_mul(60)
                .clamp(600, 7200);
            return true;
        }
        self.maneuvers.rotate_left(1);
        self.maneuvers[2] = Maneuver {
            element: element as u8,
            remaining: MANEUVER_DURATION,
        };
        true
    }
    pub fn tick(&mut self) -> u16 {
        for m in &mut self.maneuvers {
            m.remaining = m.remaining.saturating_sub(1);
            if m.remaining == 0 {
                *m = Maneuver::default();
            }
        }
        for t in [
            &mut self.overload,
            &mut self.overdrive,
            &mut self.spell_clock,
            &mut self.ranged_clock,
            &mut self.attachment_clock,
        ] {
            *t = t.saturating_sub(1);
        }
        if self.generation == 0 {
            return 0;
        }
        self.decay += 1;
        if self.decay >= 60 {
            self.decay = 0;
            for b in &mut self.burdens {
                *b = b.saturating_sub(1);
            }
        }
        let mut heal = 0;
        if self.repair.remaining > 0 {
            self.repair.remaining -= 1;
            self.repair.phase = self.repair.phase.saturating_sub(1);
            if self.repair.phase == 0 {
                heal = self.repair.power;
                self.repair.phase = 180;
            }
            if self.repair.remaining == 0 {
                self.repair = Repair::default();
            }
        }
        self.pulse += 1;
        if self.pulse >= 180 {
            self.pulse = 0;
        }
        heal
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    head: Head,
    frame: Frame,
    attachments: [u16; 12],
    skills: [u16; 3],
    recasts: [u32; 16],
    pub player: Actor,
    pub hostile: Actor,
}
impl Default for State {
    fn default() -> Self {
        Self {
            head: Head::Harlequin,
            frame: Frame::Harlequin,
            attachments: [0; 12],
            skills: [0; 3],
            recasts: [0; 16],
            player: Actor::default(),
            hostile: Actor::default(),
        }
    }
}
impl State {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn head(self) -> Head {
        self.head
    }
    pub fn frame(self) -> Frame {
        self.frame
    }
    pub fn equipped(self) -> [u16; 12] {
        self.attachments
    }
    pub fn skills(self) -> [u16; 3] {
        self.skills
    }
    pub fn recast(self, a: Ability) -> u32 {
        self.recasts[a as usize - 1]
    }
    pub fn pay(&mut self, a: Ability, m: Merits) -> bool {
        if a.element().is_some() {
            if self.recasts[6..14].iter().any(|n| *n > 0) {
                return false;
            }
            self.recasts[6..14].fill(a.recast(m));
        } else {
            if self.recast(a) > 0 {
                return false;
            }
            self.recasts[a as usize - 1] = a.recast(m);
        }
        true
    }
    pub fn reset_activate(&mut self) {
        self.recasts[Ability::Activate as usize - 1] = 0;
    }
    pub fn attachment(self, id: u16) -> bool {
        self.attachments.contains(&id)
    }
    pub fn configure(
        &mut self,
        head: Head,
        frame: Frame,
        owned_heads: u8,
        owned_frames: u8,
        active: bool,
    ) -> Result<bool, String> {
        if active || owned_heads & head.bit() == 0 || owned_frames & frame.bit() == 0 {
            return Ok(false);
        }
        let mut n = *self;
        n.head = head;
        n.frame = frame;
        n.validate()?;
        let changed = n != *self;
        *self = n;
        Ok(changed)
    }
    pub fn equip_attachment(
        &mut self,
        slot: u8,
        id: u16,
        owned: u64,
        active: bool,
    ) -> Result<bool, String> {
        if active || slot >= 12 {
            return Ok(false);
        }
        if id != 0 && attachment_index(id).is_none_or(|i| owned & (1u64 << i) == 0) {
            return Ok(false);
        }
        let mut n = *self;
        n.attachments[usize::from(slot)] = id;
        n.validate()?;
        let changed = n != *self;
        *self = n;
        Ok(changed)
    }
    pub fn assembly(self) -> u64 {
        let mut b = vec![self.head as u8, self.frame as u8];
        for a in self.attachments {
            b.extend(a.to_le_bytes());
        }
        crate::area::fingerprint(&b)
    }
    pub fn skill(self, index: usize, level: u8, m: Merits) -> u16 {
        let bonus = [m.melee_skill, m.ranged_skill, m.magic_skill];
        self.skills[index].min(skill_caps(self.head, self.frame, level)[index])
            + u16::from(bonus[index]) * 2
    }
    pub fn award_skill(&mut self, index: usize, level: u8) -> bool {
        let cap = skill_caps(self.head, self.frame, level)[index];
        if self.skills[index] >= cap {
            return false;
        }
        self.skills[index] += 1;
        true
    }
    pub fn tick(&mut self) -> (u16, u16) {
        for t in &mut self.recasts {
            *t = t.saturating_sub(1);
        }
        (self.player.tick(), self.hostile.tick())
    }
    pub fn arrive(&mut self) {
        self.player.pending = None;
        self.hostile = Actor::default();
    }
    /// The abilities' waits of today (`crate::ability_wait::today`).
    pub(crate) fn today(&mut self) {
        for a in [Ability::Repair, Ability::RoleReversal] {
            crate::ability_wait::today(
                &mut self.recasts[a as usize - 1],
                a.label(),
                a.recast(Merits::default()),
                0,
            );
        }
    }
    /// The special ability's shorter wait (`crate::ability_wait::rest`).
    pub(crate) fn rest_special(&mut self, less: u32) {
        crate::ability_wait::rest(
            &mut self.recasts[Ability::Overdrive as usize - 1],
            MAX_TIMER,
            less,
        );
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        for (i, n) in self.recasts.iter_mut().enumerate() {
            if i != Ability::Overdrive as usize - 1 {
                crate::ability_wait::cut(n, extra);
            }
        }
    }
    pub fn effective_caps(self, level: u8) -> pets::Caps {
        let l = u16::from(level.clamp(1, crate::post75::MAX_LEVEL));
        let (hp, mp) = match self.frame {
            Frame::Harlequin => (100 + 11 * l, 45 + 5 * l),
            Frame::Valoredge => (140 + 16 * l, 0),
            Frame::Sharpshot => (110 + 12 * l, 0),
            Frame::Stormwaker => (80 + 9 * l, 80 + 9 * l),
        };
        let hpbonus =
            if self.attachment(2265) { 15 } else { 0 } + if self.attachment(2262) { 10 } else { 0 };
        let mpbonus =
            if self.attachment(2269) { 20 } else { 0 } + if self.attachment(2266) { 10 } else { 0 };
        pets::Caps {
            hp: (u32::from(hp) * (100 + hpbonus) / 100) as u16,
            mp: (u32::from(mp) * (100 + mpbonus) / 100) as u16,
            tp: 3000,
        }
    }
    pub fn validate(self) -> Result<(), String> {
        let maneuver_clock = self.recast(Ability::FireManeuver);
        if [
            Ability::IceManeuver,
            Ability::WindManeuver,
            Ability::EarthManeuver,
            Ability::ThunderManeuver,
            Ability::WaterManeuver,
            Ability::LightManeuver,
            Ability::DarkManeuver,
        ]
        .into_iter()
        .any(|a| self.recast(a) != maneuver_clock)
        {
            return Err("Maneuvers require one shared recast".into());
        }
        let cap = capacities(self.head, self.frame);
        let mut used = [0u8; 8];
        let mut seen = 0u64;
        for id in self.attachments {
            if id == 0 {
                continue;
            }
            let i = attachment_index(id).ok_or("Unknown attachment")?;
            let a = ATTACHMENTS[i];
            if seen & (1 << i) != 0 || a.frame.is_some_and(|f| f != self.frame) {
                return Err("Duplicate or incompatible attachment".into());
            }
            seen |= 1 << i;
            used[usize::from(a.element)] += a.capacity;
        }
        if (0..8).any(|i| used[i] > cap[i])
            || self.skills.iter().any(|s| *s > 325)
            || self.recasts.iter().any(|t| *t > MAX_TIMER)
        {
            return Err("Automaton capacity, skill or timer exceeded".into());
        }
        for a in [self.player, self.hostile] {
            if a.decay >= 60
                || a.pulse >= 180
                || a.overload > 7200
                || a.overdrive > OVERDRIVE_DURATION
                || a.burdens.into_iter().any(|b| b > 1000)
                || a.maneuvers.into_iter().any(|m| {
                    m.element >= 8
                        || m.remaining > MANEUVER_DURATION
                        || m.remaining == 0 && m.element != 0
                })
                || a.spell_clock > 3600
                || a.ranged_clock > 3600
                || a.attachment_clock > 7200
            {
                return Err("Invalid automaton actor clocks".into());
            }
            if a.generation == 0 && a != Actor::default() {
                return Err("Unbound automaton runtime".into());
            }
            let r = a.repair;
            if r.remaining == 0 && r != Repair::default()
                || r.remaining > 5400
                || r.remaining > 0
                    && (!(1..=180).contains(&r.phase)
                        || ![18731, 18732, 18733].contains(&r.oil)
                        // The oil's own, and half again from worn gear.
                        || {
                            let own = [10, 20, 30][usize::from(r.oil - 18731)];
                            !(own..=own * 3 / 2).contains(&r.power)
                        })
            {
                return Err("Invalid paid oil pulse".into());
            }
            if let Some(p) = a.pending {
                if p.generation != a.generation
                    || p.generation == 0
                    || p.scene == 0
                    || p.population == 0
                    || p.assembly == 0
                    || p.mp > 2000
                    || p.tp > 3000
                {
                    return Err("Invalid automaton action receipt".into());
                }
            }
        }
        Ok(())
    }
}

// Explicit bounded little-endian encoding; unused bytes are canonical zero.
struct Writer {
    bytes: [u8; RECORD_SIZE],
    n: usize,
}
impl Writer {
    fn put(&mut self, b: &[u8]) {
        self.bytes[self.n..self.n + b.len()].copy_from_slice(b);
        self.n += b.len();
    }
    fn u8(&mut self, x: u8) {
        self.put(&[x]);
    }
    fn u16(&mut self, x: u16) {
        self.put(&x.to_le_bytes());
    }
    fn u32(&mut self, x: u32) {
        self.put(&x.to_le_bytes());
    }
    fn u64(&mut self, x: u64) {
        self.put(&x.to_le_bytes());
    }
}
struct Reader<'a> {
    bytes: &'a [u8],
    n: usize,
}
impl Reader<'_> {
    fn get<const N: usize>(&mut self) -> [u8; N] {
        let b = self.bytes[self.n..self.n + N].try_into().unwrap();
        self.n += N;
        b
    }
    fn u8(&mut self) -> u8 {
        self.get::<1>()[0]
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes(self.get())
    }
    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.get())
    }
    fn u64(&mut self) -> u64 {
        u64::from_le_bytes(self.get())
    }
}
fn write_target(w: &mut Writer, t: pets::Target) {
    use pets::{Recipient, Target};
    match t {
        Target::Enemy(n) => {
            w.u8(0);
            w.u32(n);
            w.u32(0);
        }
        Target::Friendly(r) => match r {
            Recipient::Player => {
                w.u8(1);
                w.u32(0);
                w.u32(0);
            }
            Recipient::Companion(m) => {
                w.u8(2);
                w.u32(m as u32);
                w.u32(0);
            }
            Recipient::PlayerPet { generation } => {
                w.u8(3);
                w.u32(0);
                w.u32(generation);
            }
            Recipient::HostilePet { owner, generation } => {
                w.u8(4);
                w.u32(owner);
                w.u32(generation);
            }
        },
    }
}
fn read_target(r: &mut Reader<'_>) -> Result<pets::Target, String> {
    use pets::{Recipient, Target};
    let tag = r.u8();
    let x = r.u32();
    let g = r.u32();
    Ok(match (tag, x, g) {
        (0, n, 0) if n > 0 => Target::Enemy(n),
        (1, 0, 0) => Target::Friendly(Recipient::Player),
        (2, n, 0) if (1..=6).contains(&n) => {
            Target::Friendly(Recipient::Companion(crate::party::Member::decode(n as u8)?))
        }
        (3, 0, n) if n > 0 => Target::Friendly(Recipient::PlayerPet { generation: n }),
        (4, o, n) if o > 0 && n > 0 => Target::Friendly(Recipient::HostilePet {
            owner: o,
            generation: n,
        }),
        _ => return Err("Invalid automaton typed target".into()),
    })
}
impl State {
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        if !self.used() {
            return [0; RECORD_SIZE];
        }
        let mut w = Writer {
            bytes: [0; RECORD_SIZE],
            n: 0,
        };
        w.put(b"PUP1");
        w.u8(1);
        w.u64(identity());
        w.u8(self.head as u8);
        w.u8(self.frame as u8);
        for a in self.attachments {
            w.u16(a);
        }
        for s in self.skills {
            w.u16(s);
        }
        for c in self.recasts {
            w.u32(c);
        }
        for a in [self.player, self.hostile] {
            w.u32(a.generation);
            for m in a.maneuvers {
                w.u8(m.element);
                w.u16(m.remaining);
            }
            for b in a.burdens {
                w.u16(b);
            }
            for t in [
                a.decay,
                a.overload,
                a.overdrive,
                a.repair.remaining,
                a.repair.phase,
                a.repair.power,
                a.repair.oil,
                a.spell_clock,
                a.ranged_clock,
                a.attachment_clock,
                a.pulse,
            ] {
                w.u16(t);
            }
            w.u8(u8::from(a.pending.is_some()));
            if let Some(p) = a.pending {
                w.u16(p.action as u16);
                write_target(&mut w, p.target);
                w.u32(p.generation);
                w.u64(p.scene);
                w.u64(p.population);
                w.u64(p.assembly);
                w.u16(p.mp);
                w.u16(p.tp);
            } else {
                w.put(&[0; 43]);
            }
        }
        w.bytes
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid PUP1 length".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        let mut r = Reader { bytes, n: 0 };
        if &r.get::<4>() != b"PUP1" || r.u8() != 1 || r.u64() != identity() {
            return Err("Unknown PUP1 revision".into());
        }
        let mut s = Self {
            head: Head::decode(r.u8())?,
            frame: Frame::decode(r.u8())?,
            ..Self::default()
        };
        for a in &mut s.attachments {
            *a = r.u16();
        }
        for x in &mut s.skills {
            *x = r.u16();
        }
        for c in &mut s.recasts {
            *c = r.u32();
        }
        for a in [&mut s.player, &mut s.hostile] {
            a.generation = r.u32();
            for m in &mut a.maneuvers {
                m.element = r.u8();
                m.remaining = r.u16();
            }
            for b in &mut a.burdens {
                *b = r.u16();
            }
            a.decay = r.u16();
            a.overload = r.u16();
            a.overdrive = r.u16();
            a.repair = Repair {
                remaining: r.u16(),
                phase: r.u16(),
                power: r.u16(),
                oil: r.u16(),
            };
            a.spell_clock = r.u16();
            a.ranged_clock = r.u16();
            a.attachment_clock = r.u16();
            a.pulse = r.u16();
            match r.u8() {
                0 => {
                    if r.get::<43>() != [0; 43] {
                        return Err("Noncanonical absent automaton receipt".into());
                    }
                }
                1 => {
                    let action = Action::decode(r.u16()).ok_or("Unknown automaton action")?;
                    let target = read_target(&mut r)?;
                    a.pending = Some(Receipt {
                        action,
                        target,
                        generation: r.u32(),
                        scene: r.u64(),
                        population: r.u64(),
                        assembly: r.u64(),
                        mp: r.u16(),
                        tp: r.u16(),
                    });
                }
                _ => return Err("Invalid automaton receipt tag".into()),
            }
        }
        if bytes[r.n..].iter().any(|b| *b != 0) {
            return Err("Nonzero PUP1 padding".into());
        }
        s.validate()?;
        if s.encode() != bytes {
            return Err("Noncanonical PUP1 state".into());
        }
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puppetmaster_record_roundtrip_and_no_grants() {
        let s = State::default();
        assert!(!State::decode(&s.encode()).unwrap().used());
        let mut s = s;
        s.player.bind(8);
        s.player.maneuver(1, false);
        s.player.repair = Repair {
            remaining: 5400,
            phase: 180,
            power: 10,
            oil: 18731,
        };
        assert_eq!(State::decode(&s.encode()).unwrap(), s);
        let mut b = s.encode();
        b[1023] = 1;
        assert!(State::decode(&b).is_err());
    }
    #[test]
    fn puppetmaster_configuration_is_atomic_and_owned() {
        let mut s = State::default();
        assert!(!s
            .configure(Head::Valoredge, Frame::Valoredge, 0, 0, false)
            .unwrap());
        assert!(s
            .configure(Head::Valoredge, Frame::Valoredge, 63, 15, false)
            .unwrap());
        assert!(s.equip_attachment(0, 2238, u64::MAX, false).unwrap());
        let before = s;
        assert!(s.equip_attachment(1, 2238, u64::MAX, false).is_err());
        assert_eq!(s, before);
        assert!(!s
            .configure(Head::Sharpshot, Frame::Sharpshot, 63, 15, true)
            .unwrap());
    }
    #[test]
    fn puppetmaster_real_burden_overload_order_and_decay() {
        let mut a = Actor::default();
        a.bind(1);
        for _ in 0..3 {
            assert!(a.maneuver(0, false));
        }
        assert!(a.overload > 0);
        assert!(!a.maneuver(1, false));
        let old = a.burdens[0];
        for _ in 0..60 {
            a.tick();
        }
        assert_eq!(a.burdens[0], old - 1);
        a.overload = 0;
        a.overdrive = OVERDRIVE_DURATION;
        assert!(a.maneuver(0, false));
        assert_eq!(a.overload, 0);
    }
    #[test]
    fn puppetmaster_paid_repair_relative_phase_and_skill_caps() {
        let mut s = State::default();
        s.player.bind(3);
        s.player.repair = Repair {
            remaining: 5400,
            phase: 2,
            power: 20,
            oil: 18732,
        };
        assert_eq!(s.tick().0, 0);
        assert_eq!(s.tick().0, 20);
        let c = s.effective_caps(75);
        assert!(c.hp < profile_definition(38).unwrap().hp + 74 * 30);
        assert!(s.award_skill(0, 1));
        assert_eq!(s.skill(0, 1, Merits::default()), 1);
        s.arrive();
        assert_eq!(s.player.repair.remaining, 5398);
    }
    #[test]
    fn puppetmaster_profiles_and_native_candidates_are_distinct() {
        assert_eq!(attachments().len(), 54);
        assert_eq!(attachments().iter().filter(|a| a.proven).count(), 13);
        for f in Frame::ALL {
            for h in Head::ALL {
                let id = profile(h, f);
                assert_eq!(assembly_from_profile(id), Some((h, f)));
                assert_eq!(profile_definition(id).unwrap().kind, pets::Kind::Automaton);
            }
        }
        assert!(assembly_from_profile(5).is_none());
    }
}
