//! Immutable presentation choices and in-process world admission proofs.
//! Constructors validate closed definitions; they do not authenticate a network
//! caller or establish rendering support without an asset producer's full audit.
use crate::{area::fingerprint, attributes::Race};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Appearance {
    #[default]
    Default,
    Alternate,
    HumeFemale,
    ElvaanMale,
    ElvaanFemale,
    TarutaruMale,
    TarutaruFemale,
    Mithra,
    Galka,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum BodyKey {
    HumeMale = 1,
    HumeFemale = 2,
    ElvaanMale = 3,
    ElvaanFemale = 4,
    TarutaruMale = 5,
    TarutaruFemale = 6,
    Mithra = 7,
    Galka = 8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum HeadKey {
    Default = 1,
    Alternate = 2,
}
impl BodyKey {
    pub fn decode(value: u16) -> Result<Self, String> {
        match value {
            1 => Ok(Self::HumeMale),
            2 => Ok(Self::HumeFemale),
            3 => Ok(Self::ElvaanMale),
            4 => Ok(Self::ElvaanFemale),
            5 => Ok(Self::TarutaruMale),
            6 => Ok(Self::TarutaruFemale),
            7 => Ok(Self::Mithra),
            8 => Ok(Self::Galka),
            _ => Err("Unknown appearance body".into()),
        }
    }
}
impl HeadKey {
    pub fn decode(value: u16) -> Result<Self, String> {
        match value {
            1 => Ok(Self::Default),
            2 => Ok(Self::Alternate),
            _ => Err("Unknown appearance head".into()),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AppearancePair {
    pub body: BodyKey,
    pub head: HeadKey,
}
impl AppearancePair {
    pub fn appearance(self) -> Result<Appearance, String> {
        match (self.body, self.head) {
            (BodyKey::HumeMale, HeadKey::Default) => Ok(Appearance::Default),
            (BodyKey::HumeMale, HeadKey::Alternate) => Ok(Appearance::Alternate),
            (BodyKey::HumeFemale, HeadKey::Default) => Ok(Appearance::HumeFemale),
            (BodyKey::ElvaanMale, HeadKey::Default) => Ok(Appearance::ElvaanMale),
            (BodyKey::ElvaanFemale, HeadKey::Default) => Ok(Appearance::ElvaanFemale),
            (BodyKey::TarutaruMale, HeadKey::Default) => Ok(Appearance::TarutaruMale),
            (BodyKey::TarutaruFemale, HeadKey::Default) => Ok(Appearance::TarutaruFemale),
            (BodyKey::Mithra, HeadKey::Default) => Ok(Appearance::Mithra),
            (BodyKey::Galka, HeadKey::Default) => Ok(Appearance::Galka),
            _ => Err("Unsupported body/head combination".into()),
        }
    }
    pub fn decode(body: u16, head: u16) -> Result<Self, String> {
        let pair = Self {
            body: BodyKey::decode(body)?,
            head: HeadKey::decode(head)?,
        };
        pair.appearance()?;
        Ok(pair)
    }
}
impl Appearance {
    pub const ALL: [Self; 9] = [
        Self::Default,
        Self::Alternate,
        Self::HumeFemale,
        Self::ElvaanMale,
        Self::ElvaanFemale,
        Self::TarutaruMale,
        Self::TarutaruFemale,
        Self::Mithra,
        Self::Galka,
    ];
    /// Frozen presentations using the pre-v64 authored gesture calibration.
    pub const LEGACY_CALIBRATED: [Self; 5] = [
        Self::Default,
        Self::Alternate,
        Self::HumeFemale,
        Self::ElvaanMale,
        Self::ElvaanFemale,
    ];
    pub fn pair(self) -> AppearancePair {
        match self {
            Self::Default => AppearancePair {
                body: BodyKey::HumeMale,
                head: HeadKey::Default,
            },
            Self::Alternate => AppearancePair {
                body: BodyKey::HumeMale,
                head: HeadKey::Alternate,
            },
            Self::HumeFemale => AppearancePair {
                body: BodyKey::HumeFemale,
                head: HeadKey::Default,
            },
            Self::ElvaanMale => AppearancePair {
                body: BodyKey::ElvaanMale,
                head: HeadKey::Default,
            },
            Self::ElvaanFemale => AppearancePair {
                body: BodyKey::ElvaanFemale,
                head: HeadKey::Default,
            },
            Self::TarutaruMale => AppearancePair {
                body: BodyKey::TarutaruMale,
                head: HeadKey::Default,
            },
            Self::TarutaruFemale => AppearancePair {
                body: BodyKey::TarutaruFemale,
                head: HeadKey::Default,
            },
            Self::Mithra => AppearancePair {
                body: BodyKey::Mithra,
                head: HeadKey::Default,
            },
            Self::Galka => AppearancePair {
                body: BodyKey::Galka,
                head: HeadKey::Default,
            },
        }
    }
    pub fn requires_original_wardrobe(self) -> bool {
        matches!(
            self,
            Self::TarutaruMale | Self::TarutaruFemale | Self::Mithra | Self::Galka
        )
    }
    pub fn is_legacy(self) -> bool {
        matches!(self, Self::Default | Self::Alternate)
    }
    pub fn stat_race(self) -> Race {
        match self {
            Self::Default | Self::Alternate | Self::HumeFemale => Race::Hume,
            Self::ElvaanMale | Self::ElvaanFemale => Race::Elvaan,
            Self::TarutaruMale | Self::TarutaruFemale => Race::Tarutaru,
            Self::Mithra => Race::Mithra,
            Self::Galka => Race::Galka,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Hume male / A",
            Self::Alternate => "Hume male / B",
            Self::HumeFemale => "Hume female / A",
            Self::ElvaanMale => "Elvaan male / A",
            Self::ElvaanFemale => "Elvaan female / A",
            Self::TarutaruMale => "Tarutaru male / A",
            Self::TarutaruFemale => "Tarutaru female / A",
            Self::Mithra => "Mithra / A",
            Self::Galka => "Galka / A",
        }
    }
}

/// Creation hairstyle: the member of a face pair (face slot model 2f + hair).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Hair {
    A = 0,
    B = 1,
}
/// Creation body size; one uniform actor-root scale per race.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Size {
    Small = 0,
    Medium = 1,
    Large = 2,
}
impl Size {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];
    pub fn label(self) -> &'static str {
        match self {
            Self::Small => "S",
            Self::Medium => "M",
            Self::Large => "L",
        }
    }
}
/// A character's creation face (0-7, shown as Face 1-8), hair and size.
/// Presentation only: no world rule reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Look {
    face: u8,
    hair: Hair,
    size: Size,
}
impl Look {
    pub const FACES: u8 = 8;
    pub fn new(face: u8, hair: Hair, size: Size) -> Result<Self, String> {
        if face >= Self::FACES {
            return Err("Unknown character face".into());
        }
        Ok(Self { face, hair, size })
    }
    /// Strict decode of the stored face, hair and size bytes.
    pub fn decode(face: u8, hair: u8, size: u8) -> Result<Self, String> {
        let hair = match hair {
            0 => Hair::A,
            1 => Hair::B,
            _ => return Err("Unknown character hair".into()),
        };
        let size = match size {
            0 => Size::Small,
            1 => Size::Medium,
            2 => Size::Large,
            _ => return Err("Unknown character size".into()),
        };
        Self::new(face, hair, size)
    }
    pub fn face(self) -> u8 {
        self.face
    }
    pub fn hair(self) -> Hair {
        self.hair
    }
    pub fn size(self) -> Size {
        self.size
    }
    pub fn with_size(self, size: Size) -> Self {
        Self { size, ..self }
    }
    /// The face-slot model the original client loads: 2 × face + hair.
    pub fn face_model(self) -> u16 {
        2 * u16::from(self.face) + self.hair as u16
    }
    /// Same face and hair (the head), whatever the size.
    pub fn same_head(self, other: Self) -> bool {
        (self.face, self.hair) == (other.face, other.hair)
    }
    /// "Face 7B · M".
    pub fn label(self) -> String {
        format!(
            "Face {}{} | {}",
            self.face + 1,
            ['A', 'B'][self.hair as usize],
            self.size.label()
        )
    }
}
impl BodyKey {
    pub const ALL: [Self; 8] = [
        Self::HumeMale,
        Self::HumeFemale,
        Self::ElvaanMale,
        Self::ElvaanFemale,
        Self::TarutaruMale,
        Self::TarutaruFemale,
        Self::Mithra,
        Self::Galka,
    ];
    /// Size scales in percent (S, M, L) from each race's skeleton `info`
    /// record (bytes 10-12), verified against the owned data when the head
    /// caches are baked.
    pub fn size_percent(self) -> [u8; 3] {
        match self {
            Self::HumeMale | Self::HumeFemale | Self::ElvaanMale | Self::ElvaanFemale => {
                [95, 100, 105]
            }
            Self::TarutaruMale | Self::TarutaruFemale => [82, 87, 92],
            Self::Mithra => [89, 93, 97],
            Self::Galka => [92, 96, 100],
        }
    }
    /// The client's uniform actor-root scale for a size.
    pub fn size_scale(self, size: Size) -> f32 {
        f32::from(self.size_percent()[size as usize]) / 100.
    }
    /// The canonical appearance of this body with a face and hair. Hume male
    /// keeps its two frozen heads: Face 7 hair A is `Alternate`; every other
    /// Hume male look is `Default` (Face 7 hair B or a separate head).
    pub fn appearance(self, look: Look) -> Appearance {
        match self {
            Self::HumeMale if (look.face, look.hair) == (6, Hair::A) => Appearance::Alternate,
            Self::HumeMale => Appearance::Default,
            Self::HumeFemale => Appearance::HumeFemale,
            Self::ElvaanMale => Appearance::ElvaanMale,
            Self::ElvaanFemale => Appearance::ElvaanFemale,
            Self::TarutaruMale => Appearance::TarutaruMale,
            Self::TarutaruFemale => Appearance::TarutaruFemale,
            Self::Mithra => Appearance::Mithra,
            Self::Galka => Appearance::Galka,
        }
    }
}
impl Appearance {
    pub fn body(self) -> BodyKey {
        self.pair().body
    }
    /// The face and hair of the head this appearance's body was built with,
    /// at medium size. Face slot model = 2 × face + hair (even = hair A);
    /// verified against each body's face file when the head caches are baked:
    /// Hume male Default ROM/27/100 is model 13, Alternate ROM/27/99 model 12;
    /// Hume female ROM/32/77 model 14; Elvaan male ROM/37/48 and Elvaan
    /// female ROM/42/21 model 12; Tarutaru male ROM/46/112 model 14;
    /// Tarutaru female ROM/51/55, Mithra ROM/51/94 and Galka ROM/56/64
    /// model 0.
    pub fn implied_look(self) -> Look {
        let (face, hair) = match self {
            Self::Default => (6, Hair::B),
            Self::Alternate => (6, Hair::A),
            Self::HumeFemale | Self::TarutaruMale => (7, Hair::A),
            Self::ElvaanMale | Self::ElvaanFemale => (6, Hair::A),
            Self::TarutaruFemale | Self::Mithra | Self::Galka => (0, Hair::A),
        };
        Look {
            face,
            hair,
            size: Size::Medium,
        }
    }
    /// Scale applied on top of the body as built (which is already at its
    /// medium size): the client's size scale over the medium one.
    pub fn presented_scale(self, size: Size) -> f32 {
        let body = self.body();
        if size == Size::Medium {
            1.
        } else {
            body.size_scale(size) / body.size_scale(Size::Medium)
        }
    }
}

pub const FEATURE_IDLE: u32 = 1 << 0;
pub const FEATURE_WALK: u32 = 1 << 1;
pub const FEATURE_RUN: u32 = 1 << 2;
pub const FEATURE_REST: u32 = 1 << 3;
pub const FEATURE_DOWNED: u32 = 1 << 4;
pub const FEATURE_WAVE: u32 = 1 << 5;
pub const FEATURE_BOW: u32 = 1 << 6;
pub const FEATURE_STRIKE: u32 = 1 << 7;
pub const FEATURE_MAIN_HAND: u32 = 1 << 8;
pub const FEATURE_SURFACE: u32 = 1 << 9;
pub const REQUIRED_FEATURES: u32 = 0x3ff;
pub const LEGACY_MIN_FEATURES: u32 = 0x3e7;
pub const HUME_FEMALE_ASSEMBLY: u64 = 0x7d70a0043a0ccf8b;
pub const ELVAAN_MALE_ASSEMBLY: u64 = 0xd464b5d68fe4aa0a;
pub const ELVAAN_FEMALE_ASSEMBLY: u64 = 0x08d871b1760c4f94;
/// The frozen Hume male body's Default-head assembly from the owned install
/// (the world bundle's body without its Alternate surface): the assembly its
/// original-clip presentation is built over.
pub const HUME_MALE_PRESENTATION_ASSEMBLY: u64 = 0xb9c5e4ddca575cbe;
/// Closed source assemblies bind identity, not gameplay admission. The two
/// frozen legacy heads retain their producer-supplied bundle identity.
pub fn assembly_for(appearance: Appearance) -> Option<u64> {
    match appearance {
        Appearance::Default | Appearance::Alternate => None,
        Appearance::HumeFemale => Some(HUME_FEMALE_ASSEMBLY),
        Appearance::ElvaanMale => Some(ELVAAN_MALE_ASSEMBLY),
        Appearance::ElvaanFemale => Some(ELVAAN_FEMALE_ASSEMBLY),
        Appearance::TarutaruMale => Some(0xbb40d615d4fa12b0),
        Appearance::TarutaruFemale => Some(0x708e55109ddfc157),
        Appearance::Mithra => Some(0x43d743773bdef01d),
        Appearance::Galka => Some(0x5c69ed06946494df),
    }
}

/// Immutable profile binding. Revision-six profiles record original skeleton
/// evidence; this is not a gesture calibration or a gameplay admission proof.
pub fn profile_motion_identity(appearance: Appearance) -> u64 {
    match appearance {
        Appearance::TarutaruMale | Appearance::TarutaruFemale => 0x00960bfa785f021a59,
        Appearance::Mithra => 0x52fb90575bb5b917,
        Appearance::Galka => 0xb386f532ac1059d4,
        _ => calibration_identity(appearance),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum FramePolicy {
    InverseBindRotation = 1,
}
/// Actual authored runtime parameters; their bit representation forms the
/// calibration digest. This is neither a retail animation/socket claim nor a
/// mutable per-character customization.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalibrationDefinition {
    pub bone_frame: u64,
    pub wrist: usize,
    pub torso: usize,
    pub shoulder: usize,
    pub elbow: usize,
    pub chains: &'static [(usize, u8)],
    pub bow_z: f32,
    pub strike_shoulder_z: f32,
    pub strike_elbow_z: f32,
    pub wave_x_base: f32,
    pub wave_x_oscillation: f32,
    pub wave_frequency: f32,
    pub wave_elbow_x: f32,
    pub envelope_fraction: f32,
    pub frame_policy: FramePolicy,
}
impl CalibrationDefinition {
    pub fn identity(&self) -> u64 {
        let mut bytes = b"ffxi-authored-calibration-v1\0".to_vec();
        bytes.extend_from_slice(&self.bone_frame.to_le_bytes());
        for index in [self.wrist, self.torso, self.shoulder, self.elbow] {
            bytes.extend_from_slice(&(index as u32).to_le_bytes());
        }
        bytes.extend_from_slice(&(self.chains.len() as u32).to_le_bytes());
        for (index, parent) in self.chains {
            bytes.extend_from_slice(&(*index as u32).to_le_bytes());
            bytes.push(*parent);
        }
        for value in [
            self.bow_z,
            self.strike_shoulder_z,
            self.strike_elbow_z,
            self.wave_x_base,
            self.wave_x_oscillation,
            self.wave_frequency,
            self.wave_elbow_x,
            self.envelope_fraction,
        ] {
            bytes.extend_from_slice(&value.to_bits().to_le_bytes());
        }
        bytes.push(self.frame_policy as u8);
        // The fixed envelope and frame convention are part of this definition.
        bytes.extend_from_slice(b"smoothstep-t*t*(3-2*t);P*pose*inverse-bind-rotation*inverse-P");
        fingerprint(&bytes)
    }
}
const MALE: CalibrationDefinition = CalibrationDefinition {
    bone_frame: 0xf3d99f4f01567804,
    wrist: 80,
    torso: 48,
    shoulder: 77,
    elbow: 79,
    chains: &[(80, 79), (77, 74), (79, 78), (48, 2)],
    bow_z: 0.85,
    strike_shoulder_z: -1.3,
    strike_elbow_z: -0.25,
    wave_x_base: 2.5,
    wave_x_oscillation: 0.22,
    wave_frequency: 3.,
    wave_elbow_x: -0.35,
    envelope_fraction: 0.18,
    frame_policy: FramePolicy::InverseBindRotation,
};
const FEMALE: CalibrationDefinition = CalibrationDefinition {
    bone_frame: 0x757507b7062b8a8b,
    wrist: 47,
    torso: 26,
    shoulder: 44,
    elbow: 46,
    chains: &[
        (47, 46),
        (44, 41),
        (46, 45),
        (26, 2),
        (45, 44),
        (27, 26),
        (28, 27),
        (41, 28),
    ],
    ..MALE
};
// Closed calibrations proven against the complete owned assemblies and native
// gesture/attachment captures. Coefficients retain their Stage B bit patterns.
const EM_PROOF: CalibrationDefinition = CalibrationDefinition {
    bone_frame: 0x0ab1ed6a5f27aa0f,
    wrist: 61,
    torso: 26,
    shoulder: 58,
    elbow: 60,
    chains: &[
        (61, 60),
        (58, 57),
        (60, 59),
        (26, 2),
        (59, 58),
        (27, 26),
        (28, 27),
        (57, 28),
    ],
    ..MALE
};
const EF_PROOF: CalibrationDefinition = CalibrationDefinition {
    bone_frame: 0x6adc7cf0d2c781ef,
    wrist: 88,
    torso: 53,
    shoulder: 85,
    elbow: 87,
    chains: &[
        (88, 87),
        (85, 84),
        (87, 86),
        (53, 2),
        (86, 85),
        (54, 53),
        (55, 54),
        (84, 55),
    ],
    ..MALE
};
pub fn calibration(appearance: Appearance) -> Option<&'static CalibrationDefinition> {
    match appearance {
        Appearance::Default | Appearance::Alternate => Some(&MALE),
        Appearance::HumeFemale => Some(&FEMALE),
        Appearance::ElvaanMale => Some(&EM_PROOF),
        Appearance::ElvaanFemale => Some(&EF_PROOF),
        Appearance::TarutaruMale
        | Appearance::TarutaruFemale
        | Appearance::Mithra
        | Appearance::Galka => None,
    }
}
/// Zero means no authored calibration exists; it never grants admission.
pub fn calibration_identity(appearance: Appearance) -> u64 {
    calibration(appearance).map_or(0, CalibrationDefinition::identity)
}
pub fn calibration_for_bone_frame(frame: u64) -> Option<&'static CalibrationDefinition> {
    [&MALE, &FEMALE, &EM_PROOF, &EF_PROOF]
        .into_iter()
        .find(|definition| definition.bone_frame == frame)
}

/// Closed original-clip presentation for the four bodies that have no authored
/// gesture calibration. Every field is read from the owned client data: the
/// skeleton's bone frame, the right weapon-hand semantic point's bone, the
/// medium-size root scale from the skeleton `info` record, the battle ordinal
/// of the default (model 0) main-hand piece, and a digest of the baked
/// original Wave/Bow/Strike clips. The identity binds these exact values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OriginalMotionDefinition {
    pub bone_frame: u64,
    pub weapon_bone: u16,
    pub scale: f32,
    pub strike_animation: u8,
    pub clips: u64,
}
impl OriginalMotionDefinition {
    pub fn identity(&self) -> u64 {
        let mut bytes = b"ffxi-original-clip-motion-v1\0".to_vec();
        bytes.extend_from_slice(&self.bone_frame.to_le_bytes());
        bytes.extend_from_slice(&self.weapon_bone.to_le_bytes());
        bytes.extend_from_slice(&self.scale.to_bits().to_le_bytes());
        bytes.push(self.strike_animation);
        bytes.extend_from_slice(&self.clips.to_le_bytes());
        // The composition convention is part of the definition.
        bytes.extend_from_slice(
            b"motion*bind;rigid+inherited-scale;uniform-root-scale;weapon-hand-bone*inverse-bind-rotation",
        );
        fingerprint(&bytes)
    }
}
const TARUTARU_MALE_ORIGINAL: OriginalMotionDefinition = OriginalMotionDefinition {
    bone_frame: 0x960bfa785f021a59,
    weapon_bone: 41,
    scale: 0.87,
    strike_animation: 10,
    clips: 0x2a8fcde3557d72de,
};
const TARUTARU_FEMALE_ORIGINAL: OriginalMotionDefinition = OriginalMotionDefinition {
    clips: 0x346b360075ba79f7,
    ..TARUTARU_MALE_ORIGINAL
};
const MITHRA_ORIGINAL: OriginalMotionDefinition = OriginalMotionDefinition {
    bone_frame: 0x52fb90575bb5b917,
    weapon_bone: 78,
    scale: 0.93,
    strike_animation: 10,
    clips: 0xb9753bf74e610b6c,
};
const GALKA_ORIGINAL: OriginalMotionDefinition = OriginalMotionDefinition {
    bone_frame: 0xb386f532ac1059d4,
    weapon_bone: 59,
    scale: 0.96,
    strike_animation: 10,
    clips: 0x0b52f052146f0037,
};
pub fn original_motion(appearance: Appearance) -> Option<&'static OriginalMotionDefinition> {
    match appearance {
        Appearance::TarutaruMale => Some(&TARUTARU_MALE_ORIGINAL),
        Appearance::TarutaruFemale => Some(&TARUTARU_FEMALE_ORIGINAL),
        Appearance::Mithra => Some(&MITHRA_ORIGINAL),
        Appearance::Galka => Some(&GALKA_ORIGINAL),
        _ => None,
    }
}
/// Every closed original-clip definition, for exact data lookup.
pub fn original_motions() -> [(Appearance, &'static OriginalMotionDefinition); 4] {
    [
        (Appearance::TarutaruMale, &TARUTARU_MALE_ORIGINAL),
        (Appearance::TarutaruFemale, &TARUTARU_FEMALE_ORIGINAL),
        (Appearance::Mithra, &MITHRA_ORIGINAL),
        (Appearance::Galka, &GALKA_ORIGINAL),
    ]
}
/// Original-clip presentations of the four authored-calibration bodies,
/// read from the owned client data like the definitions above. These never
/// enter admission: a calibrated body's descriptor, capability encoding,
/// receipt and saved profile keep its authored calibration identity
/// ([`motion_identity`]); a presentation only replaces how the admitted body
/// is drawn when a registry carries one over the same assembly.
const HUME_MALE_PRESENTATION: OriginalMotionDefinition = OriginalMotionDefinition {
    bone_frame: 0xf3d99f4f01567804,
    weapon_bone: 68,
    scale: 1.,
    strike_animation: 10,
    clips: 0x4dd493da127c48eb,
};
const HUME_FEMALE_PRESENTATION: OriginalMotionDefinition = OriginalMotionDefinition {
    bone_frame: 0x757507b7062b8a8b,
    weapon_bone: 67,
    clips: 0x8d67ba47fdb50ecc,
    ..HUME_MALE_PRESENTATION
};
const ELVAAN_MALE_PRESENTATION: OriginalMotionDefinition = OriginalMotionDefinition {
    bone_frame: 0x0ab1ed6a5f27aa0f,
    weapon_bone: 52,
    clips: 0xb6be29cb75020b00,
    ..HUME_MALE_PRESENTATION
};
const ELVAAN_FEMALE_PRESENTATION: OriginalMotionDefinition = OriginalMotionDefinition {
    bone_frame: 0x6adc7cf0d2c781ef,
    weapon_bone: 79,
    clips: 0xd3cc312be757279a,
    ..HUME_MALE_PRESENTATION
};
/// The original-clip presentation of a calibrated body, if one is defined.
pub fn original_presentation(body: BodyKey) -> Option<&'static OriginalMotionDefinition> {
    original_presentations()
        .into_iter()
        .find(|(b, _)| *b == body)
        .map(|(_, d)| d)
}
/// Every closed presentation definition, for exact data lookup.
pub fn original_presentations() -> [(BodyKey, &'static OriginalMotionDefinition); 4] {
    [
        (BodyKey::HumeMale, &HUME_MALE_PRESENTATION),
        (BodyKey::HumeFemale, &HUME_FEMALE_PRESENTATION),
        (BodyKey::ElvaanMale, &ELVAAN_MALE_PRESENTATION),
        (BodyKey::ElvaanFemale, &ELVAAN_FEMALE_PRESENTATION),
    ]
}
/// The assembly a calibrated body's presentation is built over: the frozen
/// optional cache's own assembly, or for Hume male its Default-head assembly.
pub fn presentation_assembly(body: BodyKey) -> Option<u64> {
    match body {
        BodyKey::HumeMale => Some(HUME_MALE_PRESENTATION_ASSEMBLY),
        BodyKey::HumeFemale => Some(HUME_FEMALE_ASSEMBLY),
        BodyKey::ElvaanMale => Some(ELVAAN_MALE_ASSEMBLY),
        BodyKey::ElvaanFemale => Some(ELVAAN_FEMALE_ASSEMBLY),
        _ => None,
    }
}
/// Identity of a calibrated body's presentation; zero when none is defined.
pub fn presentation_identity(body: BodyKey) -> u64 {
    original_presentation(body).map_or(0, OriginalMotionDefinition::identity)
}
/// The presentation identity a descriptor must carry: the authored gesture
/// calibration for the five calibrated bodies, the original-clip definition
/// for the other four. Zero never admits.
pub fn motion_identity(appearance: Appearance) -> u64 {
    original_motion(appearance).map_or_else(
        || calibration_identity(appearance),
        OriginalMotionDefinition::identity,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AvatarDescriptor {
    appearance: Appearance,
    assembly: u64,
    calibration: u64,
    features: u32,
}
impl AvatarDescriptor {
    pub fn verified(
        appearance: Appearance,
        assembly: u64,
        calibration: u64,
        features: u32,
    ) -> Result<Self, String> {
        let required = if appearance.is_legacy() {
            LEGACY_MIN_FEATURES
        } else {
            REQUIRED_FEATURES
        };
        if assembly == 0
            || calibration == 0
            || calibration != motion_identity(appearance)
            || features & !REQUIRED_FEATURES != 0
            || features & required != required
            || assembly_for(appearance).is_some_and(|expected| assembly != expected)
        {
            return Err("Unsupported avatar assembly/calibration/features".into());
        }
        Ok(Self {
            appearance,
            assembly,
            calibration,
            features,
        })
    }
    pub fn appearance(&self) -> Appearance {
        self.appearance
    }
    pub fn assembly(&self) -> u64 {
        self.assembly
    }
    pub fn calibration(&self) -> u64 {
        self.calibration
    }
    pub fn features(&self) -> u32 {
        self.features
    }
    pub fn stat_race(&self) -> Race {
        self.appearance.stat_race()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresentationCapabilities {
    scene: u64,
    descriptors: Vec<AvatarDescriptor>,
    identity: u64,
}
impl PresentationCapabilities {
    pub fn new(scene: u64, mut descriptors: Vec<AvatarDescriptor>) -> Result<Self, String> {
        if scene == 0 || descriptors.is_empty() || descriptors.len() > Appearance::ALL.len() {
            return Err("Invalid presentation capability bounds/scene".into());
        }
        descriptors.sort_by_key(|d| d.appearance);
        if descriptors
            .windows(2)
            .any(|p| p[0].appearance == p[1].appearance)
        {
            return Err("Duplicate avatar capability pair".into());
        }
        let mut bytes = b"ffxi-presentation-capabilities-v1\0".to_vec();
        bytes.extend_from_slice(&scene.to_le_bytes());
        bytes.extend_from_slice(&(descriptors.len() as u32).to_le_bytes());
        for d in &descriptors {
            let pair = d.appearance.pair();
            bytes.extend_from_slice(&(pair.body as u16).to_le_bytes());
            bytes.extend_from_slice(&(pair.head as u16).to_le_bytes());
            bytes.extend_from_slice(&d.assembly.to_le_bytes());
            bytes.extend_from_slice(&d.calibration.to_le_bytes());
            bytes.extend_from_slice(&d.features.to_le_bytes());
        }
        Ok(Self {
            scene,
            descriptors,
            identity: fingerprint(&bytes),
        })
    }
    pub fn scene(&self) -> u64 {
        self.scene
    }
    pub fn identity(&self) -> u64 {
        self.identity
    }
    pub fn descriptors(&self) -> &[AvatarDescriptor] {
        &self.descriptors
    }
    pub fn supports(&self, appearance: Appearance) -> bool {
        self.descriptors.iter().any(|d| d.appearance == appearance)
    }
    pub fn require(
        &self,
        profile_id: u64,
        appearance: Appearance,
    ) -> Result<AppearanceReceipt, String> {
        if profile_id == 0 {
            return Err("Appearance receipt requires immutable profile identity".into());
        }
        let descriptor = *self
            .descriptors
            .iter()
            .find(|d| d.appearance == appearance)
            .ok_or("This world does not support the character's appearance")?;
        Ok(AppearanceReceipt {
            scene: self.scene,
            profile_id,
            capabilities_identity: self.identity,
            descriptor,
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppearanceReceipt {
    scene: u64,
    profile_id: u64,
    capabilities_identity: u64,
    descriptor: AvatarDescriptor,
}
impl AppearanceReceipt {
    pub fn scene(&self) -> u64 {
        self.scene
    }
    pub fn appearance(&self) -> Appearance {
        self.descriptor.appearance
    }
    pub fn profile_id(&self) -> u64 {
        self.profile_id
    }
    pub fn capabilities_identity(&self) -> u64 {
        self.capabilities_identity
    }
    pub fn validate(
        &self,
        caps: &PresentationCapabilities,
        profile_id: u64,
        appearance: Appearance,
    ) -> Result<(), String> {
        if *self != caps.require(profile_id, appearance)? {
            return Err("Stale or incompatible appearance receipt".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn looks_are_closed_and_canonicalise_hume_male_heads() {
        for face in 0..8 {
            for hair in 0..2 {
                for size in 0..3 {
                    let look = Look::decode(face, hair, size).unwrap();
                    assert_eq!(look.face_model(), 2 * u16::from(face) + u16::from(hair));
                    assert_eq!(
                        (look.face(), look.hair() as u8, look.size() as u8),
                        (face, hair, size)
                    );
                }
            }
        }
        for (face, hair, size) in [(8, 0, 1), (0, 2, 1), (0, 0, 3), (255, 255, 255)] {
            assert!(Look::decode(face, hair, size).is_err());
        }
        for a in Appearance::ALL {
            let implied = a.implied_look();
            assert_eq!(implied.size(), Size::Medium);
            assert_eq!(a.body().appearance(implied), a, "{a:?}");
            assert_eq!(a.presented_scale(Size::Medium), 1.);
        }
        assert_eq!(Appearance::Default.implied_look().face_model(), 13);
        assert_eq!(Appearance::Alternate.implied_look().face_model(), 12);
        let hm = BodyKey::HumeMale;
        for face in 0..8 {
            for hair in [Hair::A, Hair::B] {
                let look = Look::new(face, hair, Size::Large).unwrap();
                let expected = if (face, hair) == (6, Hair::A) {
                    Appearance::Alternate
                } else {
                    Appearance::Default
                };
                assert_eq!(hm.appearance(look), expected);
                assert_eq!(BodyKey::Galka.appearance(look), Appearance::Galka);
            }
        }
        assert_eq!(BodyKey::TarutaruMale.size_scale(Size::Medium), 0.87);
        assert_eq!(BodyKey::Galka.size_scale(Size::Large), 1.);
        assert_eq!(BodyKey::Mithra.size_scale(Size::Small), 0.89);
        assert_eq!(BodyKey::HumeMale.size_scale(Size::Small), 0.95);
        assert!((Appearance::Galka.presented_scale(Size::Large) - 1. / 0.96).abs() < 1e-6);
        assert!((Appearance::Default.presented_scale(Size::Small) - 0.95).abs() < 1e-6);
        assert_eq!(
            Look::new(6, Hair::B, Size::Small).unwrap().label(),
            "Face 7B | S"
        );
    }
    #[test]
    fn v64_body_ids_bind_original_sources_without_authored_gesture_admission() {
        assert_eq!(Appearance::ALL.len(), 9);
        for (body, a, race, assembly, skeleton) in [
            (
                5,
                Appearance::TarutaruMale,
                Race::Tarutaru,
                0xbb40d615d4fa12b0,
                0x00960bfa785f021a59,
            ),
            (
                6,
                Appearance::TarutaruFemale,
                Race::Tarutaru,
                0x708e55109ddfc157,
                0x00960bfa785f021a59,
            ),
            (
                7,
                Appearance::Mithra,
                Race::Mithra,
                0x43d743773bdef01d,
                0x52fb90575bb5b917,
            ),
            (
                8,
                Appearance::Galka,
                Race::Galka,
                0x5c69ed06946494df,
                0xb386f532ac1059d4,
            ),
        ] {
            assert_eq!(
                AppearancePair::decode(body, 1)
                    .unwrap()
                    .appearance()
                    .unwrap(),
                a
            );
            assert!(AppearancePair::decode(body, 2).is_err());
            assert_eq!(a.stat_race(), race);
            assert_eq!(assembly_for(a), Some(assembly));
            assert_eq!(profile_motion_identity(a), skeleton);
            assert!(calibration(a).is_none());
            assert!(calibration_for_bone_frame(skeleton).is_none());
            for calibration in [0, skeleton, calibration_identity(Appearance::Default)] {
                assert!(
                    AvatarDescriptor::verified(a, assembly, calibration, REQUIRED_FEATURES)
                        .is_err()
                );
            }
            // Admission is by the exact original-clip definition only.
            let original = original_motion(a).unwrap();
            assert_eq!(original.bone_frame, skeleton);
            assert_eq!(motion_identity(a), original.identity());
            AvatarDescriptor::verified(a, assembly, motion_identity(a), REQUIRED_FEATURES).unwrap();
            for bit in 0..10 {
                assert!(AvatarDescriptor::verified(
                    a,
                    assembly,
                    motion_identity(a),
                    REQUIRED_FEATURES & !(1 << bit)
                )
                .is_err());
            }
            assert!(AvatarDescriptor::verified(
                a,
                assembly ^ 1,
                motion_identity(a),
                REQUIRED_FEATURES
            )
            .is_err());
            let legacy = PresentationCapabilities::new(
                42,
                Appearance::LEGACY_CALIBRATED.map(descriptor).to_vec(),
            )
            .unwrap();
            assert!(!legacy.supports(a));
            assert!(legacy.require(99, a).is_err());
        }
    }
    #[test]
    fn original_clip_definitions_are_distinct_exact_and_admit_all_nine_bodies() {
        let identities: std::collections::BTreeSet<_> = original_motions()
            .iter()
            .map(|(a, d)| {
                assert_eq!(original_motion(*a), Some(*d));
                assert_ne!(d.clips, 0);
                d.identity()
            })
            .collect();
        assert_eq!(identities.len(), 4);
        for a in Appearance::LEGACY_CALIBRATED {
            assert!(original_motion(a).is_none());
            assert_eq!(motion_identity(a), calibration_identity(a));
        }
        let mut changed = *original_motion(Appearance::Mithra).unwrap();
        let base = changed.identity();
        changed.scale = f32::from_bits(changed.scale.to_bits() ^ 1);
        assert_ne!(changed.identity(), base);
        let mut changed = *original_motion(Appearance::Mithra).unwrap();
        changed.weapon_bone += 1;
        assert_ne!(changed.identity(), base);
        let all =
            PresentationCapabilities::new(7, Appearance::ALL.map(descriptor).to_vec()).unwrap();
        assert_eq!(all.descriptors().len(), 9);
        for a in Appearance::ALL {
            all.require(99, a).unwrap().validate(&all, 99, a).unwrap();
        }
        // The frozen five-body capability encoding is unchanged.
        let legacy = PresentationCapabilities::new(
            7,
            [
                Appearance::Default,
                Appearance::Alternate,
                Appearance::HumeFemale,
            ]
            .map(descriptor)
            .to_vec(),
        )
        .unwrap();
        assert_eq!(legacy.identity(), 0xd0d672bb07f26671);
    }
    #[test]
    fn presentations_are_closed_distinct_and_never_admit() {
        let calibrated = [
            (BodyKey::HumeMale, Appearance::Default),
            (BodyKey::HumeFemale, Appearance::HumeFemale),
            (BodyKey::ElvaanMale, Appearance::ElvaanMale),
            (BodyKey::ElvaanFemale, Appearance::ElvaanFemale),
        ];
        let mut seen = std::collections::BTreeSet::new();
        for (body, appearance) in calibrated {
            let identity = presentation_identity(body);
            assert_ne!(identity, 0);
            assert!(seen.insert(identity));
            // Admission keeps the authored calibration.
            assert_eq!(
                motion_identity(appearance),
                calibration_identity(appearance)
            );
            assert_ne!(identity, motion_identity(appearance));
            let definition = original_presentation(body).unwrap();
            assert_eq!(
                definition.bone_frame,
                calibration(appearance).unwrap().bone_frame
            );
            assert_eq!((definition.scale, definition.strike_animation), (1., 10));
            let assembly = presentation_assembly(body).unwrap();
            assert!(
                AvatarDescriptor::verified(appearance, assembly, identity, REQUIRED_FEATURES)
                    .is_err()
            );
            if body != BodyKey::HumeMale {
                assert_eq!(Some(assembly), assembly_for(appearance));
            }
        }
        for a in Appearance::ALL {
            assert!(!seen.contains(&motion_identity(a)));
        }
        for body in [
            BodyKey::TarutaruMale,
            BodyKey::TarutaruFemale,
            BodyKey::Mithra,
            BodyKey::Galka,
        ] {
            assert!(original_presentation(body).is_none());
            assert_eq!(presentation_identity(body), 0);
            assert!(presentation_assembly(body).is_none());
        }
        assert_eq!(
            HUME_MALE_PRESENTATION.identity(),
            presentation_identity(BodyKey::HumeMale)
        );
    }
    fn descriptor(a: Appearance) -> AvatarDescriptor {
        AvatarDescriptor::verified(
            a,
            assembly_for(a).unwrap_or(1),
            motion_identity(a),
            REQUIRED_FEATURES,
        )
        .unwrap()
    }
    #[test]
    fn appearance_pairs_are_closed_and_preserve_old_hume_stats() {
        for a in Appearance::LEGACY_CALIBRATED {
            assert_eq!(a.pair().appearance().unwrap(), a);
            assert_eq!(
                a.stat_race(),
                if matches!(a, Appearance::ElvaanMale | Appearance::ElvaanFemale) {
                    Race::Elvaan
                } else {
                    Race::Hume
                }
            );
        }
        for body in 2..=4 {
            assert!(AppearancePair::decode(body, 2).is_err());
        }
        assert!(AppearancePair::decode(9, 1).is_err());
        assert!(AppearancePair::decode(0, 1).is_err());
        assert!(AppearancePair::decode(1, 3).is_err());
        assert_eq!(Appearance::default(), Appearance::Default);
        assert_eq!(Appearance::Default.label(), "Hume male / A");
        assert_eq!(Appearance::Alternate.label(), "Hume male / B");
        assert_eq!(Appearance::HumeFemale.label(), "Hume female / A");
        assert_eq!(Appearance::ElvaanMale.label(), "Elvaan male / A");
        assert_eq!(Appearance::ElvaanFemale.label(), "Elvaan female / A");
    }
    #[test]
    fn appearance_c2_exact_assemblies_races_and_legacy_capability_identity() {
        let old = [
            Appearance::Default,
            Appearance::Alternate,
            Appearance::HumeFemale,
        ];
        let legacy = PresentationCapabilities::new(7, old.map(descriptor).to_vec()).unwrap();
        // Frozen C1 encoding: no race field or revised capability hash domain.
        assert_eq!(legacy.identity(), 0xd0d672bb07f26671);
        assert_eq!(assembly_for(Appearance::Default), None);
        assert_eq!(assembly_for(Appearance::Alternate), None);
        let receipt = legacy.require(99, Appearance::HumeFemale).unwrap();
        receipt
            .validate(&legacy, 99, Appearance::HumeFemale)
            .unwrap();
        for (appearance, body, assembly, calibration) in [
            (
                Appearance::ElvaanMale,
                3,
                0xd464b5d68fe4aa0a,
                0xf80e7f9392567fa6,
            ),
            (
                Appearance::ElvaanFemale,
                4,
                0x08d871b1760c4f94,
                0x57155997c591ccb1,
            ),
        ] {
            assert_eq!(
                AppearancePair::decode(body, 1)
                    .unwrap()
                    .appearance()
                    .unwrap(),
                appearance
            );
            assert!(AppearancePair::decode(body, 2).is_err());
            assert_eq!(assembly_for(appearance), Some(assembly));
            assert_eq!(calibration_identity(appearance), calibration);
            let actual = descriptor(appearance);
            assert_eq!(actual.stat_race(), Race::Elvaan);
            assert!(!legacy.supports(appearance));
            assert!(legacy.require(99, appearance).is_err());
            for other in Appearance::LEGACY_CALIBRATED
                .into_iter()
                .filter(|a| *a != appearance)
            {
                assert!(AvatarDescriptor::verified(
                    other,
                    assembly,
                    calibration,
                    REQUIRED_FEATURES
                )
                .is_err());
            }
            for bit in 0..10 {
                assert!(AvatarDescriptor::verified(
                    appearance,
                    assembly,
                    calibration,
                    REQUIRED_FEATURES & !(1 << bit)
                )
                .is_err());
            }
        }
        let full = PresentationCapabilities::new(
            7,
            Appearance::LEGACY_CALIBRATED.map(descriptor).to_vec(),
        )
        .unwrap();
        assert_eq!(full.descriptors().len(), 5);
        assert!(receipt.validate(&full, 99, Appearance::HumeFemale).is_err());
        for appearance in Appearance::LEGACY_CALIBRATED {
            let receipt = full.require(99, appearance).unwrap();
            receipt.validate(&full, 99, appearance).unwrap();
            assert_eq!(descriptor(appearance).stat_race(), appearance.stat_race());
        }
        assert!(
            PresentationCapabilities::new(7, vec![descriptor(Appearance::Default); 6]).is_err()
        );
    }
    #[test]
    fn appearance_calibration_digest_binds_actual_coefficients_and_chains() {
        assert_eq!(
            calibration_identity(Appearance::Default),
            calibration_identity(Appearance::Alternate)
        );
        assert_ne!(
            calibration_identity(Appearance::Default),
            calibration_identity(Appearance::HumeFemale)
        );
        let original = *calibration(Appearance::Default).unwrap();
        assert_eq!(original.identity(), 0xf9a424058fcbccd3);
        assert_eq!(
            calibration_identity(Appearance::HumeFemale),
            0x9f735a55a4aa90d3
        );
        for index in 0..11 {
            let mut changed = original;
            match index {
                0 => changed.wrist = 47,
                1 => changed.chains = &[(80, 78)],
                2 => changed.bone_frame ^= 1,
                _ => {
                    let field = match index {
                        3 => &mut changed.bow_z,
                        4 => &mut changed.strike_shoulder_z,
                        5 => &mut changed.strike_elbow_z,
                        6 => &mut changed.wave_x_base,
                        7 => &mut changed.wave_x_oscillation,
                        8 => &mut changed.wave_frequency,
                        9 => &mut changed.wave_elbow_x,
                        _ => &mut changed.envelope_fraction,
                    };
                    *field = f32::from_bits(field.to_bits() ^ 1);
                }
            }
            assert_ne!(changed.identity(), original.identity());
        }
        assert_eq!(original.bow_z.to_bits(), 0.85f32.to_bits());
        assert_eq!(original.envelope_fraction.to_bits(), 0.18f32.to_bits());
        assert_eq!(
            calibration_for_bone_frame(original.bone_frame),
            calibration(Appearance::Default)
        );
        assert!(calibration_for_bone_frame(97).is_none());
    }
    #[test]
    fn appearance_elvaan_calibration_admits_only_exact_proven_pairs() {
        assert_eq!(Appearance::LEGACY_CALIBRATED.len(), 5);
        for (frame, identity, indices) in [
            (0x0ab1ed6a5f27aa0f, 0xf80e7f9392567fa6, (61, 26, 58, 60)),
            (0x6adc7cf0d2c781ef, 0x57155997c591ccb1, (88, 53, 85, 87)),
        ] {
            let definition = calibration_for_bone_frame(frame).unwrap();
            assert_eq!(definition.identity(), identity);
            assert_eq!(
                (
                    definition.wrist,
                    definition.torso,
                    definition.shoulder,
                    definition.elbow
                ),
                indices
            );
            assert!(calibration_for_bone_frame(frame ^ 1).is_none());
            for appearance in Appearance::LEGACY_CALIBRATED {
                assert!(AvatarDescriptor::verified(
                    appearance,
                    HUME_FEMALE_ASSEMBLY,
                    identity,
                    REQUIRED_FEATURES
                )
                .is_err());
            }
            let mut changed = *definition;
            changed.chains = &[(61, 59)];
            assert_ne!(changed.identity(), identity);
            let mut changed = *definition;
            changed.wave_x_base = f32::from_bits(changed.wave_x_base.to_bits() ^ 1);
            assert_ne!(changed.identity(), identity);
        }
        assert_eq!(
            calibration_identity(Appearance::Default),
            0xf9a424058fcbccd3
        );
        assert_eq!(
            calibration_identity(Appearance::Alternate),
            0xf9a424058fcbccd3
        );
        assert_eq!(
            calibration_identity(Appearance::HumeFemale),
            0x9f735a55a4aa90d3
        );
    }
    #[test]
    fn appearance_descriptor_rejects_unknown_or_incomplete_features() {
        let a = Appearance::HumeFemale;
        let c = calibration_identity(a);
        for (assembly, calibration, features) in [
            (HUME_FEMALE_ASSEMBLY ^ 1, c, REQUIRED_FEATURES),
            (HUME_FEMALE_ASSEMBLY, c ^ 1, REQUIRED_FEATURES),
            (HUME_FEMALE_ASSEMBLY, c, LEGACY_MIN_FEATURES),
            (HUME_FEMALE_ASSEMBLY, c, REQUIRED_FEATURES | 1024),
        ] {
            assert!(AvatarDescriptor::verified(a, assembly, calibration, features).is_err());
        }
        assert!(AvatarDescriptor::verified(
            Appearance::Default,
            1,
            calibration_identity(Appearance::Default),
            LEGACY_MIN_FEATURES
        )
        .is_ok());
        assert!(AvatarDescriptor::verified(
            Appearance::Default,
            0,
            calibration_identity(Appearance::Default),
            REQUIRED_FEATURES
        )
        .is_err());
    }
    #[test]
    fn appearance_receipts_bind_profile_scene_pair_and_complete_capabilities() {
        let descriptors = Appearance::LEGACY_CALIBRATED.map(descriptor).to_vec();
        let caps = PresentationCapabilities::new(7, descriptors.clone()).unwrap();
        let mut reverse = descriptors;
        reverse.reverse();
        assert_eq!(caps, PresentationCapabilities::new(7, reverse).unwrap());
        let receipt = caps.require(99, Appearance::HumeFemale).unwrap();
        receipt.validate(&caps, 99, Appearance::HumeFemale).unwrap();
        assert_eq!(
            (
                receipt.scene(),
                receipt.profile_id(),
                receipt.appearance(),
                receipt.capabilities_identity()
            ),
            (7, 99, Appearance::HumeFemale, caps.identity())
        );
        assert!(receipt
            .validate(&caps, 100, Appearance::HumeFemale)
            .is_err());
        assert!(receipt.validate(&caps, 99, Appearance::Default).is_err());
        let other = PresentationCapabilities::new(8, caps.descriptors.clone()).unwrap();
        assert!(receipt
            .validate(&other, 99, Appearance::HumeFemale)
            .is_err());
        let mut changed = caps.descriptors.clone();
        changed[0] = AvatarDescriptor::verified(
            Appearance::Default,
            2,
            calibration_identity(Appearance::Default),
            REQUIRED_FEATURES,
        )
        .unwrap();
        let altered = PresentationCapabilities::new(7, changed).unwrap();
        assert!(receipt
            .validate(&altered, 99, Appearance::HumeFemale)
            .is_err());
        let reduced =
            PresentationCapabilities::new(7, vec![descriptor(Appearance::HumeFemale)]).unwrap();
        assert!(receipt
            .validate(&reduced, 99, Appearance::HumeFemale)
            .is_err());
        assert!(caps.require(0, Appearance::Default).is_err());
        assert!(!reduced.supports(Appearance::Default));
        assert!(reduced.require(99, Appearance::Default).is_err());
        assert!(PresentationCapabilities::new(0, vec![descriptor(Appearance::Default)]).is_err());
        assert!(PresentationCapabilities::new(7, vec![]).is_err());
        assert!(
            PresentationCapabilities::new(7, vec![descriptor(Appearance::Default); 2]).is_err()
        );
    }
}
