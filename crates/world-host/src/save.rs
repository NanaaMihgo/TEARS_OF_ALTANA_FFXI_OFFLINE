//! Host-owned persistence: legacy v1–v14, careers v15, recovery v16, Manafont v17, real spells v18, starter equipment v19, earned hunt equipment v20, authored TP v21, sword study v22, weapon timing v23, enemy loot v24, vertical motion v25, staff study v26, dagger study and poison v27, paired hand-to-hand v28, hand study v29, scene-bound population v30.
//! Actual-ID encounters use v31; authored area objective progress uses v32; equipment rewards use v33; pursuit poses use v34; actual-area loot/materials use v35.
//! Save40 appends the stable-ID companion roster after save39 storage without
//! shifting earlier fields. Save41 briefly stored healer combat resources beside
//! the active encounter; Save42 moves persistent MP/recast into the roster and
//! retains only an in-progress cast in that extension. Saves store identities,
//! not owned names or source resource bytes. Presentation supplies camera preferences.
//! Save43 appends stable San d'Oria nation mission state; all earlier formats
//! decode with an empty mission log and retain their original fields.
//! Save61 appends revision-bound campaign magic; the old32-byte magic prefix
//! stays blank for expanded states. Save60 and earlier remain immutable.
//! Save44 appends revision-bound item-quest progress without shifting old fields.
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const MAGIC: &[u8; 8] = b"FFXISAVE";
pub(crate) const SIZE: usize = 256;
pub(crate) const CAREER_SIZE: usize = SIZE + world_core::jobs::RECORD_SIZE;
pub(crate) const MANAFONT_SIZE: usize = SIZE + world_core::jobs::MAX_RECORD_SIZE;
pub(crate) const REAL_SIZE: usize = MANAFONT_SIZE + world_core::real_magic::RECORD_SIZE;
pub(crate) const TACTICAL_SIZE: usize = REAL_SIZE + world_core::tactical::RECORD_SIZE;
pub(crate) const STUDY_SIZE: usize = TACTICAL_SIZE + world_core::sword_study::RECORD_SIZE;
pub(crate) const MAX_SIZE: usize = STUDY_SIZE + world_core::loot::RECORD_SIZE;
pub(crate) const FALL_SIZE: usize = MAX_SIZE + world_core::falling::RECORD_SIZE;
pub(crate) const STAFF_SIZE: usize = FALL_SIZE + world_core::staff_study::RECORD_SIZE;
pub(crate) const DAGGER_SIZE: usize = STAFF_SIZE + world_core::dagger_study::RECORD_SIZE;
pub(crate) const POISON_SIZE: usize = DAGGER_SIZE + world_core::poison::RECORD_SIZE;
pub(crate) const HAND_SIZE: usize = POISON_SIZE + world_core::hand_study::RECORD_SIZE;
pub(crate) const AREA_SIZE: usize = HAND_SIZE + 8;
pub(crate) const ENCOUNTER_SIZE: usize = AREA_SIZE + 8 + world_core::area_combat::RECORD_SIZE;
pub(crate) const OBJECTIVE_SIZE: usize = ENCOUNTER_SIZE + world_core::area_objective::RECORD_SIZE;
pub(crate) const MOTION_SIZE: usize = OBJECTIVE_SIZE + world_core::area_motion::RECORD_SIZE;
pub(crate) const LOOT_SIZE: usize = MOTION_SIZE + world_core::area_loot::RECORD_SIZE;
pub(crate) const COMMERCE_SIZE: usize =
    LOOT_SIZE + world_core::currency::RECORD_SIZE + world_core::area_shop::RECORD_SIZE;
pub(crate) const BATTLE_SIZE: usize = COMMERCE_SIZE + world_core::enemies::REFERENCE_SIZE;
pub(crate) const STORAGE_SIZE: usize = BATTLE_SIZE + world_core::storage::RECORD_SIZE;
pub(crate) const PARTY_SIZE: usize = STORAGE_SIZE + world_core::party::RECORD_SIZE;
pub(crate) const COMPANION_BATTLE_SIZE: usize =
    PARTY_SIZE + world_core::practice::COMPANION_BATTLE_RECORD_SIZE;
pub(crate) const MISSION_SIZE: usize =
    COMPANION_BATTLE_SIZE + world_core::nation_mission::RECORD_SIZE;
pub(crate) const QUEST_SIZE: usize = MISSION_SIZE + world_core::quests::RECORD_SIZE;
// Keep this inline extent frozen for every historical save format. New group
// slots are appended only in save83.
pub(crate) const GROUP_SIZE: usize = QUEST_SIZE + world_core::battle_group::LEGACY_RECORD_SIZE;
pub(crate) const PARTY_COMBAT_SIZE: usize = GROUP_SIZE + world_core::party_battle::RECORD_SIZE;
pub(crate) const CRYSTAL_SIZE: usize =
    PARTY_COMBAT_SIZE + world_core::nation_mission::crystal_spring::EXTENSION_SIZE;
pub(crate) const ENEMY_MAGIC_SIZE: usize = CRYSTAL_SIZE + world_core::battle_magic::RECORD_SIZE;
pub(crate) const LIMIT_SIZE: usize = ENEMY_MAGIC_SIZE + world_core::limit_break::RECORD_SIZE;
pub(crate) const INVENTORY_SIZE: usize = LIMIT_SIZE + world_core::inventory::EXTENSION_SIZE;
pub(crate) const EQUIPMENT_SIZE: usize = INVENTORY_SIZE + world_core::loadout::RECORD_SIZE;
pub(crate) const MAGIC75_SIZE: usize = EQUIPMENT_SIZE + world_core::campaign_magic::EXTENSION_SIZE;
pub(crate) const PARTY_MAGIC_SIZE: usize =
    MAGIC75_SIZE + world_core::party_magic::RECORD_SIZE + world_core::party_magic::RECOVERY_SIZE;
pub(crate) const COMPANION_MAGIC_SIZE: usize =
    PARTY_MAGIC_SIZE + world_core::companion_magic::RECORD_SIZE;
pub(crate) const MELEE_SIZE: usize = COMPANION_MAGIC_SIZE + world_core::melee_skills::RECORD_SIZE;
pub(crate) const SUPPORT_SIZE: usize =
    MELEE_SIZE + world_core::support_magic::BOOK_SIZE + world_core::support_magic::EFFECT_SIZE;
pub(crate) const ABILITIES_SIZE: usize = SUPPORT_SIZE + world_core::job_abilities::RECORD_SIZE;
pub(crate) const CONTROL_SIZE: usize =
    ABILITIES_SIZE + world_core::control_magic::BOOK_SIZE + world_core::control_magic::FIELD_SIZE;
pub(crate) const ROYAL_SIZE: usize = CONTROL_SIZE + world_core::nation_mission::royal::RECORD_SIZE;
pub(crate) const STARS_SIZE: usize = ROYAL_SIZE + world_core::limit_break::stars::RECORD_SIZE;
pub(crate) const STEAL_SIZE: usize =
    STARS_SIZE + world_core::steal::BOOK_SIZE + world_core::steal::CLAIMS_SIZE;
pub(crate) const SPECIAL_SIZE: usize = STEAL_SIZE + world_core::special_abilities::RECORD_SIZE;
pub(crate) const MAAT_SIZE: usize = SPECIAL_SIZE + world_core::maat::RECORD_SIZE;
pub(crate) const ITEM_USE_SIZE: usize = MAAT_SIZE + world_core::item_use::RECORD_SIZE;
pub(crate) const RANK7_SIZE: usize = ITEM_USE_SIZE
    + world_core::nation_mission::rank_seven::RECORD_SIZE
    + world_core::nation_mission::rank_seven::combat::RECORD_SIZE;
pub(crate) const SECRET_SIZE: usize =
    RANK7_SIZE + world_core::nation_mission::rank_seven::secret::RECORD_SIZE;
pub(crate) const AFFLICTIONS_SIZE: usize =
    SECRET_SIZE + world_core::friendly_afflictions::RECORD_SIZE;
pub(crate) const FINALE_SIZE: usize = AFFLICTIONS_SIZE
    + world_core::nation_mission::finale::RECORD_SIZE
    + world_core::nation_mission::finale::fountain::RECORD_SIZE;
pub(crate) const ADDITIONAL_SIZE: usize = FINALE_SIZE
    + world_core::additional_magic::RECORD_SIZE
    + world_core::party_battle::ADDITIONAL_SIZE;
pub(crate) const MEDICINE_SIZE: usize = ADDITIONAL_SIZE + world_core::medicine::RECORD_SIZE;
pub(crate) const KAZHAM_SIZE: usize = MEDICINE_SIZE + world_core::kazham::RECORD_SIZE;
pub(crate) const LIGHTBRINGER_SIZE: usize =
    KAZHAM_SIZE + world_core::nation_mission::finale::lightbringer::combat::RECORD_SIZE;
pub(crate) const EXPANDED_GROUP_SIZE: usize = LIGHTBRINGER_SIZE
    + world_core::battle_group::RECORD_SIZE
    - world_core::battle_group::LEGACY_RECORD_SIZE;
pub(crate) const ABILITY_EXTENSION_SIZE: usize =
    EXPANDED_GROUP_SIZE + world_core::job_abilities::EXTENSION_RECORD_SIZE;
pub(crate) const HEALING_ABILITIES_SIZE: usize =
    ABILITY_EXTENSION_SIZE + world_core::job_abilities::HEALING_RECORD_SIZE;
pub(crate) const DAMAGE_AFFLICTIONS_SIZE: usize =
    HEALING_ABILITIES_SIZE + world_core::friendly_afflictions::EXTRA_SIZE;
pub(crate) const FIELD_MAGIC_SIZE: usize =
    DAMAGE_AFFLICTIONS_SIZE + world_core::field_magic::RECORD_SIZE;
pub(crate) const REMEDY_SIZE: usize = FIELD_MAGIC_SIZE + world_core::medicine::EXTRA_SIZE;
pub(crate) const ABSORPTION_SIZE: usize = REMEDY_SIZE + world_core::absorption::RECORD_SIZE;
pub(crate) const ENHANCING_SIZE: usize = ABSORPTION_SIZE + world_core::stoneskin::RECORD_SIZE;
pub(crate) const ATTRIBUTES_SIZE: usize = ENHANCING_SIZE + world_core::attributes::RECORD_SIZE;
pub(crate) const PHYSICAL_SIZE: usize = ATTRIBUTES_SIZE + world_core::physical::RECORD_SIZE;
pub(crate) const COMBAT_SKILL_EXTENSION_SIZE: usize =
    PHYSICAL_SIZE + world_core::melee_skills::EXTENSION_RECORD_SIZE;
pub(crate) const DEFENSE_SIZE: usize =
    COMBAT_SKILL_EXTENSION_SIZE + world_core::melee_skills::DEFENSE_RECORD_SIZE;
pub(crate) const RANGED_SKILL_SIZE: usize =
    DEFENSE_SIZE + world_core::melee_skills::RANGED_RECORD_SIZE;
pub(crate) const RANGED_SIZE: usize = RANGED_SKILL_SIZE + world_core::ranged_combat::RECORD_SIZE;
pub(crate) const RACE_ATTRIBUTES_SIZE: usize =
    RANGED_SIZE + world_core::race_attributes::RECORD_SIZE;
pub(crate) const WEAPON_SKILL_CONTEXT_SIZE: usize =
    RACE_ATTRIBUTES_SIZE + world_core::weapon_skills::RECORD_SIZE;
pub(crate) const WEAPON_SKILLS_SIZE: usize =
    WEAPON_SKILL_CONTEXT_SIZE + world_core::weapon_skill_effects::RECORD_SIZE;
pub(crate) const PARTY_ABILITIES_SIZE: usize =
    WEAPON_SKILLS_SIZE + world_core::party_abilities::RECORD_SIZE;
pub(crate) const ENMITY_SIZE: usize = PARTY_ABILITIES_SIZE + world_core::enmity::RECORD_SIZE;
/// Appended JAB3 momentum extent (JAM1): Boost charges plus Chi Blast and
/// Counterstance timers. Older revisions keep their exact byte extents.
pub(crate) const MOMENTUM_SIZE: usize =
    ENMITY_SIZE + world_core::job_abilities::MOMENTUM_RECORD_SIZE;
/// Appended job-trait extent (TRT1) holding the adopted WAR/MNK trait pack.
/// Older revisions keep their exact byte extents and decoders.
pub(crate) const TRAITS_SIZE: usize = MOMENTUM_SIZE + world_core::job_traits::RECORD_SIZE;
/// Appended WHM/BLM/RDM/THF trait extension (TRT2) plus Petrify/Gravity. Layered
/// after the frozen TRT1 extent; older revisions keep their exact sizes.
pub(crate) const TRAITS_EXTRA_SIZE: usize =
    TRAITS_SIZE + world_core::job_traits_extra::EXTRA_RECORD_SIZE;
/// Appended THF stealth/positional toolkit extent. Layered after the frozen trait
/// extents; older revisions keep their exact sizes and decoders.
pub(crate) const THF_SIZE: usize = TRAITS_EXTRA_SIZE + world_core::thf_toolkit::RECORD_SIZE;
/// Appended JAB7 pack extents, in their fixed order after the frozen THF1 record:
/// the support-ability state (SUP1), the MNK hand-to-hand toolkit (MHH1), the
/// earned merits (MRT1), the earned artifact pieces (ART1) and the quested
/// weapon-skill unlocks (WSU1). Save103 and journal r89 carry all five; older
/// revisions keep their exact sizes and decoders.
pub(crate) const SUPPORT_ABILITIES_SIZE: usize =
    THF_SIZE + world_core::support_abilities::RECORD_SIZE;
pub(crate) const MNK_TOOLKIT_SIZE: usize =
    SUPPORT_ABILITIES_SIZE + world_core::mnk_toolkit::RECORD_SIZE;
pub(crate) const MERITS_SIZE: usize = MNK_TOOLKIT_SIZE + world_core::merits::RECORD_SIZE;
pub(crate) const ARTIFACTS_SIZE: usize = MERITS_SIZE + world_core::artifact_chains::RECORD_SIZE;
pub(crate) const WEAPON_UNLOCKS_SIZE: usize =
    ARTIFACTS_SIZE + world_core::weapon_skill_unlocks::RECORD_SIZE;
/// Appended JAB8 pack extents, in their fixed order after the frozen JAB7 tail:
/// the skillchain record (SCB1), the six earned merit weapon-skill bits (MWS1)
/// and that pack's one adoption byte. Save104 and journal r90 carry them; older
/// revisions keep their exact sizes and decoders. The appended equipment
/// modifiers are derived from the shared bag, so they hold no record of their
/// own.
pub(crate) const SKILLCHAINS_SIZE: usize =
    WEAPON_UNLOCKS_SIZE + world_core::skillchains::RECORD_SIZE;
pub(crate) const MERIT_WEAPON_SKILLS_SIZE: usize =
    SKILLCHAINS_SIZE + world_core::merit_weapon_skills::RECORD_SIZE + 1;
pub(crate) const JAB8_SIZE: usize = MERIT_WEAPON_SKILLS_SIZE;
pub(crate) const QUBIA_SIZE: usize = JAB8_SIZE + world_core::qubia_challenge::RECORD_SIZE;
pub(crate) const HORLAIS_SIZE: usize = QUBIA_SIZE + world_core::horlais_challenge::RECORD_SIZE;
pub(crate) const CASTLE_ZVAHL_SIZE: usize =
    HORLAIS_SIZE + world_core::castle_zvahl_challenge::RECORD_SIZE;
/// Appended general-attribute merit record; save107 remains an exact predecessor.
pub(crate) const GENERAL_MERITS_SIZE: usize =
    CASTLE_ZVAHL_SIZE + world_core::merits::GENERAL_RECORD_SIZE;
/// Appended companion Stona/Viruna cooldown record; save108 remains exact.
pub(crate) const STATUS_RECOVERY_SIZE: usize =
    GENERAL_MERITS_SIZE + world_core::party_battle::STATUS_RECOVERY_SIZE;
/// Appended general Vitality merit policy; save109 remains an exact predecessor.
pub(crate) const GENERAL_VITALITY_SIZE: usize =
    STATUS_RECOVERY_SIZE + world_core::merits::GENERAL_VITALITY_RECORD_SIZE;
/// Appended actor-scoped combat Curse and companion Cursna cooldown record;
/// save110 remains byte-for-byte readable.
pub(crate) const CURSE_CURSNA_SIZE: usize =
    GENERAL_VITALITY_SIZE + world_core::party_battle::CURSE_CURSNA_SIZE;
/// Appended general Dexterity merit; save111 remains byte-for-byte readable.
pub(crate) const GENERAL_DEXTERITY_SIZE: usize =
    CURSE_CURSNA_SIZE + world_core::merits::GENERAL_DEXTERITY_RECORD_SIZE;
/// Appended AGI/INT/MND/CHR merit categories; save112 remains exact.
pub(crate) const GENERAL_ATTRIBUTE_EXTENSION_SIZE: usize =
    GENERAL_DEXTERITY_SIZE + world_core::merits::GENERAL_ATTRIBUTE_EXTENSION_RECORD_SIZE;
/// Appended Group-1 Evasion merit category; save113 remains exact.
pub(crate) const GROUP1_MERITS_SIZE: usize =
    GENERAL_ATTRIBUTE_EXTENSION_SIZE + world_core::merits::GROUP1_RECORD_SIZE;
/// Append-only companion AI cooldown sidecar; save114 remains byte-identical.
pub(crate) const COMPANION_AI_SIZE: usize =
    GROUP1_MERITS_SIZE + world_core::party_battle::AI_RECASTS_SIZE;
/// Appended companion Esuna/Erase/Sacrifice cooldown record; save115 remains
/// byte-for-byte readable.
pub(crate) const STATUS_CLEANSE_SIZE: usize =
    COMPANION_AI_SIZE + world_core::party_battle::STATUS_CLEANSE_SIZE;
/// Appended EXP for the fourteen roster-only jobs; save116 remains byte-for-byte
/// readable and no earlier field moves.
pub(crate) const ROSTER_XP_SIZE: usize = STATUS_CLEANSE_SIZE + world_core::jobs::ROSTER_XP_RECORD;
/// Appended Bastok/Windurst mission progress; save117 remains readable.
pub(crate) const OTHER_NATIONS_SIZE: usize =
    ROSTER_XP_SIZE + world_core::other_nations::RECORD_SIZE;
pub(crate) const SUPPORT_JOB_SIZE: usize =
    OTHER_NATIONS_SIZE + world_core::support_job::EXTENSION_SIZE;
pub(crate) const PALADIN_SIZE: usize = SUPPORT_JOB_SIZE + world_core::paladin::RECORD_SIZE;
pub(crate) const WAVE_A_SIZE: usize = PALADIN_SIZE + world_core::paladin_rewards::RECORD_SIZE;
pub(crate) const RANGED_WS_SIZE: usize =
    WAVE_A_SIZE + world_core::ranged_weapon_skills::RECORD_SIZE;
pub(crate) const WAVE_B_SIZE: usize = RANGED_WS_SIZE + world_core::blade_skills::RECORD_SIZE;
pub(crate) const DARK_KNIGHT_SIZE: usize = WAVE_B_SIZE + world_core::dark_knight::RECORD_SIZE;
pub(crate) const DARK_MAGIC_SIZE: usize = DARK_KNIGHT_SIZE + world_core::dark_magic::RECORD_SIZE;
pub(crate) const WAVE_D_DRK_SIZE: usize =
    DARK_MAGIC_SIZE + world_core::dark_knight_rewards::RECORD_SIZE;
pub(crate) const RANGER_SIZE: usize = WAVE_D_DRK_SIZE + world_core::ranger::RECORD_SIZE;
pub(crate) const WAVE_D_RNG_SIZE: usize = RANGER_SIZE + world_core::ranger_rewards::RECORD_SIZE;
pub(crate) const SAMURAI_SIZE: usize = WAVE_D_RNG_SIZE + world_core::samurai::RECORD_SIZE;
pub(crate) const WAVE_D_SAM_SIZE: usize = SAMURAI_SIZE + world_core::samurai_rewards::RECORD_SIZE;
/// Append-only shared pet field after frozen Samurai123.
pub(crate) const PET_SIZE: usize = WAVE_D_SAM_SIZE + world_core::pets::RECORD_SIZE;
/// BST runtime and earned receipts append after the complete shared pet record.
pub(crate) const BEASTMASTER_STATE_SIZE: usize = PET_SIZE + world_core::beastmaster::RECORD_SIZE;
pub(crate) const BEASTMASTER_REWARDS_SIZE: usize =
    BEASTMASTER_STATE_SIZE + world_core::beastmaster_rewards::RECORD_SIZE;
pub(crate) const BEASTMASTER_SIZE: usize =
    BEASTMASTER_REWARDS_SIZE + world_core::pet_effects::RECORD_SIZE;
/// DRG runtime and earned receipts follow the complete BST125 record.
pub(crate) const DRAGOON_STATE_SIZE: usize = BEASTMASTER_SIZE + world_core::dragoon::RECORD_SIZE;
pub(crate) const DRAGOON_SIZE: usize =
    DRAGOON_STATE_SIZE + world_core::dragoon_rewards::RECORD_SIZE;
/// SMN runtime, earned receipts and persistent party Wards append after DRG126.
pub(crate) const SUMMONER_STATE_SIZE: usize = DRAGOON_SIZE + world_core::summoner::RECORD_SIZE;
pub(crate) const SUMMONER_REWARDS_SIZE: usize =
    SUMMONER_STATE_SIZE + world_core::summoner_rewards::RECORD_SIZE;
pub(crate) const SUMMONER_SIZE: usize =
    SUMMONER_REWARDS_SIZE + world_core::summoner_wards::RECORD_SIZE;
pub(crate) const PUPPETMASTER_STATE_SIZE: usize =
    SUMMONER_SIZE + world_core::puppetmaster::RECORD_SIZE;
pub(crate) const PUPPETMASTER_SIZE: usize =
    PUPPETMASTER_STATE_SIZE + world_core::puppetmaster_rewards::RECORD_SIZE;
pub(crate) const PUPPETMASTER_EFFECTS_SIZE: usize =
    PUPPETMASTER_SIZE + world_core::puppetmaster_effects::RECORD_SIZE;
pub(crate) const PUPPETMASTER_TRIGGERS_SIZE: usize =
    PUPPETMASTER_EFFECTS_SIZE + world_core::puppetmaster_triggers::RECORD_SIZE;
pub(crate) const PUPPETMASTER_FEEDBACK_SIZE: usize =
    PUPPETMASTER_TRIGGERS_SIZE + world_core::puppetmaster_feedback::RECORD_SIZE;
pub(crate) const PUPPETMASTER_CIRCUITS_SIZE: usize =
    PUPPETMASTER_FEEDBACK_SIZE + world_core::puppetmaster_circuits::RECORD_SIZE;
pub(crate) const PUPPETMASTER_DAMAGE_SIZE: usize =
    PUPPETMASTER_CIRCUITS_SIZE + world_core::puppetmaster_damage::RECORD_SIZE;
pub(crate) const PUPPETMASTER_TOOLKIT_SIZE: usize =
    PUPPETMASTER_DAMAGE_SIZE + world_core::puppetmaster_toolkit::RECORD_SIZE;
/// Source-only135 appends PPQ1 and its independent PPW1 witness after complete134.
pub(crate) const PUPPETMASTER_TRIAL_SIZE: usize = PUPPETMASTER_TOOLKIT_SIZE
    + world_core::puppetmaster_trial::RECORD_SIZE
    + world_core::puppetmaster_trial_witness::RECORD_SIZE;
pub(crate) const PUPPETMASTER_INSTANCE_SIZE: usize = PUPPETMASTER_TRIAL_SIZE
    + world_core::puppetmaster_trial_instance::RECORD_SIZE
    + world_core::puppetmaster_trial_effects::RECORD_SIZE;
pub(crate) const PUPPETMASTER_TRIAL_RUNTIME_SIZE: usize =
    PUPPETMASTER_INSTANCE_SIZE + world_core::puppetmaster_trial_runtime::RECORD_SIZE;
pub(crate) const PUPPETMASTER_STRINGING_SIZE: usize =
    PUPPETMASTER_TRIAL_RUNTIME_SIZE + world_core::puppetmaster_stringing::RECORD_SIZE;
pub(crate) const PUPPETMASTER_AUXILIARY_SIZE: usize =
    PUPPETMASTER_STRINGING_SIZE + world_core::puppetmaster_auxiliary::RECORD_SIZE;
pub(crate) const PUPPETMASTER_GEAR_EFFECTS_SIZE: usize =
    PUPPETMASTER_AUXILIARY_SIZE + world_core::puppetmaster_gear_effects::RECORD_SIZE;
/// Conditional Bard142 appends independent records; all prior extents stay exact.
pub(crate) const BARD_KNOWLEDGE_SIZE: usize =
    PUPPETMASTER_GEAR_EFFECTS_SIZE + world_core::bard_knowledge::RECORD_SIZE;
pub(crate) const BARD_RUNTIME_SIZE: usize =
    BARD_KNOWLEDGE_SIZE + world_core::bard_runtime::RECORD_SIZE;
pub(crate) const BARD_SIZE: usize = BARD_RUNTIME_SIZE + world_core::bard_effects::RECORD_SIZE;
pub(crate) const BARD_TEMPO_SIZE: usize = BARD_SIZE + world_core::bard_tempo::RECORD_SIZE;
pub(crate) const AMBIENT_SIZE: usize = BARD_TEMPO_SIZE + world_core::ambient_combat::RECORD_SIZE;
/// Conditional save145 carries used mixed-native history after the save144 body.
pub(crate) const MIXED_SAVE_VERSION: u32 = 145;
/// Conditional save146 additionally carries earned Bard artifact claims (BRW1)
/// before an optional (possibly empty) mixed envelope.
pub(crate) const BARD_REWARDS_SAVE_VERSION: u32 = 146;
/// Conditional save147 additionally carries an active Utsusemi image (UTS1)
/// after the BRW1 record (all zero when unused), the NIN1 ninjutsu runtime and
/// the gated Blue Magic book (BLU1), Phantom Roll (COR1), Dancer state
/// (DNC1), key items (KEY1), Zilart progress (ZIL1), battlefields (BCF1) and
/// Scholar Arts (SCH1), each all zero when unused.
pub(crate) const NINJA_SAVE_VERSION: u32 = 147;
/// Conditional save148 is the save147 tail followed by the Chains of
/// Promathia progress (COP1) and battlefield ledger (BCF2) records, chosen
/// only when either is used; every other save keeps its exact older bytes.
pub(crate) const PROMATHIA_SAVE_VERSION: u32 = 148;
/// Conditional save149 is the save148 tail followed by the Treasures of Aht
/// Urhgan progress (AHT1) and battlefield ledger (BCF4) records, chosen only
/// when either is used (28B); every other save keeps its exact older bytes.
pub(crate) const AHT_URHGAN_SAVE_VERSION: u32 = 149;
/// Used WHE1 history appends its24-byte experiment record to the complete
/// save149 tail. Unused histories retain every predecessor byte and version.
pub(crate) const WINDURST_EXPERIMENT_SAVE_VERSION: u32 = 151;
const _: () = assert!(WINDURST_EXPERIMENT_SAVE_VERSION != crate::presentation::SAVE_VERSION);
/// Used WHC1 appends its24-byte orb record after the complete save151 tail.
/// The preceding WHE1 record is canonical zero when1-1 was not adopted.
pub(crate) const WINDURST_CHARGE_SAVE_VERSION: u32 = 152;
const _: () = assert!(WINDURST_CHARGE_SAVE_VERSION != crate::presentation::SAVE_VERSION);
pub(crate) const FIRE_WITNESS_SAVE_VERSION: u32 = 153;
/// re751: used TEL1 (registered Home Points, Survival Guides and outposts,
/// and the set home point) appends its 48-byte record after the complete
/// save153 tail (whose FWI1 record is canonical zero when unused). Unused
/// teleport history keeps every predecessor byte and version.
pub(crate) const WARP_NETWORK_SAVE_VERSION: u32 = 154;
const _: () = assert!(WARP_NETWORK_SAVE_VERSION != crate::presentation::SAVE_VERSION);
/// re772: a population above the inline 128 rows (`area::LEGACY_ACTORS`;
/// the area bound is now `area::MAX_ACTORS`) appends the actor extension
/// record (AXT1, `world_core::actor_extension`) after the complete save154
/// tail (whose TEL1 record is canonical zero when unused). The inline
/// encounter, pose and Steal claim records keep their frozen extents and
/// first 128 rows. Every smaller population keeps its predecessor version
/// and bytes; builds before re772 refuse a save155.
pub(crate) const ACTOR_EXTENSION_SAVE_VERSION: u32 = 155;
const _: () = assert!(ACTOR_EXTENSION_SAVE_VERSION != crate::presentation::SAVE_VERSION);
/// re775: a used Mog House record (MOG1, `world_core::mog_house`: the Mog
/// Safe and an open visit) appends its record after the complete save155
/// tail, whose AXT1 actor extension is canonical zero when the population
/// fits the inline rows. Every save without a used Mog House keeps its
/// predecessor version and bytes; builds before re775 refuse a save156.
pub(crate) const MOG_HOUSE_SAVE_VERSION: u32 = 156;
const _: () = assert!(MOG_HOUSE_SAVE_VERSION != crate::presentation::SAVE_VERSION);
/// re794: used retail merits (RMT1, `world_core::retail_merits`: limit
/// points, merit points, the 274 upgrades and limit mode) append their
/// record after the complete save156 tail, whose AXT1 and MOG1 slots are
/// canonical (zero / the empty Mog House) when unused. The engine's merit
/// books mirror the retail ranks and are stripped from the frozen records
/// (`world_core::retail_merit_books`). Every save without used retail merits
/// keeps its predecessor version and bytes; builds before re794 refuse a
/// save157 (an unknown tail version).
pub(crate) const RETAIL_MERITS_SAVE_VERSION: u32 = 157;
const _: () = assert!(RETAIL_MERITS_SAVE_VERSION != crate::presentation::SAVE_VERSION);
/// re795: a used expansion job record (XJ2, `world_core::jobs::Career::
/// encode_expansion`: Geomancer and Rune Fencer's unlock and EXP) appends
/// after the complete save157 tail, whose RMT1 slot is all zero when retail
/// merits are unused. XJ2 completes the career, so it is restored inside the
/// body decode, beside XJ1. Every save without an unlocked expansion job
/// keeps its predecessor version and bytes; builds before re795 refuse a
/// save158 (an unknown tail version).
pub(crate) const EXPANSION_JOBS_SAVE_VERSION: u32 = 158;
const _: () = assert!(EXPANSION_JOBS_SAVE_VERSION != crate::presentation::SAVE_VERSION);
/// re797: used Wings of the Goddess progress (WTG1, `world_core::wotg`: the
/// current WotG mission and the registered Cavernous Maws) appends its
/// 16-byte record after the complete save158 tail, whose XJ2 slot is all
/// zero when no expansion job is unlocked. Every save without WTG1 keeps its
/// predecessor version and bytes; builds before re797 refuse a save159 (an
/// unknown tail version).
pub(crate) const WINGS_SAVE_VERSION: u32 = 159;
const _: () = assert!(WINGS_SAVE_VERSION != crate::presentation::SAVE_VERSION);
/// re799: used job points (JPT1, `world_core::job_points`: per job capacity
/// points, job points and the ten type ranks) append their 320-byte record
/// after the complete save159 tail, whose WTG1 slot is all zero when no
/// Wings of the Goddess progress is recorded. Every save without JPT1 keeps
/// its predecessor version and bytes; builds before re799 refuse a save160
/// (an unknown tail version).
pub(crate) const JOB_POINTS_SAVE_VERSION: u32 = 160;
const _: () = assert!(JOB_POINTS_SAVE_VERSION != crate::presentation::SAVE_VERSION);
/// re802: a used Crystal War quest log (CWQ1, `world_core::crystal_war`:
/// the quests' status, the campaign allegiance, the Crystal War key items
/// and the served quests' variables) appends its 48-byte record after the
/// complete save160 tail, whose JPT1 slot is all zero when no job points
/// are used. A save162 carries this slot too (all zero when unused), before
/// its XSP1. Every save without CWQ1 keeps its predecessor version and
/// bytes; builds before re802 refuse a save161 (an unknown tail version).
pub(crate) const CRYSTAL_WAR_SAVE_VERSION: u32 = 161;
const _: () = assert!(CRYSTAL_WAR_SAVE_VERSION != crate::presentation::SAVE_VERSION);
/// re801: the shared spells past the frozen 208 slots (XSP1,
/// `world_core::expansion_magic`: knowledge and recasts keyed by spell id,
/// an expansion spell's cast, the party's Shell V/Regen IV/Crusade/
/// Baramnesia timers) and the trained Geomancy/Handbell skills (XGS1,
/// `world_core::expansion_gear`) append 336 bytes after the complete save160
/// tail, whose JPT1 slot is all zero when no job points are used. A bag
/// holding one of re801's items (the Geomancer/Rune Fencer gear, the new
/// scrolls) also selects it, so a build that cannot name them refuses the
/// version rather than an item. Every other save keeps its predecessor
/// version and bytes; builds before re801 refuse a save162. re802: save161's
/// CWQ1 slot sits before XSP1 (all zero when unused), so a save162 written
/// by re801's build alone (without that slot) is refused.
pub(crate) const EXPANSION_SPELLS_SAVE_VERSION: u32 = 162;
const _: () = assert!(EXPANSION_SPELLS_SAVE_VERSION != crate::presentation::SAVE_VERSION);
/// re803: used Abyssea progress (AYS1, `world_core::abyssea`: "A Journey
/// Begins" / "The Truth Beckons", Traverser Stones, cruor, stored visitant
/// time and the activated Veridical Confluxes) appends its 40-byte record
/// after the complete save162 tail, whose XSP1 and XGS1 slots are all zero
/// when no expansion spell or Geomancy skill is used. Every save without
/// AYS1 keeps its predecessor version and bytes; builds before re803 refuse
/// a save163 (an unknown tail version). (re802 may take 161 in parallel;
/// its slot then sits before save162's.)
pub(crate) const ABYSSEA_SAVE_VERSION: u32 = 163;
const _: () = assert!(ABYSSEA_SAVE_VERSION != crate::presentation::SAVE_VERSION);
/// re810: held atma or a Lunar Abyssite (AYA1, `world_core::abyssea`'s
/// atma extension, 32 bytes) appends after the complete save163 tail, whose
/// AYS1 slot then always carries its magic. Every save without AYA1 keeps
/// its predecessor version and bytes; builds before re810 refuse a save164
/// (an unknown tail version).
pub(crate) const ATMA_SAVE_VERSION: u32 = 164;
const _: () = assert!(ATMA_SAVE_VERSION != crate::presentation::SAVE_VERSION);
/// re816: used Seekers of Adoulin progress (SOA1, `world_core::soa`, 32
/// bytes) appends after the complete save164 tail, whose AYS1 and AYA1
/// slots are then all zero when unused. Every save without SOA1 keeps its
/// predecessor version and bytes; builds before re816 refuse a save165 (an
/// unknown tail version).
pub(crate) const ADOULIN_SAVE_VERSION: u32 = 165;
const _: () = assert!(ADOULIN_SAVE_VERSION != crate::presentation::SAVE_VERSION);
/// re823: used Trust progress or called alter egos (TRU1,
/// `world_core::trust`, 176 bytes) append after the complete save165 tail,
/// whose AYS1, AYA1 and SOA1 slots are then all zero when unused. Every save
/// without TRU1 keeps its predecessor version and bytes; builds before
/// re823 refuse a save166 (an unknown tail version). re831: TRU1 is always
/// the re823 208-byte record; running call recasts are kept beside the file
/// (`crate::trust_recasts`). re830's saves with recast entries after TRU1
/// are read (and so `MIXED_SAVE_MAX` keeps room for them), never written.
pub(crate) const TRUST_SAVE_VERSION: u32 = 166;
const _: () = assert!(TRUST_SAVE_VERSION != crate::presentation::SAVE_VERSION);
/// Field spawn revision 28: a population above AXT1's 384 rows
/// (`area::EXTENSION_ACTORS`; the area bound is now 512) appends the second
/// actor extension record (AXT2, `world_core::actor_extension`) after the
/// complete save166 tail, whose TRU1 slot is then all zero when Trust is
/// unused. Every smaller population keeps its predecessor version and bytes;
/// builds before revision 28 refuse a save167 (an unknown tail version).
pub(crate) const WIDE_AREA_SAVE_VERSION: u32 = 167;
const _: () = assert!(WIDE_AREA_SAVE_VERSION != crate::presentation::SAVE_VERSION);
pub(crate) const EXPANSION_SPELLS_TAIL: usize =
    world_core::expansion_magic::RECORD_SIZE + world_core::expansion_gear::RECORD_SIZE;
pub(crate) const MIXED_SAVE_MAX: usize = AMBIENT_SIZE
    + world_core::bard_rewards::RECORD_SIZE
    + world_core::ninja_shadows::RECORD_SIZE
    + world_core::ninja_runtime::RECORD_SIZE
    + world_core::blue_set::RECORD_SIZE
    + world_core::corsair_rolls::RECORD_SIZE
    + world_core::dancer::RECORD_SIZE
    + world_core::key_items::RECORD_SIZE
    + world_core::mission_line::RECORD_SIZE
    + world_core::battlefield::RECORD_SIZE
    + world_core::scholar::RECORD_SIZE
    + world_core::mission_line::RECORD_SIZE
    + world_core::battlefield::RECORD_SIZE
    + world_core::mission_line::RECORD_SIZE
    + world_core::battlefield::RECORD_SIZE
    + world_core::windurst_experiment::RECORD_SIZE
    + world_core::windurst_charge::RECORD_SIZE
    + world_core::fire_witness::RECORD_SIZE
    + world_core::warp_network::RECORD_SIZE
    + world_core::actor_extension::RECORD_SIZE
    + world_core::mog_house::RECORD_SIZE
    + world_core::retail_merits::RECORD_SIZE
    + world_core::jobs::EXPANSION_RECORD
    + world_core::wotg::RECORD_SIZE
    + world_core::job_points::RECORD_SIZE
    + world_core::crystal_war::RECORD_SIZE
    + EXPANSION_SPELLS_TAIL
    + world_core::abyssea::RECORD_SIZE
    + world_core::abyssea::ATMA_RECORD_SIZE
    + world_core::soa::RECORD_SIZE
    + world_core::trust::RECORD_SIZE
    + world_core::trust::MAX_RECASTS * world_core::trust::RECAST_ENTRY
    + world_core::actor_extension::RECORD2_SIZE
    + 4
    + world_core::authority::MIXED_NATIVE_MAX_ENVELOPE;
static TEMP_ID: AtomicU64 = AtomicU64::new(0);
thread_local! {
    /// re831: set only while checking that bytes re830 wrote (call recasts
    /// appended after TRU1) are canonical; every write leaves it clear.
    static RE830_RECASTS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// How many records this thread read whose HP or MP stood above what the
    /// record holds on its own (`Snapshot::lower_to_record`).
    static LOWERED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
/// A record read now is not the bytes it would write: a maximum differs from
/// the one of the build that wrote it.
fn note_lowered() {
    LOWERED.with(|n| n.set(n.get() + 1));
}
/// The companions' HP and MP as a save's bytes hold them.
fn recorded_companions(bytes: &[u8]) -> world_core::trust::Resources {
    world_core::party_battle::State::recorded_resources(
        bytes[GROUP_SIZE - 8..PARTY_COMBAT_SIZE - 8]
            .try_into()
            .expect("the companion battle's record"),
    )
}
/// `read`, and whether it lowered a record's HP or MP. Such a file is not
/// the bytes its records write now, so the canonical check does not hold.
/// Nor is one that names a piece of gear by a number of the engine's own
/// (`world_core::inventory::noting_former`).
pub(crate) fn noting_lowered<T>(read: impl FnOnce() -> T) -> (T, bool) {
    let before = LOWERED.with(std::cell::Cell::get);
    let (out, former) = world_core::inventory::noting_former(read);
    (out, former || LOWERED.with(std::cell::Cell::get) != before)
}
/// re831: `encode` in re830's TRU1 layout (recast entries after the record),
/// only to compare a decoded re830 save or journal with its bytes.
pub(crate) fn re830_layout<T>(encode: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            RE830_RECASTS.with(|f| f.set(self.0));
        }
    }
    let _restore = Restore(RE830_RECASTS.with(|f| f.replace(true)));
    encode()
}

/// Keep the source validator off the large legacy validation stack. Borrowing
/// avoids materializing two complete character/checkpoint copies on every call.
#[inline(never)]
fn validate_puppetmaster_trial_source(saved: &Snapshot) -> Result<(), String> {
    if !saved.puppetmaster_trial.used()
        && !saved.puppetmaster_witness.used()
        && !saved.puppetmaster_instance.used()
        && !saved.puppetmaster_trial_effects.used()
        && !saved.puppetmaster_trial_runtime.used()
    {
        return Ok(());
    }
    use world_core::puppetmaster_trial_witness as witness;
    saved
        .puppetmaster_trial
        .validate_inventory(saved.inventory, saved.storage)?;
    let source_round = {
        let portable_data = saved.data();
        portable_data.battle_group.rounds(portable_data.practice)
    }
    .into_iter()
    .flatten()
    .find(|r| r.opponent.npc_id() == witness::SOURCE_ACTOR);
    let context = witness::Context {
        trial: &saved.puppetmaster_trial,
        career: saved.career,
        rewards: &saved.puppetmaster_rewards,
        toolkit: &saved.puppetmaster_toolkit,
        feedback: &saved.puppetmaster_feedback,
        scene: saved.zone,
        population: saved.area_identity,
        source_round,
        tick: saved.clock.ticks(),
        health: saved.health,
        source_available: true,
        circuit_active: saved.castle_zvahl_challenge.phase()
            == world_core::castle_zvahl_challenge::Phase::Active,
    };
    saved.puppetmaster_trial_runtime.validate()?;
    let validator = if saved.puppetmaster_trial_runtime.adopted() {
        world_core::puppetmaster_trial_runtime_context::validate_runtime
    } else {
        world_core::puppetmaster_trial_runtime_context::validate
    };
    validator(
        context,
        saved.puppetmaster_witness,
        saved.puppetmaster_instance,
        saved.puppetmaster_trial_effects,
        saved.pets,
    )?;
    if saved.puppetmaster_trial_runtime.adopted() {
        world_core::puppetmaster_trial_runtime::validate_records(
            world_core::puppetmaster_trial_runtime::Validation {
                trial: &saved.puppetmaster_trial,
                instance: saved.puppetmaster_instance,
                effects: saved.puppetmaster_trial_effects,
                runtime: saved.puppetmaster_trial_runtime,
                pets: &saved.pets,
                puppetmaster: &saved.puppetmaster,
                feedback: &saved.puppetmaster_feedback,
                toolkit: &saved.puppetmaster_toolkit,
                circuits: &saved.puppetmaster_circuits,
                career: saved.career,
                health: saved.health,
                scene: saved.zone,
                population: saved.area_identity,
                tick: saved.clock.ticks(),
                round: saved.practice,
                group_active: saved.battle_group.active(),
            },
        )?;
    }
    Ok(())
}

/// Deterministic content fingerprint/checksum, not a security boundary.
pub fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    })
}

/// Content identity includes the baked world coordinate convention. Earlier
/// unreflected-world poses must not silently load into upward-Y scenes.
pub fn zone_identity(bytes: &[u8]) -> u64 {
    fingerprint(bytes) ^ fingerprint(b"FFXI engine world: upward Y reflection v1")
}

/// Presentation preferences stored alongside the host's generated world record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    data: std::sync::Arc<SnapshotData>,
}
impl Snapshot {
    pub fn new(data: SnapshotData) -> Self {
        Self {
            data: std::sync::Arc::new(data),
        }
    }
    pub fn data(&self) -> &SnapshotData {
        &self.data
    }
    pub fn data_mut(&mut self) -> &mut SnapshotData {
        std::sync::Arc::make_mut(&mut self.data)
    }
}
impl std::ops::Deref for Snapshot {
    type Target = SnapshotData;
    fn deref(&self) -> &Self::Target {
        self.data()
    }
}
impl std::ops::DerefMut for Snapshot {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.data_mut()
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct SnapshotData {
    pub mixed: world_core::mixed_native::Extensions,
    pub area_identity: u64,
    pub area_combat: world_core::area_combat::Population,
    pub area_motion: world_core::area_motion::Motion,
    pub area_loot: world_core::area_loot::Binding,
    pub area_shop: world_core::area_shop::Binding,
    pub storage: world_core::storage::Storage,
    pub wallet: world_core::currency::Wallet,
    pub area_objective: world_core::area_objective::Progress,
    pub nation_mission: world_core::nation_mission::Progress,
    pub other_nations: world_core::other_nations::State,
    pub windurst_experiment: world_core::windurst_experiment::State,
    pub windurst_charge: world_core::windurst_charge::State,
    pub fire_witness: world_core::fire_witness::State,
    /// re751: TEL1, all zero when unused.
    pub warp_book: world_core::warp_network::Book,
    /// re797: WTG1 (save159), default when unused.
    pub wotg: world_core::wotg::Progress,
    /// re803: AYS1 (save163), default when unused.
    pub abyssea: world_core::abyssea::Record,
    /// re816: SOA1 (save165), default when unused.
    pub soa: world_core::soa::Record,
    /// re846: earned titles (never in the main bytes; `crate::extras`).
    pub titles: world_core::titles::Titles,
    /// re847: the item rewards given (never in the main bytes).
    pub claimed: world_core::item_awards::Claimed,
    /// re876: crafting skills, ranks and the satchel (never in the main
    /// bytes; `crate::crafts`).
    pub crafts: world_core::crafting::Record,
    /// re878: fishing gear, creel and random state (never in the main
    /// bytes; `crate::fishing`).
    pub fishing: world_core::fishing::Record,
    /// re916: fishing attire and the day's catches (never in the main
    /// bytes; `crate::angling`).
    pub angling: world_core::fishing::Angling,
    /// The meal the character is under (kept beside the save, `.meal`).
    pub meal: world_core::meals::Meal,
    /// Conquest points and the Signet's time left (kept beside the save,
    /// `crate::conquest`).
    pub conquest: world_core::conquest::Record,
    /// Records of Eminence (kept beside the save, `crate::roe`).
    pub roe: world_core::roe::Record,
    /// The Mog House room (kept beside the save, `crate::mog_room`).
    pub mog_room: world_core::mog_room::Record,
    /// The side systems (kept beside the save, `crate::side_systems`).
    pub side: world_core::side_systems::Record,
    /// A Crystalline Prophecy's mission and key items (kept beside the
    /// save, `crate::acp`).
    pub acp: world_core::acp::Record,
    /// The level 76-99 abilities' recasts and effects
    /// (`world_core::post75_abilities`; kept beside the save,
    /// `world_host::post75_abilities`).
    pub post75_abilities: world_core::post75_abilities::Record,
    /// Abilities, effects and chains of `world_core::job_kit` (kept beside
    /// the save, `world_host::job_kit`).
    pub job_kit: world_core::job_kit::Record,
    pub item_uses: world_core::item_uses::Record,
    /// Dynamis progress (`world_core::dynamis`; kept beside the save,
    /// `world_host::dynamis`).
    pub dynamis: world_core::dynamis::Record,
    /// A Moogle Kupo d'Etat's record (kept beside the save, `crate::amk`).
    pub amk: world_core::amk::Record,
    /// A Shantotto Ascension's record (kept beside the save, `crate::asa`).
    pub asa: world_core::asa::Record,
    /// Rhapsodies of Vana'diel's record (kept beside the save, `crate::rov`).
    pub rov: world_core::rov::Record,
    /// Assault progress (kept beside the save, `crate::assault`).
    pub assault: world_core::assault::Record,
    /// Nyzul Isle progress (kept beside the save, `crate::nyzul`).
    pub nyzul: world_core::nyzul::Record,
    /// The Vigil weapons' weapon skill points (`world_core::weapon_points`;
    /// kept beside the save, `crate::weapon_points`).
    pub weapon_points: world_core::weapon_points::Record,
    /// The magic skills (kept beside the save, `world_host::magic_skills`).
    pub magic_skills: world_core::magic_skills::State,
    pub quest_log: world_core::quest_log::Ledger,
    /// re823: TRU1 (save166), default when unused.
    pub trust: world_core::trust::Record,
    /// re775: MOG1 (save156), default when unused.
    pub mog_house: world_core::mog_house::Record,
    pub paladin: world_core::paladin::State,
    pub paladin_rewards: world_core::paladin_rewards::Book,
    pub dark_knight: world_core::dark_knight::State,
    pub dark_magic: world_core::dark_magic::State,
    pub dark_knight_rewards: world_core::dark_knight_rewards::Book,
    pub ranger: world_core::ranger::State,
    pub ranger_rewards: world_core::ranger_rewards::Book,
    pub samurai: world_core::samurai::State,
    pub samurai_rewards: world_core::samurai_rewards::Book,
    pub pets: world_core::pets::Field,
    pub beastmaster: world_core::beastmaster::State,
    pub beastmaster_rewards: world_core::beastmaster_rewards::Book,
    pub dragoon: world_core::dragoon::State,
    pub dragoon_rewards: world_core::dragoon_rewards::Book,
    pub summoner: world_core::summoner::State,
    pub summoner_rewards: world_core::summoner_rewards::Book,
    pub bard_rewards: world_core::bard_rewards::Book,
    pub ninja_shadows: world_core::ninja_shadows::Image,
    pub ninja_runtime: world_core::ninja_runtime::Runtime,
    pub blue_book: world_core::blue_set::Book,
    pub corsair_roll: world_core::corsair_rolls::Runtime,
    pub dancer_state: world_core::dancer::State,
    pub key_items: world_core::key_items::KeyItems,
    pub zilart: world_core::mission_line::Progress,
    pub battlefields: world_core::battlefield::Record,
    pub cop: world_core::mission_line::PromathiaProgress,
    pub cop_battlefields: world_core::battlefield::Ledger<world_core::mission_line::Promathia>,
    pub aht: world_core::mission_line::AhtUrhganProgress,
    pub aht_battlefields: world_core::battlefield::Ledger<world_core::mission_line::AhtUrhgan>,
    pub scholar_state: world_core::scholar::State,
    pub summoner_wards: world_core::summoner_wards::Field,
    pub puppetmaster: world_core::puppetmaster::State,
    pub puppetmaster_rewards: world_core::puppetmaster_rewards::Book,
    pub puppetmaster_effects: world_core::puppetmaster_effects::Field,
    pub puppetmaster_triggers: world_core::puppetmaster_triggers::Field,
    pub puppetmaster_feedback: world_core::puppetmaster_feedback::Field,
    pub puppetmaster_circuits: world_core::puppetmaster_circuits::Field,
    pub puppetmaster_damage: world_core::puppetmaster_damage::Field,
    pub puppetmaster_toolkit: world_core::puppetmaster_toolkit::Field,
    pub puppetmaster_trial: world_core::puppetmaster_trial::Field,
    pub puppetmaster_witness: world_core::puppetmaster_trial_witness::Field,
    pub puppetmaster_instance: world_core::puppetmaster_trial_instance::Field,
    pub puppetmaster_trial_effects: world_core::puppetmaster_trial_effects::Field,
    pub puppetmaster_trial_runtime: world_core::puppetmaster_trial_runtime::Field,
    pub puppetmaster_stringing: world_core::puppetmaster_stringing::Field,
    pub puppetmaster_auxiliary: world_core::puppetmaster_auxiliary::Field,
    pub puppetmaster_gear_effects: world_core::puppetmaster_gear_effects::Field,
    pub bard_knowledge: world_core::bard_knowledge::Book,
    pub bard_runtime: world_core::bard_runtime::Runtime,
    pub bard_effects: world_core::bard_effects::Field,
    pub bard_tempo: world_core::bard_tempo::Book,
    pub ambient: world_core::ambient_combat::Roster,
    pub pet_effects: world_core::pet_effects::Field,
    pub royal_mission: world_core::nation_mission::royal::Progress,
    pub stars: world_core::limit_break::stars::Progress,
    pub qubia_challenge: world_core::qubia_challenge::Progress,
    pub horlais_challenge: world_core::horlais_challenge::Progress,
    pub castle_zvahl_challenge: world_core::castle_zvahl_challenge::Progress,
    pub steal: world_core::steal::Book,
    pub steal_claims: world_core::steal::Claims,
    pub special: world_core::special_abilities::State,
    pub maat: world_core::maat::Duel,
    pub item_use: world_core::item_use::Book,
    pub medicine: world_core::medicine::State,
    pub kazham: world_core::kazham::Book,
    pub rank_seven: world_core::nation_mission::rank_seven::Progress,
    pub marauder: world_core::nation_mission::rank_seven::combat::Marauder,
    pub secret_weapon: world_core::nation_mission::rank_seven::secret::Secret,
    pub afflictions: world_core::friendly_afflictions::Field,
    pub field_magic: world_core::field_magic::State,
    pub finale: world_core::nation_mission::finale::Progress,
    pub fountain: world_core::nation_mission::finale::fountain::Pair,
    pub lightbringer: world_core::nation_mission::finale::lightbringer::combat::Dolls,
    pub quests: world_core::quests::Progress,
    pub limit_break: world_core::limit_break::Progress,
    pub battle_group: world_core::battle_group::Group,
    pub battle_magic: world_core::battle_magic::State,
    pub party_battle: world_core::party_battle::State,
    pub zone: u64,
    pub position: [f32; 3],
    pub motion: world_core::falling::Motion,
    pub heading: f32,
    pub walked: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub journey: world_core::journey::Journey,
    pub clock: world_core::clock::WorldClock,
    pub inventory: world_core::inventory::Bag,
    pub progression: world_core::progression::Progress,
    pub career: world_core::jobs::Career,
    pub magic: world_core::magic::Magic,
    pub real_magic: world_core::real_magic::State,
    pub tactical: world_core::tactical::Tactical,
    pub thf: world_core::thf_toolkit::Context,
    pub support_abilities: world_core::support_abilities::Context,
    pub mnk_toolkit: world_core::mnk_toolkit::Context,
    pub merits: world_core::merits::Book,
    pub general_merits: world_core::merits::GeneralBook,
    pub group1_merits: world_core::merits::Group1Book,
    pub skillchains: world_core::skillchains::State,
    pub merit_weapon_skills: world_core::merit_weapon_skills::Context,
    pub merit_weapon_skill_book: world_core::merit_weapon_skills::Book,
    pub artifacts: world_core::artifact_chains::Book,
    pub weapon_skill_unlocks: world_core::weapon_skill_unlocks::Book,
    pub projectile: world_core::ranged_combat::State,
    pub ranged_weapon_skill: world_core::ranged_weapon_skills::Channel,
    pub party_abilities: world_core::party_abilities::Book,
    pub enmity: world_core::enmity::Field,
    pub weapon_skills: world_core::weapon_skills::Context,
    pub weapon_skill_effects: world_core::weapon_skill_effects::Field,
    pub sword_study: world_core::sword_study::Study,
    pub staff_study: world_core::staff_study::Study,
    pub dagger_study: world_core::dagger_study::Study,
    pub hand_study: world_core::hand_study::Study,
    pub poison: world_core::poison::Poison,
    pub loot: world_core::loot::Pool,
    pub role: world_core::roles::Role,
    pub health: world_core::health::Health,
    pub brace: world_core::brace::Brace,
    pub rival: Option<world_core::rival::Record>,
    pub practice: Option<world_core::practice::Round>,
}

impl Snapshot {
    pub(crate) fn combat_rounds(&self) -> Vec<Option<world_core::practice::Round>> {
        let mut rounds = self.battle_group.rounds(self.practice).to_vec();
        if self.ambient.has_rounds() {
            rounds.extend(self.ambient.rounds());
        }
        rounds
    }
    /// Selected runtime content is identified by its exact persisted attempt.
    pub fn world_selection(&self) -> Result<world_core::WorldSelection, String> {
        world_core::WorldSelection::from_context(
            self.zone,
            self.puppetmaster_instance,
            self.puppetmaster_trial,
            self.puppetmaster_trial_runtime,
        )
    }

    pub(crate) fn resource_caps(&self) -> world_core::resources::Caps {
        self.resource_caps_with(self.inventory, self.meal)
    }
    /// The caps of the main record on its own, as it is read back before the
    /// files beside it: without the kept gear (`Bag::split_beside`) and
    /// without the meal.
    fn record_caps(&self) -> world_core::resources::Caps {
        self.resource_caps_with(self.inventory.split_beside().0, Default::default())
    }
    /// This record with the HP and MP the main file can hold on its own,
    /// when the live ones stand above that (kept gear or a meal raises the
    /// maximum); `None` when it holds them already. The difference is not
    /// saved: a continued character starts at the lower maximum.
    pub(crate) fn within_record_caps(&self) -> Option<Self> {
        let caps = self.record_caps();
        if self.health.hp <= caps.hp && self.magic.mana <= caps.mp {
            return None;
        }
        let mut record = self.clone();
        let r = record.data_mut();
        r.health.hp = r.health.hp.min(caps.hp);
        r.magic.clamp_to_cap(caps.mp);
        if r.health.hp == caps.hp && r.magic.mana == caps.mp {
            r.health.resting = None;
        }
        let hp = r.health.hp;
        let synced = (|| {
            if let Some(round) = r.practice.as_mut() {
                if round.active() {
                    round.sync_character(r.career, hp)?;
                } else {
                    round.player_hp = round.player_hp.min(caps.hp);
                }
                r.battle_group.synchronize(round, r.career, hp)?;
            }
            if r.practice.is_some() {
                r.ambient.synchronize(r.practice, r.career, hp)?;
            }
            if r.mixed.owners.used() {
                r.mixed.owners.synchronize(r.career, hp, None)?;
            }
            Ok::<_, String>(())
        })();
        if let Err(error) = synced {
            log::error!("A fight kept its HP while saving: {error}");
        }
        Some(record)
    }
    /// A record as read, before the files beside it: builds up to
    /// 0.142.0-rc15 wrote a journal's HP and MP as they stood under a meal or
    /// kept gear, above what the record holds on its own, and then refused
    /// the file. Such a record comes down to its own maximum.
    fn lower_to_record(&mut self) {
        if let Some(lower) = self.within_record_caps() {
            log::warn!(
                "A saved record held {} HP and {} MP, above its own maximum; lowered to {} and {}",
                self.health.hp,
                self.magic.mana,
                lower.health.hp,
                lower.magic.mana
            );
            *self = lower;
            note_lowered();
        }
    }
    /// MP above the maximum with the gear and meal of this record comes down
    /// to it (gear that lowers the maximum may be put back after the MP was
    /// read; world conditions count for the living character only).
    pub(crate) fn lower_mana(&mut self) {
        let caps = self.resource_caps();
        if self.magic.mana > caps.mp && self.magic.casting.is_none() {
            self.data_mut().magic.clamp_to_cap(caps.mp);
        }
    }
    fn resource_caps_with(
        &self,
        inventory: world_core::inventory::Bag,
        meal: world_core::meals::Meal,
    ) -> world_core::resources::Caps {
        let mut base = world_core::resources::active_caps(
            self.career,
            self.party_battle.race_attributes.race(),
            self.group1_merits,
            false,
            false,
            self.dark_knight,
            self.dark_magic,
            self.dragoon,
        );
        // re794: retail Max HP / Max MP merits.
        base = world_core::retail_merits::apply_caps(base, self.merits.retail, self.career);
        base.hp = base
            .hp
            .saturating_add(
                world_core::bard_equipment::master(
                    self.bard_knowledge.adopted(),
                    self.career,
                    inventory,
                )
                .hp,
            )
            .min(world_core::resources::MAX_RESOURCE);
        world_core::puppetmaster_gear_effects::active_caps(
            self.puppetmaster_gear_effects,
            self.career,
            inventory,
            world_core::resources::with_gear_and_meal(base, self.career, inventory, meal),
            self.real_magic.revival_weakness() > 0,
            self.limit_break.crests.cursed(),
        )
    }
    pub(crate) fn adopt_melee(&mut self) -> Result<bool, String> {
        if !self.party_battle.tiered_magic() {
            return Err("Upgrade companion magic before melee progression".into());
        }
        let career = self.career;
        let proficiency = [
            self.sword_study.proficiency(),
            self.staff_study.proficiency(),
            self.dagger_study.proficiency(),
            self.hand_study.proficiency(),
        ];
        let changed = self.tactical.adopt_melee(career, proficiency)?;
        if changed {
            use world_core::melee_skills::Skill;
            self.sword_study = world_core::sword_study::Study::from_skill_projection(
                self.tactical.skills.raw(Skill::Sword) / 10,
            );
            self.staff_study = world_core::staff_study::Study::from_skill_projection(
                self.tactical.skills.raw(Skill::Staff) / 10,
            );
            self.dagger_study = world_core::dagger_study::Study::from_skill_projection(
                self.tactical.skills.raw(Skill::Dagger) / 10,
            );
            self.hand_study = world_core::hand_study::Study::from_skill_projection(
                self.tactical.skills.raw(Skill::HandToHand) / 10,
            );
        }
        self.validate()?;
        Ok(changed)
    }
    pub fn validate_profile(&self, profile: &crate::identity::Profile) -> Result<(), String> {
        self.validate()?;
        let expected = profile.appearance.stat_race();
        if self
            .party_battle
            .race_attributes
            .race()
            .is_some_and(|race| race != expected)
            || (expected != world_core::attributes::Race::Hume
                && !self.party_battle.race_attributes.enabled())
        {
            return Err("Saved race attributes differ from immutable character profile".into());
        }
        Ok(())
    }
    pub fn validate(&self) -> Result<(), String> {
        // re795: a held Geomancer or Rune Fencer needs its XJ2 unlock.
        self.career.validate_expansion()?;
        self.fire_witness.validate_bound(
            self.area_identity,
            &self.area_combat,
            self.clock.ticks(),
        )?;
        self.fire_witness.validate_cast(self.real_magic)?;
        // Used history persists only as an authenticated save145 envelope
        // bound to this record's actual scene and population.
        if self.mixed.used() {
            crate::checkpoint_ref(self).encode_mixed(self.zone)?;
        }
        self.bard_rewards.validate()?;
        self.ninja_shadows.validate()?;
        self.ninja_runtime.validate()?;
        self.blue_book.validate(world_core::post75::MAX_LEVEL)?;
        self.corsair_roll.validate()?;
        self.dancer_state.validate()?;
        self.key_items.validate()?;
        self.windurst_charge
            .validate_records(self.other_nations, &self.key_items)?;
        self.windurst_experiment
            .validate(self.other_nations, &self.key_items)?;
        self.warp_book.validate()?;
        self.wotg.validate(&self.key_items)?;
        self.abyssea.validate()?;
        self.soa.validate()?;
        self.trust.validate()?;
        self.merits.job_points.validate()?;
        self.mog_house.validate(self.career)?;
        self.zilart.validate()?;
        self.battlefields.validate()?;
        self.cop.validate()?;
        self.cop_battlefields.validate()?;
        self.aht.validate()?;
        self.aht_battlefields.validate()?;
        self.scholar_state.validate()?;
        world_core::bard_context::validate(world_core::bard_context::Records {
            knowledge: &self.bard_knowledge,
            runtime: &self.bard_runtime,
            effects: &self.bard_effects,
            career: self.career,
            inventory: self.inventory,
            storage: self.storage,
            scene: self.zone,
            population: self.area_identity,
        })?;
        self.ranged_weapon_skill.validate(
            self.projectile,
            self.career,
            self.inventory,
            self.zone,
            self.tactical.skills,
        )?;
        if self.ranged_weapon_skill.used()
            && (!self.weapon_skills.enabled()
                || self.tactical.amount() != 0 && self.samurai.paid_payment().is_none())
        {
            return Err("Paid ranged weapon skill requires WSK1 and spent TP".into());
        }
        self.paladin.validate(
            self.career,
            self.health.hp > 0,
            self.paladin_rewards.merits(),
        )?;
        self.paladin_rewards.validate()?;
        self.dark_knight.validate(
            self.career,
            self.health.hp > 0,
            self.dark_knight_rewards.merits(),
        )?;
        self.dark_knight_rewards.validate()?;
        self.ranger.validate(
            self.career,
            self.health.hp > 0,
            self.ranger_rewards.merits(),
        )?;
        self.ranger_rewards.validate()?;
        self.pets.validate(self.career, self.health.hp > 0)?;
        // These validators inspect the same immutable state. A single borrowed
        // conversion avoids separate large Snapshot/Checkpoint stack copies.
        let checkpoint = crate::checkpoint_ref(self);
        world_core::authority::validate_ambient_checkpoint(&checkpoint, self.zone)?;
        // Structural check only; Horde policy availability is enforced by the
        // authority at restore.
        world_core::authority::validate_bard_sleep_checkpoint(&checkpoint, true)?;
        world_core::authority::validate_bard_tempo_checkpoint(&checkpoint, self.zone)?;
        world_core::authority::validate_pet_checkpoint(&checkpoint, self.zone)?;
        world_core::authority::validate_beastmaster_checkpoint(&checkpoint, self.zone)?;
        world_core::authority::validate_dragoon_checkpoint(&checkpoint, self.zone)?;
        world_core::authority::validate_summoner_checkpoint(&checkpoint, self.zone)?;
        world_core::authority::validate_puppetmaster_checkpoint(&checkpoint, self.zone)?;
        self.samurai.validate(
            self.career,
            self.health.hp > 0,
            self.samurai_rewards.merits(),
        )?;
        self.samurai_rewards.validate()?;
        self.samurai_rewards
            .validate_quested_weapon_skill(self.career, self.tactical.skills)?;
        self.samurai.validate_projectile(
            self.projectile.pending(),
            self.projectile.phase(),
            self.ranged_weapon_skill.pending(),
        )?;
        if world_core::samurai::native_level(self.career) > 0
            && self.projectile.phase() == world_core::ranged_combat::Phase::Windup
            && self.ranged_weapon_skill.pending().is_some()
            && self.samurai.paid_payment().is_none()
        {
            return Err("Saved native Samurai ranged WS lacks its paid TP snapshot".into());
        }
        if let Some((scene, target)) = self.samurai.bound_target() {
            if scene != self.zone
                || !self
                    .combat_rounds()
                    .iter()
                    .flatten()
                    .any(|r| r.active() && r.enemy_hp > 0 && r.opponent.npc_id() == target)
            {
                return Err("Saved Samurai effect lacks its living source-bound enemy".into());
            }
        }

        if let Some(ally) = self.samurai.ally() {
            let actor = self.party_battle.actor(ally);
            if !self.career.party().is_active(ally) || !actor.placed || actor.hp == 0 {
                return Err("Saved Samurai ally lacks its active living placement".into());
            }
        }

        self.ranger.validate_projectile(
            self.projectile.pending(),
            self.projectile.phase(),
            self.projectile.remaining(),
            self.ranged_weapon_skill.pending(),
        )?;
        if let Some(target) = self.ranger.bind_target() {
            if !self.combat_rounds().iter().flatten().any(|round| {
                round.active() && round.enemy_hp > 0 && round.opponent.npc_id() == target
            }) {
                return Err("Ranger Shadowbind lacks its living saved target".into());
            }
        }
        self.dark_magic
            .validate_context(self.career, self.health.hp > 0)?;
        self.dark_magic.validate_scene(self.zone)?;
        for (_, target) in [
            self.dark_magic.transfer_source(),
            self.dark_magic.enemy_tp_source(),
        ]
        .into_iter()
        .flatten()
        {
            if !self.combat_rounds().iter().flatten().any(|round| {
                round.opponent.npc_id() == target && round.active() && round.enemy_hp > 0
            }) {
                return Err("Dark magic source is not a living saved enemy".into());
            }
        }
        if let Some(cast) = self.dark_magic.cast() {
            if cast.sealed
                && (!world_core::dark_knight::eligible(
                    self.career,
                    world_core::dark_knight::Ability::DarkSeal,
                    self.dark_knight_rewards.merits(),
                ) || self
                    .dark_knight
                    .recast(world_core::dark_knight::Ability::DarkSeal)
                    == 0
                    || self
                        .dark_knight
                        .active(world_core::dark_knight::Ability::DarkSeal))
            {
                return Err("Sealed dark cast lacks its paid earned Dark Seal".into());
            }
            if self.magic.casting.is_some()
                || self.real_magic.cast().is_some()
                || self.item_use.busy()
                || self.projectile.busy()
                || self.health.resting.is_some()
            {
                return Err("Paid dark cast conflicts with another saved action".into());
            }
            if cast.target.is_some_and(|target| {
                !self.combat_rounds().into_iter().flatten().any(|round| {
                    round.opponent.npc_id() == target && round.active() && round.enemy_hp > 0
                })
            }) {
                return Err("Paid dark cast target has no saved encounter".into());
            }
        }
        self.dark_knight
            .validate_pending_seal(self.real_magic.cast().map(|cast| {
                (
                    cast.spell as u16,
                    cast.target.map_or(0, |target| target.npc_id()),
                )
            }))?;
        // Job-specific allocations are additional sinks in the same earned pool.
        // Keep predecessor validation unchanged when no PLD point is allocated;
        // every new allocation must also account for all existing external sinks.
        // re794: with retail merits the books mirror the retail ranks.
        if !self.merits.retail.active()
            && (self.paladin_rewards.spent() > 0
                || self.dark_knight_rewards.spent() > 0
                || self.ranger_rewards.spent() > 0
                || self.samurai_rewards.spent() > 0
                || self.beastmaster_rewards.spent() > 0
                || self.dragoon_rewards.spent() > 0
                || self.summoner_rewards.spent() > 0
                || self.puppetmaster_rewards.spent() > 0
                || self.bard_knowledge.spent_group(1) > 0
                || self.bard_knowledge.spent_group(2) > 0)
        {
            let represented = u64::from(self.merits.points())
                + u64::from(self.merits.spent())
                + u64::from(self.general_merits.spent())
                + u64::from(self.group1_merits.spent())
                + u64::from(self.merit_weapon_skill_book.learned_count())
                    * u64::from(world_core::merit_weapon_skills::COST)
                + u64::from(self.paladin_rewards.spent())
                + u64::from(self.dark_knight_rewards.spent())
                + u64::from(self.ranger_rewards.spent())
                + u64::from(self.samurai_rewards.spent())
                + u64::from(self.beastmaster_rewards.spent())
                + u64::from(self.dragoon_rewards.spent())
                + u64::from(self.summoner_rewards.spent())
                + u64::from(self.puppetmaster_rewards.spent())
                + u64::from(self.bard_knowledge.spent_group(1))
                + u64::from(self.bard_knowledge.spent_group(2));
            if represented > u64::from(self.merits.earned()) {
                return Err("Job and existing merit allocations exceed the earned pool".into());
            }
        }
        self.real_magic.validate_complete_merits(self.merits)?;
        world_core::merits::GeneralBook::decode(&self.general_merits.encode())?;
        world_core::merits::Group1Book::decode(&self.group1_merits.encode())?;
        self.general_merits
            .with_vitality_record(&self.general_merits.encode_vitality())?;
        self.general_merits
            .with_dexterity_record(&self.general_merits.encode_dexterity())?;
        self.general_merits
            .with_attribute_extension_record(&self.general_merits.encode_attribute_extension())?;
        self.party_abilities.validate(
            self.career,
            self.party_battle.physical,
            self.tactical.abilities,
        )?;
        let mut recruited = 1u8;
        let actors = world_core::enmity::actor_mask(self.career, self.health.hp, self.party_battle);
        for member in world_core::party::Member::ALL {
            let bit = 1 << member as u8;
            let actor = self.party_battle.actor(member);
            if self.career.saved_party().is_recruited(member) {
                recruited |= bit;
            }
            if actor.placed && actor.hp == 0 && self.party_abilities.buff_mask() & bit != 0 {
                return Err("Defeated companion retains Warcry".into());
            }
        }
        if self.party_abilities.buff_mask() & !recruited != 0
            || (self.health.hp == 0 && self.party_abilities.buff_mask() & 1 != 0)
        {
            return Err("Party ability buff has no living recruited recipient".into());
        }
        self.weapon_skills.validate(
            self.career,
            self.party_battle.physical,
            self.tactical.skills,
        )?;
        let allowed: Vec<u32> = self
            .combat_rounds()
            .into_iter()
            .flatten()
            .filter(|r| r.active() && r.enemy_hp > 0)
            .map(|r| r.opponent.npc_id())
            .collect();
        if self.health.hp == 0 && !self.enmity.is_empty() {
            return Err("Defeated player retains local enmity".into());
        }
        self.enmity.validate(
            self.party_abilities.enabled(),
            self.zone,
            self.area_identity,
            &allowed,
            actors,
        )?;
        self.weapon_skill_effects.validate(
            self.weapon_skills,
            self.zone,
            self.area_identity,
            &allowed,
        )?;
        self.party_battle.race_attributes.validate(
            self.career,
            self.inventory,
            self.storage,
            self.party_battle.attributes,
        )?;
        self.tactical.skills.validate_ranged_context(
            self.career,
            self.inventory,
            self.storage,
            self.party_battle.attributes.enabled(),
            self.party_battle.physical.enabled(),
        )?;
        self.projectile
            .validate(self.career, self.inventory, self.zone, self.tactical.skills)?;
        if matches!(
            self.projectile.phase(),
            world_core::ranged_combat::Phase::Windup | world_core::ranged_combat::Phase::Aftershot
        ) && (self.magic.casting.is_some()
            || self.real_magic.cast().is_some()
            || self.item_use.busy()
            || self.medicine.locked(0))
        {
            return Err("Paid projectile conflicts with a saved player action channel".into());
        }
        if let Some(pending) = self.projectile.pending() {
            if !self.area_combat.ids().any(|id| id == pending.target)
                && !self
                    .combat_rounds()
                    .into_iter()
                    .flatten()
                    .any(|round| round.opponent.npc_id() == pending.target)
            {
                return Err(
                    "Saved projectile target is outside its scene population/encounter".into(),
                );
            }
            if self.projectile.aiming()
                && (!self
                    .combat_rounds()
                    .into_iter()
                    .flatten()
                    .any(|round| round.active() && round.opponent.npc_id() == pending.target)
                    || glam::Vec3::from(self.position).distance_squared(pending.start) > 0.0001
                    || self.health.hp == 0
                    || self.motion.airborne())
            {
                return Err(
                    "Paid projectile conflicts with saved activity or active target".into(),
                );
            }
        }
        self.tactical.skills.validate_defense_context(
            self.career,
            self.inventory,
            self.storage,
            self.party_battle.attributes.enabled(),
            self.party_battle.physical.enabled(),
        )?;
        self.tactical.skills.validate_blades_context(
            self.career,
            self.inventory,
            self.storage,
            self.party_battle.attributes.enabled(),
            self.party_battle.physical.enabled(),
        )?;
        self.tactical.skills.validate_extension_context(
            self.career,
            self.inventory,
            self.storage,
            self.party_battle.attributes.enabled(),
            self.party_battle.physical.enabled(),
        )?;
        if (world_core::gear_extensions::owned(self.inventory, self.storage)
            || world_core::blade_gear::owned(self.inventory, self.storage))
            && (!self.party_battle.attributes.enabled() || !self.party_battle.physical.enabled())
        {
            return Err("Wave B equipment requires adopted attributes/melee".into());
        }
        world_core::progression_gear::validate_character(
            self.career,
            self.inventory,
            self.storage,
            self.party_battle.physical.enabled(),
            self.party_battle.attributes.enabled(),
        )?;
        self.medicine.validate_storage(self.storage)?;
        self.field_magic.validate(
            self.zone,
            &self.combat_rounds(),
            self.real_magic.control_enabled() && self.afflictions.enabled(),
        )?;
        self.storage.validate(self.career)?;
        if !self.real_magic.party_enabled()
            && self
                .inventory
                .stacks
                .iter()
                .chain(self.storage.slots())
                .any(|s| {
                    matches!(
                        s.item,
                        Some(
                            world_core::inventory::Item::RaiseScroll
                                | world_core::inventory::Item::CuragaScroll
                        )
                    )
                })
        {
            return Err("Party scrolls require their saved magic rules".into());
        }

        if !self.real_magic.expanded()
            && self
                .inventory
                .stacks
                .iter()
                .chain(self.storage.slots())
                .any(|s| {
                    s.item
                        .is_some_and(|i| i.real_scroll().is_some_and(|s| !s.spell().legacy()))
                })
        {
            return Err("Expanded scroll inventory requires campaign magic rules".into());
        }
        if !self.inventory.loadout.enabled()
            && self.storage.slots().iter().any(|s| {
                s.item
                    .is_some_and(|i| world_core::loadout::definition(i).is_some())
            })
        {
            return Err("Stored armor requires versioned equipment rules".into());
        }
        self.party_battle.validate(self.career, self.practice)?;
        self.storage.validate_loot(self.loot)?;
        world_core::area::validate_story_context(
            self.area_identity,
            self.journey,
            self.rival.is_some(),
            self.practice
                .is_some_and(|r| !matches!(r.opponent, world_core::practice::Opponent::Area(_))),
        )?;
        self.area_combat
            .validate(self.area_identity, self.practice)?;
        self.battle_group.validate(
            self.practice,
            self.career,
            self.zone,
            self.area_identity,
            &self.area_combat,
        )?;
        self.battle_group.validate_poison(self.dagger_study)?;
        self.nation_mission
            .validate_shadow_battle(self.battle_group, self.zone)?;
        self.battle_magic.validate(
            self.battle_group,
            self.practice,
            self.zone,
            self.career.party(),
        )?;
        // A Bastok or Windurst mission in a battlefield San d'Oria shares.
        let shared = self.battle_group.active()
            && self.battle_group.formation_id()
                == world_core::nation_events::step_formation(self.other_nations);
        if !shared {
            self.nation_mission
                .validate_journey_battle(self.battle_group, self.zone)?;
            self.nation_mission
                .validate_feiyin_battle(self.battle_group, self.zone)?;
        }
        let leased_sources: Vec<_> = [
            self.pets.player().source_actor(),
            self.pets.hostile().source_actor(),
        ]
        .into_iter()
        .flatten()
        .collect();
        self.area_motion.validate_participants_with_suppressed(
            self.area_identity,
            &self.area_combat,
            &self.combat_rounds(),
            &leased_sources,
        )?;
        self.area_objective
            .validate(self.area_identity, self.progression.wins, self.career)?;
        if self.area_objective.enabled() && !self.area_combat.enabled() {
            return Err("Objective requires its encounter population.".into());
        }
        if self.area_identity == 0
            && (self
                .magic
                .target
                .is_some_and(|t| matches!(t, world_core::practice::Opponent::Area(_)))
                || self
                    .real_magic
                    .target()
                    .is_some_and(|t| matches!(t, world_core::practice::Opponent::Area(_))))
        {
            return Err("Area spell target has no area context.".into());
        }
        self.motion.validate(self.position.into())?;
        if self.motion.airborne()
            && (self.health.resting.is_some()
                || self.magic.casting.is_some()
                || self.real_magic.cast().is_some()
                || self.brace.active != 0
                || self.practice.is_some_and(|r| r.player_swing.is_some()))
        {
            return Err("Falling character retains a stationary action".into());
        }
        self.loot.validate(self.progression.wins)?;
        self.area_loot.validate(self.area_identity)?;
        if world_core::support_job::has_item(self.inventory, self.storage)
            && !world_core::campaign::nation_play(self.career.campaign())
        {
            return Err("Support quest items require their campaign".into());
        }
        if world_core::support_job::ITEMS
            .iter()
            .any(|i| self.inventory.count(*i) + self.storage.count(*i) > 1)
        {
            return Err("Support quest items must be single-owned across bag and storage".into());
        }
        self.wallet.validate()?;
        self.area_shop.validate(self.area_identity)?;
        if self.area_shop.enabled() && !self.wallet.enabled() {
            return Err("Shop requires gil policy.".into());
        }
        if (self.area_loot.enabled() || self.inventory.requires_material_format())
            && !self.loot.materials_enabled()
        {
            return Err("Area loot/materials require extended character loot policy.".into());
        }
        if self.area_loot.enabled() && !self.area_combat.enabled() {
            return Err("Area loot requires encounter population.".into());
        }
        if self.inventory.requires_rabbit_format() && !self.loot.rabbit_enabled() {
            return Err("Rabbit materials require their versioned loot policy.".into());
        }
        if (self
            .inventory
            .count(world_core::inventory::Item::YagudoFeather)
            > 0
            || self.inventory.count(world_core::inventory::Item::RockSalt) > 0)
            && !self.loot.midgame_enabled()
        {
            return Err("Midgame materials require their versioned loot policy".into());
        }
        if [
            world_core::inventory::Item::BlackTigerFang,
            world_core::inventory::Item::TigerHide,
        ]
        .into_iter()
        .any(|i| self.inventory.count(i) > 0 || self.storage.count(i) > 0)
            && !self.loot.northern_enabled()
        {
            return Err("Northern materials require their versioned loot policy".into());
        }
        for item in [
            world_core::inventory::Item::DelkfuttKey,
            world_core::inventory::Item::QuadavCharm,
            world_core::inventory::Item::QuadavAuguryShell,
            world_core::inventory::Item::TenshodoInvite,
        ] {
            if u32::from(self.inventory.count(item))
                + u32::from(self.storage.count(item))
                + u32::from(self.loot.item_count(item))
                > 1
            {
                return Err(
                    "Mission key material must be single-owned across bag, storage and loot".into(),
                );
            }
        }
        self.inventory.validate(self.journey)?;
        if self.inventory.expanded() && self.career.campaign().is_none() {
            return Err("Expanded inventory requires a campaign character.".into());
        }
        self.quests.validate(self.career)?;
        self.limit_break
            .validate_context(self.career, self.inventory, self.storage)?;
        self.nation_mission
            .validate_context(self.career, self.inventory, self.storage)?;
        self.tactical.validate_context(self.career, self.health)?;
        self.tactical.abilities.validate(
            self.career,
            self.real_magic.support_enabled(),
            self.health.hp > 0,
            self.party_battle,
        )?;
        self.tactical
            .abilities
            .validate_casts(self.real_magic, self.party_battle)?;
        self.steal
            .validate(self.career, self.royal_mission.enabled())?;
        self.steal_claims
            .validate(self.steal.enabled(), self.area_identity, self.area_combat)?;
        self.special.validate(
            self.career,
            self.royal_mission.enabled(),
            self.health.hp > 0,
        )?;
        self.special.validate_cast(self.real_magic)?;
        self.rank_seven
            .validate_previous(self.royal_mission, self.nation_mission)?;
        self.finale.validate_previous(self.rank_seven)?;
        self.fountain
            .validate_context(self.finale, self.zone, self.battle_group, self.practice)?;
        self.lightbringer.validate_context(
            self.finale,
            self.zone,
            self.battle_group,
            self.practice,
        )?;
        if self.finale.enabled() && !self.afflictions.enabled() {
            return Err("Finale book requires friendly status rules; preserve save".into());
        }
        self.marauder.validate_context(self.rank_seven, self.zone)?;
        self.secret_weapon
            .validate_context(self.rank_seven, self.zone)?;
        self.afflictions
            .validate(self.career, self.health.hp > 0, self.party_battle)?;
        self.afflictions
            .validate_cast(self.real_magic, self.magic, self.party_battle)?;
        if self.afflictions.enabled()
            && (!self.tactical.skills.enabled() || !self.real_magic.control_enabled())
        {
            return Err(
                "Friendly afflictions require the shared combat rules; preserve save".into(),
            );
        }
        self.rank_seven
            .validate_battle(self.battle_group, self.practice, self.zone)?;
        if self.rank_seven.enabled() && !self.item_use.enabled() {
            return Err("Rank7 missions require the services checkpoint; preserve save".into());
        }
        self.item_use.validate(
            self.career,
            self.stars.enabled(),
            self.inventory,
            self.health.hp > 0,
        )?;
        if self.item_use.busy()
            && (self.motion.airborne()
                || self.magic.casting.is_some()
                || self.real_magic.cast().is_some()
                || self.health.resting.is_some())
        {
            return Err("Saved item activation overlaps another action".into());
        }
        self.maat.validate(
            self.stars.job(),
            self.stars.attempts(),
            self.stars.inside(),
            self.stars.enabled()
                && (self.special.enabled()
                    || matches!(
                        self.stars.job(),
                        Some(world_core::jobs::Job::Beastmaster | world_core::jobs::Job::Dragoon)
                    )),
        )?;
        validate_puppetmaster_trial_source(self)?;
        world_core::puppetmaster_gear_effects::validate_context(
            self.puppetmaster_gear_effects,
            self.career,
            self.puppetmaster_rewards,
            self.puppetmaster_toolkit,
        )?;
        world_core::puppetmaster_gear_effects::validate_runtime(
            self.puppetmaster_gear_effects,
            self.pets.player(),
            self.puppetmaster.player,
            self.health.resting.is_some(),
        )?;
        world_core::puppetmaster_auxiliary::validate_context(
            self.puppetmaster_auxiliary,
            self.career,
            self.puppetmaster_rewards,
            self.puppetmaster_toolkit,
        )?;
        world_core::puppetmaster_stringing::validate_context(
            self.puppetmaster_stringing,
            self.career,
            self.inventory,
            self.puppetmaster_rewards,
            self.puppetmaster_trial,
            self.puppetmaster_toolkit,
        )?;
        world_core::puppetmaster_stringing::validate_holdings(
            self.puppetmaster_stringing,
            self.inventory,
            self.storage,
        )?;
        if self.puppetmaster_stringing.last_credit_tick() > self.clock.ticks().saturating_add(1) {
            return Err("Stringing receipt is ahead of its saved world clock".into());
        }
        let independent = if self.puppetmaster_instance.adopted() {
            self.puppetmaster_trial.validated_stars_context(
                self.career,
                self.stars,
                self.puppetmaster_rewards,
                self.puppetmaster_toolkit,
            )?
        } else {
            None
        };
        self.stars.validate_with_context(
            self.career,
            self.limit_break.clouds.completed(),
            self.inventory,
            self.storage,
            independent,
        )?;
        self.stars.validate_arena(self.zone, self.practice)?;
        if self.stars.enabled() && !self.royal_mission.enabled() {
            return Err("Stars state requires the Royal checkpoint".into());
        }
        self.royal_mission.validate_previous(self.nation_mission)?;
        self.royal_mission
            .validate_battle(self.battle_group, self.practice, self.zone)?;
        if self.royal_mission.enabled()
            && (!self.real_magic.control_enabled()
                || !world_core::campaign::nation_play(self.career.campaign()))
        {
            return Err("Royal mission record lacks its campaign/control prerequisite".into());
        }
        world_core::control_magic::validate_character(
            self.real_magic,
            self.tactical,
            self.inventory,
            self.storage,
        )?;
        self.battle_group
            .controls
            .validate(self.real_magic.control_enabled(), &self.combat_rounds())?;
        world_core::control_magic::validate_poison(self.battle_group.controls, self.poison)?;
        world_core::support_magic::validate_character(
            self.real_magic,
            self.tactical,
            self.inventory,
            self.storage,
        )?;
        self.party_battle.physical.validate(
            self.career,
            self.party_battle.attributes,
            self.tactical.skills,
            self.afflictions.enabled(),
        )?;
        self.party_battle
            .attributes
            .validate(self.career, self.inventory, self.storage)?;
        world_core::stoneskin::validate_character(
            self.real_magic,
            self.party_battle,
            self.career,
            self.inventory,
            self.storage,
        )?;
        self.party_battle.absorption.validate_context(
            self.career,
            self.health.hp > 0,
            self.party_battle,
            self.real_magic.additional_enabled(),
        )?;
        self.real_magic.effects.validate_context(
            self.health.hp > 0,
            self.career.party(),
            self.party_battle,
        )?;
        world_core::melee_skills::validate_projection(
            self.tactical.skills,
            self.party_battle,
            [
                (self.sword_study.enabled(), self.sword_study.proficiency()),
                (self.staff_study.enabled(), self.staff_study.proficiency()),
                (self.dagger_study.enabled(), self.dagger_study.proficiency()),
                (self.hand_study.enabled(), self.hand_study.proficiency()),
            ],
        )?;
        self.sword_study
            .validate_context(self.tactical, self.career)?;
        self.dagger_study
            .validate_context(self.tactical, self.career)?;
        self.hand_study
            .validate_context(self.tactical, self.career)?;
        self.poison
            .validate_context(self.dagger_study, self.practice)?;
        self.staff_study
            .validate_context(self.tactical, self.career)?;
        if self.inventory.requires_real_spell_format() && !self.career.real_spells_enabled() {
            return Err("Real scroll inventory requires a real spell career.".into());
        }
        self.journey.validate_wins(self.progression.wins)?;
        if (self.journey as u32) >= world_core::journey::Journey::HuntRival as u32
            && self.rival.is_none()
        {
            return Err("Saved hunt requires its Rival actor record.".into());
        }
        if self.health.hp == 0 && self.career.manafont_remaining() > 0 {
            return Err("Downed character retains Manafont.".into());
        }
        if self.career.encounters_enabled() && self.area_identity == 0 {
            return Err("Campaign combat requires a saved area population.".into());
        }
        self.progression.validate()?;
        self.career
            .validate(world_core::job_content::rules_for(self.career)?)?;
        let damage = world_core::job_content::strike_damage(
            self.career,
            self.inventory,
            self.progression,
            self.role,
        )?;
        let caps = self.resource_caps();
        if self.real_magic.additional_enabled() != self.party_battle.additional_enabled()
            || self.real_magic.additional_enabled() && !self.afflictions.enabled()
        {
            return Err("Additional magic requires friendly status rules; preserve save".into());
        }
        world_core::party_magic::validate_cast(self.real_magic, self.career, self.party_battle)?;
        self.kazham.validate(
            self.career,
            self.inventory,
            self.storage,
            self.wallet,
            self.clock,
        )?;
        if self.kazham.busy()
            && (self.health.hp == 0
                || self.motion.airborne()
                || self.health.resting.is_some()
                || self.magic.casting.is_some()
                || self.real_magic.cast().is_some()
                || self.item_use.busy()
                || self.medicine.locked(0)
                || self.brace.active > 0
                || self.practice.is_some_and(|r| r.active())
                || self.battle_group.active()
                || world_core::landscapes::VERIFIED
                    .iter()
                    .find(|a| a.scene == self.zone)
                    .map(|a| a.area)
                    != self.kazham.route().map(|r| r.source_area()))
        {
            return Err(
                "Saved airship voyage conflicts with departure/action context; preserve save"
                    .into(),
            );
        }
        self.medicine.validate(
            self.career,
            self.real_magic.additional_enabled(),
            self.inventory,
            self.health.hp > 0,
            self.party_battle,
        )?;
        if self.medicine.locked(0)
            && (self.item_use.busy()
                || self.real_magic.cast().is_some()
                || self.magic.casting.is_some()
                || self.brace.active > 0
                || self.health.resting.is_some())
        {
            return Err("Medicine conflicts with a saved action channel".into());
        }
        self.real_magic.validate_context(
            self.career,
            self.magic.mana,
            self.health.hp > 0,
            self.practice.filter(|r| r.active()).map(|r| r.opponent),
        )?;
        if self.real_magic.cast().is_some()
            && (self.magic.casting.is_some()
                || self.health.resting.is_some()
                || self.brace.active > 0
                || self.practice.is_some_and(|r| r.player_swing.is_some()))
        {
            return Err("Real cast conflicts with saved activity.".into());
        }
        self.magic.validate_for_cap(caps.mp)?;
        self.brace.validate_career_context(
            self.role,
            self.career,
            self.health,
            self.magic,
            self.practice,
        )?;
        world_core::rival::Record::validate_context(self.rival, self.practice)?;
        self.health.validate_context_with_recovery(
            self.practice,
            self.magic,
            caps,
            world_core::authority::checkpoint_other_rest_needed(&checkpoint),
        )?;
        self.magic.validate_career_context(
            self.role,
            self.career,
            self.health,
            self.practice,
            caps,
        )?;
        if self
            .real_magic
            .cast()
            .is_some_and(|cast| cast.spell.healing())
            && self.health.hp == caps.hp
            && !self.real_magic.expanded()
        {
            return Err("Saved Cure cast requires living injuries.".into());
        }
        if let Some(round) = &self.practice {
            if round.requires_real_cast_rules() && !self.career.real_casts_enabled() {
                return Err("Saved real spell hit requires runtime career rules.".into());
            }
            if round.requires_resource_rules() && !self.career.resources_enabled() {
                return Err("Saved job victory notice requires resource career rules.".into());
            }
            world_core::weapon_timing::validate_with_puppetmaster(
                round,
                self.career,
                self.inventory,
                self.special,
                self.real_magic.support_enabled(),
                world_core::weapon_timing::JobEffects {
                    dark_knight: self.dark_knight,
                    merits: self.dark_knight_rewards.merits(),
                    ranger: self.ranger,
                    samurai: self.samurai,
                    dragoon: self.dragoon,
                },
                self.puppetmaster_toolkit.adopted(),
            )?;
            round.validate_career(self.career)?;
            round.validate_loadout_for_cap(damage, caps.hp)?;
        }
        if !self
            .position
            .iter()
            .chain(
                [
                    self.heading,
                    self.walked,
                    self.yaw,
                    self.pitch,
                    self.distance,
                ]
                .iter(),
            )
            .all(|v| v.is_finite())
        {
            return Err("save contains a non-finite value".into());
        }
        if self.walked < 0.0
            || !(-0.1..=1.3).contains(&self.pitch)
            || !(2.0..=18.0).contains(&self.distance)
        {
            return Err("save contains invalid movement/camera values".into());
        }
        Ok(())
    }

    pub(crate) fn limit_break_format(&self) -> bool {
        self.limit_break.used()
            || world_core::limit_break::has_items(self.inventory, self.storage)
            || (self.career.campaign().is_some()
                && world_core::job_content::rules_for(self.career)
                    .is_ok_and(|r| r.level_cap() > 50))
    }
    pub(crate) fn shadow_format(&self) -> bool {
        self.nation_mission.shadow_used() || self.battle_group.phased()
    }
    pub(crate) fn enemy_magic_format(&self) -> bool {
        self.battle_magic.used()
    }
    pub(crate) fn reinforcement_format(&self) -> bool {
        self.battle_group.reinforced()
    }
    pub(crate) fn feiyin_format(&self) -> bool {
        self.nation_mission.feiyin_used()
            || self.loot.northern_enabled()
            || [
                world_core::inventory::Item::BlackTigerFang,
                world_core::inventory::Item::TigerHide,
            ]
            .into_iter()
            .any(|i| self.inventory.count(i) > 0 || self.storage.count(i) > 0)
    }
    pub(crate) fn magicite_format(&self) -> bool {
        self.nation_mission.magicite_used()
            || self.loot.magicite_enabled()
            || [
                world_core::inventory::Item::CoeurlMeat,
                world_core::inventory::Item::QuadavCharm,
                world_core::inventory::Item::QuadavAuguryShell,
                world_core::inventory::Item::TenshodoInvite,
            ]
            .into_iter()
            .any(|i| self.inventory.count(i) > 0 || self.storage.count(i) > 0)
    }
    pub(crate) fn appointment_format(&self) -> bool {
        self.nation_mission.appointment_used()
            || self.loot.appointment_enabled()
            || self
                .inventory
                .count(world_core::inventory::Item::DelkfuttKey)
                > 0
            || self.storage.count(world_core::inventory::Item::DelkfuttKey) > 0
    }
    pub(crate) fn midgame_format(&self) -> bool {
        self.loot.midgame_enabled()
            || world_core::midgame::WEAPONS
                .iter()
                .map(|w| w.item)
                .chain([
                    world_core::inventory::Item::YagudoFeather,
                    world_core::inventory::Item::RockSalt,
                ])
                .any(|i| self.inventory.count(i) > 0 || self.storage.count(i) > 0)
    }
    pub(crate) fn crystal_format(&self) -> bool {
        self.nation_mission.crystal_spring_used()
            || self
                .inventory
                .count(world_core::inventory::Item::CrystalBass)
                > 0
            || self.storage.count(world_core::inventory::Item::CrystalBass) > 0
    }

    pub(crate) fn journey_format(&self) -> bool {
        self.nation_mission.journey_used()
            || [
                world_core::inventory::Item::MineGravel,
                world_core::inventory::Item::MythrilSand,
                world_core::inventory::Item::Pickaxe,
                world_core::inventory::Item::ParanaShield,
            ]
            .iter()
            .any(|i| self.inventory.count(*i) > 0 || self.storage.count(*i) > 0)
    }
    pub(crate) fn extended_mission_format(&self) -> bool {
        self.nation_mission.rank_two_used()
            || self
                .inventory
                .count(world_core::inventory::Item::BronzeSword)
                > 1
            || self.storage.count(world_core::inventory::Item::BronzeSword) > 1
    }
    /// True when any JAB7 pack holds state that only save103 can express.
    pub(crate) fn jab7_format(&self) -> bool {
        self.support_abilities.enabled()
            || self.mnk_toolkit.enabled()
            || self.merits.used()
            || self.artifacts.used()
            || self.weapon_skill_unlocks.learned_count() > 0
    }
    /// True when any JAB8 pack holds state that only save104 can express.
    pub(crate) fn jab8_format(&self) -> bool {
        self.skillchains != world_core::skillchains::State::default()
            || self.merit_weapon_skill_book.learned_count() > 0
            || self.merit_weapon_skills.adopted()
    }
    pub(crate) fn beastmaster_format(&self) -> bool {
        self.beastmaster.used()
            || self.pet_effects.used()
            || self.beastmaster_rewards.used()
            || self.career.main() == Some(world_core::jobs::Job::Beastmaster)
            || self.career.support().selected() == Some(world_core::jobs::Job::Beastmaster)
            || self.stars.beastmaster_trials_used()
            || self.maat.job() == Some(world_core::jobs::Job::Beastmaster)
            || world_core::beastmaster_gear::owned(self.inventory, self.storage)
    }
    pub(crate) fn puppetmaster_gear_effects_format(&self) -> bool {
        self.puppetmaster_gear_effects.used()
    }
    pub(crate) fn puppetmaster_auxiliary_format(&self) -> bool {
        self.puppetmaster_auxiliary.used()
    }
    pub(crate) fn puppetmaster_stringing_format(&self) -> bool {
        self.puppetmaster_stringing.used()
    }
    pub(crate) fn puppetmaster_trial_runtime_format(&self) -> bool {
        self.puppetmaster_trial_runtime.used()
    }
    pub(crate) fn puppetmaster_instance_format(&self) -> bool {
        self.puppetmaster_instance.used() || self.puppetmaster_trial_effects.used()
    }
    pub(crate) fn puppetmaster_trial_format(&self) -> bool {
        self.puppetmaster_trial.used() || self.puppetmaster_witness.used()
    }
    pub(crate) fn puppetmaster_toolkit_format(&self) -> bool {
        self.puppetmaster_toolkit.used()
    }
    pub(crate) fn puppetmaster_damage_format(&self) -> bool {
        self.puppetmaster_damage.used()
    }
    pub(crate) fn puppetmaster_circuits_format(&self) -> bool {
        self.puppetmaster_circuits.used()
    }
    pub(crate) fn puppetmaster_feedback_format(&self) -> bool {
        self.puppetmaster_feedback.used()
    }
    pub(crate) fn puppetmaster_triggers_format(&self) -> bool {
        self.puppetmaster_triggers.used()
    }
    pub(crate) fn puppetmaster_effects_format(&self) -> bool {
        self.puppetmaster_effects.used()
    }
    pub(crate) fn puppetmaster_format(&self) -> bool {
        self.puppetmaster.used()
            || self.puppetmaster_rewards.used()
            || world_core::puppetmaster_gear::owned(self.inventory, self.storage)
            || [self.pets.player(), self.pets.hostile()]
                .into_iter()
                .any(|p| {
                    p.present()
                        && p.profile_reference()
                            .is_some_and(|r| (38..=61).contains(&r.id))
                })
    }
    pub(crate) fn summoner_format(&self) -> bool {
        self.summoner.used()
            || self.summoner_rewards.used()
            || self.summoner_wards.used()
            || self.stars.summoner_trials_used()
            || self.maat.job() == Some(world_core::jobs::Job::Summoner)
            || world_core::summoner_gear::owned(self.inventory, self.storage)
            || [self.pets.player(), self.pets.hostile()]
                .into_iter()
                .any(|pet| {
                    pet.present()
                        && pet
                            .profile()
                            .is_ok_and(|p| (20..=37).contains(&p.reference.id))
                })
    }
    pub(crate) fn dragoon_format(&self) -> bool {
        self.dragoon.used()
            || self.dragoon_rewards.used()
            || self.career.main() == Some(world_core::jobs::Job::Dragoon)
            || self.career.support().selected() == Some(world_core::jobs::Job::Dragoon)
            || self.stars.dragoon_trials_used()
            || self.maat.job() == Some(world_core::jobs::Job::Dragoon)
            || world_core::dragoon_gear::owned(self.inventory, self.storage)
            || self.pets.player().revision_four_used()
            || self.pets.hostile().revision_four_used()
    }
    pub(crate) fn pet_format(&self) -> bool {
        self.pets.used()
    }
    pub(crate) fn wave_d_sam_format(&self) -> bool {
        self.samurai.used()
            || self.samurai_rewards.used()
            || self.career.main() == Some(world_core::jobs::Job::Samurai)
            || self.career.support().selected() == Some(world_core::jobs::Job::Samurai)
            || self.stars.samurai_trials_used()
            || self.skillchains.samurai_rows_used()
            || world_core::samurai_rewards::owned(self.inventory, self.storage)
            || self
                .inventory
                .count(world_core::inventory::Item::SamuraiTestimony)
                > 0
            || self
                .storage
                .count(world_core::inventory::Item::SamuraiTestimony)
                > 0
    }
    pub(crate) fn wave_d_rng_format(&self) -> bool {
        self.ranger.used()
            || self.ranger_rewards.used()
            || self.career.main() == Some(world_core::jobs::Job::Ranger)
            || self.career.support().selected() == Some(world_core::jobs::Job::Ranger)
            || self.stars.ranger_trials_used()
            || world_core::ranger_rewards::owned(self.inventory, self.storage)
            || self
                .inventory
                .count(world_core::inventory::Item::RangerTestimony)
                > 0
            || self
                .storage
                .count(world_core::inventory::Item::RangerTestimony)
                > 0
    }
    pub(crate) fn wave_d_drk_format(&self) -> bool {
        self.dark_knight.used()
            || self.dark_magic.used()
            || self.dark_knight_rewards.used()
            || self.career.main() == Some(world_core::jobs::Job::DarkKnight)
            || self.career.support().selected() == Some(world_core::jobs::Job::DarkKnight)
            || self.stars.expanded_trials_used()
            || world_core::dark_knight_rewards::owned(self.inventory, self.storage)
            || world_core::dark_magic::Spell::EVERY.into_iter().any(|s| {
                self.inventory.count(s.scroll_item()) > 0 || self.storage.count(s.scroll_item()) > 0
            })
            || self
                .inventory
                .count(world_core::inventory::Item::DarkKnightTestimony)
                > 0
            || self
                .storage
                .count(world_core::inventory::Item::DarkKnightTestimony)
                > 0
    }
    pub(crate) fn wave_b_format(&self) -> bool {
        self.ranged_weapon_skill.used()
            || self.tactical.skills.blades_enabled()
            || world_core::gear_extensions::owned(self.inventory, self.storage)
            || world_core::blade_gear::owned(self.inventory, self.storage)
    }
    pub(crate) fn wave_a_format(&self) -> bool {
        self.career.extended_support_used()
            || self.paladin.used()
            || self.paladin_rewards.used()
            || self.merits.lifetime_format()
    }
    pub(crate) fn native_recipient_format(&self) -> bool {
        world_core::native_recipient_packets::uses_extended_receipts(self.pets)
    }
    pub(crate) fn bard_format(&self) -> bool {
        world_core::bard_context::used(
            &self.bard_knowledge,
            &self.bard_runtime,
            &self.bard_effects,
            self.inventory,
            self.storage,
        )
    }
    pub(crate) fn retire_ambient(&mut self) -> Result<(), String> {
        if !self.ambient.has_rounds() {
            return Ok(());
        }
        let mut checkpoint = crate::checkpoint_ref(self);
        world_core::authority::retire_ambient_checkpoint(&mut checkpoint)?;
        *self = crate::snapshot_checkpoint(
            &(checkpoint.clone()),
            self.zone,
            Camera {
                yaw: self.yaw,
                pitch: self.pitch,
                distance: self.distance,
            },
        );
        Ok(())
    }
    pub(crate) fn ambient_format(&self) -> bool {
        self.ambient.used()
    }
    pub(crate) fn bard_tempo_format(&self) -> bool {
        self.bard_tempo.used()
    }
    /// Records needing a post-save144 tail (save145..149/151..152).
    pub(crate) fn tail_format(&self) -> bool {
        self.mixed.used()
            || self.bard_rewards.used()
            || self.ninja_format()
            || self.promathia_format()
            || self.aht_urhgan_format()
            || self.windurst_experiment.used()
            || self.windurst_charge.used()
            || self.fire_witness.used()
            || self.warp_book.used()
            || self.actors_extended()
            || self.mog_house.used()
            || self.merits.retail.used()
            || self.career.expansion_used()
            || self.wotg.used()
            || self.merits.job_points.used()
            || self.wotg.quests().used()
            || self.expansion_spells_used()
            || self.abyssea.used()
            || self.soa.used()
            || self.trust.used()
    }
    /// re801: whether the save needs save162 (XSP1 + XGS1).
    pub(crate) fn expansion_spells_used(&self) -> bool {
        self.real_magic.expansion_used()
            || self.real_magic.geomancy_skills.used()
            || world_core::expansion_gear::holds_new_items(&self.inventory, &self.storage)
    }
    /// re772: a population above the inline bound needs save155 (AXT1).
    pub(crate) fn actors_extended(&self) -> bool {
        world_core::actor_extension::used(&self.area_combat, &self.area_motion, &self.steal_claims)
    }
    /// Revision 28: a population above AXT1's bound needs save167 (AXT2).
    pub(crate) fn actors_extended2(&self) -> bool {
        world_core::actor_extension::used2(&self.area_combat, &self.area_motion, &self.steal_claims)
    }
    /// Used Treasures of Aht Urhgan progress or battlefields (AHT1/BCF4) need
    /// save149 (28B).
    pub(crate) fn aht_urhgan_format(&self) -> bool {
        self.aht.used() || self.aht_battlefields.used()
    }
    /// Used Chains of Promathia progress or battlefields (COP1/BCF2) need save148.
    pub(crate) fn promathia_format(&self) -> bool {
        self.cop.used() || self.cop_battlefields.used()
    }
    /// Active ninjutsu state (UTS1/NIN1) needs save147.
    pub(crate) fn ninja_format(&self) -> bool {
        self.ninja_shadows.used()
            || self.ninja_runtime.used()
            || self.blue_book.used()
            || self.corsair_roll.used()
            || self.dancer_state.used()
            || self.key_items.used()
            || self.zilart.used()
            || self.battlefields.used()
            || self.scholar_state.used()
    }
    pub(crate) fn encode(&self) -> Vec<u8> {
        if let Some(record) = self.within_record_caps() {
            return record.encode();
        }
        if self.tail_format() {
            return self
                .encode_mixed_save()
                .expect("validated tail history encodes as save145/146");
        }
        self.encode_version(if self.ambient_format() {
            144
        } else if self.bard_tempo_format() {
            143
        } else if self.bard_format() {
            142
        } else if self.native_recipient_format() {
            141
        } else if self.puppetmaster_gear_effects_format() {
            140
        } else if self.puppetmaster_auxiliary_format() {
            139
        } else if self.puppetmaster_stringing_format() {
            138
        } else if self.puppetmaster_trial_runtime_format() {
            137
        } else if self.puppetmaster_instance_format() {
            136
        } else if self.puppetmaster_trial_format() {
            135
        } else if self.puppetmaster_toolkit_format() {
            134
        } else if self.puppetmaster_damage_format() {
            133
        } else if self.puppetmaster_circuits_format() {
            132
        } else if self.puppetmaster_feedback_format() {
            131
        } else if self.puppetmaster_triggers_format() {
            130
        } else if self.puppetmaster_effects_format() {
            129
        } else if self.puppetmaster_format() {
            128
        } else if self.summoner_format() {
            127
        } else if self.dragoon_format() {
            126
        } else if self.beastmaster_format() {
            125
        } else if self.pet_format() {
            124
        } else if self.wave_d_sam_format() {
            123
        } else if self.wave_d_rng_format() {
            122
        } else if self.wave_d_drk_format() {
            121
        } else if self.wave_b_format() {
            120
        } else if self.wave_a_format() {
            119
        } else if self.other_nations.used() {
            118
        } else if self.career.roster_xp_used() {
            117
        } else if self.party_battle.status_cleanse_used() {
            116
        } else if self.party_battle.ai_recasts_used() {
            115
        } else if self.group1_merits.used() {
            114
        } else if self.general_merits.agility()
            + self.general_merits.intelligence()
            + self.general_merits.mind()
            + self.general_merits.charisma()
            > 0
        {
            113
        } else if self.general_merits.dexterity() > 0 {
            112
        } else if self.party_battle.curse_cursna_used() {
            111
        } else if self.general_merits.vitality() > 0 {
            110
        } else if self.party_battle.status_recovery_enabled() {
            109
        } else if self.general_merits.used() {
            108
        } else if self.castle_zvahl_challenge != Default::default() {
            107
        } else if self.horlais_challenge != Default::default() {
            106
        } else if self.qubia_challenge != Default::default() {
            105
        } else if self.jab8_format() {
            104
        } else if self.jab7_format() {
            103
        } else if self.thf.enabled() {
            102
        } else if self.party_battle.traits_extra.enabled() {
            101
        } else if self.party_battle.traits.enabled() {
            100
        } else if self.tactical.abilities.momentum_adopted() {
            99
        } else if self.party_abilities.enabled() || !self.enmity.is_empty() {
            98
        } else if self.weapon_skills.enabled() || !self.weapon_skill_effects.is_empty() {
            97
        } else if self.party_battle.race_attributes.enabled() {
            96
        } else if self.tactical.skills.ranged_enabled() {
            95
        } else if self.tactical.skills.defense_enabled() {
            94
        } else if self.tactical.skills.extension_enabled() {
            93
        } else if self.party_battle.physical.enabled() {
            92
        } else if self.party_battle.attributes.enabled() {
            91
        } else if self.party_battle.enhancing.enabled() {
            90
        } else if self.party_battle.absorption.enabled() {
            89
        } else if self.medicine.extra_enabled() {
            88
        } else if self.field_magic.enabled() {
            87
        } else if self.afflictions.extra_enabled() {
            86
        } else if self.tactical.abilities.healing_enabled() {
            85
        } else if self.tactical.abilities.requires_extension_record() {
            84
        } else if self.battle_group.requires_extended_record() {
            83
        } else if self.lightbringer.enabled() {
            82
        } else if self.kazham.enabled() {
            80
        } else if self.medicine.enabled() {
            79
        } else if self.real_magic.additional_enabled() {
            78
        } else if self.finale.enabled() {
            77
        } else if self.afflictions.enabled() {
            76
        } else if self.secret_weapon.enabled() {
            75
        } else if self.rank_seven.enabled() {
            74
        } else if self.item_use.enabled() {
            73
        } else if self.maat.enabled() {
            72
        } else if self.special.enabled() {
            71
        } else if self.steal.enabled() {
            70
        } else if self.stars.enabled() {
            69
        } else if self.royal_mission.enabled() {
            68
        } else if self.real_magic.control_enabled() {
            67
        } else if self.tactical.abilities.enabled() {
            66
        } else if self.real_magic.support_enabled() {
            65
        } else if self.tactical.skills.enabled() {
            64
        } else if self.party_battle.tiered_magic() {
            63
        } else if self.real_magic.party_enabled() {
            62
        } else if self.real_magic.expanded() {
            61
        } else if self.inventory.loadout.enabled() {
            60
        } else if self.inventory.expanded() {
            59
        } else if self.limit_break_format() {
            58
        } else if self.shadow_format() {
            57
        } else if self.enemy_magic_format() {
            56
        } else if self.reinforcement_format() {
            55
        } else if self.feiyin_format() {
            54
        } else if self.magicite_format() {
            53
        } else if self.appointment_format() {
            52
        } else if self.midgame_format() {
            51
        } else if self.crystal_format() {
            50
        } else if self.journey_format() {
            49
        } else if self.party_battle.used() {
            48
        } else if self.extended_mission_format() {
            47
        } else if self.career.support().used()
            || world_core::support_job::has_item(self.inventory, self.storage)
        {
            46
        } else if self.battle_group.used() {
            45
        } else if !self.quests.is_empty() {
            44
        } else if !self.nation_mission.is_empty()
            || self.inventory.count(world_core::inventory::Item::OrcishAxe) > 0
            || self.storage.count(world_core::inventory::Item::OrcishAxe) > 0
            || self
                .inventory
                .count(world_core::inventory::Item::OrcishMailScales)
                > 0
            || self
                .storage
                .count(world_core::inventory::Item::OrcishMailScales)
                > 0
        {
            43
        } else if !self.career.party().is_empty() {
            42
        } else if self.storage.enabled() {
            39
        } else if self.loot.rabbit_enabled() {
            38
        } else if self.career.encounters_enabled() {
            37
        } else if self.wallet.enabled() || self.area_shop.enabled() {
            36
        } else if self.area_loot.enabled() || self.loot.materials_enabled() {
            35
        } else if self.area_motion.enabled() {
            34
        } else if self.area_objective.equipment_enabled() {
            33
        } else if self.area_objective.enabled() {
            32
        } else if self.area_combat.enabled() {
            31
        } else if self.area_identity != 0 {
            30
        } else if self.hand_study.enabled() {
            29
        } else if self.career.hand_to_hand_enabled() {
            28
        } else if self.dagger_study.enabled() {
            27
        } else if self.staff_study.enabled() {
            26
        } else if self.motion.extended() {
            25
        } else if self.loot.enabled() {
            24
        } else if self.career.weapon_timing_enabled() {
            23
        } else if self.sword_study.enabled() {
            22
        } else if self.tactical.enabled() {
            21
        } else if self.career.upgrades_enabled() {
            20
        } else if self.career.equipment_enabled() {
            19
        } else if self.career.real_spells_enabled() {
            18
        } else if self.career.manafont_enabled() {
            17
        } else if self.health.rest_mode == world_core::health::RestMode::HpMp {
            16
        } else if self.career.main().is_some() || self.inventory.requires_career_format() {
            15
        } else {
            14
        })
    }
    pub(crate) fn encode_extended(&self, version: u32) -> Vec<u8> {
        self.encode_version(version)
    }
    fn encode_version(&self, version: u32) -> Vec<u8> {
        assert!(
            !self.windurst_charge.used(),
            "Windurst orb history requires conditional save152; preserve save"
        );
        assert!(
            !self.windurst_experiment.used(),
            "Horutoto experiment requires conditional save151; preserve save"
        );
        self.mixed
            .require_predecessor()
            .expect("mixed native history cannot be encoded in a predecessor save");
        assert!(
            !self.bard_rewards.used(),
            "Bard artifact claims require save146"
        );
        assert!(!self.ninja_format(), "Ninjutsu state requires save147");
        assert!(
            version >= 144 || !self.ambient_format(),
            "Ambient combat requires save144"
        );
        assert!(
            version >= 143 || !self.bard_tempo_format(),
            "Bard tempo requires save143"
        );
        assert!(
            version >= 142 || !self.bard_format(),
            "Bard state/holdings require save142"
        );
        world_core::native_recipient_packets::validate_saved_grammar(self.pets, version)
            .expect("native recipient receipts require their save grammar");
        assert!(
            version >= 109 || !self.party_battle.status_recovery_enabled(),
            "Stona/Viruna companion recovery requires save109"
        );
        assert!(
            version >= 108 || !self.general_merits.used(),
            "General merits require save108"
        );
        assert!(
            version >= 110 || self.general_merits.vitality() == 0,
            "General Vitality merits require save110"
        );
        assert!(
            version >= 111 || !self.party_battle.curse_cursna_used(),
            "Combat Curse/Cursna state requires save111"
        );
        assert!(
            version >= 112 || self.general_merits.dexterity() == 0,
            "General Dexterity merits require save112"
        );
        assert!(
            version >= 113
                || self.general_merits.agility()
                    + self.general_merits.intelligence()
                    + self.general_merits.mind()
                    + self.general_merits.charisma()
                    == 0,
            "General AGI/INT/MND/CHR merits require save113"
        );
        assert!(
            version >= 114 || !self.group1_merits.used(),
            "Group-1 merits require save114"
        );
        assert!(
            version >= 115 || !self.party_battle.ai_recasts_used(),
            "Companion AI cooldowns require save115"
        );
        assert!(
            version >= 116 || !self.party_battle.status_cleanse_used(),
            "Companion Esuna/Erase/Sacrifice cooldowns require save116"
        );
        assert!(
            version >= 117 || !self.career.roster_xp_used(),
            "Roster-only job experience requires save117"
        );
        assert!(
            version >= 124 || !self.pet_format(),
            "Pet state requires save124"
        );
        assert!(
            version >= 125 || !self.beastmaster_format(),
            "Beastmaster state requires save125"
        );
        assert!(
            version >= 134 || !self.puppetmaster_toolkit_format(),
            "Puppetmaster toolkit requires save134"
        );
        assert!(
            version >= 133 || !self.puppetmaster_damage_format(),
            "Puppetmaster damage requires save133"
        );
        assert!(
            version >= 132 || !self.puppetmaster_circuits_format(),
            "Puppetmaster circuits require save132"
        );
        assert!(
            version >= 131 || !self.puppetmaster_feedback_format(),
            "Puppetmaster feedback requires save131"
        );
        assert!(
            version >= 130 || !self.puppetmaster_triggers_format(),
            "Triggered Puppetmaster mechanics require save130"
        );
        assert!(
            version >= 129 || !self.puppetmaster_effects_format(),
            "Adopted Puppetmaster mechanics require save129"
        );
        assert!(
            version >= 128 || !self.puppetmaster_format(),
            "Puppetmaster state requires save128"
        );
        assert!(
            version >= 127 || !self.summoner_format(),
            "Summoner and Ward state require save127"
        );
        assert!(
            version >= 126 || !self.dragoon_format(),
            "Dragoon and extended pet state require save126"
        );
        assert!(
            version >= 123 || !self.wave_d_sam_format(),
            "Samurai state requires save123"
        );
        assert!(
            version >= 122 || !self.wave_d_rng_format(),
            "Ranger state requires save122"
        );
        assert!(
            version >= 121 || !self.wave_d_drk_format(),
            "Dark Knight state requires save121"
        );
        assert!(
            version >= 120 || !self.wave_b_format(),
            "Ranged weapon skills/blades/new gear require save120"
        );
        assert!(
            version >= 119 || !self.wave_a_format(),
            "Paladin/extended support requires save119"
        );
        assert!(
            version >= 118 || !self.other_nations.used(),
            "Bastok/Windurst mission progress requires save118"
        );
        assert!(
            version >= 104 || !self.jab8_format(),
            "JAB8 packs require save104"
        );
        assert!(
            version >= 105 || self.qubia_challenge == Default::default(),
            "Qu'Bia challenge requires save105"
        );
        assert!(
            version >= 106 || self.horlais_challenge == Default::default(),
            "Horlais challenge requires save106"
        );
        assert!(
            version >= 107 || self.castle_zvahl_challenge == Default::default(),
            "Castle Zvahl challenge requires save107"
        );
        assert!(
            version >= 103 || !self.jab7_format(),
            "JAB7 packs require save103"
        );
        assert!(
            version >= 102 || !self.thf.enabled(),
            "THF toolkit requires save102"
        );
        assert!(
            version >= 101 || !self.party_battle.traits_extra.enabled(),
            "Job traits extra require save101"
        );
        assert!(
            version >= 100 || !self.party_battle.traits.enabled(),
            "Job traits require save100"
        );
        assert!(
            version >= 99 || !self.tactical.abilities.momentum_adopted(),
            "Job momentum requires save99"
        );
        assert!(
            version >= 98 || (!self.party_abilities.enabled() && self.enmity.is_empty()),
            "Party abilities require save98"
        );
        assert!(
            version >= 97
                || (!self.weapon_skills.enabled() && self.weapon_skill_effects.is_empty()),
            "Weapon skills require save97"
        );
        assert!(
            version >= 96 || !self.party_battle.race_attributes.enabled(),
            "Race attributes require save96"
        );
        assert!(
            version >= 95
                || (!self.tactical.skills.ranged_enabled()
                    && self.projectile == Default::default()),
            "Ranged skills/projectile require save95"
        );
        assert!(
            version >= 94 || !self.tactical.skills.defense_enabled(),
            "Defensive skills require save94"
        );
        assert!(
            version >= 93 || !self.tactical.skills.extension_enabled(),
            "Expanded combat skills require save93"
        );
        assert!(
            version >= 92 || !self.party_battle.physical.enabled(),
            "Melee requires save92"
        );
        assert!(
            version >= 91 || !self.party_battle.attributes.enabled(),
            "Attributes require save91"
        );
        assert!(
            version >= 90 || !self.party_battle.enhancing.enabled(),
            "Enhancing progression requires save90"
        );
        assert!(
            version >= 89 || !self.party_battle.absorption.enabled(),
            "Absorption requires save89"
        );
        assert!(
            version >= 88 || !self.medicine.extra_enabled(),
            "Remedies require save88"
        );
        assert!(
            version >= 87 || !self.field_magic.enabled(),
            "Field magic requires save87"
        );
        assert!(
            version >= 86 || !self.afflictions.extra_enabled(),
            "Damage afflictions require save86"
        );
        assert!(
            version >= 85 || !self.tactical.abilities.healing_enabled(),
            "Healing abilities require save85"
        );
        assert!(
            version >= 83 || !self.battle_group.requires_extended_record(),
            "Expanded battle group requires save83"
        );
        assert!(
            version >= 84 || !self.tactical.abilities.requires_extension_record(),
            "Instant job abilities require save84"
        );
        assert!(
            version >= 65 || !self.real_magic.support_enabled(),
            "Support magic requires save65"
        );
        assert!(
            version >= 64 || !self.tactical.skills.enabled(),
            "Combat skill progress needs save64"
        );
        assert!(
            version >= 63 || !self.party_battle.tiered_magic(),
            "Companion toolkit needs save63"
        );
        assert!(
            version >= 62 || !self.real_magic.party_enabled() && !self.party_battle.recovery_used(),
            "Party magic needs save62"
        );
        assert!(
            version >= 61 || !self.real_magic.expanded(),
            "Campaign magic needs save61"
        );
        assert!(
            version >= 60 || !self.inventory.loadout.enabled(),
            "Equipment slots need save60"
        );
        assert!(
            version >= 59 || !self.inventory.expanded(),
            "Expanded inventory needs save59"
        );
        assert!(
            version >= 58 || !self.limit_break_format(),
            "Limit-break content needs save58"
        );
        assert!(
            version >= 57 || !self.shadow_format(),
            "Shadow Lord needs save57"
        );
        assert!(
            version >= 56 || !self.enemy_magic_format(),
            "Enemy casting needs save56"
        );
        assert!(
            version >= 55 || !self.reinforcement_format(),
            "Reinforcements need save55"
        );
        assert!(
            version >= 54 || !self.feiyin_format(),
            "Fei'Yin needs save54"
        );
        assert!(
            version >= 53 || !self.magicite_format(),
            "Magicite needs save53"
        );
        assert!(
            version >= 52 || !self.appointment_format(),
            "Cannot discard Appointment/key access"
        );
        assert!(
            version >= 51 || !self.midgame_format(),
            "Cannot discard midgame gear/material policy"
        );
        assert!(
            version >= 50 || !self.crystal_format(),
            "Cannot discard Crystal Spring progress/items"
        );
        assert!(
            version >= 49 || !self.journey_format(),
            "Cannot discard Journey Abroad progress/items"
        );
        assert!(
            version >= 47 || !self.extended_mission_format(),
            "Cannot discard rank-two mission progress"
        );
        assert!(
            version >= 46
                || !self.career.support().used()
                    && !world_core::support_job::has_item(self.inventory, self.storage),
            "Cannot discard support quest/job progress"
        );
        assert!(
            version >= 45 || !self.battle_group.used(),
            "Cannot discard linked encounter state"
        );
        assert!(
            version >= 44 || self.quests.is_empty(),
            "Cannot discard quest log in older save format"
        );
        assert!(
            version >= 43
                || self.nation_mission.is_empty()
                    && self.inventory.count(world_core::inventory::Item::OrcishAxe) == 0
                    && self.storage.count(world_core::inventory::Item::OrcishAxe) == 0
                    && self
                        .inventory
                        .count(world_core::inventory::Item::OrcishMailScales)
                        == 0
                    && self
                        .storage
                        .count(world_core::inventory::Item::OrcishMailScales)
                        == 0,
            "Cannot discard nation mission progress or its quest item"
        );
        assert!(
            !self.storage.enabled() || version >= 39,
            "Cannot discard home storage in an older save format"
        );
        assert!(
            self.career.party().is_empty() || version >= 40,
            "Cannot discard companion recruitment or party selection"
        );
        assert!(
            version >= 41
                || !self
                    .career
                    .party()
                    .is_active(world_core::party::Member::SanDoriaHealer)
                || !self.practice.is_some_and(|round| round.active())
                || self
                    .practice
                    .is_some_and(|round| round.companion_cure_cast_elapsed().is_none()),
            "Cannot discard active companion cast state"
        );
        assert!(
            version >= 42
                || self.career.party().healer_mp() == world_core::party::HEALER_MP_CAP
                    && self.career.party().healer_cure_recast() == 0
                || version == 41
                    && self
                        .career
                        .party()
                        .is_active(world_core::party::Member::SanDoriaHealer)
                    && self.practice.is_some_and(|round| round.active()),
            "This save version cannot represent persistent healer resources"
        );
        assert!(
            version >= 48 || !self.party_battle.used(),
            "Cannot discard companion battle state"
        );
        assert!(
            version >= 66 || !self.tactical.abilities.enabled(),
            "Job abilities require save66"
        );
        assert!(
            version >= 67 || !self.real_magic.control_enabled(),
            "Control magic requires save67"
        );
        assert!(
            version >= 68 || !self.royal_mission.enabled(),
            "Cannot downgrade royal mission state"
        );
        assert!(
            version >= 69 || !self.stars.enabled(),
            "Cannot downgrade Stars state"
        );
        assert!(
            version >= 70 || !self.steal.enabled(),
            "Cannot downgrade Steal checkpoint"
        );
        assert!(
            version >= 71 || !self.special.enabled(),
            "Special abilities need save71"
        );
        assert!(
            version >= 72 || !self.maat.enabled(),
            "Maat opponent needs save72"
        );
        assert!(
            version >= 73 || !self.item_use.enabled(),
            "Timed items need save73"
        );
        assert!(
            version >= 74 || (!self.rank_seven.enabled() && !self.marauder.active()),
            "Rank7 missions require save74"
        );
        assert!(
            version >= 75 || !self.secret_weapon.enabled(),
            "Secret Weapon behavior needs save75"
        );
        assert!(
            version >= 76 || !self.afflictions.enabled(),
            "Friendly afflictions need save76"
        );
        assert!(
            version >= 77 || !self.finale.enabled() && !self.fountain.active(),
            "Finale book requires save77"
        );
        assert!(
            version >= 78
                || !self.real_magic.additional_enabled() && !self.party_battle.additional_enabled(),
            "Additional magic requires save78"
        );
        assert!(
            version >= 79 || !self.medicine.enabled(),
            "Medicine requires save79"
        );
        assert!(
            version >= 80 || !self.kazham.enabled(),
            "Kazham passage requires save80"
        );
        assert!(
            version >= 82 || !self.lightbringer.enabled(),
            "Lightbringer v2 requires save82"
        );
        assert!(
            version >= 135 || !self.puppetmaster_trial_format(),
            "Puppetmaster proof source requires save135"
        );
        assert!(
            version >= 136 || !self.puppetmaster_instance_format(),
            "Puppetmaster instance requires save136"
        );
        assert!(
            version >= 137 || !self.puppetmaster_trial_runtime_format(),
            "PUP actual runtime requires save137"
        );
        assert!(
            version >= 138 || !self.puppetmaster_stringing_format(),
            "Independent Stringing receipt requires save138"
        );
        assert!(
            version >= 139 || !self.puppetmaster_auxiliary_format(),
            "PUP auxiliary policy/recovery requires save139"
        );
        assert!(
            version >= 140 || !self.puppetmaster_gear_effects_format(),
            "PUP gear effects require save140"
        );
        let size = if version >= 144 {
            AMBIENT_SIZE
        } else if version >= 143 {
            BARD_TEMPO_SIZE
        } else if version >= 142 {
            BARD_SIZE
        } else if version >= 140 {
            PUPPETMASTER_GEAR_EFFECTS_SIZE
        } else if version >= 139 {
            PUPPETMASTER_AUXILIARY_SIZE
        } else if version >= 138 {
            PUPPETMASTER_STRINGING_SIZE
        } else if version >= 137 {
            PUPPETMASTER_TRIAL_RUNTIME_SIZE
        } else if version >= 136 {
            PUPPETMASTER_INSTANCE_SIZE
        } else if version >= 135 {
            PUPPETMASTER_TRIAL_SIZE
        } else if version >= 134 {
            PUPPETMASTER_TOOLKIT_SIZE
        } else if version >= 133 {
            PUPPETMASTER_DAMAGE_SIZE
        } else if version >= 132 {
            PUPPETMASTER_CIRCUITS_SIZE
        } else if version >= 131 {
            PUPPETMASTER_FEEDBACK_SIZE
        } else if version >= 130 {
            PUPPETMASTER_TRIGGERS_SIZE
        } else if version >= 129 {
            PUPPETMASTER_EFFECTS_SIZE
        } else if version >= 128 {
            PUPPETMASTER_SIZE
        } else if version >= 127 {
            SUMMONER_SIZE
        } else if version >= 126 {
            DRAGOON_SIZE
        } else if version >= 125 {
            BEASTMASTER_SIZE
        } else if version >= 124 {
            PET_SIZE
        } else if version >= 123 {
            WAVE_D_SAM_SIZE
        } else if version >= 122 {
            WAVE_D_RNG_SIZE
        } else if version >= 121 {
            WAVE_D_DRK_SIZE
        } else if version >= 120 {
            WAVE_B_SIZE
        } else if version >= 119 {
            WAVE_A_SIZE
        } else if version >= 118 {
            OTHER_NATIONS_SIZE
        } else if version >= 117 {
            ROSTER_XP_SIZE
        } else if version >= 116 {
            STATUS_CLEANSE_SIZE
        } else if version >= 115 {
            COMPANION_AI_SIZE
        } else if version >= 114 {
            GROUP1_MERITS_SIZE
        } else if version >= 113 {
            GENERAL_ATTRIBUTE_EXTENSION_SIZE
        } else if version >= 112 {
            GENERAL_DEXTERITY_SIZE
        } else if version >= 111 {
            CURSE_CURSNA_SIZE
        } else if version >= 110 {
            GENERAL_VITALITY_SIZE
        } else if version >= 109 {
            STATUS_RECOVERY_SIZE
        } else if version >= 108 {
            GENERAL_MERITS_SIZE
        } else if version >= 107 {
            CASTLE_ZVAHL_SIZE
        } else if version >= 106 {
            HORLAIS_SIZE
        } else if version >= 105 {
            QUBIA_SIZE
        } else if version >= 104 {
            JAB8_SIZE
        } else if version >= 103 {
            WEAPON_UNLOCKS_SIZE
        } else if version >= 102 {
            THF_SIZE
        } else if version >= 101 {
            TRAITS_EXTRA_SIZE
        } else if version >= 100 {
            TRAITS_SIZE
        } else if version >= 99 {
            MOMENTUM_SIZE
        } else if version >= 98 {
            ENMITY_SIZE
        } else if version >= 97 {
            WEAPON_SKILLS_SIZE
        } else if version >= 96 {
            RACE_ATTRIBUTES_SIZE
        } else if version >= 95 {
            RANGED_SIZE
        } else if version >= 94 {
            DEFENSE_SIZE
        } else if version >= 93 {
            COMBAT_SKILL_EXTENSION_SIZE
        } else if version >= 92 {
            PHYSICAL_SIZE
        } else if version >= 91 {
            ATTRIBUTES_SIZE
        } else if version >= 90 {
            ENHANCING_SIZE
        } else if version >= 89 {
            ABSORPTION_SIZE
        } else if version >= 88 {
            REMEDY_SIZE
        } else if version >= 87 {
            FIELD_MAGIC_SIZE
        } else if version >= 86 {
            DAMAGE_AFFLICTIONS_SIZE
        } else if version >= 85 {
            HEALING_ABILITIES_SIZE
        } else if version >= 84 {
            ABILITY_EXTENSION_SIZE
        } else if version >= 83 {
            EXPANDED_GROUP_SIZE
        } else if version >= 81 {
            LIGHTBRINGER_SIZE
        } else if version >= 80 {
            KAZHAM_SIZE
        } else if version >= 79 {
            MEDICINE_SIZE
        } else if version >= 78 {
            ADDITIONAL_SIZE
        } else if version >= 77 {
            FINALE_SIZE
        } else if version >= 76 {
            AFFLICTIONS_SIZE
        } else if version >= 75 {
            SECRET_SIZE
        } else if version >= 74 {
            RANK7_SIZE
        } else if version >= 73 {
            ITEM_USE_SIZE
        } else if version >= 72 {
            MAAT_SIZE
        } else if version >= 71 {
            SPECIAL_SIZE
        } else if version >= 70 {
            STEAL_SIZE
        } else if version >= 69 {
            STARS_SIZE
        } else if version >= 68 {
            ROYAL_SIZE
        } else if version >= 67 {
            CONTROL_SIZE
        } else if version >= 66 {
            ABILITIES_SIZE
        } else if version >= 65 {
            SUPPORT_SIZE
        } else if version >= 64 {
            MELEE_SIZE
        } else if version >= 63 {
            COMPANION_MAGIC_SIZE
        } else if version >= 62 {
            PARTY_MAGIC_SIZE
        } else if version >= 61 {
            MAGIC75_SIZE
        } else if version >= 60 {
            EQUIPMENT_SIZE
        } else if version >= 59 {
            INVENTORY_SIZE
        } else if version >= 58 {
            LIMIT_SIZE
        } else if version >= 56 {
            ENEMY_MAGIC_SIZE
        } else if version >= 50 {
            CRYSTAL_SIZE
        } else if version >= 48 {
            PARTY_COMBAT_SIZE
        } else if version >= 45 {
            GROUP_SIZE
        } else if version >= 44 {
            QUEST_SIZE
        } else if version >= 43 {
            MISSION_SIZE
        } else if version >= 40 {
            if version >= 41 {
                COMPANION_BATTLE_SIZE
            } else {
                PARTY_SIZE
            }
        } else if version >= 39 {
            STORAGE_SIZE
        } else if version >= 37 {
            BATTLE_SIZE
        } else if version >= 36 {
            COMMERCE_SIZE
        } else if version >= 35 {
            LOOT_SIZE
        } else if version >= 34 {
            MOTION_SIZE
        } else if version >= 32 {
            OBJECTIVE_SIZE
        } else if version >= 31 {
            ENCOUNTER_SIZE
        } else if version >= 30 {
            AREA_SIZE
        } else if version >= 29 {
            HAND_SIZE
        } else if version >= 27 {
            POISON_SIZE
        } else if version >= 26 {
            STAFF_SIZE
        } else if version >= 25 {
            FALL_SIZE
        } else if version >= 24 {
            MAX_SIZE
        } else if version >= 22 {
            STUDY_SIZE
        } else if version >= 21 {
            TACTICAL_SIZE
        } else if version >= 18 {
            REAL_SIZE
        } else if version >= 17 {
            MANAFONT_SIZE
        } else if version >= 15 {
            CAREER_SIZE
        } else {
            SIZE
        };
        let mut bytes = vec![0u8; size];
        bytes[..8].copy_from_slice(MAGIC);
        bytes[8..12].copy_from_slice(&version.to_le_bytes());
        bytes[12..20].copy_from_slice(&self.zone.to_le_bytes());
        for (i, value) in self
            .position
            .into_iter()
            .chain([
                self.heading,
                self.walked,
                self.yaw,
                self.pitch,
                self.distance,
            ])
            .enumerate()
        {
            bytes[20 + i * 4..24 + i * 4].copy_from_slice(&value.to_le_bytes());
        }
        bytes[52..56].copy_from_slice(&(self.journey as u32).to_le_bytes());
        bytes[56..64].copy_from_slice(&self.clock.ticks().to_le_bytes());
        bytes[64..128].copy_from_slice(&self.inventory.split_beside().0.encode_prefix());
        // A kept main weapon rides in `.extras` (its weapon entry): the main
        // file holds the empty hand, and a round's swing as the empty hand
        // allows it (`Round::without_kept_weapon`). So does a swing under way
        // with a kept weapon in Sub or worn haste gear.
        let kept_round = self.practice.is_some_and(|r| {
            world_core::gear_mods::round_of_kept_gear(self.inventory, r.player_swing.is_some())
        });
        bytes[128..132].copy_from_slice(
            &self
                .inventory
                .split_beside()
                .0
                .weapon
                .map_or(0, |i| i as u32)
                .to_le_bytes(),
        );
        bytes[136..168].copy_from_slice(&world_core::practice::Round::encode_saved(
            self.practice.map(|r| {
                if kept_round {
                    r.without_kept_weapon()
                } else {
                    r
                }
            }),
        ));
        bytes[168..184].copy_from_slice(&self.progression.encode());
        bytes[184..200].copy_from_slice(&self.magic.encode());
        bytes[200..204].copy_from_slice(&(self.role as u32).to_le_bytes());
        bytes[204..208].copy_from_slice(&self.brace.encode());
        bytes[208..216].copy_from_slice(&self.health.encode());
        bytes[216..248].copy_from_slice(&world_core::rival::Record::encode(self.rival));
        if version >= 58 {
            bytes[ENEMY_MAGIC_SIZE - 8..LIMIT_SIZE - 8].copy_from_slice(&self.limit_break.encode());
        }
        if version >= 87 {
            bytes[DAMAGE_AFFLICTIONS_SIZE - 8..FIELD_MAGIC_SIZE - 8]
                .copy_from_slice(&self.field_magic.encode());
        }
        if version >= 88 {
            bytes[FIELD_MAGIC_SIZE - 8..REMEDY_SIZE - 8]
                .copy_from_slice(&self.medicine.encode_extra().expect("validated remedies"));
        }
        if version >= 89 {
            bytes[REMEDY_SIZE - 8..ABSORPTION_SIZE - 8].copy_from_slice(
                &self
                    .party_battle
                    .absorption
                    .encode()
                    .expect("validated absorption"),
            );
        }
        if version >= 90 {
            bytes[ABSORPTION_SIZE - 8..ENHANCING_SIZE - 8].copy_from_slice(
                &self
                    .party_battle
                    .encode_enhancing()
                    .expect("validated enhancing"),
            );
        }
        if version >= 91 {
            bytes[ENHANCING_SIZE - 8..ATTRIBUTES_SIZE - 8]
                .copy_from_slice(&self.party_battle.attributes.encode());
        }
        if version >= 92 {
            bytes[ATTRIBUTES_SIZE - 8..PHYSICAL_SIZE - 8]
                .copy_from_slice(&self.party_battle.physical.encode());
        }
        if version >= 93 {
            bytes[PHYSICAL_SIZE - 8..COMBAT_SKILL_EXTENSION_SIZE - 8]
                .copy_from_slice(&self.tactical.skills.encode_extension());
        }
        if version >= 94 {
            bytes[COMBAT_SKILL_EXTENSION_SIZE - 8..DEFENSE_SIZE - 8]
                .copy_from_slice(&self.tactical.skills.encode_defense());
        }
        if version >= 95 {
            bytes[DEFENSE_SIZE - 8..RANGED_SKILL_SIZE - 8]
                .copy_from_slice(&self.tactical.skills.encode_ranged());
            bytes[RANGED_SKILL_SIZE - 8..RANGED_SIZE - 8]
                .copy_from_slice(&self.projectile.encode());
        }
        if version >= 96 {
            bytes[RANGED_SIZE - 8..RACE_ATTRIBUTES_SIZE - 8]
                .copy_from_slice(&self.party_battle.race_attributes.encode());
        }
        if version >= 104 {
            bytes[WEAPON_UNLOCKS_SIZE - 8..SKILLCHAINS_SIZE - 8]
                .copy_from_slice(&self.skillchains.encode());
            bytes[SKILLCHAINS_SIZE - 8..MERIT_WEAPON_SKILLS_SIZE - 9]
                .copy_from_slice(&self.merit_weapon_skill_book.encode());
            bytes[MERIT_WEAPON_SKILLS_SIZE - 9] = u8::from(self.merit_weapon_skills.adopted());
        }
        if version >= 105 {
            bytes[JAB8_SIZE - 8..QUBIA_SIZE - 8].copy_from_slice(&self.qubia_challenge.encode());
        }
        if version >= 106 {
            bytes[QUBIA_SIZE - 8..HORLAIS_SIZE - 8]
                .copy_from_slice(&self.horlais_challenge.encode());
        }
        if version >= 107 {
            bytes[HORLAIS_SIZE - 8..CASTLE_ZVAHL_SIZE - 8]
                .copy_from_slice(&self.castle_zvahl_challenge.encode());
        }
        if version >= 108 {
            bytes[CASTLE_ZVAHL_SIZE - 8..GENERAL_MERITS_SIZE - 8]
                .copy_from_slice(&self.general_merits.encode());
        }
        if version >= 109 {
            bytes[GENERAL_MERITS_SIZE - 8..STATUS_RECOVERY_SIZE - 8]
                .copy_from_slice(&self.party_battle.encode_status_recovery());
        }
        if version >= 110 {
            bytes[STATUS_RECOVERY_SIZE - 8..GENERAL_VITALITY_SIZE - 8]
                .copy_from_slice(&self.general_merits.encode_vitality());
        }
        if version >= 111 {
            bytes[GENERAL_VITALITY_SIZE - 8..CURSE_CURSNA_SIZE - 8]
                .copy_from_slice(&self.party_battle.encode_curse_cursna());
        }
        if version >= 112 {
            bytes[CURSE_CURSNA_SIZE - 8..GENERAL_DEXTERITY_SIZE - 8]
                .copy_from_slice(&self.general_merits.encode_dexterity());
        }
        if version >= 113 {
            bytes[GENERAL_DEXTERITY_SIZE - 8..GENERAL_ATTRIBUTE_EXTENSION_SIZE - 8]
                .copy_from_slice(&self.general_merits.encode_attribute_extension());
        }
        if version >= 114 {
            bytes[GENERAL_ATTRIBUTE_EXTENSION_SIZE - 8..GROUP1_MERITS_SIZE - 8]
                .copy_from_slice(&self.group1_merits.encode());
        }
        if version >= 115 {
            bytes[GROUP1_MERITS_SIZE - 8..COMPANION_AI_SIZE - 8]
                .copy_from_slice(&self.party_battle.encode_ai_recasts());
        }
        if version >= 116 {
            bytes[COMPANION_AI_SIZE - 8..STATUS_CLEANSE_SIZE - 8]
                .copy_from_slice(&self.party_battle.encode_status_cleanse());
        }
        if version >= 117 {
            bytes[STATUS_CLEANSE_SIZE - 8..ROSTER_XP_SIZE - 8]
                .copy_from_slice(&self.career.encode_roster_xp());
        }
        if version >= 124 {
            bytes[WAVE_D_SAM_SIZE - 8..PET_SIZE - 8].copy_from_slice(&self.pets.encode());
        }
        if version >= 125 {
            bytes[PET_SIZE - 8..BEASTMASTER_STATE_SIZE - 8]
                .copy_from_slice(&self.beastmaster.encode());
            bytes[BEASTMASTER_STATE_SIZE - 8..BEASTMASTER_REWARDS_SIZE - 8]
                .copy_from_slice(&self.beastmaster_rewards.encode());
            bytes[BEASTMASTER_REWARDS_SIZE - 8..BEASTMASTER_SIZE - 8]
                .copy_from_slice(&self.pet_effects.encode());
        }
        if version >= 144 {
            bytes[BARD_TEMPO_SIZE - 8..AMBIENT_SIZE - 8]
                .copy_from_slice(&self.ambient.encode().expect("validated ambient roster"));
        }
        if version >= 143 {
            bytes[BARD_SIZE - 8..BARD_TEMPO_SIZE - 8].copy_from_slice(&{
                let mut tempo = self.bard_tempo;
                // Its receipt of the swing would name the kept gear's
                // interval, which the saved round no longer has.
                if kept_round {
                    tempo.retire(world_core::bard_tempo::Channel::PlayerMelee);
                }
                tempo.encode().expect("validated Bard tempo")
            });
        }
        if version >= 142 {
            bytes[PUPPETMASTER_GEAR_EFFECTS_SIZE - 8..BARD_KNOWLEDGE_SIZE - 8]
                .copy_from_slice(&self.bard_knowledge.encode());
            bytes[BARD_KNOWLEDGE_SIZE - 8..BARD_RUNTIME_SIZE - 8]
                .copy_from_slice(&self.bard_runtime.encode());
            bytes[BARD_RUNTIME_SIZE - 8..BARD_SIZE - 8]
                .copy_from_slice(&self.bard_effects.encode().expect("validated Bard effects"));
        }
        if version >= 140 {
            bytes[PUPPETMASTER_AUXILIARY_SIZE - 8..PUPPETMASTER_GEAR_EFFECTS_SIZE - 8]
                .copy_from_slice(
                    &self
                        .puppetmaster_gear_effects
                        .encode()
                        .expect("validated PGE field"),
                );
        }
        if version >= 139 {
            bytes[PUPPETMASTER_STRINGING_SIZE - 8..PUPPETMASTER_AUXILIARY_SIZE - 8]
                .copy_from_slice(
                    &self
                        .puppetmaster_auxiliary
                        .encode()
                        .expect("validated PUP auxiliary policy"),
                );
        }
        if version >= 138 {
            bytes[PUPPETMASTER_TRIAL_RUNTIME_SIZE - 8..PUPPETMASTER_STRINGING_SIZE - 8]
                .copy_from_slice(
                    &self
                        .puppetmaster_stringing
                        .encode()
                        .expect("validated Stringing receipt"),
                );
        }
        if version >= 137 {
            bytes[PUPPETMASTER_INSTANCE_SIZE - 8..PUPPETMASTER_TRIAL_RUNTIME_SIZE - 8]
                .copy_from_slice(
                    &self
                        .puppetmaster_trial_runtime
                        .encode()
                        .expect("validated PUP runtime"),
                );
        }
        if version >= 136 {
            let at = PUPPETMASTER_TRIAL_SIZE - 8;
            let middle = at + world_core::puppetmaster_trial_instance::RECORD_SIZE;
            bytes[at..middle].copy_from_slice(
                &self
                    .puppetmaster_instance
                    .encode()
                    .expect("validated PUP instance"),
            );
            bytes[middle..PUPPETMASTER_INSTANCE_SIZE - 8].copy_from_slice(
                &self
                    .puppetmaster_trial_effects
                    .encode()
                    .expect("validated PUP trial effects"),
            );
        }
        if version >= 135 {
            let at = PUPPETMASTER_TOOLKIT_SIZE - 8;
            let middle = at + world_core::puppetmaster_trial::RECORD_SIZE;
            bytes[at..middle].copy_from_slice(
                &self
                    .puppetmaster_trial
                    .encode()
                    .expect("validated PUP trial"),
            );
            bytes[middle..PUPPETMASTER_TRIAL_SIZE - 8].copy_from_slice(
                &self
                    .puppetmaster_witness
                    .encode()
                    .expect("validated PUP witness"),
            );
        }
        if version >= 134 {
            bytes[PUPPETMASTER_DAMAGE_SIZE - 8..PUPPETMASTER_TOOLKIT_SIZE - 8]
                .copy_from_slice(&self.puppetmaster_toolkit.encode());
        }
        if version >= 133 {
            bytes[PUPPETMASTER_CIRCUITS_SIZE - 8..PUPPETMASTER_DAMAGE_SIZE - 8]
                .copy_from_slice(&self.puppetmaster_damage.encode());
        }
        if version >= 132 {
            bytes[PUPPETMASTER_FEEDBACK_SIZE - 8..PUPPETMASTER_CIRCUITS_SIZE - 8]
                .copy_from_slice(&self.puppetmaster_circuits.encode());
        }
        if version >= 131 {
            bytes[PUPPETMASTER_TRIGGERS_SIZE - 8..PUPPETMASTER_FEEDBACK_SIZE - 8]
                .copy_from_slice(&self.puppetmaster_feedback.encode());
        }
        if version >= 130 {
            bytes[PUPPETMASTER_EFFECTS_SIZE - 8..PUPPETMASTER_TRIGGERS_SIZE - 8]
                .copy_from_slice(&self.puppetmaster_triggers.encode());
        }
        if version >= 129 {
            bytes[PUPPETMASTER_SIZE - 8..PUPPETMASTER_EFFECTS_SIZE - 8]
                .copy_from_slice(&self.puppetmaster_effects.encode());
        }
        if version >= 128 {
            bytes[SUMMONER_SIZE - 8..PUPPETMASTER_STATE_SIZE - 8]
                .copy_from_slice(&self.puppetmaster.encode());
            bytes[PUPPETMASTER_STATE_SIZE - 8..PUPPETMASTER_SIZE - 8]
                .copy_from_slice(&self.puppetmaster_rewards.encode());
        }
        if version >= 127 {
            bytes[DRAGOON_SIZE - 8..SUMMONER_STATE_SIZE - 8]
                .copy_from_slice(&self.summoner.encode());
            bytes[SUMMONER_STATE_SIZE - 8..SUMMONER_REWARDS_SIZE - 8]
                .copy_from_slice(&self.summoner_rewards.encode());
            bytes[SUMMONER_REWARDS_SIZE - 8..SUMMONER_SIZE - 8]
                .copy_from_slice(&self.summoner_wards.encode());
        }
        if version >= 126 {
            bytes[BEASTMASTER_SIZE - 8..DRAGOON_STATE_SIZE - 8]
                .copy_from_slice(&self.dragoon.encode());
            bytes[DRAGOON_STATE_SIZE - 8..DRAGOON_SIZE - 8]
                .copy_from_slice(&self.dragoon_rewards.encode());
        }
        if version >= 123 {
            bytes[WAVE_D_RNG_SIZE - 8..SAMURAI_SIZE - 8].copy_from_slice(&self.samurai.encode());
            bytes[SAMURAI_SIZE - 8..WAVE_D_SAM_SIZE - 8]
                .copy_from_slice(&self.samurai_rewards.encode());
        }
        if version >= 122 {
            bytes[WAVE_D_DRK_SIZE - 8..RANGER_SIZE - 8].copy_from_slice(&self.ranger.encode());
            bytes[RANGER_SIZE - 8..WAVE_D_RNG_SIZE - 8]
                .copy_from_slice(&self.ranger_rewards.encode());
        }
        if version >= 121 {
            bytes[WAVE_B_SIZE - 8..DARK_KNIGHT_SIZE - 8]
                .copy_from_slice(&self.dark_knight.encode());
            bytes[DARK_KNIGHT_SIZE - 8..DARK_MAGIC_SIZE - 8]
                .copy_from_slice(&self.dark_magic.encode());
            bytes[DARK_MAGIC_SIZE - 8..WAVE_D_DRK_SIZE - 8]
                .copy_from_slice(&self.dark_knight_rewards.encode());
        }
        if version >= 120 {
            bytes[WAVE_A_SIZE - 8..RANGED_WS_SIZE - 8]
                .copy_from_slice(&self.ranged_weapon_skill.encode());
            bytes[RANGED_WS_SIZE - 8..WAVE_B_SIZE - 8]
                .copy_from_slice(&self.tactical.skills.encode_blades());
        }
        if version >= 119 {
            bytes[OTHER_NATIONS_SIZE - 8..SUPPORT_JOB_SIZE - 8]
                .copy_from_slice(&self.career.encode_support_extension());
            bytes[SUPPORT_JOB_SIZE - 8..PALADIN_SIZE - 8].copy_from_slice(&self.paladin.encode());
            bytes[PALADIN_SIZE - 8..WAVE_A_SIZE - 8]
                .copy_from_slice(&self.paladin_rewards.encode());
        }
        if version >= 118 {
            bytes[ROSTER_XP_SIZE - 8..OTHER_NATIONS_SIZE - 8]
                .copy_from_slice(&self.other_nations.encode());
        }
        if version >= 103 {
            bytes[THF_SIZE - 8..SUPPORT_ABILITIES_SIZE - 8]
                .copy_from_slice(&self.support_abilities.encode());
            bytes[SUPPORT_ABILITIES_SIZE - 8..MNK_TOOLKIT_SIZE - 8]
                .copy_from_slice(&self.mnk_toolkit.encode());
            bytes[MNK_TOOLKIT_SIZE - 8..MERITS_SIZE - 8].copy_from_slice(&self.merits.encode());
            bytes[MERITS_SIZE - 8..ARTIFACTS_SIZE - 8].copy_from_slice(&self.artifacts.encode());
            bytes[ARTIFACTS_SIZE - 8..WEAPON_UNLOCKS_SIZE - 8]
                .copy_from_slice(&self.weapon_skill_unlocks.encode());
        }
        if version >= 102 {
            bytes[TRAITS_EXTRA_SIZE - 8..THF_SIZE - 8].copy_from_slice(&self.thf.encode());
        }
        if version >= 101 {
            bytes[TRAITS_SIZE - 8..TRAITS_EXTRA_SIZE - 8]
                .copy_from_slice(&self.party_battle.traits_extra.encode());
        }
        if version >= 100 {
            bytes[MOMENTUM_SIZE - 8..TRAITS_SIZE - 8]
                .copy_from_slice(&self.party_battle.traits.encode());
        }
        if version >= 99 {
            bytes[ENMITY_SIZE - 8..MOMENTUM_SIZE - 8]
                .copy_from_slice(&self.tactical.abilities.encode_momentum());
        }
        if version >= 98 {
            bytes[WEAPON_SKILLS_SIZE - 8..PARTY_ABILITIES_SIZE - 8]
                .copy_from_slice(&self.party_abilities.encode());
            bytes[PARTY_ABILITIES_SIZE - 8..ENMITY_SIZE - 8].copy_from_slice(&self.enmity.encode());
        }
        if version >= 97 {
            bytes[RACE_ATTRIBUTES_SIZE - 8..WEAPON_SKILL_CONTEXT_SIZE - 8]
                .copy_from_slice(&self.weapon_skills.encode());
            bytes[WEAPON_SKILL_CONTEXT_SIZE - 8..WEAPON_SKILLS_SIZE - 8]
                .copy_from_slice(&self.weapon_skill_effects.encode());
        }
        let check_at = size - 8;
        if version >= 15 {
            let career = self
                .career
                .encode(
                    world_core::job_content::rules_for(self.career).expect("validated job content"),
                )
                .expect("validated career");
            bytes[248..248 + career.len()].copy_from_slice(&career);
        }
        if version >= 18 {
            bytes[432..464].copy_from_slice(
                &self
                    .real_magic
                    .encode_prefix()
                    .expect("validated real magic"),
            );
        }
        if version >= 21 {
            bytes[464..480].copy_from_slice(&self.tactical.encode_prefix());
        }
        if version >= 22 {
            bytes[480..496].copy_from_slice(&self.sword_study.encode());
        }
        if version >= 24 {
            bytes[496..496 + world_core::loot::RECORD_SIZE].copy_from_slice(&self.loot.encode());
        }
        if version >= 25 {
            bytes[MAX_SIZE - 8..FALL_SIZE - 8].copy_from_slice(&self.motion.encode());
        }
        if version >= 26 {
            bytes[FALL_SIZE - 8..STAFF_SIZE - 8].copy_from_slice(&self.staff_study.encode());
        }
        if version >= 27 {
            bytes[STAFF_SIZE - 8..DAGGER_SIZE - 8].copy_from_slice(&self.dagger_study.encode());
            bytes[DAGGER_SIZE - 8..POISON_SIZE - 8].copy_from_slice(&self.poison.encode());
        }
        if version >= 29 {
            bytes[POISON_SIZE - 8..HAND_SIZE - 8].copy_from_slice(&self.hand_study.encode());
        }
        if version >= 30 {
            bytes[HAND_SIZE - 8..AREA_SIZE - 8].copy_from_slice(&self.area_identity.to_le_bytes());
        }
        if version >= 31 {
            bytes[AREA_SIZE - 8..AREA_SIZE - 4].copy_from_slice(
                &self
                    .magic
                    .target
                    .map_or(0, world_core::practice::Opponent::area_id)
                    .to_le_bytes(),
            );
            bytes[AREA_SIZE..ENCOUNTER_SIZE - 8].copy_from_slice(&self.area_combat.encode());
        }
        if version >= 32 {
            bytes[ENCOUNTER_SIZE - 8..OBJECTIVE_SIZE - 8]
                .copy_from_slice(&self.area_objective.encode());
        }
        if version >= 34 {
            bytes[OBJECTIVE_SIZE - 8..MOTION_SIZE - 8].copy_from_slice(&self.area_motion.encode());
        }
        if version >= 35 {
            bytes[MOTION_SIZE - 8..LOOT_SIZE - 8].copy_from_slice(&self.area_loot.encode());
        }
        if version >= 36 {
            bytes[LOOT_SIZE - 8..LOOT_SIZE + 16].copy_from_slice(&self.wallet.encode());
            bytes[LOOT_SIZE + 16..COMMERCE_SIZE - 8].copy_from_slice(&self.area_shop.encode());
        }
        if version >= 37 {
            if let Some(reference) = self.practice.and_then(|r| r.enemy_reference()) {
                bytes[COMMERCE_SIZE - 8..BATTLE_SIZE - 8].copy_from_slice(&reference.encode());
            }
        }
        if version >= 39 {
            bytes[BATTLE_SIZE - 8..STORAGE_SIZE - 8].copy_from_slice(&self.storage.encode());
        }
        if version >= 40 {
            let party = if version >= 42 {
                self.career.saved_party().encode()
            } else {
                self.career.saved_party().encode_legacy()
            }
            .expect("validated party");
            bytes[STORAGE_SIZE - 8..PARTY_SIZE - 8].copy_from_slice(&party);
        }
        if version >= 41 {
            let battle = self
                .practice
                .map(|round| {
                    let active_healer = self
                        .career
                        .party()
                        .is_active(world_core::party::Member::SanDoriaHealer);
                    if version >= 42 {
                        round.encode_companion_cast(active_healer)
                    } else {
                        round.encode_legacy_companion_battle(
                            active_healer,
                            self.career.party().healer_mp(),
                            self.career.party().healer_cure_recast(),
                        )
                    }
                })
                .unwrap_or([0; world_core::practice::COMPANION_BATTLE_RECORD_SIZE]);
            bytes[PARTY_SIZE - 8..COMPANION_BATTLE_SIZE - 8].copy_from_slice(&battle);
        }
        if version >= 43 {
            let mission = self.nation_mission.encode();
            bytes[COMPANION_BATTLE_SIZE - 8..MISSION_SIZE - 8].copy_from_slice(&mission[..24]);
            if version >= 50 && mission.len() == 32 {
                bytes[PARTY_COMBAT_SIZE - 8..CRYSTAL_SIZE - 8].copy_from_slice(&mission[24..32]);
            }
        }
        if version >= 44 {
            bytes[MISSION_SIZE - 8..QUEST_SIZE - 8].copy_from_slice(&self.quests.encode());
        }
        if version >= 45 {
            bytes[QUEST_SIZE - 8..GROUP_SIZE - 8]
                .copy_from_slice(&self.battle_group.encode_prefix());
        }
        if version >= 48 {
            bytes[GROUP_SIZE - 8..PARTY_COMBAT_SIZE - 8]
                .copy_from_slice(&self.party_battle.encode_prefix());
        }
        if version >= 56 {
            bytes[CRYSTAL_SIZE - 8..ENEMY_MAGIC_SIZE - 8]
                .copy_from_slice(&self.battle_magic.encode());
        }
        if version >= 59 {
            bytes[LIMIT_SIZE - 8..INVENTORY_SIZE - 8]
                .copy_from_slice(&self.inventory.split_beside().0.encode_extension());
        }
        if version >= 60 {
            bytes[INVENTORY_SIZE - 8..EQUIPMENT_SIZE - 8]
                // re847: an equipped kept item is kept beside the save.
                .copy_from_slice(&self.inventory.split_beside().0.loadout.encode());
        }
        if version >= 61 {
            bytes[EQUIPMENT_SIZE - 8..MAGIC75_SIZE - 8].copy_from_slice(
                &self
                    .real_magic
                    .encode_campaign_extension()
                    .expect("validated campaign magic"),
            );
        }
        if version >= 62 {
            let end = MAGIC75_SIZE - 8 + world_core::party_magic::RECORD_SIZE;
            bytes[MAGIC75_SIZE - 8..end].copy_from_slice(
                &self
                    .real_magic
                    .encode_party()
                    .expect("validated party magic"),
            );
            bytes[end..PARTY_MAGIC_SIZE - 8].copy_from_slice(&self.party_battle.encode_recovery());
        }
        if version >= 63 {
            bytes[PARTY_MAGIC_SIZE - 8..COMPANION_MAGIC_SIZE - 8]
                .copy_from_slice(&self.party_battle.encode_toolkit());
        }
        if version >= 64 {
            bytes[COMPANION_MAGIC_SIZE - 8..MELEE_SIZE - 8]
                .copy_from_slice(&self.tactical.skills.encode());
        }
        if version >= 65 {
            let start = MELEE_SIZE - 8;
            let end = start + world_core::support_magic::BOOK_SIZE;
            bytes[start..end].copy_from_slice(
                &self
                    .real_magic
                    .encode_support()
                    .expect("validated support book"),
            );
            bytes[end..SUPPORT_SIZE - 8].copy_from_slice(
                &self
                    .real_magic
                    .effects
                    .encode(self.real_magic.support_enabled())
                    .expect("validated support effects"),
            );
        }
        if version >= 66 {
            bytes[SUPPORT_SIZE - 8..ABILITIES_SIZE - 8]
                .copy_from_slice(&self.tactical.abilities.encode());
        }
        if version >= 67 {
            let end = ABILITIES_SIZE - 8 + world_core::control_magic::BOOK_SIZE;
            bytes[ABILITIES_SIZE - 8..end].copy_from_slice(
                &self
                    .real_magic
                    .encode_control()
                    .expect("validated control book"),
            );
            bytes[end..CONTROL_SIZE - 8].copy_from_slice(
                &self
                    .battle_group
                    .controls
                    .encode(self.real_magic.control_enabled())
                    .expect("validated control field"),
            );
        }
        if version >= 68 {
            bytes[CONTROL_SIZE - 8..ROYAL_SIZE - 8]
                .copy_from_slice(&self.royal_mission.encode().expect("validated royal record"));
        }
        if version >= 69 {
            bytes[ROYAL_SIZE - 8..STARS_SIZE - 8]
                .copy_from_slice(&self.stars.encode().expect("validated Stars record"));
        }
        if version >= 70 {
            let end = STARS_SIZE - 8 + world_core::steal::BOOK_SIZE;
            bytes[STARS_SIZE - 8..end].copy_from_slice(&self.steal.encode());
            bytes[end..STEAL_SIZE - 8].copy_from_slice(&self.steal_claims.encode());
        }
        if version >= 71 {
            bytes[STEAL_SIZE - 8..SPECIAL_SIZE - 8]
                .copy_from_slice(&self.special.encode().expect("validated special abilities"));
        }
        if version >= 72 {
            bytes[SPECIAL_SIZE - 8..MAAT_SIZE - 8]
                .copy_from_slice(&self.maat.encode().expect("validated Maat record"));
        }
        if version >= 73 {
            bytes[MAAT_SIZE - 8..ITEM_USE_SIZE - 8]
                .copy_from_slice(&self.item_use.encode().expect("validated timed item"));
        }
        if version >= 74 {
            let start = ITEM_USE_SIZE - 8;
            let middle = start + world_core::nation_mission::rank_seven::RECORD_SIZE;
            bytes[start..middle]
                .copy_from_slice(&self.rank_seven.encode().expect("validated rank7 missions"));
            bytes[middle..RANK7_SIZE - 8]
                .copy_from_slice(&self.marauder.encode().expect("validated Marauder"));
        }
        if version >= 75 {
            bytes[RANK7_SIZE - 8..SECRET_SIZE - 8].copy_from_slice(
                &self
                    .secret_weapon
                    .encode()
                    .expect("validated enemy controller"),
            );
        }
        if version >= 76 {
            bytes[SECRET_SIZE - 8..AFFLICTIONS_SIZE - 8].copy_from_slice(
                &self
                    .afflictions
                    .encode()
                    .expect("validated friendly afflictions"),
            );
        }
        if version >= 77 {
            let at = AFFLICTIONS_SIZE - 8;
            let mid = at + world_core::nation_mission::finale::RECORD_SIZE;
            bytes[at..mid].copy_from_slice(&self.finale.encode().expect("validated finale book"));
            bytes[mid..FINALE_SIZE - 8].copy_from_slice(
                &self
                    .fountain
                    .encode()
                    .expect("validated Fountain controller"),
            );
        }
        if version >= 78 {
            bytes[FINALE_SIZE - 8..ADDITIONAL_SIZE - world_core::party_battle::ADDITIONAL_SIZE - 8]
                .copy_from_slice(
                    &self
                        .real_magic
                        .encode_additional()
                        .expect("validated additional magic"),
                );
        }
        if version >= 78 {
            bytes[ADDITIONAL_SIZE - world_core::party_battle::ADDITIONAL_SIZE - 8
                ..ADDITIONAL_SIZE - 8]
                .copy_from_slice(&self.party_battle.encode_additional());
        }
        if version >= 79 {
            bytes[ADDITIONAL_SIZE - 8..MEDICINE_SIZE - 8]
                .copy_from_slice(&self.medicine.encode().expect("validated medicine"));
        }
        if version >= 80 {
            bytes[MEDICINE_SIZE - 8..KAZHAM_SIZE - 8]
                .copy_from_slice(&self.kazham.encode().expect("validated Kazham passage"));
        }
        if version >= 82 {
            bytes[KAZHAM_SIZE - 8..LIGHTBRINGER_SIZE - 8]
                .copy_from_slice(&self.lightbringer.encode().expect("validated Lightbringer"));
        }
        if version >= 83 {
            // Controls have their independent save67 extent above. The later
            // expanded group tail encodes only the group, just like its frozen
            // prefix, and must not feed live controls to the legacy encoder.
            let mut group = self.battle_group;
            group.controls = Default::default();
            let group = group.encode();
            bytes[LIGHTBRINGER_SIZE - 8..EXPANDED_GROUP_SIZE - 8]
                .copy_from_slice(&group[world_core::battle_group::LEGACY_RECORD_SIZE..]);
        }
        if version >= 84 {
            bytes[EXPANDED_GROUP_SIZE - 8..ABILITY_EXTENSION_SIZE - 8]
                .copy_from_slice(&self.tactical.abilities.encode_extension());
        }
        if version >= 85 {
            bytes[ABILITY_EXTENSION_SIZE - 8..HEALING_ABILITIES_SIZE - 8]
                .copy_from_slice(&self.tactical.abilities.encode_healing());
        }
        if version >= 86 {
            bytes[HEALING_ABILITIES_SIZE - 8..DAMAGE_AFFLICTIONS_SIZE - 8].copy_from_slice(
                &self
                    .afflictions
                    .encode_extra()
                    .expect("validated damage-affliction record"),
            );
        }
        let check = fingerprint(&bytes[..check_at]);
        bytes[check_at..].copy_from_slice(&check.to_le_bytes());
        bytes
    }

    /// Conditional tail saves. save145: the exact save144 body of the legacy
    /// records, then a length-prefixed composite mixed envelope. save146: the
    /// same body, then the BRW1 Bard artifact record, then a length-prefixed
    /// mixed envelope that is empty when mixed history is unused. A fingerprint
    /// covers everything. Predecessor selection and bytes are unchanged.
    pub(crate) fn encode_mixed_save(&self) -> Result<Vec<u8>, String> {
        if !self.tail_format() {
            return Err("Only used tail history uses save145/146".into());
        }
        self.windurst_experiment
            .validate(self.other_nations, &self.key_items)?;
        self.windurst_charge
            .validate_records(self.other_nations, &self.key_items)?;
        // Revision 28: save167 (AXT2) always carries the TRU1 slot (all zero
        // when Trust is unused).
        let wide = self.actors_extended2();
        let used_tru = self.trust.used();
        // re823: save166 (TRU1) always carries the AYS1, AYA1 and SOA1 slots.
        let tru = wide || used_tru;
        // re816: save165 (SOA1) always carries the AYS1 and AYA1 slots.
        let soa = tru || self.soa.used();
        // re810: save164 (AYA1) always carries the AYS1 slot.
        let aya = soa || self.abyssea.atma_used();
        let ays = aya || self.abyssea.used();
        // re803: save163 always carries the XSP1 and XGS1 slots (all zero
        // when unused).
        let xsp = ays || self.expansion_spells_used();
        let used_cwq = self.wotg.quests().used();
        // re802: save162 always carries the CWQ1 slot (all zero when unused).
        let cwq = xsp || used_cwq;
        let used_jpt = self.merits.job_points.used();
        // save161/162 always carry the JPT1 slot (all zero when unused).
        let jpt = cwq || used_jpt;
        // save160 always carries the WTG1 slot (all zero when unused).
        let wtg = jpt || self.wotg.used();
        let used_xj2 = self.career.expansion_used();
        // save159 always carries the XJ2 slot (all zero when unused).
        let xj2 = wtg || used_xj2;
        let used_rmt = self.merits.retail.used();
        // save158 always carries the RMT1 slot (all zero when unused).
        let rmt = xj2 || used_rmt;
        // save157 always carries the MOG1 slot (the empty Mog House when unused).
        let mog = rmt || self.mog_house.used();
        let actors = self.actors_extended();
        // save156 always carries the AXT1 slot (zero when unused).
        let axt = mog || actors;
        let warp = axt || self.warp_book.used();
        let fire = warp || self.fire_witness.used();
        let charge = fire || self.windurst_charge.used();
        let experiment = charge || self.windurst_experiment.used();
        let aht = experiment || self.aht_urhgan_format();
        let promathia = aht || self.promathia_format();
        let ninja = promathia || self.ninja_format();
        let bard = ninja || self.bard_rewards.used();
        let version = if wide {
            WIDE_AREA_SAVE_VERSION
        } else if tru {
            TRUST_SAVE_VERSION
        } else if soa {
            ADOULIN_SAVE_VERSION
        } else if aya {
            ATMA_SAVE_VERSION
        } else if ays {
            ABYSSEA_SAVE_VERSION
        } else if xsp {
            EXPANSION_SPELLS_SAVE_VERSION
        } else if cwq {
            CRYSTAL_WAR_SAVE_VERSION
        } else if jpt {
            JOB_POINTS_SAVE_VERSION
        } else if wtg {
            WINGS_SAVE_VERSION
        } else if xj2 {
            EXPANSION_JOBS_SAVE_VERSION
        } else if rmt {
            RETAIL_MERITS_SAVE_VERSION
        } else if mog {
            MOG_HOUSE_SAVE_VERSION
        } else if actors {
            ACTOR_EXTENSION_SAVE_VERSION
        } else if warp {
            WARP_NETWORK_SAVE_VERSION
        } else if fire {
            FIRE_WITNESS_SAVE_VERSION
        } else if charge {
            WINDURST_CHARGE_SAVE_VERSION
        } else if experiment {
            WINDURST_EXPERIMENT_SAVE_VERSION
        } else if aht {
            AHT_URHGAN_SAVE_VERSION
        } else if promathia {
            PROMATHIA_SAVE_VERSION
        } else if ninja {
            NINJA_SAVE_VERSION
        } else if bard {
            BARD_REWARDS_SAVE_VERSION
        } else {
            MIXED_SAVE_VERSION
        };
        let envelope = if self.mixed.used() {
            crate::checkpoint_ref(self).encode_mixed(self.zone)?
        } else {
            Vec::new()
        };
        let mut legacy = self.clone();
        legacy.windurst_experiment = Default::default();
        legacy.windurst_charge = Default::default();
        legacy.fire_witness = Default::default();
        legacy.warp_book = Default::default();
        legacy.wotg = Default::default();
        legacy.abyssea = Default::default();
        legacy.soa = Default::default();
        legacy.trust = Default::default();
        // re823: an alter ego's legacy records stay within its seat's base
        // caps (TRU1 carries its own HP and MP) and drop a pending cast.
        legacy.party_battle = legacy.party_battle.persistable();
        legacy.mog_house = Default::default();
        // re801: the expansion spells and skills live in the save162 tail.
        legacy.real_magic = legacy.real_magic.without_expansion();
        // re794: the mirrored retail ranks are not written to the frozen records.
        world_core::retail_merit_books::strip(world_core::retail_books!(legacy.data_mut()));
        legacy.mixed = Default::default();
        legacy.bard_rewards = Default::default();
        legacy.ninja_shadows = Default::default();
        legacy.ninja_runtime = Default::default();
        legacy.blue_book = Default::default();
        legacy.corsair_roll = Default::default();
        legacy.dancer_state = Default::default();
        legacy.key_items = Default::default();
        legacy.zilart = Default::default();
        legacy.battlefields = Default::default();
        legacy.scholar_state = Default::default();
        legacy.cop = Default::default();
        legacy.cop_battlefields = Default::default();
        legacy.aht = Default::default();
        legacy.aht_battlefields = Default::default();
        let mut out = legacy.encode_version(144)[..AMBIENT_SIZE - 8].to_vec();
        out[8..12].copy_from_slice(&version.to_le_bytes());
        if bard {
            out.extend_from_slice(&self.bard_rewards.encode());
        }
        if ninja {
            out.extend_from_slice(&self.ninja_shadows.encode()?);
            out.extend_from_slice(&self.ninja_runtime.encode()?);
            out.extend_from_slice(&self.blue_book.encode()?);
            out.extend_from_slice(&self.corsair_roll.encode()?);
            out.extend_from_slice(&self.dancer_state.encode()?);
            out.extend_from_slice(&self.key_items.encode()?);
            out.extend_from_slice(&self.zilart.encode()?);
            out.extend_from_slice(&self.battlefields.encode()?);
            out.extend_from_slice(&self.scholar_state.encode()?);
        }
        if promathia {
            out.extend_from_slice(&self.cop.encode()?);
            out.extend_from_slice(&self.cop_battlefields.encode()?);
        }
        if aht {
            out.extend_from_slice(&self.aht.encode()?);
            out.extend_from_slice(&self.aht_battlefields.encode()?);
        }
        if experiment {
            out.extend_from_slice(&self.windurst_experiment.encode()?);
        }
        if charge {
            out.extend_from_slice(&self.windurst_charge.encode()?);
        }
        if fire {
            out.extend_from_slice(&self.fire_witness.encode(self.clock.ticks())?);
        }
        if warp {
            out.extend_from_slice(&self.warp_book.encode()?);
        }
        if actors {
            out.extend_from_slice(&world_core::actor_extension::encode(
                &self.area_combat,
                &self.area_motion,
                &self.steal_claims,
            ));
        } else if axt {
            out.extend_from_slice(&[0; world_core::actor_extension::RECORD_SIZE]);
        }
        if mog {
            out.extend_from_slice(&self.mog_house.encode());
        }
        if used_rmt {
            out.extend_from_slice(&self.merits.retail.encode());
        } else if rmt {
            out.extend_from_slice(&[0; world_core::retail_merits::RECORD_SIZE]);
        }
        if used_xj2 {
            out.extend_from_slice(&self.career.encode_expansion());
        } else if xj2 {
            out.extend_from_slice(&[0; world_core::jobs::EXPANSION_RECORD]);
        }
        if wtg {
            out.extend_from_slice(&self.wotg.encode());
        }
        if used_jpt {
            out.extend_from_slice(&self.merits.job_points.encode());
        } else if jpt {
            out.extend_from_slice(&[0; world_core::job_points::RECORD_SIZE]);
        }
        if cwq {
            // re802: CWQ1 (all zero in a save162 without quests).
            out.extend_from_slice(&self.wotg.quests().encode());
        }
        if xsp {
            out.extend_from_slice(&self.real_magic.encode_expansion()?);
            out.extend_from_slice(&self.real_magic.geomancy_skills.encode());
        }
        if ays {
            out.extend_from_slice(&self.abyssea.encode());
        }
        if aya {
            out.extend_from_slice(&self.abyssea.encode_atma());
        }
        if soa {
            out.extend_from_slice(&self.soa.encode());
        }
        if tru && !used_tru {
            out.extend_from_slice(&[0; world_core::trust::RECORD_SIZE]);
        } else if tru {
            let resources = self.party_battle.seat_resources();
            if RE830_RECASTS.with(std::cell::Cell::get) {
                // re830's layout, only to check a save it wrote is canonical.
                let (core, ext) = self.trust.encode_re830_with(resources);
                out.extend_from_slice(&core);
                out.extend_from_slice(&ext);
            } else {
                // re831: the re823 record; running call recasts go to the
                // sidecar (`crate::trust_recasts`), never into the save.
                out.extend_from_slice(&self.trust.encode_with(resources));
            }
        }
        if wide {
            out.extend_from_slice(&world_core::actor_extension::encode2(
                &self.area_combat,
                &self.area_motion,
                &self.steal_claims,
            ));
        }
        out.extend_from_slice(&(envelope.len() as u32).to_le_bytes());
        out.extend_from_slice(&envelope);
        let check = fingerprint(&out);
        out.extend_from_slice(&check.to_le_bytes());
        Ok(out)
    }
    fn decode_mixed_save(bytes: &[u8]) -> Result<Self, String> {
        let former = world_core::inventory::former_reads();
        let body = AMBIENT_SIZE - 8;
        if bytes.len() < body + 4 + 8 || bytes.len() > MIXED_SAVE_MAX || &bytes[..8] != MAGIC {
            return Err("invalid or incomplete tail save".into());
        }
        let version = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        // Revision 28: save167 is save166's tail and AXT2.
        let wide = version == WIDE_AREA_SAVE_VERSION;
        let wide_size = if wide {
            world_core::actor_extension::RECORD2_SIZE
        } else {
            0
        };
        // re823: save166 is save165's tail and TRU1.
        let tru = wide || version == TRUST_SAVE_VERSION;
        let tru_size = if tru {
            world_core::trust::RECORD_SIZE + wide_size
        } else {
            0
        };
        // re816: save165 is save164's tail and SOA1.
        let soa = tru || version == ADOULIN_SAVE_VERSION;
        let soa_size = if soa {
            world_core::soa::RECORD_SIZE + tru_size
        } else {
            0
        };
        // re810: save164 is save163's tail and AYA1.
        let aya = soa || version == ATMA_SAVE_VERSION;
        let aya_size = if aya {
            world_core::abyssea::ATMA_RECORD_SIZE + soa_size
        } else {
            0
        };
        let ays = aya || version == ABYSSEA_SAVE_VERSION;
        let ays_size = if ays {
            world_core::abyssea::RECORD_SIZE + aya_size
        } else {
            0
        };
        let xsp = ays || version == EXPANSION_SPELLS_SAVE_VERSION;
        let xsp_size = if xsp { EXPANSION_SPELLS_TAIL } else { 0 };
        let cwq = xsp || version == CRYSTAL_WAR_SAVE_VERSION;
        let cwq_size = if cwq {
            world_core::crystal_war::RECORD_SIZE
        } else {
            0
        };
        let jpt = cwq || version == JOB_POINTS_SAVE_VERSION;
        let jpt_size = if jpt {
            world_core::job_points::RECORD_SIZE
        } else {
            0
        };
        let wtg = jpt || version == WINGS_SAVE_VERSION;
        let wtg_size = if wtg {
            world_core::wotg::RECORD_SIZE
        } else {
            0
        };
        let xj2 = wtg || version == EXPANSION_JOBS_SAVE_VERSION;
        let xj2_size = if xj2 {
            world_core::jobs::EXPANSION_RECORD
        } else {
            0
        };
        let rmt = xj2 || version == RETAIL_MERITS_SAVE_VERSION;
        let rmt_size = if rmt {
            world_core::retail_merits::RECORD_SIZE
        } else {
            0
        };
        // `mog_size` spans the MOG1 slot and, in a save157, RMT1 after it
        // (and, in a save158, XJ2 after that; in a save159, WTG1; in a
        // save160, JPT1 last).
        let mog = rmt || version == MOG_HOUSE_SAVE_VERSION;
        let mog_size = if mog {
            world_core::mog_house::RECORD_SIZE
                + rmt_size
                + xj2_size
                + wtg_size
                + jpt_size
                + cwq_size
                + xsp_size
                + ays_size
        } else {
            0
        };
        // save156 carries the AXT1 slot, canonical zero when unused.
        let actors = mog || version == ACTOR_EXTENSION_SAVE_VERSION;
        let actor_size = if actors {
            world_core::actor_extension::RECORD_SIZE
        } else {
            0
        };
        let warp = actors || version == WARP_NETWORK_SAVE_VERSION;
        let warp_size = if warp {
            world_core::warp_network::RECORD_SIZE
        } else {
            0
        };
        let fire = warp || version == FIRE_WITNESS_SAVE_VERSION;
        // The trailing records after the WHC1 charge: FWI1, TEL1, AXT1, MOG1.
        let fire_size = if fire {
            world_core::fire_witness::RECORD_SIZE + warp_size + actor_size + mog_size
        } else {
            0
        };
        let charge = fire || version == WINDURST_CHARGE_SAVE_VERSION;
        let charge_size = if charge {
            world_core::windurst_charge::RECORD_SIZE
        } else {
            0
        };
        let experiment = charge || version == WINDURST_EXPERIMENT_SAVE_VERSION;
        let experiment_size = if experiment {
            world_core::windurst_experiment::RECORD_SIZE
        } else {
            0
        };
        let line = world_core::mission_line::RECORD_SIZE + world_core::battlefield::RECORD_SIZE;
        let promathia = match version {
            AHT_URHGAN_SAVE_VERSION
            | WINDURST_EXPERIMENT_SAVE_VERSION
            | WINDURST_CHARGE_SAVE_VERSION
            | FIRE_WITNESS_SAVE_VERSION
            | WARP_NETWORK_SAVE_VERSION
            | ACTOR_EXTENSION_SAVE_VERSION
            | MOG_HOUSE_SAVE_VERSION
            | RETAIL_MERITS_SAVE_VERSION
            | EXPANSION_JOBS_SAVE_VERSION
            | WINGS_SAVE_VERSION
            | JOB_POINTS_SAVE_VERSION
            | CRYSTAL_WAR_SAVE_VERSION
            | EXPANSION_SPELLS_SAVE_VERSION
            | ABYSSEA_SAVE_VERSION
            | ATMA_SAVE_VERSION
            | ADOULIN_SAVE_VERSION
            | TRUST_SAVE_VERSION
            | WIDE_AREA_SAVE_VERSION => 2 * line,
            PROMATHIA_SAVE_VERSION => line,
            _ => 0,
        };
        let rewards = promathia
            + experiment_size
            + charge_size
            + fire_size
            + match version {
                MIXED_SAVE_VERSION => 0,
                BARD_REWARDS_SAVE_VERSION => world_core::bard_rewards::RECORD_SIZE,
                NINJA_SAVE_VERSION
                | PROMATHIA_SAVE_VERSION
                | AHT_URHGAN_SAVE_VERSION
                | WINDURST_EXPERIMENT_SAVE_VERSION
                | WINDURST_CHARGE_SAVE_VERSION
                | FIRE_WITNESS_SAVE_VERSION
                | WARP_NETWORK_SAVE_VERSION
                | ACTOR_EXTENSION_SAVE_VERSION
                | MOG_HOUSE_SAVE_VERSION
                | RETAIL_MERITS_SAVE_VERSION
                | EXPANSION_JOBS_SAVE_VERSION
                | WINGS_SAVE_VERSION
                | JOB_POINTS_SAVE_VERSION
                | CRYSTAL_WAR_SAVE_VERSION
                | EXPANSION_SPELLS_SAVE_VERSION
                | ABYSSEA_SAVE_VERSION
                | ATMA_SAVE_VERSION
                | ADOULIN_SAVE_VERSION
                | TRUST_SAVE_VERSION
                | WIDE_AREA_SAVE_VERSION => {
                    world_core::bard_rewards::RECORD_SIZE
                        + world_core::ninja_shadows::RECORD_SIZE
                        + world_core::ninja_runtime::RECORD_SIZE
                        + world_core::blue_set::RECORD_SIZE
                        + world_core::corsair_rolls::RECORD_SIZE
                        + world_core::dancer::RECORD_SIZE
                        + world_core::key_items::RECORD_SIZE
                        + world_core::mission_line::RECORD_SIZE
                        + world_core::battlefield::RECORD_SIZE
                        + world_core::scholar::RECORD_SIZE
                }
                _ => return Err("invalid tail save version".into()),
            };
        let end = bytes.len() - 8;
        if fingerprint(&bytes[..end]) != u64::from_le_bytes(bytes[end..].try_into().unwrap()) {
            return Err("tail save checksum mismatch".into());
        }
        if body + rewards + 4 > end {
            return Err("truncated tail save".into());
        }
        let at = body + rewards;
        // re830: TRU1's recast entries sit between TRU1 and the envelope.
        let recasts = if tru && !wide {
            world_core::trust::Record::recast_bytes(&bytes[at - tru_size..at])?
        } else {
            0
        };
        if at + recasts + 4 > end {
            return Err("truncated tail save".into());
        }
        let env = at + recasts;
        let len = u32::from_le_bytes(bytes[env..env + 4].try_into().unwrap()) as usize;
        if env + 4 + len != end {
            return Err("tail save envelope length mismatch".into());
        }
        let mut legacy = bytes[..body].to_vec();
        legacy[8..12].copy_from_slice(&144u32.to_le_bytes());
        let check = fingerprint(&legacy);
        legacy.extend_from_slice(&check.to_le_bytes());
        let axt = &bytes[at - mog_size - actor_size..at - mog_size];
        let overflow = if wide {
            // Revision 28: AXT2 last, after TRU1.
            Some(world_core::actor_extension::Overflow::split2(
                axt,
                &bytes[at - wide_size..at],
            )?)
        } else if actors && !(mog && axt.iter().all(|b| *b == 0)) {
            Some(world_core::actor_extension::Overflow::split(axt)?)
        } else {
            None
        };
        // re795: XJ2 completes the career, restored inside the body decode.
        // re797: a save159's XJ2 slot is all zero when no expansion job is
        // unlocked (the canonical re-encode below refuses any other zeros).
        let tail = at - ays_size - xsp_size - cwq_size - jpt_size;
        let expansion = xj2
            .then(|| &bytes[tail - wtg_size - xj2_size..tail - wtg_size])
            .filter(|x| !(wtg && x.iter().all(|b| *b == 0)));
        // The HP and MP merits raise the maximum the body is checked against,
        // so the retail ledger is known before it too.
        let mog_end = (at - mog_size) + world_core::mog_house::RECORD_SIZE;
        let ledger = (mog && rmt)
            .then(|| &bytes[mog_end..mog_end + rmt_size])
            .filter(|b| !(xj2 && b.iter().all(|b| *b == 0)))
            .map(world_core::retail_merits::Ledger::decode)
            .transpose()?;
        let (snapshot, mut lowered) =
            noting_lowered(|| Self::decode_with(&legacy, overflow, expansion, ledger));
        let mut snapshot = snapshot?;
        if rewards > 0 {
            let brw = body + world_core::bard_rewards::RECORD_SIZE;
            snapshot.bard_rewards = world_core::bard_rewards::Book::decode(&bytes[body..brw])?;
            if [
                NINJA_SAVE_VERSION,
                PROMATHIA_SAVE_VERSION,
                AHT_URHGAN_SAVE_VERSION,
                WINDURST_EXPERIMENT_SAVE_VERSION,
                WINDURST_CHARGE_SAVE_VERSION,
                FIRE_WITNESS_SAVE_VERSION,
                WARP_NETWORK_SAVE_VERSION,
                ACTOR_EXTENSION_SAVE_VERSION,
                MOG_HOUSE_SAVE_VERSION,
                RETAIL_MERITS_SAVE_VERSION,
                EXPANSION_JOBS_SAVE_VERSION,
                WINGS_SAVE_VERSION,
                JOB_POINTS_SAVE_VERSION,
                CRYSTAL_WAR_SAVE_VERSION,
                EXPANSION_SPELLS_SAVE_VERSION,
                ABYSSEA_SAVE_VERSION,
                ATMA_SAVE_VERSION,
                ADOULIN_SAVE_VERSION,
                TRUST_SAVE_VERSION,
                WIDE_AREA_SAVE_VERSION,
            ]
            .contains(&version)
            {
                let uts = brw + world_core::ninja_shadows::RECORD_SIZE;
                snapshot.ninja_shadows =
                    world_core::ninja_shadows::Image::decode(&bytes[brw..uts])?;
                let nin = uts + world_core::ninja_runtime::RECORD_SIZE;
                snapshot.ninja_runtime =
                    world_core::ninja_runtime::Runtime::decode(&bytes[uts..nin])?;
                let blu = nin + world_core::blue_set::RECORD_SIZE;
                snapshot.blue_book = world_core::blue_set::Book::decode(&bytes[nin..blu])?;
                let cor = blu + world_core::corsair_rolls::RECORD_SIZE;
                snapshot.corsair_roll =
                    world_core::corsair_rolls::Runtime::decode(&bytes[blu..cor])?;
                let dnc = cor + world_core::dancer::RECORD_SIZE;
                snapshot.dancer_state = world_core::dancer::State::decode(&bytes[cor..dnc])?;
                let key = dnc + world_core::key_items::RECORD_SIZE;
                snapshot.key_items = world_core::key_items::KeyItems::decode(&bytes[dnc..key])?;
                let zil = key + world_core::mission_line::RECORD_SIZE;
                snapshot.zilart = world_core::mission_line::Progress::decode(&bytes[key..zil])?;
                let bcf = zil + world_core::battlefield::RECORD_SIZE;
                snapshot.battlefields = world_core::battlefield::Record::decode(&bytes[zil..bcf])?;
                let sch = bcf + world_core::scholar::RECORD_SIZE;
                snapshot.scholar_state = world_core::scholar::State::decode(&bytes[bcf..sch])?;
                if version == PROMATHIA_SAVE_VERSION
                    || version == AHT_URHGAN_SAVE_VERSION
                    || experiment
                {
                    let cop = sch + world_core::mission_line::RECORD_SIZE;
                    snapshot.cop =
                        world_core::mission_line::PromathiaProgress::decode(&bytes[sch..cop])?;
                    let bcf2 = cop + world_core::battlefield::RECORD_SIZE;
                    snapshot.cop_battlefields =
                        world_core::battlefield::Ledger::decode(&bytes[cop..bcf2])?;
                    if version == AHT_URHGAN_SAVE_VERSION || experiment {
                        let aht = bcf2 + world_core::mission_line::RECORD_SIZE;
                        snapshot.aht =
                            world_core::mission_line::AhtUrhganProgress::decode(&bytes[bcf2..aht])?;
                        snapshot.aht_battlefields = world_core::battlefield::Ledger::decode(
                            &bytes[aht..at - experiment_size - charge_size - fire_size],
                        )?;
                    }
                }
            }
        }
        if experiment {
            snapshot.windurst_experiment = world_core::windurst_experiment::State::decode(
                &bytes
                    [at - experiment_size - charge_size - fire_size..at - charge_size - fire_size],
            )?;
        }
        if charge {
            snapshot.windurst_charge = world_core::windurst_charge::State::decode(
                &bytes[at - charge_size - fire_size..at - fire_size],
            )?;
        }
        if fire {
            let tick = snapshot.clock.ticks();
            let fwi = at - fire_size + world_core::fire_witness::RECORD_SIZE;
            snapshot.fire_witness =
                world_core::fire_witness::State::decode(&bytes[at - fire_size..fwi], tick)?;
        }
        if warp {
            snapshot.warp_book = world_core::warp_network::Book::decode(
                &bytes[at - warp_size - actor_size - mog_size..at - actor_size - mog_size],
            )?;
        }
        if mog {
            let mog_at = at - mog_size;
            let mog_end = mog_at + world_core::mog_house::RECORD_SIZE;
            snapshot.mog_house =
                world_core::mog_house::Record::decode(&bytes[mog_at..mog_end], snapshot.career)?;
            let rmt_end = mog_end + rmt_size;
            // re795: a save158's RMT1 slot is all zero when retail merits are
            // unused (the canonical re-encode below refuses any other zeros).
            if rmt && !(xj2 && bytes[mog_end..rmt_end].iter().all(|b| *b == 0)) {
                // re794: the retail ledger, then the books mirror its ranks.
                snapshot.merits.retail =
                    world_core::retail_merits::Ledger::decode(&bytes[mog_end..rmt_end])?;
                world_core::retail_merit_books::project(world_core::retail_books!(
                    snapshot.data_mut()
                ));
            }
        }
        if wtg {
            // re797: WTG1, then checked against the restored key items.
            snapshot.wotg = world_core::wotg::Progress::decode(&bytes[tail - wtg_size..tail])?;
            snapshot.wotg.validate(&snapshot.key_items)?;
        }
        let jpt_bytes = &bytes[tail..tail + jpt_size];
        if jpt && !(cwq && jpt_bytes.iter().all(|b| *b == 0)) {
            // re799: JPT1 (an all-zero or empty record is refused; re801,
            // re802: a save161/162's slot is all zero when no job points are
            // used).
            snapshot.merits.job_points = world_core::job_points::Ledger::decode(jpt_bytes)?;
        }
        if cwq {
            // re802: CWQ1 (all zero in a save162 without quests; the
            // canonical re-encode below refuses an all-zero save161 slot),
            // then checked against the restored key items.
            let cw = tail + jpt_size;
            *snapshot.wotg.quests_mut() =
                world_core::crystal_war::Log::decode(&bytes[cw..cw + cwq_size])?;
            snapshot.wotg.validate(&snapshot.key_items)?;
        }
        if xsp {
            // re801: XSP1 then XGS1, over the restored additional magic.
            let xs = tail + jpt_size + cwq_size;
            let xg = xs + world_core::expansion_magic::RECORD_SIZE;
            snapshot.real_magic = world_core::real_magic::State::decode_expansion(
                snapshot.real_magic,
                &bytes[xs..xg],
            )?;
            snapshot.real_magic.geomancy_skills =
                world_core::expansion_gear::Skills::decode(&bytes[xg..at - ays_size])?;
        }
        if soa {
            // re823: TRU1 last (an unused TRU1 is refused); SOA1 may then be
            // all zero.
            let tru_start = at - tru_size;
            let tru_end = at - wide_size;
            // Revision 28: a save167's TRU1 slot is all zero when Trust is
            // unused.
            if tru && !(wide && bytes[tru_start..tru_end].iter().all(|b| *b == 0)) {
                let (trust, resources) = world_core::trust::Record::decode_full(
                    &bytes[tru_start..tru_end],
                    &bytes[at..env],
                )?;
                snapshot.trust = trust;
                if !snapshot.trust.used() {
                    return Err("noncanonical Trust tail save".into());
                }
                // The alter egos take their seats before the save validates.
                let seats = world_core::trust::battle_seats(&snapshot.trust);
                snapshot.party_battle.bind_seats(seats);
                let above = snapshot.party_battle.restore_seat_resources(resources)?;
                // The older record keeps an alter ego within its seat's
                // maximum too. That one may have changed either way since the
                // file was written, and then this file is not the bytes the
                // record writes now.
                if above
                    || snapshot.party_battle.persistable().resources() != recorded_companions(bytes)
                {
                    note_lowered();
                    lowered = true;
                }
            }
            // re816: AYS1, AYA1 (each all zero when unused), then SOA1 (an
            // all-zero or empty SOA1 is refused unless TRU1 follows).
            let soa_start = tru_start - world_core::soa::RECORD_SIZE;
            snapshot.soa = world_core::soa::Record::decode(&bytes[soa_start..tru_start])?;
            if !snapshot.soa.used() && !tru {
                return Err("noncanonical Adoulin tail save".into());
            }
            let ays_end = soa_start - world_core::abyssea::ATMA_RECORD_SIZE;
            let ays_bytes = &bytes[at - ays_size..ays_end];
            let atma = &bytes[ays_end..soa_start];
            snapshot.abyssea = if atma.iter().any(|b| *b != 0) {
                world_core::abyssea::Record::decode_with_atma(ays_bytes, atma)?
            } else {
                world_core::abyssea::Record::decode(ays_bytes)?
            };
        } else if aya {
            // re810: AYS1 then AYA1 (an all-zero or empty AYA1 is refused).
            let ays_end = at - aya_size;
            snapshot.abyssea = world_core::abyssea::Record::decode_with_atma(
                &bytes[at - ays_size..ays_end],
                &bytes[ays_end..at],
            )?;
        } else if ays {
            // re803: AYS1 (an all-zero or empty record is refused).
            snapshot.abyssea = world_core::abyssea::Record::decode(&bytes[at - ays_size..at])?;
            if !snapshot.abyssea.used() || snapshot.abyssea.atma_used() {
                return Err("noncanonical Abyssea tail save".into());
            }
        }
        if len > 0 {
            let mut checkpoint = crate::checkpoint_ref(&snapshot);
            checkpoint.decode_mixed(&bytes[env + 4..end], snapshot.zone)?;
            snapshot.mixed = checkpoint.mixed.clone();
        }
        // A TP record keeps the rules identity it was written with here; the
        // next write upgrades it.
        let encoded = world_core::tactical::as_read(|| {
            if snapshot.trust.recast_count() > 0 {
                // re830's save: canonical in its own layout; converted on load.
                re830_layout(|| snapshot.encode_mixed_save())
            } else {
                snapshot.encode_mixed_save()
            }
        })?;
        lowered |= former != world_core::inventory::former_reads();
        if !lowered && encoded != bytes {
            return Err("noncanonical tail save".into());
        }
        Ok(snapshot)
    }

    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, String> {
        Self::decode_with(bytes, None, None, None)
    }
    /// re772: `overflow` is the actor extension record of the save155 tail
    /// whose legacy body this is (the rows beyond the inline 128).
    fn decode_with(
        bytes: &[u8],
        overflow: Option<world_core::actor_extension::Overflow>,
        expansion: Option<&[u8]>,
        ledger: Option<world_core::retail_merits::Ledger>,
    ) -> Result<Self, String> {
        if bytes.len() >= 12
            && (bytes[8..12] == MIXED_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == BARD_REWARDS_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == NINJA_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == PROMATHIA_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == AHT_URHGAN_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == WINDURST_EXPERIMENT_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == WINDURST_CHARGE_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == FIRE_WITNESS_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == WARP_NETWORK_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == ACTOR_EXTENSION_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == MOG_HOUSE_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == RETAIL_MERITS_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == EXPANSION_JOBS_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == WINGS_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == JOB_POINTS_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == CRYSTAL_WAR_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == EXPANSION_SPELLS_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == ABYSSEA_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == ATMA_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == ADOULIN_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == TRUST_SAVE_VERSION.to_le_bytes()
                || bytes[8..12] == WIDE_AREA_SAVE_VERSION.to_le_bytes())
        {
            return Self::decode_mixed_save(bytes);
        }
        if ![
            60,
            64,
            72,
            136,
            144,
            176,
            192,
            208,
            216,
            224,
            SIZE,
            CAREER_SIZE,
            MANAFONT_SIZE,
            REAL_SIZE,
            TACTICAL_SIZE,
            STUDY_SIZE,
            MAX_SIZE,
            FALL_SIZE,
            STAFF_SIZE,
            POISON_SIZE,
            HAND_SIZE,
            AREA_SIZE,
            ENCOUNTER_SIZE,
            OBJECTIVE_SIZE,
            MOTION_SIZE,
            LOOT_SIZE,
            COMMERCE_SIZE,
            BATTLE_SIZE,
            STORAGE_SIZE,
            PARTY_SIZE,
            COMPANION_BATTLE_SIZE,
            MISSION_SIZE,
            QUEST_SIZE,
            GROUP_SIZE,
            PARTY_COMBAT_SIZE,
            CRYSTAL_SIZE,
            ENEMY_MAGIC_SIZE,
            LIMIT_SIZE,
            INVENTORY_SIZE,
            EQUIPMENT_SIZE,
            MAGIC75_SIZE,
            PARTY_MAGIC_SIZE,
            COMPANION_MAGIC_SIZE,
            MELEE_SIZE,
            SUPPORT_SIZE,
            ABILITIES_SIZE,
            CONTROL_SIZE,
            ROYAL_SIZE,
            STARS_SIZE,
            STEAL_SIZE,
            SPECIAL_SIZE,
            MAAT_SIZE,
            ITEM_USE_SIZE,
            RANK7_SIZE,
            SECRET_SIZE,
            AFFLICTIONS_SIZE,
            FINALE_SIZE,
            ADDITIONAL_SIZE,
            MEDICINE_SIZE,
            KAZHAM_SIZE,
            LIGHTBRINGER_SIZE,
            EXPANDED_GROUP_SIZE,
            ABILITY_EXTENSION_SIZE,
            HEALING_ABILITIES_SIZE,
            DAMAGE_AFFLICTIONS_SIZE,
            FIELD_MAGIC_SIZE,
            REMEDY_SIZE,
            ABSORPTION_SIZE,
            ENHANCING_SIZE,
            ATTRIBUTES_SIZE,
            PHYSICAL_SIZE,
            COMBAT_SKILL_EXTENSION_SIZE,
            DEFENSE_SIZE,
            RANGED_SIZE,
            RACE_ATTRIBUTES_SIZE,
            WEAPON_SKILLS_SIZE,
            ENMITY_SIZE,
            MOMENTUM_SIZE,
            TRAITS_SIZE,
            TRAITS_EXTRA_SIZE,
            THF_SIZE,
            SUPPORT_ABILITIES_SIZE,
            MNK_TOOLKIT_SIZE,
            MERITS_SIZE,
            ARTIFACTS_SIZE,
            WEAPON_UNLOCKS_SIZE,
            SKILLCHAINS_SIZE,
            MERIT_WEAPON_SKILLS_SIZE,
            QUBIA_SIZE,
            HORLAIS_SIZE,
            CASTLE_ZVAHL_SIZE,
            GENERAL_MERITS_SIZE,
            STATUS_RECOVERY_SIZE,
            GENERAL_VITALITY_SIZE,
            CURSE_CURSNA_SIZE,
            GENERAL_DEXTERITY_SIZE,
            GENERAL_ATTRIBUTE_EXTENSION_SIZE,
            GROUP1_MERITS_SIZE,
            COMPANION_AI_SIZE,
            STATUS_CLEANSE_SIZE,
            ROSTER_XP_SIZE,
            OTHER_NATIONS_SIZE,
            WAVE_A_SIZE,
            WAVE_B_SIZE,
            WAVE_D_DRK_SIZE,
            WAVE_D_RNG_SIZE,
            WAVE_D_SAM_SIZE,
            PET_SIZE,
            BEASTMASTER_SIZE,
            DRAGOON_SIZE,
            SUMMONER_SIZE,
            PUPPETMASTER_SIZE,
            PUPPETMASTER_EFFECTS_SIZE,
            PUPPETMASTER_TRIGGERS_SIZE,
            PUPPETMASTER_FEEDBACK_SIZE,
            PUPPETMASTER_CIRCUITS_SIZE,
            PUPPETMASTER_DAMAGE_SIZE,
            PUPPETMASTER_TOOLKIT_SIZE,
            PUPPETMASTER_TRIAL_SIZE,
            PUPPETMASTER_INSTANCE_SIZE,
            PUPPETMASTER_TRIAL_RUNTIME_SIZE,
            PUPPETMASTER_STRINGING_SIZE,
            PUPPETMASTER_AUXILIARY_SIZE,
            PUPPETMASTER_GEAR_EFFECTS_SIZE,
            BARD_SIZE,
            BARD_TEMPO_SIZE,
            AMBIENT_SIZE,
        ]
        .contains(&bytes.len())
            || &bytes[..8] != MAGIC
        {
            return Err("invalid or incomplete save".into());
        }
        let version = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        let check_at = match (version, bytes.len()) {
            (1, 60) => 52,
            (2, 64) => 56,
            (3, 72) => 64,
            (4, 136) => 128,
            (5, 144) => 136,
            (6, 176) => 168,
            (7, 192) => 184,
            (8, 208) => 200,
            (9, 216) => 208,
            (10, 224) => 216,
            (11..=14, SIZE) => 248,
            (15..=16, CAREER_SIZE) => CAREER_SIZE - 8,
            (17, MANAFONT_SIZE) => MANAFONT_SIZE - 8,
            (18..=20, REAL_SIZE) => REAL_SIZE - 8,
            (21, TACTICAL_SIZE) => TACTICAL_SIZE - 8,
            (22..=23, STUDY_SIZE) => STUDY_SIZE - 8,
            (24, MAX_SIZE) => MAX_SIZE - 8,
            (25, FALL_SIZE) => FALL_SIZE - 8,
            (26, STAFF_SIZE) => STAFF_SIZE - 8,
            (27, POISON_SIZE) => POISON_SIZE - 8,
            (28, POISON_SIZE) => POISON_SIZE - 8,
            (29, HAND_SIZE) => HAND_SIZE - 8,
            (30, AREA_SIZE) => AREA_SIZE - 8,
            (31, ENCOUNTER_SIZE) => ENCOUNTER_SIZE - 8,
            (32 | 33, OBJECTIVE_SIZE) => OBJECTIVE_SIZE - 8,
            (34, MOTION_SIZE) => MOTION_SIZE - 8,
            (35, LOOT_SIZE) => LOOT_SIZE - 8,
            (36, COMMERCE_SIZE) => COMMERCE_SIZE - 8,
            (37 | 38, BATTLE_SIZE) => BATTLE_SIZE - 8,
            (39, STORAGE_SIZE) => STORAGE_SIZE - 8,
            (40, PARTY_SIZE) => PARTY_SIZE - 8,
            (41 | 42, COMPANION_BATTLE_SIZE) => COMPANION_BATTLE_SIZE - 8,
            (43, MISSION_SIZE) => MISSION_SIZE - 8,
            (44, QUEST_SIZE) => QUEST_SIZE - 8,
            (45..=47, GROUP_SIZE) => GROUP_SIZE - 8,
            (48 | 49, PARTY_COMBAT_SIZE) => PARTY_COMBAT_SIZE - 8,
            (58, LIMIT_SIZE) => LIMIT_SIZE - 8,
            (59, INVENTORY_SIZE) => INVENTORY_SIZE - 8,
            (60, EQUIPMENT_SIZE) => EQUIPMENT_SIZE - 8,
            (61, MAGIC75_SIZE) => MAGIC75_SIZE - 8,
            (62, PARTY_MAGIC_SIZE) => PARTY_MAGIC_SIZE - 8,
            (63, COMPANION_MAGIC_SIZE) => COMPANION_MAGIC_SIZE - 8,
            (64, MELEE_SIZE) => MELEE_SIZE - 8,
            (65, SUPPORT_SIZE) => SUPPORT_SIZE - 8,
            (66, ABILITIES_SIZE) => ABILITIES_SIZE - 8,
            (67, CONTROL_SIZE) => CONTROL_SIZE - 8,
            (68, ROYAL_SIZE) => ROYAL_SIZE - 8,
            (69, STARS_SIZE) => STARS_SIZE - 8,
            (71, SPECIAL_SIZE) => SPECIAL_SIZE - 8,
            (72, MAAT_SIZE) => MAAT_SIZE - 8,
            (73, ITEM_USE_SIZE) => ITEM_USE_SIZE - 8,
            (74, RANK7_SIZE) => RANK7_SIZE - 8,
            (75, SECRET_SIZE) => SECRET_SIZE - 8,
            (76, AFFLICTIONS_SIZE) => AFFLICTIONS_SIZE - 8,
            (77, FINALE_SIZE) => FINALE_SIZE - 8,
            (78, ADDITIONAL_SIZE) => ADDITIONAL_SIZE - 8,
            (79, MEDICINE_SIZE) => MEDICINE_SIZE - 8,
            (80, KAZHAM_SIZE) => KAZHAM_SIZE - 8,
            (81, LIGHTBRINGER_SIZE) => LIGHTBRINGER_SIZE - 8,
            (82, LIGHTBRINGER_SIZE) => LIGHTBRINGER_SIZE - 8,
            (83, EXPANDED_GROUP_SIZE) => EXPANDED_GROUP_SIZE - 8,
            (84, ABILITY_EXTENSION_SIZE) => ABILITY_EXTENSION_SIZE - 8,
            (85, HEALING_ABILITIES_SIZE) => HEALING_ABILITIES_SIZE - 8,
            (86, DAMAGE_AFFLICTIONS_SIZE) => DAMAGE_AFFLICTIONS_SIZE - 8,
            (87, FIELD_MAGIC_SIZE) => FIELD_MAGIC_SIZE - 8,
            (88, REMEDY_SIZE) => REMEDY_SIZE - 8,
            (89, ABSORPTION_SIZE) => ABSORPTION_SIZE - 8,
            (90, ENHANCING_SIZE) => ENHANCING_SIZE - 8,
            (91, ATTRIBUTES_SIZE) => ATTRIBUTES_SIZE - 8,
            (92, PHYSICAL_SIZE) => PHYSICAL_SIZE - 8,
            (93, COMBAT_SKILL_EXTENSION_SIZE) => COMBAT_SKILL_EXTENSION_SIZE - 8,
            (94, DEFENSE_SIZE) => DEFENSE_SIZE - 8,
            (95, RANGED_SIZE) => RANGED_SIZE - 8,
            (96, RACE_ATTRIBUTES_SIZE) => RACE_ATTRIBUTES_SIZE - 8,
            (97, WEAPON_SKILLS_SIZE) => WEAPON_SKILLS_SIZE - 8,
            (98, ENMITY_SIZE) => ENMITY_SIZE - 8,
            (99, MOMENTUM_SIZE) => MOMENTUM_SIZE - 8,
            (100, TRAITS_SIZE) => TRAITS_SIZE - 8,
            (101, TRAITS_EXTRA_SIZE) => TRAITS_EXTRA_SIZE - 8,
            (102, THF_SIZE) => THF_SIZE - 8,
            (103, WEAPON_UNLOCKS_SIZE) => WEAPON_UNLOCKS_SIZE - 8,
            (104, JAB8_SIZE) => JAB8_SIZE - 8,
            (105, QUBIA_SIZE) => QUBIA_SIZE - 8,
            (106, HORLAIS_SIZE) => HORLAIS_SIZE - 8,
            (107, CASTLE_ZVAHL_SIZE) => CASTLE_ZVAHL_SIZE - 8,
            (108, GENERAL_MERITS_SIZE) => GENERAL_MERITS_SIZE - 8,
            (109, STATUS_RECOVERY_SIZE) => STATUS_RECOVERY_SIZE - 8,
            (110, GENERAL_VITALITY_SIZE) => GENERAL_VITALITY_SIZE - 8,
            (111, CURSE_CURSNA_SIZE) => CURSE_CURSNA_SIZE - 8,
            (112, GENERAL_DEXTERITY_SIZE) => GENERAL_DEXTERITY_SIZE - 8,
            (113, GENERAL_ATTRIBUTE_EXTENSION_SIZE) => GENERAL_ATTRIBUTE_EXTENSION_SIZE - 8,
            (114, GROUP1_MERITS_SIZE) => GROUP1_MERITS_SIZE - 8,
            (115, COMPANION_AI_SIZE) => COMPANION_AI_SIZE - 8,
            (116, STATUS_CLEANSE_SIZE) => STATUS_CLEANSE_SIZE - 8,
            (117, ROSTER_XP_SIZE) => ROSTER_XP_SIZE - 8,
            (118, OTHER_NATIONS_SIZE) => OTHER_NATIONS_SIZE - 8,
            (119, WAVE_A_SIZE) => WAVE_A_SIZE - 8,
            (120, WAVE_B_SIZE) => WAVE_B_SIZE - 8,
            (121, WAVE_D_DRK_SIZE) => WAVE_D_DRK_SIZE - 8,
            (122, WAVE_D_RNG_SIZE) => WAVE_D_RNG_SIZE - 8,
            (123, WAVE_D_SAM_SIZE) => WAVE_D_SAM_SIZE - 8,
            (124, PET_SIZE) => PET_SIZE - 8,
            (125, BEASTMASTER_SIZE) => BEASTMASTER_SIZE - 8,
            (126, DRAGOON_SIZE) => DRAGOON_SIZE - 8,
            (127, SUMMONER_SIZE) => SUMMONER_SIZE - 8,
            (128, PUPPETMASTER_SIZE) => PUPPETMASTER_SIZE - 8,
            (129, PUPPETMASTER_EFFECTS_SIZE) => PUPPETMASTER_EFFECTS_SIZE - 8,
            (130, PUPPETMASTER_TRIGGERS_SIZE) => PUPPETMASTER_TRIGGERS_SIZE - 8,
            (131, PUPPETMASTER_FEEDBACK_SIZE) => PUPPETMASTER_FEEDBACK_SIZE - 8,
            (132, PUPPETMASTER_CIRCUITS_SIZE) => PUPPETMASTER_CIRCUITS_SIZE - 8,
            (133, PUPPETMASTER_DAMAGE_SIZE) => PUPPETMASTER_DAMAGE_SIZE - 8,
            (134, PUPPETMASTER_TOOLKIT_SIZE) => PUPPETMASTER_TOOLKIT_SIZE - 8,
            (135, PUPPETMASTER_TRIAL_SIZE) => PUPPETMASTER_TRIAL_SIZE - 8,
            (136, PUPPETMASTER_INSTANCE_SIZE) => PUPPETMASTER_INSTANCE_SIZE - 8,
            (137, PUPPETMASTER_TRIAL_RUNTIME_SIZE) => PUPPETMASTER_TRIAL_RUNTIME_SIZE - 8,
            (138, PUPPETMASTER_STRINGING_SIZE) => PUPPETMASTER_STRINGING_SIZE - 8,
            (139, PUPPETMASTER_AUXILIARY_SIZE) => PUPPETMASTER_AUXILIARY_SIZE - 8,
            (140 | 141, PUPPETMASTER_GEAR_EFFECTS_SIZE) => PUPPETMASTER_GEAR_EFFECTS_SIZE - 8,
            (142, BARD_SIZE) => BARD_SIZE - 8,
            (143, BARD_TEMPO_SIZE) => BARD_TEMPO_SIZE - 8,
            (144, AMBIENT_SIZE) => AMBIENT_SIZE - 8,
            (70, STEAL_SIZE) => STEAL_SIZE - 8,
            (56..=57, ENEMY_MAGIC_SIZE) => ENEMY_MAGIC_SIZE - 8,
            (50..=55, CRYSTAL_SIZE) => CRYSTAL_SIZE - 8,
            _ => return Err(format!("unsupported save version/size {version}")),
        };
        if fingerprint(&bytes[..check_at])
            != u64::from_le_bytes(bytes[check_at..].try_into().unwrap())
        {
            return Err("save checksum failed".into());
        }
        if (6..11).contains(&version) && bytes[156..168] != [0; 12] {
            return Err("Invalid legacy combat reserved bytes.".into());
        }
        if (6..27).contains(&version)
            && u16::from_le_bytes(bytes[154..156].try_into().unwrap()) > 30
        {
            return Err("Legacy combat contains a poison notice.".into());
        }
        if (6..18).contains(&version)
            && u16::from_le_bytes(bytes[154..156].try_into().unwrap()) > 29
        {
            return Err("Legacy combat contains a real spell notice.".into());
        }
        if (6..15).contains(&version)
            && u16::from_le_bytes(bytes[154..156].try_into().unwrap()) > 24
        {
            return Err("Legacy combat contains a future learned spell notice.".into());
        }
        if (8..15).contains(&version) && u16::from_le_bytes(bytes[194..196].try_into().unwrap()) > 1
        {
            return Err("Legacy magic contains a future learned spell.".into());
        }
        if (6..14).contains(&version)
            && u16::from_le_bytes(bytes[154..156].try_into().unwrap()) > 23
        {
            return Err("Legacy combat contains a future spell notice.".into());
        }
        if version == 32 && &bytes[ENCOUNTER_SIZE - 8..ENCOUNTER_SIZE - 4] == b"OPR2" {
            return Err("Future equipment reward in an older save.".into());
        }
        if version >= 31 && bytes[AREA_SIZE - 4..AREA_SIZE] != [0; 4] {
            return Err("Invalid encounter extension reserved bytes.".into());
        }
        let journey = if version == 1 {
            world_core::journey::Journey::default()
        } else {
            world_core::journey::Journey::decode(u32::from_le_bytes(
                bytes[52..56].try_into().unwrap(),
            ))
            .ok_or("invalid saved task phase")?
        };
        if version < 12 && (journey as u32) > 3 {
            return Err("Legacy save contains a future hunt state.".into());
        }
        let clock = if version < 3 {
            world_core::clock::WorldClock::default()
        } else {
            world_core::clock::WorldClock::decode(u64::from_le_bytes(
                bytes[56..64].try_into().unwrap(),
            ))
            .ok_or("invalid saved world time")?
        };
        let values: [f32; 8] = std::array::from_fn(|i| {
            f32::from_le_bytes(bytes[20 + i * 4..24 + i * 4].try_into().unwrap())
        });
        let mut career = if version < 15 {
            world_core::jobs::Career::default()
        } else {
            let end = if version >= 18 { 432 } else { check_at };
            let schema = u32::from_le_bytes(bytes[248..252].try_into().unwrap());
            if schema == 19 && version < 69 {
                return Err("Solo trial context requires the Stars save record".into());
            }
            if schema >= 18 && version < 46 {
                return Err("Support jobs require save46".into());
            }
            if schema >= 17 && version < 37 {
                return Err("Versioned encounters require save37.".into());
            }
            if schema >= 12 && version < 23 {
                return Err("Weapon timing career requires save23.".into());
            }
            if (14..=15).contains(&schema) && version < 28 {
                return Err("Hand-to-hand career requires save28.".into());
            }
            if schema >= 11 && version < 20 {
                return Err("Upgrade career requires save20.".into());
            }
            if schema >= 10 && version < 19 {
                return Err("Equipment career requires save19.".into());
            }
            if schema >= 8 && version < 18 {
                return Err("Real career requires save18.".into());
            }
            world_core::jobs::Career::decode(
                &bytes[248..end],
                world_core::job_content::rules_for_record(&bytes[248..end])?,
            )?
        };
        // These appended words complete the career itself. Restore them before
        // computing caps or decoding health, spells, party resources and combat;
        // otherwise a saved PLD61 temporarily appears to be PLD1 and is refused.
        if version >= 117 {
            career.restore_roster_xp(&bytes[STATUS_CLEANSE_SIZE - 8..ROSTER_XP_SIZE - 8])?;
        }
        if version >= 119 {
            career
                .restore_support_extension(&bytes[OTHER_NATIONS_SIZE - 8..SUPPORT_JOB_SIZE - 8])?;
        }
        // re795: the save158 tail's XJ2 (Geomancer and Rune Fencer).
        if let Some(record) = expansion {
            career.restore_expansion(record)?;
        }
        if version >= 40 {
            career.restore_party(world_core::party::Party::decode(
                &bytes[STORAGE_SIZE - 8..PARTY_SIZE - 8],
            )?)?;
        }
        if version < 17
            && (career.manafont_enabled() || (version >= 8 && bytes[198..200] != [0; 2]))
        {
            return Err("Legacy save contains Manafont fields.".into());
        }
        let mut caps = world_core::resources::caps(career);
        // Decode bounded raw HP first; validate against earned active job effects
        // only after every appended record has been restored below.
        if version >= 18 {
            caps.hp = world_core::resources::MAX_RESOURCE;
            caps.mp = world_core::resources::MAX_RESOURCE;
        }
        let mut snapshot = Self::new(SnapshotData {
            mixed: Default::default(),
            thf: Default::default(),
            support_abilities: Default::default(),
            mnk_toolkit: Default::default(),
            skillchains: Default::default(),
            merit_weapon_skills: Default::default(),
            merit_weapon_skill_book: Default::default(),
            merits: Default::default(),
            general_merits: Default::default(),
            group1_merits: Default::default(),
            artifacts: Default::default(),
            weapon_skill_unlocks: Default::default(),
            storage: Default::default(),
            wallet: if version >= 36 {
                world_core::currency::Wallet::decode(&bytes[LOOT_SIZE - 8..LOOT_SIZE + 16])?
            } else {
                Default::default()
            },
            area_shop: if version >= 36 {
                world_core::area_shop::Binding::decode(
                    &bytes[LOOT_SIZE + 16..COMMERCE_SIZE - 8],
                    u64::from_le_bytes(bytes[HAND_SIZE - 8..AREA_SIZE - 8].try_into().unwrap()),
                )?
            } else {
                Default::default()
            },
            area_loot: if version >= 35 {
                world_core::area_loot::Binding::decode(
                    &bytes[MOTION_SIZE - 8..LOOT_SIZE - 8],
                    u64::from_le_bytes(bytes[HAND_SIZE - 8..AREA_SIZE - 8].try_into().unwrap()),
                )?
            } else {
                Default::default()
            },
            area_motion: if version >= 34 {
                world_core::area_motion::Motion::decode_extended(
                    &bytes[OBJECTIVE_SIZE - 8..MOTION_SIZE - 8],
                    overflow.as_ref().map(|o| o.motion.as_slice()),
                )?
            } else {
                Default::default()
            },
            nation_mission: Default::default(),
            other_nations: Default::default(),
            windurst_experiment: Default::default(),
            windurst_charge: Default::default(),
            fire_witness: Default::default(),
            warp_book: Default::default(),
            wotg: Default::default(),
            abyssea: Default::default(),
            soa: Default::default(),
            titles: Default::default(),
            claimed: Default::default(),
            crafts: Default::default(),
            fishing: Default::default(),
            angling: Default::default(),
            meal: Default::default(),
            conquest: Default::default(),
            roe: Default::default(),
            mog_room: Default::default(),
            side: Default::default(),
            acp: Default::default(),
            post75_abilities: Default::default(),
            job_kit: Default::default(),
            item_uses: Default::default(),
            dynamis: Default::default(),
            amk: Default::default(),
            asa: Default::default(),
            rov: Default::default(),
            assault: Default::default(),
            nyzul: Default::default(),
            weapon_points: Default::default(),
            magic_skills: Default::default(),
            quest_log: Default::default(),
            trust: Default::default(),
            mog_house: Default::default(),
            paladin: Default::default(),
            paladin_rewards: Default::default(),
            dark_knight: Default::default(),
            dark_magic: Default::default(),
            dark_knight_rewards: Default::default(),
            ranger: Default::default(),
            ranger_rewards: Default::default(),
            samurai: Default::default(),
            samurai_rewards: Default::default(),
            pets: Default::default(),
            beastmaster: Default::default(),
            beastmaster_rewards: Default::default(),
            dragoon: Default::default(),
            dragoon_rewards: Default::default(),
            summoner: Default::default(),
            summoner_rewards: Default::default(),
            bard_rewards: Default::default(),
            ninja_shadows: Default::default(),
            ninja_runtime: Default::default(),
            blue_book: Default::default(),
            corsair_roll: Default::default(),
            dancer_state: Default::default(),
            key_items: Default::default(),
            zilart: Default::default(),
            battlefields: Default::default(),
            cop: Default::default(),
            cop_battlefields: Default::default(),
            aht: Default::default(),
            aht_battlefields: Default::default(),
            scholar_state: Default::default(),
            summoner_wards: Default::default(),
            puppetmaster: Default::default(),
            puppetmaster_rewards: Default::default(),
            puppetmaster_effects: Default::default(),
            puppetmaster_triggers: Default::default(),
            puppetmaster_feedback: Default::default(),
            puppetmaster_circuits: Default::default(),
            puppetmaster_damage: Default::default(),
            puppetmaster_toolkit: Default::default(),
            puppetmaster_trial: Default::default(),
            puppetmaster_witness: Default::default(),
            puppetmaster_instance: Default::default(),
            puppetmaster_trial_effects: Default::default(),
            puppetmaster_trial_runtime: Default::default(),
            puppetmaster_stringing: Default::default(),
            puppetmaster_auxiliary: Default::default(),
            puppetmaster_gear_effects: Default::default(),
            bard_knowledge: Default::default(),
            bard_runtime: Default::default(),
            bard_effects: Default::default(),
            bard_tempo: Default::default(),
            ambient: Default::default(),
            pet_effects: Default::default(),
            royal_mission: Default::default(),
            stars: Default::default(),
            qubia_challenge: Default::default(),
            horlais_challenge: Default::default(),
            castle_zvahl_challenge: Default::default(),
            steal: Default::default(),
            steal_claims: Default::default(),
            special: Default::default(),
            maat: Default::default(),
            item_use: Default::default(),
            medicine: Default::default(),
            kazham: Default::default(),
            rank_seven: Default::default(),
            marauder: Default::default(),
            secret_weapon: Default::default(),
            afflictions: Default::default(),
            field_magic: Default::default(),
            finale: Default::default(),
            fountain: Default::default(),
            lightbringer: Default::default(),
            quests: Default::default(),
            limit_break: Default::default(),
            battle_group: Default::default(),
            battle_magic: Default::default(),
            party_battle: Default::default(),
            area_objective: if version >= 32 {
                world_core::area_objective::Progress::decode(
                    &bytes[ENCOUNTER_SIZE - 8..OBJECTIVE_SIZE - 8],
                    u64::from_le_bytes(bytes[HAND_SIZE - 8..AREA_SIZE - 8].try_into().unwrap()),
                    world_core::progression::Progress::decode(&bytes[168..184])?.wins,
                    career,
                )?
            } else {
                Default::default()
            },
            area_combat: if version >= 31 {
                world_core::area_combat::Population::decode_extended(
                    &bytes[AREA_SIZE..ENCOUNTER_SIZE - 8],
                    overflow.as_ref().map(|o| o.combat.as_slice()),
                )?
            } else {
                Default::default()
            },
            area_identity: if version >= 30 {
                u64::from_le_bytes(bytes[HAND_SIZE - 8..AREA_SIZE - 8].try_into().unwrap())
            } else {
                0
            },
            zone: u64::from_le_bytes(bytes[12..20].try_into().unwrap()),
            position: [values[0], values[1], values[2]],
            motion: if version >= 25 {
                world_core::falling::Motion::decode(
                    &bytes[MAX_SIZE - 8..FALL_SIZE - 8],
                    glam::Vec3::new(values[0], values[1], values[2]),
                )?
            } else {
                Default::default()
            },
            heading: values[3],
            walked: values[4],
            yaw: values[5],
            pitch: values[6],
            distance: values[7],
            journey,
            clock,
            rival: if version < 11 {
                None
            } else {
                world_core::rival::Record::decode(&bytes[216..248])?
            },
            health: if version < 10 {
                world_core::health::Health {
                    rest_mode: world_core::health::RestMode::HpOnly,
                    hp: if version >= 6 {
                        world_core::practice::Round::decode_saved_for_cap(
                            &bytes[136..168],
                            caps.hp,
                        )?
                        .map_or(100, |r| r.player_hp)
                    } else {
                        100
                    },
                    resting: None,
                }
            } else {
                let health = world_core::health::Health::decode_for_cap(&bytes[208..216], caps.hp)?;
                if version < 16 && health.rest_mode != world_core::health::RestMode::HpOnly {
                    return Err("Legacy health contains future HP/MP recovery.".into());
                }
                health
            },
            brace: if version < 13 {
                world_core::brace::Brace::default()
            } else {
                world_core::brace::Brace::decode(&bytes[204..208])?
            },
            role: if version < 9 {
                world_core::roles::Role::default()
            } else {
                if version < 13 && bytes[204..208] != [0; 4] {
                    return Err("Invalid role reserved bytes.".into());
                }
                world_core::roles::Role::decode(u32::from_le_bytes(
                    bytes[200..204].try_into().unwrap(),
                ))?
            },
            magic: if version < 8 {
                world_core::magic::Magic::default()
            } else {
                if version < 14 {
                    world_core::magic::Magic::decode_legacy(&bytes[184..200])?
                } else {
                    world_core::magic::Magic::decode_with_area(
                        &bytes[184..200],
                        caps.mp,
                        if version >= 31 {
                            u32::from_le_bytes(
                                bytes[AREA_SIZE - 8..AREA_SIZE - 4].try_into().unwrap(),
                            )
                        } else {
                            0
                        },
                    )?
                }
            },
            loot: if version >= 24 {
                world_core::loot::Pool::decode(
                    &bytes[496..496 + world_core::loot::RECORD_SIZE],
                    world_core::progression::Progress::decode(&bytes[168..184])?.wins,
                )?
            } else {
                Default::default()
            },
            hand_study: if version >= 29 {
                world_core::hand_study::Study::decode(&bytes[POISON_SIZE - 8..HAND_SIZE - 8])?
            } else {
                Default::default()
            },
            dagger_study: if version >= 27 {
                world_core::dagger_study::Study::decode(&bytes[STAFF_SIZE - 8..DAGGER_SIZE - 8])?
            } else {
                Default::default()
            },
            poison: if version >= 27 {
                world_core::poison::Poison::decode_with_area(
                    &bytes[DAGGER_SIZE - 8..POISON_SIZE - 8],
                    version >= 31,
                )?
            } else {
                Default::default()
            },
            staff_study: if version >= 26 {
                world_core::staff_study::Study::decode(&bytes[FALL_SIZE - 8..STAFF_SIZE - 8])?
            } else {
                Default::default()
            },
            sword_study: if version >= 22 {
                world_core::sword_study::Study::decode(&bytes[480..496])?
            } else {
                Default::default()
            },
            projectile: Default::default(),
            ranged_weapon_skill: Default::default(),
            party_abilities: Default::default(),
            enmity: Default::default(),
            weapon_skills: Default::default(),
            weapon_skill_effects: Default::default(),
            tactical: if version >= 21 {
                world_core::tactical::Tactical::decode(&bytes[464..480])?
            } else {
                Default::default()
            },
            real_magic: if version >= 18 {
                {
                    let prefix = world_core::real_magic::State::decode_with_area(
                        &bytes[432..464],
                        version >= 31,
                    )?;
                    if version >= 61 {
                        world_core::real_magic::State::decode_extension(
                            prefix,
                            &bytes[EQUIPMENT_SIZE - 8..MAGIC75_SIZE - 8],
                        )?
                    } else {
                        prefix
                    }
                }
            } else {
                Default::default()
            },
            career,
            progression: if version < 7 {
                world_core::progression::Progress::default()
            } else {
                world_core::progression::Progress::decode(&bytes[168..184])?
            },
            practice: if version < 6 {
                None
            } else {
                world_core::practice::Round::decode_saved_with_definition(
                    &bytes[136..168],
                    caps.hp,
                    version >= 23,
                    version >= 28
                        && (career.hand_to_hand_enabled()
                            || world_core::campaign_timing::enabled(career)),
                    version >= 31,
                    if version >= 37 {
                        world_core::enemies::Reference::decode(
                            &bytes[COMMERCE_SIZE - 8..BATTLE_SIZE - 8],
                        )?
                    } else {
                        None
                    },
                )?
            },
            inventory: if version < 4 {
                world_core::inventory::Bag::legacy(journey)
            } else {
                use world_core::inventory::Item;
                let mut bag = world_core::inventory::Bag::decode(&bytes[64..128], journey)?;
                if version < 35 && bag.requires_material_format() {
                    return Err("Material items require save35.".into());
                }
                if version < 28 && bag.requires_hand_to_hand_format() {
                    return Err("Hand-to-hand item requires save28.".into());
                }
                if version < 20 && bag.requires_upgrade_format() {
                    return Err("Upgrade item requires save20.".into());
                }
                if version < 19 && bag.requires_equipment_format() {
                    return Err("Legacy save contains starter weapon items.".into());
                }
                if version < 18 && bag.requires_real_spell_format() {
                    return Err("Legacy save contains real scroll items.".into());
                }
                if version < 15 && bag.requires_career_format() {
                    return Err("Legacy save contains future scroll items.".into());
                }
                if version == 4 {
                    if bag.count(Item::TrainingBlade) != 0 {
                        return Err("Unknown legacy inventory item.".into());
                    }
                    if journey == world_core::journey::Journey::Complete
                        && bag.count(Item::TrailToken) == 0
                    {
                        assert!(bag.add(Item::TrainingBlade, 1));
                    }
                } else {
                    if bytes[132..136] != [0; 4] {
                        return Err("Invalid equipment reserved bytes.".into());
                    }
                    bag.weapon = match u32::from_le_bytes(bytes[128..132].try_into().unwrap()) {
                        0 => None,
                        id => {
                            let item = Item::decode(id)?;
                            if item != Item::TrainingBlade
                                && (version < 19
                                    || world_core::equipment::definition(item).is_none())
                            {
                                return Err("Unknown equipped weapon.".into());
                            }
                            Some(item)
                        }
                    };
                }
                if version >= 59 {
                    bag.restore_extension(&bytes[LIMIT_SIZE - 8..INVENTORY_SIZE - 8], journey)?;
                }
                if version >= 60 {
                    bag.loadout = world_core::loadout::Loadout::decode(
                        &bytes[INVENTORY_SIZE - 8..EQUIPMENT_SIZE - 8],
                    )?;
                }
                bag
            },
        });
        if version < 38
            && (snapshot.loot.rabbit_enabled() || snapshot.inventory.requires_rabbit_format())
        {
            return Err("Rabbit materials require save38.".into());
        }
        if version < 35 && snapshot.loot.materials_enabled() {
            return Err("Extended loot requires save35.".into());
        }
        if version >= 39 {
            snapshot.storage = world_core::storage::Storage::decode(
                &bytes[BATTLE_SIZE - 8..STORAGE_SIZE - 8],
                snapshot.career,
            )?;
        }
        if version >= 41 {
            let record = &bytes[PARTY_SIZE - 8..COMPANION_BATTLE_SIZE - 8];
            let active_healer = snapshot
                .career
                .party()
                .is_active(world_core::party::Member::SanDoriaHealer);
            if let Some(round) = &mut snapshot.practice {
                if version == 41 {
                    let (mp, recast) =
                        round.restore_legacy_companion_battle(record, active_healer)?;
                    let mut party = snapshot.career.party();
                    party.restore_healer_resources(mp, recast)?;
                    snapshot.career.restore_party(party)?;
                } else {
                    round.restore_companion_cast(record, active_healer)?;
                }
            } else if record != [0; world_core::practice::COMPANION_BATTLE_RECORD_SIZE] {
                return Err("Companion battle record has no saved encounter.".into());
            }
        }
        if version >= 43 {
            let mission = &bytes[COMPANION_BATTLE_SIZE - 8..MISSION_SIZE - 8];
            snapshot.nation_mission = if version >= 50 {
                let tail = &bytes[PARTY_COMBAT_SIZE - 8..CRYSTAL_SIZE - 8];
                if [
                    7u32.to_le_bytes(),
                    8u32.to_le_bytes(),
                    9u32.to_le_bytes(),
                    10u32.to_le_bytes(),
                    11u32.to_le_bytes(),
                ]
                .contains(&mission[8..12].try_into().unwrap())
                {
                    let mut extended = mission.to_vec();
                    extended.extend_from_slice(tail);
                    world_core::nation_mission::Progress::decode(&extended)?
                } else {
                    if tail.iter().any(|b| *b != 0) {
                        return Err("Unused Crystal Spring mission extension".into());
                    }
                    world_core::nation_mission::Progress::decode(mission)?
                }
            } else {
                world_core::nation_mission::Progress::decode(mission)?
            };
            if version < 49 && snapshot.journey_format() {
                return Err("Journey Abroad requires save49".into());
            }
            if version < 47 && snapshot.extended_mission_format() {
                return Err("Rank-two mission progress requires Save47".into());
            }
        } else if [
            world_core::inventory::Item::OrcishAxe,
            world_core::inventory::Item::OrcishMailScales,
        ]
        .into_iter()
        .any(|item| snapshot.inventory.count(item) + snapshot.storage.count(item) > 0)
        {
            return Err("Quest item requires nation mission save format".into());
        }
        if version >= 44 {
            snapshot.quests = world_core::quests::Progress::decode(
                &bytes[MISSION_SIZE - 8..QUEST_SIZE - 8],
                snapshot.career,
            )?;
        }
        if version >= 45 {
            snapshot.battle_group = if version >= 83 {
                let mut group = [0; world_core::battle_group::RECORD_SIZE];
                group[..world_core::battle_group::LEGACY_RECORD_SIZE]
                    .copy_from_slice(&bytes[QUEST_SIZE - 8..GROUP_SIZE - 8]);
                group[world_core::battle_group::LEGACY_RECORD_SIZE..]
                    .copy_from_slice(&bytes[LIGHTBRINGER_SIZE - 8..EXPANDED_GROUP_SIZE - 8]);
                world_core::battle_group::Group::decode(&group, snapshot.career)?
            } else {
                world_core::battle_group::Group::decode(
                    &bytes[QUEST_SIZE - 8..GROUP_SIZE - 8],
                    snapshot.career,
                )?
            };
        }
        if version < 46 && world_core::support_job::has_item(snapshot.inventory, snapshot.storage) {
            return Err("Support quest items require save46".into());
        }
        if version < 49 && snapshot.journey_format() {
            return Err("Journey Abroad requires save49".into());
        }
        if version < 47 && snapshot.extended_mission_format() {
            return Err("Rank-two progress or spare swords require Save47".into());
        }
        if version >= 48 {
            snapshot.party_battle = if version >= 63 {
                let end = MAGIC75_SIZE - 8 + world_core::party_magic::RECORD_SIZE;
                world_core::party_battle::State::decode_with_toolkit(
                    &bytes[GROUP_SIZE - 8..PARTY_COMBAT_SIZE - 8],
                    snapshot.career,
                    snapshot.practice,
                    &bytes[end..PARTY_MAGIC_SIZE - 8],
                    &bytes[PARTY_MAGIC_SIZE - 8..COMPANION_MAGIC_SIZE - 8],
                )?
            } else if version >= 62 {
                let end = MAGIC75_SIZE - 8 + world_core::party_magic::RECORD_SIZE;
                world_core::party_battle::State::decode_with_recovery(
                    &bytes[GROUP_SIZE - 8..PARTY_COMBAT_SIZE - 8],
                    snapshot.career,
                    snapshot.practice,
                    &bytes[end..PARTY_MAGIC_SIZE - 8],
                )?
            } else {
                world_core::party_battle::State::decode(
                    &bytes[GROUP_SIZE - 8..PARTY_COMBAT_SIZE - 8],
                    snapshot.career,
                    snapshot.practice,
                )?
            };
            if snapshot.party_battle.resources() != recorded_companions(bytes) {
                note_lowered();
            }
        }
        if version >= 56 {
            snapshot.battle_magic = world_core::battle_magic::State::decode(
                &bytes[CRYSTAL_SIZE - 8..ENEMY_MAGIC_SIZE - 8],
            )?;
        }
        if version >= 58 {
            snapshot.limit_break = world_core::limit_break::Progress::decode(
                &bytes[ENEMY_MAGIC_SIZE - 8..LIMIT_SIZE - 8],
                snapshot.career,
            )?;
        }
        if version < 58 && snapshot.limit_break_format() {
            return Err("Limit-break content requires save58".into());
        }
        if version < 57 && snapshot.shadow_format() {
            return Err("Shadow Lord requires save57".into());
        }
        if version < 55 && snapshot.reinforcement_format() {
            return Err("Reinforcements require save55".into());
        }
        if version < 54 && snapshot.feiyin_format() {
            return Err("Fei'Yin requires save54".into());
        }
        if version < 53 && snapshot.magicite_format() {
            return Err("Magicite requires save53".into());
        }
        if version < 52 && snapshot.appointment_format() {
            return Err("Appointment/key access requires save52".into());
        }
        if version < 51 && snapshot.midgame_format() {
            return Err("Midgame gear/materials require save51".into());
        }
        if version < 50 && snapshot.crystal_format() {
            return Err("Crystal Spring requires save50".into());
        }
        if version >= 62 {
            let end = MAGIC75_SIZE - 8 + world_core::party_magic::RECORD_SIZE;
            snapshot.real_magic = world_core::real_magic::State::decode_party(
                snapshot.real_magic,
                &bytes[MAGIC75_SIZE - 8..end],
            )?;
            snapshot
                .party_battle
                .restore_recovery(&bytes[end..PARTY_MAGIC_SIZE - 8])?;
        }
        if version >= 64 {
            snapshot.tactical.skills = world_core::melee_skills::State::decode(
                &bytes[COMPANION_MAGIC_SIZE - 8..MELEE_SIZE - 8],
                snapshot.career,
            )?;
        }
        if version >= 65 {
            let start = MELEE_SIZE - 8;
            let end = start + world_core::support_magic::BOOK_SIZE;
            snapshot.real_magic = world_core::real_magic::State::decode_support(
                snapshot.real_magic,
                &bytes[start..end],
            )?;
            if version >= 67 {
                let end = ABILITIES_SIZE - 8 + world_core::control_magic::BOOK_SIZE;
                snapshot.real_magic = world_core::real_magic::State::decode_control(
                    snapshot.real_magic,
                    &bytes[ABILITIES_SIZE - 8..end],
                )?;
                snapshot.battle_group.controls = world_core::control_magic::Field::decode(
                    &bytes[end..CONTROL_SIZE - 8],
                    snapshot.real_magic.control_enabled(),
                )?;
            }
            snapshot.real_magic.effects = world_core::support_magic::Effects::decode(
                &bytes[end..SUPPORT_SIZE - 8],
                snapshot.real_magic.support_enabled(),
            )?;
        }
        if version >= 66 {
            snapshot.tactical.abilities = world_core::job_abilities::State::decode(
                &bytes[SUPPORT_SIZE - 8..ABILITIES_SIZE - 8],
            )?;
        }
        if version >= 84 {
            snapshot
                .tactical
                .abilities
                .decode_extension(&bytes[EXPANDED_GROUP_SIZE - 8..ABILITY_EXTENSION_SIZE - 8])?;
        }
        if version >= 85 {
            snapshot
                .tactical
                .abilities
                .decode_healing(&bytes[ABILITY_EXTENSION_SIZE - 8..HEALING_ABILITIES_SIZE - 8])?;
        }
        if version >= 68 {
            snapshot.royal_mission = world_core::nation_mission::royal::Progress::decode(
                &bytes[CONTROL_SIZE - 8..ROYAL_SIZE - 8],
            )?;
        }
        if (69..127).contains(&version)
            && u32::from_le_bytes(bytes[ROYAL_SIZE..ROYAL_SIZE + 4].try_into().unwrap()) >= 8
        {
            return Err("Summoner trial revision requires save127; preserve save".into());
        }
        if (72..127).contains(&version)
            && u32::from_le_bytes(bytes[SPECIAL_SIZE..SPECIAL_SIZE + 4].try_into().unwrap()) >= 8
        {
            return Err("Summoner Maat revision requires save127; preserve save".into());
        }
        if version >= 69 {
            snapshot.stars = world_core::limit_break::stars::Progress::decode(
                &bytes[ROYAL_SIZE - 8..STARS_SIZE - 8],
            )?;
        }
        if version >= 70 {
            let end = STARS_SIZE - 8 + world_core::steal::BOOK_SIZE;
            snapshot.steal = world_core::steal::Book::decode(&bytes[STARS_SIZE - 8..end])?;
            snapshot.steal_claims = world_core::steal::Claims::decode_extended(
                &bytes[end..STEAL_SIZE - 8],
                overflow.as_ref().map(|o| o.claims.as_slice()),
            )?;
        }
        if version >= 71 {
            snapshot.special = world_core::special_abilities::State::decode(
                &bytes[STEAL_SIZE - 8..SPECIAL_SIZE - 8],
            )?;
        }
        if version >= 72 {
            snapshot.maat =
                world_core::maat::Duel::decode(&bytes[SPECIAL_SIZE - 8..MAAT_SIZE - 8])?;
        }
        if version >= 73 {
            snapshot.item_use =
                world_core::item_use::Book::decode(&bytes[MAAT_SIZE - 8..ITEM_USE_SIZE - 8])?;
        }
        if version >= 74 {
            let start = ITEM_USE_SIZE - 8;
            let middle = start + world_core::nation_mission::rank_seven::RECORD_SIZE;
            snapshot.rank_seven =
                world_core::nation_mission::rank_seven::Progress::decode(&bytes[start..middle])?;
            snapshot.marauder = world_core::nation_mission::rank_seven::combat::Marauder::decode(
                &bytes[middle..RANK7_SIZE - 8],
            )?;
        }

        if version >= 75 {
            snapshot.secret_weapon =
                world_core::nation_mission::rank_seven::secret::Secret::decode(
                    &bytes[RANK7_SIZE - 8..SECRET_SIZE - 8],
                )?;
            if snapshot.rank_seven.active()
                == Some(world_core::nation_mission::rank_seven::Mission::TheSecretWeapon)
                && snapshot.rank_seven.stage() == 3
                && !snapshot.secret_weapon.active()
            {
                return Err(
                    "Controller missing from save75 live battlefield; preserve save".into(),
                );
            }
        }
        if version >= 76 {
            snapshot.afflictions = world_core::friendly_afflictions::Field::decode(
                &bytes[SECRET_SIZE - 8..AFFLICTIONS_SIZE - 8],
            )?;
        }
        if version >= 86 {
            snapshot
                .afflictions
                .decode_extra(&bytes[HEALING_ABILITIES_SIZE - 8..DAMAGE_AFFLICTIONS_SIZE - 8])?;
        }
        if version >= 77 {
            let at = AFFLICTIONS_SIZE - 8;
            let mid = at + world_core::nation_mission::finale::RECORD_SIZE;
            snapshot.finale =
                world_core::nation_mission::finale::Progress::decode(&bytes[at..mid])?;
            snapshot.fountain = world_core::nation_mission::finale::fountain::Pair::decode(
                &bytes[mid..FINALE_SIZE - 8],
            )?;
        }
        if version >= 78 {
            snapshot.real_magic = world_core::real_magic::State::decode_additional(
                snapshot.real_magic,
                &bytes[FINALE_SIZE - 8
                    ..ADDITIONAL_SIZE - world_core::party_battle::ADDITIONAL_SIZE - 8],
            )?;
            {
                let portable_data = snapshot.data_mut();
                portable_data.party_battle.restore_additional(
                    &bytes[ADDITIONAL_SIZE - world_core::party_battle::ADDITIONAL_SIZE - 8
                        ..ADDITIONAL_SIZE - 8],
                    portable_data.career,
                    portable_data.practice,
                )
            }?;
        }
        if version >= 79 {
            snapshot.medicine = world_core::medicine::State::decode(
                &bytes[ADDITIONAL_SIZE - 8..MEDICINE_SIZE - 8],
            )?;
        }
        if version >= 80 {
            snapshot.kazham =
                world_core::kazham::Book::decode(&bytes[MEDICINE_SIZE - 8..KAZHAM_SIZE - 8])?;
        }
        if version >= 81 {
            let lightbringer_bytes = &bytes[KAZHAM_SIZE - 8..LIGHTBRINGER_SIZE - 8];
            match version {
                81 if &lightbringer_bytes[..4] != b"LBD1" => {
                    return Err("save81 requires the legacy LBD1 Lightbringer record".into());
                }
                82 if &lightbringer_bytes[..4] != b"LBD2" => {
                    return Err("save82 requires the LBD2 Lightbringer record".into());
                }
                _ => (),
            }
            snapshot.lightbringer =
                world_core::nation_mission::finale::lightbringer::combat::Dolls::decode(
                    lightbringer_bytes,
                )?;
        }
        if version >= 144 {
            snapshot.ambient = world_core::ambient_combat::Roster::decode(
                &bytes[BARD_TEMPO_SIZE - 8..AMBIENT_SIZE - 8],
                snapshot.career,
            )?;
        }
        if version >= 87 {
            snapshot.field_magic = world_core::field_magic::State::decode(
                &bytes[DAMAGE_AFFLICTIONS_SIZE - 8..FIELD_MAGIC_SIZE - 8],
                snapshot.zone,
                &snapshot.combat_rounds(),
                snapshot.real_magic.control_enabled() && snapshot.afflictions.enabled(),
            )?;
        }
        if version >= 88 {
            snapshot
                .medicine
                .restore_extra(&bytes[FIELD_MAGIC_SIZE - 8..REMEDY_SIZE - 8])?;
        }
        if version >= 89 {
            snapshot.party_battle.absorption = world_core::absorption::Field::decode(
                &bytes[REMEDY_SIZE - 8..ABSORPTION_SIZE - 8],
            )?;
        }
        if version >= 90 {
            {
                let portable_data = snapshot.data_mut();
                portable_data.party_battle.restore_enhancing(
                    &bytes[ABSORPTION_SIZE - 8..ENHANCING_SIZE - 8],
                    portable_data.career,
                    portable_data.practice,
                )
            }?;
        }
        if version >= 91 {
            snapshot.party_battle.attributes = world_core::attributes::Context::decode(
                &bytes[ENHANCING_SIZE - 8..ATTRIBUTES_SIZE - 8],
            )?;
        }
        if version >= 92 {
            snapshot.party_battle.physical = world_core::physical::Context::decode(
                &bytes[ATTRIBUTES_SIZE - 8..PHYSICAL_SIZE - 8],
            )?;
        }
        if version >= 93 {
            {
                let portable_data = snapshot.data_mut();
                portable_data.tactical.skills.restore_extension(
                    &bytes[PHYSICAL_SIZE - 8..COMBAT_SKILL_EXTENSION_SIZE - 8],
                    portable_data.career,
                )
            }?;
        }
        if version >= 94 {
            {
                let portable_data = snapshot.data_mut();
                portable_data.tactical.skills.restore_defense(
                    &bytes[COMBAT_SKILL_EXTENSION_SIZE - 8..DEFENSE_SIZE - 8],
                    portable_data.career,
                )
            }?;
        }
        if version >= 95 {
            {
                let portable_data = snapshot.data_mut();
                portable_data.tactical.skills.restore_ranged(
                    &bytes[DEFENSE_SIZE - 8..RANGED_SKILL_SIZE - 8],
                    portable_data.career,
                )
            }?;
            snapshot.projectile = world_core::ranged_combat::State::decode(
                &bytes[RANGED_SKILL_SIZE - 8..RANGED_SIZE - 8],
            )?;
        }
        if version >= 96 {
            snapshot.party_battle.race_attributes = world_core::race_attributes::Context::decode(
                &bytes[RANGED_SIZE - 8..RACE_ATTRIBUTES_SIZE - 8],
            )?;
        }
        if version >= 97 {
            snapshot.weapon_skills = world_core::weapon_skills::Context::decode(
                &bytes[RACE_ATTRIBUTES_SIZE - 8..WEAPON_SKILL_CONTEXT_SIZE - 8],
            )?;
            snapshot.weapon_skill_effects = world_core::weapon_skill_effects::Field::decode(
                &bytes[WEAPON_SKILL_CONTEXT_SIZE - 8..WEAPON_SKILLS_SIZE - 8],
            )?;
        }
        if version >= 104 {
            snapshot.skillchains = world_core::skillchains::State::decode(
                &bytes[WEAPON_UNLOCKS_SIZE - 8..SKILLCHAINS_SIZE - 8],
            )?;
            snapshot.merit_weapon_skill_book = world_core::merit_weapon_skills::Book::decode(
                &bytes[SKILLCHAINS_SIZE - 8..MERIT_WEAPON_SKILLS_SIZE - 9],
            )?;
            snapshot.merit_weapon_skills = world_core::merit_weapon_skills::Context::from_adopted(
                match bytes[MERIT_WEAPON_SKILLS_SIZE - 9] {
                    0 => false,
                    1 => true,
                    _ => {
                        return Err(
                            "Unknown merit weapon skill adoption byte; preserve save".into()
                        );
                    }
                },
            );
        }
        if version >= 105 {
            snapshot.qubia_challenge = world_core::qubia_challenge::Progress::decode(
                &bytes[JAB8_SIZE - 8..QUBIA_SIZE - 8],
            )?;
        }
        if version >= 106 {
            snapshot.horlais_challenge = world_core::horlais_challenge::Progress::decode(
                &bytes[QUBIA_SIZE - 8..HORLAIS_SIZE - 8],
            )?;
        }
        if version >= 107 {
            snapshot.castle_zvahl_challenge = world_core::castle_zvahl_challenge::Progress::decode(
                &bytes[HORLAIS_SIZE - 8..CASTLE_ZVAHL_SIZE - 8],
            )?;
        }
        if version >= 108 {
            snapshot.general_merits = world_core::merits::GeneralBook::decode(
                &bytes[CASTLE_ZVAHL_SIZE - 8..GENERAL_MERITS_SIZE - 8],
            )?;
        }
        if version >= 109 {
            snapshot.party_battle.restore_status_recovery(
                &bytes[GENERAL_MERITS_SIZE - 8..STATUS_RECOVERY_SIZE - 8],
            )?;
        }
        if version >= 110 {
            snapshot.general_merits = snapshot.general_merits.with_vitality_record(
                &bytes[STATUS_RECOVERY_SIZE - 8..GENERAL_VITALITY_SIZE - 8],
            )?;
        }
        if version >= 111 {
            snapshot
                .party_battle
                .restore_curse_cursna(&bytes[GENERAL_VITALITY_SIZE - 8..CURSE_CURSNA_SIZE - 8])?;
        }
        if version >= 112 {
            snapshot.general_merits = snapshot
                .general_merits
                .with_dexterity_record(&bytes[CURSE_CURSNA_SIZE - 8..GENERAL_DEXTERITY_SIZE - 8])?;
        }
        if version >= 113 {
            snapshot.general_merits = snapshot.general_merits.with_attribute_extension_record(
                &bytes[GENERAL_DEXTERITY_SIZE - 8..GENERAL_ATTRIBUTE_EXTENSION_SIZE - 8],
            )?;
        }
        if version >= 114 {
            snapshot.group1_merits = world_core::merits::Group1Book::decode(
                &bytes[GENERAL_ATTRIBUTE_EXTENSION_SIZE - 8..GROUP1_MERITS_SIZE - 8],
            )?;
        }
        if version >= 115 {
            snapshot
                .party_battle
                .restore_ai_recasts(&bytes[GROUP1_MERITS_SIZE - 8..COMPANION_AI_SIZE - 8])?;
        }
        if version >= 116 {
            snapshot
                .party_battle
                .restore_status_cleanse(&bytes[COMPANION_AI_SIZE - 8..STATUS_CLEANSE_SIZE - 8])?;
        }
        if version >= 124 {
            snapshot.pets =
                world_core::pets::Field::decode(&bytes[WAVE_D_SAM_SIZE - 8..PET_SIZE - 8])?;
        }
        if version >= 125 {
            snapshot.beastmaster = world_core::beastmaster::State::decode(
                &bytes[PET_SIZE - 8..BEASTMASTER_STATE_SIZE - 8],
            )?;
            snapshot.beastmaster_rewards = world_core::beastmaster_rewards::Book::decode(
                &bytes[BEASTMASTER_STATE_SIZE - 8..BEASTMASTER_REWARDS_SIZE - 8],
            )?;
            snapshot.pet_effects = world_core::pet_effects::Field::decode(
                &bytes[BEASTMASTER_REWARDS_SIZE - 8..BEASTMASTER_SIZE - 8],
            )?;
        }
        if version >= 143 {
            snapshot.bard_tempo =
                world_core::bard_tempo::Book::decode(&bytes[BARD_SIZE - 8..BARD_TEMPO_SIZE - 8])?;
        }
        if version >= 142 {
            snapshot.bard_knowledge = world_core::bard_knowledge::Book::decode(
                &bytes[PUPPETMASTER_GEAR_EFFECTS_SIZE - 8..BARD_KNOWLEDGE_SIZE - 8],
            )?;
            snapshot.bard_runtime = world_core::bard_runtime::Runtime::decode(
                &bytes[BARD_KNOWLEDGE_SIZE - 8..BARD_RUNTIME_SIZE - 8],
            )?;
            snapshot.bard_effects = world_core::bard_effects::Field::decode(
                &bytes[BARD_RUNTIME_SIZE - 8..BARD_SIZE - 8],
            )?;
        }
        if version >= 140 {
            snapshot.puppetmaster_gear_effects =
                world_core::puppetmaster_gear_effects::Field::decode(
                    &bytes[PUPPETMASTER_AUXILIARY_SIZE - 8..PUPPETMASTER_GEAR_EFFECTS_SIZE - 8],
                )?;
        }
        if version >= 139 {
            snapshot.puppetmaster_auxiliary = world_core::puppetmaster_auxiliary::Field::decode(
                &bytes[PUPPETMASTER_STRINGING_SIZE - 8..PUPPETMASTER_AUXILIARY_SIZE - 8],
            )?;
        }
        if version >= 138 {
            snapshot.puppetmaster_stringing = world_core::puppetmaster_stringing::Field::decode(
                &bytes[PUPPETMASTER_TRIAL_RUNTIME_SIZE - 8..PUPPETMASTER_STRINGING_SIZE - 8],
            )?;
        }
        if version >= 137 {
            snapshot.puppetmaster_trial_runtime =
                world_core::puppetmaster_trial_runtime::Field::decode(
                    &bytes[PUPPETMASTER_INSTANCE_SIZE - 8..PUPPETMASTER_TRIAL_RUNTIME_SIZE - 8],
                )?;
        }
        if version >= 136 {
            let at = PUPPETMASTER_TRIAL_SIZE - 8;
            let middle = at + world_core::puppetmaster_trial_instance::RECORD_SIZE;
            snapshot.puppetmaster_instance =
                world_core::puppetmaster_trial_instance::Field::decode(&bytes[at..middle])?;
            snapshot.puppetmaster_trial_effects =
                world_core::puppetmaster_trial_effects::Field::decode(
                    &bytes[middle..PUPPETMASTER_INSTANCE_SIZE - 8],
                )?;
        }
        if version >= 135 {
            let at = PUPPETMASTER_TOOLKIT_SIZE - 8;
            let middle = at + world_core::puppetmaster_trial::RECORD_SIZE;
            snapshot.puppetmaster_trial =
                world_core::puppetmaster_trial::Field::decode(&bytes[at..middle])?;
            snapshot.puppetmaster_witness = world_core::puppetmaster_trial_witness::Field::decode(
                &bytes[middle..PUPPETMASTER_TRIAL_SIZE - 8],
            )?;
        }
        if version >= 134 {
            snapshot.puppetmaster_toolkit = world_core::puppetmaster_toolkit::Field::decode(
                &bytes[PUPPETMASTER_DAMAGE_SIZE - 8..PUPPETMASTER_TOOLKIT_SIZE - 8],
            )?;
        }
        if version >= 133 {
            snapshot.puppetmaster_damage = world_core::puppetmaster_damage::Field::decode(
                &bytes[PUPPETMASTER_CIRCUITS_SIZE - 8..PUPPETMASTER_DAMAGE_SIZE - 8],
            )?;
        }
        if version >= 132 {
            snapshot.puppetmaster_circuits = world_core::puppetmaster_circuits::Field::decode(
                &bytes[PUPPETMASTER_FEEDBACK_SIZE - 8..PUPPETMASTER_CIRCUITS_SIZE - 8],
            )?;
        }
        if version >= 131 {
            snapshot.puppetmaster_feedback = world_core::puppetmaster_feedback::Field::decode(
                &bytes[PUPPETMASTER_TRIGGERS_SIZE - 8..PUPPETMASTER_FEEDBACK_SIZE - 8],
            )?;
        }
        if version >= 130 {
            snapshot.puppetmaster_triggers = world_core::puppetmaster_triggers::Field::decode(
                &bytes[PUPPETMASTER_EFFECTS_SIZE - 8..PUPPETMASTER_TRIGGERS_SIZE - 8],
            )?;
        }
        if version >= 129 {
            snapshot.puppetmaster_effects = world_core::puppetmaster_effects::Field::decode(
                &bytes[PUPPETMASTER_SIZE - 8..PUPPETMASTER_EFFECTS_SIZE - 8],
            )?;
        }
        if version >= 128 {
            snapshot.puppetmaster = world_core::puppetmaster::State::decode(
                &bytes[SUMMONER_SIZE - 8..PUPPETMASTER_STATE_SIZE - 8],
            )?;
            snapshot.puppetmaster_rewards = world_core::puppetmaster_rewards::Book::decode(
                &bytes[PUPPETMASTER_STATE_SIZE - 8..PUPPETMASTER_SIZE - 8],
            )?;
        }
        if version >= 127 {
            snapshot.summoner = world_core::summoner::State::decode(
                &bytes[DRAGOON_SIZE - 8..SUMMONER_STATE_SIZE - 8],
            )?;
            snapshot.summoner_rewards = world_core::summoner_rewards::Book::decode(
                &bytes[SUMMONER_STATE_SIZE - 8..SUMMONER_REWARDS_SIZE - 8],
            )?;
            snapshot.summoner_wards = world_core::summoner_wards::Field::decode(
                &bytes[SUMMONER_REWARDS_SIZE - 8..SUMMONER_SIZE - 8],
            )?;
        }
        if version >= 126 {
            snapshot.dragoon = world_core::dragoon::State::decode(
                &bytes[BEASTMASTER_SIZE - 8..DRAGOON_STATE_SIZE - 8],
            )?;
            snapshot.dragoon_rewards = world_core::dragoon_rewards::Book::decode(
                &bytes[DRAGOON_STATE_SIZE - 8..DRAGOON_SIZE - 8],
            )?;
        }
        if version >= 123 {
            snapshot.samurai =
                world_core::samurai::State::decode(&bytes[WAVE_D_RNG_SIZE - 8..SAMURAI_SIZE - 8])?;
            snapshot.samurai_rewards = world_core::samurai_rewards::Book::decode(
                &bytes[SAMURAI_SIZE - 8..WAVE_D_SAM_SIZE - 8],
            )?;
        }
        if version >= 122 {
            snapshot.ranger =
                world_core::ranger::State::decode(&bytes[WAVE_D_DRK_SIZE - 8..RANGER_SIZE - 8])?;
            snapshot.ranger_rewards = world_core::ranger_rewards::Book::decode(
                &bytes[RANGER_SIZE - 8..WAVE_D_RNG_SIZE - 8],
            )?;
        }
        if version >= 121 {
            snapshot.dark_knight = world_core::dark_knight::State::decode(
                &bytes[WAVE_B_SIZE - 8..DARK_KNIGHT_SIZE - 8],
            )?;
            snapshot.dark_magic = world_core::dark_magic::State::decode(
                &bytes[DARK_KNIGHT_SIZE - 8..DARK_MAGIC_SIZE - 8],
            )?;
            snapshot.dark_knight_rewards = world_core::dark_knight_rewards::Book::decode(
                &bytes[DARK_MAGIC_SIZE - 8..WAVE_D_DRK_SIZE - 8],
            )?;
        }
        if version >= 120 {
            snapshot.ranged_weapon_skill = world_core::ranged_weapon_skills::Channel::decode(
                &bytes[WAVE_A_SIZE - 8..RANGED_WS_SIZE - 8],
            )?;
            {
                let portable_data = snapshot.data_mut();
                portable_data.tactical.skills.restore_blades(
                    &bytes[RANGED_WS_SIZE - 8..WAVE_B_SIZE - 8],
                    portable_data.career,
                )
            }?;
        }
        if version >= 119 {
            snapshot.paladin =
                world_core::paladin::State::decode(&bytes[SUPPORT_JOB_SIZE - 8..PALADIN_SIZE - 8])?;
            snapshot.paladin_rewards = world_core::paladin_rewards::Book::decode(
                &bytes[PALADIN_SIZE - 8..WAVE_A_SIZE - 8],
            )?;
        }
        if version >= 118 {
            snapshot.other_nations = world_core::other_nations::State::decode(
                &bytes[ROSTER_XP_SIZE - 8..OTHER_NATIONS_SIZE - 8],
            )?;
        }
        if version >= 103 {
            snapshot.support_abilities = world_core::support_abilities::Context::decode(
                &bytes[THF_SIZE - 8..SUPPORT_ABILITIES_SIZE - 8],
            )?;
            snapshot.mnk_toolkit = world_core::mnk_toolkit::Context::decode(
                &bytes[SUPPORT_ABILITIES_SIZE - 8..MNK_TOOLKIT_SIZE - 8],
            )?;
            snapshot.merits =
                world_core::merits::Book::decode(&bytes[MNK_TOOLKIT_SIZE - 8..MERITS_SIZE - 8])?;
            if version < 119 && snapshot.merits.lifetime_format() {
                return Err("Lifetime merit accounting requires save119; preserve save".into());
            }
            snapshot.artifacts = world_core::artifact_chains::Book::decode(
                &bytes[MERITS_SIZE - 8..ARTIFACTS_SIZE - 8],
            )?;
            snapshot.weapon_skill_unlocks = world_core::weapon_skill_unlocks::Book::decode(
                &bytes[ARTIFACTS_SIZE - 8..WEAPON_UNLOCKS_SIZE - 8],
            )?;
        }
        if version >= 102 {
            snapshot.thf = world_core::thf_toolkit::Context::decode(
                &bytes[TRAITS_EXTRA_SIZE - 8..THF_SIZE - 8],
            )?;
        }
        if version >= 101 {
            snapshot.party_battle.traits_extra = world_core::job_traits_extra::Context::decode(
                &bytes[TRAITS_SIZE - 8..TRAITS_EXTRA_SIZE - 8],
            )?;
        }
        if version >= 100 {
            snapshot.party_battle.traits = world_core::job_traits::Context::decode(
                &bytes[MOMENTUM_SIZE - 8..TRAITS_SIZE - 8],
            )?;
        }
        if version >= 99 {
            snapshot
                .tactical
                .abilities
                .decode_momentum(&bytes[ENMITY_SIZE - 8..MOMENTUM_SIZE - 8])?;
        }
        if version >= 98 {
            snapshot.party_abilities = world_core::party_abilities::Book::decode(
                &bytes[WEAPON_SKILLS_SIZE - 8..PARTY_ABILITIES_SIZE - 8],
            )?;
            snapshot.enmity = world_core::enmity::Field::decode(
                &bytes[PARTY_ABILITIES_SIZE - 8..ENMITY_SIZE - 8],
            )?;
        }
        world_core::native_recipient_packets::validate_saved_grammar(snapshot.pets, version)?;
        if version < 125 && snapshot.beastmaster_format() {
            return Err("Beastmaster state requires save125; preserve save".into());
        }
        if version < 140 && snapshot.puppetmaster_gear_effects_format() {
            return Err("PUP gear effects require save140".into());
        }
        if version < 139 && snapshot.puppetmaster_auxiliary_format() {
            return Err("PUP auxiliary policy/recovery requires save139".into());
        }
        if version < 138 && snapshot.puppetmaster_stringing_format() {
            return Err("Independent Stringing receipt requires save138".into());
        }
        if version < 137 && snapshot.puppetmaster_trial_runtime_format() {
            return Err("PUP actual runtime requires save137".into());
        }
        if version < 136 && snapshot.puppetmaster_instance_format() {
            return Err("Puppetmaster instance requires save136".into());
        }
        if version < 135 && snapshot.puppetmaster_trial_format() {
            return Err("Puppetmaster proof source requires save135".into());
        }
        if version < 134 && snapshot.puppetmaster_toolkit_format() {
            return Err("Puppetmaster toolkit requires save134".into());
        }
        if version < 133 && snapshot.puppetmaster_damage_format() {
            return Err("Puppetmaster damage requires save133".into());
        }
        if version < 132 && snapshot.puppetmaster_circuits_format() {
            return Err("Puppetmaster circuits require save132".into());
        }
        if version < 131 && snapshot.puppetmaster_feedback_format() {
            return Err("Puppetmaster feedback requires save131".into());
        }
        if version < 130 && snapshot.puppetmaster_triggers_format() {
            return Err("Triggered Puppetmaster mechanics require save130".into());
        }
        if version < 129 && snapshot.puppetmaster_effects_format() {
            return Err("Adopted Puppetmaster mechanics require save129; preserve save".into());
        }
        if version < 128 && snapshot.puppetmaster_format() {
            return Err("Puppetmaster state requires save128; preserve save".into());
        }
        if version < 127 && snapshot.summoner_format() {
            return Err("Summoner and Ward state require save127; preserve save".into());
        }
        if version < 126 && snapshot.dragoon_format() {
            return Err("Dragoon and extended pet state require save126; preserve save".into());
        }
        if version < 124 && snapshot.pet_format() {
            return Err("Pet state requires save124; preserve save".into());
        }
        if version < 123 && snapshot.wave_d_sam_format() {
            return Err("Samurai state requires save123; preserve save".into());
        }
        if version < 122 && snapshot.wave_d_rng_format() {
            return Err("Ranger state requires save122; preserve save".into());
        }
        if version < 121 && snapshot.wave_d_drk_format() {
            return Err("Dark Knight state requires save121; preserve save".into());
        }
        if version < 120 && snapshot.wave_b_format() {
            return Err("Wave B state requires save120; preserve save".into());
        }
        if let Some(ledger) = ledger {
            snapshot.merits.retail = ledger;
            world_core::retail_merit_books::project(world_core::retail_books!(snapshot.data_mut()));
        }
        if version >= 18 {
            snapshot.lower_to_record();
        }
        snapshot.validate()?;
        Ok(snapshot)
    }
}

#[derive(Clone)]
pub struct SaveStore {
    pub zone: u64,
    pub path: PathBuf,
}

impl SaveStore {
    pub fn new(root: &Path, zone: u64) -> Self {
        Self {
            zone,
            path: root.join(format!("exploration-{zone:016x}.save")),
        }
    }

    pub fn default_root() -> PathBuf {
        if let Some(root) = std::env::var_os("FFXI_SAVE_DIR") {
            return PathBuf::from(root);
        }
        if let Some(root) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(root).join("ffxi-new-engine/saves");
        }
        if let Some(root) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(root).join("ffxi-new-engine/saves");
        }
        if let Some(root) = std::env::var_os("HOME") {
            return PathBuf::from(root).join(".local/share/ffxi-new-engine/saves");
        }
        PathBuf::from("user-data/saves")
    }

    pub fn write(&self, snapshot: Snapshot) -> Result<(), String> {
        self.write_bundle(&crate::presentation::SavedBundle {
            gameplay: snapshot,
            presentation: None,
        })
    }

    pub fn write_bundle(&self, bundle: &crate::presentation::SavedBundle) -> Result<(), String> {
        if bundle.gameplay.zone != self.zone {
            return Err("save belongs to a different zone".into());
        }
        let bytes = bundle.encode()?;
        // re831: running call recasts beside the save, never in it.
        crate::trust_recasts::write(&self.path, &bytes, [&bundle.gameplay].into_iter());
        crate::quest_answers::write(&self.path, &bytes, [&bundle.gameplay].into_iter());
        crate::mission_progress::write(&self.path, &bytes, [&bundle.gameplay].into_iter());
        self.replace_with(|file| file.write_all(&bytes))
    }

    /// Atomic own-data replacement shared by pose saves and the local profile.
    pub(crate) fn replace_with(
        &self,
        write: impl FnOnce(&mut File) -> std::io::Result<()>,
    ) -> Result<(), String> {
        let parent = self.path.parent().ok_or("save has no parent directory")?;
        fs::create_dir_all(parent).map_err(|e| format!("create save directory: {e}"))?;
        let mut temporary = None;
        for _ in 0..16 {
            let id = TEMP_ID.fetch_add(1, Ordering::Relaxed);
            let path = self
                .path
                .with_extension(format!("tmp-{}-{id}", std::process::id()));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => {
                    temporary = Some((path, file));
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("create temporary save: {e}")),
            }
        }
        let (path, mut file) = temporary.ok_or("could not create temporary save")?;
        let result = (|| {
            write(&mut file)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&path, &self.path)
        })();
        if let Err(error) = result {
            let _ = fs::remove_file(&path);
            return Err(format!("write save: {error}"));
        }
        // Rename is the commit point. A directory-sync failure cannot promise
        // the old canonical file survived; callers must treat outcome as uncertain.
        #[cfg(unix)]
        File::open(parent).and_then(|directory| directory.sync_all()).map_err(|error|
            format!("save replaced, but directory sync failed; durability/outcome uncertain: {error}"))?;
        Ok(())
    }

    pub fn read(&self) -> Result<Snapshot, String> {
        Ok(self.read_bundle()?.gameplay)
    }
    pub fn read_bundle(&self) -> Result<crate::presentation::SavedBundle, String> {
        let file = File::open(&self.path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "no saved position for this zone".into()
            } else {
                format!("read save: {e}")
            }
        })?;
        let mut bytes = Vec::with_capacity(AMBIENT_SIZE + 1);
        file.take(crate::presentation::wrapper_max(MIXED_SAVE_MAX) as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("read save: {e}"))?;
        let mut bundle = crate::presentation::SavedBundle::decode(&bytes)?;
        if bundle.gameplay.zone != self.zone {
            return Err("save belongs to a different zone".into());
        }
        crate::trust_recasts::apply(&self.path, &bytes, [&mut bundle.gameplay].into_iter());
        crate::quest_answers::apply(&self.path, &bytes, [&mut bundle.gameplay].into_iter());
        crate::mission_progress::apply(&self.path, &bytes, [&mut bundle.gameplay].into_iter());
        Ok(bundle)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    /// A consistent advanced fixture constructed from the existing paid solo
    /// sample, then exited and changed through the ordinary career operations.
    pub(crate) fn wave_a_sample() -> Snapshot {
        use world_core::{
            jobs::{ChangeContext, Job},
            limit_break::stars::Reason,
        };
        let mut s = super::ordinary_ability_tests::solo_sample();
        assert!(s.stars.fail(Reason::Withdraw));
        assert!({
            let portable_data = s.data_mut();
            portable_data.stars.leave(&mut portable_data.career)
        }
        .unwrap());
        s.practice = None;
        let rules = world_core::job_content::rules_for(s.career).unwrap();
        assert!(s
            .career
            .change_main(
                Job::Paladin,
                ChangeContext {
                    alive: true,
                    at_job_change_location: true,
                    ..Default::default()
                },
                rules
            )
            .unwrap());
        s.career
            .award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(61)
                    .unwrap(),
                rules,
            )
            .unwrap();
        let caps = world_core::resources::caps(s.career);
        s.health.hp = caps.hp;
        s.magic.mana = caps.mp;
        s.other_nations
            .adopt(world_core::other_nations::Nation::Bastok)
            .unwrap();
        s.validate().unwrap();
        s
    }

    pub(crate) fn wave_a_extended_support_sample() -> Snapshot {
        use world_core::{
            inventory::Item,
            jobs::{ChangeContext, Job},
            paladin::{Ability, UseContext},
        };
        let mut s = wave_a_sample();
        assert!({
            let portable_data = s.data_mut();
            portable_data.paladin.learn_reprisal(portable_data.career)
        });
        assert!(s.career.accept_elder_memories().unwrap());
        for item in world_core::support_job::ITEMS {
            assert!(s.inventory.add(item, 1));
            assert_eq!(
                {
                    let portable_data = s.data_mut();
                    portable_data
                        .career
                        .trade_elder_memories(&mut portable_data.inventory)
                },
                Some(item)
            );
        }
        assert!(s.career.observe_support_zone());
        let rules = world_core::job_content::rules_for(s.career).unwrap();
        let context = ChangeContext {
            alive: true,
            at_job_change_location: true,
            ..Default::default()
        };
        assert!(s.career.change_main(Job::Warrior, context, rules).unwrap());
        s.career
            .award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(70)
                    .unwrap(),
                rules,
            )
            .unwrap();
        assert!(s
            .career
            .select_support(Some(Job::Paladin), context)
            .unwrap());
        assert!({
            let portable_data = s.data_mut();
            portable_data.paladin.begin(
                portable_data.career,
                Ability::Sentinel,
                UseContext {
                    ready: true,
                    ..Default::default()
                },
                Default::default(),
            )
        }
        .is_some());
        let mut rewards = s.paladin_rewards.encode();
        rewards[16] = 1;
        s.paladin_rewards = world_core::paladin_rewards::Book::decode(&rewards).unwrap();
        assert!(s.inventory.add(Item::decode(40_042).unwrap(), 1));
        let caps = world_core::resources::caps(s.career);
        s.health.hp = caps.hp;
        s.magic.mana = caps.mp;
        s.validate().unwrap();
        s
    }
    pub(crate) fn support_sample() -> Snapshot {
        job_magic_sample(world_core::jobs::Job::RedMage)
    }
    pub(crate) fn healing_sample() -> Snapshot {
        use world_core::spellbook::{Scroll, Spell};
        let mut s = job_magic_sample(world_core::jobs::Job::WhiteMage);
        {
            let portable_data = s.data_mut();
            portable_data.real_magic.adopt_support(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data
                .tactical
                .abilities
                .adopt(portable_data.career, true)
        }
        .unwrap();
        if s.real_magic.can_learn(s.career, Spell::Cure) {
            s.inventory.add(Scroll::Cure.item(), 1);
            {
                let portable_data = s.data_mut();
                portable_data.real_magic.learn_scroll(
                    &mut portable_data.career,
                    &mut portable_data.inventory,
                    Scroll::Cure,
                    portable_data.journey,
                )
            }
            .unwrap();
        }
        s
    }
    pub(crate) fn damage_affliction_sample() -> Snapshot {
        let mut s = healing_sample();
        {
            let portable_data = s.data_mut();
            portable_data
                .real_magic
                .adopt_control(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data.afflictions.adopt(portable_data.career, true)
        }
        .unwrap();
        s.tactical
            .abilities
            .begin(0, world_core::job_abilities::Ability::DivineSeal, true);
        s.validate().unwrap();
        s
    }
    pub(crate) fn companion_healing_sample() -> Snapshot {
        use world_core::{job_abilities::Ability, party::Member, party_battle::State};
        let mut s = healing_sample();
        let m = Member::SanDoriaHealer;
        s.career.recruit_companion(m).unwrap();
        s.career.invite_companion(m).unwrap();
        s.party_battle = State::adopt(s.career).unwrap();
        s.party_battle.adopt_tiered_magic().unwrap();
        let mut b = s.party_battle.encode_prefix();
        b[24..32].copy_from_slice(&s.zone.to_le_bytes());
        b[32 + (m as usize - 1) * 52 + 22] = 1;
        s.party_battle = State::decode_with_toolkit(
            &b,
            s.career,
            None,
            &s.party_battle.encode_recovery(),
            &s.party_battle.encode_toolkit(),
        )
        .unwrap();
        s.health.hp = world_core::resources::caps(s.career).hp / 10;
        s.tactical.abilities.begin(0, Ability::DivineSeal, true);
        s.validate().unwrap();
        s
    }
    pub(crate) fn damage_recovery_authority(s: Snapshot) -> world_core::authority::Authority {
        use world_core::{
            area::{Binding, Definition},
            authority::Authority,
            collision::CollisionWorld,
        };
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: 42,
                    area_ordinal: 100,
                    entity_slot: 6820,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                glam::Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut a = Authority::new_area(
            CollisionWorld::new([
                [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
                [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
            ]),
            glam::Vec2::ZERO,
            42,
            area.clone(),
        )
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_additional_content(true)
        .unwrap();
        if s.party_battle.attributes.enabled() {
            a = a.with_attribute_content(true).unwrap();
        }
        if s.party_battle.physical.enabled() {
            a = a.with_physical_content(true).unwrap();
        }
        if world_core::progression_gear::owned(s.inventory, s.storage) {
            a = a.with_progression_gear_content(true).unwrap();
        }
        if s.tactical.skills.extension_enabled() {
            if !world_core::progression_gear::owned(s.inventory, s.storage) {
                a = a.with_progression_gear_content(true).unwrap();
            }
            a = a.with_combat_family_content(true).unwrap();
        }
        if s.tactical.skills.defense_enabled() {
            a = a.with_defense_content(true).unwrap();
        }
        if s.tactical.skills.ranged_enabled() {
            a = a.with_ranged_content(true).unwrap();
        }
        if s.party_battle.race_attributes.enabled() {
            a = a.with_race_attribute_content(true).unwrap();
        }
        if s.party_abilities.enabled() {
            a = a.with_party_ability_content(true).unwrap();
        }
        if s.weapon_skills.enabled() {
            a = a.with_weapon_skill_content(true).unwrap();
        }
        if s.party_battle.absorption.enabled() || s.party_battle.enhancing.enabled() {
            a = a.with_absorption_content(true).unwrap();
        }
        if s.medicine.enabled() {
            a = a.with_medicine_content(true).unwrap();
        }
        if s.medicine.extra_enabled() {
            a = a.with_remedy_content(true).unwrap();
        }
        let mut cp = crate::checkpoint(&(s.clone()));
        cp.area_identity = area.identity();
        cp.area_combat = world_core::area_combat::Population::new(&area);
        cp.area_motion =
            world_core::area_motion::Motion::from_population(&area, &cp.area_combat, None);
        a.restore(cp.clone()).unwrap();
        a
    }
    pub(crate) fn damage_recovery_samples() -> (Snapshot, Snapshot) {
        use world_core::{friendly_afflictions::Effect, spellbook::Scroll};
        let mut s = companion_healing_sample();
        {
            let portable_data = s.data_mut();
            portable_data
                .real_magic
                .adopt_control(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data
                .real_magic
                .adopt_additional(portable_data.career, true)
        }
        .unwrap();
        s.party_battle.adopt_additional().unwrap();
        {
            let portable_data = s.data_mut();
            portable_data.afflictions.adopt(portable_data.career, true)
        }
        .unwrap();
        for scroll in [Scroll::Poisona, Scroll::Blindna] {
            s.inventory.add(scroll.item(), 1);
            {
                let portable_data = s.data_mut();
                portable_data.real_magic.learn_scroll(
                    &mut portable_data.career,
                    &mut portable_data.inventory,
                    scroll,
                    portable_data.journey,
                )
            }
            .unwrap();
        }
        s.health.hp = world_core::resources::caps(s.career).hp;
        s.afflictions.apply(0, Effect::Poison, 900);
        s.afflictions.apply(0, Effect::Blind, 900);
        let mut a = damage_recovery_authority(s.clone());
        let before =
            crate::snapshot_checkpoint(&(a.checkpoint()), 42, crate::saved_camera(&(s.clone())));
        a.advance(1. / 60.).unwrap();
        let paid =
            crate::snapshot_checkpoint(&(a.checkpoint()), 42, crate::saved_camera(&(s.clone())));
        assert_eq!(paid.party_battle.recovery_revision(), 2);
        (before.clone(), paid.clone())
    }
    pub(crate) fn field_magic_authority(s: Snapshot) -> world_core::authority::Authority {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            authority::Authority,
            collision::CollisionWorld,
        };
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: 42,
                    area_ordinal: 120,
                    entity_slot: 6840,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: world_core::field_magic::ACTORS[0],
                    source_row: 29,
                    name: "Yagudo Theologist".into(),
                    home: glam::Vec3::new(0., 0., 2.),
                    radius: 0.3,
                    height: 1.,
                    role: Role::Hostile,
                }],
                glam::Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut a = Authority::new_area(
            CollisionWorld::new([
                [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
                [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
            ]),
            glam::Vec2::ZERO,
            42,
            area.clone(),
        )
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_additional_content(true)
        .unwrap()
        .with_field_magic_content(true)
        .unwrap();
        if s.party_battle.attributes.enabled() {
            a = a.with_attribute_content(true).unwrap();
        }
        if s.party_battle.physical.enabled() {
            a = a.with_physical_content(true).unwrap();
        }
        if s.tactical.skills.extension_enabled() {
            a = a
                .with_progression_gear_content(true)
                .unwrap()
                .with_combat_family_content(true)
                .unwrap();
        }
        if s.tactical.skills.defense_enabled() {
            a = a.with_defense_content(true).unwrap();
        }
        if s.tactical.skills.ranged_enabled() {
            a = a.with_ranged_content(true).unwrap();
        }
        if s.party_battle.race_attributes.enabled() {
            a = a.with_race_attribute_content(true).unwrap();
        }
        if s.party_abilities.enabled() {
            a = a.with_party_ability_content(true).unwrap();
        }
        if s.weapon_skills.enabled() {
            a = a.with_weapon_skill_content(true).unwrap();
        }
        if s.party_battle.absorption.enabled() || s.party_battle.enhancing.enabled() {
            a = a.with_absorption_content(true).unwrap();
        }
        if s.medicine.enabled() {
            a = a.with_medicine_content(true).unwrap();
        }
        if s.medicine.extra_enabled() {
            a = a.with_remedy_content(true).unwrap();
        }
        let mut cp = crate::checkpoint(&(s.clone()));
        if cp.area_identity != area.identity() {
            cp.area_identity = area.identity();
            cp.area_combat = world_core::area_combat::Population::new(&area);
            cp.area_motion = world_core::area_motion::Motion::from_population(
                &area,
                &cp.area_combat,
                cp.practice,
            );
        }
        a.restore(cp.clone()).unwrap();
        a
    }
    pub(crate) fn field_magic_samples() -> (Snapshot, Snapshot) {
        use world_core::authority::{Command, Request};
        let mut s = damage_affliction_sample();
        s.career
            .adopt_encounters(world_core::jobs::ChangeContext {
                at_job_change_location: true,
                alive: true,
                ..Default::default()
            })
            .unwrap();
        s.health.hp = world_core::resources::caps(s.career).hp;
        // Isolate NFC adoption from the independently tested first FEX adoption.
        s.afflictions
            .apply(0, world_core::friendly_afflictions::Effect::Poison, 1);
        s.afflictions
            .remove(0, world_core::friendly_afflictions::Effect::Poison);
        let mut a = field_magic_authority(s.clone());
        let old =
            crate::snapshot_checkpoint(&(a.checkpoint()), 42, crate::saved_camera(&(s.clone())));
        for command in [
            Command::SelectTarget(Some(world_core::field_magic::ACTORS[0])),
            Command::Engage,
            Command::SetAutoAttack(false),
        ] {
            assert!(a
                .receive(
                    &Request {
                        sequence: a.next_sequence(),
                        command
                    }
                    .encode()
                    .unwrap()
                )
                .unwrap());
        }
        for _ in 0..211 {
            a.advance(1. / 60.).unwrap();
        }
        let paid =
            crate::snapshot_checkpoint(&(a.checkpoint()), 42, crate::saved_camera(&(s.clone())));
        assert_eq!(
            paid.field_magic.casting(world_core::field_magic::ACTORS[0]),
            Some((world_core::spellbook::Spell::Poison, 31, 0))
        );
        (old.clone(), paid.clone())
    }
    pub(crate) fn ranged_projectile_samples() -> (Snapshot, Snapshot) {
        use world_core::{
            authority::{Command, Request},
            inventory::Item,
            loadout::Slot,
        };
        let (_, adopted) = ranged_samples();
        let mut authority = damage_recovery_authority(adopted.clone());
        for _ in 37..420 {
            authority.advance(1. / 60.).unwrap();
        }
        let mut ready = crate::snapshot_checkpoint(
            &(authority.checkpoint()),
            42,
            crate::saved_camera(&(adopted)),
        );
        // The cast that ended meanwhile trained a skill, kept elsewhere
        // (`crate::magic_skills`).
        ready.data_mut().magic_skills = Default::default();
        ready
            .party_battle
            .set_order(world_core::party_battle::Order::Hold);
        assert!(ready.inventory.add(Item::Pebble, 1));
        assert!({
            let portable_data = ready.data_mut();
            portable_data
                .inventory
                .equip_slot(Slot::Ammo, Some(Item::Pebble), portable_data.career)
        });
        let mut authority = field_magic_authority(ready.clone());
        for command in [
            Command::SelectTarget(Some(world_core::field_magic::ACTORS[0])),
            Command::Engage,
            Command::SetAutoAttack(false),
        ] {
            assert!(authority
                .receive(
                    &Request {
                        sequence: authority.next_sequence(),
                        command
                    }
                    .encode()
                    .unwrap()
                )
                .unwrap());
        }
        let before = crate::snapshot_checkpoint(
            &(authority.checkpoint()),
            42,
            crate::saved_camera(&(adopted)),
        );
        assert!(authority
            .receive(
                &Request {
                    sequence: authority.next_sequence(),
                    command: Command::FireRanged
                }
                .encode()
                .unwrap()
            )
            .unwrap());
        let paid = crate::snapshot_checkpoint(
            &(authority.checkpoint()),
            42,
            crate::saved_camera(&(adopted)),
        );
        assert_eq!(paid.inventory.count(Item::Pebble), 0);
        assert_eq!(paid.inventory.equipped(Slot::Ammo), None);
        assert!(paid.projectile.aiming());
        assert_eq!(
            paid.projectile.pending().unwrap().target,
            world_core::field_magic::ACTORS[0]
        );
        (before.clone(), paid.clone())
    }
    // Build cumulative fixture states in place. Nesting every public before/
    // after tuple helper kept two large snapshots alive at each historical
    // extension, exhausting the ordinary test stack before any live command.
    // The public helpers still expose both states and the same checks; only
    // the discarded intermediate tuples are avoided by this sequential path.
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    enum FixtureStage {
        Attributes,
        Physical,
        CombatFamilies,
        Defense,
    }
    fn extended_fixture(stage: FixtureStage) -> Snapshot {
        let mut s = remedy_predecessor();
        adopt_fixture_attributes(&mut s);
        if stage >= FixtureStage::Physical {
            prepare_fixture_physical(&mut s);
            adopt_fixture_physical(&mut s);
        }
        if stage >= FixtureStage::CombatFamilies {
            adopt_fixture_combat_families(&mut s);
        }
        if stage >= FixtureStage::Defense {
            adopt_fixture_defense(&mut s);
        }
        s
    }
    pub(crate) fn ranged_samples() -> (Snapshot, Snapshot) {
        let old = extended_fixture(FixtureStage::Defense);
        let mut adopted = old.clone();
        let base = adopted.tactical.skills.encode();
        let extension = adopted.tactical.skills.encode_extension();
        let defense = adopted.tactical.skills.encode_defense();
        assert!({
            let portable_data = adopted.data_mut();
            portable_data
                .tactical
                .skills
                .adopt_ranged(portable_data.career, true)
        }
        .unwrap());
        assert_eq!(adopted.tactical.skills.encode(), base);
        assert_eq!(adopted.tactical.skills.encode_extension(), extension);
        assert_eq!(adopted.tactical.skills.encode_defense(), defense);
        adopted.validate().unwrap();
        (old.clone(), adopted.clone())
    }
    pub(crate) fn defense_samples() -> (Snapshot, Snapshot) {
        let old = extended_fixture(FixtureStage::CombatFamilies);
        let mut adopted = old.clone();
        adopt_fixture_defense(&mut adopted);
        (old.clone(), adopted.clone())
    }
    fn adopt_fixture_defense(s: &mut Snapshot) {
        let base = s.tactical.skills.encode();
        let extension = s.tactical.skills.encode_extension();
        assert!({
            let portable_data = s.data_mut();
            portable_data
                .tactical
                .skills
                .adopt_defense(portable_data.career, true)
        }
        .unwrap());
        assert_eq!(s.tactical.skills.encode(), base);
        assert_eq!(s.tactical.skills.encode_extension(), extension);
        s.validate().unwrap();
    }
    pub(crate) fn combat_family_samples() -> (Snapshot, Snapshot) {
        let old = extended_fixture(FixtureStage::Physical);
        let mut adopted = old.clone();
        adopt_fixture_combat_families(&mut adopted);
        (old.clone(), adopted.clone())
    }
    fn adopt_fixture_combat_families(s: &mut Snapshot) {
        let base = s.tactical.skills.encode();
        assert!({
            let portable_data = s.data_mut();
            portable_data
                .tactical
                .skills
                .adopt_extension(portable_data.career, true)
        }
        .unwrap());
        assert_eq!(s.tactical.skills.encode(), base);
        s.validate().unwrap();
    }
    pub(crate) fn physical_samples() -> (Snapshot, Snapshot) {
        let mut old = extended_fixture(FixtureStage::Attributes);
        prepare_fixture_physical(&mut old);
        let mut adopted = old.clone();
        adopt_fixture_physical(&mut adopted);
        (old.clone(), adopted.clone())
    }
    fn prepare_fixture_physical(s: &mut Snapshot) {
        assert!(s.tactical.skills.enabled());
        // Isolate MEL1 adoption from the first completed Stoneskin's separate
        // absorption adoption. Its empty predecessor grants no active barrier.
        {
            let portable_data = s.data_mut();
            portable_data
                .party_battle
                .absorption
                .adopt(portable_data.career, true)
        }
        .unwrap();
        assert_eq!(s.party_battle.absorption.at(0).capacity, 0);
        // Persist a used stream, rather than merely the initial adoption seed.
        for _ in 0..37 {
            s.tactical.skills.roll(73);
        }
        s.validate().unwrap();
    }
    fn adopt_fixture_physical(s: &mut Snapshot) {
        assert!({
            let portable_data = s.data_mut();
            portable_data.party_battle.physical.adopt(
                portable_data.career,
                portable_data.party_battle.attributes,
                portable_data.tactical.skills,
                portable_data.afflictions.enabled(),
            )
        }
        .unwrap());
        s.validate().unwrap();
    }
    pub(crate) fn attribute_samples() -> (Snapshot, Snapshot) {
        // The predecessor is the first (uncast) result of stoneskin_samples;
        // constructing and discarding that helper's paid result is unnecessary.
        let old = remedy_predecessor();
        let mut adopted = old.clone();
        adopt_fixture_attributes(&mut adopted);
        (old.clone(), adopted.clone())
    }
    fn adopt_fixture_attributes(s: &mut Snapshot) {
        use world_core::{inventory::Item, loadout::Slot};
        {
            let portable_data = s.data_mut();
            portable_data.party_battle.attributes.adopt(
                portable_data.career,
                portable_data.inventory,
                true,
            )
        }
        .unwrap();
        assert!(s.inventory.add(Item::SaintlyRing, 2));
        assert!({
            let portable_data = s.data_mut();
            portable_data.inventory.equip_slot(
                Slot::RingLeft,
                Some(Item::SaintlyRing),
                portable_data.career,
            )
        });
        assert!({
            let portable_data = s.data_mut();
            portable_data.inventory.equip_slot(
                Slot::RingRight,
                Some(Item::SaintlyRing),
                portable_data.career,
            )
        });
        cast_fixture_stoneskin(s);
    }
    fn cast_fixture_stoneskin(s: &mut Snapshot) {
        use world_core::{
            authority::{Command, Request},
            spellbook::{Scroll, Spell},
        };
        s.party_battle.enhancing.adopt();
        s.inventory.add(Scroll::Stoneskin.item(), 1);
        let camera = crate::saved_camera(&(*s));
        let mut a = damage_recovery_authority(s.clone());
        for command in [
            Command::LearnRealScroll(Scroll::Stoneskin),
            Command::CastReal(Spell::Stoneskin),
        ] {
            assert!(a
                .receive(
                    &Request {
                        sequence: a.next_sequence(),
                        command
                    }
                    .encode()
                    .unwrap()
                )
                .unwrap());
        }
        for _ in 0..37 {
            a.advance(1. / 60.).unwrap();
        }
        *s = crate::snapshot_checkpoint(&(a.checkpoint()), 42, camera);
        assert_eq!(s.real_magic.remaining(Spell::Stoneskin), 1763);
    }
    pub(crate) fn stoneskin_samples() -> (Snapshot, Snapshot) {
        let old = remedy_predecessor();
        let mut paid = old.clone();
        cast_fixture_stoneskin(&mut paid);
        (old.clone(), paid.clone())
    }
    pub(crate) fn absorption_samples() -> (Snapshot, Snapshot) {
        let (_, old) = remedy_samples();
        let mut adopted = old.clone();
        adopted
            .party_battle
            .absorption
            .adopt(old.career, true)
            .unwrap();
        assert!(adopted.party_battle.absorption.apply(0, 200, 600));
        adopted.validate().unwrap();
        (old, adopted)
    }
    fn remedy_predecessor() -> Snapshot {
        use world_core::{friendly_afflictions::Effect, inventory::Item};
        let mut old = damage_affliction_sample();
        {
            let portable_data = old.data_mut();
            portable_data
                .real_magic
                .adopt_additional(portable_data.career, true)
        }
        .unwrap();
        old.party_battle.adopt_additional().unwrap();
        {
            let portable_data = old.data_mut();
            portable_data.medicine.adopt(portable_data.career, true)
        }
        .unwrap();
        old.health.hp = world_core::resources::caps(old.career).hp;
        old.inventory.add(Item::EchoDrops, 2);
        old.afflictions.apply(0, Effect::Poison, 900);
        old.afflictions.apply(0, Effect::Blind, 900);
        let a = damage_recovery_authority(old.clone());
        old =
            crate::snapshot_checkpoint(&(a.checkpoint()), 42, crate::saved_camera(&(old.clone())));
        old
    }
    pub(crate) fn remedy_samples() -> (Snapshot, Snapshot) {
        use world_core::{
            authority::{Command, Request},
            inventory::Item,
        };
        let old = remedy_predecessor();
        let mut owned = old.clone();
        for item in world_core::medicine::DAMAGE_ITEMS {
            owned.medicine.track(item).unwrap();
            owned.inventory.add(item, 3);
        }
        let mut a = damage_recovery_authority(owned.clone());
        assert!(a
            .receive(
                &Request {
                    sequence: a.next_sequence(),
                    command: Command::UseMedicine(Item::Antidote)
                }
                .encode()
                .unwrap()
            )
            .unwrap());
        for _ in 0..37 {
            a.advance(1. / 60.).unwrap();
        }
        let paid =
            crate::snapshot_checkpoint(&(a.checkpoint()), 42, crate::saved_camera(&(old.clone())));
        assert_eq!(paid.medicine.current_item(0), Item::Antidote);
        assert_eq!(paid.medicine.remaining(0), 23);
        (old.clone(), paid.clone())
    }
    pub(crate) fn start_companion_sealed_cast(s: &mut Snapshot) {
        use world_core::{job_abilities::Ability, party::Member, spellbook::Spell};
        let m = Member::SanDoriaHealer;
        assert!(s
            .tactical
            .abilities
            .begin(m as u8, Ability::DivineSeal, true));
        {
            let portable_data = s.data_mut();
            portable_data.party_battle.tick(
                portable_data.career.party(),
                None,
                [false; 6],
                [[true; 7]; 6],
                &mut portable_data.health.hp,
                world_core::resources::caps(portable_data.career).hp,
            )
        };
        let spell = Spell::decode(s.party_battle.actor(m).spell).unwrap();
        assert!(s.tactical.abilities.begin_sealed_cast(m as u8, spell, true));
        s.validate().unwrap();
    }
    pub(crate) fn job_magic_sample(job: world_core::jobs::Job) -> Snapshot {
        use world_core::{campaign::Campaign, jobs::Career};
        let mut s = sample();
        s.career = Career::start_campaign(job, Campaign::SanDoria).unwrap();
        {
            let portable_data = s.data_mut();
            portable_data.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(50)
                    .unwrap(),
                world_core::job_content::rules_for(portable_data.career).unwrap(),
            )
        }
        .unwrap();
        s.magic.mana = world_core::resources::caps(s.career).mp;
        {
            let portable_data = s.data_mut();
            portable_data
                .inventory
                .enable_loadout(portable_data.career, portable_data.journey)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data.real_magic.adopt(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data.real_magic.adopt_party(portable_data.career)
        }
        .unwrap();
        s.party_battle.adopt_tiered_magic().unwrap();
        s.tactical = world_core::tactical::Tactical::start(s.career).unwrap();
        s.adopt_melee().unwrap();
        s
    }
    #[test]
    fn elemental_area_pending_cast_survives_full_snapshot_codec() {
        use world_core::{
            jobs::Job,
            practice::{Opponent, Round},
            spellbook::{Scroll, Spell},
        };
        let mut s = job_magic_sample(Job::BlackMage);
        {
            let portable_data = s.data_mut();
            portable_data.real_magic.adopt_support(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data
                .tactical
                .abilities
                .adopt(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data
                .real_magic
                .adopt_control(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data.afflictions.adopt(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data
                .real_magic
                .adopt_additional(portable_data.career, true)
        }
        .unwrap();
        s.party_battle.adopt_additional().unwrap();
        let predecessor = s.encode();
        s.inventory.add(Scroll::Stonega.item(), 1);
        assert!({
            let portable_data = s.data_mut();
            portable_data.real_magic.learn_scroll(
                &mut portable_data.career,
                &mut portable_data.inventory,
                Scroll::Stonega,
                portable_data.journey,
            )
        }
        .unwrap());
        s.practice = Some(Round::for_career(Opponent::Scout, s.health.hp, s.career).unwrap());
        let mana = s.magic.mana;
        assert!({
            let portable_data = s.data_mut();
            portable_data.real_magic.begin(
                Spell::Stonega,
                Some(Opponent::Scout),
                portable_data.career,
                &mut portable_data.magic.mana,
            )
        }
        .unwrap());
        for _ in 0..37 {
            s.real_magic.advance_tick().unwrap();
        }
        let saved = Snapshot::decode(&s.encode()).unwrap();
        assert_eq!(saved.clone(), s.clone());
        assert_eq!(saved.magic.mana, mana - Spell::Stonega.definition().mp);
        assert_eq!(
            saved.real_magic.remaining(Spell::Stonega),
            Spell::Stonega.definition().recast_ticks - 37
        );
        assert_eq!(
            Snapshot::decode(&predecessor).unwrap().encode(),
            predecessor
        );
    }
    #[test]
    fn support_save65_keeps_paid_cast_effects_and_prior64_bytes() {
        use world_core::spellbook::{Scroll, Spell};
        let mut s = support_sample();
        let old = s.encode();
        assert_eq!(&old[8..12], &64u32.to_le_bytes());
        {
            let portable_data = s.data_mut();
            portable_data.real_magic.adopt_support(portable_data.career)
        }
        .unwrap();
        s.inventory.add(Scroll::Refresh.item(), 1);
        assert!({
            let portable_data = s.data_mut();
            portable_data.real_magic.learn_scroll(
                &mut portable_data.career,
                &mut portable_data.inventory,
                Scroll::Refresh,
                portable_data.journey,
            )
        }
        .unwrap());
        assert!({
            let portable_data = s.data_mut();
            portable_data.real_magic.begin_friendly(
                Spell::Refresh,
                None,
                portable_data.career,
                &mut portable_data.magic.mana,
            )
        }
        .unwrap());
        for _ in 0..37 {
            s.real_magic.advance_tick().unwrap();
        }
        let bytes = s.encode();
        assert_eq!(&bytes[8..12], &65u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), s.clone());
        assert!(std::panic::catch_unwind(|| s.encode_extended(64)).is_err());
        for _ in 37..300 {
            s.real_magic.advance_tick().unwrap();
        }
        s.real_magic.resolve(true).unwrap();
        s.real_magic.effects.apply(0, Spell::Refresh);
        let bytes = s.encode();
        assert_eq!(Snapshot::decode(&bytes).unwrap(), s.clone());
        for offset in [0, 4, 8, 27, 32, 64, 575, 576, 580, 584, 594, 608, 615, 1087] {
            let mut bad = bytes.clone();
            bad[MELEE_SIZE - 8 + offset] ^= 128;
            let end = bad.len() - 8;
            let sum = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&sum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "{offset}");
        }
        assert_eq!(Snapshot::decode(&old).unwrap().encode(), old);
        let mut bad = s.clone();
        bad.health.hp = 0;
        assert!(bad.validate().is_err());
    }
    #[test]
    fn melee_save64_preserves_old_counters_and_rejects_conflicting_or_future_state() {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
            melee_skills::Skill,
        };
        let mut saved = sample();
        saved.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        saved.magic.mana = world_core::resources::caps(saved.career).mp;
        {
            let portable_data = saved.data_mut();
            portable_data
                .inventory
                .enable_loadout(portable_data.career, portable_data.journey)
        }
        .unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data.real_magic.adopt(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data.real_magic.adopt_party(portable_data.career)
        }
        .unwrap();
        saved.party_battle.adopt_tiered_magic().unwrap();
        saved.tactical = world_core::tactical::Tactical::start(saved.career).unwrap();
        saved.sword_study = world_core::sword_study::Study::from_skill_projection(5);
        let old = saved.encode();
        assert_eq!(&old[8..12], &63u32.to_le_bytes());
        assert!(saved.adopt_melee().unwrap());
        assert_eq!(saved.tactical.skills.raw(Skill::Sword), 50);
        assert_eq!(saved.tactical.skills.raw(Skill::Club), 0);
        assert_eq!(saved.tactical.skills.raw(Skill::Evasion), 0);
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &64u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        assert!(!saved.adopt_melee().unwrap());
        assert_eq!(saved.encode(), bytes);
        assert!(std::panic::catch_unwind(|| saved.encode_extended(63)).is_err());
        let mut inconsistent = saved.clone();
        inconsistent.sword_study = Default::default();
        assert!(inconsistent.validate().is_err());
        for offset in [0, 4, 8, 16, 26, 32, 34, 255] {
            let mut bad = bytes.clone();
            bad[COMPANION_MAGIC_SIZE - 8 + offset] ^= 128;
            let end = bad.len() - 8;
            let checksum = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&checksum.to_le_bytes());
            // A nonzero RNG alteration is valid but must be preserved exactly.
            if offset == 16 {
                let decoded = Snapshot::decode(&bad).unwrap();
                assert_eq!(decoded.encode(), bad);
            } else {
                assert!(Snapshot::decode(&bad).is_err(), "offset {offset}");
            }
        }
        assert_eq!(Snapshot::decode(&old).unwrap().encode(), old);
    }
    #[test]
    fn party_save62_resumes_raise_and_weakness_and_rejects_future_records() {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
            party::Member,
            party_battle::State,
            spellbook::{Scroll, Spell},
        };
        let mut saved = sample();
        saved.career = Career::start_campaign(Job::WhiteMage, Campaign::SanDoria).unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(50)
                    .unwrap(),
                world_core::job_content::rules_for(portable_data.career).unwrap(),
            )
        }
        .unwrap();
        saved
            .career
            .recruit_companion(Member::SanDoriaHealer)
            .unwrap();
        saved
            .career
            .recruit_companion(Member::SanDoriaGuardian)
            .unwrap();
        saved
            .career
            .invite_companion(Member::SanDoriaGuardian)
            .unwrap();
        saved.party_battle = State::adopt(saved.career).unwrap();
        saved.party_battle.hurt(Member::SanDoriaGuardian, u16::MAX);
        let mut b = saved.party_battle.encode_prefix();
        b[24..32].copy_from_slice(&42u64.to_le_bytes());
        b[32 + 52 + 22] = 1;
        saved.party_battle = State::decode(&b, saved.career, saved.practice).unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data.real_magic.adopt(portable_data.career)
        }
        .unwrap();
        saved.magic.mana = world_core::resources::caps(saved.career).mp;
        let old = saved.encode();
        assert_eq!(Snapshot::decode(&old).unwrap().encode(), old);
        {
            let portable_data = saved.data_mut();
            portable_data.real_magic.adopt_party(portable_data.career)
        }
        .unwrap();
        saved.inventory.add(Scroll::Raise.item(), 1);
        assert!({
            let portable_data = saved.data_mut();
            portable_data.real_magic.learn_scroll(
                &mut portable_data.career,
                &mut portable_data.inventory,
                Scroll::Raise,
                portable_data.journey,
            )
        }
        .unwrap());
        assert!({
            let portable_data = saved.data_mut();
            portable_data.real_magic.begin_friendly(
                Spell::Raise,
                Some(Member::SanDoriaGuardian),
                portable_data.career,
                &mut portable_data.magic.mana,
            )
        }
        .unwrap());
        for _ in 0..37 {
            saved.real_magic.advance_tick().unwrap();
        }
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &62u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        assert!(std::panic::catch_unwind(|| saved.encode_extended(61)).is_err());
        for at in [
            MAGIC75_SIZE - 8,
            MAGIC75_SIZE - 4,
            MAGIC75_SIZE,
            MAGIC75_SIZE - 8 + 94,
            MAGIC75_SIZE - 8 + 95,
        ] {
            let mut bad = bytes.clone();
            bad[at] ^= 128;
            let end = bad.len() - 8;
            let checksum = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&checksum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "offset {at}");
        }
        for _ in 37..900 {
            saved.real_magic.advance_tick().unwrap();
        }
        saved.real_magic.resolve(true).unwrap();
        assert!({
            let portable_data = saved.data_mut();
            portable_data
                .party_battle
                .raise_member(portable_data.career.party(), Member::SanDoriaGuardian)
        });
        let bytes = saved.encode();
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        assert_eq!(
            saved.party_battle.weakness_ticks(Member::SanDoriaGuardian),
            18000
        );
        let mut bad = bytes;
        let at = MAGIC75_SIZE - 8 + world_core::party_magic::RECORD_SIZE;
        bad[at + 4] = 2;
        let end = bad.len() - 8;
        let checksum = fingerprint(&bad[..end]);
        bad[end..].copy_from_slice(&checksum.to_le_bytes());
        assert!(Snapshot::decode(&bad).is_err());
        saved.party_battle.adopt_tiered_magic().unwrap();
        let current = saved.encode();
        assert_eq!(&current[8..12], &63u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&current).unwrap(), saved.clone());
        assert!(std::panic::catch_unwind(|| saved.encode_extended(62)).is_err());
        for offset in [0, 4, 8] {
            let mut bad = current.clone();
            bad[PARTY_MAGIC_SIZE - 8 + offset] ^= 128;
            let end = bad.len() - 8;
            let checksum = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&checksum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
        let mut bad = current.clone();
        bad[PARTY_MAGIC_SIZE - 8 + 340..PARTY_MAGIC_SIZE - 8 + 342]
            .copy_from_slice(&u16::MAX.to_le_bytes());
        let end = bad.len() - 8;
        let checksum = fingerprint(&bad[..end]);
        bad[end..].copy_from_slice(&checksum.to_le_bytes());
        assert!(Snapshot::decode(&bad).is_err());
    }
    #[test]
    fn magic_save61_resumes_paid_healing_and_rejects_future_or_conflicting_records() {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
            spellbook::{Scroll, Spell},
        };
        let mut saved = sample();
        saved.career = Career::start_campaign(Job::WhiteMage, Campaign::SanDoria).unwrap();
        let rules = world_core::job_content::rules_for(saved.career).unwrap();
        let mut earlier = saved.clone();
        earlier.magic.mana = 40;
        let legacy = earlier.encode();
        assert_eq!(Snapshot::decode(&legacy).unwrap().encode(), legacy);
        saved
            .career
            .award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(11)
                    .unwrap(),
                rules,
            )
            .unwrap();
        saved.magic.mana = world_core::resources::caps(saved.career).mp;
        saved.health.hp = 17;
        {
            let portable_data = saved.data_mut();
            portable_data.real_magic.adopt(portable_data.career)
        }
        .unwrap();
        saved.inventory.add(Scroll::CureII.item(), 1);
        assert!({
            let portable_data = saved.data_mut();
            portable_data.real_magic.learn_scroll(
                &mut portable_data.career,
                &mut portable_data.inventory,
                Scroll::CureII,
                portable_data.journey,
            )
        }
        .unwrap());
        assert!({
            let portable_data = saved.data_mut();
            portable_data.real_magic.begin(
                Spell::CureII,
                None,
                portable_data.career,
                &mut portable_data.magic.mana,
            )
        }
        .unwrap());
        for _ in 0..51 {
            saved.real_magic.advance_tick().unwrap();
        }
        let mut topped_up = saved.clone();
        topped_up.health.hp = world_core::resources::caps(saved.career).hp;
        assert!(
            topped_up.validate().is_ok(),
            "another party action may finish healing during the cast"
        );
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &61u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        assert!(std::panic::catch_unwind(|| saved.encode_extended(60)).is_err());
        for at in [
            EQUIPMENT_SIZE - 8,
            EQUIPMENT_SIZE - 4,
            EQUIPMENT_SIZE,
            EQUIPMENT_SIZE + 11,
            MAGIC75_SIZE - 9,
            432,
        ] {
            let mut b = bytes.clone();
            b[at] ^= 128;
            let end = b.len() - 8;
            let checksum = fingerprint(&b[..end]);
            b[end..].copy_from_slice(&checksum.to_le_bytes());
            assert!(Snapshot::decode(&b).is_err(), "offset {at}");
        }
        saved.real_magic.interrupt();
        saved.inventory.add(Scroll::Fire.item(), 1);
        assert!(saved.validate().is_ok());
        saved.real_magic = Default::default();
        assert!(saved.validate().is_err());
    }
    #[test]
    fn equipment_save60_preserves_legacy_main_armor_and_rejects_bad_revisions_and_ownership() {
        use world_core::{
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
            loadout::Slot,
        };
        let mut saved = sample();
        saved.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        saved.magic.mana = 0;
        {
            let portable_data = saved.data_mut();
            portable_data
                .inventory
                .expand(portable_data.career, portable_data.journey)
        }
        .unwrap();
        let old = saved.encode();
        assert_eq!(Snapshot::decode(&old).unwrap().encode(), old);
        {
            let portable_data = saved.data_mut();
            portable_data
                .inventory
                .enable_loadout(portable_data.career, portable_data.journey)
        }
        .unwrap();
        saved.inventory.add(Item::OnionSword, 1);
        {
            let portable_data = saved.data_mut();
            portable_data
                .inventory
                .equip(Some(Item::OnionSword), portable_data.career)
        };
        saved.inventory.add(Item::BronzeHarness, 1);
        {
            let portable_data = saved.data_mut();
            portable_data.inventory.equip_slot(
                Slot::Body,
                Some(Item::BronzeHarness),
                portable_data.career,
            )
        };
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &60u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        for at in [INVENTORY_SIZE - 4, INVENTORY_SIZE, INVENTORY_SIZE + 8 + 16] {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            let end = bad.len() - 8;
            let check = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&check.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
        let mut unowned = saved.clone();
        unowned
            .inventory
            .stacks
            .iter_mut()
            .filter(|s| s.item == Some(Item::BronzeHarness))
            .for_each(|s| *s = Default::default());
        assert!(unowned.validate().is_err());
        assert!(std::panic::catch_unwind(|| saved.encode_extended(59)).is_err());
    }
    #[test]
    fn inventory_save59_tail_validation_and_legacy_byte_identity() {
        use world_core::{
            campaign::Campaign,
            inventory::{Item, Stack},
            jobs::{Career, Job},
        };
        let mut saved = sample();
        saved.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        saved.magic.mana = 0;
        let old = saved.encode();
        assert_eq!(Snapshot::decode(&old).unwrap().encode(), old);
        {
            let portable_data = saved.data_mut();
            portable_data
                .inventory
                .expand(portable_data.career, portable_data.journey)
        }
        .unwrap();
        saved.inventory.stacks[29] = Stack {
            item: Some(Item::OnionSword),
            count: 1,
        };
        {
            let portable_data = saved.data_mut();
            portable_data
                .inventory
                .equip(Some(Item::OnionSword), portable_data.career)
        };
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &59u32.to_le_bytes());
        assert_eq!(bytes.len(), INVENTORY_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        for changed in [LIMIT_SIZE - 8, LIMIT_SIZE - 4] {
            let mut unknown = bytes.clone();
            unknown[changed] ^= 1;
            let end = unknown.len() - 8;
            let check = fingerprint(&unknown[..end]);
            unknown[end..].copy_from_slice(&check.to_le_bytes());
            assert!(Snapshot::decode(&unknown).is_err());
        }
        let mut duplicate = bytes;
        let prefix = duplicate[64..72].to_vec();
        duplicate[LIMIT_SIZE..LIMIT_SIZE + 8].copy_from_slice(&prefix);
        let end = duplicate.len() - 8;
        let check = fingerprint(&duplicate[..end]);
        duplicate[end..].copy_from_slice(&check.to_le_bytes());
        assert!(Snapshot::decode(&duplicate).is_err());
        let mut legacy = sample();
        legacy.inventory = saved.inventory;
        assert!(legacy.validate().is_err());
    }
    #[test]
    fn limit_break_save58_preserves_items_unlock_and_rejects_old_envelopes() {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
            limit_break::ITEMS,
        };
        let mut saved = sample();
        saved.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        saved.magic.mana = 0;
        let rules = world_core::job_content::rules_for(saved.career).unwrap();
        saved
            .career
            .award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(50)
                    .unwrap(),
                rules,
            )
            .unwrap();
        let old = saved.encode();
        assert_eq!(Snapshot::decode(&old).unwrap(), saved.clone());
        assert!({
            let portable_data = saved.data_mut();
            portable_data.limit_break.accept(portable_data.career)
        }
        .unwrap());
        for item in ITEMS {
            assert!(saved.inventory.add(item, 1));
        }
        let active = saved.encode();
        assert_eq!(&active[8..12], &58u32.to_le_bytes());
        assert_eq!(active.len(), LIMIT_SIZE);
        assert_eq!(Snapshot::decode(&active).unwrap(), saved.clone());
        assert!({
            let portable_data = saved.data_mut();
            portable_data
                .limit_break
                .hand_in(&mut portable_data.career, &mut portable_data.inventory)
        }
        .unwrap());
        let done = saved.encode();
        let restored = Snapshot::decode(&done).unwrap();
        assert_eq!(restored.clone(), saved.clone());
        assert_eq!(
            world_core::job_content::rules_for(restored.career)
                .unwrap()
                .level_cap(),
            55
        );
        let mut down = done;
        down[8..12].copy_from_slice(&57u32.to_le_bytes());
        let end = down.len() - 8;
        let sum = fingerprint(&down[..end]);
        down[end..].copy_from_slice(&sum.to_le_bytes());
        assert!(Snapshot::decode(&down).is_err());
        let mut unknown = active;
        unknown[ENEMY_MAGIC_SIZE + 8] ^= 1;
        let end = unknown.len() - 8;
        let sum = fingerprint(&unknown[..end]);
        unknown[end..].copy_from_slice(&sum.to_le_bytes());
        assert!(Snapshot::decode(&unknown).is_err());
    }
    #[test]
    fn shadow_save57_preserves_mission_and_rejects_relabelled_save56() {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
            nation_mission::{Id, Progress},
        };
        let mut saved = sample();
        saved.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        saved.magic.mana = 0;
        let mut b = vec![0; 32];
        b[..8].copy_from_slice(b"FFXIMISS");
        b[8..12].copy_from_slice(&10u32.to_le_bytes());
        b[12..16].copy_from_slice(&2047u32.to_le_bytes());
        b[18..20].copy_from_slice(&11u16.to_le_bytes());
        b[23] = 1;
        b[26] = 1;
        b[27..29].copy_from_slice(&1663u16.to_le_bytes());
        b[29] = 7;
        saved.nation_mission = Progress::decode(&b).unwrap();
        let old = saved.encode();
        assert_eq!(&old[8..12], &54u32.to_le_bytes());
        assert!(saved.nation_mission.accept(Id::ShadowLord));
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &57u32.to_le_bytes());
        assert_eq!(bytes.len(), ENEMY_MAGIC_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let mut down = bytes;
        down[8..12].copy_from_slice(&56u32.to_le_bytes());
        let end = down.len() - 8;
        let h = fingerprint(&down[..end]);
        down[end..].copy_from_slice(&h.to_le_bytes());
        assert!(Snapshot::decode(&down).unwrap_err().contains("save57"));
        assert_eq!(Snapshot::decode(&old).unwrap().nation_mission.rank(), 5);
    }
    #[test]
    fn enemy_magic_save56_retains_past_policy_and_rejects_old_or_unknown_records() {
        let mut saved = sample();
        let mut r = [0; world_core::battle_magic::RECORD_SIZE];
        r[..8].copy_from_slice(b"FFXIBMAG");
        r[8..12].copy_from_slice(&1u32.to_le_bytes());
        r[16..32].copy_from_slice(
            &world_core::battle_magic::builtin()
                .unwrap()
                .reference
                .encode(),
        );
        saved.battle_magic = world_core::battle_magic::State::decode(&r).unwrap();
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &56u32.to_le_bytes());
        assert_eq!(bytes.len(), ENEMY_MAGIC_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let mut down = bytes.clone();
        down[8..12].copy_from_slice(&55u32.to_le_bytes());
        let end = down.len() - 8;
        let h = fingerprint(&down[..end]);
        down[end..].copy_from_slice(&h.to_le_bytes());
        assert!(Snapshot::decode(&down).is_err());
        let mut unknown = bytes;
        unknown[CRYSTAL_SIZE - 8 + 24] ^= 1;
        let end = unknown.len() - 8;
        let h = fingerprint(&unknown[..end]);
        unknown[end..].copy_from_slice(&h.to_le_bytes());
        assert!(Snapshot::decode(&unknown)
            .unwrap_err()
            .contains("Unknown enemy magic revision"));
    }
    #[test]
    fn finished_reinforcement_state_requires_save55_and_keeps_extent() {
        let mut saved = sample();
        let mut record = [0; world_core::battle_group::RECORD_SIZE];
        record[..8].copy_from_slice(b"FFXIGRUP");
        record[8..12].copy_from_slice(&2u32.to_le_bytes());
        // Canonical state after leaving a reinforcement battlefield.
        saved.battle_group =
            world_core::battle_group::Group::decode(&record, saved.career).unwrap();
        let bytes = saved.encode();
        assert_eq!(bytes.len(), CRYSTAL_SIZE);
        assert_eq!(&bytes[8..12], &55u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        for version in [53u32, 54] {
            let mut old = bytes.clone();
            old[8..12].copy_from_slice(&version.to_le_bytes());
            let end = old.len() - 8;
            let hash = fingerprint(&old[..end]);
            old[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&old).unwrap_err().contains("save55"));
        }
    }
    #[test]
    fn northern_materials_require_save54_even_before_the_feiyin_mission() {
        let mut saved = sample();
        saved.loot = {
            let portable_data = saved.data_mut();
            portable_data
                .loot
                .prepare_northern(portable_data.progression.wins)
        }
        .unwrap();
        assert!(saved
            .inventory
            .add(world_core::inventory::Item::TigerHide, 1));
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &54u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let mut old = bytes;
        old[8..12].copy_from_slice(&53u32.to_le_bytes());
        let end = old.len() - 8;
        let hash = fingerprint(&old[..end]);
        old[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Snapshot::decode(&old).unwrap_err().contains("save54"));
    }
    #[test]
    fn feiyin_save54_keeps_seal_and_rejects_relabelled_old_envelope() {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
            nation_mission::{journey, Id, Progress},
        };
        let mut saved = sample();
        saved.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        saved.magic.mana = 0;
        let mut record = vec![0; 32];
        record[..8].copy_from_slice(b"FFXIMISS");
        record[8..12].copy_from_slice(&9u32.to_le_bytes());
        record[12..16].copy_from_slice(&1023u32.to_le_bytes());
        record[18..20].copy_from_slice(&10u16.to_le_bytes());
        record[23] = 1;
        record[26] = 1;
        record[27..29].copy_from_slice(&1663u16.to_le_bytes());
        record[29] = 7;
        saved.nation_mission = Progress::decode(&record).unwrap();
        let old = saved.encode();
        assert_eq!(&old[8..12], &53u32.to_le_bytes());
        assert!(saved.nation_mission.accept(Id::RuinsOfFeiYin));
        saved
            .nation_mission
            .visit_feiyin(journey::CHATEAU, journey::HALVER)
            .unwrap();
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &54u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let mut down = bytes.clone();
        down[8..12].copy_from_slice(&53u32.to_le_bytes());
        let end = down.len() - 8;
        let h = fingerprint(&down[..end]);
        down[end..].copy_from_slice(&h.to_le_bytes());
        assert!(Snapshot::decode(&down).unwrap_err().contains("save54"));
        assert_eq!(Snapshot::decode(&old).unwrap().nation_mission.rank(), 5);
    }
    #[test]
    fn magicite_save53_preserves_early_access_and_rejects_old_envelopes() {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
            nation_mission::magicite,
        };
        let mut saved = sample();
        saved.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        saved.magic.mana = 0;
        assert_eq!(
            {
                let portable_data = saved.data_mut();
                portable_data.nation_mission.visit_magicite(
                    magicite::LOWER_JEUNO,
                    magicite::GHEBI,
                    &mut portable_data.inventory,
                    &mut portable_data.wallet,
                )
            },
            Some(world_core::nation_mission::Id::Magicite)
        );
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &53u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        for version in [50u32, 51, 52] {
            let mut old = bytes.clone();
            old[8..12].copy_from_slice(&version.to_le_bytes());
            let end = old.len() - 8;
            let hash = fingerprint(&old[..end]);
            old[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&old).unwrap_err().contains("save53"));
        }
    }
    /// The Crest of Davoi, the Yagudo Torch and the Tenshodo's card are
    /// anybody's: a Bastok or Windurst character's save with them opens.
    #[test]
    fn jeunos_key_items_are_saved_for_every_nation() {
        use world_core::{
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
            nation_mission::{magicite, Id, DAVOI_SCENE},
        };
        for campaign in [Campaign::Bastok, Campaign::Windurst, Campaign::SanDoria] {
            let mut saved = sample();
            saved.career = Career::start_campaign(Job::Warrior, campaign).unwrap();
            saved.magic.mana = 0;
            saved.inventory.add(Item::CoeurlMeat, 1);
            for (scene, actor) in [
                (magicite::UPPER_JEUNO, magicite::BAUDIN),
                (magicite::UPPER_JEUNO, magicite::BAUDIN),
                (magicite::UPPER_JEUNO, magicite::PAYA),
                (magicite::LOWER_JEUNO, magicite::MUCKVIX),
                (magicite::LOWER_JEUNO, magicite::GHEBI),
            ] {
                let data = saved.data_mut();
                let done = data.nation_mission.visit_magicite(
                    scene,
                    actor,
                    &mut data.inventory,
                    &mut data.wallet,
                );
                assert_eq!(done, Some(Id::Magicite));
                let opened = Snapshot::decode(&saved.encode()).unwrap();
                assert_eq!(opened, saved.clone(), "{campaign:?}");
            }
            let p = saved.nation_mission;
            assert_eq!(p.passage_blocker(DAVOI_SCENE, magicite::MONASTIC), None);
        }
    }
    #[test]
    fn appointment_save52_keeps_pending_key_and_rejects_older_envelopes() {
        use world_core::{
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
        };
        let mut saved = sample();
        saved.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        saved.magic.mana = 0;
        saved.progression.wins = 1;
        let mut pool = world_core::loot::Pool::default()
            .prepare_appointment(1)
            .unwrap()
            .encode();
        pool[16..20].copy_from_slice(&(Item::DelkfuttKey as u32).to_le_bytes());
        pool[20..22].copy_from_slice(&1u16.to_le_bytes());
        saved.loot = world_core::loot::Pool::decode(&pool, 1).unwrap();
        saved.validate().unwrap();
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &52u32.to_le_bytes());
        assert_eq!(bytes.len(), CRYSTAL_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        for version in [50u32, 51] {
            let mut down = bytes.clone();
            down[8..12].copy_from_slice(&version.to_le_bytes());
            let end = down.len() - 8;
            let check = fingerprint(&down[..end]);
            down[end..].copy_from_slice(&check.to_le_bytes());
            assert!(Snapshot::decode(&down).unwrap_err().contains("save52"));
        }
        assert!(saved.inventory.add(Item::DelkfuttKey, 1));
        assert!(saved.validate().is_err());
    }
    #[test]
    fn midgame_save51_preserves_new_gear_materials_and_rejects_downgrade() {
        use world_core::{
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
        };
        let mut saved = sample();
        saved.career = Career::start_campaign(Job::Monk, Campaign::SanDoria).unwrap();
        saved.magic.mana = 0;
        saved.loot = saved.loot.prepare_midgame(0).unwrap();
        assert!(saved.inventory.add(Item::MetalKnuckles, 1));
        assert!(saved.inventory.add(Item::RockSalt, 99));
        assert!(!saved.inventory.add(Item::RockSalt, 1));
        assert!(saved.inventory.add(Item::YagudoFeather, 4));
        assert!({
            let portable_data = saved.data_mut();
            portable_data.storage.transfer(
                &mut portable_data.inventory,
                Item::MetalKnuckles,
                1,
                1,
                true,
            )
        });
        assert!({
            let portable_data = saved.data_mut();
            portable_data.storage.transfer(
                &mut portable_data.inventory,
                Item::YagudoFeather,
                4,
                4,
                true,
            )
        });
        saved.validate().unwrap();
        let bytes = saved.encode();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 51);
        assert_eq!(bytes.len(), CRYSTAL_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let mut down = bytes.clone();
        down[8..12].copy_from_slice(&50u32.to_le_bytes());
        let end = down.len() - 8;
        let check = fingerprint(&down[..end]);
        down[end..].copy_from_slice(&check.to_le_bytes());
        assert!(Snapshot::decode(&down).unwrap_err().contains("save51"));
        let mut wrong = saved.clone();
        wrong.loot = world_core::loot::Pool::start().prepare_valkurm(0).unwrap();
        assert!(wrong.validate().is_err());
        assert_eq!(
            Snapshot::decode(&sample().encode_extended(50)).unwrap(),
            sample()
        );
    }
    #[test]
    fn midgame_hand_to_hand_pending_strike_survives_save51() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
            practice::{Opponent, Round},
        };
        let area = Definition::new(
            Binding {
                scene: 42,
                area_ordinal: 105,
                entity_slot: 6825,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: 0x010690bc,
                source_row: 188,
                name: "Ba".into(),
                home: glam::Vec3::new(8., 0., 0.),
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
        )
        .unwrap();
        let mut saved = sample();
        saved.career = Career::start_campaign_encounters(Job::Monk, Campaign::SanDoria).unwrap();
        let rules = world_core::job_content::rules_for(saved.career).unwrap();
        // One numerical fixture assignment, not an earned-level simulation.
        saved.career.award(118250, rules).unwrap();
        saved.magic.mana = 0;
        assert!(saved.inventory.add(Item::Katars, 1));
        assert!({
            let portable_data = saved.data_mut();
            portable_data
                .inventory
                .equip(Some(Item::Katars), portable_data.career)
        });
        let damage = world_core::job_content::strike_damage(
            saved.career,
            saved.inventory,
            saved.progression,
            saved.role,
        )
        .unwrap();
        assert!(damage > 39);
        let cycle = world_core::weapon_timing::cycle(saved.career, saved.inventory);
        assert_eq!(cycle, 444);
        let mut round = Round::for_career(Opponent::Area(0x010690bc), 100, saved.career).unwrap();
        assert!(round.attack_with_hands(damage, cycle, 2));
        saved.practice = Some(round);
        saved.area_identity = area.identity();
        saved.area_combat = world_core::area_combat::Population::new(&area);
        saved.area_motion = world_core::area_motion::Motion::from_population(
            &area,
            &saved.area_combat,
            saved.practice,
        );
        saved.validate().unwrap();
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
    }
    #[test]
    fn fire_witness_conditional_tail_roundtrips_and_preserves_legacy_bytes() {
        use world_core::area::{Actor, Binding, Definition, Role};
        let legacy = sample();
        let bytes = legacy.encode();
        assert_eq!(Snapshot::decode(&bytes).unwrap().encode(), bytes);
        let area = Definition::new(
            Binding {
                scene: 42,
                area_ordinal: 105,
                entity_slot: 6825,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: 0x010690bc,
                source_row: 188,
                name: "Target".into(),
                home: glam::Vec3::new(8., 0., 0.),
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
        )
        .unwrap();
        let mut saved = legacy;
        saved.area_identity = area.identity();
        saved.area_combat = world_core::area_combat::Population::new(&area);
        saved.area_motion =
            world_core::area_motion::Motion::from_population(&area, &saved.area_combat, None);
        let ids: Vec<_> = saved.area_combat.ids().collect();
        saved
            .fire_witness
            .begin_area(area.identity(), &ids)
            .unwrap();
        let player = saved.fire_witness.player_life().unwrap();
        let target = saved.fire_witness.creature_life(ids[0]).unwrap();
        let tick = saved.clock.ticks();
        let receipt = saved
            .fire_witness
            .accept(area.identity(), player, target, tick, 9)
            .unwrap();
        saved
            .fire_witness
            .finish(receipt.action, tick, 3, true, None)
            .unwrap();
        saved.validate().unwrap();
        let encoded = saved.encode();
        assert_eq!(
            u32::from_le_bytes(encoded[8..12].try_into().unwrap()),
            FIRE_WITNESS_SAVE_VERSION
        );
        assert_eq!(Snapshot::decode(&encoded).unwrap(), saved);
    }
    #[test]
    fn rabbit_save38_roundtrips_and_rejects_older_envelopes_and_policies() {
        use world_core::inventory::Item;
        let old = sample();
        let old_bytes = old.encode();
        let mut saved = old.clone();
        saved.loot = {
            let portable_data = saved.data_mut();
            portable_data
                .loot
                .prepare_rabbit(portable_data.progression.wins)
        }
        .unwrap();
        assert!(saved.inventory.add(Item::RabbitHide, 2));
        saved.validate().unwrap();
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &38u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        for version in [24, 35, 36, 37] {
            assert!(Snapshot::decode(&saved.encode_extended(version)).is_err());
        }
        let mut wrong = saved.clone();
        wrong.loot = world_core::loot::Pool::start()
            .prepare_materials(saved.progression.wins)
            .unwrap();
        assert!(wrong.validate().is_err());
        assert_eq!(Snapshot::decode(&old_bytes).unwrap().encode(), old_bytes);
        assert_eq!(
            Snapshot::decode(&old.encode_extended(38)).unwrap(),
            old.clone()
        );
    }

    #[test]
    fn campaign_save37_pins_enemy_revision_rejects_downgrade_and_unknown_content() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_combat::Population,
            campaign::Campaign,
            jobs::{Career, Job},
            practice::{Opponent, Round},
        };
        let id = 0x01064007;
        let area = Definition::new(
            Binding {
                scene: 71,
                area_ordinal: 100,
                entity_slot: 6820,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id,
                source_row: 7,
                name: "Fixture".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
        )
        .unwrap();
        let old = sample();
        let old_bytes = old.encode();
        let mut saved = old.clone();
        saved.career =
            Career::start_campaign_encounters(Job::WhiteMage, Campaign::SanDoria).unwrap();
        saved.area_identity = area.identity();
        saved.area_combat = Population::new(&area);
        saved.practice = Some(Round::for_career(Opponent::Area(id), 100, saved.career).unwrap());
        saved.validate().unwrap();
        let bytes = saved.encode();
        assert_eq!(bytes.len(), BATTLE_SIZE);
        assert_eq!(&bytes[8..12], &37u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        for at in [
            COMMERCE_SIZE - 8,
            COMMERCE_SIZE - 4,
            COMMERCE_SIZE,
            166,
            248,
            431,
        ] {
            let mut bad = bytes.clone();
            bad[at] ^= 128;
            let n = bad.len() - 8;
            let hash = fingerprint(&bad[..n]);
            bad[n..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "offset {at}");
        }
        let mut downgrade = saved.encode_extended(36);
        let n = downgrade.len() - 8;
        let hash = fingerprint(&downgrade[..n]);
        downgrade[n..].copy_from_slice(&hash.to_le_bytes());
        assert!(Snapshot::decode(&downgrade).is_err());
        saved.practice = None;
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
        assert_eq!(Snapshot::decode(&old_bytes).unwrap().encode(), old_bytes);
        assert_eq!(
            Snapshot::decode(&old.encode_extended(37)).unwrap(),
            old.clone()
        );
    }

    #[test]
    fn combo_v29_disk_roundtrip_strict_record_and_old_writer_preservation() {
        use world_core::{
            hand_study::Study,
            jobs::{Career, ChangeContext, Job},
            tactical::Tactical,
        };
        let mut s = sample();
        s.career = Career::start_timed(Job::Monk).unwrap();
        s.magic.mana = 0;
        assert!({
            let portable_data = s.data_mut();
            world_core::hand_to_hand::adopt(
                &mut portable_data.career,
                &mut portable_data.inventory,
                ChangeContext {
                    alive: true,
                    at_job_change_location: true,
                    ..Default::default()
                },
                portable_data.journey,
            )
        }
        .unwrap());
        s.tactical = Tactical::start(s.career).unwrap();
        let old = s.encode();
        assert_eq!(&old[8..12], &28u32.to_le_bytes());
        s.hand_study = Study::start(s.tactical, s.career).unwrap();
        let mut study = s.hand_study.encode();
        study[4..6].copy_from_slice(&5u16.to_le_bytes());
        s.hand_study = Study::decode(&study).unwrap();
        let bytes = s.encode();
        assert_eq!(bytes.len(), 720);
        assert_eq!(&bytes[8..12], &29u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), s.clone());
        for at in [696, 700, 702, 704] {
            let mut bad = bytes.clone();
            bad[at] = 255;
            let hash = fingerprint(&bad[..712]);
            bad[712..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "{at}");
        }
        let mut bad = bytes.clone();
        bad[8..12].copy_from_slice(&28u32.to_le_bytes());
        let hash = fingerprint(&bad[..712]);
        bad[712..].copy_from_slice(&hash.to_le_bytes());
        assert!(Snapshot::decode(&bad).is_err());
        let mut bad = s.clone();
        bad.tactical = Default::default();
        assert!(bad.validate().is_err());
        assert_eq!(Snapshot::decode(&old).unwrap().encode(), old);
        let root = std::env::temp_dir().join(format!(
            "ffxi-combo-save-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, s.zone);
        store.write(s.clone()).unwrap();
        assert_eq!(store.read().unwrap(), s.clone());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn hand_to_hand_v28_retains_second_hand_and_rejects_resealed_old_context() {
        use world_core::{
            inventory::Item,
            jobs::{Career, ChangeContext, Job},
            practice::Round,
        };
        let mut saved = sample();
        saved.career = Career::start_timed(Job::Monk).unwrap();
        saved.magic.mana = 0;
        let old = saved.encode();
        assert_eq!(&old[8..12], &23u32.to_le_bytes());
        assert!({
            let portable_data = saved.data_mut();
            world_core::hand_to_hand::adopt(
                &mut portable_data.career,
                &mut portable_data.inventory,
                ChangeContext {
                    alive: true,
                    at_job_change_location: true,
                    ..Default::default()
                },
                portable_data.journey,
            )
        }
        .unwrap());
        assert!({
            let portable_data = saved.data_mut();
            portable_data
                .inventory
                .equip(Some(Item::Cesti), portable_data.career)
        });
        let mut round = Round::default();
        assert!(round.attack_with_hands(29, 528, 2));
        for _ in 0..15 {
            round.tick_events(true, false);
        }
        saved.practice = Some(round);
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &28u32.to_le_bytes());
        assert_eq!(bytes.len(), 704);
        assert_eq!(&bytes[160..162], &2u16.to_le_bytes());
        let restored = Snapshot::decode(&bytes).unwrap();
        assert_eq!(restored.clone(), saved.clone());
        let mut round = restored.practice.unwrap();
        for _ in 0..6 {
            round.tick_events(true, false);
        }
        assert_eq!(round.enemy_hp, 2);
        for version in [19u32, 23, 26, 27] {
            let mut bad = bytes.clone();
            bad[8..12].copy_from_slice(&version.to_le_bytes());
            let hash = fingerprint(&bad[..696]);
            bad[696..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
        for at in [158, 160, 162, 416] {
            let mut bad = bytes.clone();
            bad[at] ^= 255;
            let hash = fingerprint(&bad[..696]);
            bad[696..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "offset {at}");
        }
        let mut single = bytes.clone();
        single[160..162].fill(0);
        let hash = fingerprint(&single[..696]);
        single[696..].copy_from_slice(&hash.to_le_bytes());
        assert!(Snapshot::decode(&single).is_err());
        let mut old_career = bytes;
        old_career[248..432].copy_from_slice(
            &Career::start_timed(Job::Monk)
                .unwrap()
                .encode(world_core::job_content::real_spell_rules().unwrap())
                .unwrap(),
        );
        let hash = fingerprint(&old_career[..696]);
        old_career[696..].copy_from_slice(&hash.to_le_bytes());
        assert!(Snapshot::decode(&old_career).is_err());
        assert_eq!(Snapshot::decode(&old).unwrap().encode(), old);
    }
    fn resource_career(
        job: world_core::jobs::Job,
        rules: &world_core::jobs::Rules,
    ) -> world_core::jobs::Career {
        let mut record = world_core::jobs::Career::start(job, rules)
            .encode(rules)
            .unwrap();
        record.truncate(world_core::jobs::RECORD_SIZE);
        record[..4].copy_from_slice(&5u32.to_le_bytes());
        record[168..176].copy_from_slice(&world_core::resources::identity().to_le_bytes());
        world_core::jobs::Career::decode(&record, rules).unwrap()
    }

    #[test]
    fn area_v30_identity_roundtrip_legacy_canonical_form_and_resealed_context_rejection() {
        let old = sample();
        let old_bytes = old.encode();
        let mut area = old.clone();
        area.area_identity = 71;
        let bytes = area.encode();
        assert_eq!(bytes.len(), AREA_SIZE);
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 30);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), area.clone());
        assert_eq!(Snapshot::decode(&old_bytes).unwrap().encode(), old_bytes);
        assert_eq!(
            Snapshot::decode(&old.encode_extended(30)).unwrap().encode(),
            old_bytes
        );
        for bad in [
            Snapshot::new(SnapshotData {
                journey: world_core::journey::Journey::VisitScout,
                ..(area.clone()).data().clone()
            }),
            Snapshot::new(SnapshotData {
                practice: Some(world_core::practice::Round::default()),
                ..(area.clone()).data().clone()
            }),
        ] {
            assert!(bad.validate().is_err());
            assert!(Snapshot::decode(&bad.encode()).is_err());
        }
        let mut downgraded = bytes.clone();
        downgraded[8..12].copy_from_slice(&29u32.to_le_bytes());
        let n = downgraded.len();
        let hash = fingerprint(&downgraded[..n - 8]);
        downgraded[n - 8..].copy_from_slice(&hash.to_le_bytes());
        assert!(Snapshot::decode(&downgraded).is_err());
        assert!(Snapshot::decode(&bytes[..HAND_SIZE]).is_err());
    }
    #[test]
    fn area_motion_v34_preserves_exact_pose_and_old_records_reject_future_extent() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_combat::Population,
            area_motion::Motion,
            practice::{Opponent, Round},
        };
        let area = Definition::new(
            Binding {
                scene: 71,
                area_ordinal: 110,
                entity_slot: 6830,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: 17,
                source_row: 1,
                name: "Fixture".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
        )
        .unwrap();
        let mut saved = sample();
        saved.area_identity = area.identity();
        saved.area_combat = Population::new(&area);
        saved.practice = Some(Round::for_opponent(Opponent::Area(17), 100));
        saved.area_motion = Motion::from_population(&area, &saved.area_combat, saved.practice);
        let bytes = saved.encode();
        assert_eq!(bytes.len(), MOTION_SIZE);
        assert_eq!(&bytes[8..12], &34u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        for (offset, value) in [
            (8, 33),
            (OBJECTIVE_SIZE - 8, 0),
            (OBJECTIVE_SIZE - 4, 0),
            (OBJECTIVE_SIZE, 0),
            (OBJECTIVE_SIZE + 8, 0),
            (OBJECTIVE_SIZE + 12, 0),
            (OBJECTIVE_SIZE + 14, 2),
            (OBJECTIVE_SIZE + 15, 1),
            (OBJECTIVE_SIZE + 36, 1),
        ] {
            let mut bad = bytes.clone();
            bad[offset] = value;
            let end = bad.len() - 8;
            let hash = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "offset {offset}");
        }
        assert!(Snapshot::decode(&bytes[..MOTION_SIZE - 1]).is_err());
        saved.area_motion = Default::default();
        let legacy = saved.encode();
        assert_eq!(&legacy[8..12], &31u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&legacy).unwrap(), saved.clone());
        let disabled = sample();
        let extended = disabled.encode_extended(34);
        assert_eq!(
            Snapshot::decode(&extended).unwrap(),
            disabled.clone(),
            "mixed journal legacy worlds retain canonical disabled motion"
        );
    }
    #[test]
    fn area_v31_full_target_timing_rules_and_population_roundtrip_reject_resealed_invalid_context()
    {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_combat::Population,
            practice::{Opponent, Round},
        };
        let id = 0x0106e00b;
        let area = Definition::new(
            Binding {
                scene: 71,
                area_ordinal: 110,
                entity_slot: 6830,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id,
                source_row: 11,
                name: "Fixture".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
        )
        .unwrap();
        let old = sample();
        let mut saved = old.clone();
        saved.area_identity = area.identity();
        saved.area_combat = Population::new(&area);
        saved.practice = Some(Round::for_opponent(Opponent::Area(id), 100));
        assert!(saved
            .practice
            .as_mut()
            .unwrap()
            .attack_with_hands(20, 60, 1));
        for _ in 0..15 {
            saved.practice.as_mut().unwrap().tick_events(true, false);
        }
        assert!(saved
            .magic
            .begin_spell(world_core::magic::Spell::Spark, Some(Opponent::Area(id))));
        // A cast cannot overlap a pending swing; persist the cast separately below.
        saved.practice.as_mut().unwrap().player_swing = None;
        let bytes = saved.encode();
        saved.validate().unwrap();
        assert_eq!(bytes.len(), ENCOUNTER_SIZE);
        assert_eq!(&bytes[8..12], &31u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        for (offset, value) in [
            (8, 30),
            (AREA_SIZE - 4, 1),
            (AREA_SIZE + 8, 0),
            (162, 0),
            (AREA_SIZE + 20, 1),
        ] {
            let mut bad = bytes.clone();
            bad[offset] = value;
            let end = bad.len() - 8;
            let checksum = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&checksum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "offset {offset}");
        }
        assert!(Snapshot::decode(&bytes[..bytes.len() - 1]).is_err());
        assert_eq!(
            Snapshot::decode(&old.encode_extended(31)).unwrap().encode(),
            old.encode()
        );
        let mut missing = saved.clone();
        missing.area_combat = Population::default();
        assert!(missing.validate().is_err());
    }
    #[test]
    fn objective_save32_is_bounded_versioned_and_rejects_resealed_invalid_progress() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_combat::Population,
            area_objective::{Definition as Plan, Progress},
        };
        let area = Definition::new(
            Binding {
                scene: 42,
                area_ordinal: 110,
                entity_slot: 6830,
                entity_source: 91,
                area_source: 92,
            },
            [(0x106e00b, Role::Hostile), (0x106e25a, Role::Interactable)]
                .into_iter()
                .enumerate()
                .map(|(row, (id, role))| Actor {
                    id,
                    source_row: row as u32 + 1,
                    name: format!("Fixture {row}"),
                    home: glam::Vec3::new(row as f32 * 4., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role,
                })
                .collect(),
        )
        .unwrap();
        let def = Plan::new(&area, 0x106e25a, vec![0x106e00b], 2, 75).unwrap();
        let old = sample();
        let mut saved = old.clone();
        saved.area_identity = area.identity();
        saved.area_combat = Population::new(&area);
        saved.area_objective = Progress::new(&def);
        let bytes = saved.encode();
        assert_eq!(bytes.len(), 1816);
        assert_eq!(&bytes[8..12], &32u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        for (offset, value) in [
            (8, 31),
            (1768, 0),
            (1772, 3),
            (1773, 1),
            (1774, 1),
            (1776, 0),
            (1778, 1),
            (1779, 1),
            (1780, 0),
            (1804, 1),
            (1807, 1),
        ] {
            let mut bad = bytes.clone();
            bad[offset] = value;
            let end = bad.len() - 8;
            let checksum = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&checksum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "offset {offset}");
        }
        assert!(Snapshot::decode(&bytes[..1815]).is_err());
        let mut extra = bytes.clone();
        extra.push(0);
        assert!(Snapshot::decode(&extra).is_err());
        saved.area_combat = Population::default();
        assert!(saved.validate().is_err());
        assert_eq!(
            Snapshot::decode(&old.encode_extended(32)).unwrap().encode(),
            old.encode()
        );
    }
    #[test]
    fn windurst_orb_items_cannot_be_saved_without_progress() {
        let mut s = sample();
        assert!(s.validate().is_ok());
        assert!(s
            .data_mut()
            .key_items
            .grant(world_core::key_items::KeyItem::DarkManaOrbFirst));
        assert!(s.validate().is_err());
    }
    pub(crate) fn sample() -> Snapshot {
        Snapshot::new(SnapshotData {
            mixed: Default::default(),
            castle_zvahl_challenge: Default::default(),
            thf: Default::default(),
            support_abilities: Default::default(),
            mnk_toolkit: Default::default(),
            skillchains: Default::default(),
            merit_weapon_skills: Default::default(),
            merit_weapon_skill_book: Default::default(),
            merits: Default::default(),
            general_merits: Default::default(),
            group1_merits: Default::default(),
            artifacts: Default::default(),
            weapon_skill_unlocks: Default::default(),
            area_identity: 0,
            area_combat: Default::default(),
            area_motion: Default::default(),
            area_loot: Default::default(),
            area_shop: Default::default(),
            storage: Default::default(),
            wallet: Default::default(),
            area_objective: Default::default(),
            nation_mission: Default::default(),
            other_nations: Default::default(),
            windurst_experiment: Default::default(),
            windurst_charge: Default::default(),
            fire_witness: Default::default(),
            warp_book: Default::default(),
            wotg: Default::default(),
            abyssea: Default::default(),
            soa: Default::default(),
            titles: Default::default(),
            claimed: Default::default(),
            crafts: Default::default(),
            fishing: Default::default(),
            angling: Default::default(),
            meal: Default::default(),
            conquest: Default::default(),
            roe: Default::default(),
            mog_room: Default::default(),
            side: Default::default(),
            acp: Default::default(),
            post75_abilities: Default::default(),
            job_kit: Default::default(),
            item_uses: Default::default(),
            dynamis: Default::default(),
            amk: Default::default(),
            asa: Default::default(),
            rov: Default::default(),
            assault: Default::default(),
            nyzul: Default::default(),
            weapon_points: Default::default(),
            magic_skills: Default::default(),
            quest_log: Default::default(),
            trust: Default::default(),
            mog_house: Default::default(),
            paladin: Default::default(),
            paladin_rewards: Default::default(),
            dark_knight: Default::default(),
            dark_magic: Default::default(),
            dark_knight_rewards: Default::default(),
            ranger: Default::default(),
            ranger_rewards: Default::default(),
            samurai: Default::default(),
            samurai_rewards: Default::default(),
            pets: Default::default(),
            beastmaster: Default::default(),
            beastmaster_rewards: Default::default(),
            dragoon: Default::default(),
            dragoon_rewards: Default::default(),
            summoner: Default::default(),
            summoner_rewards: Default::default(),
            bard_rewards: Default::default(),
            ninja_shadows: Default::default(),
            ninja_runtime: Default::default(),
            blue_book: Default::default(),
            corsair_roll: Default::default(),
            dancer_state: Default::default(),
            key_items: Default::default(),
            zilart: Default::default(),
            battlefields: Default::default(),
            cop: Default::default(),
            cop_battlefields: Default::default(),
            aht: Default::default(),
            aht_battlefields: Default::default(),
            scholar_state: Default::default(),
            summoner_wards: Default::default(),
            puppetmaster: Default::default(),
            puppetmaster_rewards: Default::default(),
            puppetmaster_effects: Default::default(),
            puppetmaster_triggers: Default::default(),
            puppetmaster_feedback: Default::default(),
            puppetmaster_circuits: Default::default(),
            puppetmaster_damage: Default::default(),
            puppetmaster_toolkit: Default::default(),
            puppetmaster_trial: Default::default(),
            puppetmaster_witness: Default::default(),
            puppetmaster_instance: Default::default(),
            puppetmaster_trial_effects: Default::default(),
            puppetmaster_trial_runtime: Default::default(),
            puppetmaster_stringing: Default::default(),
            puppetmaster_auxiliary: Default::default(),
            puppetmaster_gear_effects: Default::default(),
            bard_knowledge: Default::default(),
            bard_runtime: Default::default(),
            bard_effects: Default::default(),
            bard_tempo: Default::default(),
            ambient: Default::default(),
            pet_effects: Default::default(),
            royal_mission: Default::default(),
            stars: Default::default(),
            qubia_challenge: Default::default(),
            horlais_challenge: Default::default(),
            steal: Default::default(),
            steal_claims: Default::default(),
            special: Default::default(),
            maat: Default::default(),
            item_use: Default::default(),
            medicine: Default::default(),
            kazham: Default::default(),
            rank_seven: Default::default(),
            marauder: Default::default(),
            secret_weapon: Default::default(),
            afflictions: Default::default(),
            field_magic: Default::default(),
            finale: Default::default(),
            fountain: Default::default(),
            lightbringer: Default::default(),
            quests: Default::default(),
            limit_break: Default::default(),
            battle_group: Default::default(),
            battle_magic: Default::default(),
            party_battle: Default::default(),
            zone: 42,
            position: [1.0, 0.0, 2.0],
            motion: Default::default(),
            heading: 0.5,
            walked: 3.0,
            yaw: 0.25,
            pitch: 0.35,
            distance: 6.0,
            journey: world_core::journey::Journey::default(),
            clock: world_core::clock::WorldClock::default(),
            inventory: world_core::inventory::Bag::default(),
            progression: world_core::progression::Progress::default(),
            career: world_core::jobs::Career::default(),
            magic: world_core::magic::Magic::default(),
            real_magic: Default::default(),
            tactical: Default::default(),
            projectile: Default::default(),
            ranged_weapon_skill: Default::default(),
            party_abilities: Default::default(),
            enmity: Default::default(),
            weapon_skills: Default::default(),
            weapon_skill_effects: Default::default(),
            sword_study: Default::default(),
            staff_study: Default::default(),
            dagger_study: Default::default(),
            hand_study: Default::default(),
            poison: Default::default(),
            loot: Default::default(),
            role: world_core::roles::Role::default(),
            health: world_core::health::Health::default(),
            brace: world_core::brace::Brace::default(),
            rival: None,
            practice: None,
        })
    }
    #[test]
    fn nation_mission_save43_preserves_item_and_progress_and_keeps_save42_readable() {
        use world_core::{
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
            nation_mission::{Id, Progress},
        };
        let mut saved = sample();
        saved.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data
                .magic
                .clamp_to_cap(world_core::resources::caps(portable_data.career).mp)
        };
        let old = saved.encode_extended(42);
        assert!(Snapshot::decode(&old).unwrap().nation_mission.is_empty());
        assert!(saved.nation_mission.accept(Id::SmashTheOrcishScouts));
        assert!(saved.inventory.add(Item::OrcishAxe, 1));
        {
            let portable_data = saved.data_mut();
            portable_data
                .nation_mission
                .observe_bag(portable_data.inventory)
        };
        saved.validate().unwrap();
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &43u32.to_le_bytes());
        assert_eq!(bytes.len(), MISSION_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        assert!(std::panic::catch_unwind(|| saved.encode_extended(42)).is_err());
        let mut invalid = bytes.clone();
        invalid[COMPANION_BATTLE_SIZE - 8 + 16] = 255;
        let end = invalid.len() - 8;
        let check = fingerprint(&invalid[..end]);
        invalid[end..].copy_from_slice(&check.to_le_bytes());
        assert!(Snapshot::decode(&invalid).is_err());
        assert!({
            let portable_data = saved.data_mut();
            portable_data
                .nation_mission
                .hand_in_orcish_axe(&mut portable_data.inventory)
        });
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
        assert_eq!(
            Progress::decode(&saved.nation_mission.encode()).unwrap(),
            saved.nation_mission
        );
    }
    #[test]
    fn storage_save39_roundtrips_and_rejects_unknown_content_or_downgrade() {
        use world_core::{
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
        };
        let mut saved = sample();
        saved.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data
                .magic
                .clamp_to_cap(world_core::resources::caps(portable_data.career).mp)
        };
        saved.magic.mana = 0;
        let old = saved.encode();
        assert!({
            let portable_data = saved.data_mut();
            portable_data.storage.transfer(
                &mut portable_data.inventory,
                Item::TrainingSalve,
                2,
                3,
                true,
            )
        });
        saved.validate().unwrap();
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &39u32.to_le_bytes());
        assert_eq!(bytes.len(), STORAGE_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        for at in [8, BATTLE_SIZE - 8, BATTLE_SIZE - 4, BATTLE_SIZE + 7] {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            let end = bad.len() - 8;
            let check = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&check.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "changed byte{at}");
        }
        assert_eq!(Snapshot::decode(&old).unwrap().encode(), old);
        assert!({
            let portable_data = saved.data_mut();
            portable_data.storage.transfer(
                &mut portable_data.inventory,
                Item::TrainingSalve,
                2,
                2,
                false,
            )
        });
        assert!(Snapshot::decode(&saved.encode()).unwrap().storage.enabled());
    }
    #[test]
    fn companion_roster_uses_save42_and_save40_remains_readable() {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
            party::Member,
        };
        let mut saved = sample();
        saved.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        saved.magic.mana = 0;
        saved
            .career
            .recruit_companion(Member::SanDoriaHealer)
            .unwrap();
        saved
            .career
            .invite_companion(Member::SanDoriaHealer)
            .unwrap();
        saved.validate().unwrap();
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &42u32.to_le_bytes());
        assert_eq!(bytes.len(), COMPANION_BATTLE_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let old40 = saved.encode_extended(40);
        assert_eq!(Snapshot::decode(&old40).unwrap(), saved.clone());

        let root = std::env::temp_dir().join(format!(
            "ffxi-party-save-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, saved.zone);
        store.write(saved.clone()).unwrap();
        assert_eq!(store.read().unwrap(), saved.clone());
        fs::remove_dir_all(root).unwrap();

        let mut legacy = saved.clone();
        legacy.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        let old = legacy.encode_extended(39);
        let loaded = Snapshot::decode(&old).unwrap();
        assert!(loaded.career.party().is_empty());
        assert_eq!(loaded.encode_extended(39), old);

        let mut corrupt = bytes;
        corrupt[STORAGE_SIZE - 8] = 3;
        let end = corrupt.len() - 8;
        let checksum = fingerprint(&corrupt[..end]);
        corrupt[end..].copy_from_slice(&checksum.to_le_bytes());
        assert!(Snapshot::decode(&corrupt).is_err());
    }

    #[test]
    fn save42_persists_companion_resources_and_migrates_save40_and_save41() {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
            party::Member,
            practice::{Opponent, Round},
        };
        let mut saved = sample();
        saved.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data
                .magic
                .clamp_to_cap(world_core::resources::caps(portable_data.career).mp)
        };
        saved
            .career
            .recruit_companion(Member::SanDoriaHealer)
            .unwrap();
        saved
            .career
            .invite_companion(Member::SanDoriaHealer)
            .unwrap();
        saved.health.hp = 50;
        let mut round = Round::for_opponent(Opponent::Scout, saved.health.hp);
        assert_eq!(
            round.tick_companion_cure(true, 24, true, 50, 100),
            [true, false]
        );
        assert!(saved.career.begin_healer_companion_cure());
        for _ in 0..43 {
            saved.career.tick_abilities();
            round.tick_companion_cure(true, 16, false, 50, 100);
        }
        saved.practice = Some(round);
        saved.validate().unwrap();
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &42u32.to_le_bytes());
        assert_eq!(bytes.len(), COMPANION_BATTLE_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());

        let before_cast = sample();
        let mut legacy_compatible = before_cast.clone();
        legacy_compatible.career =
            Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        {
            let portable_data = legacy_compatible.data_mut();
            portable_data
                .magic
                .clamp_to_cap(world_core::resources::caps(portable_data.career).mp)
        };
        legacy_compatible
            .career
            .recruit_companion(Member::SanDoriaHealer)
            .unwrap();
        legacy_compatible
            .career
            .invite_companion(Member::SanDoriaHealer)
            .unwrap();
        legacy_compatible.health.hp = 50;
        legacy_compatible.practice = Some(Round::for_opponent(Opponent::Scout, 50));
        legacy_compatible.validate().unwrap();
        let old = legacy_compatible.encode_extended(40);
        assert_eq!(&old[8..12], &40u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&old).unwrap(), legacy_compatible.clone());

        let mut save41 = legacy_compatible.clone();
        let mut old_round = save41.practice.unwrap();
        assert_eq!(
            old_round.tick_companion_cure(true, 24, true, 50, 100),
            [true, false]
        );
        assert!(save41.career.begin_healer_companion_cure());
        for _ in 0..43 {
            save41.career.tick_abilities();
            old_round.tick_companion_cure(true, 16, false, 50, 100);
        }
        save41.practice = Some(old_round);
        let old41 = save41.encode_extended(41);
        assert_eq!(&old41[8..12], &41u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&old41).unwrap(), save41.clone());

        let mut invalid = bytes.clone();
        invalid[PARTY_SIZE - 8] = 3;
        let check = fingerprint(&invalid[..COMPANION_BATTLE_SIZE - 8]);
        invalid[COMPANION_BATTLE_SIZE - 8..].copy_from_slice(&check.to_le_bytes());
        assert!(Snapshot::decode(&invalid).is_err());
    }

    #[test]
    fn gil_save36_is_exact_and_preserves_zero_enabled_policy() {
        let mut saved = sample();
        saved.wallet = saved.wallet.prepare();
        let b = saved.encode();
        assert_eq!(b.len(), 6000);
        assert_eq!(&b[8..12], &36u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&b).unwrap(), saved.clone());
        assert_eq!(&b[5944..5948], b"GIL1");
        for at in [5948, 5952, 5964, 5968] {
            let mut bad = b.clone();
            bad[at] ^= 1;
            let tail = bad.len() - 8;
            let check = fingerprint(&bad[..tail]);
            bad[tail..].copy_from_slice(&check.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
        let mut future = b.clone();
        future[8..12].copy_from_slice(&35u32.to_le_bytes());
        let tail = future.len() - 8;
        let check = fingerprint(&future[..tail]);
        future[tail..].copy_from_slice(&check.to_le_bytes());
        assert!(Snapshot::decode(&future).is_err());
        assert!(!Snapshot::decode(&sample().encode())
            .unwrap()
            .wallet
            .enabled());
    }
    #[test]
    fn valkurm_material_save38_guards_older_versions_preserves_pool_and_validates_world_binding() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_loot::{Drop, Material},
            inventory::Item,
        };
        let area = Definition::new(
            Binding {
                scene: 42,
                area_ordinal: 110,
                entity_slot: 6830,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: 17,
                source_row: 1,
                name: "Fixture".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
        )
        .unwrap();
        let def = world_core::area_loot::Definition::new(
            &area,
            vec![Drop {
                actor: 17,
                material: Material::LizardSkin,
                count: 1,
            }],
        )
        .unwrap();
        let mut saved = sample();
        saved.area_identity = area.identity();
        saved.area_combat = world_core::area_combat::Population::new(&area);
        saved.area_loot = world_core::area_loot::Binding::new(&def);
        saved.loot = saved.loot.prepare_valkurm(0).unwrap();
        assert!(saved.inventory.add(Item::LizardSkin, 1));
        let bytes = saved.encode();
        assert_eq!(bytes.len(), 6016);
        assert_eq!(&bytes[8..12], &38u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let mut future = saved.encode_extended(34);
        assert!(Snapshot::decode(&future).is_err());
        // Even an empty material pool is future data in the old exact extent.
        assert!(saved.inventory.remove(Item::LizardSkin, 1));
        future = saved.encode_extended(34);
        assert!(Snapshot::decode(&future).is_err());
        for at in [5920, 5924, 5928, 5936] {
            let mut bad = bytes.clone();
            bad[at] ^= 255;
            if at == 5936 {
                bad[5936..5944].fill(0);
            }
            let end = bad.len() - 8;
            let checksum = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&checksum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "offset{at}");
        }
        let mut disabled = sample();
        let old = disabled.encode();
        assert_eq!(Snapshot::decode(&old).unwrap().encode(), old);
        assert_eq!(
            Snapshot::decode(&disabled.encode_extended(35)).unwrap(),
            disabled.clone()
        );
        disabled.loot = disabled.loot.prepare_materials(0).unwrap();
        assert_eq!(
            Snapshot::decode(&disabled.encode()).unwrap(),
            disabled.clone()
        );
        let mut bad = saved.clone();
        bad.loot = world_core::loot::Pool::start();
        assert!(bad.validate().is_err());
        let mut bad = saved.clone();
        bad.area_identity = 0;
        assert!(bad.validate().is_err());
    }
    #[test]
    fn falling_v25_preserves_airborne_state_and_imports_grounded_legacy() {
        use world_core::falling::Motion;
        let old = sample();
        assert_eq!(
            Snapshot::decode(&old.encode()).unwrap().motion,
            Motion::Grounded
        );
        let mut saved = old.clone();
        saved.position[1] = -2.;
        saved.motion = Motion::Falling {
            origin: glam::Vec3::new(1., 0., 2.),
            velocity: -9.,
            ticks: 30,
        };
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &25u32.to_le_bytes());
        assert_eq!(bytes.len(), FALL_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        for at in [MAX_SIZE - 8, MAX_SIZE - 4, MAX_SIZE + 4, FALL_SIZE - 12] {
            let mut bad = bytes.clone();
            bad[at] ^= 4;
            let check_at = bad.len() - 8;
            let sum = fingerprint(&bad[..check_at]);
            bad[check_at..].copy_from_slice(&sum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
        let mut downgraded = bytes;
        downgraded[8..12].copy_from_slice(&24u32.to_le_bytes());
        let check_at = downgraded.len() - 8;
        let sum = fingerprint(&downgraded[..check_at]);
        downgraded[check_at..].copy_from_slice(&sum.to_le_bytes());
        assert!(Snapshot::decode(&downgraded).is_err());
    }
    #[test]
    fn enemy_loot_v24_keeps_pending_and_rejects_corrupt_or_downgraded_record() {
        let mut saved = sample();
        saved.progression.wins = 1;
        let mut loot = world_core::loot::Pool::start().encode();
        loot[16..20]
            .copy_from_slice(&(world_core::inventory::Item::TrainingSalve as u32).to_le_bytes());
        loot[20..22].copy_from_slice(&1u16.to_le_bytes());
        saved.loot = world_core::loot::Pool::decode(&loot, 1).unwrap();
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &24u32.to_le_bytes());
        assert_eq!(bytes.len(), MAX_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let mut forged = bytes.clone();
        forged[8..12].copy_from_slice(&23u32.to_le_bytes());
        let end = forged.len() - 8;
        let hash = fingerprint(&forged[..end]);
        forged[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Snapshot::decode(&forged).is_err());
        let mut forged = bytes;
        forged[504] ^= 1;
        let end = forged.len() - 8;
        let hash = fingerprint(&forged[..end]);
        forged[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Snapshot::decode(&forged).is_err());
        let old = saved.encode_extended(14);
        assert!(!Snapshot::decode(&old).unwrap().loot.enabled());
    }
    #[test]
    fn timing_v23_preserves_pending_and_recovery_rejects_legacy_and_forgery() {
        use world_core::{
            inventory::Item,
            jobs::{Career, Job},
            practice::Round,
        };
        let mut saved = sample();
        saved.career = Career::start_timed(Job::Warrior).unwrap();
        saved.magic.clamp_to_cap(0);
        saved.inventory.add(Item::OnionSword, 1);
        saved.inventory.weapon = Some(Item::OnionSword);
        let mut round = Round::default();
        assert!(round.attack_with_timing(29, 228));
        for _ in 0..14 {
            round.tick_events(true, false);
        }
        saved.practice = Some(round);
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &23u32.to_le_bytes());
        assert_eq!(bytes.len(), STUDY_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        assert!(Snapshot::decode(&saved.encode_extended(22)).is_err());
        let mut forged = bytes.clone();
        forged[158..160].copy_from_slice(&231u16.to_le_bytes());
        let end = forged.len() - 8;
        let sum = fingerprint(&forged[..end]);
        forged[end..].copy_from_slice(&sum.to_le_bytes());
        assert!(Snapshot::decode(&forged).is_err());
        for _ in 0..16 {
            round.tick_events(true, false);
        }
        saved.practice = Some(round);
        saved.inventory.weapon = None;
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
    }
    #[test]
    fn sword_v22_retains_learning_and_rejects_resealed_future_rules() {
        let mut saved = sample();
        saved.career =
            world_core::jobs::Career::start_equipped(world_core::jobs::Job::Warrior).unwrap();
        saved.magic.clamp_to_cap(0);
        let mut tp = [0u8; 16];
        tp[..4].copy_from_slice(b"TPC1");
        tp[4..6].copy_from_slice(&1200u16.to_le_bytes());
        tp[8..].copy_from_slice(&world_core::tactical::identity().to_le_bytes());
        saved.tactical = world_core::tactical::Tactical::decode(&tp).unwrap();
        let mut study = [0u8; 16];
        study[..4].copy_from_slice(b"SWP1");
        study[4..6].copy_from_slice(&5u16.to_le_bytes());
        study[8..].copy_from_slice(&world_core::sword_study::identity().to_le_bytes());
        saved.sword_study = world_core::sword_study::Study::decode(&study).unwrap();
        let bytes = saved.encode();
        assert_eq!(bytes.len(), 504);
        assert_eq!(&bytes[8..12], &22u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        for at in [480, 484, 486, 488] {
            let mut bad = bytes.clone();
            bad[at] = 255;
            let check = fingerprint(&bad[..496]);
            bad[496..].copy_from_slice(&check.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
        let mut down = bytes.clone();
        down[8..12].copy_from_slice(&21u32.to_le_bytes());
        let check = fingerprint(&down[..496]);
        down[496..].copy_from_slice(&check.to_le_bytes());
        assert!(Snapshot::decode(&down).is_err());
        let mut old = saved.clone();
        old.sword_study = Default::default();
        assert_eq!(old.encode().len(), 488);
        assert!(!Snapshot::decode(&old.encode())
            .unwrap()
            .sword_study
            .enabled());
        let mut bad = saved.clone();
        bad.tactical = Default::default();
        assert!(bad.validate().is_err());
    }

    #[test]
    fn dagger_v27_preserves_partial_poison_and_rejects_future_contexts() {
        let mut saved = sample();
        saved.career =
            world_core::jobs::Career::start_equipped(world_core::jobs::Job::Thief).unwrap();
        saved.magic.mana = 0;
        saved.tactical = world_core::tactical::Tactical::start(saved.career).unwrap();
        let mut study = world_core::dagger_study::Study::start(saved.tactical, saved.career)
            .unwrap()
            .encode();
        study[4..6].copy_from_slice(&5u16.to_le_bytes());
        saved.dagger_study = world_core::dagger_study::Study::decode(&study).unwrap();
        saved.practice = Some(world_core::practice::Round::default());
        let mut poison = [0u8; 32];
        poison[..4].copy_from_slice(b"PSN1");
        poison[6..8].copy_from_slice(&241u16.to_le_bytes());
        poison[8..10].copy_from_slice(&119u16.to_le_bytes());
        poison[16..24].copy_from_slice(&world_core::poison::identity().to_le_bytes());
        saved.poison = world_core::poison::Poison::decode(&poison).unwrap();
        saved.validate().unwrap();
        let bytes = saved.encode();
        assert_eq!(bytes.len(), 704);
        assert_eq!(&bytes[8..12], &27u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        for at in [648, 652, 654, 656, 664, 668, 671, 673, 674, 680, 688, 695] {
            let mut bad = bytes.clone();
            bad[at] ^= 255;
            let check = fingerprint(&bad[..696]);
            bad[696..].copy_from_slice(&check.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "resealed byte {at}");
        }
        for version in [14u32, 21, 25, 26] {
            let mut bad = bytes.clone();
            bad[8..12].copy_from_slice(&version.to_le_bytes());
            let check = fingerprint(&bad[..696]);
            bad[696..].copy_from_slice(&check.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
        let mut bad = saved.clone();
        bad.practice = None;
        assert!(bad.validate().is_err());
        let mut bad = saved.clone();
        bad.dagger_study = Default::default();
        assert!(bad.validate().is_err());
        let mut bad = saved.clone();
        bad.tactical = Default::default();
        assert!(bad.validate().is_err());
        let mut old = saved.clone();
        old.dagger_study = Default::default();
        old.poison = Default::default();
        old.practice = None;
        let legacy = old.encode();
        assert_eq!(legacy.len(), 488);
        let imported = Snapshot::decode(&legacy).unwrap();
        assert!(!imported.dagger_study.enabled());
        assert!(imported.poison.effect().is_none());
        // A future poison notice cannot be smuggled into a resealed earlier save.
        let mut forged = legacy;
        forged[136..168].copy_from_slice(&world_core::practice::Round::encode_saved(Some(
            world_core::practice::Round::default(),
        )));
        forged[154..156].copy_from_slice(&31u16.to_le_bytes());
        let end = forged.len() - 8;
        let check = fingerprint(&forged[..end]);
        forged[end..].copy_from_slice(&check.to_le_bytes());
        assert!(Snapshot::decode(&forged).is_err());
    }

    #[test]
    fn staff_v26_retains_learning_and_rejects_resealed_future_rules() {
        let mut saved = sample();
        saved.career =
            world_core::jobs::Career::start_equipped(world_core::jobs::Job::BlackMage).unwrap();
        let mut tp = [0u8; 16];
        tp[..4].copy_from_slice(b"TPC1");
        tp[4..6].copy_from_slice(&1200u16.to_le_bytes());
        tp[8..].copy_from_slice(&world_core::tactical::identity().to_le_bytes());
        saved.tactical = world_core::tactical::Tactical::decode(&tp).unwrap();
        let mut study = [0u8; 16];
        study[..4].copy_from_slice(b"STP1");
        study[4..6].copy_from_slice(&5u16.to_le_bytes());
        study[8..].copy_from_slice(&world_core::staff_study::identity().to_le_bytes());
        saved.staff_study = world_core::staff_study::Study::decode(&study).unwrap();
        let bytes = saved.encode();
        assert_eq!(bytes.len(), STAFF_SIZE);
        assert_eq!(&bytes[8..12], &26u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        for at in [FALL_SIZE - 8, FALL_SIZE - 4, FALL_SIZE - 2, FALL_SIZE] {
            let mut bad = bytes.clone();
            bad[at] = 255;
            let check = fingerprint(&bad[..STAFF_SIZE - 8]);
            bad[STAFF_SIZE - 8..].copy_from_slice(&check.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
        let mut down = bytes.clone();
        down[8..12].copy_from_slice(&25u32.to_le_bytes());
        let check = fingerprint(&down[..STAFF_SIZE - 8]);
        down[STAFF_SIZE - 8..].copy_from_slice(&check.to_le_bytes());
        assert!(Snapshot::decode(&down).is_err());
        let mut old = saved.clone();
        old.staff_study = Default::default();
        assert_eq!(old.encode().len(), 488);
        assert!(!Snapshot::decode(&old.encode())
            .unwrap()
            .staff_study
            .enabled());
        let mut bad = saved.clone();
        bad.tactical = Default::default();
        assert!(bad.validate().is_err());
    }

    #[test]
    fn tactical_v21_roundtrip_and_resealed_corruption() {
        let mut saved = sample();
        saved.career =
            world_core::jobs::Career::start_equipped(world_core::jobs::Job::Warrior).unwrap();
        saved.magic.clamp_to_cap(0);
        let mut tp = [0u8; 16];
        tp[..4].copy_from_slice(b"TPC1");
        tp[4..6].copy_from_slice(&1250u16.to_le_bytes());
        tp[8..].copy_from_slice(&world_core::tactical::identity().to_le_bytes());
        saved.tactical = world_core::tactical::Tactical::decode(&tp).unwrap();
        let bytes = saved.encode();
        assert_eq!(bytes.len(), 488);
        assert_eq!(&bytes[8..12], &21u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        for at in [464, 469, 470, 472] {
            let mut bad = bytes.clone();
            bad[at] = 255;
            let check = fingerprint(&bad[..480]);
            bad[480..].copy_from_slice(&check.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
        let mut down = bytes.clone();
        down[8..12].copy_from_slice(&20u32.to_le_bytes());
        let check = fingerprint(&down[..480]);
        down[480..].copy_from_slice(&check.to_le_bytes());
        assert!(Snapshot::decode(&down).is_err());
        let mut legacy = saved.clone();
        legacy.tactical = Default::default();
        let loaded = Snapshot::decode(&legacy.encode()).unwrap();
        assert!(!loaded.tactical.enabled());
        assert_eq!(legacy.encode().len(), 472);
        let mut bad = saved.clone();
        bad.health.hp = 0;
        assert!(bad.validate().is_err());
    }

    #[test]
    fn hunt_reward_v20_retains_owned_item_and_rejects_version_and_career_smuggling() {
        use world_core::{
            inventory::Item,
            jobs::{Career, ChangeContext, Job},
            journey::Journey,
        };
        let mut saved = sample();
        saved.career = Career::start_equipped(Job::Monk).unwrap();
        saved.magic.clamp_to_cap(0);
        saved.journey = Journey::ForestCleared;
        saved.rival = Some(world_core::rival::Rival::new(glam::Vec3::ZERO).record);
        saved.progression = world_core::progression::Progress { wins: 1 };
        assert!({
            let portable_data = saved.data_mut();
            world_core::equipment_upgrades::claim(
                &mut portable_data.career,
                &mut portable_data.inventory,
                ChangeContext {
                    alive: true,
                    at_job_change_location: true,
                    ..Default::default()
                },
                portable_data.journey,
            )
        }
        .unwrap());
        assert!({
            let portable_data = saved.data_mut();
            portable_data
                .inventory
                .equip(Some(Item::AshStaff), portable_data.career)
        });
        saved.validate().unwrap();
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &20u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        for version in [18u32, 19] {
            let mut bad = bytes.clone();
            bad[8..12].copy_from_slice(&version.to_le_bytes());
            let at = bad.len() - 8;
            let hash = fingerprint(&bad[..at]);
            bad[at..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
        for equipped in [true, false] {
            let mut bad = bytes.clone();
            bad[248..432].copy_from_slice(
                &Career::start_equipped(Job::Monk)
                    .unwrap()
                    .encode(world_core::job_content::real_spell_rules().unwrap())
                    .unwrap(),
            );
            if !equipped {
                bad[128..132].fill(0);
            }
            let at = bad.len() - 8;
            let hash = fingerprint(&bad[..at]);
            bad[at..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
    }
    #[test]
    fn equipment_v19_roundtrip_and_downgrade_smuggling_are_rejected() {
        use world_core::{
            inventory::Item,
            jobs::{Career, Job},
        };
        let mut saved = sample();
        saved.career = Career::start_equipped(Job::Warrior).unwrap();
        saved.magic.clamp_to_cap(0);
        assert!(saved.inventory.add(Item::OnionSword, 1));
        assert!({
            let portable_data = saved.data_mut();
            portable_data
                .inventory
                .equip(Some(Item::OnionSword), portable_data.career)
        });
        saved.validate().unwrap();
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &19u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let checksum = |b: &mut Vec<u8>| {
            let at = b.len() - 8;
            let hash = fingerprint(&b[..at]);
            b[at..].copy_from_slice(&hash.to_le_bytes());
        };
        let mut downgrade = bytes.clone();
        downgrade[8..12].copy_from_slice(&18u32.to_le_bytes());
        checksum(&mut downgrade);
        assert!(Snapshot::decode(&downgrade).is_err());
        let mut old_career = bytes.clone();
        old_career[248..432].copy_from_slice(
            &Career::start_real_cast(Job::Warrior)
                .unwrap()
                .encode(world_core::job_content::real_spell_rules().unwrap())
                .unwrap(),
        );
        checksum(&mut old_career);
        assert!(Snapshot::decode(&old_career).is_err());
        let mut unowned = bytes;
        unowned[128..132].copy_from_slice(&(Item::BronzeSword as u32).to_le_bytes());
        checksum(&mut unowned);
        assert!(Snapshot::decode(&unowned).is_err());
    }
    #[test]
    fn real_cast_v18_disk_resume_pending_and_independent_recasts() {
        use world_core::{
            jobs::{Career, Job, SpellId},
            spellbook::Spell,
        };
        let rules = world_core::job_content::real_spell_rules().unwrap();
        let mut saved = sample();
        saved.career = Career::start_real(Job::RedMage).unwrap();
        saved.career.award(500, rules).unwrap();
        for spell in Spell::ALL {
            saved
                .career
                .learn(SpellId::new(spell as u16).unwrap(), rules)
                .unwrap();
        }
        saved.health.hp = 75;
        assert!({
            let portable_data = saved.data_mut();
            portable_data.real_magic.begin(
                Spell::Cure,
                None,
                portable_data.career,
                &mut portable_data.magic.mana,
            )
        }
        .unwrap());
        let root = std::env::temp_dir().join(format!(
            "ffxi-real-cast-save-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, saved.zone);
        for _ in 0..Spell::Cure.definition().casting_ticks {
            saved.real_magic.advance_tick().unwrap();
        }
        assert_eq!(
            saved.real_magic.event(),
            world_core::real_magic::Event::Pending
        );
        let bytes = saved.encode();
        assert_eq!(bytes.len(), REAL_SIZE);
        assert_eq!(&bytes[8..12], &18u32.to_le_bytes());
        store.write(saved.clone()).unwrap();
        let mut resumed = store.read().unwrap();
        assert_eq!(resumed, saved.clone());
        assert!(resumed.real_magic.resolve(true).unwrap());
        assert!(!resumed.real_magic.resolve(true).unwrap());
        assert!(resumed.real_magic.remaining(Spell::Cure) > 0);
        resumed.real_magic.cooldowns.start(Spell::Stone);
        store.write(resumed.clone()).unwrap();
        assert_eq!(store.read().unwrap(), resumed);
        for at in [432, 436, 448, 452, 454, 456, 457, 458, 460] {
            let mut bad = bytes.clone();
            bad[at] ^= 255;
            let end = bad.len() - 8;
            let check = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&check.to_le_bytes());
            assert!(
                Snapshot::decode(&bad).is_err(),
                "accepted corrupt real field {at}"
            );
        }
        let mut downgraded = bytes[..MANAFONT_SIZE].to_vec();
        downgraded[8..12].copy_from_slice(&17u32.to_le_bytes());
        let end = downgraded.len() - 8;
        let check = fingerprint(&downgraded[..end]);
        downgraded[end..].copy_from_slice(&check.to_le_bytes());
        assert!(Snapshot::decode(&downgraded).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn real_free_stone_pending_snapshot_requires_target_and_authorization() {
        use world_core::{
            jobs::{Career, Job, SpellId},
            practice::{Opponent, Round},
            spellbook::Spell,
        };
        let rules = world_core::job_content::real_spell_rules().unwrap();
        let mut saved = sample();
        saved.career = Career::start_real(Job::BlackMage).unwrap();
        saved
            .career
            .learn(SpellId::new(Spell::Stone as u16).unwrap(), rules)
            .unwrap();
        assert!(saved.career.begin_manafont());
        for _ in 0..3599 {
            saved.career.tick_abilities();
        }
        saved.magic.mana = 0;
        saved.practice = Some(Round::for_opponent(Opponent::Scout, 100));
        assert!({
            let portable_data = saved.data_mut();
            portable_data.real_magic.begin(
                Spell::Stone,
                Some(Opponent::Scout),
                portable_data.career,
                &mut portable_data.magic.mana,
            )
        }
        .unwrap());
        for _ in 0..Spell::Stone.definition().casting_ticks {
            saved.career.tick_abilities();
            saved.real_magic.advance_tick().unwrap();
        }
        assert_eq!(saved.career.manafont_remaining(), 0);
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
        let mut wrong = saved.clone();
        wrong.practice = None;
        assert!(wrong.validate().is_err());
        wrong = saved.clone();
        wrong.career = Career::start_real(Job::BlackMage).unwrap();
        wrong
            .career
            .learn(SpellId::new(Spell::Stone as u16).unwrap(), rules)
            .unwrap();
        assert!(wrong.validate().is_err());
        wrong = saved.clone();
        wrong.health.resting = Some(1);
        assert!(wrong.validate().is_err());
    }

    #[test]
    fn real_scroll_v18_storage_learning_and_legacy_smuggling_rejection() {
        use world_core::{
            inventory::Item,
            jobs::{Career, Job},
            spellbook::Scroll,
        };
        let mut saved = sample();
        saved.career = Career::start_real(Job::WhiteMage).unwrap();
        assert!(saved.inventory.add(Item::CureScroll, 2));
        assert!(saved.inventory.add(Item::StoneScroll, 1));
        assert!(saved.inventory.add(Item::HealingPrimer, 1));
        let root = std::env::temp_dir().join(format!(
            "ffxi-real-scroll-save-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, saved.zone);
        store.write(saved.clone()).unwrap();
        let mut loaded = store.read().unwrap();
        assert_eq!(loaded, saved.clone());
        assert!({
            let portable_data = loaded.data_mut();
            portable_data.inventory.learn_real_scroll(
                &mut portable_data.career,
                Scroll::Cure,
                portable_data.journey,
            )
        }
        .unwrap());
        store.write(loaded.clone()).unwrap();
        assert_eq!(store.read().unwrap(), loaded);
        assert_eq!(loaded.inventory.count(Item::CureScroll), 1);
        assert_eq!(loaded.inventory.count(Item::StoneScroll), 1);
        assert_eq!(loaded.inventory.count(Item::HealingPrimer), 1);
        let committed = fs::read(&store.path).unwrap();
        let mut old = loaded;
        old.career = Career::start(
            Job::WhiteMage,
            world_core::job_content::prototype().unwrap(),
        );
        assert!(store.write(old.clone()).is_err());
        assert_eq!(fs::read(&store.path).unwrap(), committed);
        // Recompute checksums: these failures must be version/context failures.
        for version in [14, 15, 16, 17] {
            let mut bytes = old.encode_extended(version);
            let end = bytes.len() - 8;
            let check = fingerprint(&bytes[..end]);
            bytes[end..].copy_from_slice(&check.to_le_bytes());
            assert!(Snapshot::decode(&bytes).is_err());
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn starter_scroll_storage_uses_v15_and_rejects_legacy_item_smuggling() {
        use world_core::inventory::Item;
        let legacy = sample().encode();
        assert_eq!(legacy.len(), SIZE);
        let mut saved = sample();
        assert!(saved.inventory.add(Item::HealingPrimer, 1));
        assert!(saved.inventory.add(Item::ElementalPrimer, 2));
        let bytes = saved.encode();
        assert_eq!(bytes.len(), CAREER_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let mut bad = bytes[..248].to_vec();
        bad[8..12].copy_from_slice(&14u32.to_le_bytes());
        bad.extend(fingerprint(&bad).to_le_bytes());
        assert!(Snapshot::decode(&bad).is_err());
        assert_eq!(Snapshot::decode(&legacy).unwrap().encode(), legacy.clone());
    }

    #[test]
    fn benediction_recast_roundtrips_v15_v16_and_rejects_damaged_career_fields() {
        let rules = world_core::job_content::prototype().unwrap();
        let mut saved = sample();
        saved.career = resource_career(world_core::jobs::Job::WhiteMage, rules);
        assert!(saved.career.begin_benediction());
        saved.career.tick_abilities();
        for mode in [
            world_core::health::RestMode::HpOnly,
            world_core::health::RestMode::HpMp,
        ] {
            saved.health.rest_mode = mode;
            let bytes = saved.encode();
            assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
            assert_eq!(Snapshot::decode(&bytes).unwrap().encode(), bytes);
            let mut bad = bytes.clone();
            bad[253..256].copy_from_slice(
                &(world_core::job_content::BENEDICTION_RECAST + 1).to_le_bytes()[..3],
            );
            let end = bad.len() - 8;
            let check = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&check.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
    }

    #[test]
    fn schema5_resources_round_trip_above_legacy_caps_and_reject_invalid_bounds() {
        use world_core::{
            jobs::Job,
            practice::Round,
            resources::{caps, Caps},
        };
        let rules = world_core::job_content::prototype().unwrap();
        let mut saved = sample();
        saved.career = resource_career(Job::WhiteMage, rules);
        saved.career.award(100, rules).unwrap();
        assert_eq!(caps(saved.career), Caps { hp: 104, mp: 43 });
        saved.health.hp = 103;
        saved.magic.mana = 42;
        saved.practice = Some(Round::for_opponent(
            world_core::practice::Opponent::Scout,
            103,
        ));
        let bytes = saved.encode();
        assert_eq!(bytes.len(), CAREER_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        assert_eq!(Snapshot::decode(&bytes).unwrap().encode(), bytes);
        // Recompute checksums: reject context, not merely damaged bytes.
        for (at, value) in [(208, 105u16), (184, 44), (140, 105)] {
            let mut bad = bytes.clone();
            bad[at..at + 2].copy_from_slice(&value.to_le_bytes());
            let end = bad.len() - 8;
            let sum = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&sum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
        let mut old = bytes.clone();
        old[248..252].copy_from_slice(&4u32.to_le_bytes());
        old[416..424].copy_from_slice(&world_core::job_content::ability_identity().to_le_bytes());
        let end = old.len() - 8;
        let sum = fingerprint(&old[..end]);
        old[end..].copy_from_slice(&sum.to_le_bytes());
        assert!(
            Snapshot::decode(&old).is_err(),
            "legacy schema accepted elevated resources"
        );
        saved.health.hp = 104;
        saved.health.rest_mode = world_core::health::RestMode::HpMp;
        saved.health.resting = Some(119);
        saved.practice = None;
        let bytes = saved.encode();
        assert_eq!(bytes[8..12], 16u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
    }

    #[test]
    fn schema2_training_actions_import_exactly_and_schema3_rejects_active_actions() {
        use world_core::{
            jobs::{Career, Job},
            magic::Magic,
            roles::Role,
        };
        let rules = world_core::job_content::prototype().unwrap();
        let modern = resource_career(Job::BlackMage, rules);
        let mut record = modern.encode(rules).unwrap();
        record.truncate(world_core::jobs::RECORD_SIZE);
        record[..4].copy_from_slice(&2u32.to_le_bytes());
        record[168..176].copy_from_slice(&world_core::job_content::combat_identity().to_le_bytes());
        let old = Career::decode(&record, rules).unwrap();
        let mut saved = sample();
        saved.career = old;
        saved.health.hp = 60;
        assert!(saved.magic.begin());
        let bytes = saved.encode();
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        assert_eq!(Snapshot::decode(&bytes).unwrap().encode(), bytes);
        let mut upgraded = saved.clone();
        upgraded.career = modern;
        assert!(Snapshot::decode(&upgraded.encode()).is_err());
        upgraded.magic.interrupt();
        assert_eq!(
            Snapshot::decode(&upgraded.encode()).unwrap(),
            upgraded.clone()
        );

        saved.magic = Magic::default();
        saved.role = Role::Guard;
        let mut round = world_core::practice::Round::default();
        round.player_hp = 60;
        saved.practice = Some(round);
        assert!(saved.brace.begin());
        let bytes = saved.encode();
        assert_eq!(Snapshot::decode(&bytes).unwrap().encode(), bytes);
        saved.career = modern;
        assert!(Snapshot::decode(&saved.encode()).is_err());
    }

    #[test]
    fn recovery_v16_roundtrips_full_hp_rest_and_older_versions_reject_mode() {
        let mut saved = sample();
        saved.health.rest_mode = world_core::health::RestMode::HpMp;
        saved.health.resting = Some(119);
        saved.magic.mana = 37;
        let bytes = saved.encode();
        assert_eq!(bytes.len(), CAREER_SIZE);
        assert_eq!(&bytes[8..12], &16u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        for version in [15u32, 17] {
            let mut bad = bytes.clone();
            bad[8..12].copy_from_slice(&version.to_le_bytes());
            let end = bad.len() - 8;
            let checksum = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&checksum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
        let mut full = saved.clone();
        full.magic.mana = 40;
        assert!(Snapshot::decode(&full.encode()).is_err());
        let mut unknown = bytes;
        unknown[212..214].copy_from_slice(&2u16.to_le_bytes());
        let end = unknown.len() - 8;
        let checksum = fingerprint(&unknown[..end]);
        unknown[end..].copy_from_slice(&checksum.to_le_bytes());
        assert!(Snapshot::decode(&unknown).is_err());
    }

    #[test]
    fn career_v15_preserves_v14_payload_and_rejects_damaged_extension() {
        use world_core::jobs::{Career, Job, SpellId};
        let rules = world_core::job_content::prototype().unwrap();
        let mut saved = sample();
        let legacy = saved.encode();
        saved.career = resource_career(Job::WhiteMage, rules);
        saved.career.award(250, rules).unwrap();
        saved
            .career
            .learn(
                SpellId::new(world_core::job_content::STARTER_HEALING).unwrap(),
                rules,
            )
            .unwrap();
        let bytes = saved.encode();
        assert_eq!(bytes.len(), CAREER_SIZE);
        assert_eq!(&bytes[12..248], &legacy[12..248]);
        assert_eq!(&bytes[8..12], &15u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        assert_eq!(Snapshot::decode(&legacy).unwrap().career, Career::default());
        assert_eq!(Snapshot::decode(&legacy).unwrap().encode(), legacy);
        for at in [248, 252, 255, 256, 288, 416, 423] {
            let mut bad = bytes.clone();
            bad[at] ^= 255;
            let check = fingerprint(&bad[..CAREER_SIZE - 8]);
            bad[CAREER_SIZE - 8..].copy_from_slice(&check.to_le_bytes());
            assert!(
                Snapshot::decode(&bad).is_err(),
                "accepted invalid career field{at}"
            );
        }
        for length in 0..CAREER_SIZE {
            assert!(Snapshot::decode(&bytes[..length]).is_err());
        }
        assert!(Snapshot::decode(&[0; CAREER_SIZE + 1]).is_err());
        let mut wrong_size = bytes;
        wrong_size[8..12].copy_from_slice(&14u32.to_le_bytes());
        let check = fingerprint(&wrong_size[..CAREER_SIZE - 8]);
        wrong_size[CAREER_SIZE - 8..].copy_from_slice(&check.to_le_bytes());
        assert!(Snapshot::decode(&wrong_size).is_err());
    }

    #[test]
    fn rival_v11_roundtrip_v10_import_and_forged_context_rejection() {
        use world_core::{
            practice::{Opponent, Round},
            rival::{Phase, Record},
        };
        let mut saved = sample();
        let record = Record {
            position: glam::Vec3::new(4., 0., 8.),
            heading: 0.,
            walked: 2.,
            phase: Phase::Patrol,
            timer: 0,
            waypoint: 1,
        };
        saved.rival = Some(record);
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
        let mut old = saved.encode()[..216].to_vec();
        old[8..12].copy_from_slice(&10u32.to_le_bytes());
        old.extend(fingerprint(&old).to_le_bytes());
        assert!(Snapshot::decode(&old).unwrap().rival.is_none());
        saved.practice = Some(Round::for_opponent(Opponent::Rival, 100));
        assert!(saved.validate().is_err());
        saved.rival.as_mut().unwrap().phase = Phase::Engaged;
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
        for (at, value) in [(216, 2u16), (218, 4), (220, 1), (222, 2), (244, 1)] {
            let mut bad = saved.encode();
            bad[at..at + 2].copy_from_slice(&value.to_le_bytes());
            let checksum = fingerprint(&bad[..248]);
            bad[248..].copy_from_slice(&checksum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
        let mut legacy = saved.encode()[..216].to_vec();
        legacy[8..12].copy_from_slice(&10u32.to_le_bytes());
        legacy.extend(fingerprint(&legacy).to_le_bytes());
        assert!(Snapshot::decode(&legacy).is_err()); // old reserved bytes cannot encode Rival
    }

    #[test]
    fn health_v10_rest_roundtrip_v9_injury_import_and_forged_records() {
        let mut saved = sample();
        saved.health = world_core::health::Health {
            hp: 42,
            resting: Some(119),
            rest_mode: world_core::health::RestMode::HpOnly,
        };
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
        for (at, value) in [(208, 101u16), (210, 60_000), (212, 1)] {
            let mut bad = saved.encode();
            bad[at..at + 2].copy_from_slice(&value.to_le_bytes());
            let checksum = fingerprint(&bad[..248]);
            bad[248..].copy_from_slice(&checksum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
        saved.health.resting = None;
        let mut round = world_core::practice::Round::default();
        round.player_hp = 42;
        saved.practice = Some(round);
        let mut old = saved.encode()[..208].to_vec();
        old[8..12].copy_from_slice(&9u32.to_le_bytes());
        old.extend(fingerprint(&old).to_le_bytes());
        assert_eq!(Snapshot::decode(&old).unwrap(), saved.clone());
        saved.health.hp = 43;
        assert!(saved.validate().is_err());
        saved.health.hp = 42;
        // A rest may be under way in a fight, never with a swing.
        saved.health.resting = Some(0);
        saved.validate().unwrap();
        saved.practice.as_mut().unwrap().player_swing = Some(1);
        assert!(saved.validate().is_err());
        saved.practice = None;
        saved.health.resting = None;
        assert!(saved.magic.begin());
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
    }

    #[test]
    fn role_v9_roundtrip_v8_import_and_forged_role_rejection() {
        use world_core::roles::Role;
        let mut saved = sample();
        saved.role = Role::Guard;
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
        let mut old = saved.encode()[..200].to_vec();
        old[8..12].copy_from_slice(&8u32.to_le_bytes());
        old.extend(fingerprint(&old).to_le_bytes());
        assert_eq!(Snapshot::decode(&old).unwrap().role, Role::Medic);
        for (at, value) in [(200, 0u32), (200, 3), (200, u32::MAX), (204, 1)] {
            let mut forged = saved.encode();
            forged[at..at + 4].copy_from_slice(&value.to_le_bytes());
            let checksum = fingerprint(&forged[..248]);
            forged[248..].copy_from_slice(&checksum.to_le_bytes());
            assert!(Snapshot::decode(&forged).is_err());
        }
        let mut round = world_core::practice::Round::default();
        round.player_hp = 88;
        saved.practice = Some(round);
        saved.health.hp = round.player_hp;
        assert!(saved.magic.begin());
        assert!(saved.validate().is_err());
        saved.role = Role::Medic;
        assert!(saved.validate().is_ok());
        saved.magic.interrupt();
        saved.practice.as_mut().unwrap().attack_with_damage(25);
        saved.role = Role::Guard;
        assert!(saved.validate().is_ok());
        saved.role = Role::Medic;
        assert!(saved.validate().is_err());
    }

    #[test]
    fn legacy_career_v15_preserves_swing_bytes_and_unknown_combat_rules_reject() {
        use world_core::{
            inventory::Item,
            jobs::{Career, Job},
            practice::Round,
        };
        let rules = world_core::job_content::prototype().unwrap();
        let mut record = resource_career(Job::WhiteMage, rules)
            .encode(rules)
            .unwrap();
        record.truncate(world_core::jobs::RECORD_SIZE);
        record[..4].copy_from_slice(&1u32.to_le_bytes());
        record[168..].fill(0);
        let mut saved = sample();
        saved.career = Career::decode(&record, rules).unwrap();
        saved.journey = world_core::journey::Journey::Complete;
        saved.inventory = world_core::inventory::Bag::legacy(saved.journey);
        assert!(saved.inventory.exchange());
        assert!(saved.inventory.toggle_weapon());
        saved.role = world_core::roles::Role::Guard;
        let mut round = Round::default();
        assert!(round.attack_with_damage(30));
        saved.practice = Some(round);
        let bytes = saved.encode();
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        assert_eq!(Snapshot::decode(&bytes).unwrap().encode(), bytes);
        let mut promoted = saved.clone();
        assert!(promoted
            .career
            .adopt_combat_rules(
                world_core::jobs::ChangeContext {
                    alive: true,
                    at_job_change_location: true,
                    ..Default::default()
                },
                rules
            )
            .unwrap());
        assert!(
            promoted.validate().is_err(),
            "accepted forbidden blade or obsolete swing after upgrade"
        );
        assert_eq!(saved.inventory.count(Item::TrainingBlade), 1);
        let mut unknown = sample();
        unknown.career = resource_career(Job::Warrior, rules);
        let mut bytes = unknown.encode();
        bytes[248 + 168] ^= 255;
        let end = bytes.len() - 8;
        let check = fingerprint(&bytes[..end]);
        bytes[end..].copy_from_slice(&check.to_le_bytes());
        assert!(Snapshot::decode(&bytes).is_err());
    }

    #[test]
    fn learned_cast_v15_roundtrips_and_rejects_missing_knowledge_and_legacy_fields() {
        use world_core::{
            job_content::StarterScroll as Scroll,
            jobs::Job,
            magic::Spell,
            practice::{Opponent, Round},
        };
        let rules = world_core::job_content::prototype().unwrap();
        for scroll in Scroll::ALL {
            let mut saved = sample();
            saved.career = resource_career(
                if scroll == Scroll::Healing {
                    Job::WhiteMage
                } else {
                    Job::BlackMage
                },
                rules,
            );
            assert!(saved.career.learn(scroll.spell(), rules).unwrap());
            saved.role = world_core::roles::Role::Guard;
            saved.health.hp = 42;
            saved.practice = Some(Round::for_opponent(Opponent::Scout, 42));
            let spell = Spell::from_scroll(scroll);
            assert!(saved.magic.begin_spell(
                spell,
                if spell.healing() {
                    None
                } else {
                    Some(Opponent::Scout)
                }
            ));
            for _ in 0..17 {
                assert!(!saved.magic.tick(true));
            }
            let bytes = saved.encode();
            assert_eq!(bytes.len(), CAREER_SIZE);
            assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
            let mut legacy = bytes[..248].to_vec();
            legacy[8..12].copy_from_slice(&14u32.to_le_bytes());
            legacy.extend(fingerprint(&legacy).to_le_bytes());
            assert!(Snapshot::decode(&legacy).is_err());
            let mut missing = saved.clone();
            missing.career = resource_career(saved.career.main().unwrap(), rules);
            assert!(Snapshot::decode(&missing.encode()).is_err());
            let mut wrong = saved.clone();
            wrong
                .career
                .change_main(
                    Job::Warrior,
                    world_core::jobs::ChangeContext {
                        at_job_change_location: true,
                        alive: true,
                        ..Default::default()
                    },
                    rules,
                )
                .unwrap();
            assert!(Snapshot::decode(&wrong.encode()).is_err());
        }
    }

    #[test]
    fn spark_v14_cast_roundtrip_v13_import_and_future_field_rejection() {
        use world_core::{
            magic::{Event, Spell},
            practice::{Opponent, Round},
        };
        let mut saved = sample();
        saved.practice = Some(Round::default());
        assert!(saved.magic.begin_spell(Spell::Spark, Some(Opponent::Scout)));
        for _ in 0..20 {
            saved.magic.tick(true);
        }
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
        assert_eq!(saved.magic.casting, Some(20));
        let mut old = saved.encode();
        old[8..12].copy_from_slice(&13u32.to_le_bytes());
        let sum = fingerprint(&old[..248]);
        old[248..].copy_from_slice(&sum.to_le_bytes());
        assert!(Snapshot::decode(&old).is_err());
        let mut invalid = saved.clone();
        invalid.magic.target = Some(Opponent::Rival);
        assert!(invalid.validate().is_err());
        invalid = saved.clone();
        invalid.role = world_core::roles::Role::Guard;
        assert!(invalid.validate().is_err());
        invalid = saved.clone();
        invalid.practice = None;
        assert!(invalid.validate().is_err());
        let plain = sample();
        let mut old = plain.encode();
        old[8..12].copy_from_slice(&13u32.to_le_bytes());
        let sum = fingerprint(&old[..248]);
        old[248..].copy_from_slice(&sum.to_le_bytes());
        assert_eq!(Snapshot::decode(&old).unwrap(), plain.clone());
        let mut hit = saved.clone();
        hit.magic.casting = None;
        hit.magic.cooldown = 120;
        hit.magic.event = Event::Struck;
        hit.practice.as_mut().unwrap().spark();
        assert_eq!(Snapshot::decode(&hit.encode()).unwrap(), hit.clone());
        let mut old = hit.encode();
        old[8..12].copy_from_slice(&13u32.to_le_bytes());
        old[184..200].copy_from_slice(&world_core::magic::Magic::default().encode());
        let sum = fingerprint(&old[..248]);
        old[248..].copy_from_slice(&sum.to_le_bytes());
        assert!(Snapshot::decode(&old).is_err());
    }
    #[test]
    fn magic_v8_mid_cast_roundtrip_v7_import_and_forged_fields() {
        let mut saved = sample();
        let mut round = world_core::practice::Round::default();
        round.player_hp = 88;
        let mut magic = world_core::magic::Magic::default();
        assert!(magic.begin());
        for _ in 0..14 {
            round.tick(true);
            assert!(!magic.tick(true));
        }
        saved.practice = Some(round);
        saved.health.hp = round.player_hp;
        saved.magic = magic;
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
        let mut old = saved.encode()[..184].to_vec();
        old[8..12].copy_from_slice(&7u32.to_le_bytes());
        old.extend(fingerprint(&old).to_le_bytes());
        assert_eq!(
            Snapshot::decode(&old).unwrap().magic,
            world_core::magic::Magic::default()
        );
        for (offset, value) in [
            (184, 41u16),
            (186, 45),
            (188, 181),
            (190, 120),
            (192, 99),
            (194, 1),
        ] {
            let mut bad = saved.encode();
            bad[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
            let check = fingerprint(&bad[..248]);
            bad[248..].copy_from_slice(&check.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
        saved.practice = None;
        assert!(saved.validate().is_ok()); // living injuries can now cast outside combat
        saved.health.hp = 100;
        assert!(saved.validate().is_err());
    }
    #[test]
    fn progression_v7_roundtrip_legacy_v6_and_forged_totals() {
        let mut saved = sample();
        saved.progression.wins = 4;
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
        let mut old = saved.encode()[..168].to_vec();
        old[8..12].copy_from_slice(&6u32.to_le_bytes());
        old.extend(fingerprint(&old).to_le_bytes());
        assert_eq!(
            Snapshot::decode(&old).unwrap().progression,
            world_core::progression::Progress::default()
        );
        for (offset, value) in [(168, u32::MAX), (172, 101), (176, 1)] {
            let mut bad = saved.encode();
            bad[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            let check = fingerprint(&bad[..248]);
            bad[248..].copy_from_slice(&check.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
    }
    #[test]
    fn combat_v6_preserves_active_and_imports_v5_without_round() {
        let mut saved = sample();
        let mut round = world_core::practice::Round::default();
        assert!(round.attack_with_damage(20));
        for _ in 0..14 {
            round.tick(true);
        }
        saved.practice = Some(round);
        saved.health.hp = round.player_hp;
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
        let mut old = saved.encode()[..136].to_vec();
        old[8..12].copy_from_slice(&5u32.to_le_bytes());
        old.extend(fingerprint(&old).to_le_bytes());
        assert_eq!(Snapshot::decode(&old).unwrap().practice, None);
        for (offset, value) in [
            (136, 2u16),
            (138, 99),
            (140, 0),
            (142, 61),
            (144, 30),
            (146, 0),
            (148, 61),
            (150, 61),
            (152, 25),
            (154, 99),
            (156, 1),
        ] {
            let mut bad = saved.encode();
            bad[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
            let checksum = fingerprint(&bad[..248]);
            bad[248..].copy_from_slice(&checksum.to_le_bytes());
            assert!(
                Snapshot::decode(&bad).is_err(),
                "accepted round field {offset}"
            );
        }
    }
    #[test]
    fn equipment_v5_roundtrip_v4_reward_migration_and_invalid_loadout() {
        use world_core::{
            inventory::{Bag, Item},
            journey::Journey,
        };
        let mut saved = sample();
        saved.journey = Journey::Complete;
        saved.inventory = Bag::legacy(Journey::Complete);
        let v4 = |s: Snapshot| {
            let mut bytes = s.encode()[..128].to_vec();
            bytes[8..12].copy_from_slice(&4u32.to_le_bytes());
            bytes.extend(fingerprint(&bytes).to_le_bytes());
            bytes
        };
        assert_eq!(
            Snapshot::decode(&v4(saved.clone()))
                .unwrap()
                .inventory
                .count(Item::TrainingBlade),
            0
        );
        saved.inventory.remove(Item::TrailToken, 1);
        let migrated = Snapshot::decode(&v4(saved.clone())).unwrap();
        assert_eq!(migrated.inventory.count(Item::TrainingBlade), 1);
        assert_eq!(migrated.inventory.weapon, None);
        saved = migrated.clone();
        assert!(saved.inventory.toggle_weapon());
        assert_eq!(saved.encode().len(), 256);
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
        assert!(
            Snapshot::decode(&v4(saved.clone())).is_err(),
            "legacy v4 must not accept new item ids"
        );
        for (offset, value) in [(128, 1u32), (128, 99), (132, 1)] {
            let mut bytes = saved.encode();
            bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            let check = fingerprint(&bytes[..248]);
            bytes[248..].copy_from_slice(&check.to_le_bytes());
            assert!(Snapshot::decode(&bytes).is_err());
        }
        let mut unowned = sample().encode();
        unowned[128..132].copy_from_slice(&3u32.to_le_bytes());
        let check = fingerprint(&unowned[..248]);
        unowned[248..].copy_from_slice(&check.to_le_bytes());
        assert!(Snapshot::decode(&unowned).is_err());
    }
    #[test]
    fn inventory_v5_preserves_spending_imports_v3_and_rejects_forged_records() {
        use world_core::{
            inventory::{Bag, Item},
            journey::Journey,
        };
        let mut saved = sample();
        saved.journey = Journey::Complete;
        saved.inventory = Bag::legacy(Journey::Complete);
        let mut old = saved.encode()[..64].to_vec();
        old[8..12].copy_from_slice(&3u32.to_le_bytes());
        old.extend(fingerprint(&old).to_le_bytes());
        let imported = Snapshot::decode(&old).unwrap();
        assert_eq!(imported.inventory, saved.inventory);
        assert!(saved.inventory.exchange());
        assert_eq!(saved.inventory.count(Item::TrailToken), 0);
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
        for (offset, value) in [(64, 99u32), (68, 100), (76, 2)] {
            let mut bad = saved.encode();
            bad[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            let check = fingerprint(&bad[..248]);
            bad[248..].copy_from_slice(&check.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
        let invalid = Snapshot::new(SnapshotData {
            journey: Journey::Available,
            inventory: Bag::legacy(Journey::Complete),
            ..(saved.clone()).data().clone()
        });
        assert!(invalid.validate().is_err());
    }
    #[test]
    fn old_task_save_defaults_time_and_new_time_is_bounded() {
        let snapshot = Snapshot::new(SnapshotData {
            journey: world_core::journey::Journey::Complete,
            clock: world_core::clock::WorldClock::decode(123456).unwrap(),
            ..(sample()).data().clone()
        });
        assert_eq!(
            Snapshot::decode(&snapshot.encode()).unwrap(),
            snapshot.clone()
        );
        let mut old = snapshot.encode()[..56].to_vec();
        old[8..12].copy_from_slice(&2u32.to_le_bytes());
        old.extend(fingerprint(&old).to_le_bytes());
        let imported = Snapshot::decode(&old).unwrap();
        assert_eq!(imported.journey, snapshot.journey);
        assert_eq!(imported.clock, world_core::clock::WorldClock::default());
        let mut invalid = snapshot.encode();
        invalid[56..64].copy_from_slice(&u64::MAX.to_le_bytes());
        let check = fingerprint(&invalid[..248]);
        invalid[248..].copy_from_slice(&check.to_le_bytes());
        assert!(Snapshot::decode(&invalid).is_err());
    }

    #[test]
    fn legacy_pose_imports_new_task_and_invalid_progress_fails_with_valid_checksum() {
        let bytes = sample().encode();
        let mut legacy = bytes[..52].to_vec();
        legacy[8..12].copy_from_slice(&1u32.to_le_bytes());
        legacy.extend(fingerprint(&legacy).to_le_bytes());
        assert_eq!(Snapshot::decode(&legacy).unwrap(), sample());
        for phase in 0..=3 {
            let snapshot = Snapshot::new(SnapshotData {
                journey: world_core::journey::Journey::decode(phase).unwrap(),
                ..(sample()).data().clone()
            });
            assert_eq!(
                Snapshot::decode(&snapshot.encode()).unwrap(),
                snapshot.clone()
            );
        }
        let mut invalid = bytes.clone();
        invalid[52..56].copy_from_slice(&7u32.to_le_bytes());
        let checksum = fingerprint(&invalid[..248]);
        invalid[248..].copy_from_slice(&checksum.to_le_bytes());
        assert!(Snapshot::decode(&invalid).is_err());
    }

    #[test]
    fn coordinate_revision_separates_old_pose_identity() {
        let bytes = b"synthetic zone content";
        let old = fingerprint(bytes);
        let current = zone_identity(bytes);
        assert_ne!(old, current);
        assert_eq!(current, zone_identity(bytes));
        assert_ne!(current, zone_identity(b"changed zone content"));
        let root =
            std::env::temp_dir().join(format!("ffxi-coordinate-save-{}", std::process::id()));
        let old_store = SaveStore::new(&root, old);
        let current_store = SaveStore::new(&root, current);
        let mut snapshot = sample();
        snapshot.zone = old;
        old_store.write(snapshot.clone()).unwrap();
        assert_ne!(old_store.path, current_store.path);
        assert!(current_store.read().is_err());
        assert_eq!(old_store.read().unwrap(), snapshot.clone());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn brace_v13_timing_roundtrips_and_v12_imports_ready() {
        let mut saved = sample();
        saved.role = world_core::roles::Role::Guard;
        saved.practice = Some(world_core::practice::Round::default());
        assert!(saved.brace.begin());
        let bytes = saved.encode();
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let mut incompatible = saved.clone();
        incompatible.role = world_core::roles::Role::Medic;
        assert!(incompatible.validate().is_err());
        saved.brace = Default::default();
        saved.practice = None;
        let mut old = saved.encode();
        old[8..12].copy_from_slice(&12u32.to_le_bytes());
        let check = fingerprint(&old[..248]);
        old[248..].copy_from_slice(&check.to_le_bytes());
        assert_eq!(Snapshot::decode(&old).unwrap(), saved.clone());
        old[204..206].copy_from_slice(&1u16.to_le_bytes());
        let check = fingerprint(&old[..248]);
        old[248..].copy_from_slice(&check.to_le_bytes());
        assert!(Snapshot::decode(&old).is_err());
    }

    #[test]
    fn hunt_v12_stages_roundtrip_v11_import_and_future_legacy_rejection() {
        use world_core::{inventory::Bag, journey::Journey};
        for value in 3..=6 {
            let journey = Journey::decode(value).unwrap();
            let mut saved = sample();
            saved.journey = journey;
            saved.inventory = Bag::legacy(journey);
            saved.rival = Some(world_core::rival::Rival::new(glam::Vec3::ZERO).record);
            if value >= 5 {
                saved.progression.wins = 1;
            }
            let encoded = saved.encode();
            assert_eq!(u32::from_le_bytes(encoded[8..12].try_into().unwrap()), 14);
            assert_eq!(Snapshot::decode(&encoded).unwrap(), saved.clone());
            let mut older = encoded;
            older[8..12].copy_from_slice(&11u32.to_le_bytes());
            let hash = fingerprint(&older[..248]);
            older[248..].copy_from_slice(&hash.to_le_bytes());
            if value == 3 {
                assert_eq!(Snapshot::decode(&older).unwrap(), saved.clone());
            } else {
                assert!(Snapshot::decode(&older).is_err());
            }
            if value >= 4 {
                let missing_actor = Snapshot::new(SnapshotData {
                    rival: None,
                    ..(saved.clone()).data().clone()
                });
                assert!(Snapshot::decode(&missing_actor.encode()).is_err());
            }
            if value >= 5 {
                saved.progression.wins = 0;
                assert!(Snapshot::decode(&saved.encode()).is_err());
            }
        }
    }
    #[test]
    fn bounded_versioned_format_detects_corruption_and_invalid_values() {
        let bytes = sample().encode();
        assert_eq!(Snapshot::decode(&bytes).unwrap(), sample());
        for length in 0..SIZE {
            assert!(Snapshot::decode(&bytes[..length]).is_err());
        }
        for i in 0..SIZE {
            let mut damaged = bytes.clone();
            damaged[i] ^= 1;
            assert!(Snapshot::decode(&damaged).is_err());
        }
        assert!(Snapshot::decode(&[0; SIZE + 1]).is_err());
        assert!(Snapshot::decode(
            &Snapshot::new(SnapshotData {
                distance: f32::NAN,
                ..(sample()).data().clone()
            })
            .encode()
        )
        .is_err());
        assert!(Snapshot::decode(
            &Snapshot::new(SnapshotData {
                pitch: 2.0,
                ..(sample()).data().clone()
            })
            .encode()
        )
        .is_err());
    }
    #[test]
    fn saving_replaces_only_complete_files_and_rejects_wrong_zone() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-save-test-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, 42);
        assert!(store.read().is_err());
        store.write(sample()).unwrap();
        assert_eq!(store.read().unwrap(), sample());
        let newer = Snapshot::new(SnapshotData {
            walked: 12.0,
            ..(sample()).data().clone()
        });
        store.write(newer.clone()).unwrap();
        assert_eq!(store.read().unwrap(), newer.clone());
        assert!(store
            .write(Snapshot::new(SnapshotData {
                zone: 43,
                ..(sample()).data().clone()
            }))
            .is_err());
        assert_eq!(store.read().unwrap(), newer.clone());
        assert_eq!(
            fs::read_dir(&root).unwrap().count(),
            1,
            "temporary save leaked"
        );
        assert!(store
            .write(Snapshot::new(SnapshotData {
                walked: -1.0,
                ..(sample()).data().clone()
            }))
            .is_err());
        assert_eq!(store.read().unwrap(), newer.clone());
        assert!(store
            .replace_with(|file| {
                file.write_all(&[1, 2, 3])?;
                Err(std::io::Error::other("injected partial-write failure"))
            })
            .is_err());
        assert_eq!(
            store.read().unwrap(),
            newer.clone(),
            "partial write replaced the previous save"
        );
        assert_eq!(
            fs::read_dir(&root).unwrap().count(),
            1,
            "partial write leaked its temporary file"
        );
        let failing = SaveStore {
            path: root.join("existing-directory"),
            zone: 42,
        };
        fs::create_dir(&failing.path).unwrap();
        assert!(failing.write(sample()).is_err());
        assert_eq!(
            fs::read_dir(&root).unwrap().count(),
            2,
            "failed replacement leaked its temporary file"
        );
        assert_eq!(
            store.read().unwrap(),
            newer.clone(),
            "failed save changed the previous save"
        );
        fs::write(
            &store.path,
            Snapshot::new(SnapshotData {
                zone: 43,
                ..(sample()).data().clone()
            })
            .encode(),
        )
        .unwrap();
        assert!(store.read().is_err());
        fs::write(&store.path, [0; 4096]).unwrap();
        assert!(store.read().is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
#[cfg(test)]
pub(crate) mod ordinary_ability_tests {
    use super::tests::{wave_a_extended_support_sample, wave_a_sample};
    use super::*;
    use world_core::job_abilities::Ability;
    pub(crate) fn maat_sample() -> Snapshot {
        let mut s = solo_sample();
        {
            let portable_data = s.data_mut();
            portable_data.special.adopt(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data.maat.start(
                portable_data.stars.job().unwrap(),
                portable_data.stars.attempts(),
            )
        }
        .unwrap();
        let context = world_core::maat::Context {
            job: s.stars.job().unwrap(),
            attempt: s.stars.attempts(),
            engaged: false,
            running: true,
            hp: world_core::limit_break::stars::trial(s.stars.job().unwrap()).hp,
            max_hp: world_core::limit_break::stars::trial(s.stars.job().unwrap()).hp,
            asleep: false,
            silenced: false,
            stunned: false,
            in_range: true,
            player_asleep: false,
        };
        for _ in 0..180 {
            s.maat.tick(context).unwrap();
        }
        assert!(s.maat.casting().is_some());
        s.validate().unwrap();
        s
    }
    pub(crate) fn rank7_sample() -> Snapshot {
        let mut s = maat_sample();
        {
            let portable_data = s.data_mut();
            portable_data
                .item_use
                .adopt(portable_data.career, portable_data.stars.enabled())
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data
                .rank_seven
                .adopt(portable_data.royal_mission, true)
        }
        .unwrap();
        s.validate().unwrap();
        s
    }
    pub(crate) fn secret_sample() -> Snapshot {
        use world_core::nation_mission::rank_seven as rank;
        let mut s = rank7_sample();
        assert!(s
            .stars
            .fail(world_core::limit_break::stars::Reason::Withdraw));
        assert!({
            let portable_data = s.data_mut();
            portable_data.stars.leave(&mut portable_data.career)
        }
        .unwrap());
        s.maat.retire();
        let area = world_core::area::Definition::new_with_spawn(
            world_core::area::Binding {
                scene: rank::HORLAIS,
                area_ordinal: 139,
                entity_slot: 6859,
                entity_source: 1,
                area_source: 2,
            },
            vec![],
            glam::Vec3::ZERO,
        )
        .unwrap();
        s.zone = rank::HORLAIS;
        s.area_identity = area.identity();
        s.area_combat = world_core::area_combat::Population::new(&area);
        s.area_motion =
            world_core::area_motion::Motion::from_population(&area, &s.area_combat, None);
        s.steal_claims = Default::default();
        let mut b = [0; rank::RECORD_SIZE];
        b[..4].copy_from_slice(b"R8M1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&rank::identity().to_le_bytes());
        b[16] = 1;
        b[17] = 2;
        b[18] = 3;
        assert!(s.secret_weapon.begin(rank::Progress::decode(&b).unwrap()));
        s.secret_weapon.retire();
        s.validate().unwrap();
        s
    }
    pub(crate) fn affliction_sample() -> Snapshot {
        let mut s = secret_sample();
        {
            let portable_data = s.data_mut();
            portable_data.afflictions.adopt(portable_data.career, true)
        }
        .unwrap();
        s.afflictions
            .apply(0, world_core::friendly_afflictions::Effect::Silence, 600);
        s.afflictions
            .apply(0, world_core::friendly_afflictions::Effect::Paralyze, 900);
        s.afflictions
            .attempt(0, world_core::friendly_afflictions::Action::Spell, || true);
        s.validate().unwrap();
        s
    }
    pub(crate) fn fountain_book_sample() -> Snapshot {
        let mut s = affliction_sample();
        {
            let portable_data = s.data_mut();
            portable_data.finale.adopt(portable_data.rank_seven, true)
        }
        .unwrap();
        s.validate().unwrap();
        s
    }
    pub(crate) fn rank_ten_heir_sample() -> Snapshot {
        use world_core::{inventory::Item, nation_mission::finale};

        let mut s = fountain_book_sample();
        // Construct the earned predecessor chain, then the completed Heir
        // record and its once-only arrival reward as a durable restart sample.
        let mut nation = [0u8; world_core::nation_mission::RECORD_SIZE
            + world_core::nation_mission::crystal_spring::EXTENSION_SIZE];
        nation[..8].copy_from_slice(b"FFXIMISS");
        nation[8..12].copy_from_slice(&11u32.to_le_bytes());
        nation[12..16].copy_from_slice(&0xfffu32.to_le_bytes());
        nation[18..20].copy_from_slice(&12u16.to_le_bytes());
        nation[23] = 1;
        nation[26] = 1;
        nation[27..29].copy_from_slice(&1663u16.to_le_bytes());
        nation[29] = 7;
        nation[30] = 3;
        s.nation_mission = world_core::nation_mission::Progress::decode(&nation).unwrap();
        let mut royal = s.royal_mission.encode().unwrap();
        royal[16] = 3;
        royal[20] = 2;
        s.royal_mission = world_core::nation_mission::royal::Progress::decode(&royal).unwrap();
        let mut rank_seven = s.rank_seven.encode().unwrap();
        rank_seven[16] = 3;
        s.rank_seven =
            world_core::nation_mission::rank_seven::Progress::decode(&rank_seven).unwrap();
        let mut mission = [0; finale::RECORD_SIZE];
        mission[..4].copy_from_slice(b"NFN1");
        mission[4..8].copy_from_slice(&2u32.to_le_bytes());
        mission[8..16].copy_from_slice(&finale::identity().to_le_bytes());
        mission[16] = 15;
        mission[19] = 1;
        s.finale = finale::Progress::decode(&mission).unwrap();
        assert!({
            let portable_data = s.data_mut();
            portable_data.lightbringer.adopt(portable_data.finale, true)
        }
        .unwrap());
        assert!(s.inventory.add(Item::SanDorianFlag, 1));
        let mut gil = s.wallet.prepare().encode();
        gil[16..20].copy_from_slice(&100_000u32.to_le_bytes());
        s.wallet = world_core::currency::Wallet::decode(&gil).unwrap();
        s.validate().unwrap();
        s
    }
    #[test]
    fn save77_appends_finale_without_changing_paid_save76_and_rejects_unknowns() {
        let s = fountain_book_sample();
        let mut old = s.clone();
        old.finale = Default::default();
        let prefix = old.encode();
        let bytes = s.encode();
        assert_eq!(prefix[8..12], 76u32.to_le_bytes());
        assert_eq!(bytes.len(), FINALE_SIZE);
        assert_eq!(bytes[8..12], 77u32.to_le_bytes());
        let mut retained = bytes[..AFFLICTIONS_SIZE - 8].to_vec();
        retained[8..12].copy_from_slice(&76u32.to_le_bytes());
        assert_eq!(retained, prefix[..AFFLICTIONS_SIZE - 8]);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), s.clone());
        assert_eq!(Snapshot::decode(&prefix).unwrap(), old.clone());
        assert!(std::panic::catch_unwind(|| s.encode_version(76)).is_err());
        let middle = AFFLICTIONS_SIZE - 8 + world_core::nation_mission::finale::RECORD_SIZE;
        for at in [
            AFFLICTIONS_SIZE - 8,
            AFFLICTIONS_SIZE,
            middle - 1,
            middle,
            FINALE_SIZE - 9,
        ] {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            let sum = fingerprint(&bad[..FINALE_SIZE - 8]);
            bad[FINALE_SIZE - 8..].copy_from_slice(&sum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "offset {at}");
        }
    }
    #[test]
    fn rank_ten_heir_flag_and_gil_survive_serialized_continue() {
        use world_core::{inventory::Item, nation_mission::finale};
        let s = rank_ten_heir_sample();
        let saved = s.encode();
        let continued = Snapshot::decode(&saved).unwrap();
        assert_eq!(continued.clone(), s.clone());
        assert!(continued.finale.completed(finale::Mission::HeirToTheLight));
        assert_eq!(continued.finale.rank(8), 10);
        assert_eq!(continued.inventory.count(Item::SanDorianFlag), 1);
        assert_eq!(continued.wallet.gil(), 100_000);
        assert_eq!(continued.encode(), saved);
    }
    #[test]
    fn save76_appends_friendly_effects_preserves_save75_and_rejects_downgrade_and_unknowns() {
        let s = affliction_sample();
        let mut old = s.clone();
        old.afflictions = Default::default();
        let prefix = old.encode();
        assert_eq!(prefix[8..12], 75u32.to_le_bytes());
        let bytes = s.encode();
        assert_eq!(bytes.len(), AFFLICTIONS_SIZE);
        assert_eq!(bytes[8..12], 76u32.to_le_bytes());
        let mut retained = bytes[..SECRET_SIZE - 8].to_vec();
        retained[8..12].copy_from_slice(&75u32.to_le_bytes());
        assert_eq!(retained, prefix[..SECRET_SIZE - 8]);
        assert_eq!(Snapshot::decode(&prefix).unwrap(), old.clone());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), s.clone());
        assert_eq!(Snapshot::decode(&bytes).unwrap().encode(), bytes);
        assert!(std::panic::catch_unwind(|| s.encode_version(75)).is_err());
        for offset in [
            SECRET_SIZE - 8,
            SECRET_SIZE - 4,
            SECRET_SIZE,
            SECRET_SIZE + 64,
            AFFLICTIONS_SIZE - 9,
        ] {
            let mut bad = bytes.clone();
            bad[offset] ^= 1;
            let sum = fingerprint(&bad[..AFFLICTIONS_SIZE - 8]);
            bad[AFFLICTIONS_SIZE - 8..].copy_from_slice(&sum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "offset {offset}");
        }
        let mut bad = bytes.clone();
        bad[8..12].copy_from_slice(&77u32.to_le_bytes());
        assert!(Snapshot::decode(&bad).is_err());
        let mut dead = s.clone();
        dead.health.hp = 0;
        assert!(dead.validate().is_err());
        let mut wrong_campaign = s.clone();
        wrong_campaign.career = Default::default();
        assert!(wrong_campaign.validate().is_err());
    }
    #[test]
    fn save75_appends_controller_preserves_save74_and_rejects_unknown_state() {
        let s = secret_sample();
        let mut old = s.clone();
        old.secret_weapon = Default::default();
        let prefix = old.encode_version(74);
        let b = s.encode();
        assert_eq!(b.len(), SECRET_SIZE);
        assert_eq!(b[8..12], 75u32.to_le_bytes());
        let mut retained = b[..RANK7_SIZE - 8].to_vec();
        retained[8..12].copy_from_slice(&74u32.to_le_bytes());
        assert_eq!(retained, &prefix[..RANK7_SIZE - 8]);
        assert_eq!(Snapshot::decode(&prefix).unwrap(), old.clone());
        assert_eq!(Snapshot::decode(&b).unwrap(), s.clone());
        assert!(std::panic::catch_unwind(|| s.encode_version(74)).is_err());
        for at in [
            RANK7_SIZE - 8,
            RANK7_SIZE - 4,
            RANK7_SIZE,
            RANK7_SIZE + 54,
            SECRET_SIZE - 9,
        ] {
            let mut corrupt = b.clone();
            corrupt[at] ^= 128;
            let end = corrupt.len() - 8;
            let c = fingerprint(&corrupt[..end]);
            corrupt[end..].copy_from_slice(&c.to_le_bytes());
            assert!(Snapshot::decode(&corrupt).is_err(), "offset{at}");
        }
    }
    #[test]
    fn save74_appends_rank7_without_rewriting_save73_and_rejects_unknown_state() {
        let mut old = maat_sample();
        {
            let portable_data = old.data_mut();
            portable_data
                .item_use
                .adopt(portable_data.career, portable_data.stars.enabled())
        }
        .unwrap();
        let prefix = old.encode_version(73);
        let s = rank7_sample();
        let bytes = s.encode();
        assert_eq!(bytes.len(), RANK7_SIZE);
        assert_eq!(bytes[8..12], 74u32.to_le_bytes());
        let mut retained = bytes[..ITEM_USE_SIZE - 8].to_vec();
        retained[8..12].copy_from_slice(&73u32.to_le_bytes());
        assert_eq!(retained, &prefix[..ITEM_USE_SIZE - 8]);
        assert_eq!(Snapshot::decode(&prefix).unwrap(), old.clone());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), s.clone());
        assert!(std::panic::catch_unwind(|| s.encode_version(73)).is_err());
        for at in [
            ITEM_USE_SIZE - 8,
            ITEM_USE_SIZE - 4,
            ITEM_USE_SIZE,
            ITEM_USE_SIZE + 13,
            RANK7_SIZE - 9,
        ] {
            let mut bad = bytes.clone();
            bad[at] ^= 0x80;
            let end = bad.len() - 8;
            let hash = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "rank7 offset{at}");
        }
        let mut missing = s.clone();
        missing.item_use = Default::default();
        assert!(missing.validate().is_err());
    }
    #[test]
    fn save72_keeps_paid_maat_cast_old_fields_and_rejects_downgrades() {
        let s = maat_sample();
        let bytes = s.encode();
        assert_eq!(&bytes[8..12], &72u32.to_le_bytes());
        assert_eq!(bytes.len(), MAAT_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), s.clone());
        let old = solo_sample().encode_extended(71);
        assert_eq!(&bytes[12..STEAL_SIZE - 8], &old[12..STEAL_SIZE - 8]);
        assert!(std::panic::catch_unwind(|| s.encode_extended(71)).is_err());
        let mut erased = s.clone();
        erased.maat = Default::default();
        assert!(erased.validate().is_err());
        for at in [
            SPECIAL_SIZE - 8,
            SPECIAL_SIZE,
            SPECIAL_SIZE + 4,
            SPECIAL_SIZE + 90,
            MAAT_SIZE - 9,
        ] {
            let mut bad = bytes.clone();
            bad[at] ^= 0x80;
            let end = bad.len() - 8;
            let sum = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&sum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "Maat offset{at}");
        }
        let root = std::env::temp_dir().join(format!(
            "ffxi-maat-save-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, s.zone);
        store.write(s.clone()).unwrap();
        assert_eq!(store.read().unwrap(), s.clone());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn save73_keeps_channel_clock_paid_state_and_frozen72_prefix() {
        let mut s = maat_sample();
        assert!(s.inventory.add(world_core::inventory::Item::InstantWarp, 1));
        let old = s.encode();
        {
            let portable_data = s.data_mut();
            portable_data.item_use.adopt(portable_data.career, true)
        }
        .unwrap();
        assert!({
            let portable_data = s.data_mut();
            portable_data.item_use.begin(portable_data.inventory)
        });
        for _ in 0..239 {
            s.item_use.tick(false);
        }
        let bytes = s.encode();
        assert_eq!(&bytes[8..12], &73u32.to_le_bytes());
        assert_eq!(bytes.len(), ITEM_USE_SIZE);
        assert_eq!(&bytes[12..MAAT_SIZE - 8], &old[12..MAAT_SIZE - 8]);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), s.clone());
        assert_eq!(s.item_use.remaining(), 361);
        assert!(!Snapshot::decode(&old).unwrap().item_use.enabled());
        assert!(std::panic::catch_unwind(|| s.encode_extended(72)).is_err());
        for at in [
            MAAT_SIZE - 8,
            MAAT_SIZE,
            MAAT_SIZE + 4,
            MAAT_SIZE + 5,
            MAAT_SIZE + 8,
            MAAT_SIZE + 26,
            ITEM_USE_SIZE - 9,
        ] {
            let mut bad = bytes.clone();
            bad[at] ^= 0x80;
            let end = bad.len() - 8;
            let sum = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&sum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "timed item offset{at}");
        }
        let mut missing = s.clone();
        assert!(missing
            .inventory
            .remove(world_core::inventory::Item::InstantWarp, 1));
        assert!(missing.validate().is_err());
    }
    #[test]
    fn save71_appends_specials_and_preserves_a_paid_rapid_cast_with_old_prefix() {
        use world_core::{jobs::SpellId, special_abilities as sp, spellbook::Spell};
        let mut s = super::tests::support_sample();
        {
            let portable_data = s.data_mut();
            portable_data.real_magic.adopt_support(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data
                .tactical
                .abilities
                .adopt(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data
                .real_magic
                .adopt_control(portable_data.career, true)
        }
        .unwrap();
        s.royal_mission.adopt(true, true).unwrap();
        let before = s.clone();
        let old = s.encode_extended(70);
        {
            let portable_data = s.data_mut();
            portable_data.special.adopt(portable_data.career, true)
        }
        .unwrap();
        let bytes = s.encode();
        assert_eq!(&bytes[8..12], &71u32.to_le_bytes());
        assert_eq!(&bytes[12..STEAL_SIZE - 8], &old[12..STEAL_SIZE - 8]);
        assert_eq!(bytes.len(), SPECIAL_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), s.clone());
        assert_eq!(Snapshot::decode(&old).unwrap(), before.clone());
        assert!(std::panic::catch_unwind(|| s.encode_extended(70)).is_err());
        assert!({
            let portable_data = s.data_mut();
            portable_data.career.learn(
                SpellId::new(1).unwrap(),
                world_core::job_content::rules_for(portable_data.career).unwrap(),
            )
        }
        .unwrap());
        assert!(s.special.begin(
            0,
            sp::Ability::Chainspell,
            world_core::jobs::Job::RedMage,
            true
        ));
        assert!({
            let portable_data = s.data_mut();
            portable_data.real_magic.begin(
                Spell::Cure,
                None,
                portable_data.career,
                &mut portable_data.magic.mana,
            )
        }
        .unwrap());
        assert!({
            let portable_data = s.data_mut();
            portable_data
                .special
                .quicken_paid_cast(&mut portable_data.real_magic)
        }
        .unwrap());
        s.validate().unwrap();
        let pending = s.encode();
        assert_eq!(Snapshot::decode(&pending).unwrap(), s.clone());
        for at in [
            STEAL_SIZE - 8,
            STEAL_SIZE + 4,
            STEAL_SIZE + 12,
            STEAL_SIZE + 100,
        ] {
            let mut bad = pending.clone();
            bad[at] ^= 0x80;
            let end = bad.len() - 8;
            let hash = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "special offset{at}");
        }
        let mut missing = s.clone();
        missing.special = Default::default();
        assert!(
            missing.validate().is_ok(),
            "legacy paid cast format still decodes; journal downgrade guard owns capability loss"
        );
        s.real_magic.advance_tick().unwrap();
        s.special.tick();
        s.real_magic.resolve(true).unwrap();
        {
            let portable_data = s.data_mut();
            portable_data
                .special
                .reconcile_cast(&mut portable_data.real_magic)
        }
        .unwrap();
        assert_eq!(s.real_magic.remaining(Spell::Cure), 0);
        assert_eq!(Snapshot::decode(&s.encode()).unwrap(), s.clone());
    }
    pub(crate) fn solo_sample() -> Snapshot {
        use world_core::{
            campaign,
            inventory::Item,
            jobs::{Career, Job},
            limit_break::{self, stars},
            party::Member,
        };
        let mut s = super::tests::support_sample();
        let mut career =
            Career::start_campaign_encounters(Job::RedMage, campaign::Campaign::SanDoria)
                .unwrap()
                .encode(campaign::rules(campaign::Campaign::SanDoria).unwrap())
                .unwrap();
        // Private advanced-state fixture using the existing bounded decoders.
        let rules = campaign::level_seventy_rules().unwrap();
        career[8..16].copy_from_slice(&rules.identity().to_le_bytes());
        career[32..36].copy_from_slice(
            &campaign::progression()
                .unwrap()
                .threshold(70)
                .unwrap()
                .to_le_bytes(),
        );
        s.career = Career::decode(&career, rules).unwrap();
        s.career.recruit_companion(Member::SanDoriaHealer).unwrap();
        s.career.invite_companion(Member::SanDoriaHealer).unwrap();
        let mut roster = s.career.saved_party();
        roster.restore_healer_resources(7, 50).unwrap();
        s.career.restore_party(roster).unwrap();
        let mut proof = [0; limit_break::RECORD_SIZE];
        proof[..8].copy_from_slice(b"FFXILIMT");
        proof[8..12].copy_from_slice(&4u32.to_le_bytes());
        proof[12..16]
            .copy_from_slice(&(limit_break::QUEST_ID | (2u32 << 8) | (15 << 10)).to_le_bytes());
        let identity = limit_break::identity()
            ^ limit_break::mountains::identity()
            ^ limit_break::crests::identity()
            ^ limit_break::clouds::identity();
        proof[16..24].copy_from_slice(&identity.to_le_bytes());
        proof[24] = 2;
        proof[25] = 2 | (7 << 2);
        proof[26] = 2 | (7 << 2) | (5 << 5);
        proof[27] = 15;
        s.limit_break = limit_break::Progress::decode(&proof, s.career).unwrap();
        {
            let portable_data = s.data_mut();
            portable_data.real_magic.adopt_support(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data
                .tactical
                .abilities
                .adopt(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data
                .real_magic
                .adopt_control(portable_data.career, true)
        }
        .unwrap();
        s.royal_mission.adopt(true, true).unwrap();
        {
            let portable_data = s.data_mut();
            portable_data.stars.adopt(portable_data.career, true, true)
        }
        .unwrap();
        s.inventory.add(Item::RedMageTestimony, 1);
        assert!({
            let portable_data = s.data_mut();
            portable_data.stars.accept(portable_data.career, true)
        }
        .unwrap());
        assert!({
            let portable_data = s.data_mut();
            portable_data
                .stars
                .invite(portable_data.career, portable_data.inventory)
        });
        s.zone = world_core::nation_mission::journey::WAUGHROON;
        let area = world_core::area::Definition::new(
            world_core::area::Binding {
                scene: s.zone,
                area_ordinal: 144,
                entity_slot: 6864,
                entity_source: 1,
                area_source: 1,
            },
            vec![world_core::area::Actor {
                id: stars::maat_actor(Job::RedMage),
                source_row: 1,
                name: "Private Maat".into(),
                role: world_core::area::Role::Hostile,
                home: glam::Vec3::new(8., 0., 0.),
                radius: 0.3,
                height: 1.8,
            }],
        )
        .unwrap();
        s.area_identity = area.identity();
        s.area_combat = world_core::area_combat::Population::new(&area);
        s.area_motion =
            world_core::area_motion::Motion::from_population(&area, &s.area_combat, None);
        assert!({
            let portable_data = s.data_mut();
            portable_data
                .stars
                .admit(&mut portable_data.career, 144, &mut portable_data.inventory)
        });
        s.health.hp = world_core::resources::caps(s.career).hp - 20;
        s.magic.mana = world_core::resources::caps(s.career).mp - 11;
        s.validate().unwrap();
        s
    }
    #[test]
    fn solo_trial_schema19_roundtrip_retains_hidden_roster_and_rejects_context_loss() {
        use world_core::{campaign, limit_break::stars};
        let mut s = solo_sample();
        let roster = s.career.saved_party();
        let bytes = s.encode();
        assert_eq!(&bytes[248..252], &19u32.to_le_bytes());
        let decoded = Snapshot::decode(&bytes).unwrap();
        assert_eq!(decoded.clone(), s.clone());
        assert_eq!(decoded.career.saved_party(), roster);
        assert!(decoded.career.party().members().next().is_none());
        assert_eq!(decoded.career.party().healer_mp(), 7);
        for (at, value) in [(248, 17), (ROYAL_SIZE - 8 + 26, 0)] {
            let mut bad = bytes.clone();
            bad[at] = value;
            let end = bad.len() - 8;
            let hash = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(
                Snapshot::decode(&bad).is_err(),
                "mismatched solo context at{at}"
            );
        }
        let mut wrong_area = s.clone();
        wrong_area.zone = campaign::SOUTHERN_SAN_DORIA;
        assert!(wrong_area.validate().is_err());
        assert!(s.stars.fail(stars::Reason::Withdraw));
        assert!({
            let portable_data = s.data_mut();
            portable_data.stars.leave(&mut portable_data.career)
        }
        .unwrap());
        assert_eq!(s.career.party(), roster);
        assert_eq!(Snapshot::decode(&s.encode()).unwrap(), s.clone());
    }
    #[test]
    fn save70_retains_69_and_separates_global_steal_recasts_from_local_claims() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_combat::Population,
            area_motion::Motion,
        };
        let mut s = super::tests::support_sample();
        {
            let portable_data = s.data_mut();
            portable_data.real_magic.adopt_support(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data
                .tactical
                .abilities
                .adopt(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data
                .real_magic
                .adopt_control(portable_data.career, true)
        }
        .unwrap();
        s.royal_mission.adopt(true, true).unwrap();
        {
            let portable_data = s.data_mut();
            portable_data.stars.adopt(portable_data.career, true, true)
        }
        .unwrap();
        let area = Definition::new(
            Binding {
                scene: s.zone,
                area_ordinal: 147,
                entity_slot: 6867,
                entity_source: 1,
                area_source: 1,
            },
            vec![Actor {
                id: 0x01093199,
                source_row: 409,
                name: "Private Platinum".into(),
                role: Role::Hostile,
                home: glam::Vec3::new(5., 0., 0.),
                radius: 0.3,
                height: 1.8,
            }],
        )
        .unwrap();
        s.area_identity = area.identity();
        s.area_combat = Population::new(&area);
        s.area_motion = Motion::from_population(&area, &s.area_combat, None);
        s.validate().unwrap();
        let old = s.encode();
        assert_eq!(&old[8..12], &69u32.to_le_bytes());
        {
            let portable_data = s.data_mut();
            portable_data.steal.adopt(portable_data.career, true)
        }
        .unwrap();
        s.steal_claims = world_core::steal::Claims::new(&area);
        {
            let portable_data = s.data_mut();
            portable_data
                .steal
                .begin(0, true, 0x01093199, portable_data.clock.ticks())
        }
        .unwrap();
        assert!(s.steal_claims.mark(0x01093199));
        s.validate().unwrap();
        let bytes = s.encode();
        assert_eq!(&bytes[8..12], &70u32.to_le_bytes());
        assert_eq!(&bytes[12..STARS_SIZE - 8], &old[12..STARS_SIZE - 8]);
        assert_eq!(bytes.len(), STEAL_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), s.clone());
        assert_eq!(
            Snapshot::decode(&old).unwrap().steal,
            world_core::steal::Book::default()
        );
        assert!(std::panic::catch_unwind(|| s.encode_extended(69)).is_err());
        for at in [
            STARS_SIZE - 8,
            STARS_SIZE - 8 + 8,
            STARS_SIZE - 8 + world_core::steal::BOOK_SIZE + 32 + 4,
        ] {
            let mut bad = bytes.clone();
            bad[at] ^= 0x80;
            let end = bad.len() - 8;
            let hash = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
    }
    #[test]
    fn save69_appends_stars_without_reinterpreting_68_and_rejects_missing_cap_proof() {
        let mut s = super::tests::support_sample();
        {
            let portable_data = s.data_mut();
            portable_data.real_magic.adopt_support(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data
                .tactical
                .abilities
                .adopt(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data
                .real_magic
                .adopt_control(portable_data.career, true)
        }
        .unwrap();
        s.royal_mission.adopt(true, true).unwrap();
        let before = s.clone();
        let old = s.encode();
        assert_eq!(&old[8..12], &68u32.to_le_bytes());
        assert!({
            let portable_data = s.data_mut();
            portable_data.stars.adopt(portable_data.career, true, true)
        }
        .unwrap());
        let adopted = s.encode();
        assert_eq!(&adopted[8..12], &69u32.to_le_bytes());
        assert_eq!(&adopted[12..ROYAL_SIZE - 8], &old[12..ROYAL_SIZE - 8]);
        assert_eq!(adopted.len(), STARS_SIZE);
        assert_eq!(Snapshot::decode(&adopted).unwrap(), s.clone());
        assert_eq!(Snapshot::decode(&old).unwrap(), before.clone());
        let mut normalized = s.clone();
        normalized.stars = before.stars;
        assert_eq!(normalized.clone(), before.clone());
        let mut bad = adopted.clone();
        bad[ROYAL_SIZE - 8 + 12] ^= 1;
        let end = bad.len() - 8;
        let hash = fingerprint(&bad[..end]);
        bad[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(
            Snapshot::decode(&bad).is_err(),
            "unknown keyed Stars revision"
        );
        assert!(
            std::panic::catch_unwind(|| s.encode_extended(68)).is_err(),
            "cannot silently discard Stars"
        );
        s.inventory
            .add(world_core::inventory::Item::WarriorTestimony, 1);
        s.validate().unwrap();
        s.stars = Default::default();
        assert!(
            s.validate().is_err(),
            "old checkpoint cannot own new acquisition items"
        );
    }
    #[test]
    fn save68_preserves_prior_bytes_and_validates_royal_context() {
        use world_core::nation_mission::{
            self,
            royal::{self, Mission},
        };
        let mut s = super::tests::support_sample();
        {
            let portable_data = s.data_mut();
            portable_data.real_magic.adopt_support(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data
                .tactical
                .abilities
                .adopt(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data
                .real_magic
                .adopt_control(portable_data.career, true)
        }
        .unwrap();
        let mut previous = [0; 32];
        previous[..8].copy_from_slice(b"FFXIMISS");
        previous[8..12].copy_from_slice(&11u32.to_le_bytes());
        previous[12..16].copy_from_slice(&0xfffu32.to_le_bytes());
        previous[18..20].copy_from_slice(&12u16.to_le_bytes());
        previous[23] = 1;
        previous[26] = 1;
        previous[27..29].copy_from_slice(&1663u16.to_le_bytes());
        previous[29] = 7;
        previous[30] = 3;
        s.nation_mission = nation_mission::Progress::decode(&previous).unwrap();
        let old = s.encode();
        assert_eq!(&old[8..12], &67u32.to_le_bytes());
        s.royal_mission.adopt(true, true).unwrap();
        let adopted = s.encode();
        assert_eq!(&adopted[12..CONTROL_SIZE - 8], &old[12..CONTROL_SIZE - 8]);
        assert!({
            let portable_data = s.data_mut();
            portable_data
                .royal_mission
                .accept(Mission::LeautesLastWishes, portable_data.nation_mission)
        });
        for actor in [
            nation_mission::journey::HALVER,
            nation_mission::shadow_lord::GREAT_HALL[0],
            nation_mission::journey::HALVER,
        ] {
            assert!({
                let portable_data = s.data_mut();
                portable_data
                    .royal_mission
                    .visit(233, actor, &mut portable_data.wallet)
            });
        }
        let bytes = s.encode();
        assert_eq!(&bytes[8..12], &68u32.to_le_bytes());
        assert_eq!(bytes.len(), ROYAL_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), s.clone());
        let root = std::env::temp_dir().join(format!(
            "ffxi-royal-save68-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, s.zone);
        store.write(s.clone()).unwrap();
        assert_eq!(store.read().unwrap(), s.clone());
        fs::remove_dir_all(root).unwrap();
        assert!(std::panic::catch_unwind(|| s.encode_extended(67)).is_err());
        assert_eq!(Snapshot::decode(&old).unwrap().encode(), old);
        for offset in [0, 4, 8, 17, 18, 19, 20, 21, 22, 24, 63] {
            let mut bad = bytes.clone();
            bad[CONTROL_SIZE - 8 + offset] ^= 128;
            let end = bad.len() - 8;
            let hash = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "offset {offset}");
        }
        let mut missing_epilogue = s.clone();
        missing_epilogue.nation_mission = Default::default();
        assert!(missing_epilogue.validate().is_err());
        assert!(s.royal_mission.enter_battle(125, royal::DREAMROSE));
        assert!(
            s.validate().is_err(),
            "a battle stage requires its actual encounter"
        );
    }
    #[test]
    fn save66_appends_keyed_timers_preserves_save65_and_rejects_downencode_and_corruption() {
        let mut s = super::tests::support_sample();
        {
            let portable_data = s.data_mut();
            portable_data.real_magic.adopt_support(portable_data.career)
        }
        .unwrap();
        let old = s.encode();
        assert_eq!(&old[8..12], &65u32.to_le_bytes());
        {
            let portable_data = s.data_mut();
            portable_data
                .tactical
                .abilities
                .adopt(portable_data.career, true)
        }
        .unwrap();
        let bytes = s.encode();
        assert_eq!(&bytes[8..12], &66u32.to_le_bytes());
        assert_eq!(&bytes[12..SUPPORT_SIZE - 8], &old[12..SUPPORT_SIZE - 8]);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), s.clone());
        let root = std::env::temp_dir().join(format!(
            "ffxi-abilities-save66-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let disk = SaveStore::new(&root, s.zone);
        disk.write(s.clone()).unwrap();
        assert_eq!(disk.read().unwrap(), s.clone());
        fs::remove_dir_all(root).unwrap();
        assert!(std::panic::catch_unwind(|| s.encode_extended(65)).is_err());
        let b = s.tactical.abilities.encode();
        assert_eq!(
            world_core::job_abilities::State::decode(&b).unwrap(),
            s.tactical.abilities
        );
        // Ineligible-but-well-formed active action must fail context validation.
        s.tactical.abilities.begin(0, Ability::Berserk, true);
        assert!(s.validate().is_err());
        for offset in [0, 4, 8, 16, 18, 31, 32, 639] {
            let mut bad = bytes.clone();
            bad[SUPPORT_SIZE - 8 + offset] ^= 128;
            let at = bad.len() - 8;
            let hash = fingerprint(&bad[..at]);
            bad[at..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "{offset}");
        }
        assert_eq!(Snapshot::decode(&old).unwrap().encode(), old);
    }
    #[test]
    fn save85_healing_abilities_preserve_save84_prefix_and_restore_a_paid_sealed_cast() {
        use world_core::spellbook::Spell;
        let before = super::tests::healing_sample();
        let old = before.encode_extended(84);
        assert_eq!(Snapshot::decode(&old).unwrap().encode_extended(84), old);
        let mut used = before.clone();
        assert!(used.tactical.abilities.begin(0, Ability::DivineSeal, true));
        let active = used.encode();
        assert_eq!(active[8..12], 85u32.to_le_bytes());
        assert_eq!(active.len(), HEALING_ABILITIES_SIZE);
        let mut prefix = active[..ABILITY_EXTENSION_SIZE - 8].to_vec();
        prefix[8..12].copy_from_slice(&84u32.to_le_bytes());
        assert_eq!(prefix, old[..ABILITY_EXTENSION_SIZE - 8]);
        assert_eq!(Snapshot::decode(&active).unwrap(), used.clone());
        assert!(std::panic::catch_unwind(|| used.encode_extended(84)).is_err());
        assert!({
            let portable_data = used.data_mut();
            portable_data.real_magic.begin_friendly(
                Spell::Cure,
                None,
                portable_data.career,
                &mut portable_data.magic.mana,
            )
        }
        .unwrap());
        assert!(used
            .tactical
            .abilities
            .begin_sealed_cast(0, Spell::Cure, true));
        for _ in 0..37 {
            used.real_magic.advance_tick().unwrap();
            used.tactical.abilities.tick();
        }
        let paid = used.encode();
        assert_eq!(Snapshot::decode(&paid).unwrap(), used.clone());
        for offset in [0, 4, 8, 16, 17, 18, 20, 22, 24, 112, 127] {
            let mut bad = paid.clone();
            bad[ABILITY_EXTENSION_SIZE - 8 + offset] ^= 128;
            let end = bad.len() - 8;
            let checksum = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&checksum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "offset {offset}");
        }
        let mut orphan = used.clone();
        orphan.real_magic.interrupt();
        assert!(orphan.validate().is_err());
        let root = std::env::temp_dir().join(format!(
            "ffxi-healing-save85-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, used.zone);
        store.write(used.clone()).unwrap();
        let mut continued = SaveStore::new(&root, used.zone).read().unwrap();
        assert_eq!(continued, used.clone());
        let mp = continued.magic.mana;
        for _ in 37..120 {
            continued.real_magic.advance_tick().unwrap();
            continued.tactical.abilities.tick();
        }
        let amount = continued.tactical.abilities.healing_amount(
            0,
            Spell::Cure,
            continued.real_magic.potency(Spell::Cure),
        );
        assert_eq!(amount, 60);
        {
            let portable_data = continued.data_mut();
            portable_data
                .health
                .heal_for_cap(amount, world_core::resources::caps(portable_data.career).hp)
        };
        continued.real_magic.resolve(true).unwrap();
        continued.tactical.abilities.clear_sealed_cast(0);
        assert_eq!(continued.magic.mana, mp);
        store.write(continued.clone()).unwrap();
        assert_eq!(store.read().unwrap(), continued);
        assert_eq!(Snapshot::decode(&old).unwrap(), before.clone());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn save86_damage_afflictions_append_without_changing_save85_and_keep_pulse_phase_on_disk() {
        use world_core::friendly_afflictions::{Effect, POISON_PERIOD};
        let before = super::tests::damage_affliction_sample();
        let old = before.encode();
        assert_eq!(old[8..12], 85u32.to_le_bytes());
        let mut used = before.clone();
        used.afflictions.apply_potent(0, Effect::Poison, 600, 12);
        used.afflictions.apply_potent(0, Effect::Blind, 600, 25);
        for _ in 0..37 {
            assert_eq!(used.afflictions.tick(), [0; 7]);
        }
        let saved = used.encode();
        assert_eq!(saved[8..12], 86u32.to_le_bytes());
        assert_eq!(saved.len(), DAMAGE_AFFLICTIONS_SIZE);
        let mut prefix = saved[..HEALING_ABILITIES_SIZE - 8].to_vec();
        prefix[8..12].copy_from_slice(&85u32.to_le_bytes());
        assert_eq!(prefix, old[..HEALING_ABILITIES_SIZE - 8]);
        assert_eq!(Snapshot::decode(&old).unwrap().encode(), old);
        assert!(std::panic::catch_unwind(|| used.encode_extended(85)).is_err());
        for offset in [0, 4, 8, 16, 17, 28, 112, 127] {
            let mut bad = saved.clone();
            bad[HEALING_ABILITIES_SIZE - 8 + offset] ^= 128;
            let end = bad.len() - 8;
            let hash = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "{offset}");
        }
        let root = std::env::temp_dir().join(format!(
            "ffxi-damage-affliction-save86-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, used.zone);
        store.write(used.clone()).unwrap();
        let mut restored = SaveStore::new(&root, used.zone).read().unwrap();
        assert_eq!(restored, used.clone());
        for _ in 37..POISON_PERIOD - 1 {
            assert_eq!(restored.afflictions.tick()[0], 0);
        }
        assert_eq!(restored.afflictions.tick()[0], 12);
        restored.health.hp -= 12;
        assert_eq!(restored.afflictions.accuracy(0, 100), 75);
        store.write(restored.clone()).unwrap();
        assert_eq!(store.read().unwrap(), restored);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn race_attributes_save96_exact_old95_prefix_strict_tail_and_paid_continue() {
        use world_core::attributes::Race;
        let (_, old) = super::tests::ranged_samples();
        let mut saved = old.clone();
        {
            let portable_data = saved.data_mut();
            portable_data.party_battle.race_attributes.adopt(
                portable_data.career,
                portable_data.inventory,
                portable_data.party_battle.attributes,
                Race::Hume,
                true,
            )
        }
        .unwrap();
        saved.validate().unwrap();
        let prefix = old.encode();
        assert_eq!(prefix[8..12], 95u32.to_le_bytes());
        let bytes = saved.encode();
        assert_eq!(bytes.len(), RACE_ATTRIBUTES_SIZE);
        assert_eq!(bytes[8..12], 96u32.to_le_bytes());
        let mut retained = bytes[..RANGED_SIZE - 8].to_vec();
        retained[8..12].copy_from_slice(&95u32.to_le_bytes());
        assert_eq!(retained, prefix[..RANGED_SIZE - 8]);
        assert_eq!(Snapshot::decode(&prefix).unwrap().encode(), prefix);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved);
        assert!(std::panic::catch_unwind(|| saved.encode_version(95)).is_err());
        for at in [0, 4, 8, 16, 24, 25, 63] {
            let mut bad = bytes.clone();
            bad[RANGED_SIZE - 8 + at] ^= 0xff;
            let end = bad.len() - 8;
            let hash = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "RAS1 field {at}");
        }
        for kind in 0..3 {
            let mut bad = bytes.clone();
            match kind {
                0 => {
                    bad.pop();
                }
                1 => bad.push(0),
                _ => bad[8..12].copy_from_slice(&97u32.to_le_bytes()),
            };
            assert!(Snapshot::decode(&bad).is_err());
        }
        let mut missing = saved.clone();
        missing.party_battle.attributes = Default::default();
        assert!(missing.validate().is_err());
        assert!(Snapshot::decode(&missing.encode_version(96)).is_err());
        let root = std::env::temp_dir().join(format!(
            "ffxi-race-attributes-save96-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, saved.zone);
        store.write(saved.clone()).unwrap();
        let restored = store.read().unwrap();
        let mut absent = super::tests::damage_recovery_authority(old.clone());
        assert!(absent.restore(crate::checkpoint(&(restored))).is_err());
        let mut continued = super::tests::damage_recovery_authority(restored);
        let mut direct = super::tests::damage_recovery_authority(saved.clone());
        for _ in 37..420 {
            continued.advance(1. / 60.).unwrap();
            direct.advance(1. / 60.).unwrap();
        }
        let done = crate::snapshot_checkpoint(
            &(continued.checkpoint()),
            42,
            crate::saved_camera(&(saved)),
        );
        assert_eq!(
            done.clone(),
            crate::snapshot_checkpoint(&(direct.checkpoint()), 42, crate::saved_camera(&(saved)))
        );
        assert_eq!(done.inventory, saved.inventory);
        assert_eq!(done.magic.mana, saved.magic.mana);
        assert_eq!(
            done.tactical.skills.encode(),
            saved.tactical.skills.encode()
        );
        let mut a = old.tactical.skills;
        let mut b = saved.tactical.skills;
        for _ in 0..128 {
            assert_eq!(a.roll(57), b.roll(57));
        }
        assert_eq!(a, b);
        store.write(done.clone()).unwrap();
        assert_eq!(store.read().unwrap(), done.clone());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn ranged_paid_last_projectile_disk_continue_cancel_and_corrupt_channel() {
        use world_core::{
            authority::{Command, Request},
            inventory::Item,
            loadout::Slot,
        };
        let (before, paid) = super::tests::ranged_projectile_samples();
        assert_eq!(before.inventory.count(Item::Pebble), 1);
        assert_eq!(paid.inventory.count(Item::Pebble), 0);
        assert_eq!(paid.inventory.equipped(Slot::Ammo), None);
        assert_eq!(paid.magic.mana, before.magic.mana);
        assert_eq!(
            paid.tactical.skills.encode(),
            before.tactical.skills.encode()
        );
        let bytes = paid.encode();
        // An aftershot can outlive its target but cannot overlap another paid
        // player action. Recovery is deliberately free to coexist with a cast.
        let (_, paid_cast) = super::tests::ranged_samples();
        let mut conflicting = paid.clone();
        while conflicting.projectile.aiming() {
            let _ = conflicting.projectile.tick();
        }
        conflicting.validate().unwrap();
        conflicting.real_magic = paid_cast.real_magic;
        conflicting.magic.mana = paid_cast.magic.mana;
        assert!(conflicting.real_magic.cast().is_some());
        assert!(conflicting
            .validate()
            .unwrap_err()
            .contains("player action channel"));
        assert!(Snapshot::decode(&conflicting.encode_version(95)).is_err());
        assert!(conflicting.projectile.cancel());
        conflicting.validate().unwrap();
        assert_eq!(
            Snapshot::decode(&conflicting.encode()).unwrap(),
            conflicting
        );
        for offset in [0, 4, 8, 16, 17, 18, 19, 20, 24, 28, 32, 56, 58, 61, 62, 95] {
            let mut bad = bytes.clone();
            bad[RANGED_SKILL_SIZE - 8 + offset] ^= 0xff;
            let end = bad.len() - 8;
            let hash = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "RCH1 offset{offset}");
        }
        let root = std::env::temp_dir().join(format!(
            "ffxi-ranged-paid-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, paid.zone);
        store.write(paid.clone()).unwrap();
        let restored = store.read().unwrap();
        assert_eq!(restored, paid);
        let mut continued = super::tests::field_magic_authority(restored.clone());
        let mut uninterrupted = super::tests::field_magic_authority(paid.clone());
        for authority in [&mut continued, &mut uninterrupted] {
            assert!(authority
                .receive(
                    &Request {
                        sequence: authority.next_sequence(),
                        command: Command::SelectTarget(None)
                    }
                    .encode()
                    .unwrap()
                )
                .unwrap());
            assert!(!authority
                .receive(
                    &Request {
                        sequence: authority.next_sequence(),
                        command: Command::FireRanged
                    }
                    .encode()
                    .unwrap()
                )
                .unwrap());
            assert_eq!(authority.state().inventory.count(Item::Pebble), 0);
        }
        for _ in 0..400 {
            continued.advance(1. / 60.).unwrap();
            uninterrupted.advance(1. / 60.).unwrap();
        }
        let done =
            crate::snapshot_checkpoint(&(continued.checkpoint()), 42, crate::saved_camera(&(paid)));
        assert_eq!(
            done.clone(),
            crate::snapshot_checkpoint(
                &(uninterrupted.checkpoint()),
                42,
                crate::saved_camera(&(paid))
            )
        );
        assert!(done.projectile.idle());
        assert_eq!(done.inventory.count(Item::Pebble), 0);
        store.write(done.clone()).unwrap();
        assert_eq!(store.read().unwrap(), done.clone());
        let mut cancelled = restored.clone();
        assert!(cancelled.projectile.cancel());
        assert!(cancelled.projectile.pending().is_none());
        assert_eq!(cancelled.inventory, restored.inventory);
        store.write(cancelled.clone()).unwrap();
        assert_eq!(store.read().unwrap(), cancelled);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn ranged_save95_exact_old94_prefix_strict_tail_paid_cast_continue_and_training() {
        use world_core::{
            jobs::{ChangeContext, Job},
            melee_skills::Skill,
        };
        let (old, paid) = super::tests::ranged_samples();
        let prefix = old.encode();
        assert_eq!(prefix[8..12], 94u32.to_le_bytes());
        let bytes = paid.encode();
        assert_eq!(bytes.len(), RANGED_SIZE);
        assert_eq!(bytes[8..12], 95u32.to_le_bytes());
        let mut retained = bytes[..DEFENSE_SIZE - 8].to_vec();
        retained[8..12].copy_from_slice(&94u32.to_le_bytes());
        assert_eq!(retained, prefix[..DEFENSE_SIZE - 8]);
        assert_eq!(Snapshot::decode(&prefix).unwrap().encode(), prefix);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), paid);
        let mut checksum = bytes.clone();
        *checksum.last_mut().unwrap() ^= 1;
        assert!(Snapshot::decode(&checksum).is_err());
        assert!(std::panic::catch_unwind(|| paid.encode_version(94)).is_err());
        for offset in [0, 3, 4, 7, 8, 15, 16, 31, 32, 63] {
            let mut invalid = bytes.clone();
            invalid[DEFENSE_SIZE - 8 + offset] ^= 1;
            let end = invalid.len() - 8;
            let hash = fingerprint(&invalid[..end]);
            invalid[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&invalid).is_err(), "RSK1 offset {offset}");
        }
        assert!(Snapshot::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut invalid = bytes.clone();
        invalid.push(0);
        assert!(Snapshot::decode(&invalid).is_err());
        let mut invalid = bytes.clone();
        invalid[8..12].copy_from_slice(&96u32.to_le_bytes());
        let end = invalid.len() - 8;
        let hash = fingerprint(&invalid[..end]);
        invalid[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Snapshot::decode(&invalid).is_err());
        for attrs in [false, true] {
            let mut invalid = paid.clone();
            if attrs {
                invalid.party_battle.attributes = Default::default();
            } else {
                invalid.party_battle.physical = Default::default();
            }
            assert!(invalid.validate().is_err());
            assert!(Snapshot::decode(&invalid.encode_version(95)).is_err());
        }
        let mut missing_defenses = bytes.clone();
        missing_defenses[COMBAT_SKILL_EXTENSION_SIZE - 8..DEFENSE_SIZE - 8].fill(0);
        let end = missing_defenses.len() - 8;
        let hash = fingerprint(&missing_defenses[..end]);
        missing_defenses[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Snapshot::decode(&missing_defenses).is_err());
        let root = std::env::temp_dir().join(format!(
            "ffxi-ranged-save95-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, paid.zone);
        store.write(paid.clone()).unwrap();
        let restored = store.read().unwrap();
        let mut absent = super::tests::damage_recovery_authority(old);
        assert!(absent.restore(crate::checkpoint(&(restored))).is_err());
        let mut continued = super::tests::damage_recovery_authority(restored.clone());
        let mut uninterrupted = super::tests::damage_recovery_authority(paid.clone());
        for _ in 37..420 {
            continued.advance(1. / 60.).unwrap();
            uninterrupted.advance(1. / 60.).unwrap();
        }
        let mut done =
            crate::snapshot_checkpoint(&(continued.checkpoint()), 42, crate::saved_camera(&(paid)));
        assert_eq!(
            done.clone(),
            crate::snapshot_checkpoint(
                &(uninterrupted.checkpoint()),
                42,
                crate::saved_camera(&(paid))
            )
        );
        assert_eq!(done.magic.mana, paid.magic.mana);
        assert_eq!(done.inventory, paid.inventory);
        assert_eq!(done.tactical.skills.encode(), paid.tactical.skills.encode());
        let mut saved_rng = restored.tactical.skills;
        let mut direct_rng = paid.tactical.skills;
        for _ in 0..128 {
            assert_eq!(saved_rng.roll(57), direct_rng.roll(57));
        }
        assert_eq!(saved_rng, direct_rng);
        let old_values = Skill::ALL.map(|s| done.tactical.skills.raw(s));
        let old_extension = done.tactical.skills.encode_extension();
        let old_defense = done.tactical.skills.encode_defense();
        for skill in Skill::RANGED {
            let mut career = done.career;
            let job = Job::Warrior;
            career
                .change_main(
                    job,
                    ChangeContext {
                        alive: true,
                        at_job_change_location: true,
                        ..Default::default()
                    },
                    world_core::job_content::rules_for(career).unwrap(),
                )
                .unwrap();
            for _ in 0..256 {
                done.tactical.skills.train(career, skill, 1);
                if done.tactical.skills.raw(skill) > 0 {
                    break;
                }
            }
            assert!(done.tactical.skills.raw(skill) > 0);
        }
        assert_eq!(Skill::ALL.map(|s| done.tactical.skills.raw(s)), old_values);
        assert_eq!(done.tactical.skills.encode_extension(), old_extension);
        assert_eq!(done.tactical.skills.encode_defense(), old_defense);
        let ranged_offers = world_core::ranged_gear::offers().unwrap();
        let carried = world_core::inventory::Item::Shortbow;
        let stored = world_core::inventory::Item::Pebble;
        assert!(ranged_offers.iter().any(|o| o.item == carried));
        assert!(ranged_offers.iter().any(|o| o.item == stored));
        assert!(done.inventory.add(carried, 1));
        assert!(done.inventory.add(stored, 1));
        assert!({
            let portable_data = done.data_mut();
            portable_data
                .storage
                .transfer(&mut portable_data.inventory, stored, 1, 1, true)
        });
        for storage_only in [false, true] {
            let mut invalid = done.clone();
            if storage_only {
                assert!(invalid.inventory.remove(carried, 1));
            }
            {
                let portable_data = invalid.data_mut();
                portable_data.tactical.skills.restore_ranged(
                    &[0; world_core::melee_skills::RANGED_RECORD_SIZE],
                    portable_data.career,
                )
            }
            .unwrap();
            assert!(invalid.validate().is_err());
            assert!(Snapshot::decode(&invalid.encode_version(95)).is_err());
        }
        done.validate().unwrap();
        store.write(done.clone()).unwrap();
        assert_eq!(store.read().unwrap(), done.clone());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn defenses_save94_exact_old93_prefix_strict_tail_paid_continue_and_training() {
        use world_core::{
            jobs::{ChangeContext, Job},
            melee_skills::Skill,
        };
        let (old, paid) = super::tests::defense_samples();
        let prefix = old.encode();
        assert_eq!(prefix[8..12], 93u32.to_le_bytes());
        let bytes = paid.encode();
        assert_eq!(bytes.len(), DEFENSE_SIZE);
        assert_eq!(bytes[8..12], 94u32.to_le_bytes());
        let mut retained = bytes[..COMBAT_SKILL_EXTENSION_SIZE - 8].to_vec();
        retained[8..12].copy_from_slice(&93u32.to_le_bytes());
        assert_eq!(retained, prefix[..COMBAT_SKILL_EXTENSION_SIZE - 8]);
        assert_eq!(Snapshot::decode(&prefix).unwrap().encode(), prefix);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), paid);
        let mut checksum = bytes.clone();
        *checksum.last_mut().unwrap() ^= 1;
        assert!(Snapshot::decode(&checksum).is_err());
        assert!(std::panic::catch_unwind(|| paid.encode_version(93)).is_err());
        for offset in [0, 3, 4, 7, 8, 15, 16, 31, 32, 63] {
            let mut invalid = bytes.clone();
            invalid[COMBAT_SKILL_EXTENSION_SIZE - 8 + offset] ^= 1;
            let end = invalid.len() - 8;
            let hash = fingerprint(&invalid[..end]);
            invalid[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&invalid).is_err(), "DEF1 offset {offset}");
        }
        assert!(Snapshot::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut invalid = bytes.clone();
        invalid.push(0);
        assert!(Snapshot::decode(&invalid).is_err());
        let mut invalid = bytes.clone();
        invalid[8..12].copy_from_slice(&95u32.to_le_bytes());
        let end = invalid.len() - 8;
        let hash = fingerprint(&invalid[..end]);
        invalid[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Snapshot::decode(&invalid).is_err());
        for attrs in [false, true] {
            let mut invalid = paid.clone();
            if attrs {
                invalid.party_battle.attributes = Default::default();
            } else {
                invalid.party_battle.physical = Default::default();
            }
            assert!(invalid.validate().is_err());
            assert!(Snapshot::decode(&invalid.encode_version(94)).is_err());
        }
        // The in-memory API already rejects removing SKX1 beneath DEF1.
        // Forge only disk bytes to test the decoder's dependency gate as well.
        let mut missing_families = bytes.clone();
        missing_families[PHYSICAL_SIZE - 8..COMBAT_SKILL_EXTENSION_SIZE - 8].fill(0);
        let end = missing_families.len() - 8;
        let hash = fingerprint(&missing_families[..end]);
        missing_families[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Snapshot::decode(&missing_families).is_err());
        let root = std::env::temp_dir().join(format!(
            "ffxi-defenses-save94-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, paid.zone);
        store.write(paid.clone()).unwrap();
        let restored = store.read().unwrap();
        let mut absent = super::tests::damage_recovery_authority(old);
        assert!(absent.restore(crate::checkpoint(&(restored))).is_err());
        let mut continued = super::tests::damage_recovery_authority(restored.clone());
        let mut uninterrupted = super::tests::damage_recovery_authority(paid.clone());
        for _ in 37..420 {
            continued.advance(1. / 60.).unwrap();
            uninterrupted.advance(1. / 60.).unwrap();
        }
        let mut done =
            crate::snapshot_checkpoint(&(continued.checkpoint()), 42, crate::saved_camera(&(paid)));
        assert_eq!(
            done.clone(),
            crate::snapshot_checkpoint(
                &(uninterrupted.checkpoint()),
                42,
                crate::saved_camera(&(paid))
            )
        );
        assert_eq!(done.magic.mana, paid.magic.mana);
        assert_eq!(done.inventory, paid.inventory);
        assert_eq!(done.tactical.skills.encode(), paid.tactical.skills.encode());
        let mut saved_rng = restored.tactical.skills;
        let mut direct_rng = paid.tactical.skills;
        for _ in 0..128 {
            assert_eq!(saved_rng.roll(57), direct_rng.roll(57));
        }
        assert_eq!(saved_rng, direct_rng);
        let old_values = Skill::ALL.map(|s| done.tactical.skills.raw(s));
        let old_extension = done.tactical.skills.encode_extension();
        for skill in Skill::DEFENSIVE {
            let mut career = done.career;
            let job = if skill == Skill::Guard {
                Job::Monk
            } else {
                Job::Warrior
            };
            career
                .change_main(
                    job,
                    ChangeContext {
                        alive: true,
                        at_job_change_location: true,
                        ..Default::default()
                    },
                    world_core::job_content::rules_for(career).unwrap(),
                )
                .unwrap();
            for _ in 0..256 {
                done.tactical.skills.train(career, skill, 1);
                if done.tactical.skills.raw(skill) > 0 {
                    break;
                }
            }
            assert!(done.tactical.skills.raw(skill) > 0);
        }
        assert_eq!(Skill::ALL.map(|s| done.tactical.skills.raw(s)), old_values);
        assert_eq!(done.tactical.skills.encode_extension(), old_extension);
        let shield_offers = world_core::shield_gear::offers().unwrap();
        let carried = shield_offers[0].item;
        let stored = shield_offers[1].item;
        assert!(done.inventory.add(carried, 1));
        assert!(done.inventory.add(stored, 1));
        assert!({
            let portable_data = done.data_mut();
            portable_data
                .storage
                .transfer(&mut portable_data.inventory, stored, 1, 1, true)
        });
        for storage_only in [false, true] {
            let mut invalid = done.clone();
            if storage_only {
                assert!(invalid.inventory.remove(carried, 1));
            }
            {
                let portable_data = invalid.data_mut();
                portable_data.tactical.skills.restore_defense(
                    &[0; world_core::melee_skills::DEFENSE_RECORD_SIZE],
                    portable_data.career,
                )
            }
            .unwrap();
            assert!(invalid.validate().is_err());
            assert!(Snapshot::decode(&invalid.encode_version(94)).is_err());
        }
        done.validate().unwrap();
        store.write(done.clone()).unwrap();
        assert_eq!(store.read().unwrap(), done.clone());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn combat_families_save93_exact_old92_prefix_strict_tail_paid_continue_and_training() {
        use world_core::{
            jobs::{ChangeContext, Job},
            melee_skills::Skill,
        };
        let (old, paid) = super::tests::combat_family_samples();
        let prefix = old.encode();
        assert_eq!(prefix[8..12], 92u32.to_le_bytes());
        let bytes = paid.encode();
        assert_eq!(bytes.len(), COMBAT_SKILL_EXTENSION_SIZE);
        assert_eq!(bytes[8..12], 93u32.to_le_bytes());
        let mut retained = bytes[..PHYSICAL_SIZE - 8].to_vec();
        retained[8..12].copy_from_slice(&92u32.to_le_bytes());
        assert_eq!(retained, prefix[..PHYSICAL_SIZE - 8]);
        assert_eq!(Snapshot::decode(&prefix).unwrap().encode(), prefix);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), paid);
        assert!(std::panic::catch_unwind(|| paid.encode_version(92)).is_err());
        for offset in [0, 3, 4, 7, 8, 15, 16, 31, 32, 63, 127, 255] {
            let mut invalid = bytes.clone();
            invalid[PHYSICAL_SIZE - 8 + offset] ^= 1;
            let end = invalid.len() - 8;
            let hash = fingerprint(&invalid[..end]);
            invalid[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&invalid).is_err(), "SKX1 offset {offset}");
        }
        assert!(Snapshot::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut invalid = bytes.clone();
        invalid.push(0);
        assert!(Snapshot::decode(&invalid).is_err());
        let mut invalid = bytes.clone();
        invalid[8..12].copy_from_slice(&94u32.to_le_bytes());
        let end = invalid.len() - 8;
        let hash = fingerprint(&invalid[..end]);
        invalid[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Snapshot::decode(&invalid).is_err());
        for attrs in [false, true] {
            let mut invalid = paid.clone();
            if attrs {
                invalid.party_battle.attributes = Default::default();
            } else {
                invalid.party_battle.physical = Default::default();
            }
            assert!(invalid.validate().is_err());
            assert!(Snapshot::decode(&invalid.encode_version(93)).is_err());
        }
        let root = std::env::temp_dir().join(format!(
            "ffxi-combat-families-save93-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, paid.zone);
        store.write(paid.clone()).unwrap();
        let restored = store.read().unwrap();
        let mut absent = super::tests::damage_recovery_authority(old);
        assert!(absent.restore(crate::checkpoint(&(restored))).is_err());
        let mut continued = super::tests::damage_recovery_authority(restored.clone());
        let mut uninterrupted = super::tests::damage_recovery_authority(paid.clone());
        for _ in 37..420 {
            continued.advance(1. / 60.).unwrap();
            uninterrupted.advance(1. / 60.).unwrap();
        }
        let mut done =
            crate::snapshot_checkpoint(&(continued.checkpoint()), 42, crate::saved_camera(&(paid)));
        assert_eq!(
            done.clone(),
            crate::snapshot_checkpoint(
                &(uninterrupted.checkpoint()),
                42,
                crate::saved_camera(&(paid))
            )
        );
        assert_eq!(done.magic.mana, paid.magic.mana);
        assert_eq!(done.inventory, paid.inventory);
        assert_eq!(done.tactical.skills.encode(), paid.tactical.skills.encode());
        let mut saved_rng = restored.tactical.skills;
        let mut direct_rng = paid.tactical.skills;
        for _ in 0..128 {
            assert_eq!(saved_rng.roll(57), direct_rng.roll(57));
        }
        assert_eq!(saved_rng, direct_rng);
        let old_values = Skill::ALL.map(|s| done.tactical.skills.raw(s));
        let mut warrior = done.career;
        warrior
            .change_main(
                Job::Warrior,
                ChangeContext {
                    alive: true,
                    at_job_change_location: true,
                    ..Default::default()
                },
                world_core::job_content::rules_for(warrior).unwrap(),
            )
            .unwrap();
        for skill in Skill::EXTENDED {
            for _ in 0..256 {
                done.tactical.skills.train(warrior, skill, 1);
                if done.tactical.skills.raw(skill) > 0 {
                    break;
                }
            }
            assert!(done.tactical.skills.raw(skill) > 0);
        }
        assert_eq!(Skill::ALL.map(|s| done.tactical.skills.raw(s)), old_values);
        let family_offers = world_core::family_weapons::offers().unwrap();
        let carried = family_offers[0].item;
        let stored = family_offers[1].item;
        assert!(done.inventory.add(carried, 1));
        assert!(done.inventory.add(stored, 1));
        assert!({
            let portable_data = done.data_mut();
            portable_data
                .storage
                .transfer(&mut portable_data.inventory, stored, 1, 1, true)
        });
        for storage_only in [false, true] {
            let mut invalid = done.clone();
            if storage_only {
                assert!(invalid.inventory.remove(carried, 1));
            }
            {
                let portable_data = invalid.data_mut();
                portable_data.tactical.skills.restore_extension(
                    &[0; world_core::melee_skills::EXTENSION_RECORD_SIZE],
                    portable_data.career,
                )
            }
            .unwrap();
            assert!(invalid.validate().is_err());
            assert!(Snapshot::decode(&invalid.encode_version(93)).is_err());
        }
        done.validate().unwrap();
        store.write(done.clone()).unwrap();
        assert_eq!(store.read().unwrap(), done.clone());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn progression_gear_save92_owned_and_stored_items_require_adopted_dependencies() {
        let (_, original) = super::tests::physical_samples();
        let mut current = original.clone();
        let weapon =
            world_core::progression_gear::offers_for(world_core::progression_gear::WEAPON_SUPPLIER)
                .unwrap()[0]
                .item;
        let armor =
            world_core::progression_gear::offers_for(world_core::progression_gear::ARMOR_SUPPLIER)
                .unwrap()[0]
                .item;
        assert!(current.inventory.add(weapon, 1));
        assert!(current.inventory.add(armor, 1));
        assert!({
            let portable_data = current.data_mut();
            portable_data
                .storage
                .transfer(&mut portable_data.inventory, armor, 1, 1, true)
        });
        current.validate().unwrap();
        let bytes = current.encode();
        assert_eq!(bytes.len(), PHYSICAL_SIZE);
        assert_eq!(bytes[8..12], 92u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), current);
        let mut missing_pack = super::tests::damage_recovery_authority(original.clone());
        assert!(missing_pack.restore(crate::checkpoint(&(current))).is_err());
        let restored = super::tests::damage_recovery_authority(current.clone());
        assert_eq!(
            crate::snapshot_checkpoint(
                &(restored.checkpoint()),
                current.zone,
                crate::saved_camera(&(current))
            ),
            current
        );
        for storage_only in [false, true] {
            let mut stored = current.clone();
            if storage_only {
                assert!(stored.inventory.remove(weapon, 1));
                assert_eq!(stored.storage.count(armor), 1);
            }
            let mut missing_pack = super::tests::damage_recovery_authority(original.clone());
            assert!(missing_pack.restore(crate::checkpoint(&(stored))).is_err());
            for missing_attributes in [false, true] {
                let mut invalid = stored.clone();
                if missing_attributes {
                    invalid.party_battle.attributes = Default::default();
                } else {
                    invalid.party_battle.physical = Default::default();
                }
                assert!(invalid.validate().is_err());
                assert!(Snapshot::decode(&invalid.encode_version(92)).is_err());
            }
        }
        let root = std::env::temp_dir().join(format!(
            "ffxi-progression-save92-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, current.zone);
        store.write(current.clone()).unwrap();
        assert_eq!(store.read().unwrap(), current);
        assert_eq!(fs::read(&store.path).unwrap(), bytes);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn physical_save92_strict_tail_old91_prefix_and_paid_disk_continue() {
        use world_core::{inventory::Item, spellbook::Spell};
        let (old, paid) = super::tests::physical_samples();
        let prefix = old.encode();
        assert_eq!(prefix[8..12], 91u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&prefix).unwrap().encode(), prefix);
        let bytes = paid.encode();
        assert_eq!(bytes[8..12], 92u32.to_le_bytes());
        assert_eq!(bytes.len(), PHYSICAL_SIZE);
        let mut retained = bytes[..ATTRIBUTES_SIZE - 8].to_vec();
        retained[8..12].copy_from_slice(&91u32.to_le_bytes());
        assert_eq!(retained, prefix[..ATTRIBUTES_SIZE - 8]);
        assert!(std::panic::catch_unwind(|| paid.encode_version(91)).is_err());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), paid);
        // Recompute the outer hash to exercise the MEL1 decoder itself.
        for offset in [0, 3, 4, 7, 8, 15, 16, 31, 63] {
            let mut bad = bytes.clone();
            bad[ATTRIBUTES_SIZE - 8 + offset] ^= 1;
            let end = bad.len() - 8;
            let hash = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "MEL1 offset {offset}");
        }
        let mut bad = bytes.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert!(Snapshot::decode(&bad).is_err());
        assert!(Snapshot::decode(&bytes[..bytes.len() - 1]).is_err());
        bad = bytes.clone();
        bad.push(0);
        assert!(Snapshot::decode(&bad).is_err());
        bad = bytes.clone();
        bad[8..12].copy_from_slice(&93u32.to_le_bytes());
        let end = bad.len() - 8;
        let hash = fingerprint(&bad[..end]);
        bad[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Snapshot::decode(&bad).is_err());
        for missing in 0..3 {
            let mut bad = paid.clone();
            match missing {
                0 => bad.party_battle.attributes = Default::default(),
                1 => bad.tactical.skills = Default::default(),
                _ => bad.afflictions = Default::default(),
            }
            assert!(bad.validate().is_err(), "missing prerequisite {missing}");
        }
        let root = std::env::temp_dir().join(format!(
            "ffxi-physical-save92-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, paid.zone);
        store.write(paid.clone()).unwrap();
        let restored = SaveStore::new(&root, paid.zone).read().unwrap();
        assert_eq!(restored, paid);
        assert_eq!(restored.inventory.count(Item::SaintlyRing), 2);
        assert_eq!(restored.real_magic.remaining(Spell::Stoneskin), 1763);
        assert!(restored.real_magic.cast().is_some());
        let mut saved_rng = restored.tactical.skills;
        let mut expected_rng = paid.tactical.skills;
        for _ in 0..128 {
            assert_eq!(saved_rng.roll(57), expected_rng.roll(57));
        }
        assert_eq!(saved_rng, expected_rng);
        let mut continued = super::tests::damage_recovery_authority(restored);
        let mut uninterrupted = super::tests::damage_recovery_authority(paid.clone());
        for _ in 37..420 {
            continued.advance(1. / 60.).unwrap();
            uninterrupted.advance(1. / 60.).unwrap();
        }
        let done =
            crate::snapshot_checkpoint(&(continued.checkpoint()), 42, crate::saved_camera(&(paid)));
        let expected = crate::snapshot_checkpoint(
            &(uninterrupted.checkpoint()),
            42,
            crate::saved_camera(&(paid)),
        );
        assert_eq!(done.clone(), expected.clone());
        assert!(done.real_magic.cast().is_none());
        assert!(done.party_battle.absorption.at(0).capacity > 0);
        assert_eq!(done.magic.mana, paid.magic.mana);
        assert_eq!(done.inventory, paid.inventory);
        assert_eq!(done.tactical.skills, paid.tactical.skills);
        store.write(done.clone()).unwrap();
        assert_eq!(store.read().unwrap(), done.clone());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn attributes_save91_preserves_old90_prefix_and_paid_cast_gear_on_disk() {
        let (old, paid) = super::tests::attribute_samples();
        let prefix = old.encode_version(90);
        let mut adopted = old;
        {
            let portable_data = adopted.data_mut();
            portable_data.party_battle.attributes.adopt(
                portable_data.career,
                portable_data.inventory,
                true,
            )
        }
        .unwrap();
        let b = adopted.encode();
        assert_eq!(b[8..12], 91u32.to_le_bytes());
        assert_eq!(b.len(), ATTRIBUTES_SIZE);
        let mut retained = b[..ENHANCING_SIZE - 8].to_vec();
        retained[8..12].copy_from_slice(&90u32.to_le_bytes());
        assert_eq!(retained, prefix[..ENHANCING_SIZE - 8]);
        assert!(std::panic::catch_unwind(|| paid.encode_version(90)).is_err());
        let b = paid.encode();
        assert_eq!(Snapshot::decode(&b).unwrap(), paid);
        for offset in [0, 4, 8, 16, 17, 63] {
            let mut bad = b.clone();
            bad[ENHANCING_SIZE - 8 + offset] ^= 1;
            let end = bad.len() - 8;
            let h = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&h.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
        let root =
            std::env::temp_dir().join(format!("ffxi-attributes-save91-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let store = SaveStore::new(&root, paid.zone);
        store.write(paid.clone()).unwrap();
        assert_eq!(store.read().unwrap(), paid);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn stoneskin_save90_paid_channel_strict_tail_and_exact_old_prefix() {
        let (old, paid) = super::tests::stoneskin_samples();
        let prefix = old.encode_version(89);
        let mut empty = old;
        empty.party_battle.enhancing.adopt();
        let b = empty.encode();
        assert_eq!(b.len(), ENHANCING_SIZE);
        assert_eq!(b[8..12], 90u32.to_le_bytes());
        let mut retained = b[..ABSORPTION_SIZE - 8].to_vec();
        retained[8..12].copy_from_slice(&89u32.to_le_bytes());
        assert_eq!(retained, prefix[..ABSORPTION_SIZE - 8]);
        assert!(std::panic::catch_unwind(|| paid.encode_version(89)).is_err());
        let b = paid.encode();
        assert_eq!(Snapshot::decode(&b).unwrap(), paid);
        for at in [0, 4, 8, 18, 63, 208, 255] {
            let mut bad = b.clone();
            bad[ABSORPTION_SIZE - 8 + at] ^= 1;
            let end = bad.len() - 8;
            let hash = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
        let mut a = super::tests::damage_recovery_authority(paid.clone());
        for _ in 37..420 {
            a.advance(1. / 60.).unwrap();
        }
        assert!(a.state().party_battle.absorption.at(0).capacity > 0);
        assert_eq!(a.state().party_battle.enhancing.player_raw(), 10);
        assert_eq!(a.state().magic.mana, paid.magic.mana);
    }
    #[test]
    fn absorption_save89_keeps_exact_save88_prefix_rejects_unknown_and_continues_paid_state() {
        let (old, adopted) = super::tests::absorption_samples();
        let before = old.encode();
        let bytes = adopted.encode();
        assert_eq!(before[8..12], 88u32.to_le_bytes());
        assert_eq!(bytes[8..12], 89u32.to_le_bytes());
        assert_eq!(bytes.len(), ABSORPTION_SIZE);
        let mut prefix = bytes[..REMEDY_SIZE - 8].to_vec();
        prefix[8..12].copy_from_slice(&88u32.to_le_bytes());
        assert_eq!(prefix, before[..REMEDY_SIZE - 8]);
        assert!(std::panic::catch_unwind(|| adopted.encode_extended(88)).is_err());
        for offset in [0, 4, 8, 16, 33, 35, 36, 88, 95] {
            let mut bad = bytes.clone();
            bad[REMEDY_SIZE - 8 + offset] ^= 128;
            let tail = bad.len() - 8;
            let hash = fingerprint(&bad[..tail]);
            bad[tail..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "{offset}");
        }
        let root = std::env::temp_dir().join(format!(
            "ffxi-absorption-save89-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = SaveStore::new(&root, adopted.zone);
        store.write(adopted.clone()).unwrap();
        let disk = store.read().unwrap();
        assert_eq!(disk, adopted);
        let hp = disk.health.hp;
        let mp = disk.magic.mana;
        let mut a = super::tests::damage_recovery_authority(disk.clone());
        for _ in 0..37 {
            a.advance(1. / 60.).unwrap();
        }
        let used =
            crate::snapshot_checkpoint(&(a.checkpoint()), disk.zone, crate::saved_camera(&(disk)));
        assert_eq!(used.party_battle.absorption.at(0).remaining, 563);
        assert_eq!(used.party_battle.absorption.at(0).capacity, 200);
        assert_eq!(used.health.hp, hp);
        assert_eq!(used.magic.mana, mp);
        store.write(used.clone()).unwrap();
        assert_eq!(store.read().unwrap(), used.clone());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn save88_remedy_refs_preserve_save87_prefix_and_the_reserved_item_on_disk() {
        use world_core::{friendly_afflictions::Effect, inventory::Item};
        let (old, paid) = super::tests::remedy_samples();
        let original = old.encode_extended(87);
        let mut tracked = old.clone();
        tracked.medicine.track(Item::Antidote).unwrap();
        let bytes = tracked.encode();
        assert_eq!(bytes[8..12], 88u32.to_le_bytes());
        let mut prefix = bytes[..FIELD_MAGIC_SIZE - 8].to_vec();
        prefix[8..12].copy_from_slice(&87u32.to_le_bytes());
        assert_eq!(prefix, original[..FIELD_MAGIC_SIZE - 8]);
        assert_eq!(
            tracked.medicine.encode().unwrap(),
            old.medicine.encode().unwrap()
        );
        assert_eq!(Snapshot::decode(&old.encode()).unwrap(), old);
        assert!(std::panic::catch_unwind(|| paid.encode_extended(87)).is_err());
        let encoded = paid.encode();
        assert_eq!(encoded.len(), REMEDY_SIZE);
        for at in [0, 4, 8, 16, 44, 45, 46, 63, 64, 68, 72, 80, 83, 511] {
            let mut bad = encoded.clone();
            bad[FIELD_MAGIC_SIZE - 8 + at] ^= 128;
            let end = bad.len() - 8;
            let hash = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "offset{at}");
        }
        let root = std::env::temp_dir().join(format!(
            "ffxi-remedy-save88-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = SaveStore::new(&root, 42);
        store.write(paid.clone()).unwrap();
        let read = SaveStore::new(&root, 42).read().unwrap();
        assert_eq!(read, paid);
        let mut live = super::tests::damage_recovery_authority(paid.clone());
        let mut continued = super::tests::damage_recovery_authority(read);
        for _ in 37..60 {
            live.advance(1. / 60.).unwrap();
            continued.advance(1. / 60.).unwrap();
        }
        assert_eq!(live.checkpoint(), continued.checkpoint());
        assert_eq!(live.state().inventory.count(Item::Antidote), 2);
        assert_eq!(live.state().inventory.count(Item::EyeDrops), 3);
        assert_eq!(live.state().inventory.count(Item::EchoDrops), 2);
        assert_eq!(live.state().afflictions.remaining(0, Effect::Poison), 0);
        assert!(live.state().afflictions.remaining(0, Effect::Blind) > 0);
        assert_eq!(live.state().magic.mana, paid.magic.mana);
        assert_eq!(live.state().health.hp, paid.health.hp);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn save87_field_cast_retains_paid_resources_legacy_prefix_and_exact_disk_continue() {
        let (old, paid) = super::tests::field_magic_samples();
        assert_eq!(Snapshot::decode(&old.encode()).unwrap(), old);
        let bytes = paid.encode();
        assert_eq!(bytes.len(), FIELD_MAGIC_SIZE);
        assert_eq!(bytes[8..12], 87u32.to_le_bytes());
        let mut legacy = paid.clone();
        legacy.field_magic = Default::default();
        let legacy_bytes = legacy.encode_extended(86);
        let mut prefix = bytes[..DAMAGE_AFFLICTIONS_SIZE - 8].to_vec();
        prefix[8..12].copy_from_slice(&86u32.to_le_bytes());
        assert_eq!(prefix, legacy_bytes[..DAMAGE_AFFLICTIONS_SIZE - 8]);
        assert!(std::panic::catch_unwind(|| paid.encode_extended(86)).is_err());
        for offset in [
            0, 4, 8, 16, 17, 32, 36, 38, 40, 41, 42, 44, 47, 48, 50, 52, 295,
        ] {
            let mut bad = bytes.clone();
            bad[DAMAGE_AFFLICTIONS_SIZE - 8 + offset] ^= 128;
            let end = bad.len() - 8;
            let hash = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "offset {offset}");
        }
        let root = std::env::temp_dir().join(format!(
            "ffxi-field-magic-save87-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, 42);
        store.write(paid.clone()).unwrap();
        let read = SaveStore::new(&root, 42).read().unwrap();
        assert_eq!(read, paid);
        let mut live = super::tests::field_magic_authority(paid);
        let mut continued = super::tests::field_magic_authority(read);
        for _ in 31..60 {
            live.advance(1. / 60.).unwrap();
            continued.advance(1. / 60.).unwrap();
        }
        assert_eq!(live.checkpoint(), continued.checkpoint());
        assert_eq!(
            live.state()
                .field_magic
                .mp(world_core::field_magic::ACTORS[0]),
            Some(95)
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn save86_new_recovery_rows_and_npc_revision_two_keep_the_paid_channel_on_disk() {
        use world_core::{party::Member, spellbook::Spell};
        let (old, paid) = super::tests::damage_recovery_samples();
        assert_eq!(old.party_battle.recovery_revision(), 1);
        let old_bytes = old.encode();
        assert_eq!(Snapshot::decode(&old_bytes).unwrap().encode(), old_bytes);
        let m = Member::SanDoriaHealer;
        assert_eq!(paid.party_battle.actor(m).spell, Spell::Poisona as u16);
        assert_eq!(
            paid.party_battle.actor(m).mp,
            old.party_battle.actor(m).mp - 8
        );
        let mut a = super::tests::damage_recovery_authority(paid.clone());
        for _ in 0..31 {
            a.advance(1. / 60.).unwrap();
        }
        let saved = crate::snapshot_checkpoint(&(a.checkpoint()), 42, crate::saved_camera(&(paid)));
        let root = std::env::temp_dir().join(format!(
            "ffxi-new-recovery-save86-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, 42);
        store.write(saved.clone()).unwrap();
        let read = SaveStore::new(&root, 42).read().unwrap();
        assert_eq!(read, saved.clone());
        assert!(read.real_magic.knows(read.career, Spell::Poisona));
        assert!(read.real_magic.knows(read.career, Spell::Blindna));
        let mut continued = super::tests::damage_recovery_authority(read);
        for _ in 31..60 {
            a.advance(1. / 60.).unwrap();
            continued.advance(1. / 60.).unwrap();
        }
        assert_eq!(a.checkpoint(), continued.checkpoint());
        assert_eq!(
            continued
                .state()
                .afflictions
                .remaining(0, world_core::friendly_afflictions::Effect::Poison),
            0
        );
        assert_eq!(
            continued.state().party_battle.actor(m).mp,
            paid.party_battle.actor(m).mp
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn save85_companion_healing_revision_two_restores_paid_cast_and_keeps_revision_one_exact() {
        use world_core::party::Member;
        let before = super::tests::companion_healing_sample();
        let old = before.encode();
        let mut used = before.clone();
        super::tests::start_companion_sealed_cast(&mut used);
        let m = Member::SanDoriaHealer;
        let mp = used.party_battle.actor(m).mp;
        for _ in 0..37 {
            {
                let portable_data = used.data_mut();
                portable_data.party_battle.tick(
                    portable_data.career.party(),
                    None,
                    [false; 6],
                    [[true; 7]; 6],
                    &mut portable_data.health.hp,
                    world_core::resources::caps(portable_data.career).hp,
                )
            };
            used.tactical.abilities.tick();
        }
        assert!(used.party_battle.casting_pose(m).is_some());
        let paid = used.encode();
        assert_eq!(paid.len(), old.len());
        assert_eq!(paid[8..12], 85u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&old).unwrap().encode(), old);
        let root = std::env::temp_dir().join(format!(
            "ffxi-companion-healing-save85-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, used.zone);
        store.write(used.clone()).unwrap();
        let restored = SaveStore::new(&root, used.zone).read().unwrap();
        assert_eq!(restored, used.clone());
        assert_eq!(restored.tactical.abilities.healing_revision(), 2);
        assert_eq!(restored.party_battle.actor(m).mp, mp);
        // Called off, the cast gives its MP back.
        let whole = restored.party_battle.member_mana(m);
        assert!(whole > mp);
        let mut orphan = restored;
        orphan
            .party_battle
            .set_order(world_core::party_battle::Order::Hold);
        assert!(orphan.validate().is_err());
        {
            let portable_data = orphan.data_mut();
            portable_data
                .tactical
                .abilities
                .reconcile_casts(portable_data.real_magic, portable_data.party_battle)
        };
        orphan.validate().unwrap();
        assert_eq!(orphan.party_battle.actor(m).mp, whole);
        assert!(
            orphan
                .tactical
                .abilities
                .recast(m as u8, Ability::DivineSeal)
                > 0
        );
        store.write(orphan.clone()).unwrap();
        assert_eq!(store.read().unwrap(), orphan);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn save84_convert_revision_keeps_prior_chakra_readable_and_paid_resources_on_disk() {
        let mut before = super::tests::support_sample();
        {
            let portable_data = before.data_mut();
            portable_data.real_magic.adopt_support(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = before.data_mut();
            portable_data
                .tactical
                .abilities
                .adopt(portable_data.career, true)
        }
        .unwrap();
        assert!(before.tactical.abilities.begin(0, Ability::Chakra, true));
        let original = before.encode();
        assert_eq!(Snapshot::decode(&original).unwrap().encode(), original);
        let mut used = before.clone();
        let caps = world_core::resources::caps(used.career);
        used.health.hp = 17;
        used.magic.mana = caps.mp;
        assert!(used.tactical.abilities.begin(0, Ability::Convert, true));
        let saved = used.encode();
        assert_eq!(saved.len(), original.len());
        assert_eq!(saved[8..12], 84u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&saved).unwrap(), used.clone());
        let mut future = saved.clone();
        future[EXPANDED_GROUP_SIZE - 4..EXPANDED_GROUP_SIZE].copy_from_slice(&3u32.to_le_bytes());
        let end = future.len() - 8;
        let checksum = fingerprint(&future[..end]);
        future[end..].copy_from_slice(&checksum.to_le_bytes());
        assert!(Snapshot::decode(&future).is_err());
        let root = std::env::temp_dir().join(format!(
            "ffxi-convert-save84-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, used.zone);
        store.write(used.clone()).unwrap();
        assert_eq!(
            SaveStore::new(&root, used.zone).read().unwrap(),
            used.clone()
        );
        assert_eq!(used.tactical.abilities.recast(0, Ability::Chakra), 18_000);
        assert_eq!(used.tactical.abilities.recast(0, Ability::Convert), 36_000);
        assert_eq!(Snapshot::decode(&original).unwrap(), before.clone());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn save84_instant_ability_tail_keeps_save83_exact_and_survives_disk_continue() {
        let mut before = super::tests::support_sample();
        {
            let portable_data = before.data_mut();
            portable_data.real_magic.adopt_support(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = before.data_mut();
            portable_data
                .tactical
                .abilities
                .adopt(portable_data.career, true)
        }
        .unwrap();
        let old = before.encode_extended(83);
        assert_eq!(Snapshot::decode(&old).unwrap(), before.clone());
        assert_eq!(Snapshot::decode(&old).unwrap().encode_extended(83), old);

        // Recasts remain valid after changing away from the job that paid them.
        let mut used = before.clone();
        assert!(used.tactical.abilities.begin(0, Ability::Chakra, true));
        for _ in 0..37 {
            used.tactical.abilities.tick();
        }
        let saved = used.encode();
        assert_eq!(saved[8..12], 84u32.to_le_bytes());
        assert_eq!(saved.len(), ABILITY_EXTENSION_SIZE);
        let mut prefix = saved[..EXPANDED_GROUP_SIZE - 8].to_vec();
        prefix[8..12].copy_from_slice(&83u32.to_le_bytes());
        assert_eq!(prefix, old[..EXPANDED_GROUP_SIZE - 8]);
        assert_eq!(Snapshot::decode(&saved).unwrap(), used.clone());
        assert!(std::panic::catch_unwind(|| used.encode_extended(83)).is_err());
        for offset in [0, 4, 8, 16, 18, 32, 33, 34, 36, 38, 87] {
            let mut bad = saved.clone();
            bad[EXPANDED_GROUP_SIZE - 8 + offset] ^= 128;
            let end = bad.len() - 8;
            let checksum = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&checksum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "extension offset {offset}");
        }
        let root = std::env::temp_dir().join(format!(
            "ffxi-instant-save84-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let disk = SaveStore::new(&root, used.zone);
        disk.write(used.clone()).unwrap();
        let mut continued = SaveStore::new(&root, used.zone).read().unwrap();
        assert_eq!(continued, used.clone());
        assert_eq!(
            continued.tactical.abilities.recast(0, Ability::Chakra),
            17_963
        );
        for _ in 37..18_000 {
            continued.tactical.abilities.tick();
        }
        assert!(continued.tactical.abilities.requires_extension_record());
        disk.write(continued.clone()).unwrap();
        assert_eq!(disk.read().unwrap(), continued);
        assert_eq!(continued.encode()[8..12], 84u32.to_le_bytes());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn save105_appends_qubia_attempt_without_changing_save104_prefix() {
        let mut saved = super::tests::companion_healing_sample();
        let old = saved.encode_extended(104);
        let mut attempt = [0; world_core::qubia_challenge::RECORD_SIZE];
        attempt[..4].copy_from_slice(&0x3142_5151u32.to_le_bytes());
        attempt[4] = world_core::qubia_challenge::Phase::Failed as u8;
        attempt[8..12].copy_from_slice(&1u32.to_le_bytes());
        saved.qubia_challenge = world_core::qubia_challenge::Progress::decode(&attempt).unwrap();
        assert_eq!(old.len(), JAB8_SIZE);
        let bytes = saved.encode();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 105);
        assert_eq!(bytes.len(), QUBIA_SIZE);
        assert_eq!(&bytes[12..JAB8_SIZE - 8], &old[12..JAB8_SIZE - 8]);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
    }
    #[test]
    fn save106_appends_horlais_progress_without_changing_save105_prefix() {
        let mut saved = super::tests::support_sample();
        let old = saved.encode_extended(105);
        let mut attempt = [0; world_core::horlais_challenge::RECORD_SIZE];
        attempt[..4].copy_from_slice(&0x3143_484fu32.to_le_bytes());
        attempt[4] = world_core::horlais_challenge::Phase::Failed as u8;
        attempt[8..12].copy_from_slice(&1u32.to_le_bytes());
        saved.horlais_challenge =
            world_core::horlais_challenge::Progress::decode(&attempt).unwrap();
        assert_eq!(old.len(), QUBIA_SIZE);
        let bytes = saved.encode();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 106);
        assert_eq!(bytes.len(), HORLAIS_SIZE);
        assert_eq!(&bytes[12..QUBIA_SIZE - 8], &old[12..QUBIA_SIZE - 8]);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        assert_eq!(
            Snapshot::decode(&old).unwrap().horlais_challenge,
            Default::default()
        );
    }
    #[test]
    fn save107_appends_castle_zvahl_progress_without_changing_save106_prefix() {
        let mut saved = super::tests::support_sample();
        let old = saved.encode_extended(106);
        let mut attempt = [0; world_core::castle_zvahl_challenge::RECORD_SIZE];
        attempt[..4].copy_from_slice(&0x3143_5a43u32.to_le_bytes());
        attempt[4] = world_core::castle_zvahl_challenge::Phase::Failed as u8;
        attempt[8..12].copy_from_slice(&1u32.to_le_bytes());
        saved.castle_zvahl_challenge =
            world_core::castle_zvahl_challenge::Progress::decode(&attempt).unwrap();
        assert_eq!(old.len(), HORLAIS_SIZE);
        let bytes = saved.encode();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 107);
        assert_eq!(bytes.len(), CASTLE_ZVAHL_SIZE);
        assert_eq!(&bytes[12..HORLAIS_SIZE - 8], &old[12..HORLAIS_SIZE - 8]);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        assert_eq!(
            Snapshot::decode(&old).unwrap().castle_zvahl_challenge,
            Default::default()
        );
    }
    #[test]
    fn save108_appends_general_merits_and_keeps_save107_readable() {
        let mut saved = super::tests::support_sample();
        let old = saved.encode_extended(107);
        saved.merits.earn(world_core::merits::POINTS_PER_EXCESS);
        {
            let portable_data = saved.data_mut();
            portable_data
                .general_merits
                .spend_strength(&mut portable_data.merits)
        }
        .unwrap();
        let bytes = saved.encode();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 108);
        assert_eq!(bytes.len(), GENERAL_MERITS_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let legacy = Snapshot::decode(&old).unwrap();
        assert_eq!(legacy.general_merits, Default::default());
        assert_eq!(legacy.career, saved.career);
        assert_eq!(legacy.inventory, saved.inventory);
    }
    #[test]
    fn save109_appends_stona_viruna_companion_cooldowns_and_keeps_save108_readable() {
        let mut saved = super::tests::support_sample();
        let old = saved.encode_extended(108);
        for member in world_core::party::Member::ALL {
            saved.career.recruit_companion(member).unwrap();
        }
        for member in world_core::party::Member::ALL[..5].iter().copied() {
            saved.career.invite_companion(member).unwrap();
        }
        saved.party_battle = world_core::party_battle::State::adopt(saved.career).unwrap();
        saved.party_battle.adopt_tiered_magic().unwrap();
        saved.party_battle.adopt_status_recovery().unwrap();
        let bytes = saved.encode();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 109);
        assert_eq!(bytes.len(), STATUS_RECOVERY_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        assert!(!Snapshot::decode(&old)
            .unwrap()
            .party_battle
            .status_recovery_enabled());
        assert!(std::panic::catch_unwind(|| saved.encode_extended(108)).is_err());
    }
    #[test]
    fn save110_appends_vitality_merits_and_keeps_save109_readable() {
        let mut saved = super::tests::support_sample();
        for member in world_core::party::Member::ALL {
            saved.career.recruit_companion(member).unwrap();
        }
        for member in world_core::party::Member::ALL[..5].iter().copied() {
            saved.career.invite_companion(member).unwrap();
        }
        saved.party_battle = world_core::party_battle::State::adopt(saved.career).unwrap();
        saved.party_battle.adopt_tiered_magic().unwrap();
        saved.party_battle.adopt_status_recovery().unwrap();
        let old = saved.encode();
        saved.merits.earn(world_core::merits::POINTS_PER_EXCESS);
        {
            let portable_data = saved.data_mut();
            portable_data
                .general_merits
                .spend_vitality(&mut portable_data.merits)
        }
        .unwrap();
        let bytes = saved.encode();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 110);
        assert_eq!(bytes.len(), GENERAL_VITALITY_SIZE);
        let decoded = Snapshot::decode(&bytes).unwrap();
        assert_eq!(decoded.clone(), saved.clone());
        assert_eq!(decoded.general_merits.vitality(), 1);
        let legacy = Snapshot::decode(&old).unwrap();
        assert_eq!(legacy.general_merits, Default::default());
        assert!(legacy.party_battle.status_recovery_enabled());
    }
    #[test]
    fn save111_appends_combat_curse_after_gmv1_and_keeps_save110_readable() {
        let mut saved = super::tests::companion_healing_sample();
        saved.merits.earn(world_core::merits::POINTS_PER_EXCESS);
        {
            let portable_data = saved.data_mut();
            portable_data
                .general_merits
                .spend_vitality(&mut portable_data.merits)
        }
        .unwrap();
        let old = saved.encode();
        assert_eq!(u32::from_le_bytes(old[8..12].try_into().unwrap()), 110);
        saved.party_battle.apply_combat_curse(0);
        saved.party_battle.apply_combat_curse(4);
        let bytes = saved.encode();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 111);
        assert_eq!(bytes.len(), CURSE_CURSNA_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let legacy = Snapshot::decode(&old).unwrap();
        assert_eq!(legacy.general_merits.vitality(), 1);
        assert_eq!(legacy.party_battle.combat_curse().remaining(0), 0);
        assert!(std::panic::catch_unwind(|| saved.encode_extended(110)).is_err());
    }
    #[test]
    fn holy_water_pending_use_survives_serialized_continue_and_pays_once() {
        use world_core::{
            authority::{Command, Request},
            inventory::Item,
        };
        let (_, mut saved) = super::tests::remedy_samples();
        saved.medicine.cancel(0);
        saved.party_battle.apply_combat_curse(0);
        let mut live = super::tests::damage_recovery_authority(saved.clone());
        assert!(live
            .receive(
                &Request {
                    sequence: live.next_sequence(),
                    command: Command::UseMedicine(Item::HolyWater),
                }
                .encode()
                .unwrap()
            )
            .unwrap());
        for _ in 0..37 {
            live.advance(1. / 60.).unwrap();
        }
        let pending = crate::snapshot_checkpoint(
            &(live.checkpoint()),
            saved.zone,
            crate::saved_camera(&(saved)),
        );
        let restored = Snapshot::decode(&pending.encode()).unwrap();
        assert_eq!(restored.clone(), pending.clone());
        assert_eq!(restored.medicine.current_item(0), Item::HolyWater);
        assert_eq!(restored.medicine.remaining(0), 23);
        let mut continued = super::tests::damage_recovery_authority(restored.clone());
        for _ in 0..23 {
            continued.advance(1. / 60.).unwrap();
        }
        let complete = continued.checkpoint();
        assert_eq!(complete.party_battle.combat_curse().remaining(0), 0);
        assert_eq!(complete.inventory.count(Item::HolyWater), 2);
        for _ in 0..120 {
            continued.advance(1. / 60.).unwrap();
        }
        assert_eq!(continued.checkpoint().inventory.count(Item::HolyWater), 2);
    }
    #[test]
    fn save112_appends_dexterity_after_curse_and_keeps_save111_readable() {
        let mut saved = super::tests::companion_healing_sample();
        saved.merits.earn(world_core::merits::POINTS_PER_EXCESS);
        {
            let portable_data = saved.data_mut();
            portable_data
                .general_merits
                .spend_dexterity(&mut portable_data.merits)
        }
        .unwrap();
        saved.party_battle.apply_combat_curse(0);
        let old = saved.encode();
        assert_eq!(u32::from_le_bytes(old[8..12].try_into().unwrap()), 112);
        assert_eq!(old.len(), GENERAL_DEXTERITY_SIZE);
        let mut predecessor = saved.clone();
        predecessor.general_merits = {
            let portable_data = predecessor.data_mut();
            portable_data
                .general_merits
                .respec(&mut portable_data.merits)
        }
        .map(|_| Default::default())
        .unwrap();
        let legacy = predecessor.encode();
        assert_eq!(u32::from_le_bytes(legacy[8..12].try_into().unwrap()), 111);
        let decoded = Snapshot::decode(&old).unwrap();
        assert_eq!(decoded.clone(), saved.clone());
        assert_eq!(decoded.general_merits.dexterity(), 1);
        assert_eq!(Snapshot::decode(&legacy).unwrap(), predecessor.clone());
        assert!(std::panic::catch_unwind(|| saved.encode_extended(111)).is_err());
    }
    #[test]
    fn save113_appends_remaining_attributes_and_keeps_save112_readable() {
        let mut saved = super::tests::companion_healing_sample();
        saved.merits.earn(world_core::merits::POINTS_PER_EXCESS * 5);
        {
            let portable_data = saved.data_mut();
            portable_data
                .general_merits
                .spend_dexterity(&mut portable_data.merits)
        }
        .unwrap();
        saved.party_battle.apply_combat_curse(0);
        let old = saved.encode();
        assert_eq!(u32::from_le_bytes(old[8..12].try_into().unwrap()), 112);
        {
            let portable_data = saved.data_mut();
            portable_data
                .general_merits
                .spend_agility(&mut portable_data.merits)
        }
        .unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data
                .general_merits
                .spend_intelligence(&mut portable_data.merits)
        }
        .unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data
                .general_merits
                .spend_mind(&mut portable_data.merits)
        }
        .unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data
                .general_merits
                .spend_charisma(&mut portable_data.merits)
        }
        .unwrap();
        let bytes = saved.encode();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 113);
        assert_eq!(bytes.len(), GENERAL_ATTRIBUTE_EXTENSION_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let decoded_old = Snapshot::decode(&old).unwrap();
        assert_eq!(decoded_old.general_merits.dexterity(), 1);
        assert_eq!(decoded_old.general_merits.agility(), 0);
        assert!(std::panic::catch_unwind(|| saved.encode_extended(112)).is_err());

        let root = std::env::temp_dir().join(format!(
            "ffxi-general-attributes-save113-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, saved.zone);
        store.write(saved.clone()).unwrap();
        assert_eq!(store.read().unwrap(), saved.clone());
        fs::write(&store.path, &old).unwrap();
        assert_eq!(store.read().unwrap(), decoded_old.clone());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn save114_appends_group1_merits_and_keeps_save113_readable() {
        let mut saved = super::tests::companion_healing_sample();
        saved.merits.earn(world_core::merits::POINTS_PER_EXCESS * 9);
        {
            let portable_data = saved.data_mut();
            portable_data
                .general_merits
                .spend_agility(&mut portable_data.merits)
        }
        .unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data
                .group1_merits
                .spend_evasion(&mut portable_data.merits)
        }
        .unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data
                .group1_merits
                .spend_hp(&mut portable_data.merits)
        }
        .unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data
                .group1_merits
                .spend_mp(&mut portable_data.merits)
        }
        .unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data
                .group1_merits
                .spend_enhancing(&mut portable_data.merits)
        }
        .unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data
                .group1_merits
                .spend_enfeebling(&mut portable_data.merits)
        }
        .unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data
                .group1_merits
                .spend_elemental(&mut portable_data.merits)
        }
        .unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data
                .group1_merits
                .spend_healing(&mut portable_data.merits)
        }
        .unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data
                .group1_merits
                .spend_divine(&mut portable_data.merits)
        }
        .unwrap();
        let bytes = saved.encode();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 114);
        assert_eq!(bytes.len(), GROUP1_MERITS_SIZE);
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        assert_eq!(Snapshot::decode(&bytes).unwrap().group1_merits.hp(), 1);
        assert_eq!(Snapshot::decode(&bytes).unwrap().group1_merits.mp(), 1);
        assert_eq!(
            Snapshot::decode(&bytes).unwrap().group1_merits.enhancing(),
            1
        );
        assert_eq!(
            Snapshot::decode(&bytes).unwrap().group1_merits.enfeebling(),
            1
        );
        assert_eq!(
            Snapshot::decode(&bytes).unwrap().group1_merits.elemental(),
            1
        );
        assert_eq!(Snapshot::decode(&bytes).unwrap().group1_merits.healing(), 1);
        assert_eq!(Snapshot::decode(&bytes).unwrap().group1_merits.divine(), 1);
        assert_eq!(Snapshot::decode(&bytes).unwrap().group1_merits.healing(), 1);
        assert!(std::panic::catch_unwind(|| saved.encode_extended(113)).is_err());

        // Save114 itself can carry the old G1M1 Evasion payload. Re-sign the
        // bounded save after replacing only that 16-byte appended record.
        let mut legacy_record_saved = saved.clone();
        {
            let portable_data = legacy_record_saved.data_mut();
            portable_data
                .group1_merits
                .respec(&mut portable_data.merits)
        }
        .unwrap();
        {
            let portable_data = legacy_record_saved.data_mut();
            portable_data
                .group1_merits
                .spend_evasion(&mut portable_data.merits)
        }
        .unwrap();
        let mut legacy_record = legacy_record_saved.encode();
        let group1_start = legacy_record.len() - 8 - world_core::merits::GROUP1_RECORD_SIZE;
        let group1_end = group1_start + world_core::merits::GROUP1_RECORD_SIZE;
        let mut old_group1 = [0; world_core::merits::GROUP1_RECORD_SIZE];
        old_group1[..4].copy_from_slice(b"G1M1");
        old_group1[4..8].copy_from_slice(&1u32.to_le_bytes());
        old_group1[8] = 1;
        old_group1[10..14].copy_from_slice(
            &world_core::area::fingerprint(
                b"group1-combat-skills-v1:evasion:authored-cap4-plus1-skill-per-rank",
            )
            .to_le_bytes()[..4],
        );
        legacy_record[group1_start..group1_end].copy_from_slice(&old_group1);
        let checksum_start = legacy_record.len() - 8;
        let checksum = fingerprint(&legacy_record[..checksum_start]);
        legacy_record[checksum_start..].copy_from_slice(&checksum.to_le_bytes());
        assert_eq!(
            Snapshot::decode(&legacy_record).unwrap(),
            legacy_record_saved.clone()
        );

        // A pre-enhancing G1M3 record retains its three existing allocations
        // when decoded through the unchanged save114 envelope.
        let mut g1m3_saved = legacy_record_saved.clone();
        {
            let portable_data = g1m3_saved.data_mut();
            portable_data
                .group1_merits
                .respec(&mut portable_data.merits)
        }
        .unwrap();
        {
            let portable_data = g1m3_saved.data_mut();
            portable_data
                .group1_merits
                .spend_evasion(&mut portable_data.merits)
        }
        .unwrap();
        {
            let portable_data = g1m3_saved.data_mut();
            portable_data
                .group1_merits
                .spend_hp(&mut portable_data.merits)
        }
        .unwrap();
        {
            let portable_data = g1m3_saved.data_mut();
            portable_data
                .group1_merits
                .spend_mp(&mut portable_data.merits)
        }
        .unwrap();
        let mut g1m3_record = g1m3_saved.encode();
        let g1m3_start = g1m3_record.len() - 8 - world_core::merits::GROUP1_RECORD_SIZE;
        let g1m3_end = g1m3_start + world_core::merits::GROUP1_RECORD_SIZE;
        let mut old_group1 = [0; world_core::merits::GROUP1_RECORD_SIZE];
        old_group1[..4].copy_from_slice(b"G1M3");
        old_group1[4..8].copy_from_slice(&3u32.to_le_bytes());
        old_group1[8] = 1;
        old_group1[9] = 1;
        old_group1[10] = 1;
        old_group1[11..16].copy_from_slice(
            &world_core::area::fingerprint(
                b"group1-merits-v3:evasion-cap4-plus1-skill;hp-cap8-plus10;mp-cap8-plus10",
            )
            .to_le_bytes()[..5],
        );
        g1m3_record[g1m3_start..g1m3_end].copy_from_slice(&old_group1);
        let checksum_start = g1m3_record.len() - 8;
        let checksum = fingerprint(&g1m3_record[..checksum_start]);
        g1m3_record[checksum_start..].copy_from_slice(&checksum.to_le_bytes());
        assert_eq!(Snapshot::decode(&g1m3_record).unwrap(), g1m3_saved.clone());

        let mut predecessor = saved.clone();
        {
            let portable_data = predecessor.data_mut();
            portable_data
                .group1_merits
                .respec(&mut portable_data.merits)
        }
        .unwrap();
        let old = predecessor.encode();
        assert_eq!(u32::from_le_bytes(old[8..12].try_into().unwrap()), 113);
        assert_eq!(old.len(), GENERAL_ATTRIBUTE_EXTENSION_SIZE);
        let decoded = Snapshot::decode(&old).unwrap();
        assert_eq!(decoded.clone(), predecessor.clone());
        assert_eq!(decoded.group1_merits.evasion(), 0);
        assert_eq!(decoded.group1_merits.hp(), 0);
        assert_eq!(decoded.general_merits.agility(), 1);
    }
    #[test]
    fn save115_appends_companion_ai_cooldowns_and_keeps_save114_prefix() {
        let mut saved = super::tests::companion_healing_sample();
        saved.merits.earn(world_core::merits::POINTS_PER_EXCESS);
        {
            let portable_data = saved.data_mut();
            portable_data
                .group1_merits
                .spend_evasion(&mut portable_data.merits)
        }
        .unwrap();
        let predecessor = saved.encode();
        assert_eq!(predecessor.len(), GROUP1_MERITS_SIZE);
        saved.party_battle.adopt_ai_recasts().unwrap();
        let bytes = saved.encode();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 115);
        assert_eq!(bytes.len(), COMPANION_AI_SIZE);
        assert_eq!(&bytes[..8], &predecessor[..8]);
        assert_eq!(
            &bytes[12..GROUP1_MERITS_SIZE - 8],
            &predecessor[12..GROUP1_MERITS_SIZE - 8]
        );
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let old = Snapshot::decode(&predecessor).unwrap();
        assert!(!old.party_battle.ai_recasts_used());
        assert!(std::panic::catch_unwind(|| saved.encode_extended(114)).is_err());

        let root = std::env::temp_dir().join(format!(
            "ffxi-companion-ai-save115-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, saved.zone);
        store.write(saved.clone()).unwrap();
        assert_eq!(store.read().unwrap(), saved.clone());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn wave_a_lifetime_merits_require_save119_and_reject_a_forged_save118_envelope() {
        let mut saved = wave_a_sample();
        let mut old = saved.encode_extended(118);
        saved
            .merits
            .earn(world_core::merits::POOL_CAP * world_core::merits::POINTS_PER_EXCESS);
        for _ in 0..2 {
            {
                let portable_data = saved.data_mut();
                portable_data
                    .general_merits
                    .spend_strength(&mut portable_data.merits)
            }
            .unwrap();
        }
        saved.merits.earn(2 * world_core::merits::POINTS_PER_EXCESS);
        assert!(saved.merits.lifetime_format());
        assert_eq!(saved.merits.points(), world_core::merits::POOL_CAP);
        assert_eq!(saved.merits.earned(), world_core::merits::POOL_CAP + 2);
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &119u32.to_le_bytes());
        assert_eq!(&bytes[MNK_TOOLKIT_SIZE - 8..MNK_TOOLKIT_SIZE - 4], b"MRT3");
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        assert!(std::panic::catch_unwind(|| saved.encode_extended(118)).is_err());
        old[MNK_TOOLKIT_SIZE - 8..MERITS_SIZE - 8]
            .copy_from_slice(&bytes[MNK_TOOLKIT_SIZE - 8..MERITS_SIZE - 8]);
        let end = old.len() - 8;
        let sum = fingerprint(&old[..end]);
        old[end..].copy_from_slice(&sum.to_le_bytes());
        assert!(Snapshot::decode(&old).unwrap_err().contains("save119"));
    }

    #[test]
    fn wave_a_merit_budget_counts_paladin_and_preexisting_external_sinks() {
        let mut saved = wave_a_sample();
        saved.merits.earn(3 * world_core::merits::POINTS_PER_EXCESS);
        {
            let portable_data = saved.data_mut();
            portable_data
                .general_merits
                .spend_strength(&mut portable_data.merits)
        }
        .unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data
                .group1_merits
                .spend_evasion(&mut portable_data.merits)
        }
        .unwrap();
        saved.merits.spend_point().unwrap();
        let mut book = saved.paladin_rewards.encode();
        book[17] = 1;
        saved.paladin_rewards = world_core::paladin_rewards::Book::decode(&book).unwrap();
        saved.validate().unwrap();
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
        book[17] = 2;
        let mut overallocated = saved.clone();
        overallocated.paladin_rewards = world_core::paladin_rewards::Book::decode(&book).unwrap();
        assert!(overallocated
            .validate()
            .unwrap_err()
            .contains("earned pool"));
        assert!(Snapshot::decode(&overallocated.encode()).is_err());
        // Keeping the points unspent while also inventing a PRW1 rank is refused.
        let mut unspent = wave_a_sample();
        unspent.merits.earn(world_core::merits::POINTS_PER_EXCESS);
        book[17] = 1;
        unspent.paladin_rewards = world_core::paladin_rewards::Book::decode(&book).unwrap();
        assert!(unspent.validate().is_err());
    }

    #[test]
    fn wave_a_save119_preserves_save118_prefix_and_paid_invincible_on_disk() {
        use world_core::paladin::{Ability, UseContext};
        let mut saved = wave_a_sample();
        let old = saved.encode_extended(118);
        assert_eq!(old.len(), OTHER_NATIONS_SIZE);
        let empty_extended = saved.encode_extended(119);
        assert_eq!(Snapshot::decode(&empty_extended).unwrap(), saved.clone());
        assert_eq!(
            &empty_extended[12..OTHER_NATIONS_SIZE - 8],
            &old[12..OTHER_NATIONS_SIZE - 8]
        );
        assert!({
            let portable_data = saved.data_mut();
            portable_data.paladin.begin(
                portable_data.career,
                Ability::Invincible,
                UseContext {
                    ready: true,
                    ..Default::default()
                },
                Default::default(),
            )
        }
        .is_some());
        for _ in 0..47 {
            {
                let portable_data = saved.data_mut();
                portable_data.paladin.tick(portable_data.career, true)
            };
        }
        let bytes = saved.encode();
        assert_eq!(&bytes[8..12], &119u32.to_le_bytes());
        assert_eq!(bytes.len(), WAVE_A_SIZE);
        assert_eq!(
            &bytes[12..OTHER_NATIONS_SIZE - 8],
            &old[12..OTHER_NATIONS_SIZE - 8]
        );
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        assert!(std::panic::catch_unwind(|| saved.encode_extended(118)).is_err());
        let predecessor = Snapshot::decode(&old).unwrap();
        assert_eq!(predecessor.paladin, Default::default());
        assert_eq!(predecessor.paladin_rewards, Default::default());
        assert_eq!(predecessor.encode_extended(118), old);
        let root = std::env::temp_dir().join(format!(
            "ffxi-wave-a-save119-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, saved.zone);
        store.write(saved.clone()).unwrap();
        let mut continued = store.read().unwrap();
        let remaining = continued.paladin.remaining(Ability::Invincible);
        {
            let portable_data = continued.data_mut();
            portable_data.paladin.tick(portable_data.career, true)
        };
        assert_eq!(
            continued.paladin.remaining(Ability::Invincible),
            remaining - 1
        );
        assert_eq!(
            continued.paladin.recast(Ability::Invincible),
            saved.paladin.recast(Ability::Invincible) - 1
        );
        store.write(continued.clone()).unwrap();
        assert_eq!(store.read().unwrap(), continued);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn wave_a_save119_restores_paid_reprisal_without_repaying_or_resetting_the_cast() {
        let mut saved = wave_a_sample();
        assert!({
            let portable_data = saved.data_mut();
            portable_data.paladin.learn_reprisal(portable_data.career)
        });
        assert!({
            let portable_data = saved.data_mut();
            portable_data.paladin.begin_reprisal(
                portable_data.career,
                portable_data.magic.mana,
                true,
            )
        });
        saved.magic.mana -= world_core::paladin::REPRISAL_MP;
        for _ in 0..17 {
            {
                let portable_data = saved.data_mut();
                portable_data.paladin.tick(portable_data.career, true)
            };
        }
        let remaining = saved.paladin.reprisal_cast_ticks();
        assert!(remaining > 0);
        let paid_mana = saved.magic.mana;
        let root = std::env::temp_dir().join(format!(
            "ffxi-wave-a-reprisal-save119-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, saved.zone);
        store.write(saved.clone()).unwrap();
        let mut restored = store.read().unwrap();
        assert_eq!(restored, saved.clone());
        for _ in 0..remaining {
            {
                let portable_data = restored.data_mut();
                portable_data.paladin.tick(portable_data.career, true)
            };
        }
        assert_eq!(restored.paladin.reprisal_cast_ticks(), 0);
        assert_eq!(
            restored.paladin.reprisal_remaining(),
            world_core::paladin::REPRISAL_DURATION
        );
        assert_eq!(restored.magic.mana, paid_mana);
        assert!(restored.paladin.reprisal_recast() > 0);
        assert!(!{
            let portable_data = restored.data_mut();
            portable_data.paladin.begin_reprisal(
                portable_data.career,
                portable_data.magic.mana,
                true,
            )
        });
        assert_eq!(Snapshot::decode(&restored.encode()).unwrap(), restored);
        store.write(restored.clone()).unwrap();
        assert_eq!(store.read().unwrap(), restored);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn wave_a_save119_keeps_extended_support_rewards_and_rejects_resealed_conflicts() {
        use world_core::{
            jobs::{ChangeContext, Job},
            paladin::Ability,
        };
        let saved = wave_a_extended_support_sample();
        let bytes = saved.encode();
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let loaded = Snapshot::decode(&bytes).unwrap();
        assert_eq!(loaded.career.support().selected(), Some(Job::Paladin));
        assert_eq!(loaded.paladin_rewards.count(), 1);
        assert!(loaded.paladin.active(Ability::Sentinel));
        assert!(std::panic::catch_unwind(|| saved.encode_extended(118)).is_err());
        let support_start = OTHER_NATIONS_SIZE - 8;
        for (at, value) in [
            (support_start, b'X'),
            (support_start + 4, 99),
            (support_start + 16, Job::Warrior as u8),
            (support_start + 17, 1),
        ] {
            let mut bad = bytes.clone();
            bad[at] = value;
            let end = bad.len() - 8;
            let sum = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&sum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "support offset {at}");
        }
        let mut legacy = saved.clone();
        assert!(legacy
            .career
            .select_support(
                Some(Job::WhiteMage),
                ChangeContext {
                    alive: true,
                    at_job_change_location: true,
                    ..Default::default()
                }
            )
            .unwrap());
        {
            let portable_data = legacy.data_mut();
            portable_data.paladin.reconcile(
                portable_data.career,
                true,
                portable_data.paladin_rewards.merits(),
            )
        };
        let caps = world_core::resources::caps(legacy.career);
        legacy.health.hp = legacy.health.hp.min(caps.hp);
        legacy.magic.clamp_to_cap(caps.mp);
        legacy.validate().unwrap();
        let mut conflict = legacy.encode();
        conflict[support_start + 16] = Job::Paladin as u8;
        let end = conflict.len() - 8;
        let sum = fingerprint(&conflict[..end]);
        conflict[end..].copy_from_slice(&sum.to_le_bytes());
        assert!(
            Snapshot::decode(&conflict).is_err(),
            "a nonempty legacy selection cannot be replaced by the sidecar"
        );
    }

    #[test]
    fn save118_appends_other_nation_missions_and_keeps_save117_prefix() {
        let mut saved = super::tests::companion_healing_sample();
        saved.merits.earn(world_core::merits::POINTS_PER_EXCESS);
        {
            let portable_data = saved.data_mut();
            portable_data
                .group1_merits
                .spend_evasion(&mut portable_data.merits)
        }
        .unwrap();
        saved.party_battle.adopt_ai_recasts().unwrap();
        saved.party_battle.adopt_status_recovery().unwrap();
        saved.party_battle.adopt_cursna().unwrap();
        saved.party_battle.adopt_status_cleanse().unwrap();
        // A genuine save117 predecessor: roster-only experience too.
        let mut paladin = world_core::jobs::Career::start_campaign_encounters(
            world_core::jobs::Job::Paladin,
            world_core::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let rules = world_core::job_content::rules_for(paladin).unwrap();
        paladin.award(400, rules).unwrap();
        saved
            .career
            .restore_roster_xp(&paladin.encode_roster_xp())
            .unwrap();
        assert!(!saved.other_nations.used());
        let predecessor = saved.encode();
        assert_eq!(
            u32::from_le_bytes(predecessor[8..12].try_into().unwrap()),
            117
        );
        assert_eq!(predecessor.len(), ROSTER_XP_SIZE);

        // Adopt a served nation and take its first rank, without needing any
        // authored row: availability is the content gate's question, not the
        // record's.
        let mut state = world_core::other_nations::State::default();
        assert!(state
            .adopt(world_core::other_nations::Nation::Windurst)
            .unwrap());
        assert!(state.accept(world_core::other_nations::Nation::Windurst));
        assert!(state.advance(world_core::other_nations::Nation::Windurst));
        saved.other_nations = state;

        let bytes = saved.encode();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 118);
        assert_eq!(bytes.len(), OTHER_NATIONS_SIZE);
        // The whole save117 prefix is byte-identical; only the tail is appended.
        assert_eq!(&bytes[..8], &predecessor[..8]);
        assert_eq!(
            &bytes[12..ROSTER_XP_SIZE - 8],
            &predecessor[12..ROSTER_XP_SIZE - 8]
        );
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let old = Snapshot::decode(&predecessor).unwrap();
        assert!(!old.other_nations.used());
        assert!(std::panic::catch_unwind(|| saved.encode_extended(117)).is_err());

        let root = std::env::temp_dir().join(format!(
            "ffxi-other-nation-save118-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, saved.zone);
        store.write(saved.clone()).unwrap();
        assert_eq!(store.read().unwrap(), saved.clone());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn save117_appends_roster_job_experience_and_keeps_save116_prefix() {
        let mut saved = super::tests::companion_healing_sample();
        // A genuine save116 predecessor: the full cleanse chain, then adoption.
        saved.merits.earn(world_core::merits::POINTS_PER_EXCESS);
        {
            let portable_data = saved.data_mut();
            portable_data
                .group1_merits
                .spend_evasion(&mut portable_data.merits)
        }
        .unwrap();
        saved.party_battle.adopt_ai_recasts().unwrap();
        saved.party_battle.adopt_status_recovery().unwrap();
        saved.party_battle.adopt_cursna().unwrap();
        saved.party_battle.adopt_status_cleanse().unwrap();
        assert!(!saved.career.roster_xp_used());
        let predecessor = saved.encode();
        assert_eq!(
            u32::from_le_bytes(predecessor[8..12].try_into().unwrap()),
            116
        );
        assert_eq!(predecessor.len(), STATUS_CLEANSE_SIZE);

        // A roster-only job's earned EXP is written by the ordinary award path;
        // its record is job-order based, so it restores into any career.
        let mut paladin = world_core::jobs::Career::start_campaign_encounters(
            world_core::jobs::Job::Paladin,
            world_core::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let rules = world_core::job_content::rules_for(paladin).unwrap();
        assert_eq!(paladin.award(700, rules).unwrap(), 700);
        assert!(paladin.roster_xp_used());
        assert_eq!(paladin.xp_of(world_core::jobs::Job::Paladin), 700);
        let frozen_before = world_core::jobs::Job::ALL.map(|job| saved.career.xp_of(job));
        saved
            .career
            .restore_roster_xp(&paladin.encode_roster_xp())
            .unwrap();
        assert_eq!(saved.career.xp_of(world_core::jobs::Job::Paladin), 700);
        // The frozen six-job array is untouched by a roster-only award.
        assert_eq!(
            world_core::jobs::Job::ALL.map(|job| saved.career.xp_of(job)),
            frozen_before
        );

        let bytes = saved.encode();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 117);
        assert_eq!(bytes.len(), ROSTER_XP_SIZE);
        // The whole save116 prefix is byte-identical; only the tail is appended.
        assert_eq!(&bytes[..8], &predecessor[..8]);
        assert_eq!(
            &bytes[12..STATUS_CLEANSE_SIZE - 8],
            &predecessor[12..STATUS_CLEANSE_SIZE - 8]
        );
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let old = Snapshot::decode(&predecessor).unwrap();
        assert!(!old.career.roster_xp_used());
        assert_eq!(old.career.xp_of(world_core::jobs::Job::Paladin), 0);
        // A stale format cannot express roster-only experience.
        assert!(std::panic::catch_unwind(|| saved.encode_extended(116)).is_err());

        let root = std::env::temp_dir().join(format!(
            "ffxi-roster-xp-save117-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, saved.zone);
        store.write(saved.clone()).unwrap();
        assert_eq!(store.read().unwrap(), saved.clone());
        fs::remove_dir_all(root).unwrap();
    }
    /// A damaged or foreign roster record is refused, never clamped.
    #[test]
    fn roster_experience_record_rejects_foreign_and_damaged_bytes() {
        let mut career = world_core::jobs::Career::start_campaign_encounters(
            world_core::jobs::Job::Warrior,
            world_core::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let record = career.encode_roster_xp();
        assert_eq!(record.len(), world_core::jobs::ROSTER_XP_RECORD);
        assert!(record[16..].iter().all(|b| *b == 0));
        career.restore_roster_xp(&record).unwrap();
        assert!(!career.roster_xp_used());

        // Wrong extent, unknown magic, unknown revision and a reordered job set
        // must all fail rather than silently rewrite progress.
        let short = record;
        assert!(career
            .restore_roster_xp(&short[..record.len() - 1])
            .is_err());
        let mut magic = record;
        magic[0] = b'Y';
        assert!(career.restore_roster_xp(&magic).is_err());
        let mut revision = record;
        revision[4] = 9;
        assert!(career.restore_roster_xp(&revision).is_err());
        let mut identity = record;
        identity[8] ^= 0xff;
        assert!(career.restore_roster_xp(&identity).is_err());

        // A restored value above the earned cap is refused by career validation
        // rather than clamped: u32::MAX is above every authored threshold.
        let rules = world_core::job_content::rules_for(career).unwrap();
        let mut out_of_bounds = record;
        out_of_bounds[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        career.restore_roster_xp(&out_of_bounds).unwrap();
        assert!(career.validate(rules).is_err());
    }
    #[test]
    fn save116_appends_companion_cleanse_cooldowns_and_keeps_save115_prefix() {
        let mut saved = super::tests::companion_healing_sample();
        // Reproduce a genuine save115 state so the append is proven against the
        // immediately preceding format, not an older prefix.
        saved.merits.earn(world_core::merits::POINTS_PER_EXCESS);
        {
            let portable_data = saved.data_mut();
            portable_data
                .group1_merits
                .spend_evasion(&mut portable_data.merits)
        }
        .unwrap();
        saved.party_battle.adopt_ai_recasts().unwrap();
        saved.party_battle.adopt_status_recovery().unwrap();
        saved.party_battle.adopt_cursna().unwrap();
        let predecessor = saved.encode();
        assert_eq!(
            u32::from_le_bytes(predecessor[8..12].try_into().unwrap()),
            115
        );
        assert_eq!(predecessor.len(), COMPANION_AI_SIZE);

        saved.party_battle.adopt_status_cleanse().unwrap();
        let bytes = saved.encode();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 116);
        assert_eq!(bytes.len(), STATUS_CLEANSE_SIZE);
        // The whole save115 prefix is byte-identical; only the tail is appended.
        assert_eq!(&bytes[..8], &predecessor[..8]);
        assert_eq!(
            &bytes[12..COMPANION_AI_SIZE - 8],
            &predecessor[12..COMPANION_AI_SIZE - 8]
        );
        assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
        let old = Snapshot::decode(&predecessor).unwrap();
        assert!(!old.party_battle.status_cleanse_used());
        // A stale format cannot express the adopted pack.
        assert!(std::panic::catch_unwind(|| saved.encode_extended(115)).is_err());

        let root = std::env::temp_dir().join(format!(
            "ffxi-companion-cleanse-save116-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, saved.zone);
        store.write(saved.clone()).unwrap();
        assert_eq!(store.read().unwrap(), saved.clone());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn save67_book_owns_casts_while_old_prefixes_and_earned_progress_remain_recoverable() {
        use world_core::spellbook::{Scroll, Spell};
        let mut s = super::tests::support_sample();
        {
            let portable_data = s.data_mut();
            portable_data.real_magic.adopt_support(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = s.data_mut();
            portable_data
                .tactical
                .abilities
                .adopt(portable_data.career, true)
        }
        .unwrap();
        let old = s.encode();
        assert_eq!(&old[8..12], &66u32.to_le_bytes());
        {
            let portable_data = s.data_mut();
            portable_data
                .real_magic
                .adopt_control(portable_data.career, true)
        }
        .unwrap();
        for scroll in [Scroll::Sleep, Scroll::Refresh] {
            s.inventory.add(scroll.item(), 1);
            {
                let portable_data = s.data_mut();
                portable_data.real_magic.learn_scroll(
                    &mut portable_data.career,
                    &mut portable_data.inventory,
                    scroll,
                    portable_data.journey,
                )
            }
            .unwrap();
        }
        {
            let portable_data = s.data_mut();
            portable_data.real_magic.begin_friendly(
                Spell::Refresh,
                None,
                portable_data.career,
                &mut portable_data.magic.mana,
            )
        }
        .unwrap();
        for _ in 0..37 {
            s.real_magic.advance_tick().unwrap();
        }
        let bytes = s.encode();
        assert_eq!(&bytes[8..12], &67u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), s.clone());
        assert!(std::panic::catch_unwind(|| s.encode_extended(66)).is_err());
        let root = std::env::temp_dir().join(format!(
            "ffxi-control-save67-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, s.zone);
        store.write(s.clone()).unwrap();
        assert_eq!(store.read().unwrap(), s.clone());
        fs::remove_dir_all(root).unwrap();
        let mut alien = s.clone();
        alien
            .battle_group
            .controls
            .apply(0x01064007, Spell::Sleep, 1);
        assert!(alien.validate().is_err());
        assert_eq!(Snapshot::decode(&old).unwrap().encode(), old);
        for offset in [
            0, 4, 8, 19, 27, 575, 576, 580, 584, 592, 596, 607, 608, 1919,
        ] {
            let mut bad = bytes.clone();
            bad[ABILITIES_SIZE - 8 + offset] ^= 128;
            let end = bad.len() - 8;
            let checksum = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&checksum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err(), "{offset}");
        }
    }
    #[test]
    fn save78_recovery_preserves_old_paid_cast_and_rejects_unknowns() {
        use world_core::spellbook::{Scroll, Spell};
        let mut old = super::tests::support_sample();
        {
            let portable_data = old.data_mut();
            portable_data.real_magic.adopt_support(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = old.data_mut();
            portable_data
                .tactical
                .abilities
                .adopt(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = old.data_mut();
            portable_data
                .real_magic
                .adopt_control(portable_data.career, true)
        }
        .unwrap();
        old.inventory.add(Scroll::Refresh.item(), 1);
        {
            let portable_data = old.data_mut();
            portable_data.real_magic.learn_scroll(
                &mut portable_data.career,
                &mut portable_data.inventory,
                Scroll::Refresh,
                portable_data.journey,
            )
        }
        .unwrap();
        {
            let portable_data = old.data_mut();
            portable_data.real_magic.begin_friendly(
                Spell::Refresh,
                None,
                portable_data.career,
                &mut portable_data.magic.mana,
            )
        }
        .unwrap();
        for _ in 0..37 {
            old.real_magic.advance_tick().unwrap();
        }
        old.validate().unwrap();
        let original = old.encode();
        let mut next = old.clone();
        {
            let portable_data = next.data_mut();
            portable_data.afflictions.adopt(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = next.data_mut();
            portable_data
                .real_magic
                .adopt_additional(portable_data.career, true)
        }
        .unwrap();
        next.party_battle.adopt_additional().unwrap();
        next.validate().unwrap();
        let b = next.encode();
        assert_eq!(b[8..12], 78u32.to_le_bytes());
        assert_eq!(b.len(), ADDITIONAL_SIZE);
        let loaded = Snapshot::decode(&b).unwrap();
        assert_eq!(loaded.clone(), next.clone());
        assert_eq!(Snapshot::decode(&original).unwrap(), old.clone());
        assert_eq!(loaded.real_magic.cast(), old.real_magic.cast());
        assert_eq!(
            loaded.real_magic.remaining(Spell::Refresh),
            old.real_magic.remaining(Spell::Refresh)
        );
        assert_eq!(loaded.magic, old.magic);
        assert_eq!(loaded.career, old.career);
        assert!(std::panic::catch_unwind(|| next.encode_extended(77)).is_err());
        for at in [
            FINALE_SIZE - 8,
            FINALE_SIZE,
            FINALE_SIZE + 8,
            FINALE_SIZE + 24,
            ADDITIONAL_SIZE - world_core::party_battle::ADDITIONAL_SIZE - 8,
            ADDITIONAL_SIZE - 9,
        ] {
            let mut bad = b.clone();
            bad[at] ^= 0x80;
            let sum = fingerprint(&bad[..ADDITIONAL_SIZE - 8]);
            bad[ADDITIONAL_SIZE - 8..].copy_from_slice(&sum.to_le_bytes());
            assert!(
                Snapshot::decode(&bad).is_err(),
                "accepted corrupt recovery byte {at}"
            );
        }
    }
    #[test]
    fn save79_medicine_appends_without_changing_save78_and_keeps_reserved_item() {
        use world_core::{friendly_afflictions::Effect, inventory::Item};
        let mut old = super::tests::support_sample();
        {
            let portable_data = old.data_mut();
            portable_data.real_magic.adopt_support(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = old.data_mut();
            portable_data
                .tactical
                .abilities
                .adopt(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = old.data_mut();
            portable_data
                .real_magic
                .adopt_control(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = old.data_mut();
            portable_data.afflictions.adopt(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = old.data_mut();
            portable_data
                .real_magic
                .adopt_additional(portable_data.career, true)
        }
        .unwrap();
        old.party_battle.adopt_additional().unwrap();
        let original = old.encode();
        let mut next = old.clone();
        {
            let portable_data = next.data_mut();
            portable_data.medicine.adopt(portable_data.career, true)
        }
        .unwrap();
        let b = next.encode();
        assert_eq!(b[8..12], 79u32.to_le_bytes());
        assert_eq!(b.len(), MEDICINE_SIZE);
        assert_eq!(
            b[12..ADDITIONAL_SIZE - 8],
            original[12..ADDITIONAL_SIZE - 8]
        );
        assert_eq!(Snapshot::decode(&b).unwrap(), next.clone());
        assert_eq!(Snapshot::decode(&original).unwrap(), old.clone());
        assert!(std::panic::catch_unwind(|| next.encode_extended(78)).is_err());
        next.inventory.add(Item::EchoDrops, 2);
        next.afflictions.apply(0, Effect::Silence, 1200);
        assert!(next.medicine.begin(0));
        for _ in 0..19 {
            assert!(!next.medicine.tick(0, false));
        }
        next.validate().unwrap();
        let paid = next.encode();
        let saved = Snapshot::decode(&paid).unwrap();
        assert_eq!(saved.clone(), next.clone());
        assert_eq!(saved.inventory.count(Item::EchoDrops), 2);
        assert_eq!(saved.medicine.remaining(0), 41);
        for at in [
            ADDITIONAL_SIZE - 8,
            ADDITIONAL_SIZE - 4,
            ADDITIONAL_SIZE,
            ADDITIONAL_SIZE + 8,
            ADDITIONAL_SIZE + 36,
            MEDICINE_SIZE - 9,
        ] {
            let mut bad = paid.clone();
            bad[at] ^= 0x80;
            let sum = fingerprint(&bad[..MEDICINE_SIZE - 8]);
            bad[MEDICINE_SIZE - 8..].copy_from_slice(&sum.to_le_bytes());
            assert!(
                Snapshot::decode(&bad).is_err(),
                "accepted corrupt medicine {at}"
            );
        }
    }
}

#[cfg(test)]
mod kazham_save_tests {
    use super::*;
    #[test]
    fn save80_appends_pass_without_rewriting_save79_and_rejects_unknowns_or_downgrade() {
        let mut old = tests::support_sample();
        {
            let portable_data = old.data_mut();
            portable_data.real_magic.adopt_support(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = old.data_mut();
            portable_data
                .tactical
                .abilities
                .adopt(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = old.data_mut();
            portable_data
                .real_magic
                .adopt_control(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = old.data_mut();
            portable_data.afflictions.adopt(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = old.data_mut();
            portable_data
                .real_magic
                .adopt_additional(portable_data.career, true)
        }
        .unwrap();
        old.party_battle.adopt_additional().unwrap();
        {
            let portable_data = old.data_mut();
            portable_data.medicine.adopt(portable_data.career, true)
        }
        .unwrap();
        let original = old.encode();
        assert_eq!(original[8..12], 79u32.to_le_bytes());
        let mut next = old.clone();
        {
            let portable_data = next.data_mut();
            portable_data.kazham.adopt(portable_data.career, true)
        }
        .unwrap();
        let b = next.encode();
        assert_eq!(b[8..12], 80u32.to_le_bytes());
        assert_eq!(b.len(), KAZHAM_SIZE);
        assert_eq!(b[12..MEDICINE_SIZE - 8], original[12..MEDICINE_SIZE - 8]);
        assert_eq!(Snapshot::decode(&b).unwrap(), next.clone());
        assert_eq!(Snapshot::decode(&original).unwrap(), old.clone());
        assert!(std::panic::catch_unwind(|| next.encode_extended(79)).is_err());
        for at in [
            MEDICINE_SIZE - 8,
            MEDICINE_SIZE - 4,
            MEDICINE_SIZE,
            MEDICINE_SIZE + 13,
            KAZHAM_SIZE - 9,
        ] {
            let mut bad = b.clone();
            bad[at] ^= 128;
            let check = fingerprint(&bad[..KAZHAM_SIZE - 8]);
            bad[KAZHAM_SIZE - 8..].copy_from_slice(&check.to_le_bytes());
            assert!(
                Snapshot::decode(&bad).is_err(),
                "accepted Kazham corruption{at}"
            );
        }
        let mut bad = old.clone();
        assert!(bad
            .inventory
            .add(world_core::inventory::Item::GhelsbaChestKey, 1));
        assert!(bad.validate().is_err());
        let root = std::env::temp_dir().join(format!(
            "ffxi-kazham-save80-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = SaveStore::new(&root, next.zone);
        store.write(next.clone()).unwrap();
        assert_eq!(store.read().unwrap(), next.clone());
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
pub(crate) mod lightbringer_save_tests {
    use super::*;
    fn legacy_lightbringer_identity() -> u64 {
        let mut bytes =
            b"lightbringer-dolls-v1:shared-mighty-half-hp-once:retry120:host60:no-refill".to_vec();
        bytes.extend(world_core::special_abilities::identity().to_le_bytes());
        for id in [
            world_core::nation_mission::finale::GUARDIAN,
            world_core::nation_mission::finale::NIOS[0],
            world_core::nation_mission::finale::NIOS[1],
        ] {
            bytes.extend(
                world_core::enemies::builtin()
                    .unwrap()
                    .actor(id)
                    .unwrap()
                    .reference
                    .encode(),
            );
        }
        world_core::area::fingerprint(&bytes)
    }

    pub(crate) fn legacy_lightbringer_sample() -> (Snapshot, Vec<u8>, Vec<u8>) {
        let mut saved = ordinary_ability_tests::fountain_book_sample();
        {
            let portable_data = saved.data_mut();
            portable_data.kazham.adopt(portable_data.career, true)
        }
        .unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data.lightbringer.adopt(portable_data.finale, true)
        }
        .unwrap();
        let current = saved.encode();
        assert_eq!(&current[8..12], &82u32.to_le_bytes());
        let mut legacy = current.clone();
        legacy[8..12].copy_from_slice(&81u32.to_le_bytes());
        let record = &mut legacy[KAZHAM_SIZE - 8..LIGHTBRINGER_SIZE - 8];
        record[..4].copy_from_slice(b"LBD1");
        record[4..8].copy_from_slice(&1u32.to_le_bytes());
        record[8..16].copy_from_slice(&legacy_lightbringer_identity().to_le_bytes());
        let checksum = fingerprint(&legacy[..LIGHTBRINGER_SIZE - 8]);
        legacy[LIGHTBRINGER_SIZE - 8..].copy_from_slice(&checksum.to_le_bytes());
        (saved, current, legacy)
    }

    #[test]
    fn ambient_legacy_lightbringer_81_82_keep_reader_semantics_with_zero_roster_extension() {
        let (saved, current, legacy) = legacy_lightbringer_sample();
        for bytes in [legacy, current] {
            let predecessor = Snapshot::decode(&bytes).unwrap();
            assert_eq!(predecessor.clone(), saved.clone());
            let natural = predecessor.encode();
            let extended = predecessor.encode_extended(144);
            assert!(extended[BARD_TEMPO_SIZE - 8..AMBIENT_SIZE - 8]
                .iter()
                .all(|b| *b == 0));
            let resumed = Snapshot::decode(&extended).unwrap();
            assert_eq!(resumed.clone(), predecessor.clone());
            assert_eq!(resumed.encode(), natural);
            assert!(!resumed.ambient.used());
        }
    }

    #[test]
    fn save82_appends_adoption_and_retains_exact_save80_fields() {
        let mut old = ordinary_ability_tests::fountain_book_sample();
        {
            let portable_data = old.data_mut();
            portable_data.kazham.adopt(portable_data.career, true)
        }
        .unwrap();
        let original = old.encode();
        assert_eq!(original[8..12], 80u32.to_le_bytes());
        let mut next = old.clone();
        assert!({
            let portable_data = next.data_mut();
            portable_data.lightbringer.adopt(portable_data.finale, true)
        }
        .unwrap());
        assert!(!{
            let portable_data = next.data_mut();
            portable_data.lightbringer.adopt(portable_data.finale, true)
        }
        .unwrap());
        let bytes = next.encode();
        assert_eq!(bytes[8..12], 82u32.to_le_bytes());
        assert_eq!(bytes.len(), LIGHTBRINGER_SIZE);
        let mut prefix = bytes[..KAZHAM_SIZE - 8].to_vec();
        prefix[8..12].copy_from_slice(&80u32.to_le_bytes());
        assert_eq!(prefix, original[..KAZHAM_SIZE - 8]);
        assert_eq!(Snapshot::decode(&original).unwrap(), old.clone());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), next.clone());
        assert!(std::panic::catch_unwind(|| next.encode_version(81)).is_err());
        let mut legacy = bytes.clone();
        legacy[8..12].copy_from_slice(&81u32.to_le_bytes());
        let record = &mut legacy[KAZHAM_SIZE - 8..LIGHTBRINGER_SIZE - 8];
        record[..4].copy_from_slice(b"LBD1");
        record[4..8].copy_from_slice(&1u32.to_le_bytes());
        record[8..16].copy_from_slice(&legacy_lightbringer_identity().to_le_bytes());
        let check = fingerprint(&legacy[..LIGHTBRINGER_SIZE - 8]);
        legacy[LIGHTBRINGER_SIZE - 8..].copy_from_slice(&check.to_le_bytes());
        assert_eq!(Snapshot::decode(&legacy).unwrap(), next.clone());

        let mut mislabeled = bytes.clone();
        mislabeled[8..12].copy_from_slice(&81u32.to_le_bytes());
        let check = fingerprint(&mislabeled[..LIGHTBRINGER_SIZE - 8]);
        mislabeled[LIGHTBRINGER_SIZE - 8..].copy_from_slice(&check.to_le_bytes());
        assert!(Snapshot::decode(&mislabeled).is_err());
        for offset in [
            KAZHAM_SIZE - 8,
            KAZHAM_SIZE - 4,
            KAZHAM_SIZE,
            LIGHTBRINGER_SIZE - 9,
        ] {
            let mut bad = bytes.clone();
            bad[offset] ^= 0x80;
            let sum = fingerprint(&bad[..LIGHTBRINGER_SIZE - 8]);
            bad[LIGHTBRINGER_SIZE - 8..].copy_from_slice(&sum.to_le_bytes());
            assert!(Snapshot::decode(&bad).is_err());
        }
    }
}
