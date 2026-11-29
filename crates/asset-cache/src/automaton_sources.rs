//! Exact owned observations from pup-owned-assemblies-20261029.tsv. Public
//! names qualify the pairing; hashes pin bytes, not native action semantics.
use crate::rig_probe::SourceFile;
use std::{
    collections::BTreeSet,
    path::{Component, Path},
};
use world_core::puppetmaster::{Frame, Head};

#[derive(Clone, Copy, Debug)]
pub struct Pin {
    pub path: &'static str,
    pub public_slot: u32,
    pub frame: Frame,
    pub head: Option<Head>,
    pub bytes: u64,
    pub sha256: &'static str,
}
impl Pin {
    pub(crate) fn source(self) -> SourceFile {
        SourceFile {
            path: self.path,
            bytes: self.bytes,
            sha256: self.sha256,
        }
    }
}
const FILES: [Pin; 28] = [
    Pin {
        path: "ROM/162/110.DAT",
        public_slot: 52271,
        frame: Frame::Harlequin,
        head: None,
        bytes: 572416,
        sha256: "54192eb287ff833899ea7011ae0d1b210eed3717619ee4b2b97c5791d22555e5",
    },
    Pin {
        path: "ROM/162/115.DAT",
        public_slot: 52276,
        frame: Frame::Valoredge,
        head: None,
        bytes: 586368,
        sha256: "29c6b014fbd998fde25b7ed0255b48a769208eda5bd13bcf96f3a4e57a28f44b",
    },
    Pin {
        path: "ROM/162/120.DAT",
        public_slot: 52281,
        frame: Frame::Sharpshot,
        head: None,
        bytes: 634208,
        sha256: "5edff71ef123f17ad611ac38bc98748348240c382fdb1cab8bf545317e20c16b",
    },
    Pin {
        path: "ROM/162/125.DAT",
        public_slot: 52286,
        frame: Frame::Stormwaker,
        head: None,
        bytes: 559312,
        sha256: "51f6662f2c239509b2ff140ba48eeb081129f1f2ad983c6de12e3d39c96f710a",
    },
    Pin {
        path: "ROM/162/111.DAT",
        public_slot: 52272,
        frame: Frame::Harlequin,
        head: Some(Head::Harlequin),
        bytes: 83920,
        sha256: "a5d129cbccef48ed25f4d0821afb52b8128c76ee62aa78ca7a3a9c1450ce8d8f",
    },
    Pin {
        path: "ROM/162/117.DAT",
        public_slot: 52278,
        frame: Frame::Valoredge,
        head: Some(Head::Valoredge),
        bytes: 108720,
        sha256: "a48f35bd619597d9e4a67d359751372338b9138f898ed0ac2a53fd108f35908c",
    },
    Pin {
        path: "ROM/162/124.DAT",
        public_slot: 52285,
        frame: Frame::Sharpshot,
        head: Some(Head::Sharpshot),
        bytes: 98224,
        sha256: "22fa7b62f99e30ceca77eb4876f17abcd8ec291b70d77482365d3d90b9265dec",
    },
    Pin {
        path: "ROM/166/113.DAT",
        public_slot: 52289,
        frame: Frame::Stormwaker,
        head: Some(Head::Stormwaker),
        bytes: 84608,
        sha256: "740c611fc20e1defb6342550ae5b83fc9618725ba339dc51800a82e4c7b13476",
    },
    Pin {
        path: "ROM/162/112.DAT",
        public_slot: 52273,
        frame: Frame::Harlequin,
        head: Some(Head::Valoredge),
        bytes: 90928,
        sha256: "4b5613620b2ed1846599be81e8f319743e8c9674818c362814fb9fa010d45215",
    },
    Pin {
        path: "ROM/162/114.DAT",
        public_slot: 52275,
        frame: Frame::Harlequin,
        head: Some(Head::Sharpshot),
        bytes: 81216,
        sha256: "7eb06666c98e10635e4b89438341c5ffa14a123d8c154158bf82bfa405cb6894",
    },
    Pin {
        path: "ROM/162/113.DAT",
        public_slot: 52274,
        frame: Frame::Harlequin,
        head: Some(Head::Stormwaker),
        bytes: 84448,
        sha256: "98a5a60c24d2161c353159e3f3de44a96ef508d443efa7bcf5cd99347f853932",
    },
    Pin {
        path: "ROM/174/7.DAT",
        public_slot: 52298,
        frame: Frame::Harlequin,
        head: Some(Head::Soulsoother),
        bytes: 84656,
        sha256: "9d3bbf67d0650020c3c555098a828d939dedd3a9d5536619371cadf42c4c6707",
    },
    Pin {
        path: "ROM/174/11.DAT",
        public_slot: 52302,
        frame: Frame::Harlequin,
        head: Some(Head::Spiritreaver),
        bytes: 84656,
        sha256: "4f6869f5c69d4c7893dfa2558446c990a3f196519e1058b23514f229196c6270",
    },
    Pin {
        path: "ROM/162/116.DAT",
        public_slot: 52277,
        frame: Frame::Valoredge,
        head: Some(Head::Harlequin),
        bytes: 101712,
        sha256: "27c99e05217dd918a0236d766244908a038216baa5ce97e2bc8f4d901084149e",
    },
    Pin {
        path: "ROM/162/119.DAT",
        public_slot: 52280,
        frame: Frame::Valoredge,
        head: Some(Head::Sharpshot),
        bytes: 103200,
        sha256: "06b14e8f4cc380894bb86561b52c5e77ff90937ee4f69509ea866f68facb29b6",
    },
    Pin {
        path: "ROM/162/118.DAT",
        public_slot: 52279,
        frame: Frame::Valoredge,
        head: Some(Head::Stormwaker),
        bytes: 106432,
        sha256: "bdc93d9fd0d702f46aed06824e9e1e7175a8d7a13fa1af5145a8cd8c0e2a8865",
    },
    Pin {
        path: "ROM/174/8.DAT",
        public_slot: 52299,
        frame: Frame::Valoredge,
        head: Some(Head::Soulsoother),
        bytes: 106640,
        sha256: "28355adb93bc4ea4bab8270556578e1d8ba673d41a92bc90a3d099f41f53ba17",
    },
    Pin {
        path: "ROM/174/12.DAT",
        public_slot: 52303,
        frame: Frame::Valoredge,
        head: Some(Head::Spiritreaver),
        bytes: 106640,
        sha256: "b8cb898196f4f411c5baf9c856b89baba21c8df7851a74aad30d07c46a27c0e5",
    },
    Pin {
        path: "ROM/162/121.DAT",
        public_slot: 52282,
        frame: Frame::Sharpshot,
        head: Some(Head::Harlequin),
        bytes: 100928,
        sha256: "402686a8e3fb587bbb7d2ddab98738e562cfa4b61580e145568ca6a4adb6125e",
    },
    Pin {
        path: "ROM/162/122.DAT",
        public_slot: 52283,
        frame: Frame::Sharpshot,
        head: Some(Head::Valoredge),
        bytes: 107936,
        sha256: "9cc830f117e673d75b5437dc79bb616e372d64f357f89bd2cb7d6b2939ec5a04",
    },
    Pin {
        path: "ROM/162/123.DAT",
        public_slot: 52284,
        frame: Frame::Sharpshot,
        head: Some(Head::Stormwaker),
        bytes: 101456,
        sha256: "e5bf5dce5f2509b54592c1c7eaa5072485bf99f566294710c6affafd1e461a9d",
    },
    Pin {
        path: "ROM/174/9.DAT",
        public_slot: 52300,
        frame: Frame::Sharpshot,
        head: Some(Head::Soulsoother),
        bytes: 101664,
        sha256: "3ddc65ba94de3cc8f845c49c1092c55f3eff746a37021f4a625bc23e3c23fa4f",
    },
    Pin {
        path: "ROM/174/13.DAT",
        public_slot: 52304,
        frame: Frame::Sharpshot,
        head: Some(Head::Spiritreaver),
        bytes: 101664,
        sha256: "7ea242d93d4457beb7ed7e8633b2a2265cf099a9aa223d2966359236bcca1fc0",
    },
    Pin {
        path: "ROM/162/126.DAT",
        public_slot: 52287,
        frame: Frame::Stormwaker,
        head: Some(Head::Harlequin),
        bytes: 84080,
        sha256: "30a6d381077f87e439af8eb2e3575c8ce437e208c5b11f6d958ce5ee3cc654dd",
    },
    Pin {
        path: "ROM/166/112.DAT",
        public_slot: 52288,
        frame: Frame::Stormwaker,
        head: Some(Head::Valoredge),
        bytes: 91088,
        sha256: "0c162703167f3e6ddde68f298529ed39ff218c3a7c6c881718ca9bfad89b216e",
    },
    Pin {
        path: "ROM/166/114.DAT",
        public_slot: 52290,
        frame: Frame::Stormwaker,
        head: Some(Head::Sharpshot),
        bytes: 81376,
        sha256: "886717c9dc40f2803a39eb560c1fd849670bfb986405acf1d94293857f1dc263",
    },
    Pin {
        path: "ROM/174/10.DAT",
        public_slot: 52301,
        frame: Frame::Stormwaker,
        head: Some(Head::Soulsoother),
        bytes: 84816,
        sha256: "3019d20e6db95c18ba129da2e46c7b8778b16e0d3a1db9e6ae160539c85ef074",
    },
    Pin {
        path: "ROM/174/14.DAT",
        public_slot: 52305,
        frame: Frame::Stormwaker,
        head: Some(Head::Spiritreaver),
        bytes: 84816,
        sha256: "25f47454c9603eade37cfd146fb8da4aba27a5cafc092ea681e0a550243745a8",
    },
];
pub fn all() -> &'static [Pin; 28] {
    &FILES
}
pub fn pair(head: Head, frame: Frame) -> Result<(&'static Pin, &'static Pin), String> {
    let base = FILES
        .iter()
        .find(|p| p.frame == frame && p.head.is_none())
        .ok_or("Missing pinned frame base")?;
    let variant = FILES
        .iter()
        .find(|p| p.frame == frame && p.head == Some(head))
        .ok_or("Missing pinned head/frame variant")?;
    Ok((base, variant))
}
pub fn validate() -> Result<(), String> {
    let mut paths = BTreeSet::new();
    let mut slots = BTreeSet::new();
    let mut bases = BTreeSet::new();
    let mut pairs = BTreeSet::new();
    for p in &FILES {
        if p.bytes == 0
            || p.bytes > 8 * 1024 * 1024
            || p.sha256.len() != 64
            || !p
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            || !p.path.starts_with("ROM/")
            || !p.path.ends_with(".DAT")
            || Path::new(p.path).components().count() != 3
            || Path::new(p.path)
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
            || !paths.insert(p.path)
            || !slots.insert(p.public_slot)
        {
            return Err("Invalid/duplicate pinned automaton source".into());
        }
        if let Some(h) = p.head {
            if !pairs.insert((h as u8, p.frame as u8)) {
                return Err("Duplicate pinned automaton pair".into());
            }
        } else if !bases.insert(p.frame as u8) {
            return Err("Duplicate pinned automaton base".into());
        }
    }
    if bases.len() != 4 || pairs.len() != 24 || paths.len() != 28 {
        return Err("Incomplete pinned automaton sources".into());
    }
    for h in Head::ALL {
        for f in Frame::ALL {
            pair(h, f)?;
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puppetmaster_automaton_pins_cover_exact28_files_and24_pairs() {
        validate().unwrap();
        assert_eq!(all().len(), 28);
        assert_eq!(all().iter().map(|p| p.bytes).sum::<u64>(), 4618128);
        let (b, v) = pair(Head::Stormwaker, Frame::Stormwaker).unwrap();
        assert_eq!((b.path, v.path), ("ROM/162/125.DAT", "ROM/166/113.DAT"));
        assert!(all().iter().all(|p| p.path != "ROM/165/88.DAT"));
    }
}
