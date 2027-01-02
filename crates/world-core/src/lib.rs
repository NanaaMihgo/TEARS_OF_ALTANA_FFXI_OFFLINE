//! `world-core`: engine-agnostic command-driven exploration authority, collision,
//! interaction and world/time primitives shared by the embedded host and future server.
//! Kept dependency-light so both sides can use it. Clean-room, from scratch.

/// A stable identifier for a zone as the engine sees it (opaque for now;
/// retail zone numbering is a separate concern — see docs/research).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ZoneId(pub u16);

/// Minimal in-world entity classification. Mirrors the conceptual set the
/// LandSandBoat architecture uses (player/mob/npc/pet/trust), reimplemented.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityKind {
    Player,
    Mob,
    Npc,
    Pet,
    Automaton,
    Trust,
    Fellow,
}

/// Calendar fields shared by the authored world clock and future authority.
/// Retail epoch/weather semantics are not implemented.
#[derive(Debug, Clone, Copy, Default)]
pub struct VanadielTime {
    pub game_minute: u32,
    pub day: u8,
    pub month: u8,
    pub year: u16,
    pub wind: u8,
}

#[cfg(test)]
mod ability_book_tests;
pub mod ability_wait;
pub mod absorption;
/// re803: Abyssea (maws, visitant status, cruor, confluxes, AYS1).
pub mod abyssea;
/// re810: Abyssea's atma and lights.
pub mod abyssea_atma;
/// Abyssea's notorious monsters: the ??? and their pops.
pub mod abyssea_nms;
/// Activity and story lines in the area's own dialogue (presentation only).
pub mod activity_lines;
pub mod aggro;
pub mod aht_urhgan_events;
pub mod ambient_combat;
/// A Moogle Kupo d'Etat.
pub mod amk;
/// A Shantotto Ascension (missions 1 to 5).
pub mod asa;
/// Assault: the Imperial Army ID tag, orders, the armband, the missions and
/// their points.
pub mod assault;
pub mod bard_artifacts;
pub mod bard_rewards;
/// Where the early authored camps stood, for saves made before they moved.
pub mod camp_relocation;
pub mod captured_recovery;
pub mod collision;
/// The Eldieme Necropolis' and Garlaige Citadel's gates.
pub mod dungeon_gates;
/// Dynamis: entry, the hour, the ejection, the hourglass and the currency.
pub mod dynamis;
pub mod dynamis_spawns;
/// Residents whose event leads to another area.
pub mod event_exits;
pub mod falling;
pub mod field_doors;
pub mod field_drops;
pub mod field_pops;
/// Field monsters that rise again where they fell (their reraise table).
pub mod field_reraise;
pub mod field_spawns;
pub mod fight_rules;
pub mod interaction;
/// The level-99 areas (Escha, Reisenjima, the Walk of Echoes) and their ways.
pub mod level99_areas;
/// Limbus: Temenos and Apollyon and the ways in and out.
pub mod limbus;
/// Limbus's sectors: their floors, gates, crates and monsters.
pub mod limbus_sectors;
pub mod mixed_native;
/// The monsters that may parry (LandSandBoat's parry ranks).
pub mod monster_parry;
/// Monsters' pets and what becomes of them when their master falls.
pub mod monster_pets;
/// Monsters' HP regeneration and their rest out of combat.
pub mod monster_regen;
/// Monsters that rise again where they fell (reraise rules).
pub mod monster_reraise;
/// Body sizes: melee reach and where pursuing monsters stop.
pub mod monster_size;
pub mod native_owners;
pub mod native_tp;
/// Nyzul Isle Investigation: the floors, their objectives and the tokens.
pub mod nyzul;
pub mod quest_spawns;
pub mod reentry;
/// The Sea's Jailers: their ??? and called monsters.
pub mod sea;
/// The Sky gods' ??? and called monsters.
pub mod side_systems;
pub mod sky;
pub mod status_icons;
pub mod stoneskin;
pub mod story_beats;
pub mod teleport;
/// Temporary items: the bag that belongs to one piece of content.
pub mod temporary_items;

pub mod journey;

pub mod clock;

pub mod bard_catalog;
pub mod bard_context;
pub mod bard_effects;
pub mod bard_enfeebling;
pub mod bard_equipment;
pub mod bard_gear;
pub mod bard_hostile;
pub mod bard_items;
pub mod bard_knowledge;
pub mod bard_music;
pub mod bard_runtime;
pub mod bard_sleep;
pub mod bard_tempo;

pub mod authority;

pub mod emote;

pub mod practice;

/// A Crystalline Prophecy's mission line.
pub mod acp;
pub mod aht_urhgan_zones;
pub mod endgame_gear;
pub mod equipment;
pub mod equipment_mods;
pub mod equipment_upgrades;
pub mod event_answer;
pub mod event_placement;
pub mod event_updates;
pub mod expansion_gear;
pub mod expansion_jobs;
pub mod expansion_magic;
pub mod expansion_runtime;
/// re823: the gambit evaluator (alter egos and character companions).
pub mod gambit;
pub mod gardening;
pub mod gear_mods;
pub mod geomancy;
pub mod geysers;
pub mod inventory;
pub mod item_awards;
pub mod item_models;
pub mod item_use;
pub mod kazham;
pub mod kept_gear;
pub mod kept_uses;
pub mod lifts;
pub mod map_grid;
pub mod map_vendors;
pub mod meals;
pub mod medicine;
pub mod nation_events;
pub mod norg;
pub mod npc_look;
pub mod opening;
pub mod promathia_events;
pub mod promathia_zones;
pub mod qubia_challenge;
pub mod rune_fencer;
pub mod sandoria_events;
pub mod starter_outfit;
pub mod title_changers;
pub mod voidwalker;
pub mod wardrobe;
pub mod wide_scan;
pub mod zilart_zones;
pub mod zone_line_passages;
pub mod zone_weather;

pub mod extra_skills;
pub mod family_weapons;
pub mod progression;
pub mod progression_armor;
pub mod progression_gear;
pub mod progression_weapons;
pub mod ranged_combat;
pub mod ranged_gear;
pub mod ranged_skills;
pub mod rank_points;

pub mod magic;
pub mod magic_hit;
pub mod magic_skills;
pub mod mp_refund;

/// What the Rhapsodies' key items do for a character.
pub mod rhapsodies;
pub mod roles;
/// Rhapsodies of Vana'diel (missions 1-1 to 2-16).
pub mod rov;
pub mod shadow_battle;

pub mod health;
// Chocobo rental and riding.
pub mod check;
pub mod chocobo;
pub mod debug_grants;
// Harvesting, excavation, logging and mining points.
pub mod held_key_items;
pub mod helm;

pub mod rival;

pub mod battlefield;
pub mod blue_artifacts;
pub mod blue_catalog;
pub mod blue_ecosystems;
pub mod blue_gear;
pub mod blue_set;
pub mod blue_sources;
pub mod blue_traits;
pub mod content_policies;
pub mod cop_missions;
pub mod corsair_artifacts;
pub mod corsair_cards;
pub mod corsair_gear;
pub mod corsair_rolls;
pub mod countdown;
pub mod crystal_war;
pub mod dancer;
pub mod dancer_artifacts;
pub mod dancer_gear;
/// The equipment monsters drop.
pub mod drop_gear;
pub mod dual_wield;
pub mod job_access;
pub mod key_items;
#[cfg(test)]
mod level_band_tests;
pub mod licence_text;
pub mod limit_break;
pub mod lsb_battle;
pub mod lsb_mobs;
pub mod lsb_npcs;
pub mod lsb_shops;
pub mod lsb_talk;
pub mod mission_line;
pub mod mog_bags;
pub mod mog_house;
pub mod mog_room;
pub mod nation_mission;
pub mod navigation;
pub mod ninja_artifacts;
pub mod ninja_catalog;
pub mod ninja_gear;
pub mod ninja_merits;
pub mod ninja_runtime;
pub mod ninja_shadows;
pub mod ninja_supply;
pub mod other_nations;
/// Owned message lines the host shows by number (resolved from the install).
pub mod owned_text;
pub mod quest_guide;
pub mod quest_log;
// Awaheen's Imperial coin exchange.
pub mod coin_exchange;
/// Records of Eminence: the objectives a character takes on.
pub mod objectives;
pub mod quests;
pub mod regimes;
/// Records of Eminence.
pub mod roe;
pub mod roster_jobs;
pub mod roster_magic;
pub mod roster_ranks;
#[cfg(test)]
mod roster_widening_tests;
pub mod scholar;
pub mod scholar_artifacts;
pub mod scholar_gear;
pub mod session_actors;
pub mod session_rules;
pub mod shadowreign;
pub mod soa;
pub mod treasure;
// Orb battlefields (BCNMs) at the arenas' Burning Circles.
pub mod bcnm;
// The key items that open a battlefield (ENMs, Imperial orders).
pub mod enm;
// Zeni, Sanraku and the soul plates.
pub mod znm;
// Beastmen's Seals and Shami's orbs.
pub mod seals;
// re839: Coalition Assignments (engine-authored).
pub mod coalition;
// re876: crafting skills, guild ranks and synthesis.
pub mod crafting;
// re878: fishing (LandSandBoat's rules and data).
pub mod fishing;
// re839: the passages into the areas the story gates wait for.
pub mod gate_passages;
pub mod xarcabard_s;
// re842: the battles of the story instances.
pub mod instance_battles;
pub mod town_vendors;
pub mod warp_network;
pub mod wotg;
pub mod zilart_events;
pub mod zilart_missions;
pub mod zilart_paradox;
pub mod zone_access;

pub mod actor_extension;
pub mod area;
pub mod area_combat;
pub mod area_loot;
pub mod area_motion;
pub mod area_objective;
pub mod content;

pub mod brace;

pub mod jobs;

pub mod campaign;
pub mod enemies;
#[cfg(test)]
mod enemy_supply_tests;
pub mod job_content;

pub mod resources;

pub mod spell_groups;
pub mod spell_power;
pub mod spellbook;

pub mod additional_magic;
pub mod real_magic;

pub mod battle;
pub mod battle_group;
pub mod battle_magic;
pub mod field_magic;
pub mod friendly_afflictions;
pub mod horlais_challenge;

pub mod tactical;
pub mod titles;

pub mod dagger_study;
pub mod poison;
pub mod staff_study;
pub mod sword_study;

pub mod campaign_timing;
pub mod hand_study;
pub mod hand_to_hand;
pub mod weapon_timing;

pub mod loadout;
pub mod loot;

pub mod area_shop;
pub mod arenas;
/// Conquest points, the Signet and the conquest guards.
pub mod conquest;
pub mod currency;

pub mod party;
pub mod storage;

pub mod landscapes;

pub mod support_job;

/// Experience, limit and capacity chains.
pub mod exp_chain;
/// What the pieces of a gear set give together.
pub mod gear_sets;
pub mod item_uses;
/// Abilities and effects up to 75 kept beside the save.
pub mod job_kit;
pub mod party_battle;
pub mod post75;
/// The level 76-99 abilities whose family the engine has, and their
/// recast record.
pub mod post75_abilities;
pub mod trait_book;
/// re823: Trust alter egos and character companions (TRU1).
pub mod trust;
pub mod trust_combat;
pub mod trust_movement;
pub mod tutorial;

pub mod midgame;

pub mod campaign_magic;
pub mod castle_zvahl_challenge;

pub mod party_magic;

pub mod combat_curse;
pub mod companion_magic;

pub mod melee_skills;

pub mod support_magic;

pub mod ability_effects;
pub mod account_bank;
pub mod job_abilities;
pub mod job_traits;
pub mod job_traits_extra;
pub mod mnk_toolkit;
pub mod monster_skills;
pub mod monster_spells;
pub mod special_abilities;
pub mod support_abilities;
pub mod thf_toolkit;
pub mod toau_chapter_five;
pub mod toau_chapter_four;
pub mod toau_chapter_six;
pub mod toau_chapter_three;
pub mod toau_chapter_two;
pub mod toau_missions;

pub mod control_magic;

pub mod steal;

pub mod maat;

pub mod job_points;
pub mod merits;
pub mod retail_merit_books;
pub mod retail_merits;

pub mod artifact_chains;
pub mod artifact_gear;

pub mod attributes;
pub mod race_attributes;
pub mod race_resources;
pub mod stat_gear;

pub mod physical;

pub mod defensive_skills;
pub mod shield_gear;

pub mod appearance;

pub mod legacy_weapon_skills;
pub mod master_weapon_skills;
pub mod merit_weapon_skills;
pub mod retail_weapon_skills;
pub mod skillchains;
pub mod weapon_points;
pub mod weapon_skill_effects;
pub mod weapon_skill_unlocks;
pub mod weapon_skills;

pub mod enmity;
pub mod escort;
pub mod party_abilities;

pub mod elemental_area_magic;

pub mod complete_magic;
pub mod spell_travel;

pub mod paladin;
pub mod paladin_rewards;

pub mod blade_gear;
pub mod blade_skills;
pub mod gear_extensions;
pub mod ranged_weapon_skills;
pub mod wave_b_supplies;

pub mod regional_content;
pub mod regional_east;
pub mod regional_remote;
pub mod regional_west;

pub mod dark_knight;
pub mod dark_knight_rewards;
pub mod dark_magic;

pub mod martial_gear_access;

pub mod ranger;
pub mod ranger_rewards;

pub mod samurai;
pub mod samurai_rewards;
pub mod samurai_weapon_skills;

pub mod beastmaster;
pub mod beastmaster_gear;
pub mod beastmaster_rewards;
pub mod door_tags;
pub mod dragoon;
pub mod dragoon_gear;
pub mod dragoon_rewards;
pub mod pet_effects;
/// What a pet looks like and how it moves.
pub mod pet_looks;
/// Separate player/hostile pet actors; frozen companion records stay unchanged.
pub mod pets;

pub mod summoner;
pub mod summoner_gear;
pub mod summoner_pacts;
pub mod summoner_rewards;
pub mod summoner_wards;

pub mod puppetmaster;
pub mod puppetmaster_admission;
pub mod puppetmaster_gear;
pub mod puppetmaster_rewards;

pub mod native_recipient_packets;
pub mod puppetmaster_auxiliary;
pub mod puppetmaster_circuits;
pub mod puppetmaster_circuits_catalog;
pub mod puppetmaster_damage;
pub mod puppetmaster_damage_catalog;
pub mod puppetmaster_effects;
pub mod puppetmaster_feedback;
pub mod puppetmaster_feedback_catalog;
pub mod puppetmaster_gear_effects;
pub mod puppetmaster_stringing;
pub mod puppetmaster_toolkit;
pub mod puppetmaster_toolkit_catalog;
pub mod puppetmaster_toolkit_master;
pub mod puppetmaster_trial;
pub mod puppetmaster_trial_effects;
pub mod puppetmaster_trial_instance;
pub mod puppetmaster_trial_runtime;
pub mod puppetmaster_trial_runtime_context;
pub mod puppetmaster_trial_travel;
pub mod puppetmaster_trial_witness;
pub mod puppetmaster_triggers;

pub mod windurst_charge;
pub mod windurst_experiment;
pub mod world_selection;
pub use world_selection::{WorldSelection, WorldVariant};

pub mod fire_witness;
pub mod sand_holes;
