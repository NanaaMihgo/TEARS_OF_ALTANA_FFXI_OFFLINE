//! `asset-cache`: turns user-supplied retail archives (via `formats`) into
//! the engine's own baked format, so runtime loads never re-parse dat files
//! and we never redistribute SE content. `bundle` bakes the supported
//! exploration slice; the domain layout remains scaffolding for broader ingest.

use std::path::PathBuf;

pub mod action_effects;
pub mod action_motions;
pub mod actor_identity;
pub mod area;
pub mod area_loot;
pub mod area_objective;
pub mod area_presentation;
pub mod area_sounds;
pub mod automaton;
pub mod automaton_sources;
pub mod avatar;
pub mod body_appear;
pub mod body_probe;
pub mod body_shows;
pub mod body_vanish;
pub mod bundle;
#[cfg(feature = "camera-collision-probe")]
pub mod camera_collision;
pub mod cast_models;
pub mod character;
pub mod creation_preview;
pub mod creation_sounds;
pub mod creature;
pub use original_emote::creature_defeat;
pub mod creature_reactions;
pub mod creature_registry;
pub mod creature_semantics;
pub mod decode_memo;
pub mod effect_models;
pub mod event_doors;
pub mod event_effects;
pub mod event_subareas;
pub mod events;
pub mod external_decode;
pub mod field_doors;
pub mod fishing_motions;
/// re916: the owned fishing sounds.
pub mod fishing_sounds;
pub mod footsteps;
pub mod furniture;
pub mod held;
pub mod lifts;
pub mod local_path;
pub mod luopan;
pub mod mammet;
pub mod map_sections;
pub mod mog_house;
pub mod mog_moogle;
pub mod monster_models;
pub mod monster_skill_motions;
pub mod music;
pub mod npc_models;
pub mod original_action;
pub mod original_armory;
pub mod original_avatar;
pub mod original_blend;
pub mod original_body;
pub mod original_cast;
pub mod original_combat;
pub mod original_dual;
pub mod original_emote;
pub mod original_emote_effect;
pub mod original_emote_particle;
pub mod original_face;
pub mod original_gear;
pub mod original_heads;
pub mod original_motion;
pub mod original_outfit;
pub mod original_playback;
pub mod original_presentation;
pub mod original_ranged;
pub mod original_states;
pub mod original_wardrobe;
pub mod original_weapon;
pub mod owned_text;
pub mod pc_geometry;
pub mod pc_semantics;
pub mod pet_models;
pub mod proof_output;
pub mod puppetmaster_appearance;
pub mod puppetmaster_asset_probe;
pub mod rig_bind;
pub mod rig_probe;
pub mod rig_recipe;
pub mod rig_semantics;
pub mod scene_surfaces;
/// re823: the Trust alter egos' own models.
pub mod trust_cast_motions;
pub mod trust_models;
pub mod ui_art;
pub mod ui_combat;
pub mod ui_font;
pub mod ui_hud;
pub mod ui_items;
pub mod ui_job_points;
pub mod ui_key_items;
pub mod ui_lobby;
pub mod ui_merits;
pub mod ui_music;
pub mod ui_skin;
pub mod ui_sounds;
pub mod ui_title;
pub mod ui_titles;
pub mod vertex_merge;
pub mod weather;
pub mod world_plan;
pub mod zone;
pub mod zone_flames;
pub mod zone_lights;
pub mod zone_lines;
pub mod zone_music;

/// Root of the engine's baked asset cache (default: `~/.local/share/
/// ffxi-engine/cache`, overridable by config — always outside the retail
/// install so user game files are never mutated).
#[derive(Debug, Clone)]
pub struct CacheLayout {
    pub root: PathBuf,
}

impl CacheLayout {
    /// Standard layout: `<root>/<domain>/<id>.bin` + a `manifest.json`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn domain_dir(&self, domain: AssetDomain) -> PathBuf {
        self.root.join(domain.dir_name())
    }

    pub fn asset_path(&self, domain: AssetDomain, id: &str) -> PathBuf {
        self.domain_dir(domain).join(format!("{id}.bin"))
    }
}

/// Asset domains the cache knows about (one per retail archive family).
#[derive(Debug, Clone, Copy)]
pub enum AssetDomain {
    Models,
    Textures,
    Zones,
    Effects,
    Audio,
    UiFonts,
    Strings,
}

impl AssetDomain {
    pub fn dir_name(self) -> &'static str {
        match self {
            Self::Models => "models",
            Self::Textures => "textures",
            Self::Zones => "zones",
            Self::Effects => "effects",
            Self::Audio => "audio",
            Self::UiFonts => "fonts",
            Self::Strings => "strings",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_stable() {
        let layout = CacheLayout::new("/cache");
        assert_eq!(
            layout.asset_path(AssetDomain::Models, "slp000ka"),
            PathBuf::from("/cache/models/slp000ka.bin")
        );
    }
}

pub mod area_shop;

pub mod puppetmaster_trial_instance;

#[cfg(test)]
mod reach_fills;
