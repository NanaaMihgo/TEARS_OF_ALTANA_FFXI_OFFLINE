//! Original single-main combat banks selected by owned equipment metadata.
//! 0x100d0dc0 selects Battle base + info[3]; 0x100d0d00 selects its waist
//! bank. 0x100d0e60/80 select `in N`/`outN` using info[4]. These source
//! stages do not implement the complete effect clock or hit events; the banks
//! of a weapon in each hand are `original_dual`'s.
use crate::{
    original_action, original_body,
    rig_probe::{self, SourceFile},
};
use formats::{
    ftable::FileTables,
    motion::Motion,
    pc_tables::{self, LookRace, MotionCategory},
};
use std::{path::Path, sync::Arc};

const SOURCES: &str = include_str!("original_combat_sources.tsv");
type Result<T> = std::result::Result<T, String>;

fn source(race: LookRace, animation: u8, part: usize) -> Result<SourceFile> {
    let mut result = None;
    for line in SOURCES.lines().filter(|s| !s.starts_with('#')) {
        let f: Vec<_> = line.split('\t').collect();
        if f.len() != 6 {
            return Err("Invalid combat source manifest".into());
        }
        if f[0].parse::<u8>().ok() == Some(race as u8)
            && f[1].parse::<u8>().ok() == Some(animation)
            && f[2].parse::<usize>().ok() == Some(part)
        {
            if result.is_some() {
                return Err("Duplicate combat source".into());
            }
            result = Some(SourceFile {
                path: f[5],
                sha256: f[4],
                bytes: f[3].parse().map_err(|_| "Invalid combat extent")?,
            });
        }
    }
    result.ok_or("Combat source outside verified scope".into())
}

struct Bank {
    clips: [Vec<Motion>; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Stance,
    Draw,
    Sheathe,
    Melee(u8),
    /// The off-hand swing routines (`bti0`, `bti1`). Owned data: only the
    /// hand-to-hand banks hold them, and their clips swing the other arm
    /// from `ati0..2`'s. Read as the left attack (LandSandBoat's attack
    /// animation 1, beside 0 for the right); not confirmed in client code.
    /// They are kept apart from [`Set::stages`].
    OffHand(u8),
}

#[derive(Clone)]
pub struct Stage {
    race: LookRace,
    animation: (u8, u8),
    kind: Kind,
    clip: [u8; 3],
    routine: Option<[u8; 4]>,
    command: Option<(usize, usize, [u8; 36])>,
    bank: Arc<Bank>,
}
impl Stage {
    pub fn race(&self) -> LookRace {
        self.race
    }
    pub fn animation(&self) -> (u8, u8) {
        self.animation
    }
    pub fn kind(&self) -> Kind {
        self.kind
    }
    pub fn clip(&self) -> [u8; 3] {
        self.clip
    }
    pub fn routine(&self) -> Option<[u8; 4]> {
        self.routine
    }
    pub fn command(&self) -> Option<(usize, usize, [u8; 36])> {
        self.command
    }
    pub(crate) fn parts(&self, waist: u8) -> Result<Vec<&Motion>> {
        if waist > 2 {
            return Err("Invalid combat waist".into());
        }
        let mut result = Vec::new();
        for part in 0..if waist == 0 { 2 } else { 3 } {
            let tag = [self.clip[0], self.clip[1], self.clip[2], b'0' + part];
            let clips = &self.bank.clips[if part == 2 { usize::from(waist) } else { 0 }];
            let mut matches = clips.iter().filter(|m| m.tag == tag);
            let found = matches.next().ok_or_else(|| {
                format!(
                    "Missing original combat clip {}",
                    String::from_utf8_lossy(&tag)
                )
            })?;
            if matches.next().is_some() {
                return Err("Duplicate original combat clip".into());
            }
            result.push(found);
        }
        Ok(result)
    }
}

pub struct Set {
    sources: [SourceFile; 3],
    stages: Vec<Stage>,
    off_hands: Vec<Stage>,
}
/// Owned unarmed (default model-0 main, battle ordinal 10) banks for the four
/// original-clip bodies: body, waist A and waist B parts.
const UNARMED: [(LookRace, [SourceFile; 3]); 8] = {
    const TARU: [SourceFile; 3] = [
        SourceFile {
            path: "ROM/51/24.DAT",
            bytes: 416576,
            sha256: "df433cc9b265a367007dfc600d7fa23cfbc152dcad86292ad463724dcc79e32b",
        },
        SourceFile {
            path: "ROM/51/30.DAT",
            bytes: 59504,
            sha256: "dbe14c3e2f4eac3e236f32e79a32f37b295c7b67223914fbcae9e14409397605",
        },
        SourceFile {
            path: "ROM/51/36.DAT",
            bytes: 59504,
            sha256: "dbe14c3e2f4eac3e236f32e79a32f37b295c7b67223914fbcae9e14409397605",
        },
    ];
    [
        (
            LookRace::HumeMale,
            [
                SourceFile {
                    path: "ROM/32/21.DAT",
                    bytes: 502688,
                    sha256: "ac2602aba6b2f63a542b8baa7fe340b8a5ede69ddcbdd7d943dc594217444e29",
                },
                SourceFile {
                    path: "ROM/32/30.DAT",
                    bytes: 60944,
                    sha256: "df7ed9b10d59dd6c9ab0c46182c6deecacdd5b34e6df2b43bad45d94715a5bc8",
                },
                SourceFile {
                    path: "ROM/32/39.DAT",
                    bytes: 58736,
                    sha256: "c9d155506109b43c44258a451371dbe75e00eb0957d186772d9d8ddcb4955c06",
                },
            ],
        ),
        (
            LookRace::HumeFemale,
            [
                SourceFile {
                    path: "ROM/36/124.DAT",
                    bytes: 518256,
                    sha256: "dc8a68c76b1f64d97e69a128a34ba002f9791f35c7c5fb9a11c2eff4c6a6703a",
                },
                SourceFile {
                    path: "ROM/37/4.DAT",
                    bytes: 49920,
                    sha256: "b3e07b758ba2349f1e96f5d9854f0858016cf05839a80af4e264a13424b79335",
                },
                SourceFile {
                    path: "ROM/37/12.DAT",
                    bytes: 73072,
                    sha256: "52a22f953c01e9a027d4b46e475d7bf7c07d2d86010608111f3732b5b7582cef",
                },
            ],
        ),
        (
            LookRace::ElvaanMale,
            [
                SourceFile {
                    path: "ROM/41/93.DAT",
                    bytes: 657232,
                    sha256: "1ac9ac64f1f4de38d9baf76c148e60bfd484d188036aa1e4f6593f7ad3a8910a",
                },
                SourceFile {
                    path: "ROM/41/103.DAT",
                    bytes: 79568,
                    sha256: "23cfeb6c68eb75f034c8557623b43e7f91c17044e33bcb315f8acd92f3c6139e",
                },
                SourceFile {
                    path: "ROM/41/113.DAT",
                    bytes: 71120,
                    sha256: "8aa7bdda837e757418dc7fdaf88cfa947f92317692fbe98b49260cb162071a6b",
                },
            ],
        ),
        (
            LookRace::ElvaanFemale,
            [
                SourceFile {
                    path: "ROM/46/62.DAT",
                    bytes: 533744,
                    sha256: "527a516c824165274e205682ff9daa18fc49eb4ed7e10ea8ef5e552f5118189a",
                },
                SourceFile {
                    path: "ROM/46/68.DAT",
                    bytes: 66064,
                    sha256: "7b34c498d596bc9b881fb9c3d33e3d5fe273b1c45c81050548f90bf67939dc3a",
                },
                SourceFile {
                    path: "ROM/46/74.DAT",
                    bytes: 64704,
                    sha256: "9bd0e4ee02dd24bc9e398c1c20885134fa2c5aec05e35319bcc874a451fad866",
                },
            ],
        ),
        (LookRace::TarutaruMale, TARU),
        (LookRace::TarutaruFemale, TARU),
        (
            LookRace::Mithra,
            [
                SourceFile {
                    path: "ROM/56/22.DAT",
                    bytes: 467504,
                    sha256: "9b4a17b076323f353b5ed5c3b0c2c06469b5702a14178dd427db1ba65aedb3bb",
                },
                SourceFile {
                    path: "ROM/56/31.DAT",
                    bytes: 77616,
                    sha256: "9bd116dc83d428c92acf222e02f82490b31a27faf7e8bc9b2ef148bda6692ba5",
                },
                SourceFile {
                    path: "ROM/56/40.DAT",
                    bytes: 84512,
                    sha256: "849ea9ba1aa29028e0ca95ddd33ecd017e86db05eb68c3ced230a3f853b5c01e",
                },
            ],
        ),
        (
            LookRace::Galka,
            [
                SourceFile {
                    path: "ROM/60/119.DAT",
                    bytes: 480176,
                    sha256: "c684d32e36a15141cac21b4233e943b7bc6328e08f3f4f203fde30261702bb18",
                },
                SourceFile {
                    path: "ROM/60/127.DAT",
                    bytes: 64224,
                    sha256: "9b09cdb7365ac339342f16bc5d51e19856bdd38b9bfc42e8cdce2e11f7725beb",
                },
                SourceFile {
                    path: "ROM/61/7.DAT",
                    bytes: 72160,
                    sha256: "4f8a513346477f2eb9409a82821e8b8b1bbf2ad6d2a07b47ee4c0588832a5703",
                },
            ],
        ),
    ]
};
/// Battle ordinal of the default (model 0) main-hand piece: bare hands.
pub const UNARMED_ANIMATION: (u8, u8) = (10, 0);

impl Set {
    pub fn load(root: &Path, race: LookRace, animation: (u8, u8)) -> Result<Self> {
        let sources = [
            source(race, animation.0, 0)?,
            source(race, animation.0, 1)?,
            source(race, animation.0, 2)?,
        ];
        Self::load_from(root, race, animation, sources, true)
    }
    /// The body's hand-to-hand bank: the lowest battle ordinal of its
    /// verified sources whose bank holds off-hand swings ([`Set::off_hands`];
    /// owned data: one ordinal per body, a different one per race). `None`
    /// when no bank of the body has them.
    pub fn load_hand_to_hand(root: &Path, race: LookRace) -> Result<Option<Self>> {
        let mut ordinals: Vec<u8> = SOURCES
            .lines()
            .filter(|s| !s.starts_with('#'))
            .filter_map(|line| {
                let f: Vec<_> = line.split('\t').collect();
                (f.len() == 6 && f[0].parse::<u8>().ok() == Some(race as u8) && f[2] == "0")
                    .then(|| f[1].parse::<u8>().ok())
                    .flatten()
            })
            .filter(|o| *o != UNARMED_ANIMATION.0)
            .collect();
        ordinals.sort_unstable();
        ordinals.dedup();
        for ordinal in ordinals {
            let set = Self::load(root, race, (ordinal, 0))?;
            if !set.off_hands.is_empty() {
                return Ok(Some(set));
            }
        }
        Ok(None)
    }
    /// The unarmed bank of an original-clip body, from its own pinned sources.
    pub fn load_unarmed(root: &Path, race: LookRace) -> Result<Self> {
        let sources = UNARMED
            .iter()
            .find(|(r, _)| *r == race)
            .map(|(_, s)| *s)
            .ok_or("No unarmed bank for this body")?;
        // Bare hands have no draw/stow clips; their routines are kept as
        // references, but only stance and swing parts are required.
        Self::load_from(root, race, UNARMED_ANIMATION, sources, false)
    }
    fn load_from(
        root: &Path,
        race: LookRace,
        animation: (u8, u8),
        sources: [SourceFile; 3],
        require_draw: bool,
    ) -> Result<Self> {
        if !(original_body::CANDIDATES.iter().any(|(r, _)| *r == race)
            || crate::original_presentation::SKELETONS
                .iter()
                .any(|(r, _)| *r == race))
            || animation.1 > 9
        {
            return Err("Unknown original combat identity/variant".into());
        }
        let dll = original_body::read_client(root).map(|(dll, _)| dll)?;
        let bank =
            pc_tables::motion_bank(&dll, MotionCategory::Battle).map_err(|e| e.to_string())?;
        let ids = bank
            .resources(race, animation.0.into())
            .map_err(|e| e.to_string())?;
        let tables = FileTables::open(root).map_err(|e| e.to_string())?;
        for (id, s) in ids.into_iter().zip(sources) {
            if tables
                .resolve(id.into())
                .is_none_or(|f| f.relative_path() != s.path)
            {
                return Err("Combat table/source mismatch".into());
            }
        }
        let bytes = sources
            .map(|s| rig_probe::read_source(root, s))
            .into_iter()
            .collect::<Result<Vec<_>>>()?;
        let clips = bytes
            .iter()
            .map(|b| formats::motion::collect(b).map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>>>()?;
        let bank = Arc::new(Bank {
            clips: clips.try_into().map_err(|_| "Incomplete combat bank")?,
        });
        let records = formats::rom::walk_chunks(&bytes[0]).map_err(|e| e.to_string())?;
        let programs = formats::effect::collect_type7_programs(&bytes[0], &records)
            .map_err(|e| e.to_string())?;
        let mut stages = vec![Stage {
            race,
            animation,
            kind: Kind::Stance,
            clip: *b"btl",
            routine: None,
            command: None,
            bank: Arc::clone(&bank),
        }];
        for (kind, name) in [
            (Kind::Draw, [b'i', b'n', b' ', b'0' + animation.1]),
            (Kind::Sheathe, [b'o', b'u', b't', b'0' + animation.1]),
            (Kind::Melee(0), *b"ati0"),
            (Kind::Melee(1), *b"ati1"),
            (Kind::Melee(2), *b"ati2"),
            (Kind::OffHand(0), *b"bti0"),
            (Kind::OffHand(1), *b"bti1"),
        ] {
            let matches: Vec<_> = programs.iter().filter(|(_, tag, _)| *tag == name).collect();
            // Off-hand swings are optional: most banks hold none.
            if matches.is_empty() && matches!(kind, Kind::OffHand(_)) {
                continue;
            }
            // Some unarmed banks hold fewer than three swings.
            if matches.is_empty() && !require_draw && matches!(kind, Kind::Melee(1 | 2)) {
                continue;
            }
            let stage = (|| -> Result<Stage> {
                if matches.len() != 1 {
                    return Err(format!(
                        "Missing/duplicate combat routine {}",
                        String::from_utf8_lossy(&name)
                    ));
                }
                let (offset, _, program) = matches[0];
                if [0, 2]
                    .into_iter()
                    .any(|p| program.sections[p].commands.iter().any(|c| c.opcode() == 5))
                {
                    return Err("Unexpected combat command section".into());
                }
                let commands: Vec<_> = program.sections[1]
                    .commands
                    .iter()
                    .filter(|c| c.opcode() == 5)
                    .collect();
                if commands.len() != 1 {
                    return Err("Unverified combat stage count".into());
                }
                let c = commands[0];
                let clip: [u8; 3] = c
                    .data
                    .get(4..7)
                    .ok_or("Truncated combat reference")?
                    .try_into()
                    .unwrap();
                let data = original_action::play_clip(c, clip)?;
                Ok(Stage {
                    race,
                    animation,
                    kind,
                    clip,
                    routine: Some(name),
                    command: Some((*offset, c.offset, data)),
                    bank: Arc::clone(&bank),
                })
            })();
            match stage {
                Ok(stage) => stages.push(stage),
                // An off-hand routine of another shape is left out.
                Err(_) if matches!(kind, Kind::OffHand(_)) => (),
                Err(e) => return Err(e),
            }
        }
        // Require the exact primary part pair before exposing any stage. Waist
        // availability/timing is checked against the requested outfit at sampling.
        // An off-hand swing whose part pair is missing is left out.
        let (off_hands, stages): (Vec<_>, Vec<_>) = stages
            .into_iter()
            .partition(|s| matches!(s.kind, Kind::OffHand(_)));
        let off_hands = off_hands
            .into_iter()
            .filter(|s| s.parts(0).is_ok())
            .collect();
        for stage in &stages {
            if require_draw || matches!(stage.kind, Kind::Stance | Kind::Melee(_)) {
                stage.parts(0)?;
            }
        }
        Ok(Self {
            sources,
            stages,
            off_hands,
        })
    }
    /// The bank's off-hand swing stages ([`Kind::OffHand`]) in routine
    /// order, each with its part pair; empty when the bank has none.
    pub fn off_hands(&self) -> &[Stage] {
        &self.off_hands
    }
    pub fn sources(&self) -> &[SourceFile; 3] {
        &self.sources
    }
    pub fn stages(&self) -> &[Stage] {
        &self.stages
    }
    /// A unique clip of a waist bank (1 = A, k = 0; 2 = B), by exact tag.
    pub(crate) fn waist_clip(&self, waist: usize, tag: [u8; 4]) -> Option<&Motion> {
        let clips = self.stages.first()?.bank.clips.get(waist)?;
        let mut matches = clips.iter().filter(|m| m.tag == tag);
        let found = matches.next()?;
        matches.next().is_none().then_some(found)
    }
    /// A unique body-part clip of this bank, by exact tag.
    pub(crate) fn clip(&self, tag: [u8; 4]) -> Option<&Motion> {
        let clips = &self.stages.first()?.bank.clips[0];
        let mut matches = clips.iter().filter(|m| m.tag == tag);
        let found = matches.next()?;
        matches.next().is_none().then_some(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn combat_parts_never_borrow_a_missing_or_ambiguous_waist() {
        fn motion(tag: [u8; 4]) -> Motion {
            Motion {
                tag,
                record_offset: 0,
                header_word: 0,
                frame_count: 2,
                timing: 1.,
                bones: Vec::new().into(),
            }
        }
        let mut stage = Stage {
            race: LookRace::TarutaruMale,
            animation: (0, 0),
            kind: Kind::Stance,
            clip: *b"btl",
            routine: None,
            command: None,
            bank: Arc::new(Bank {
                clips: [
                    vec![motion(*b"btl0"), motion(*b"btl1")],
                    vec![motion(*b"btl2")],
                    Vec::new(),
                ],
            }),
        };
        assert_eq!(stage.parts(0).unwrap().len(), 2);
        assert_eq!(stage.parts(1).unwrap().len(), 3);
        assert!(stage.parts(2).is_err());
        assert!(stage.parts(3).is_err());
        Arc::get_mut(&mut stage.bank).unwrap().clips[1].push(motion(*b"btl2"));
        assert!(stage.parts(1).is_err());
        assert!(stage.parts(0).is_ok());
        Arc::get_mut(&mut stage.bank).unwrap().clips[0].pop();
        assert!(stage.parts(0).is_err());
    }
    #[test]
    fn combat_manifest_is_unique_complete_and_rejects_unknown_identity() {
        let mut keys = std::collections::BTreeSet::new();
        for line in SOURCES.lines().filter(|s| !s.starts_with('#')) {
            let f: Vec<_> = line.split('\t').collect();
            let body: u8 = f[0].parse().unwrap();
            let ordinal: u8 = f[1].parse().unwrap();
            let part: usize = f[2].parse().unwrap();
            assert!((1..=8).contains(&body) && part < 3);
            assert!(keys.insert((body, ordinal, part)));
            assert_eq!(f[4].len(), 64);
        }
        for &(body, ordinal, _) in &keys {
            for part in 0..3 {
                assert!(keys.contains(&(body, ordinal, part)));
            }
        }
        assert!(source(LookRace::HumeMale, 0, 0).is_ok());
        assert!(source(LookRace::HumeMale, 30, 0).is_err());
        assert!(source(LookRace::TarutaruMale, 127, 0).is_err());
        assert!(source(LookRace::Mithra, 0, 3).is_err());
    }

    /// Owned data: every body has a battle bank with off-hand swing routines
    /// (`bti0`, `bti1`, the hand-to-hand bank), each with its part pair and
    /// a clip none of the bank's main-hand swings (`ati0..2`) plays; the
    /// bare-handed bank has none.
    #[test]
    fn owned_bodies_have_a_bank_with_off_hand_swings() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = Path::new(&root);
        for race in LookRace::ALL {
            assert!(Set::load_unarmed(root, race)
                .unwrap()
                .off_hands()
                .is_empty());
            let mut found = false;
            for class in 0..16 {
                let Ok(set) = Set::load(root, race, (class, 0)) else {
                    continue;
                };
                if set.off_hands().is_empty() {
                    continue;
                }
                found = true;
                let main: Vec<_> = set
                    .stages()
                    .iter()
                    .filter(|s| matches!(s.kind(), Kind::Melee(_)))
                    .map(Stage::clip)
                    .collect();
                for stage in set.off_hands() {
                    assert!(matches!(stage.kind(), Kind::OffHand(_)), "{race:?}");
                    assert!(!main.contains(&stage.clip()), "{race:?} {class}");
                    assert_eq!(stage.parts(0).unwrap().len(), 2);
                }
            }
            assert!(found, "{race:?}");
        }
    }
}
