//! Closed source assembly probes. No semantic maps, creation identities or
//! presentation capabilities are registered. Source SHA256 and decoded FNV
//! serve different purposes; neither numeric seam samples nor bounds prove
//! correct anatomy without separate native inspection.
use crate::character::{
    bind_pose, pose_mesh, sample_pose, sample_pose_clamped, AnimatedCharacter, CharacterError,
    CharacterRigFiles, Gesture, Locomotion,
};
use engine::mesh::{Bounds, MeshData};
use std::{
    collections::BTreeSet,
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Component, Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Candidate {
    Em99,
    Ef99,
    MithraRaw108,
    GalkaRaw107,
    /// Exact owned Tarutaru source assembly, deliberately not a sex/body label
    /// or gameplay identity.
    TaruRaw93,
    /// Source-fit experiment that substitutes the owned `5tf_` head record on
    /// the same rig/outfit; this is not a female body identity.
    TaruAlternateHeadRaw93,
}
impl Candidate {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "em_s99" => Ok(Self::Em99),
            "ef_s99" => Ok(Self::Ef99),
            "mit_raw108" => Ok(Self::MithraRaw108),
            "gal_raw107" => Ok(Self::GalkaRaw107),
            "tar_raw93" => Ok(Self::TaruRaw93),
            "tar_althead_raw93" => Ok(Self::TaruAlternateHeadRaw93),
            _ => Err("Unknown closed rig candidate".into()),
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Em99 => "em_s99",
            Self::Ef99 => "ef_s99",
            Self::MithraRaw108 => "mit_raw108",
            Self::GalkaRaw107 => "gal_raw107",
            Self::TaruRaw93 => "tar_raw93",
            Self::TaruAlternateHeadRaw93 => "tar_althead_raw93",
        }
    }
    fn bone_frame(self) -> u64 {
        match self {
            Self::Em99 => 0x0ab1ed6a5f27aa0f,
            Self::Ef99 => 0x6adc7cf0d2c781ef,
            Self::MithraRaw108 => 0x52fb90575bb5b917,
            Self::GalkaRaw107 => 0xb386f532ac1059d4,
            Self::TaruRaw93 => 0x960bfa785f021a59,
            Self::TaruAlternateHeadRaw93 => 0x960bfa785f021a59,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct SourceFile {
    pub path: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
}
const EM: [SourceFile; 7] = [
    SourceFile {
        path: "ROM/37/31.DAT",
        bytes: 2016880,
        sha256: "ef4b0c39af5abfcc23d15fb550855c7e9fcfd04c98608037e9b026c48b2d930f",
    },
    SourceFile {
        path: "ROM/37/32.DAT",
        bytes: 111952,
        sha256: "c6e406cde38c9babf5d72d7711f934387f6a9d8bd25b79731f280194ece0a511",
    },
    SourceFile {
        path: "ROM/37/48.DAT",
        bytes: 36256,
        sha256: "959b29e8f79470bf1319c8ab1e1446862f40976985cd7571bb9c802b2aba97b2",
    },
    SourceFile {
        path: "ROM/37/83.DAT",
        bytes: 57120,
        sha256: "3907658adaad42b4007503cc4890cd1d2a62b8b9d2f3b9efc2facd1fe5929631",
    },
    SourceFile {
        path: "ROM/37/127.DAT",
        bytes: 17040,
        sha256: "54aa214d030c4b81b4b747633bb10f34d85c59cbcf002ba764fe5bd5b1d1dac1",
    },
    SourceFile {
        path: "ROM/38/30.DAT",
        bytes: 24176,
        sha256: "e5c95684d1c2680682ebf90392c1904dcb7b74de0a6b3131fb98cca63f789356",
    },
    SourceFile {
        path: "ROM/38/61.DAT",
        bytes: 16464,
        sha256: "279526b82d9c3f27d239fc039df7beccd589e73ccde47479993b8f9020dd2fe4",
    },
];
const EF: [SourceFile; 7] = [
    SourceFile {
        path: "ROM/42/4.DAT",
        bytes: 1841056,
        sha256: "c60619b9246babe8c72ffa683956a8b075a1e2448cdf1dd59a8bccc3dad36cca",
    },
    SourceFile {
        path: "ROM/42/5.DAT",
        bytes: 89072,
        sha256: "23621444bcdeab0bbcf4ed427eb3a48fc69f76ae0d459674bbc3670729edee1b",
    },
    SourceFile {
        path: "ROM/42/21.DAT",
        bytes: 31616,
        sha256: "b793bbfd919e736a27c9f5e167de2a6d963fbbbace7b42d441ef84b33d405a1b",
    },
    SourceFile {
        path: "ROM/42/56.DAT",
        bytes: 57104,
        sha256: "c6247941467734f5aa49b94a56ee5699e6806a1f67f0d08109479cd0336bf88c",
    },
    SourceFile {
        path: "ROM/42/100.DAT",
        bytes: 16688,
        sha256: "15e429e0bc945b52acb363382b09400b9a38cc858842b7195295645861a8d37b",
    },
    SourceFile {
        path: "ROM/43/3.DAT",
        bytes: 24352,
        sha256: "85f51e2917d139eb6107f56d1f750bcf91dd562682739da0deba56a26c9e5993",
    },
    SourceFile {
        path: "ROM/43/34.DAT",
        bytes: 17392,
        sha256: "9fc3920b15ba69c3e66f46fe5f52c28ac334f7a2b08c0b2bfa6d1b69b0705bad",
    },
];
const MIT: [SourceFile; 7] = [
    SourceFile {
        path: "ROM/51/89.DAT",
        bytes: 1921856,
        sha256: "f71c0c2962e17d11f8301ddfe9b4d637473fbad91a0e913576a7ecc0f686cbd0",
    },
    SourceFile {
        path: "ROM/51/90.DAT",
        bytes: 123744,
        sha256: "db0f892605bf7018e72dc45380080641ec608b415497bbf6ad27fb44e82de53d",
    },
    SourceFile {
        path: "ROM/51/94.DAT",
        bytes: 32208,
        sha256: "241dcc6c3d970a69beb0d7010248a4caa44df8fb68f60662d7c6b9e26cfa9799",
    },
    SourceFile {
        path: "ROM/52/13.DAT",
        bytes: 52944,
        sha256: "1e24e20fb5b90729584fb365cc47f2baec403214f9d39b6aa941b8e41035027d",
    },
    SourceFile {
        path: "ROM/52/57.DAT",
        bytes: 17296,
        sha256: "290557ba94ab58a3271a691cdf3c274ce3c7527bdeeb5a703747fdde24707c9f",
    },
    SourceFile {
        path: "ROM/52/88.DAT",
        bytes: 26544,
        sha256: "73edc23d1cb0dfd017f7b9e25949ee695166fd2a6870211eccd3db7f4c3ea419",
    },
    SourceFile {
        path: "ROM/52/119.DAT",
        bytes: 16096,
        sha256: "a8bf05289157262f4ce422483e378c3ce7d9c11601573a6090a5b8584967df35",
    },
];
const GAL: [SourceFile; 7] = [
    SourceFile {
        path: "ROM/56/59.DAT",
        bytes: 2059024,
        sha256: "ba540b64a62cf82acec80b68c7a25de7ff69d0456dd2a57b4c4a0455dd03d53b",
    },
    SourceFile {
        path: "ROM/56/60.DAT",
        bytes: 135584,
        sha256: "e0b2a038f3ebc6c9bcaaf71b1a7f20c5d2899187568610dcba54d4f699961cb5",
    },
    SourceFile {
        path: "ROM/56/64.DAT",
        bytes: 30160,
        sha256: "2c71dc61524da15fb0faa5fd272d640e90494d0aacb00624311e47ffc35a2a09",
    },
    SourceFile {
        path: "ROM/56/111.DAT",
        bytes: 62640,
        sha256: "465dd95946d15d24d93d3e968d5050d96f12a24cf9eded7bca509dd32a70deaa",
    },
    SourceFile {
        path: "ROM/57/27.DAT",
        bytes: 16480,
        sha256: "31c5f80e0bb1123eab5c24868cca47daa44725544115abcfd8ba8247cb503386",
    },
    SourceFile {
        path: "ROM/57/58.DAT",
        bytes: 27328,
        sha256: "9677872628724e63378796a1d6c2ec16c5ae5bb8dc07b8625e4c3bfecbb795a6",
    },
    SourceFile {
        path: "ROM/57/89.DAT",
        bytes: 16848,
        sha256: "a3119ccbca9bf146a71c4034e80fc676434e107ab6d575701a97bdd287aaed21",
    },
];
const TAR: [SourceFile; 7] = [
    SourceFile {
        path: "ROM/46/93.DAT",
        bytes: 1_688_832,
        sha256: "dffa0952e66dce219250a6bb5be7cdb345075fd6abe0031eae01b95e65869f21",
    },
    SourceFile {
        path: "ROM/46/94.DAT",
        bytes: 92_384,
        sha256: "70936471a58a64377af6c9e8bf76d2b067d57877a9c0bca2586eaa8e2242bbbd",
    },
    SourceFile {
        path: "ROM/46/112.DAT",
        bytes: 41_488,
        sha256: "7d539b400740079d115030c1223a624e4d37b256298a819c24545204ae405276",
    },
    SourceFile {
        path: "ROM/47/17.DAT",
        bytes: 36_576,
        sha256: "c6d509a5e1aba81ef23bf23dfddd1c9d8b571626b46d159a3f26ed3db65c52f9",
    },
    SourceFile {
        path: "ROM/47/61.DAT",
        bytes: 8_832,
        sha256: "982b68ac4097cc74c0db08cdb23a0a3ec7bd37fe7b2350b6c92d89e475acad61",
    },
    SourceFile {
        path: "ROM/47/92.DAT",
        bytes: 17_584,
        sha256: "9a16c6d4d81287b58b2c5d15bad761adea75fca0dcbf030ef013eecbf1d362c2",
    },
    SourceFile {
        path: "ROM/47/123.DAT",
        bytes: 11_456,
        sha256: "5f40fee5c16020ee5a165d3d8ffced899c6aa491a6744369a270472fc9bc62ce",
    },
];
const TAR_ALT_HEAD: [SourceFile; 7] = [
    TAR[0],
    TAR[1],
    SourceFile {
        path: "ROM/51/55.DAT",
        bytes: 41_408,
        sha256: "3daad71b5929628520575031b7ece195cf050a039953b1019fd6454b5c2a10f6",
    },
    TAR[3],
    TAR[4],
    TAR[5],
    TAR[6],
];
pub fn files(candidate: Candidate) -> &'static [SourceFile; 7] {
    match candidate {
        Candidate::Em99 => &EM,
        Candidate::Ef99 => &EF,
        Candidate::MithraRaw108 => &MIT,
        Candidate::GalkaRaw107 => &GAL,
        Candidate::TaruRaw93 => &TAR,
        Candidate::TaruAlternateHeadRaw93 => &TAR_ALT_HEAD,
    }
}
#[derive(Clone, Copy)]
struct PartProof {
    header: [u16; 3],
    vertices: usize,
    faces: usize,
    palette: &'static [u16],
    binding_max: usize,
    texture: usize,
}
struct Spec {
    tag: [u8; 4],
    bones: usize,
    clips: usize,
    parts: &'static [[u8; 4]],
    images: [[u8; 16]; 5],
    closed: Option<&'static [PartProof]>,
    posed: Option<(usize, usize)>,
}
const MIT_PARTS: [PartProof; 7] = [
    PartProof {
        header: [1, 128, 1],
        vertices: 135,
        faces: 186,
        palette: &[38, 39, 40, 44, 45, 42, 43, 46, 47, 50, 49, 48],
        binding_max: 50,
        texture: 0,
    },
    PartProof {
        header: [1, 4480, 1],
        vertices: 192,
        faces: 294,
        palette: &[3, 38, 56, 71, 57, 72, 64, 79, 53, 68, 39, 37, 58, 73],
        binding_max: 79,
        texture: 1,
    },
    PartProof {
        header: [1, 128, 1],
        vertices: 24,
        faces: 29,
        palette: &[29, 30, 31, 32, 33, 34, 35],
        binding_max: 35,
        texture: 1,
    },
    PartProof {
        header: [1, 128, 1],
        vertices: 132,
        faces: 218,
        palette: &[57, 72, 58, 73, 60, 77, 61, 76, 62, 75],
        binding_max: 77,
        texture: 2,
    },
    PartProof {
        header: [1, 8576, 1],
        vertices: 75,
        faces: 129,
        palette: &[3, 5, 11, 7, 13, 6, 12],
        binding_max: 13,
        texture: 3,
    },
    PartProof {
        header: [1, 128, 0],
        vertices: 40,
        faces: 36,
        palette: &[5, 11],
        binding_max: 5,
        texture: 3,
    },
    PartProof {
        header: [1, 12672, 1],
        vertices: 85,
        faces: 140,
        palette: &[7, 13, 8, 14, 9, 15, 6, 12],
        binding_max: 15,
        texture: 4,
    },
];
const GAL_PARTS: [PartProof; 5] = [
    PartProof {
        header: [1, 128, 1],
        vertices: 113,
        faces: 167,
        palette: &[38, 40, 43, 42, 44, 39],
        binding_max: 44,
        texture: 0,
    },
    PartProof {
        header: [1, 4352, 1],
        vertices: 349,
        faces: 397,
        palette: &[
            3, 38, 78, 46, 37, 75, 61, 76, 45, 62, 49, 64, 51, 73, 60, 65, 52, 68, 55,
        ],
        binding_max: 78,
        texture: 1,
    },
    PartProof {
        header: [1, 128, 1],
        vertices: 118,
        faces: 191,
        palette: &[69, 58, 70, 57, 71, 56, 65, 52, 66, 53, 68, 55],
        binding_max: 71,
        texture: 2,
    },
    PartProof {
        header: [1, 8576, 1],
        vertices: 110,
        faces: 159,
        palette: &[3, 23, 21, 22, 19, 20, 13, 6, 14, 7, 15, 8],
        binding_max: 23,
        texture: 3,
    },
    PartProof {
        header: [1, 12672, 1],
        vertices: 78,
        faces: 146,
        palette: &[15, 8, 16, 9, 17, 10, 14, 7],
        binding_max: 17,
        texture: 4,
    },
];
const EM_PART_TAGS: [[u8; 4]; 6] = [*b"hh_h", *b"hf_h", *b"hh_b", *b"hh_g", *b"hh_l", *b"hh_f"];
const EF_PART_TAGS: [[u8; 4]; 5] = [*b"hh_h", *b"hh_b", *b"hh_g", *b"hh_l", *b"hh_f"];
const MIT_PART_TAGS: [[u8; 4]; 7] = [
    *b"hh_h", *b"hh_b", *b"hh_1", *b"hh_g", *b"hh_l", *b"hf_l", *b"hh_f",
];
const GAL_PART_TAGS: [[u8; 4]; 5] = [*b"hh_h", *b"hh_b", *b"hh_g", *b"hh_l", *b"hh_f"];
const TAR_PART_TAGS: [[u8; 4]; 5] = [*b"hh_h", *b"hh_b", *b"hh_g", *b"hh_l", *b"hh_f"];
const TAR_PARTS: [PartProof; 5] = [
    PartProof {
        header: [1, 128, 1],
        vertices: 269,
        faces: 389,
        palette: &[5, 6, 7, 9, 10, 11, 12, 13, 14, 17, 15, 16],
        binding_max: 17,
        texture: 0,
    },
    PartProof {
        header: [1, 4736, 1],
        vertices: 222,
        faces: 264,
        palette: &[5, 20, 34, 21, 35, 72, 89, 6, 4, 30, 43, 18, 32, 22, 36],
        binding_max: 89,
        texture: 1,
    },
    PartProof {
        header: [1, 128, 1],
        vertices: 73,
        faces: 133,
        palette: &[22, 36, 24, 38, 26, 40, 21, 35, 25, 39],
        binding_max: 40,
        texture: 2,
    },
    PartProof {
        header: [1, 8832, 1],
        vertices: 97,
        faces: 136,
        palette: &[72, 80, 75, 79, 74, 81, 76],
        binding_max: 81,
        texture: 3,
    },
    PartProof {
        header: [1, 12672, 1],
        vertices: 85,
        faces: 89,
        palette: &[80, 75, 81, 76, 82, 77, 79, 74],
        binding_max: 82,
        texture: 4,
    },
];
const TAR_ALT_HEAD_PARTS: [PartProof; 5] = [
    PartProof {
        header: [1, 128, 1],
        vertices: 278,
        faces: 383,
        palette: &[5, 6, 7, 9, 10, 11, 12, 13, 14, 17, 15, 16],
        binding_max: 17,
        texture: 0,
    },
    TAR_PARTS[1],
    TAR_PARTS[2],
    TAR_PARTS[3],
    TAR_PARTS[4],
];
fn spec(candidate: Candidate) -> Spec {
    match candidate {
        Candidate::Em99 => Spec {
            tag: *b"elv_",
            bones: 99,
            clips: 137,
            parts: &EM_PART_TAGS,
            images: [
                *b"tim     em_h71_1",
                *b"tim     em_ba1_1",
                *b"tim     em_ga1_1",
                *b"tim     em_la1_1",
                *b"tim     em_fa1_1",
            ],
            closed: None,
            posed: None,
        },
        Candidate::Ef99 => Spec {
            tag: *b"elv_",
            bones: 99,
            clips: 136,
            parts: &EF_PART_TAGS,
            images: [
                *b"tim     ef_h31_1",
                *b"tim     ef_ba1_1",
                *b"tim     ef_ga1_1",
                *b"tim     ef_la1_1",
                *b"tim     ef_fa1_1",
            ],
            closed: None,
            posed: None,
        },
        Candidate::MithraRaw108 => Spec {
            tag: *b"mit ",
            bones: 108,
            clips: 137,
            parts: &MIT_PART_TAGS,
            images: [
                *b"tim     mt_hed_1",
                *b"tim     mt_ba1_1",
                *b"tim     mt_ga1_1",
                *b"tim     mt_la1_1",
                *b"tim     mt_fa1_1",
            ],
            closed: Some(&MIT_PARTS),
            posed: Some((6084, 2028)),
        },
        Candidate::GalkaRaw107 => Spec {
            tag: *b"gal ",
            bones: 107,
            clips: 137,
            parts: &GAL_PART_TAGS,
            images: [
                *b"tim     gl_h_11_",
                *b"tim     gl_ba1_1",
                *b"tim     gl_ga1_1",
                *b"tim     gl_la1_1",
                *b"tim     gl_fa1_1",
            ],
            closed: Some(&GAL_PARTS),
            posed: Some((6360, 2120)),
        },
        Candidate::TaruRaw93 => Spec {
            tag: *b"tar ",
            bones: 93,
            clips: 139,
            parts: &TAR_PART_TAGS,
            images: [
                *b"tim     tl_h41_2",
                *b"tim     tr_b    ",
                *b"tim     tr_g    ",
                *b"tim     tr_l    ",
                *b"tim     tr_f    ",
            ],
            closed: Some(&TAR_PARTS),
            posed: None,
        },
        Candidate::TaruAlternateHeadRaw93 => Spec {
            tag: *b"tar ",
            bones: 93,
            clips: 139,
            parts: &TAR_PART_TAGS,
            images: [
                *b"tim     tl_h21_1",
                *b"tim     tr_b    ",
                *b"tim     tr_g    ",
                *b"tim     tr_l    ",
                *b"tim     tr_f    ",
            ],
            closed: Some(&TAR_ALT_HEAD_PARTS),
            posed: None,
        },
    }
}
/// Decoded records retain exact observed shape and palette metadata. Original
/// outer container tags remain bound by the full source SHA before/after load.
fn validate_closed_parts(
    parts: &[formats::skinned::CharacterMesh],
    spec: &Spec,
) -> Result<(), String> {
    let Some(expected) = spec.closed else {
        return Ok(());
    };
    if parts.len() != expected.len() {
        return Err("candidate closed part count mismatch".into());
    }
    for ((part, proof), tag) in parts.iter().zip(expected).zip(spec.parts) {
        if part.tag != *tag
            || part.header_words != proof.header
            || part.vertices.len() != proof.vertices
            || part.faces.len() != proof.faces
            || part.bone_palette.as_slice() != proof.palette
        {
            return Err("candidate closed mesh header/count/palette mismatch".into());
        }
        let mut maximum = None;
        for vertex in &part.vertices {
            if !(1..=2).contains(&vertex.influence_count) {
                return Err("candidate invalid influence count".into());
            }
            for raw in vertex.bindings.iter().take(vertex.influence_count as usize) {
                if !matches!(raw >> 14, 1 | 3) {
                    return Err("candidate unexpected packed binding kind".into());
                }
                for mirrored in [false, true] {
                    if mirrored && part.header_words[2] == 0 {
                        continue;
                    }
                    let index = if mirrored {
                        (raw >> 7) & 127
                    } else {
                        raw & 127
                    };
                    let bone = if part.header_words[1] & 0x80 != 0 {
                        *part
                            .bone_palette
                            .get(index as usize)
                            .ok_or("candidate binding outside palette")?
                            as usize
                    } else {
                        index as usize
                    };
                    if bone >= spec.bones {
                        return Err("candidate resolved binding outside rig".into());
                    }
                    maximum = Some(maximum.map_or(bone, |old: usize| old.max(bone)));
                }
            }
        }
        if maximum != Some(proof.binding_max) {
            return Err("candidate actual binding maximum mismatch".into());
        }
        let names: BTreeSet<_> = part.faces.iter().filter_map(|face| face.texture).collect();
        if names != BTreeSet::from([spec.images[proof.texture]]) {
            return Err("candidate closed face texture mismatch".into());
        }
    }
    Ok(())
}
const REQUIRED: [[u8; 4]; 10] = [
    *b"idl0", *b"idl1", *b"wlk0", *b"wlk1", *b"run0", *b"run1", *b"si10", *b"si11", *b"ded0",
    *b"ded1",
];

fn no_symlinks(path: &Path) -> Result<PathBuf, String> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| e.to_string())?
            .join(path)
    };
    let mut current = PathBuf::new();
    for component in absolute.components() {
        match crate::local_path::part(&component) {
            crate::local_path::Part::Refuse => return Err("Unsafe rig source path".into()),
            crate::local_path::Part::Drive => {
                current.push(component);
                continue;
            }
            crate::local_path::Part::Inspect => {}
        }
        current.push(component);
        if fs::symlink_metadata(&current)
            .map_err(|e| e.to_string())?
            .file_type()
            .is_symlink()
        {
            return Err("Symlink rig source refused".into());
        }
    }
    absolute.canonicalize().map_err(|e| e.to_string())
}
fn same_object(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    if a.file_type() != b.file_type() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        a.dev() == b.dev() && a.ino() == b.ino()
    }
    #[cfg(not(unix))]
    {
        matches!((a.created(),b.created()),(Ok(a),Ok(b)) if a==b)
    }
}
fn unchanged_file(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    let same = same_object(a, b)
        && a.len() == b.len()
        && matches!((a.modified(),b.modified()),(Ok(a),Ok(b)) if a==b);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        same && a.ctime() == b.ctime() && a.ctime_nsec() == b.ctime_nsec()
    }
    #[cfg(not(unix))]
    {
        same
    }
}
fn verify_handle(file: &fs::File, path: &Path, identity: &fs::Metadata) -> Result<(), String> {
    if !same_object(identity, &file.metadata().map_err(|e| e.to_string())?)
        || no_symlinks(path)? != path
        || !same_object(
            identity,
            &fs::symlink_metadata(path).map_err(|e| e.to_string())?,
        )
    {
        return Err("Rig source identity changed".into());
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        if fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))
            .map_err(|e| e.to_string())?
            != path
        {
            return Err("Opened rig descriptor moved".into());
        }
    }
    Ok(())
}
/// A handle on a folder, to pin its identity. Windows opens a folder only
/// when asked for one (FILE_FLAG_BACKUP_SEMANTICS); a plain open is refused.
fn open_dir(path: &Path) -> std::io::Result<fs::File> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        fs::OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)
    }
    #[cfg(not(windows))]
    {
        fs::File::open(path)
    }
}
struct RootProof {
    path: PathBuf,
    file: fs::File,
    identity: fs::Metadata,
}
impl RootProof {
    fn open(path: &Path) -> Result<Self, String> {
        // Check the caller's ORIGINAL components before canonicalization.
        let path = no_symlinks(path)?;
        let identity = fs::metadata(&path).map_err(|e| e.to_string())?;
        if !identity.is_dir() {
            return Err("Owned rig root must be a directory".into());
        }
        let file = open_dir(&path).map_err(|e| e.to_string())?;
        let root = Self {
            path,
            file,
            identity,
        };
        root.verify()?;
        Ok(root)
    }
    fn verify(&self) -> Result<(), String> {
        verify_handle(&self.file, &self.path, &self.identity)
    }
    fn pinned(&self, relative: &str) -> PathBuf {
        #[cfg(target_os = "linux")]
        {
            use std::os::fd::AsRawFd;
            PathBuf::from(format!("/proc/self/fd/{}", self.file.as_raw_fd())).join(relative)
        }
        #[cfg(not(target_os = "linux"))]
        {
            self.path.join(relative)
        }
    }
}
struct SourceProof {
    source: SourceFile,
    path: PathBuf,
    file: fs::File,
    identity: fs::Metadata,
}
impl SourceProof {
    fn open(root: &RootProof, source: SourceFile) -> Result<Self, String> {
        if source.bytes == 0
            || source.bytes > SOURCE_BOUND
            || Path::new(source.path)
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err("Invalid bounded closed source definition".into());
        }
        root.verify()?;
        let path = no_symlinks(&root.path.join(source.path))?;
        if !path.starts_with(&root.path) {
            return Err("Rig source escaped owned root".into());
        }
        let metadata = fs::metadata(&path).map_err(|e| e.to_string())?;
        if !metadata.is_file() || metadata.len() == 0 || metadata.len() > SOURCE_BOUND {
            return Err(format!(
                "Rig source missing or out of bounds: {}",
                source.path
            ));
        }
        let file = fs::File::open(root.pinned(source.path)).map_err(|e| e.to_string())?;
        let proof = Self {
            source,
            path,
            file,
            identity: metadata,
        };
        proof.verify(root)?;
        Ok(proof)
    }
    fn verify(&self, root: &RootProof) -> Result<(), String> {
        root.verify()?;
        verify_handle(&self.file, &self.path, &self.identity)?;
        if !unchanged_file(
            &self.identity,
            &self.file.metadata().map_err(|e| e.to_string())?,
        ) || !unchanged_file(
            &self.identity,
            &fs::metadata(&self.path).map_err(|e| e.to_string())?,
        ) {
            return Err("Rig source contents/metadata changed".into());
        }
        Ok(())
    }
    fn hash(&mut self, root: &RootProof) -> Result<(), String> {
        self.read_verified(root).map(|_| ())
    }
    /// The file's bytes, read while it provably does not change. A file
    /// whose bytes differ from the reference client's pin is read as the
    /// install has it (another client version) and reported once
    /// ([`report_changed`]); the decoders after this validate its contents.
    fn read_verified(&mut self, root: &RootProof) -> Result<Vec<u8>, String> {
        self.verify(root)?;
        self.file
            .seek(SeekFrom::Start(0))
            .map_err(|e| e.to_string())?;
        let len = self.identity.len();
        let mut bytes = Vec::with_capacity(len as usize + 1);
        (&self.file)
            .take(len + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        self.verify(root)?;
        if bytes.len() as u64 != len {
            return Err(format!("Rig source extent changed: {}", self.source.path));
        }
        if !self.source.matches(&bytes)? {
            report_changed(self.source.path);
        }
        self.verify(root)?;
        Ok(bytes)
    }
}

/// The largest source file a bake reads (the largest pinned one is under
/// 8 MiB; a later client's may be a little larger).
const SOURCE_BOUND: u64 = 16 * 1024 * 1024;

impl SourceFile {
    /// Whether `bytes` are the reference client's file this pin names.
    pub(crate) fn matches(&self, bytes: &[u8]) -> Result<bool, String> {
        Ok(bytes.len() as u64 == self.bytes && sha256(bytes)? == self.sha256)
    }
}

/// Reports, once per path and process, a source file that differs from the
/// reference client's: a `compat` row the builder collects.
fn report_changed(path: &str) {
    static SEEN: std::sync::Mutex<std::collections::BTreeSet<String>> =
        std::sync::Mutex::new(std::collections::BTreeSet::new());
    let first = SEEN
        .lock()
        .map(|mut seen| seen.insert(path.to_string()))
        .unwrap_or(true);
    if first {
        eprintln!(
            "{}",
            formats::client_profile::compat_line(
                "source file",
                path,
                formats::client_profile::CompatStatus::Resolved,
                "differs from the reference client's; the install's own is used",
            )
        );
    }
}
/// Reuse the closed, bounded, hash-checked source reader for original-table
/// diagnostics. This grants no appearance or animation capability.
///
///
/// The pin names the reference client's file; another client's (other bytes
/// at the same path) is read as the install has it, with a `compat` row
/// (`SourceProof::read_verified`).
pub(crate) fn read_source(root: &Path, source: SourceFile) -> Result<Vec<u8>, String> {
    let proof = RootProof::open(root)?;
    if source.bytes > SOURCE_BOUND {
        return Err("Original mapping source exceeds bound".into());
    }
    SourceProof::open(&proof, source)?.read_verified(&proof)
}
/// A file the install's own tables name and no manifest pins, as the install
/// has it (its size bounded, inside the install). The caller's decoder
/// validates what it holds.
pub(crate) fn read_installed(root: &Path, relative: &str) -> Result<Vec<u8>, String> {
    if relative.is_empty()
        || Path::new(relative)
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err("Invalid installed source path".into());
    }
    let root = RootProof::open(root)?;
    let path = no_symlinks(&root.path.join(relative))?;
    if !path.starts_with(&root.path) {
        return Err("Installed source escaped its root".into());
    }
    let extent = fs::metadata(&path).map_err(|e| e.to_string())?;
    if !extent.is_file() || extent.len() > SOURCE_BOUND {
        return Err("Installed source exceeds its bound".into());
    }
    let mut bytes = Vec::with_capacity(extent.len() as usize);
    fs::File::open(root.pinned(relative))
        .map_err(|e| e.to_string())?
        .take(SOURCE_BOUND + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 != extent.len() {
        return Err("Installed source changed while it was read".into());
    }
    Ok(bytes)
}
/// Observe a newly resolved original resource for research. Unlike read_source,
/// this records its hash rather than granting trust in an expected source hash.
/// It must never be used for gameplay admission or closed asset recipes, with
/// one exception: the client binary, which `original_body::read_client`
/// admits by its own tables because every client version differs.
pub(crate) fn observe_source(root: &Path, relative: &str) -> Result<(Vec<u8>, String), String> {
    if relative.is_empty()
        || Path::new(relative)
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err("Invalid research source path".into());
    }
    let root = RootProof::open(root)?;
    let path = no_symlinks(&root.path.join(relative))?;
    if !path.starts_with(&root.path) {
        return Err("Research source escaped owned root".into());
    }
    let identity = fs::metadata(&path).map_err(|e| e.to_string())?;
    if !identity.is_file() || identity.len() > 8 * 1024 * 1024 {
        return Err("Research source exceeds file bound".into());
    }
    let file = fs::File::open(root.pinned(relative)).map_err(|e| e.to_string())?;
    let verify = || -> Result<(), String> {
        root.verify()?;
        verify_handle(&file, &path, &identity)?;
        if !unchanged_file(&identity, &file.metadata().map_err(|e| e.to_string())?)
            || !unchanged_file(&identity, &fs::metadata(&path).map_err(|e| e.to_string())?)
        {
            return Err("Research source changed during observation".into());
        }
        Ok(())
    };
    verify()?;
    let mut bytes = Vec::with_capacity(identity.len() as usize);
    (&file)
        .take(identity.len() + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    verify()?;
    if bytes.len() as u64 != identity.len() {
        return Err("Research source extent changed".into());
    }
    let hash = sha256(&bytes)?;
    verify()?;
    Ok((bytes, hash))
}
/// Lowercase hex SHA-256, computed in process (the crate's FIPS-checked
/// implementation) so no platform hashing utility is needed.
fn sha256(bytes: &[u8]) -> Result<String, String> {
    Ok(crate::external_decode::hex(
        &crate::external_decode::sha256(bytes),
    ))
}
/// Verify all original paths, pinned source objects and exact SHA256 extents
/// before AND after the ordinary bounded rig loader. No recipes or hash-tool
/// overrides are accepted. Retained handles reject source/root substitution.
pub fn load_owned(root: &Path, candidate: Candidate) -> Result<AnimatedCharacter, String> {
    let root = RootProof::open(root)?;
    let sources = files(candidate);
    if sources.iter().map(|s| s.bytes).sum::<u64>() > 2 * SOURCE_BOUND {
        return Err("Rig source aggregate exceeds bound".into());
    }
    let mut proven = Vec::new();
    for source in sources {
        let mut source = SourceProof::open(&root, *source)?;
        source.hash(&root)?;
        proven.push(source);
    }
    root.verify()?;
    let character = AnimatedCharacter::load_rig(
        &root.path,
        CharacterRigFiles {
            skeleton: sources[0].path,
            motions: &[sources[0].path, sources[1].path],
            parts: &[
                sources[2].path,
                sources[3].path,
                sources[4].path,
                sources[5].path,
                sources[6].path,
            ],
        },
    )
    .map_err(|e| e.to_string())?;
    for source in &mut proven {
        source.hash(&root)?;
    }
    root.verify()?;
    audit(candidate, &character)?;
    Ok(character)
}

pub fn bind_mesh(character: &AnimatedCharacter) -> Result<MeshData, CharacterError> {
    pose_mesh(&character.parts, &bind_pose(&character.skeleton)?)
}

#[derive(Debug)]
pub struct Sample {
    pub state: Locomotion,
    pub frame: f32,
    pub bounds: Bounds,
    /// Largest absolute departure of output normal length from one.
    pub normal_length_error: f32,
}

/// One nearest pair from at most64 evenly spaced expanded vertices per part.
/// This is a sparse point-distance diagnostic, NOT a boundary/seam topology
/// test. Overlaps and nonadjacent parts may be intentional. Distances use the
/// engine's existing presentation units; no retail physical scale is inferred.
#[derive(Debug)]
pub struct SeamSample {
    pub part_a: usize,
    pub part_b: usize,
    pub sampled_a: usize,
    pub sampled_b: usize,
    pub bind_distance: f32,
    /// Track the SAME bind-selected point pair through the audited frames.
    pub max_sampled_distance: f32,
    pub min_sampled_distance: f32,
    vertex_a: usize,
    vertex_b: usize,
}

#[derive(Debug)]
pub struct Report {
    pub candidate: Candidate,
    pub bone_frame: u64,
    /// Canonical decoded bundle FNV fingerprint; not cryptographic provenance.
    pub identity: u64,
    pub bone_count: usize,
    pub part_count: usize,
    pub clip_count: usize,
    pub image_count: usize,
    pub source_vertex_count: usize,
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub bind_bounds: Bounds,
    /// Start, half-frame interpolation, middle and end for each state.
    pub samples: Vec<Sample>,
    pub downed_terminal_clamped: bool,
    pub seams: Vec<SeamSample>,
}

fn checked_mesh(mesh: &MeshData) -> Result<(Bounds, f32), String> {
    if mesh.vertices.is_empty() || mesh.indices.is_empty() || !mesh.indices.len().is_multiple_of(3)
    {
        return Err("candidate empty/nontriangle mesh".into());
    }
    if mesh
        .indices
        .iter()
        .any(|i| *i as usize >= mesh.vertices.len())
    {
        return Err("candidate mesh index outside vertices".into());
    }
    let mut bounds = Bounds::empty();
    let mut error = 0.0f32;
    for v in &mesh.vertices {
        if !v
            .position
            .iter()
            .chain(&v.normal)
            .chain(&v.color)
            .all(|v| v.is_finite())
        {
            return Err("candidate nonfinite posed mesh".into());
        }
        let length = glam::Vec3::from_array(v.normal).length();
        if !(0.999..=1.001).contains(&length) {
            return Err("candidate degenerate/unnormalized output normal".into());
        }
        error = error.max((length - 1.).abs());
        bounds.extend(v.position);
    }
    Ok((bounds, error))
}

fn distance(mesh: &MeshData, a: usize, b: usize) -> f32 {
    (glam::Vec3::from_array(mesh.vertices[a].position)
        - glam::Vec3::from_array(mesh.vertices[b].position))
    .length()
}

fn seam_candidates(mesh: &MeshData, ranges: &[std::ops::Range<usize>]) -> Vec<SeamSample> {
    let mut out = Vec::new();
    for (a, ra) in ranges.iter().enumerate() {
        let sa: Vec<_> = ra.clone().step_by(ra.len().div_ceil(64).max(1)).collect();
        for (b, rb) in ranges.iter().enumerate().skip(a + 1) {
            let sb: Vec<_> = rb.clone().step_by(rb.len().div_ceil(64).max(1)).collect();
            let mut best = (f32::INFINITY, 0, 0);
            for &i in &sa {
                for &j in &sb {
                    let d = distance(mesh, i, j);
                    if d < best.0 {
                        best = (d, i, j);
                    }
                }
            }
            if best.0.is_finite() {
                out.push(SeamSample {
                    part_a: a,
                    part_b: b,
                    sampled_a: sa.len(),
                    sampled_b: sb.len(),
                    bind_distance: best.0,
                    max_sampled_distance: best.0,
                    min_sampled_distance: best.0,
                    vertex_a: best.1,
                    vertex_b: best.2,
                });
            }
        }
    }
    out
}

fn frame_fingerprint(character: &AnimatedCharacter) -> u64 {
    let mut bytes = b"ffxi-calibrated-joints-v1\0".to_vec();
    bytes.extend_from_slice(&(character.skeleton.bones.len() as u32).to_le_bytes());
    for bone in &character.skeleton.bones {
        bytes.extend_from_slice(&[bone.parent, bone.flags]);
        for value in bone.rotation.iter().chain(&bone.translation) {
            bytes.extend_from_slice(&value.to_bits().to_le_bytes());
        }
    }
    world_core::area::fingerprint(&bytes)
}
fn validate_clips(clips: &[formats::motion::Motion], bone_count: usize) -> Result<(), String> {
    let mut tags = BTreeSet::new();
    for clip in clips {
        if !tags.insert(clip.tag)
            || clip.frame_count == 0
            || clip.bones.is_empty()
            || clip.bones.len() > bone_count
            || !clip.timing.is_finite()
            || clip.timing <= 0.
        {
            return Err("duplicate/invalid candidate motion".into());
        }
        let mut bones = BTreeSet::new();
        for bone in &clip.bones {
            if bone.bone_index as usize >= bone_count || !bones.insert(bone.bone_index) {
                return Err("candidate motion bone outside rig/duplicated".into());
            }
            for track in bone
                .rotation
                .iter()
                .chain(&bone.translation)
                .chain(&bone.scale)
            {
                if !track.constant.is_finite()
                    || track.samples.iter().any(|v| !v.is_finite())
                    || if track.reference == 0 || track.reference == 0x80000000 {
                        !track.samples.is_empty()
                    } else {
                        track.samples.len() != usize::from(clip.frame_count)
                    }
                {
                    return Err("candidate invalid motion sample array".into());
                }
            }
        }
    }
    if REQUIRED.iter().any(|tag| !tags.contains(tag)) {
        return Err("candidate missing required clip".into());
    }
    Ok(())
}

/// One compat line for a body whose decoded shape differs from the
/// reference client's (a client that revised it): it is still validated
/// below and used.
fn report_shape(candidate: Candidate, what: &str) {
    static SEEN: std::sync::Mutex<BTreeSet<String>> = std::sync::Mutex::new(BTreeSet::new());
    let key = format!("{candidate:?} {what}");
    if !SEEN.lock().unwrap_or_else(|e| e.into_inner()).insert(key) {
        return;
    }
    eprintln!(
        "{}",
        formats::client_profile::compat_line(
            "body",
            &format!("{candidate:?}"),
            formats::client_profile::CompatStatus::Resolved,
            &format!("{what} differs from the reference client's; validated and used"),
        )
    );
}

pub fn audit(candidate: Candidate, character: &AnimatedCharacter) -> Result<Report, String> {
    let bone_frame = frame_fingerprint(character);
    let mut expected = spec(candidate);
    if character.skeleton.bones.len() != expected.bones
        || bone_frame != candidate.bone_frame()
        || character.clips.len() != expected.clips
    {
        report_shape(candidate, "skeleton frame, bone or clip count");
        expected.bones = character.skeleton.bones.len();
    }
    if character.skeleton.tag != expected.tag
        || character.skeleton.bones.is_empty()
        || !character
            .parts
            .iter()
            .map(|p| p.tag)
            .eq(expected.parts.iter().copied())
        || character.clips.is_empty()
        || character.images.is_empty()
        || character.alternate_surface.is_some()
    {
        return Err(format!(
            "Unknown closed rig candidate layout/frame (tag {:?}, {} bones, candidate frame {:016x}, observed frame {:016x}, parts {:?}, clips {}, images {}, alternate {})",
            character.skeleton.tag, character.skeleton.bones.len(), candidate.bone_frame(), bone_frame,
            character.parts.iter().map(|p| p.tag).collect::<Vec<_>>(), character.clips.len(), character.images.len(), character.alternate_surface.is_some()
        ));
    }
    validate_clips(&character.clips, expected.bones)?;
    if validate_closed_parts(&character.parts, &expected).is_err() {
        report_shape(candidate, "mesh part shapes");
    }
    if matches!(
        candidate,
        Candidate::MithraRaw108
            | Candidate::GalkaRaw107
            | Candidate::TaruRaw93
            | Candidate::TaruAlternateHeadRaw93
    ) {
        // Stage A observes the actual assembled candidate while ensuring no
        // existing semantic map can silently authorize its unrelated frame.
        let rejected = [
            character.calibration_identity().is_err(),
            character
                .hand_attachment(Locomotion::Idle, 0., None)
                .is_err(),
            character
                .mesh_with_gesture(Locomotion::Idle, 0., Some((Gesture::Wave, 0.5)))
                .is_err(),
        ];
        if rejected.into_iter().any(|refused| !refused) {
            return Err(
                "Uncalibrated raw candidate unexpectedly admits semantic presentation".into(),
            );
        }
    }

    for part in &character.parts {
        if part.vertices.is_empty() || part.faces.is_empty() {
            return Err("candidate empty part".into());
        }
        if part
            .bone_palette
            .iter()
            .any(|index| *index as usize >= expected.bones)
        {
            return Err("candidate palette bone outside rig".into());
        }
        for vertex in &part.vertices {
            if vertex
                .bindings
                .iter()
                .take(usize::from(vertex.influence_count.min(2)))
                .any(|binding| !matches!(binding >> 14, 1 | 3))
            {
                return Err("candidate unexpected packed binding kind".into());
            }
            if !(1..=2).contains(&vertex.influence_count)
                || vertex
                    .positions
                    .iter()
                    .flatten()
                    .chain(vertex.normals.iter().flatten())
                    .chain(&vertex.weights)
                    .any(|v| !v.is_finite())
                || vertex.weights.iter().any(|w| !(0. ..=1.).contains(w))
                || (vertex.weights.iter().sum::<f32>() - 1.).abs() > 0.0001
            {
                return Err("candidate invalid raw skin vertex/weights".into());
            }
        }
    }
    let names = expected.images;
    let dimensions = if matches!(
        candidate,
        Candidate::TaruRaw93 | Candidate::TaruAlternateHeadRaw93
    ) {
        [(128, 128), (128, 128), (32, 32), (128, 64), (64, 64)]
    } else {
        [(128, 128), (128, 256), (64, 64), (128, 128), (128, 64)]
    };
    if character.images.len() != names.len()
        || character
            .images
            .iter()
            .zip(names.iter().zip(dimensions))
            .any(|((name, image), (expected, dimensions))| {
                name != expected || (image.width, image.height) != dimensions
            })
    {
        report_shape(candidate, "texture names or sizes");
    }
    let mut images = BTreeSet::new();
    for (name, image) in &character.images {
        let expected = u64::from(image.width) * u64::from(image.height) * 4;
        if !images.insert(*name)
            || image.width == 0
            || image.height == 0
            || image.pixels.len() as u64 != expected
        {
            return Err("candidate invalid/duplicate image".into());
        }
    }
    // Raw material blocks remain opaque bytes, not an invented float layout.
    // Validate all actual renderer material fields and texture references.
    let surface = character.surface().map_err(|e| e.to_string())?;
    for v in &surface.vertices {
        if !v.uv.iter().all(|v| v.is_finite())
            || !v.alpha_cutoff.is_finite()
            || !(0. ..=1.).contains(&v.alpha_cutoff)
            || !v.alpha_mode.valid()
            || v.layer as usize >= surface.images.len()
        {
            return Err("candidate invalid surface UV/material/layer".into());
        }
    }
    let bind = bind_mesh(character).map_err(|e| e.to_string())?;
    let (bind_bounds, _) = checked_mesh(&bind)?;
    if expected
        .posed
        .is_some_and(|counts| counts != (bind.vertices.len(), bind.triangle_count()))
    {
        report_shape(candidate, "posed topology");
    }
    if surface.vertices.len() != bind.vertices.len() {
        return Err("candidate mesh/surface mismatch".into());
    }
    let mut start = 0;
    let ranges: Vec<_> = character
        .parts
        .iter()
        .map(|part| {
            let count = part.faces.len() * 3 * if part.header_words[2] == 1 { 2 } else { 1 };
            let range = start..start + count;
            start += count;
            range
        })
        .collect();
    let mut seams = seam_candidates(&bind, &ranges);
    let mut samples = Vec::new();
    for state in [
        Locomotion::Idle,
        Locomotion::Walk,
        Locomotion::Run,
        Locomotion::Rest,
        Locomotion::Downed,
    ] {
        let end = character.period(state).map_err(|e| e.to_string())?;
        let required = match state {
            Locomotion::Idle => [*b"idl0", *b"idl1"],
            Locomotion::Walk => [*b"wlk0", *b"wlk1"],
            Locomotion::Run => [*b"run0", *b"run1"],
            Locomotion::Rest => [*b"si10", *b"si11"],
            Locomotion::Downed => [*b"ded0", *b"ded1"],
            Locomotion::Back => [*b"mvb0", *b"mvb1"],
            Locomotion::Left => [*b"mvl0", *b"mvl1"],
            Locomotion::Right => [*b"mvr0", *b"mvr1"],
        };
        let clips: Vec<_> = required
            .iter()
            .map(|tag| character.clips.iter().find(|c| c.tag == *tag).unwrap())
            .collect();
        for frame in [0., 0.5, end * 0.5, end] {
            let pose = if state == Locomotion::Downed {
                sample_pose_clamped(&character.skeleton, &clips, frame)
            } else {
                sample_pose(&character.skeleton, &clips, frame)
            }
            .map_err(|e| e.to_string())?;
            if pose.iter().any(|m| !m.is_finite()) {
                return Err("candidate nonfinite joint matrix".into());
            }
            let mesh = character.mesh(state, frame).map_err(|e| e.to_string())?;
            let (bounds, normal_length_error) = checked_mesh(&mesh)?;
            if character.mesh(state, frame).map_err(|e| e.to_string())? != mesh {
                return Err("candidate repeated pose changed".into());
            }
            for seam in &mut seams {
                let d = distance(&mesh, seam.vertex_a, seam.vertex_b);
                seam.max_sampled_distance = seam.max_sampled_distance.max(d);
                seam.min_sampled_distance = seam.min_sampled_distance.min(d);
            }
            samples.push(Sample {
                state,
                frame,
                bounds,
                normal_length_error,
            });
        }
    }
    let end = character
        .period(Locomotion::Downed)
        .map_err(|e| e.to_string())?;
    let terminal = character
        .mesh(Locomotion::Downed, end)
        .map_err(|e| e.to_string())?;
    let held = character
        .mesh(Locomotion::Downed, end + 100.)
        .map_err(|e| e.to_string())?;
    if terminal != held {
        return Err("candidate downed terminal does not clamp".into());
    }
    Ok(Report {
        candidate,
        bone_frame,
        identity: character.identity()?,
        bone_count: character.skeleton.bones.len(),
        part_count: character.parts.len(),
        clip_count: character.clips.len(),
        image_count: character.images.len(),
        source_vertex_count: character.parts.iter().map(|p| p.vertices.len()).sum(),
        vertex_count: bind.vertices.len(),
        triangle_count: bind.triangle_count(),
        bind_bounds,
        samples,
        downed_terminal_clamped: true,
        seams,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use formats::motion::{BoneTracks, Motion, Track};
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            // Canonicalize the OS temp base: on macOS /var is a symlink, which
            // the symlink-refusing source checks under test would reject.
            let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "ffxi-rig-probe-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    const ABC: SourceFile = SourceFile {
        path: "asset",
        bytes: 3,
        sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    };
    #[test]
    fn original_motion_observation_is_bounded_and_does_not_grant_source_trust() {
        let dir = Temp::new();
        fs::write(dir.0.join("asset"), b"abc").unwrap();
        let (bytes, hash) = observe_source(&dir.0, "asset").unwrap();
        assert_eq!(bytes, b"abc");
        assert_eq!(hash, ABC.sha256);
        for path in ["", "../asset", "/asset", "missing"] {
            assert!(observe_source(&dir.0, path).is_err());
        }
        fs::write(dir.0.join("asset"), b"changed").unwrap();
        assert_ne!(observe_source(&dir.0, "asset").unwrap().1, ABC.sha256);
        // Another client's file reads as the install has it.
        assert_eq!(read_source(&dir.0, ABC).unwrap(), b"changed");
        fs::File::create(dir.0.join("oversize"))
            .unwrap()
            .set_len(8 * 1024 * 1024 + 1)
            .unwrap();
        assert!(observe_source(&dir.0, "oversize").is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(dir.0.join("asset"), dir.0.join("link")).unwrap();
            assert!(observe_source(&dir.0, "link").is_err());
        }
    }
    #[test]
    fn rig_probe_source_reads_another_client_but_not_a_substitution() {
        let dir = Temp::new();
        fs::write(dir.0.join("asset"), b"abc").unwrap();
        let root = RootProof::open(&dir.0).unwrap();
        let mut proof = SourceProof::open(&root, ABC).unwrap();
        assert_eq!(proof.read_verified(&root).unwrap(), b"abc");
        assert!(ABC.matches(b"abc").unwrap());
        // Another client's file (other bytes or size than the reference
        // pin) is read as the install has it; the pin only observes it.
        let other = SourceFile {
            sha256: "0000000000000000000000000000000000000000000000000000000000000000",
            bytes: 4,
            ..ABC
        };
        let mut wrong = SourceProof::open(&root, other).unwrap();
        assert_eq!(wrong.read_verified(&root).unwrap(), b"abc");
        assert!(!other.matches(b"abc").unwrap());
        fs::write(dir.0.join("empty"), b"").unwrap();
        assert!(SourceProof::open(
            &root,
            SourceFile {
                path: "empty",
                ..ABC
            }
        )
        .is_err());
        assert!(SourceProof::open(
            &root,
            SourceFile {
                path: "../asset",
                ..ABC
            }
        )
        .is_err());
        fs::rename(dir.0.join("asset"), dir.0.join("retained")).unwrap();
        fs::write(dir.0.join("asset"), b"abc").unwrap();
        assert!(
            proof.hash(&root).is_err(),
            "same bytes at replacement inode must reject"
        );
        // A folder with open handles inside it cannot be renamed on
        // Windows, so a moved root cannot arise there.
        if cfg!(windows) {
            return;
        }
        let root_parent = dir.0.parent().unwrap();
        let moved = root_parent.join(format!(
            "ffxi-rig-probe-moved-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::rename(&dir.0, &moved).unwrap();
        fs::create_dir(&dir.0).unwrap();
        assert!(root.verify().is_err());
        fs::remove_dir_all(moved).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn rig_probe_source_symlinks_and_nonregular_files_reject_before_read() {
        use std::os::unix::fs::symlink;
        let dir = Temp::new();
        let outside = Temp::new();
        fs::write(outside.0.join("asset"), b"abc").unwrap();
        symlink(&outside.0, dir.0.join("alias")).unwrap();
        assert!(RootProof::open(&dir.0.join("alias")).is_err());
        let root = RootProof::open(&dir.0).unwrap();
        symlink(outside.0.join("asset"), dir.0.join("asset")).unwrap();
        assert!(SourceProof::open(&root, ABC).is_err());
        fs::remove_file(dir.0.join("asset")).unwrap();
        fs::create_dir(dir.0.join("asset")).unwrap();
        assert!(SourceProof::open(&root, ABC).is_err());
    }
    fn clips() -> Vec<Motion> {
        let track = |constant| Track {
            reference: 0,
            constant,
            samples: vec![],
        };
        REQUIRED
            .into_iter()
            .map(|tag| Motion {
                tag,
                record_offset: 0,
                header_word: 0,
                frame_count: 2,
                timing: 1.,
                bones: vec![BoneTracks {
                    bone_index: 0,
                    rotation: [track(0.), track(0.), track(0.), track(1.)],
                    translation: std::array::from_fn(|_| track(0.)),
                    scale: std::array::from_fn(|_| track(1.)),
                }]
                .into(),
            })
            .collect()
    }
    #[test]
    fn rig_probe_motion_gate_rejects_duplicate_missing_bone_and_nonfinite_tracks() {
        let valid = clips();
        validate_clips(&valid, 1).unwrap();
        let mut bad = valid.clone();
        bad[1].tag = bad[0].tag;
        assert!(validate_clips(&bad, 1).is_err());
        assert!(validate_clips(&valid[..9], 1).is_err());
        let mut bad = valid.clone();
        bad[0].bones[0].bone_index = 1;
        assert!(validate_clips(&bad, 1).is_err());
        let mut bad = valid.clone();
        bad[0].bones[0].rotation[0].constant = f32::NAN;
        assert!(validate_clips(&bad, 1).is_err());
        let mut bad = valid;
        bad[0].bones[0].translation[0].reference = 1;
        bad[0].bones[0].translation[0].samples = vec![0.];
        assert!(validate_clips(&bad, 1).is_err());
    }
    #[test]
    fn rig_probe_mesh_gate_and_sparse_distance_are_bounded() {
        use engine::mesh::MeshVertex;
        let mut mesh = MeshData {
            vertices: vec![MeshVertex::new([0.; 3], [0., 1., 0.], [1.; 3]); 300],
            indices: vec![0, 1, 2],
        };
        checked_mesh(&mesh).unwrap();
        let seams = seam_candidates(&mesh, &[0..150, 150..300]);
        assert_eq!(seams.len(), 1);
        assert!(seams[0].sampled_a <= 64 && seams[0].sampled_b <= 64);
        mesh.vertices[0].normal = [0.; 3];
        assert!(checked_mesh(&mesh).is_err());
        mesh.vertices[0].normal = [0., 1., 0.];
        mesh.vertices[0].position[0] = f32::INFINITY;
        assert!(checked_mesh(&mesh).is_err());
        mesh.vertices[0].position[0] = 0.;
        mesh.indices[0] = 300;
        assert!(checked_mesh(&mesh).is_err());
    }

    fn manifest_identity(candidate: Candidate) -> u64 {
        let mut bytes = b"closed-rig-source-table-v1\0".to_vec();
        for row in files(candidate) {
            bytes.extend(row.path.as_bytes());
            bytes.push(0);
            bytes.extend(row.bytes.to_le_bytes());
            bytes.extend(row.sha256.as_bytes());
            bytes.push(0);
        }
        world_core::area::fingerprint(&bytes)
    }
    #[test]
    fn mg_a_closed_keys_all_four_source_tables_and_old_specs_remain_exact() {
        // Values independently calculated from the retained pre-edit EM/EF
        // tables and the completed Stage2 fourteen-row source-field report.
        for (candidate, key, identity, bytes) in [
            (Candidate::Em99, "em_s99", 0x3f02fb64bf0e9646, 2_279_888),
            (Candidate::Ef99, "ef_s99", 0x8d05c2472e21b993, 2_077_280),
            (
                Candidate::MithraRaw108,
                "mit_raw108",
                0x88eecc980cf0ed5b,
                2_190_688,
            ),
            (
                Candidate::GalkaRaw107,
                "gal_raw107",
                0xe1114f46e4e0acba,
                2_348_064,
            ),
            (
                Candidate::TaruRaw93,
                "tar_raw93",
                0xee18ea4adea32434,
                1_897_152,
            ),
            (
                Candidate::TaruAlternateHeadRaw93,
                "tar_althead_raw93",
                0xe8f15b307c0c8556,
                1_897_072,
            ),
        ] {
            assert_eq!(Candidate::parse(key).unwrap(), candidate);
            assert_eq!(candidate.key(), key);
            assert_eq!(manifest_identity(candidate), identity);
            assert_eq!(
                files(candidate).iter().map(|row| row.bytes).sum::<u64>(),
                bytes
            );
            assert_eq!(
                files(candidate)
                    .iter()
                    .map(|row| row.path)
                    .collect::<BTreeSet<_>>()
                    .len(),
                7
            );
            assert!(files(candidate)
                .iter()
                .all(|row| row.bytes <= 8 * 1024 * 1024 && row.sha256.len() == 64));
        }
        for key in [
            "mithra",
            "galka",
            "mit_raw107",
            "gal_raw108",
            "tarutaru",
            "tar_female",
            "tar_althead",
            "MIT_RAW108",
            "../mit_raw108",
            "hf_s97",
            "",
        ] {
            assert!(Candidate::parse(key).is_err(), "accepted {key}");
        }
        for (candidate, clips, count, head) in [
            (Candidate::Em99, 137, 6, *b"tim     em_h71_1"),
            (Candidate::Ef99, 136, 5, *b"tim     ef_h31_1"),
        ] {
            let old = spec(candidate);
            assert_eq!(old.tag, *b"elv_");
            assert_eq!(old.bones, 99);
            assert_eq!(old.clips, clips);
            assert_eq!(old.parts.len(), count);
            assert_eq!(old.images[0], head);
            assert!(old.closed.is_none() && old.posed.is_none());
        }
        assert_eq!(Candidate::Em99.bone_frame(), 0x0ab1ed6a5f27aa0f);
        assert_eq!(Candidate::Ef99.bone_frame(), 0x6adc7cf0d2c781ef);
        assert_eq!(Candidate::TaruRaw93.bone_frame(), 0x960bfa785f021a59);
        assert_eq!(
            Candidate::TaruAlternateHeadRaw93.bone_frame(),
            0x960bfa785f021a59
        );
    }
    fn synthetic_closed_parts(spec: &Spec) -> Vec<formats::skinned::CharacterMesh> {
        spec.closed
            .unwrap()
            .iter()
            .zip(spec.parts)
            .map(|(proof, tag)| {
                let index = if proof.header[1] & 0x80 != 0 {
                    proof
                        .palette
                        .iter()
                        .position(|bone| *bone as usize == proof.binding_max)
                        .unwrap() as u16
                } else {
                    // Galka's body record uses direct bone indices, while the
                    // other closed records resolve through their palette.
                    proof.binding_max as u16
                };
                let vertex = formats::skinned::SkinVertex {
                    bindings: [0xc000 | index | (index << 7), 0],
                    positions: [[0.; 3]; 2],
                    normals: [[0., 1., 0.], [0.; 3]],
                    weights: [1., 0.],
                    influence_count: 1,
                };
                let face = formats::skinned::Face {
                    indices: [0, 1, 2],
                    uv: Some([[0.; 2]; 3]),
                    texture: Some(spec.images[proof.texture]),
                    material: None,
                    color: None,
                };
                formats::skinned::CharacterMesh {
                    tag: *tag,
                    record_offset: 0,
                    header_words: proof.header,
                    bone_palette: proof.palette.to_vec(),
                    vertices: vec![vertex; proof.vertices],
                    faces: vec![face; proof.faces],
                    trailing_bytes: 0,
                }
            })
            .collect()
    }
    #[test]
    fn mg_a_closed_mesh_metadata_preserves_extra_records_single_sided_surface_and_bindings() {
        for (candidate, tag, bones, frame, raw_vertices, raw_faces, posed) in [
            (
                Candidate::MithraRaw108,
                *b"mit ",
                108,
                0x52fb90575bb5b917,
                683,
                1032,
                (6084, 2028),
            ),
            (
                Candidate::GalkaRaw107,
                *b"gal ",
                107,
                0xb386f532ac1059d4,
                768,
                1060,
                (6360, 2120),
            ),
        ] {
            let spec = spec(candidate);
            assert_eq!((spec.tag, spec.bones, spec.clips), (tag, bones, 137));
            assert_eq!(candidate.bone_frame(), frame);
            assert_eq!(spec.posed, Some(posed));
            let parts = synthetic_closed_parts(&spec);
            assert_eq!(
                parts.iter().map(|p| p.vertices.len()).sum::<usize>(),
                raw_vertices
            );
            assert_eq!(
                parts.iter().map(|p| p.faces.len()).sum::<usize>(),
                raw_faces
            );
            assert_eq!(
                parts
                    .iter()
                    .map(|p| p.faces.len() * if p.header_words[2] == 1 { 2 } else { 1 })
                    .sum::<usize>(),
                posed.1
            );
            validate_closed_parts(&parts, &spec).unwrap();
            let mut bad = parts.clone();
            bad[0].header_words[0] ^= 1;
            assert!(validate_closed_parts(&bad, &spec).is_err());
            let mut bad = parts.clone();
            bad[0].bone_palette[0] = bones as u16;
            assert!(validate_closed_parts(&bad, &spec).is_err());
            let mut bad = parts.clone();
            bad[0].vertices[0].bindings[0] = 0xc07f;
            assert!(validate_closed_parts(&bad, &spec).is_err());
            let mut bad = parts.clone();
            bad[0].vertices.pop();
            assert!(validate_closed_parts(&bad, &spec).is_err());
            let mut bad = parts.clone();
            bad[0].faces[0].texture = Some(*b"tim     unknown_");
            assert!(validate_closed_parts(&bad, &spec).is_err());
            let mut bad = parts.clone();
            for face in &mut bad[0].faces {
                face.texture = None;
            }
            assert!(validate_closed_parts(&bad, &spec).is_err());
            if candidate == Candidate::MithraRaw108 {
                assert_eq!(parts[2].tag, *b"hh_1");
                assert_eq!(parts[5].tag, *b"hf_l");
                assert_eq!(parts[5].header_words, [1, 128, 0]);
                assert_eq!(parts[5].faces.len(), 36);
                let mut doubled = parts.clone();
                doubled[5].header_words[2] = 1;
                assert!(validate_closed_parts(&doubled, &spec).is_err());
            }
        }
    }
    #[test]
    fn mg_a_motion_bounds_use_actual_108_and_107_without_a_semantic_fallback() {
        for candidate in [
            Candidate::MithraRaw108,
            Candidate::GalkaRaw107,
            Candidate::TaruRaw93,
            Candidate::TaruAlternateHeadRaw93,
        ] {
            let spec = spec(candidate);
            let mut valid = clips();
            valid[0].bones[0].bone_index = spec.bones as u32 - 1;
            validate_clips(&valid, spec.bones).unwrap();
            assert!(validate_clips(&valid, spec.bones - 1).is_err());
            let mut bad = valid.clone();
            bad[0].bones[0].bone_index = spec.bones as u32;
            assert!(validate_clips(&bad, spec.bones).is_err());
            let mut bad = valid.clone();
            bad[1].tag = bad[0].tag;
            assert!(validate_clips(&bad, spec.bones).is_err());
            assert!(validate_clips(&valid[..9], spec.bones).is_err());
            let mut bad = valid;
            bad[0].bones[0].translation[0].constant = f32::INFINITY;
            assert!(validate_clips(&bad, spec.bones).is_err());
            let fake = AnimatedCharacter {
                binding: Default::default(),
                skeleton: formats::skeleton::Skeleton {
                    tag: spec.tag,
                    record_offset: 0,
                    header_word: 0,
                    opaque_tail_len: 0,
                    bones: vec![
                        formats::skeleton::Bone {
                            parent: 0,
                            flags: 0,
                            rotation: [0., 0., 0., 1.],
                            translation: [0.; 3]
                        };
                        spec.bones
                    ],
                },
                parts: vec![],
                clips: vec![],
                images: vec![],
                alternate_surface: None,
                original: None,
            };
            assert!(
                audit(candidate, &fake).is_err(),
                "count/tag alone cannot authorize a closed frame"
            );
            assert!(
                fake.calibration_identity().is_err(),
                "raw body has no borrowed calibration"
            );
        }
    }
    #[test]
    fn mg_a_new_cohort_rejects_truncated_and_fake_sources() {
        // Only synthetic temporary files, never FFXI_DATA_DIR or original assets.
        // The pins no longer gate (another client's files differ); a file
        // that is not a rig source is refused all the same, and nothing is
        // written beside it.
        for candidate in [Candidate::MithraRaw108, Candidate::GalkaRaw107] {
            let directory = Temp::new();
            let source = files(candidate)[0];
            let path = directory.0.join(source.path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, b"short").unwrap();
            assert!(load_owned(&directory.0, candidate).is_err());
            fs::write(&path, vec![0; source.bytes as usize]).unwrap();
            assert!(load_owned(&directory.0, candidate).is_err());
            assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        }
    }
    fn owned(candidate: Candidate) {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let mut character = load_owned(Path::new(&root), candidate).unwrap();
        let report = audit(candidate, &character).unwrap();
        assert_ne!(report.identity, 0);
        assert_eq!(report.bone_frame, candidate.bone_frame());
        assert_eq!(report.samples.len(), 20);
        assert_eq!(
            report.seams.len(),
            if candidate == Candidate::Em99 { 15 } else { 10 }
        );
        assert!(report.downed_terminal_clamped);
        assert!(audit(
            if candidate == Candidate::Em99 {
                Candidate::Ef99
            } else {
                Candidate::Em99
            },
            &character
        )
        .is_err());
        let old = character.skeleton.bones[90].flags;
        character.skeleton.bones[90].flags ^= 1;
        // A revised skeleton (another client's) is reported and validated,
        // not refused: its frame is no longer the reference one.
        assert_ne!(
            audit(candidate, &character).unwrap().bone_frame,
            candidate.bone_frame()
        );
        character.skeleton.bones[90].flags = old;
        let old = character.clips[1].tag;
        character.clips[1].tag = character.clips[0].tag;
        assert!(audit(candidate, &character).is_err());
        character.clips[1].tag = old;
        let old = character.parts[0].vertices[0].weights;
        character.parts[0].vertices[0].weights = [f32::NAN, 0.];
        assert!(audit(candidate, &character).is_err());
        character.parts[0].vertices[0].weights = old;
        let old = character.parts[0].faces[0].uv;
        character.parts[0].faces[0].uv = Some([[f32::NAN; 2]; 3]);
        assert!(audit(candidate, &character).is_err());
        character.parts[0].faces[0].uv = old;
        let old = character.parts[0].faces[0].indices;
        character.parts[0].faces[0].indices = [u16::MAX; 3];
        assert!(audit(candidate, &character).is_err());
        character.parts[0].faces[0].indices = old;
        character.images[0].1.pixels.pop();
        assert!(audit(candidate, &character).is_err());
    }
    #[test]
    fn rig_probe_owned_em_assembly_and_corruption() {
        owned(Candidate::Em99);
    }
    #[test]
    fn rig_probe_owned_ef_assembly_and_corruption() {
        owned(Candidate::Ef99);
    }
}
