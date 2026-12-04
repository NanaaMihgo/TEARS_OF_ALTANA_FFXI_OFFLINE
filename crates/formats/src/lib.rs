//! Clean-room readers for Square Enix FFXI client data formats.
//!
//! **Scope rules (see `docs/research/provenance.md`):**
//! - Structure knowledge comes from public reverse-engineering documentation
//!   and empirical inspection of user-supplied files only.
//! - No code is copied from DSP/TPXI, LandSandBoat, or any SE binary.
//! - The crate parses; it never embeds or ships SE data.
//!
//! Target archives (from a retail `./data/` install):
//! - `model*.dat` — character models: `.imsh` meshes, bones/keyframes, gear
//! - `zones.dat` / per-zone files — terrain tiles, water, region markers
//! - `widget*.dat` — legacy UI/layout and text metadata
//! - `effect.dat` / `effect*.dat` — particle/texture effect definitions
//! - `sound effects.dat` / `music.dat` — sample archives
//! - `TextureContainer.dat`-style files — DXT/DDS texture containers

pub mod armor;
pub mod assembly;
pub mod audio;
pub mod battle_message;
pub mod bgw;
pub mod bgw3;
pub mod chunk;
pub mod client_profile;
pub mod dancer;
pub mod dat;
pub mod dmb;
pub mod dmp;
pub mod effect;
pub mod entity_names;
pub mod equipment_info;
pub mod error;
pub mod event;
pub mod families;
pub mod filetxt;
pub mod ftable;
pub mod general_item;
pub mod io;
pub mod item_record;
pub mod job_names;
pub mod joint_reference;
pub mod key_item;
pub mod landscape;
pub mod map;
pub mod menu_layout;
pub mod message;
pub mod mmb;
pub mod mmb_encoded;
pub mod model;
pub mod motion;
pub mod mzb;
pub mod oc;
pub mod part;
pub mod pc_tables;
pub mod rom;
pub mod scroll;
pub mod sewave;
pub mod sewave_atrac3;
pub mod sha256;
pub mod skeleton;
pub mod skinned;
pub mod spell_catalog;
pub mod spell_records;
pub mod spell_timing;
pub mod sqle;
pub mod status_icon;
pub mod sub_area;
pub mod text_codes;
pub mod texture;
pub mod title_names;
pub mod weapon;
pub mod weapon_skill_catalog;
pub mod weather;
pub mod widget;
pub mod zone;
pub mod zone_line;

pub use error::{FormatError, FormatResult};

pub mod usable_item;
