//! Atomic character-wide persistence for host-coordinated travel.
//! The active record owns character progress; other records retain world-local positions.
//! Journal27 stores save40 roster records; Journal28 stores save42 companion
//! resources and cast state across visited areas.
//! Journal29 carries save43 nation-mission records as shared character progress.
//! Journal30 carries save44 quest logs across all visited areas.
#[cfg(test)]
mod presentation_tests;

use crate::{
    identity::Profile,
    save::{
        fingerprint, SaveStore, Snapshot, ABILITIES_SIZE, ADDITIONAL_SIZE, AFFLICTIONS_SIZE,
        AMBIENT_SIZE, AREA_SIZE, BARD_SIZE, BARD_TEMPO_SIZE, BATTLE_SIZE, BEASTMASTER_SIZE,
        CAREER_SIZE, COMMERCE_SIZE, COMPANION_AI_SIZE, COMPANION_BATTLE_SIZE, COMPANION_MAGIC_SIZE,
        CONTROL_SIZE, CRYSTAL_SIZE, CURSE_CURSNA_SIZE, DRAGOON_SIZE, ENCOUNTER_SIZE,
        ENEMY_MAGIC_SIZE, EQUIPMENT_SIZE, FALL_SIZE, FINALE_SIZE, GENERAL_ATTRIBUTE_EXTENSION_SIZE,
        GENERAL_DEXTERITY_SIZE, GENERAL_MERITS_SIZE, GENERAL_VITALITY_SIZE, GROUP1_MERITS_SIZE,
        GROUP_SIZE, HAND_SIZE, INVENTORY_SIZE, ITEM_USE_SIZE, JAB8_SIZE, KAZHAM_SIZE,
        LIGHTBRINGER_SIZE, LIMIT_SIZE, LOOT_SIZE, MAAT_SIZE, MAGIC75_SIZE, MANAFONT_SIZE, MAX_SIZE,
        MEDICINE_SIZE, MELEE_SIZE, MISSION_SIZE, MOTION_SIZE, OBJECTIVE_SIZE, OTHER_NATIONS_SIZE,
        PARTY_COMBAT_SIZE, PARTY_MAGIC_SIZE, PARTY_SIZE, PET_SIZE, POISON_SIZE,
        PUPPETMASTER_AUXILIARY_SIZE, PUPPETMASTER_CIRCUITS_SIZE, PUPPETMASTER_DAMAGE_SIZE,
        PUPPETMASTER_EFFECTS_SIZE, PUPPETMASTER_FEEDBACK_SIZE, PUPPETMASTER_GEAR_EFFECTS_SIZE,
        PUPPETMASTER_INSTANCE_SIZE, PUPPETMASTER_SIZE, PUPPETMASTER_STRINGING_SIZE,
        PUPPETMASTER_TOOLKIT_SIZE, PUPPETMASTER_TRIAL_RUNTIME_SIZE, PUPPETMASTER_TRIAL_SIZE,
        PUPPETMASTER_TRIGGERS_SIZE, QUEST_SIZE, RANK7_SIZE, REAL_SIZE, ROSTER_XP_SIZE, ROYAL_SIZE,
        SECRET_SIZE, SIZE, SPECIAL_SIZE, STAFF_SIZE, STARS_SIZE, STATUS_CLEANSE_SIZE,
        STATUS_RECOVERY_SIZE, STEAL_SIZE, STORAGE_SIZE, STUDY_SIZE, SUMMONER_SIZE, SUPPORT_SIZE,
        TACTICAL_SIZE, WAVE_A_SIZE, WAVE_B_SIZE, WAVE_D_DRK_SIZE, WAVE_D_RNG_SIZE, WAVE_D_SAM_SIZE,
    },
};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};

const MAGIC: &[u8; 8] = b"FFXIJRNL";
const HEADER: usize = 48;
pub const MAX_WORLDS: usize = 1024;
const INSTANCE_TRAILER: usize = 16;
const MAX_BYTES: usize = HEADER + MAX_WORLDS * AMBIENT_SIZE + INSTANCE_TRAILER + AMBIENT_SIZE + 8;
/// Conditional journal129 carries used mixed-native history in framed records.
const MIXED_JOURNAL_VERSION: u32 = 129;
/// Conditional journal130: the journal129 framing, chosen only when a record
/// is a save148 (used Chains of Promathia records); only it may carry save148.
const PROMATHIA_JOURNAL_VERSION: u32 = 130;
/// Conditional journal131: the journal129 framing, chosen only when a record
/// is a save149 (used Treasures of Aht Urhgan records, 28B); only it may
/// carry save149, and it may carry save148 records beside them.
const AHT_URHGAN_JOURNAL_VERSION: u32 = 131;
/// Conditional journal133 introduces WHE1 save151 records.
const WINDURST_EXPERIMENT_JOURNAL_VERSION: u32 = 133;
/// Conditional journal134 introduces WHC1 save152 and permits older frames.
const WINDURST_CHARGE_JOURNAL_VERSION: u32 = 134;
const FIRE_WITNESS_JOURNAL_VERSION: u32 = 135;
/// re751: conditional journal136 introduces TEL1 save154 records (used
/// teleport registrations) and permits every older frame beside them.
const WARP_NETWORK_JOURNAL_VERSION: u32 = 136;
const _: () = assert!(WARP_NETWORK_JOURNAL_VERSION != crate::presentation::JOURNAL_VERSION);
/// re772: conditional journal137 introduces AXT1 save155 records (a
/// population above the inline 128 rows) and permits every older frame
/// beside them. Builds before re772 refuse it.
const ACTOR_EXTENSION_JOURNAL_VERSION: u32 = 137;
const _: () = assert!(ACTOR_EXTENSION_JOURNAL_VERSION != crate::presentation::JOURNAL_VERSION);
/// re775: conditional journal138 introduces MOG1 save156 records (a used
/// Mog Safe or an open Mog House visit) and permits every older frame
/// beside them. Builds before re775 refuse it.
const MOG_HOUSE_JOURNAL_VERSION: u32 = 138;
const _: () = assert!(MOG_HOUSE_JOURNAL_VERSION != crate::presentation::JOURNAL_VERSION);
/// re794: conditional journal139 introduces RMT1 save157 records (used
/// retail merits) and permits every older frame beside them. Builds before
/// re794 refuse it.
const RETAIL_MERITS_JOURNAL_VERSION: u32 = 139;
const _: () = assert!(RETAIL_MERITS_JOURNAL_VERSION != crate::presentation::JOURNAL_VERSION);
/// re795: conditional journal140 introduces XJ2 save158 records (an unlocked
/// Geomancer or Rune Fencer) and permits every older frame beside them.
/// Builds before re795 refuse it.
const EXPANSION_JOBS_JOURNAL_VERSION: u32 = 140;
const _: () = assert!(EXPANSION_JOBS_JOURNAL_VERSION != crate::presentation::JOURNAL_VERSION);
/// re797: conditional journal141 introduces WTG1 save159 records (Wings of
/// the Goddess progress) and permits every older frame beside them. Builds
/// before re797 refuse it.
const WINGS_JOURNAL_VERSION: u32 = 141;
const _: () = assert!(WINGS_JOURNAL_VERSION != crate::presentation::JOURNAL_VERSION);
/// re799: conditional journal142 introduces JPT1 save160 records (job
/// points) and permits every older frame beside them. Builds before re799
/// refuse it.
const JOB_POINTS_JOURNAL_VERSION: u32 = 142;
const _: () = assert!(JOB_POINTS_JOURNAL_VERSION != crate::presentation::JOURNAL_VERSION);
/// re801: conditional journal144 introduces save162 records (the expansion
/// spells, Geomancy/Handbell skills and re801's items) and permits every
/// older frame beside them. Builds before re801 refuse it. (re800 may take
/// 143 in parallel.)
const EXPANSION_SPELLS_JOURNAL_VERSION: u32 = 144;
/// re802: conditional journal143 introduces save161 records (the Crystal
/// War quest log, CWQ1) and permits every older frame beside them. Builds
/// before re802 refuse it. A journal144 permits save161 frames too.
const CRYSTAL_WAR_JOURNAL_VERSION: u32 = 143;
const _: () = assert!(CRYSTAL_WAR_JOURNAL_VERSION != crate::presentation::JOURNAL_VERSION);
const _: () = assert!(EXPANSION_SPELLS_JOURNAL_VERSION != crate::presentation::JOURNAL_VERSION);
/// re803: conditional journal145 introduces AYS1 save163 records (Abyssea
/// progress) and permits every older frame beside them. Builds before re803
/// refuse it. (re802 may take 143 in parallel.)
const ABYSSEA_JOURNAL_VERSION: u32 = 145;
const _: () = assert!(ABYSSEA_JOURNAL_VERSION != crate::presentation::JOURNAL_VERSION);
/// re810: conditional journal146 introduces AYA1 save164 records (held atma
/// and Lunar Abyssites) and permits every older frame beside them. Builds
/// before re810 refuse it.
const ATMA_JOURNAL_VERSION: u32 = 146;
const _: () = assert!(ATMA_JOURNAL_VERSION != crate::presentation::JOURNAL_VERSION);
/// re816: conditional journal147 introduces SOA1 save165 records (used
/// Seekers of Adoulin progress) and permits every older frame beside them.
/// Builds before re816 refuse it.
const ADOULIN_JOURNAL_VERSION: u32 = 147;
const _: () = assert!(ADOULIN_JOURNAL_VERSION != crate::presentation::JOURNAL_VERSION);
/// re823: conditional journal148 introduces TRU1 save166 records (used
/// Trust progress or called alter egos) and permits every older frame
/// beside them. Builds before re823 refuse it.
const TRUST_JOURNAL_VERSION: u32 = 148;
const _: () = assert!(TRUST_JOURNAL_VERSION != crate::presentation::JOURNAL_VERSION);
/// Field spawn revision 28: conditional journal149 introduces AXT2 save167
/// records (a population above 384 actors) and permits every older frame
/// beside them. Builds before revision 28 refuse it.
const WIDE_AREA_JOURNAL_VERSION: u32 = 149;
const _: () = assert!(WIDE_AREA_JOURNAL_VERSION != crate::presentation::JOURNAL_VERSION);
const _: () = assert!(WINDURST_CHARGE_JOURNAL_VERSION != crate::presentation::JOURNAL_VERSION);
const _: () = assert!(WINDURST_EXPERIMENT_JOURNAL_VERSION != crate::presentation::JOURNAL_VERSION);
const MIXED_MAX_BYTES: usize = HEADER
    + MAX_WORLDS * (4 + crate::save::MIXED_SAVE_MAX)
    + INSTANCE_TRAILER
    + crate::save::MIXED_SAVE_MAX
    + 8;

fn outgoing_area_ordinal(scene: u64) -> u16 {
    world_core::landscapes::VERIFIED
        .iter()
        .find(|a| a.scene == scene)
        .map_or(0, |a| a.area)
}
fn profile_hash(profile: &Profile) -> Result<u64, String> {
    Profile::new(profile.name.clone())?;
    Ok(fingerprint(profile.name.as_bytes()))
}

thread_local! {
    /// Tests: write records with their HP and MP as they stand, as builds up
    /// to 0.142.0-rc15 did.
    static UNCLAMPED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
#[cfg(test)]
pub(crate) fn unclamped<T>(encode: impl FnOnce() -> T) -> T {
    UNCLAMPED.with(|f| f.set(true));
    let out = encode();
    UNCLAMPED.with(|f| f.set(false));
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Journal {
    profile: u64,
    revision: u64,
    active: u64,
    records: Vec<Snapshot>,
    // Snapshot is large: the optional isolated slot must not double every
    // Journal stack frame or reintroduce default-stack regression failures.
    active_instance: Option<Box<Snapshot>>,
    // Exactly one active-world presentation payload, never per visited world.
    active_presentation: Option<crate::presentation::Capsule>,
}
impl Journal {
    pub fn new(profile: &Profile, snapshot: Snapshot) -> Result<Self, String> {
        snapshot.validate_profile(profile)?;
        Ok(Self {
            profile: profile_hash(profile)?,
            revision: 1,
            active: snapshot.zone,
            records: vec![snapshot.clone()],
            active_instance: None,
            active_presentation: None,
        })
    }
    pub fn active_presentation(&self) -> Option<&crate::presentation::Capsule> {
        self.active_presentation.as_ref()
    }
    pub fn with_presentation(mut self, payload: Vec<u8>) -> Result<Self, String> {
        self.validate()?;
        self.active_presentation = Some(crate::presentation::Capsule::new(
            self.active_ref(),
            self.revision,
            payload,
        )?);
        self.validate()?;
        Ok(self)
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn active(&self) -> Snapshot {
        self.active_ref().clone()
    }
    fn active_ref(&self) -> &Snapshot {
        self.active_instance.as_deref().unwrap_or_else(|| {
            self.record(self.active)
                .expect("validated active journal record")
        })
    }
    /// Separate read-only instance slot; ordinary visited worlds keep their keys.
    pub fn active_instance(&self) -> Option<Snapshot> {
        self.active_instance.as_deref().cloned()
    }
    fn require_ordinary(&self) -> Result<(), String> {
        if self.active_instance.is_some() {
            return Err(
                "Leave the active instance before ordinary travel, adoption or migration".into(),
            );
        }
        Ok(())
    }
    fn record(&self, zone: u64) -> Option<&Snapshot> {
        self.records
            .binary_search_by_key(&zone, |s| s.zone)
            .ok()
            .map(|i| &self.records[i])
    }
    /// Read-only binding inspection for selecting an explicit saved predecessor.
    pub fn population_identity(&self, scene: u64) -> Option<u64> {
        self.record(scene).map(|s| s.area_identity)
    }
    pub fn world_count(&self) -> usize {
        self.records.len()
    }
    /// Read-only copies for content/migration audits; callers cannot replace the
    /// authoritative journal records through this iterator.
    pub fn visited_worlds(&self) -> impl Iterator<Item = Snapshot> + '_ {
        self.records.iter().cloned()
    }
    pub(crate) fn first_commit(mut self) -> Self {
        self.revision = 1;
        if let Some(capsule) = &mut self.active_presentation {
            capsule.rebind_revision(1);
        }
        self
    }
    fn validate(&self) -> Result<(), String> {
        if self.revision == 0
            || self.records.is_empty()
            || self.records.len() > MAX_WORLDS
            || self.records.windows(2).any(|s| s[0].zone >= s[1].zone)
            || self.record(self.active).is_none()
        {
            return Err("Invalid character journal revision/world index.".into());
        }
        if let Some(capsule) = &self.active_presentation {
            capsule.validate(self.active_ref(), self.revision)?;
        }
        if let Some(slot) = self.active_instance.as_deref() {
            slot.validate()?;
            let binding = slot
                .puppetmaster_instance
                .binding()
                .ok_or("Instance slot has no binding")?;
            let anchor = self
                .record(self.active)
                .ok_or("Instance return anchor is missing")?;
            if binding.return_scene != self.active
                || binding.return_population != anchor.area_identity
                || !anchor.puppetmaster_instance.adopted()
                || anchor.puppetmaster_instance.active()
                || slot.zone != world_core::puppetmaster_trial::ARENA_SCENE
                || slot.area_identity != binding.attempt.population
                || slot.puppetmaster_trial.progress.attempt() != Some(binding.attempt)
                || !slot.puppetmaster_trial.progress.inside()
            {
                return Err("Instance slot, attempt and ordinary return anchor disagree".into());
            }
        }
        let active = self.active_ref();
        if self
            .records
            .iter()
            .any(|r| !active.windurst_charge.retains_history(r.windurst_charge))
        {
            return Err("Active character has lost visited Windurst orb history".into());
        }
        if self
            .records
            .iter()
            .any(|r| !active.warp_book.retains_history(r.warp_book))
        {
            return Err("Active character has lost registered teleport destinations".into());
        }
        if self
            .records
            .iter()
            .any(|r| !active.wotg.retains_history(r.wotg))
        {
            return Err("Active character has lost Wings of the Goddess progress".into());
        }
        if self
            .records
            .iter()
            .any(|r| !active.abyssea.retains_history(r.abyssea))
        {
            return Err("Active character has lost Abyssea progress".into());
        }
        if self
            .records
            .iter()
            .any(|r| !active.soa.retains_history(r.soa))
        {
            return Err("Active character has lost Seekers of Adoulin progress".into());
        }
        if self
            .records
            .iter()
            .any(|r| !active.trust.retains_history(r.trust))
        {
            return Err("Active character has lost Trust progress".into());
        }
        let race = active.party_battle.race_attributes;
        let weapon_skills = active.weapon_skills;
        for record in &self.records {
            record.validate()?;
            if (record.zone != self.active || self.active_instance.is_some())
                && record.ambient.has_rounds()
            {
                return Err("Inactive worlds cannot retain ambient combat rows".into());
            }
            if record.puppetmaster_instance.active() {
                return Err("An active instance cannot occupy an ordinary world record".into());
            }
            if record.bard_tempo.adopted() != active.bard_tempo.adopted() {
                return Err("Visited records contain inconsistent Bard tempo adoption".into());
            }
            if record.party_abilities.enabled() != active.party_abilities.enabled() {
                return Err("Visited records contain inconsistent party ability policies".into());
            }
            if record.weapon_skills != weapon_skills {
                return Err("Visited records contain inconsistent weapon skill policies".into());
            }
            if record.general_merits != active.general_merits {
                return Err(
                    "Visited records contain inconsistent general merit allocations".into(),
                );
            }
            if record.party_battle.race_attributes != race {
                return Err("Visited records contain inconsistent race attributes".into());
            }
        }
        Ok(())
    }
    fn validate_race_profile(&self, expected: world_core::attributes::Race) -> Result<(), String> {
        self.validate()?;
        for record in self
            .records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
        {
            if record
                .party_battle
                .race_attributes
                .race()
                .is_some_and(|race| race != expected)
                || (expected != world_core::attributes::Race::Hume
                    && !record.party_battle.race_attributes.enabled())
            {
                return Err(
                    "Journal race attributes differ from immutable character profile".into(),
                );
            }
        }
        Ok(())
    }
    pub(crate) fn adopt_bard_from(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if snapshot.zone != self.active {
            return Err("Bard adoption requires the active ordinary world".into());
        }
        let mut staged = self.clone();
        staged.upsert(snapshot.clone())?;
        staged.adopt_bard(areas)
    }
    fn adopt_bard(&self, areas: &[world_core::area::Definition]) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let active = self.active();
        if active.bard_knowledge.adopted() {
            return Ok(None);
        }
        if !world_core::campaign::nation_play(active.career.campaign())
            || !active.career.encounters_enabled()
            || active.health.hp == 0
            || active.stars.in_trial()
            || active.career.solo_trial()
        {
            return Err(
                "Bard adoption requires a living quiet encounter campaign character".into(),
            );
        }
        let source = areas
            .iter()
            .find(|a| a.binding().scene == active.zone && a.identity() == active.area_identity)
            .filter(|a| a.binding().area_ordinal == 230)
            .and_then(|a| a.actor(world_core::puppetmaster_gear::STATION))
            .filter(|a| a.name == "Endracion" && a.role == world_core::area::Role::Interactable)
            .ok_or("Bard adoption requires the exact Endracion source and current metadata")?;
        if source.home.distance_squared(active.position.into()) > 2.5 * 2.5 {
            return Err("Approach Endracion before Bard adoption".into());
        }
        for record in &self.records {
            safe_departure(record)?;
            if record.bard_format()
                || record.pets.player().present()
                || record.pets.hostile().present()
                || record.projectile.busy()
                || record.ranged_weapon_skill.used()
                || record.summoner.summon().is_some()
                || record.summoner.payment().is_some()
                || record.ranger.channel().is_some()
                || record.stars.in_trial()
                || record.career.solo_trial()
                || record.puppetmaster_trial.progress.inside()
                || record.puppetmaster_trial.boss.owner_pending().is_some()
                || record.puppetmaster_trial.boss.pet_pending().is_some()
                || record.practice.is_some_and(|r| r.player_swing.is_some())
                || world_core::party::Member::ALL
                    .into_iter()
                    .any(|m| record.party_battle.casting_pose(m).is_some())
            {
                return Err("Finish saved paid actions before adopting empty Bard records".into());
            }
            let mut matching = areas.iter().filter(|a| a.binding().scene == record.zone);
            if matching
                .next()
                .is_none_or(|a| a.identity() != record.area_identity)
                || matching.next().is_some()
            {
                return Err(
                    "Bard adoption requires exact unique metadata for every visited population"
                        .into(),
                );
            }
        }
        let mut next = self.clone();
        for record in &mut next.records {
            record.bard_knowledge.adopt();
            record.bard_runtime.adopt();
            record.bard_effects.adopt();
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    pub(crate) fn adopt_bard_tempo_from(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if snapshot.zone != self.active {
            return Err("Bard tempo adoption requires the active ordinary world".into());
        }
        let mut staged = self.clone();
        staged.upsert(snapshot.clone())?;
        staged.adopt_bard_tempo(areas)
    }
    fn adopt_bard_tempo(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let active = self.active();
        if active.bard_tempo.adopted() {
            return Ok(None);
        }
        if !active.bard_knowledge.adopted()
            || !active.bard_runtime.adopted()
            || !active.bard_effects.adopted()
        {
            return Err("Adopt the three Bard primitive records before Bard tempo".into());
        }
        if !world_core::campaign::nation_play(active.career.campaign())
            || !active.career.encounters_enabled()
            || active.health.hp == 0
            || active.stars.in_trial()
            || active.career.solo_trial()
        {
            return Err(
                "Bard tempo adoption requires a living quiet encounter campaign character".into(),
            );
        }
        let source = areas
            .iter()
            .find(|a| a.binding().scene == active.zone && a.identity() == active.area_identity)
            .filter(|a| a.binding().area_ordinal == 230)
            .and_then(|a| a.actor(world_core::puppetmaster_gear::STATION))
            .filter(|a| a.name == "Endracion" && a.role == world_core::area::Role::Interactable)
            .ok_or(
                "Bard tempo adoption requires the exact Endracion source and current metadata",
            )?;
        if source.home.distance_squared(active.position.into()) > 2.5 * 2.5 {
            return Err("Approach Endracion before Bard tempo adoption".into());
        }
        for record in &self.records {
            safe_departure(record)?;
            if record.bard_tempo.used()
                || !record.bard_knowledge.adopted()
                || !record.bard_runtime.adopted()
                || !record.bard_effects.adopted()
                || record
                    .bard_runtime
                    .pending(world_core::bard_music::Source::Player)
                    .is_some()
                || record.bard_runtime.enemy_key().is_some_and(|key| {
                    record
                        .bard_runtime
                        .pending(world_core::bard_music::Source::Enemy(key))
                        .is_some()
                })
                || record.pets.player().present()
                || record.pets.hostile().present()
                || record.projectile.busy()
                || record.ranged_weapon_skill.used()
                || record.summoner.summon().is_some()
                || record.summoner.payment().is_some()
                || record.ranger.channel().is_some()
                || record.stars.in_trial()
                || record.career.solo_trial()
                || record.puppetmaster_trial.progress.inside()
                || record.puppetmaster_trial.boss.owner_pending().is_some()
                || record.puppetmaster_trial.boss.pet_pending().is_some()
                || record.practice.is_some_and(|r| r.player_swing.is_some())
                || world_core::party::Member::ALL
                    .into_iter()
                    .any(|m| record.party_battle.casting_pose(m).is_some())
            {
                return Err(
                    "Finish saved paid actions before adopting empty Bard tempo records".into(),
                );
            }
            let mut matching = areas.iter().filter(|a| a.binding().scene == record.zone);
            if matching
                .next()
                .is_none_or(|a| a.identity() != record.area_identity)
                || matching.next().is_some()
            {
                return Err(
                    "Bard tempo adoption requires exact unique metadata for every visited population"
                        .into(),
                );
            }
        }
        let mut next = self.clone();
        for record in &mut next.records {
            record.bard_tempo.adopt();
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    pub(crate) fn adopt_puppetmaster_gear_effects_from(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if snapshot.zone != self.active {
            return Err("PUP gear effects adoption requires the active ordinary world".into());
        }
        let mut staged = self.clone();
        staged.upsert(snapshot.clone())?;
        staged.adopt_puppetmaster_gear_effects(areas)
    }
    fn adopt_puppetmaster_gear_effects(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let active = self.active();
        if active.puppetmaster_gear_effects.adopted() {
            return Ok(None);
        }
        if !active.puppetmaster_toolkit.adopted()
            || !active.puppetmaster_rewards.starter_earned()
            || !world_core::campaign::nation_play(active.career.campaign())
            || active.health.hp == 0
            || active.pets.player().present()
            || active.pets.hostile().present()
            || active.stars.inside()
            || active.stars.in_trial()
        {
            return Err("PUP gear effects adoption requires a living quiet campaign character with earned Starter and adopted PTK".into());
        }
        let source = areas
            .iter()
            .find(|a| a.binding().scene == active.zone && a.identity() == active.area_identity)
            .filter(|a| a.binding().area_ordinal == 230)
            .and_then(|a| a.actor(world_core::puppetmaster_gear::STATION))
            .filter(|a| a.name == "Endracion" && a.role == world_core::area::Role::Interactable)
            .ok_or("PUP gear effects adoption requires its exact Endracion source")?;
        if source.home.distance_squared(active.position.into()) > 2.5 * 2.5 {
            return Err("Approach Endracion before PUP gear effects adoption".into());
        }
        for record in &self.records {
            safe_departure(record)?;
            if record.projectile.busy()
                || record.pets.player().pending().is_some()
                || record.pets.hostile().pending().is_some()
                || record.puppetmaster.player.pending.is_some()
                || record.puppetmaster.hostile.pending.is_some()
                || record.summoner.summon().is_some()
                || record.summoner.payment().is_some()
                || record.stars.in_trial()
                || record.career.solo_trial()
                || record.puppetmaster_trial.progress.inside()
                || record.ranged_weapon_skill.pending().is_some()
                || record.ranger.channel().is_some()
                || record.puppetmaster_feedback.player.pending.is_some()
                || record.puppetmaster_feedback.hostile.pending.is_some()
                || record.puppetmaster_feedback.player.channel.is_some()
                || record.puppetmaster_feedback.hostile.channel.is_some()
                || record.puppetmaster_circuits.player.pending.is_some()
                || record.puppetmaster_circuits.hostile.pending.is_some()
                || record.puppetmaster_toolkit.player.pending.is_some()
                || record.puppetmaster_toolkit.hostile.pending.is_some()
                || record.puppetmaster_effects.player.pending.is_some()
                || record.puppetmaster_effects.hostile.pending.is_some()
                || record.puppetmaster_triggers.player.wind.is_some()
                || record.puppetmaster_triggers.hostile.wind.is_some()
                || record.puppetmaster_triggers.player.spikes.is_some()
                || record.puppetmaster_triggers.hostile.spikes.is_some()
                || record.puppetmaster_trial.boss.owner_pending().is_some()
                || record.puppetmaster_trial.boss.pet_pending().is_some()
                || record.practice.is_some_and(|r| r.player_swing.is_some())
                || world_core::party::Member::ALL
                    .into_iter()
                    .any(|m| record.party_battle.casting_pose(m).is_some())
            {
                return Err("Finish saved paid actions before PUP gear effects adoption".into());
            }
            let mut matching = areas.iter().filter(|a| a.binding().scene == record.zone);
            if matching
                .next()
                .is_none_or(|a| a.identity() != record.area_identity)
                || matching.next().is_some()
            {
                return Err("PUP gear effects adoption requires exact unique metadata for every visited population".into());
            }
        }
        let mut next = self.clone();
        for record in &mut next.records {
            if record.puppetmaster_toolkit.adopted() && record.puppetmaster_rewards.starter_earned()
            {
                record.puppetmaster_gear_effects.adopt();
            }
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    pub(crate) fn adopt_puppetmaster_auxiliary_from(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if snapshot.zone != self.active {
            return Err("PUP auxiliary adoption requires the active ordinary world".into());
        }
        let mut staged = self.clone();
        staged.upsert(snapshot.clone())?;
        staged.adopt_puppetmaster_auxiliary(areas)
    }
    fn adopt_puppetmaster_auxiliary(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let active = self.active();
        if active.puppetmaster_auxiliary.adopted() {
            return Ok(None);
        }
        if !active.puppetmaster_toolkit.adopted()
            || !active.puppetmaster_rewards.starter_earned()
            || !world_core::campaign::nation_play(active.career.campaign())
            || active.health.hp == 0
            || active.pets.player().present()
            || active.pets.hostile().present()
            || active.stars.inside()
            || active.stars.in_trial()
        {
            return Err("PUP auxiliary adoption requires a living quiet campaign character with earned Starter and adopted PTK".into());
        }
        let source = areas
            .iter()
            .find(|a| a.binding().scene == active.zone && a.identity() == active.area_identity)
            .filter(|a| a.binding().area_ordinal == 230)
            .and_then(|a| a.actor(world_core::puppetmaster_gear::STATION))
            .filter(|a| a.name == "Endracion" && a.role == world_core::area::Role::Interactable)
            .ok_or("PUP auxiliary adoption requires its exact Endracion source")?;
        if source.home.distance_squared(active.position.into()) > 2.5 * 2.5 {
            return Err("Approach Endracion before PUP auxiliary adoption".into());
        }
        for record in &self.records {
            safe_departure(record)?;
            if record.projectile.busy()
                || record.pets.player().pending().is_some()
                || record.pets.hostile().pending().is_some()
                || record.puppetmaster.player.pending.is_some()
                || record.puppetmaster.hostile.pending.is_some()
                || record.summoner.summon().is_some()
                || record.summoner.payment().is_some()
            {
                return Err("Finish saved paid actions before PUP auxiliary adoption".into());
            }
            let mut matching = areas.iter().filter(|a| a.binding().scene == record.zone);
            if matching
                .next()
                .is_none_or(|a| a.identity() != record.area_identity)
                || matching.next().is_some()
            {
                return Err("PUP auxiliary adoption requires exact unique metadata for every visited population".into());
            }
        }
        let mut next = self.clone();
        for record in &mut next.records {
            if record.puppetmaster_toolkit.adopted() && record.puppetmaster_rewards.starter_earned()
            {
                record.puppetmaster_auxiliary.adopt();
            }
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    pub(crate) fn adopt_puppetmaster_stringing_from(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if snapshot.zone != self.active {
            return Err("Stringing adoption requires the active ordinary world".into());
        }
        let mut staged = self.clone();
        staged.upsert(snapshot.clone())?;
        staged.adopt_puppetmaster_stringing(areas)
    }
    fn adopt_puppetmaster_stringing(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let active = self.active();
        if active.puppetmaster_stringing.adopted() {
            return Ok(None);
        }
        if !active.puppetmaster_toolkit.adopted()
            || !active.puppetmaster_rewards.starter_earned()
            || !world_core::campaign::nation_play(active.career.campaign())
            || active.health.hp == 0
            || active.pets.player().present()
            || active.pets.hostile().present()
            || active.stars.inside()
            || active.stars.in_trial()
        {
            return Err("Stringing adoption requires a living quiet campaign character with earned Starter and adopted PTK".into());
        }
        let source = areas
            .iter()
            .find(|a| a.binding().scene == active.zone && a.identity() == active.area_identity)
            .filter(|a| a.binding().area_ordinal == 230)
            .and_then(|a| a.actor(world_core::puppetmaster_gear::STATION))
            .filter(|a| a.name == "Endracion" && a.role == world_core::area::Role::Interactable)
            .ok_or("Stringing adoption requires its exact Endracion source")?;
        if source.home.distance_squared(active.position.into()) > 2.5 * 2.5 {
            return Err("Approach Endracion before Stringing adoption".into());
        }
        for record in &self.records {
            safe_departure(record)?;
            if record.projectile.busy()
                || record.pets.player().pending().is_some()
                || record.pets.hostile().pending().is_some()
                || record.puppetmaster.player.pending.is_some()
                || record.puppetmaster.hostile.pending.is_some()
                || record.summoner.summon().is_some()
                || record.summoner.payment().is_some()
            {
                return Err("Finish saved paid actions before Stringing adoption".into());
            }
            let mut matching = areas.iter().filter(|a| a.binding().scene == record.zone);
            if matching
                .next()
                .is_none_or(|a| a.identity() != record.area_identity)
                || matching.next().is_some()
            {
                return Err("Stringing adoption requires exact unique metadata for every visited population".into());
            }
        }
        let mut next = self.clone();
        for record in &mut next.records {
            if record.puppetmaster_toolkit.adopted() && record.puppetmaster_rewards.starter_earned()
            {
                record.puppetmaster_stringing.adopt();
            }
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    pub(crate) fn adopt_puppetmaster_trial_runtime_from(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if snapshot.zone != self.active {
            return Err("PUP runtime adoption requires the active world".into());
        }
        let mut staged = self.clone();
        staged.upsert(snapshot.clone())?;
        staged.adopt_puppetmaster_trial_runtime(areas)
    }
    fn adopt_puppetmaster_trial_runtime(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        use world_core::{
            area::Role, jobs::Job, puppetmaster_trial_instance as instance,
            puppetmaster_trial_witness as witness,
        };
        self.require_ordinary()?;
        self.validate()?;
        let active = self.active();
        if active.puppetmaster_instance.adopted() && active.puppetmaster_trial_runtime.adopted() {
            return Ok(None);
        }
        if active.career.main() != Some(Job::Puppetmaster)
            || world_core::melee_skills::career_level(active.career) < 66
            || !active.puppetmaster_witness.adopted()
            || !active.puppetmaster_toolkit.adopted()
            || !active.puppetmaster_rewards.three_artifact_quests_complete()
            || active.health.hp == 0
            || active.pets.player().present()
            || active.pets.hostile().present()
            || active.stars.inside()
            || active.stars.in_trial()
            || !matches!(
                world_core::job_content::rules_for(active.career)?.level_cap(),
                70..=99
            )
        {
            return Err("PUP runtime adoption requires quiet mainPUP66 with the existing earned source/toolkit prerequisites".into());
        }
        if !witness::available_in(areas)? {
            return Err("PUP runtime adoption requires complete source populations".into());
        }
        let mut bases = areas
            .iter()
            .filter(|a| a.binding().scene == instance::SCENE);
        let base = bases
            .next()
            .ok_or("PUP runtime catalog omits original Horlais")?;
        instance::validate_base(base)?;
        if bases.next().is_some() {
            return Err("PUP runtime catalog duplicates Horlais terrain".into());
        }
        let station = areas
            .iter()
            .find(|a| a.binding().scene == active.zone && a.identity() == active.area_identity)
            .filter(|a| a.binding().area_ordinal == witness::STATION_AREA)
            .and_then(|a| a.actor(witness::STATION_ACTOR))
            .filter(|a| a.name == "Endracion" && a.role == Role::Interactable)
            .ok_or("PUP runtime adoption requires exact Endracion")?;
        if station.home.distance_squared(active.position.into()) > 2.5 * 2.5 {
            return Err("Approach Endracion for PUP runtime adoption".into());
        }
        for record in &self.records {
            safe_departure(record)?;
            let mut matching = areas.iter().filter(|a| a.binding().scene == record.zone);
            if matching
                .next()
                .is_none_or(|a| a.identity() != record.area_identity)
                || matching.next().is_some()
            {
                return Err("PUP runtime adoption requires exact unique populations for every visited world".into());
            }
        }
        let mut next = self.clone();
        for record in &mut next.records {
            if record.puppetmaster_witness.adopted()
                && record.puppetmaster_toolkit.adopted()
                && record.puppetmaster_rewards.three_artifact_quests_complete()
                && matches!(
                    world_core::job_content::rules_for(record.career)?.level_cap(),
                    70..=99
                )
            {
                record.puppetmaster_instance.adopt();
                record.puppetmaster_trial_runtime.adopt();
            }
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    pub(crate) fn adopt_puppetmaster_trial_source_from(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if snapshot.zone != self.active {
            return Err("Puppetmaster proof adoption requires the active world".into());
        }
        let mut staged = self.clone();
        staged.upsert(snapshot.clone())?;
        staged.adopt_puppetmaster_trial_source(areas)
    }
    fn adopt_puppetmaster_trial_source(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        use world_core::{area::Role, jobs::Job, puppetmaster_trial_witness as witness};
        self.validate()?;
        witness::validate_definition()?;
        let active = self.active();
        if active.puppetmaster_witness.adopted() {
            return Ok(None);
        }
        if active.career.main() != Some(Job::Puppetmaster)
            || world_core::melee_skills::career_level(active.career) < 66
            || !active.puppetmaster_toolkit.adopted()
            || !active.puppetmaster_rewards.three_artifact_quests_complete()
            || active.health.hp == 0
            || active.pets.player().present()
            || active.pets.hostile().present()
            || active.stars.inside()
            || active.stars.in_trial()
            || !matches!(
                world_core::job_content::rules_for(active.career)?.level_cap(),
                70..=99
            )
        {
            return Err("Puppetmaster proof adoption requires quiet mainPUP66, three earned AF quests and existing toolkit".into());
        }
        let source = areas
            .iter()
            .find(|a| a.binding().scene == active.zone && a.identity() == active.area_identity)
            .filter(|a| a.binding().area_ordinal == witness::STATION_AREA)
            .and_then(|a| a.actor(witness::STATION_ACTOR))
            .filter(|a| a.name == "Endracion" && a.role == Role::Interactable)
            .ok_or("Puppetmaster proof adoption requires exact Endracion source")?;
        let distance = source
            .home
            .to_array()
            .into_iter()
            .zip(active.position)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>();
        if distance > 2.5 * 2.5 {
            return Err("Approach Endracion before Puppetmaster proof adoption".into());
        }
        let mut proof_sources = areas.iter().filter(|a| {
            a.binding().scene == witness::SOURCE_SCENE
                && a.binding().area_ordinal == witness::SOURCE_AREA
        });
        let proof_source = proof_sources
            .next()
            .ok_or("Puppetmaster proof adoption catalog omits Keep source")?;
        if proof_sources.next().is_some()
            || proof_source
                .actor(witness::SOURCE_ACTOR)
                .is_none_or(|a| a.role != Role::Hostile || a.name != "Demon Knight")
        {
            return Err(
                "Puppetmaster proof adoption requires one exact hostile Keep source".into(),
            );
        }
        for record in &self.records {
            safe_departure(record)?;
            if record.puppetmaster_witness.phase() == witness::Phase::Captured {
                return Err("Finish the recorded source encounter before adoption".into());
            }
            let mut matches = areas.iter().filter(|a| a.binding().scene == record.zone);
            let area = matches
                .next()
                .ok_or("Puppetmaster proof adoption omits a visited population")?;
            if matches.next().is_some() || area.identity() != record.area_identity {
                return Err(
                    "Puppetmaster proof adoption requires exact unique visited populations".into(),
                );
            }
        }
        let mut next = self.clone();
        for record in &mut next.records {
            if record.puppetmaster_toolkit.adopted()
                && record.puppetmaster_rewards.three_artifact_quests_complete()
                && matches!(
                    world_core::job_content::rules_for(record.career)?.level_cap(),
                    70..=99
                )
            {
                record.puppetmaster_witness.adopt();
            }
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    pub(crate) fn adopt_puppetmaster_toolkit_from(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if snapshot.zone != self.active {
            return Err("Puppetmaster adoption requires the active world".into());
        }
        let mut staged = self.clone();
        staged.upsert(snapshot.clone())?;
        staged.adopt_puppetmaster_toolkit(areas)
    }
    fn adopt_puppetmaster_toolkit(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let active = self.active();
        if active.puppetmaster_toolkit.adopted() {
            return Ok(None);
        }
        if !active.tactical.skills.enabled()
            || !active.real_magic.control_enabled()
            || !active.afflictions.enabled()
        {
            return Err(
                "Puppetmaster toolkit requires shared combat, control magic and status rules"
                    .into(),
            );
        }
        if !active.puppetmaster_damage.adopted()
            || !active.puppetmaster_circuits.adopted()
            || !active.puppetmaster_feedback.adopted()
            || !active.puppetmaster_triggers.adopted()
            || !active.puppetmaster_effects.adopted()
            || !active.puppetmaster_rewards.starter_earned()
            || active.health.hp == 0
            || !world_core::campaign::nation_play(active.career.campaign())
            || active.pets.player().present()
            || active.pets.hostile().present()
            || active.stars.inside()
            || active.stars.in_trial()
        {
            return Err("Puppetmaster adoption needs an earned starter and a living quiet character without pets or trial".into());
        }
        let source = areas
            .iter()
            .find(|a| a.binding().scene == active.zone && a.identity() == active.area_identity)
            .and_then(|a| (a.binding().area_ordinal == 230).then_some(a))
            .and_then(|a| a.actor(world_core::puppetmaster_gear::STATION))
            .filter(|a| a.name == "Endracion" && a.role == world_core::area::Role::Interactable)
            .ok_or("Puppetmaster adoption requires its exact Endracion source")?;
        let distance = source
            .home
            .to_array()
            .into_iter()
            .zip(active.position)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>();
        if distance > 2.5 * 2.5 {
            return Err("Approach Endracion before Puppetmaster adoption".into());
        }
        for record in &self.records {
            safe_departure(record)?;
            if record.projectile.busy()
                || record.pets.player().pending().is_some()
                || record.pets.hostile().pending().is_some()
                || record.puppetmaster.player.pending.is_some()
                || record.puppetmaster.hostile.pending.is_some()
                || record.summoner.summon().is_some()
                || record.summoner.payment().is_some()
            {
                return Err("Finish saved paid actions before Puppetmaster adoption".into());
            }
            let mut matches = areas.iter().filter(|a| a.binding().scene == record.zone);
            let area = matches
                .next()
                .ok_or("Puppetmaster adoption catalog omits a visited area")?;
            if matches.next().is_some() || area.identity() != record.area_identity {
                return Err(
                    "Puppetmaster adoption requires exact unique visited populations".into(),
                );
            }
        }
        let mut next = self.clone();
        for record in &mut next.records {
            // Earlier visits without starter ownership remain zero/default.
            // Arrival always projects the current character's adopted policy.
            if record.tactical.skills.enabled()
                && record.real_magic.control_enabled()
                && record.afflictions.enabled()
                && record.puppetmaster_damage.adopted()
                && record.puppetmaster_rewards.starter_earned()
            {
                record.puppetmaster_toolkit.adopt();
            }
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    pub(crate) fn adopt_puppetmaster_damage_from(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if snapshot.zone != self.active {
            return Err("Puppetmaster adoption requires the active world".into());
        }
        let mut staged = self.clone();
        staged.upsert(snapshot.clone())?;
        staged.adopt_puppetmaster_damage(areas)
    }
    fn adopt_puppetmaster_damage(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let active = self.active();
        if active.puppetmaster_damage.adopted() {
            return Ok(None);
        }
        if !active.puppetmaster_circuits.adopted()
            || !active.puppetmaster_feedback.adopted()
            || !active.puppetmaster_triggers.adopted()
            || !active.puppetmaster_effects.adopted()
            || !active.puppetmaster_rewards.starter_earned()
            || active.health.hp == 0
            || !world_core::campaign::nation_play(active.career.campaign())
            || active.pets.player().present()
            || active.pets.hostile().present()
            || active.stars.inside()
            || active.stars.in_trial()
        {
            return Err("Puppetmaster adoption needs an earned starter and a living quiet character without pets or trial".into());
        }
        let source = areas
            .iter()
            .find(|a| a.binding().scene == active.zone && a.identity() == active.area_identity)
            .and_then(|a| (a.binding().area_ordinal == 230).then_some(a))
            .and_then(|a| a.actor(world_core::puppetmaster_gear::STATION))
            .filter(|a| a.name == "Endracion" && a.role == world_core::area::Role::Interactable)
            .ok_or("Puppetmaster adoption requires its exact Endracion source")?;
        let distance = source
            .home
            .to_array()
            .into_iter()
            .zip(active.position)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>();
        if distance > 2.5 * 2.5 {
            return Err("Approach Endracion before Puppetmaster adoption".into());
        }
        for record in &self.records {
            safe_departure(record)?;
            if record.projectile.busy()
                || record.pets.player().pending().is_some()
                || record.pets.hostile().pending().is_some()
                || record.puppetmaster.player.pending.is_some()
                || record.puppetmaster.hostile.pending.is_some()
                || record.summoner.summon().is_some()
                || record.summoner.payment().is_some()
            {
                return Err("Finish saved paid actions before Puppetmaster adoption".into());
            }
            let mut matches = areas.iter().filter(|a| a.binding().scene == record.zone);
            let area = matches
                .next()
                .ok_or("Puppetmaster adoption catalog omits a visited area")?;
            if matches.next().is_some() || area.identity() != record.area_identity {
                return Err(
                    "Puppetmaster adoption requires exact unique visited populations".into(),
                );
            }
        }
        let mut next = self.clone();
        for record in &mut next.records {
            // Earlier visits without starter ownership remain zero/default.
            // Arrival always projects the current character's adopted policy.
            if record.puppetmaster_circuits.adopted()
                && record.puppetmaster_rewards.starter_earned()
            {
                record.puppetmaster_damage.adopt();
            }
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    pub(crate) fn adopt_puppetmaster_circuits_from(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if snapshot.zone != self.active {
            return Err("Puppetmaster adoption requires the active world".into());
        }
        let mut staged = self.clone();
        staged.upsert(snapshot.clone())?;
        staged.adopt_puppetmaster_circuits(areas)
    }
    fn adopt_puppetmaster_circuits(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let active = self.active();
        if active.puppetmaster_circuits.adopted() {
            return Ok(None);
        }
        if !active.puppetmaster_feedback.adopted()
            || !active.puppetmaster_triggers.adopted()
            || !active.puppetmaster_effects.adopted()
            || !active.puppetmaster_rewards.starter_earned()
            || active.health.hp == 0
            || !world_core::campaign::nation_play(active.career.campaign())
            || active.pets.player().present()
            || active.pets.hostile().present()
            || active.stars.inside()
            || active.stars.in_trial()
        {
            return Err("Puppetmaster adoption needs an earned starter and a living quiet character without pets or trial".into());
        }
        let source = areas
            .iter()
            .find(|a| a.binding().scene == active.zone && a.identity() == active.area_identity)
            .and_then(|a| (a.binding().area_ordinal == 230).then_some(a))
            .and_then(|a| a.actor(world_core::puppetmaster_gear::STATION))
            .filter(|a| a.name == "Endracion" && a.role == world_core::area::Role::Interactable)
            .ok_or("Puppetmaster adoption requires its exact Endracion source")?;
        let distance = source
            .home
            .to_array()
            .into_iter()
            .zip(active.position)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>();
        if distance > 2.5 * 2.5 {
            return Err("Approach Endracion before Puppetmaster adoption".into());
        }
        for record in &self.records {
            safe_departure(record)?;
            if record.projectile.busy()
                || record.pets.player().pending().is_some()
                || record.pets.hostile().pending().is_some()
                || record.puppetmaster.player.pending.is_some()
                || record.puppetmaster.hostile.pending.is_some()
                || record.summoner.summon().is_some()
                || record.summoner.payment().is_some()
            {
                return Err("Finish saved paid actions before Puppetmaster adoption".into());
            }
            let mut matches = areas.iter().filter(|a| a.binding().scene == record.zone);
            let area = matches
                .next()
                .ok_or("Puppetmaster adoption catalog omits a visited area")?;
            if matches.next().is_some() || area.identity() != record.area_identity {
                return Err(
                    "Puppetmaster adoption requires exact unique visited populations".into(),
                );
            }
        }
        let mut next = self.clone();
        for record in &mut next.records {
            // Earlier visits without starter ownership remain zero/default.
            // Arrival always projects the current character's adopted policy.
            if record.puppetmaster_feedback.adopted()
                && record.puppetmaster_rewards.starter_earned()
            {
                record.puppetmaster_circuits.adopt();
            }
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    pub(crate) fn adopt_puppetmaster_feedback_from(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if snapshot.zone != self.active {
            return Err("Puppetmaster adoption requires the active world".into());
        }
        let mut staged = self.clone();
        staged.upsert(snapshot.clone())?;
        staged.adopt_puppetmaster_feedback(areas)
    }
    fn adopt_puppetmaster_feedback(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let active = self.active();
        if active.puppetmaster_feedback.adopted() {
            return Ok(None);
        }
        if !active.puppetmaster_triggers.adopted()
            || !active.puppetmaster_effects.adopted()
            || !active.puppetmaster_rewards.starter_earned()
            || active.health.hp == 0
            || !world_core::campaign::nation_play(active.career.campaign())
            || active.pets.player().present()
            || active.pets.hostile().present()
            || active.stars.inside()
            || active.stars.in_trial()
        {
            return Err("Puppetmaster adoption needs an earned starter and a living quiet character without pets or trial".into());
        }
        let source = areas
            .iter()
            .find(|a| a.binding().scene == active.zone && a.identity() == active.area_identity)
            .and_then(|a| (a.binding().area_ordinal == 230).then_some(a))
            .and_then(|a| a.actor(world_core::puppetmaster_gear::STATION))
            .filter(|a| a.name == "Endracion" && a.role == world_core::area::Role::Interactable)
            .ok_or("Puppetmaster adoption requires its exact Endracion source")?;
        let distance = source
            .home
            .to_array()
            .into_iter()
            .zip(active.position)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>();
        if distance > 2.5 * 2.5 {
            return Err("Approach Endracion before Puppetmaster adoption".into());
        }
        for record in &self.records {
            safe_departure(record)?;
            if record.projectile.busy()
                || record.pets.player().pending().is_some()
                || record.pets.hostile().pending().is_some()
                || record.puppetmaster.player.pending.is_some()
                || record.puppetmaster.hostile.pending.is_some()
                || record.summoner.summon().is_some()
                || record.summoner.payment().is_some()
            {
                return Err("Finish saved paid actions before Puppetmaster adoption".into());
            }
            let mut matches = areas.iter().filter(|a| a.binding().scene == record.zone);
            let area = matches
                .next()
                .ok_or("Puppetmaster adoption catalog omits a visited area")?;
            if matches.next().is_some() || area.identity() != record.area_identity {
                return Err(
                    "Puppetmaster adoption requires exact unique visited populations".into(),
                );
            }
        }
        let mut next = self.clone();
        for record in &mut next.records {
            // Earlier visits without starter ownership remain zero/default.
            // Arrival always projects the current character's adopted policy.
            if record.puppetmaster_triggers.adopted()
                && record.puppetmaster_rewards.starter_earned()
            {
                record.puppetmaster_feedback.adopt();
            }
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    pub(crate) fn adopt_puppetmaster_triggers_from(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if snapshot.zone != self.active {
            return Err("Puppetmaster adoption requires the active world".into());
        }
        let mut staged = self.clone();
        staged.upsert(snapshot.clone())?;
        staged.adopt_puppetmaster_triggers(areas)
    }
    fn adopt_puppetmaster_triggers(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let active = self.active();
        if active.puppetmaster_triggers.adopted() {
            return Ok(None);
        }
        if !active.puppetmaster_effects.adopted()
            || !active.puppetmaster_rewards.starter_earned()
            || active.health.hp == 0
            || !world_core::campaign::nation_play(active.career.campaign())
            || active.pets.player().present()
            || active.pets.hostile().present()
            || active.stars.inside()
            || active.stars.in_trial()
        {
            return Err("Puppetmaster adoption needs an earned starter and a living quiet character without pets or trial".into());
        }
        let source = areas
            .iter()
            .find(|a| a.binding().scene == active.zone && a.identity() == active.area_identity)
            .and_then(|a| (a.binding().area_ordinal == 230).then_some(a))
            .and_then(|a| a.actor(world_core::puppetmaster_gear::STATION))
            .filter(|a| a.name == "Endracion" && a.role == world_core::area::Role::Interactable)
            .ok_or("Puppetmaster adoption requires its exact Endracion source")?;
        let distance = source
            .home
            .to_array()
            .into_iter()
            .zip(active.position)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>();
        if distance > 2.5 * 2.5 {
            return Err("Approach Endracion before Puppetmaster adoption".into());
        }
        for record in &self.records {
            safe_departure(record)?;
            if record.projectile.busy()
                || record.pets.player().pending().is_some()
                || record.pets.hostile().pending().is_some()
                || record.puppetmaster.player.pending.is_some()
                || record.puppetmaster.hostile.pending.is_some()
                || record.summoner.summon().is_some()
                || record.summoner.payment().is_some()
            {
                return Err("Finish saved paid actions before Puppetmaster adoption".into());
            }
            let mut matches = areas.iter().filter(|a| a.binding().scene == record.zone);
            let area = matches
                .next()
                .ok_or("Puppetmaster adoption catalog omits a visited area")?;
            if matches.next().is_some() || area.identity() != record.area_identity {
                return Err(
                    "Puppetmaster adoption requires exact unique visited populations".into(),
                );
            }
        }
        let mut next = self.clone();
        for record in &mut next.records {
            // Earlier visits without starter ownership remain zero/default.
            // Arrival always projects the current character's adopted policy.
            if record.puppetmaster_effects.adopted() && record.puppetmaster_rewards.starter_earned()
            {
                record.puppetmaster_triggers.adopt();
            }
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    pub(crate) fn adopt_puppetmaster_mechanics_from(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if snapshot.zone != self.active {
            return Err("Puppetmaster adoption requires the active world".into());
        }
        let mut staged = self.clone();
        staged.upsert(snapshot.clone())?;
        staged.adopt_puppetmaster_mechanics(areas)
    }
    fn adopt_puppetmaster_mechanics(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let active = self.active();
        if active.puppetmaster_effects.adopted() {
            return Ok(None);
        }
        if !active.puppetmaster_rewards.starter_earned()
            || active.health.hp == 0
            || !world_core::campaign::nation_play(active.career.campaign())
            || active.pets.player().present()
            || active.pets.hostile().present()
            || active.stars.inside()
            || active.stars.in_trial()
        {
            return Err("Puppetmaster adoption needs an earned starter and a living quiet character without pets or trial".into());
        }
        let source = areas
            .iter()
            .find(|a| a.binding().scene == active.zone && a.identity() == active.area_identity)
            .and_then(|a| (a.binding().area_ordinal == 230).then_some(a))
            .and_then(|a| a.actor(world_core::puppetmaster_gear::STATION))
            .filter(|a| a.name == "Endracion" && a.role == world_core::area::Role::Interactable)
            .ok_or("Puppetmaster adoption requires its exact Endracion source")?;
        let distance = source
            .home
            .to_array()
            .into_iter()
            .zip(active.position)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>();
        if distance > 2.5 * 2.5 {
            return Err("Approach Endracion before Puppetmaster adoption".into());
        }
        for record in &self.records {
            safe_departure(record)?;
            if record.projectile.busy()
                || record.pets.player().pending().is_some()
                || record.pets.hostile().pending().is_some()
                || record.puppetmaster.player.pending.is_some()
                || record.puppetmaster.hostile.pending.is_some()
                || record.summoner.summon().is_some()
                || record.summoner.payment().is_some()
            {
                return Err("Finish saved paid actions before Puppetmaster adoption".into());
            }
            let mut matches = areas.iter().filter(|a| a.binding().scene == record.zone);
            let area = matches
                .next()
                .ok_or("Puppetmaster adoption catalog omits a visited area")?;
            if matches.next().is_some() || area.identity() != record.area_identity {
                return Err(
                    "Puppetmaster adoption requires exact unique visited populations".into(),
                );
            }
        }
        let mut next = self.clone();
        for record in &mut next.records {
            // Earlier visits without starter ownership remain zero/default.
            // Arrival always projects the current character's adopted policy.
            if record.puppetmaster_rewards.starter_earned() {
                record.puppetmaster_effects.adopt();
            }
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    pub(crate) fn adopt_party_abilities_from(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
        ready: bool,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if snapshot.zone != self.active {
            return Err("Party ability adoption requires the active world".into());
        }
        let mut staged = self.clone();
        staged.upsert(snapshot.clone())?;
        staged.adopt_party_abilities(areas, ready)
    }
    fn adopt_party_abilities(
        &self,
        areas: &[world_core::area::Definition],
        ready: bool,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if !ready {
            return Err("Party abilities require the validated source policy".into());
        }
        self.validate()?;
        for record in &self.records {
            if record.zone != self.active && record.projectile.pending().is_some() {
                return Err("Inactive visit contains an orphaned paid projectile".into());
            }
            safe_departure(record)?;
            if !record.enmity.is_empty() || !record.weapon_skill_effects.is_empty() {
                return Err("Finish party ability effects before adoption".into());
            }
            if record.zone == self.active && record.projectile.busy() {
                return Err("Finish ranged recovery before party ability adoption".into());
            }
            let mut matches = areas.iter().filter(|a| a.binding().scene == record.zone);
            let area = matches
                .next()
                .ok_or("Party ability catalog omits a visited area")?;
            if matches.next().is_some() || area.identity() != record.area_identity {
                return Err("Party abilities require exact unique visited populations".into());
            }
        }
        let mut next = self.clone();
        let mut changed = false;
        for record in &mut next.records {
            changed |= {
                let portable_data = record.data_mut();
                portable_data.party_abilities.adopt(
                    portable_data.career,
                    portable_data.party_battle.physical,
                    portable_data.tactical.abilities,
                    ready,
                )
            }?;
        }
        if !changed {
            return Ok(None);
        }
        let projectile = self.active().projectile;
        for record in &mut next.records {
            record.projectile = projectile;
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    pub(crate) fn adopt_weapon_skills_from(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
        ready: bool,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if snapshot.zone != self.active {
            return Err("Weapon skill adoption requires the active world".into());
        }
        let mut staged = self.clone();
        staged.upsert(snapshot.clone())?;
        staged.adopt_weapon_skills(areas, ready)
    }
    fn adopt_weapon_skills(
        &self,
        areas: &[world_core::area::Definition],
        ready: bool,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if !ready {
            return Err("Weapon skills require the validated source policy".into());
        }
        self.validate()?;
        for record in &self.records {
            if record.zone != self.active && record.projectile.pending().is_some() {
                return Err("Inactive visit contains an orphaned paid projectile".into());
            }
            safe_departure(record)?;
            if !record.weapon_skill_effects.is_empty() {
                return Err("Finish weapon skill effects before adoption".into());
            }
            if record.zone == self.active && record.projectile.busy() {
                return Err("Finish ranged recovery before weapon skill adoption".into());
            }
            let mut matches = areas.iter().filter(|a| a.binding().scene == record.zone);
            let area = matches
                .next()
                .ok_or("Weapon skill catalog omits a visited area")?;
            if matches.next().is_some() || area.identity() != record.area_identity {
                return Err("Weapon skills require exact unique visited populations".into());
            }
        }
        let mut next = self.clone();
        let mut changed = false;
        for record in &mut next.records {
            changed |= {
                let portable_data = record.data_mut();
                portable_data.weapon_skills.adopt(
                    portable_data.career,
                    portable_data.party_battle.physical,
                    portable_data.tactical.skills,
                    ready,
                )
            }?;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_race_attributes(
        &self,
        areas: &[world_core::area::Definition],
        expected: world_core::attributes::Race,
        ready: bool,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if !ready {
            return Err("Race attributes require the validated source policy".into());
        }
        self.validate_race_profile(expected)?;
        for record in &self.records {
            if record.zone != self.active && record.projectile.pending().is_some() {
                return Err("Inactive visit contains an orphaned paid projectile".into());
            }
            safe_departure(record)?;
            if record.zone == self.active && record.projectile.busy() {
                return Err("Finish ranged action recovery before race attribute adoption".into());
            }
            let mut matches = areas.iter().filter(|a| a.binding().scene == record.zone);
            let area = matches
                .next()
                .ok_or("Race attribute catalog omits a visited area")?;
            if matches.next().is_some() || area.identity() != record.area_identity {
                return Err("Race attributes require exact unique visited populations".into());
            }
        }
        let mut next = self.clone();
        let mut changed = false;
        for record in &mut next.records {
            changed |= {
                let portable_data = record.data_mut();
                portable_data.party_battle.race_attributes.adopt(
                    portable_data.career,
                    portable_data.inventory,
                    portable_data.party_battle.attributes,
                    expected,
                    ready,
                )
            }?;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate_race_profile(expected)?;
        Ok(Some(next))
    }
    /// Prepare a checked objective extension in memory; disk/revision stay unchanged.
    /// Identity changes still require the exact predecessor definition, never a caller snapshot.
    pub(crate) fn prepare_objective(
        &mut self,
        zone: u64,
        definition: &world_core::area_objective::Definition,
    ) -> Result<(), String> {
        self.require_ordinary()?;
        let Ok(index) = self.records.binary_search_by_key(&zone, |s| s.zone) else {
            return Ok(());
        };
        let mut candidate = self.clone();
        let record = &mut candidate.records[index];
        if record.area_identity != definition.population() {
            return Err("Objective extension differs from the saved population.".into());
        }
        record.area_objective = if record.area_objective.enabled() {
            {
                let portable_data = record.data_mut();
                portable_data.area_objective.prepare(
                    definition,
                    portable_data.progression.wins,
                    portable_data.career,
                )
            }?
        } else {
            world_core::area_objective::Progress::new(definition)
        };
        candidate.discard_stale_presentation();
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }
    /// Bind only an absent/exact loot definition, in memory before publication.
    pub(crate) fn prepare_loot(
        &mut self,
        zone: u64,
        definition: &world_core::area_loot::Definition,
    ) -> Result<(), String> {
        self.require_ordinary()?;
        let Ok(index) = self.records.binary_search_by_key(&zone, |s| s.zone) else {
            return Ok(());
        };
        let mut candidate = self.clone();
        let record = &mut candidate.records[index];
        record.area_loot = {
            let portable_data = record.data_mut();
            portable_data
                .area_loot
                .prepare(Some(definition), portable_data.area_identity)
        }?;
        record.loot = definition.prepare_pool(record.loot, record.progression.wins)?;
        candidate.discard_stale_presentation();
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }
    pub(crate) fn prepare_shop(
        &mut self,
        zone: u64,
        definition: &world_core::area_shop::Definition,
    ) -> Result<(), String> {
        self.require_ordinary()?;
        let Ok(index) = self.records.binary_search_by_key(&zone, |s| s.zone) else {
            return Ok(());
        };
        let mut candidate = self.clone();
        let record = &mut candidate.records[index];
        record.area_shop = {
            let portable_data = record.data_mut();
            portable_data
                .area_shop
                .prepare(Some(definition), portable_data.area_identity)
        }?;
        record.wallet = record.wallet.prepare();
        record.loot = definition.prepare_pool(record.loot, record.progression.wins)?;
        candidate.discard_stale_presentation();
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }
    fn discard_stale_presentation(&mut self) {
        if self
            .active_presentation
            .as_ref()
            .is_some_and(|capsule| capsule.validate(self.active_ref(), self.revision).is_err())
        {
            self.active_presentation = None;
        }
    }
    fn upsert(&mut self, snapshot: Snapshot) -> Result<(), String> {
        self.require_ordinary()?;
        snapshot.validate()?;
        if snapshot.puppetmaster_instance.active() {
            return Err("Use the dedicated instance transaction for an active binding".into());
        }
        if self.record(snapshot.zone).is_some_and(|r| {
            r.area_identity != snapshot.area_identity
                || !snapshot.fire_witness.retains_history(&r.fire_witness)
                || ambient_history_regressed(r, &snapshot)
                || (r.puppetmaster_effects.adopted() && !snapshot.puppetmaster_effects.adopted())
                || (r.puppetmaster_triggers.adopted() && !snapshot.puppetmaster_triggers.adopted())
                || (r.puppetmaster_feedback.adopted() && !snapshot.puppetmaster_feedback.adopted())
                || (r.puppetmaster_circuits.adopted() && !snapshot.puppetmaster_circuits.adopted())
                || (r.puppetmaster_damage.adopted() && !snapshot.puppetmaster_damage.adopted())
                || (r.puppetmaster_toolkit.adopted() && !snapshot.puppetmaster_toolkit.adopted())
                || r.puppetmaster_auxiliary.adopted() && !snapshot.puppetmaster_auxiliary.adopted()
                || r.puppetmaster_gear_effects.adopted()
                    && !snapshot.puppetmaster_gear_effects.adopted()
                || puppetmaster_stringing_regressed(r, &snapshot)
                || puppetmaster_source_regressed(r, &snapshot)
                || bard_regressed(r, &snapshot)
                || (r.party_abilities.enabled() && !snapshot.party_abilities.enabled())
                || (r.weapon_skills.enabled() && r.weapon_skills != snapshot.weapon_skills)
                || (r.party_battle.race_attributes.enabled()
                    && r.party_battle.race_attributes != snapshot.party_battle.race_attributes)
                || (r.storage.enabled() && !snapshot.storage.enabled())
                || (r.inventory.expanded() && !snapshot.inventory.expanded())
                || (r.real_magic.party_enabled() && !snapshot.real_magic.party_enabled())
                || (r.party_battle.tiered_magic() && !snapshot.party_battle.tiered_magic())
                || (r.party_battle.recovery_revision() > snapshot.party_battle.recovery_revision())
                || (r.tactical.skills.enabled() && !snapshot.tactical.skills.enabled())
                || (r.tactical.skills.extension_enabled()
                    && !snapshot.tactical.skills.extension_enabled())
                || (r.tactical.skills.defense_enabled()
                    && !snapshot.tactical.skills.defense_enabled())
                || (r.tactical.skills.ranged_enabled()
                    && !snapshot.tactical.skills.ranged_enabled())
                || (r.real_magic.control_enabled() && !snapshot.real_magic.control_enabled())
                || (r.royal_mission.enabled() && !snapshot.royal_mission.enabled())
                || (r.stars.enabled() && !snapshot.stars.enabled())
                || (r.steal.enabled() && !snapshot.steal.enabled())
                || (r.special.enabled() && !snapshot.special.enabled())
                || (r.maat.enabled() && !snapshot.maat.enabled())
                || (r.item_use.enabled() && !snapshot.item_use.enabled())
                || (r.rank_seven.enabled() && !snapshot.rank_seven.enabled())
                || (r.afflictions.enabled() && !snapshot.afflictions.enabled())
                || (r.afflictions.extra_enabled() && !snapshot.afflictions.extra_enabled())
                || (r.field_magic.enabled() && !snapshot.field_magic.enabled())
                || (r.medicine.extra_enabled() && !snapshot.medicine.extra_enabled())
                || (r.party_battle.physical.enabled() && !snapshot.party_battle.physical.enabled())
                || (r.party_battle.attributes.enabled()
                    && !snapshot.party_battle.attributes.enabled())
                || (r.party_battle.enhancing.enabled()
                    && !snapshot.party_battle.enhancing.enabled())
                || (r.party_battle.absorption.enabled()
                    && !snapshot.party_battle.absorption.enabled())
                || (r.finale.enabled() && !snapshot.finale.enabled())
                || (r.lightbringer.enabled() && !snapshot.lightbringer.enabled())
                || (r.real_magic.additional_enabled() && !snapshot.real_magic.additional_enabled())
                || (r.medicine.enabled() && !snapshot.medicine.enabled())
                || (r.kazham.enabled() && !snapshot.kazham.enabled())
                || (r.zone == snapshot.zone
                    && r.secret_weapon.enabled()
                    && !snapshot.secret_weapon.enabled())
                || (r.tactical.abilities.enabled() && !snapshot.tactical.abilities.enabled())
                || (r.tactical.abilities.extension_revision()
                    > snapshot.tactical.abilities.extension_revision())
                || (r.tactical.abilities.healing_revision()
                    > snapshot.tactical.abilities.healing_revision())
                || (r.real_magic.support_enabled() && !snapshot.real_magic.support_enabled())
                || (r.real_magic.expanded() && !snapshot.real_magic.expanded())
                || (r.inventory.loadout.enabled() && !snapshot.inventory.loadout.enabled())
                || r.career.campaign() != snapshot.career.campaign()
                || (r.area_shop.enabled() && r.area_shop != snapshot.area_shop)
                || (r.area_loot.enabled() && r.area_loot != snapshot.area_loot)
                || (r.area_objective.enabled()
                    && r.area_objective.identity() != snapshot.area_objective.identity())
        }) {
            let r = self.record(snapshot.zone).expect("the refused record");
            let what = if r.area_identity != snapshot.area_identity {
                "the area's inhabitants"
            } else if !snapshot.fire_witness.retains_history(&r.fire_witness) {
                "the action history"
            } else if ambient_history_regressed(r, &snapshot) {
                "the fights nearby"
            } else if bard_regressed(r, &snapshot) {
                "the Bard's songs"
            } else if r.area_shop != snapshot.area_shop
                || r.area_loot != snapshot.area_loot
                || r.area_objective.identity() != snapshot.area_objective.identity()
            {
                "the area's shop, drops or objective"
            } else {
                "the character's rules"
            };
            return Err(format!(
                "Saved world population identity has changed ({what})."
            ));
        }
        // The Bard rules are the character's: once they start, every visited
        // area's record holds them (its own songs stay empty).
        for record in &mut self.records {
            if snapshot.bard_knowledge.adopted() && !record.bard_knowledge.adopted() {
                record.bard_knowledge.adopt();
                record.bard_runtime.adopt();
                record.bard_effects.adopt();
            }
            if snapshot.bard_tempo.adopted() && !record.bard_tempo.adopted() {
                record.bard_tempo.adopt();
            }
        }
        match self
            .records
            .binary_search_by_key(&snapshot.zone, |s| s.zone)
        {
            Ok(i) => self.records[i] = snapshot.clone(),
            Err(i) => {
                if self.records.len() == MAX_WORLDS {
                    return Err("Character journal world limit reached.".into());
                }
                self.records.insert(i, snapshot.clone());
            }
        }
        Ok(())
    }
    fn next_revision(&mut self) -> Result<(), String> {
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or("Character journal revision exhausted.")?;
        self.active_presentation = None;
        Ok(())
    }
    fn adopt_stars(&self, areas: &[world_core::area::Definition]) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        world_core::limit_break::stars::world::validate_pack(areas)?;
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            let area = areas
                .iter()
                .find(|a| a.binding().scene == r.zone)
                .ok_or("Stars catalog omits a visited area; preserve save")?;
            if area.identity() != r.area_identity
                || !r.special.enabled()
                || !r.royal_mission.enabled()
                || r.stars.enabled() != r.steal.enabled()
            {
                return Err("Complete the special ability and Stars population upgrades first; preserve save".into());
            }
            changed |= {
                let portable_data = r.data_mut();
                portable_data.stars.adopt(portable_data.career, true, true)
            }?;
            if {
                let portable_data = r.data_mut();
                portable_data.steal.adopt(portable_data.career, true)
            }? {
                r.steal_claims =
                    world_core::steal::Claims::for_population(r.area_identity, r.area_combat);
                changed = true;
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_item_use(
        &self,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        world_core::limit_break::stars::world::validate_pack(areas)?;
        let port = areas
            .iter()
            .find(|a| a.binding().area_ordinal == 232)
            .ok_or("Missing Port San d'Oria supplies")?;
        before.validate_area(port)?;
        after.validate_area(port)?;
        world_core::area_shop::Binding::new(before).extend(before, after)?;
        world_core::item_use::validate_supply(after)?;
        if after.offers().len() != before.offers().len() + 1
            || before
                .offer(world_core::inventory::Item::InstantWarp)
                .is_some()
        {
            return Err("Timed item supply must add exactly its Warp offer".into());
        }
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            let area = areas
                .iter()
                .find(|a| a.binding().scene == r.zone)
                .ok_or("Timed item catalog omits a visited world")?;
            if area.identity() != r.area_identity
                || !r.stars.enabled()
                || !r.steal.enabled()
                || !r.special.enabled()
            {
                return Err(
                    "Complete the Stars preview upgrade before timed items; preserve save".into(),
                );
            }
            if r.zone == port.binding().scene
                && r.area_shop != world_core::area_shop::Binding::new(after)
            {
                if r.area_shop.enabled()
                    && r.area_shop != world_core::area_shop::Binding::new(before)
                {
                    return Err("Unknown saved item supplier; preserve save".into());
                }
                r.area_shop = world_core::area_shop::Binding::new(after);
                r.loot = after.prepare_pool(r.loot, r.progression.wins)?;
                changed = true;
            }
            changed |= {
                let portable_data = r.data_mut();
                portable_data.item_use.adopt(portable_data.career, true)
            }?;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_special(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        if !world_core::nation_mission::royal::available_in(areas)? {
            return Err("Special abilities require the complete Royal catalog".into());
        }
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            let area = areas
                .iter()
                .find(|a| a.binding().scene == r.zone)
                .ok_or("Special ability catalog omits a visited area; preserve save")?;
            if area.identity() != r.area_identity {
                return Err(
                    "Population changed before special ability adoption; preserve save".into(),
                );
            }
            changed |= {
                let portable_data = r.data_mut();
                portable_data
                    .special
                    .adopt(portable_data.career, portable_data.royal_mission.enabled())
            }?;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn upgrade_fountain_recovery(
        &self,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        use world_core::{
            additional_magic as magic,
            area_shop::{Binding, Definition},
            inventory::Item,
            nation_mission::finale,
        };
        self.validate()?;
        if !finale::fountain::available_in(areas)?
            || !world_core::medicine::validate_sources(&[after])?
            || !magic::validate_sources(&[after])?
        {
            return Err("Complete Fountain/recovery acquisition catalog required".into());
        }
        let town = areas
            .iter()
            .find(|a| a.identity() == after.population() && a.binding().area_ordinal == 230)
            .ok_or("Southern recovery population absent")?;
        before.validate_area(town)?;
        after.validate_area(town)?;
        let base = Definition::new(
            town,
            after.actor(),
            after
                .offers()
                .iter()
                .copied()
                .filter(|o| {
                    o.item != Item::EchoDrops
                        && !o.item.real_scroll().is_some_and(|s| s.spell().additional())
                })
                .collect(),
        )?;
        let recovery = Definition::new(
            town,
            after.actor(),
            after
                .offers()
                .iter()
                .copied()
                .filter(|o| o.item != Item::EchoDrops)
                .collect(),
        )?;
        if before != &base && before != &recovery && before != after {
            return Err("Fountain upgrade changes predecessor merchant stock/prices".into());
        }
        Binding::new(&base).extend(&base, after)?;
        if after.offers().len() != base.offers().len() + 3 {
            return Err("Fountain upgrade must add only its three recovery offers".into());
        }
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            let area = areas
                .iter()
                .find(|a| a.binding().scene == r.zone)
                .ok_or("Fountain catalog omits a visited area; preserve save")?;
            if area.identity() != r.area_identity
                || !r.rank_seven.enabled()
                || !r.real_magic.control_enabled()
                || !r.tactical.skills.enabled()
                || !r.party_battle.tiered_magic()
                || r.finale.requires_later_content()
            {
                return Err("Finish predecessor population/shared-rule upgrades before Fountain; preserve save".into());
            }
            if r.zone == town.binding().scene {
                let target = Binding::new(after);
                if r.area_shop != target {
                    // Canonical empty binding is a supported legacy visit,
                    // just as Binding::prepare permits on normal Continue.
                    if r.area_shop == Binding::default() {
                        r.area_shop = r.area_shop.prepare(Some(after), area.identity())?;
                    } else if r.area_shop == Binding::new(&base) {
                        r.area_shop = r.area_shop.extend(&base, after)?;
                    } else if r.area_shop == Binding::new(&recovery) {
                        r.area_shop = r.area_shop.extend(&recovery, after)?;
                    } else {
                        return Err("Unknown predecessor Southern supply; preserve save".into());
                    }
                    changed = true;
                }
            }
            changed |= {
                let portable_data = r.data_mut();
                portable_data.afflictions.adopt(portable_data.career, true)
            }?;
            changed |= {
                let portable_data = r.data_mut();
                portable_data
                    .real_magic
                    .adopt_additional(portable_data.career, true)
            }?;
            changed |= r.party_battle.adopt_additional()?;
            changed |= {
                let portable_data = r.data_mut();
                portable_data.medicine.adopt(
                    portable_data.career,
                    portable_data.real_magic.additional_enabled(),
                )
            }?;
            changed |= {
                let portable_data = r.data_mut();
                portable_data.finale.adopt(portable_data.rank_seven, true)
            }?;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_kazham(
        &self,
        areas: &[world_core::area::Definition],
        graph: &crate::connections::Graph,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        world_core::kazham::validate_acquisition(areas)?;
        let scenes = areas.iter().map(|a| a.binding().scene).collect::<Vec<_>>();
        if graph.services() != world_core::kazham::Route::ALL
            || !graph
                .inaccessible_from(crate::connections::SANDORIA_CITY, &scenes)?
                .is_empty()
        {
            return Err("Kazham requires its earned airship service and outward/return acquisition routes; preserve save".into());
        }
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            let area = areas
                .iter()
                .find(|a| a.binding().scene == r.zone)
                .ok_or("Kazham catalog omits a visited population; preserve save")?;
            if area.identity() != r.area_identity {
                return Err(
                    "Upgrade predecessor populations before adopting Kazham passage; preserve save"
                        .into(),
                );
            }
            if !r.kazham.enabled() {
                safe_departure(r)?;
                changed |= {
                    let portable_data = r.data_mut();
                    portable_data.kazham.adopt(portable_data.career, true)
                }?;
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_additional(
        &self,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.adopt_recovery_sources(areas, before, after, false)
    }
    fn adopt_status_recovery_sources(
        &self,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        if !world_core::additional_magic::validate_status_recovery_sources(&[after])? {
            return Err("Stona/Viruna acquisition pack is absent; preserve save".into());
        }
        let supplier = areas
            .iter()
            .find(|area| area.identity() == after.population())
            .ok_or("Stona/Viruna supply population is absent")?;
        if supplier.binding().area_ordinal != 230 || before.population() != after.population() {
            return Err("Stona/Viruna supply must retain Southern San d'Oria population".into());
        }
        if after.offers().len() != before.offers().len() + 2
            || world_core::additional_magic::STATUS_RECOVERY
                .iter()
                .any(|spell| {
                    before
                        .offer(
                            world_core::additional_magic::definition(*spell)
                                .scroll
                                .item(),
                        )
                        .is_some()
                })
        {
            return Err("Stona/Viruna adoption must add only its two scroll offers".into());
        }
        world_core::area_shop::Binding::new(before).extend(before, after)?;
        before.validate_area(supplier)?;
        after.validate_area(supplier)?;
        let mut next = self.clone();
        let mut changed = false;
        for record in &mut next.records {
            let area = areas
                .iter()
                .find(|area| area.binding().scene == record.zone)
                .ok_or("Stona/Viruna catalog omits a visited area; preserve save")?;
            if area.identity() != record.area_identity {
                return Err(
                    "Upgrade predecessor populations before Stona/Viruna; preserve save".into(),
                );
            }
            if record.party_battle.status_recovery_enabled() {
                continue;
            }
            safe_departure(record)?;
            changed |= record.party_battle.adopt_status_recovery()?;
            if record.zone == supplier.binding().scene {
                let desired = world_core::area_shop::Binding::new(after);
                if record.area_shop != desired {
                    record.area_shop = record.area_shop.extend(before, after)?;
                    changed = true;
                }
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    /// Adopt the Esuna/Erase/Sacrifice companion pack. Unlike the two preceding
    /// packs this adds no shop offer: all three scrolls already have authored
    /// suppliers, so the upgrade only records the ordered cooldown sidecar.
    fn adopt_status_cleanse_sources(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        world_core::party_battle::validate_status_cleanse_definition()?;
        let mut next = self.clone();
        let mut changed = false;
        for record in &mut next.records {
            let area = areas
                .iter()
                .find(|area| area.binding().scene == record.zone)
                .ok_or("Cleanse catalog omits a visited area; preserve save")?;
            if area.identity() != record.area_identity {
                return Err(
                    "Upgrade predecessor populations before the cleanse pack; preserve save".into(),
                );
            }
            if record.party_battle.status_cleanse_enabled() {
                continue;
            }
            if !record.party_battle.status_recovery_enabled()
                || !record.party_battle.cursna_enabled()
            {
                return Err(
                    "Cleanse adoption requires the existing Stona/Viruna and Cursna packs".into(),
                );
            }
            safe_departure(record)?;
            changed |= record.party_battle.adopt_status_cleanse()?;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_cursna_sources(
        &self,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        if !world_core::additional_magic::validate_cursna_sources(&[after])? {
            return Err("Authored Cursna supplier pack is absent; preserve save".into());
        }
        let supplier = areas
            .iter()
            .find(|area| area.identity() == after.population())
            .ok_or("Cursna supplier population is absent")?;
        let item = world_core::additional_magic::definition(world_core::spellbook::Spell::Cursna)
            .scroll
            .item();
        if supplier.binding().area_ordinal != 230
            || before.population() != after.population()
            || after.offers().len() != before.offers().len() + 1
            || before.offer(item).is_some()
            || after.offer(item) != Some(world_core::additional_magic::cursna_offer())
        {
            return Err("Cursna adoption must append only its authored Valeriano offer".into());
        }
        world_core::area_shop::Binding::new(before).extend(before, after)?;
        before.validate_area(supplier)?;
        after.validate_area(supplier)?;
        let mut next = self.clone();
        let mut changed = false;
        for record in &mut next.records {
            let area = areas
                .iter()
                .find(|area| area.binding().scene == record.zone)
                .ok_or("Cursna catalog omits a visited area; preserve save")?;
            if area.identity() != record.area_identity {
                return Err("Upgrade predecessor populations before Cursna; preserve save".into());
            }
            if record.party_battle.cursna_enabled() {
                continue;
            }
            if !record.party_battle.status_recovery_enabled() {
                return Err("Cursna adoption requires the existing Stona/Viruna pack".into());
            }
            safe_departure(record)?;
            changed |= record.party_battle.adopt_cursna()?;
            if record.zone == supplier.binding().scene {
                let desired = world_core::area_shop::Binding::new(after);
                if record.area_shop != desired {
                    record.area_shop = record.area_shop.extend(before, after)?;
                    changed = true;
                }
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_recovery_sources(
        &self,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
        damage: bool,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        if !world_core::additional_magic::validate_sources(&[after])? {
            return Err("Recovery acquisition pack is absent; preserve save".into());
        }
        if damage && !world_core::additional_magic::validate_damage_sources(&[after])? {
            return Err("Damage recovery acquisition is absent; preserve save".into());
        }
        let spells = if damage {
            &world_core::additional_magic::DAMAGE_SPELLS
        } else {
            &world_core::additional_magic::SPELLS
        };
        let supplier = areas
            .iter()
            .find(|a| a.identity() == after.population())
            .ok_or("Recovery supply population is absent")?;
        if supplier.binding().area_ordinal != 230 || before.population() != after.population() {
            return Err("Recovery supply must retain Southern San d'Oria population".into());
        }
        if after.offers().len() != before.offers().len() + 2
            || spells.iter().any(|s| {
                before
                    .offer(world_core::additional_magic::definition(*s).scroll.item())
                    .is_some()
            })
        {
            return Err("Recovery adoption must add only its two scroll offers".into());
        }
        // Validate the complete predecessor even when that town is unvisited.
        world_core::area_shop::Binding::new(before).extend(before, after)?;
        before.validate_area(supplier)?;
        after.validate_area(supplier)?;
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            let area = areas
                .iter()
                .find(|a| a.binding().scene == r.zone)
                .ok_or("Recovery catalog omits a visited area; preserve save")?;
            if area.identity() != r.area_identity
                || !r.real_magic.control_enabled()
                || !r.tactical.skills.enabled()
            {
                return Err(
                    "Upgrade predecessor populations/control rules before recovery; preserve save"
                        .into(),
                );
            }
            if damage
                && (!r.real_magic.additional_enabled() || !r.party_battle.additional_enabled())
            {
                return Err("Adopt the original recovery pack first; preserve save".into());
            }
            if damage {
                safe_departure(r)?;
            }
            if r.zone == supplier.binding().scene {
                let desired = world_core::area_shop::Binding::new(after);
                if r.area_shop != desired {
                    r.area_shop = r.area_shop.extend(before, after)?;
                    changed = true;
                }
            }
            changed |= {
                let portable_data = r.data_mut();
                portable_data.afflictions.adopt(portable_data.career, true)
            }?;
            changed |= {
                let portable_data = r.data_mut();
                portable_data
                    .real_magic
                    .adopt_additional(portable_data.career, true)
            }?;
            changed |= r.party_battle.adopt_additional()?;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_elemental_area_supplies(
        &self,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let supplier = areas
            .iter()
            .find(|a| a.binding().area_ordinal == world_core::elemental_area_magic::AREA)
            .ok_or("Elemental area supplier population missing")?;
        if world_core::elemental_area_magic::extend_shop(supplier, before)? != *after {
            return Err(
                "Elemental area upgrade adds only the complete family at authored prices".into(),
            );
        }
        let new = world_core::area_shop::Binding::new(before).extend(before, after)?;
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            let area = areas
                .iter()
                .find(|a| a.binding().scene == r.zone)
                .ok_or("Elemental area catalog omits a visited area")?;
            if area.identity() != r.area_identity || !r.real_magic.additional_enabled() {
                return Err("Complete predecessor magic pack first; preserve save".into());
            }
            safe_departure(r)?;
            if r.zone == supplier.binding().scene && r.area_shop != new {
                r.area_shop = r.area_shop.extend(before, after)?;
                changed = true;
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_complete_magic_supplies(
        &self,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let supplier = areas
            .iter()
            .find(|a| a.binding().area_ordinal == world_core::complete_magic::AREA)
            .ok_or("Complete magic supplier population missing")?;
        if world_core::complete_magic::extend_shop(supplier, before)? != *after {
            return Err(
                "Complete magic upgrade adds only the complete family at authored prices".into(),
            );
        }
        let new = world_core::area_shop::Binding::new(before).extend(before, after)?;
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            let area = areas
                .iter()
                .find(|a| a.binding().scene == r.zone)
                .ok_or("Complete magic catalog omits a visited area")?;
            if area.identity() != r.area_identity || !r.real_magic.additional_enabled() {
                return Err("Complete predecessor magic pack first; preserve save".into());
            }
            safe_departure(r)?;
            if r.zone == supplier.binding().scene && r.area_shop != new {
                r.area_shop = r.area_shop.extend(before, after)?;
                changed = true;
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_remedy_supplies(
        &self,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        use world_core::inventory::Item;
        self.validate()?;
        if !world_core::medicine::validate_remedy_sources(&[after])? {
            return Err(
                "Remedy upgrade requires the complete medicine supply; preserve save".into(),
            );
        }
        let mut expected_offers = before.offers().to_vec();
        let missing = world_core::medicine::DAMAGE_ITEMS
            .iter()
            .copied()
            .filter(|item| before.offer(*item).is_none())
            .collect::<Vec<_>>();
        if !missing
            .iter()
            .all(|item| matches!(*item, Item::Antidote | Item::EyeDrops | Item::HolyWater))
            || !(missing.len() == 1 && missing[0] == Item::HolyWater || missing.len() == 3)
            || world_core::medicine::DAMAGE_ITEMS.iter().any(|item| {
                before
                    .offer(*item)
                    .is_some_and(|offer| offer != world_core::medicine::remedy_offer(*item))
            })
        {
            return Err("Remedy upgrade has an unknown predecessor stock; preserve save".into());
        }
        expected_offers.extend(
            missing
                .iter()
                .copied()
                .map(world_core::medicine::remedy_offer),
        );
        let expected = world_core::area_shop::Definition::new(
            areas
                .iter()
                .find(|a| a.identity() == before.population())
                .ok_or("Remedy supplier population missing")?,
            before.actor(),
            expected_offers,
        )?;
        if expected != *after {
            return Err(
                "Remedy upgrade adds only the missing authored offers; preserve save".into(),
            );
        }
        let old = world_core::area_shop::Binding::new(before);
        let new = old.extend(before, after)?;
        let supplier = areas
            .iter()
            .find(|a| a.identity() == after.population() && a.binding().area_ordinal == 230)
            .ok_or("Remedy supplier population missing")?;
        before.validate_area(supplier)?;
        after.validate_area(supplier)?;
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            let area = areas
                .iter()
                .find(|a| a.binding().scene == r.zone)
                .ok_or("Remedy catalog omits a visited area")?;
            if area.identity() != r.area_identity
                || !r.medicine.enabled()
                || !r.real_magic.additional_enabled()
            {
                return Err(
                    "Complete predecessor recovery/medicine upgrade first; preserve save".into(),
                );
            }
            safe_departure(r)?;
            if r.zone == supplier.binding().scene && r.area_shop != new {
                r.area_shop = r.area_shop.extend(before, after)?;
                changed = true;
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_stoneskin_supplies(
        &self,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        if !world_core::stoneskin::validate_sources(&[after])?
            || after.offers().len() != before.offers().len() + 1
            || before
                .offer(world_core::inventory::Item::StoneskinScroll)
                .is_some()
        {
            return Err("Stoneskin upgrade adds only its one complete offer; preserve save".into());
        }
        let old = world_core::area_shop::Binding::new(before);
        let new = old.extend(before, after)?;
        let supplier = areas
            .iter()
            .find(|a| a.identity() == after.population() && a.binding().area_ordinal == 230)
            .ok_or("Stoneskin supplier population missing")?;
        before.validate_area(supplier)?;
        after.validate_area(supplier)?;
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            let area = areas
                .iter()
                .find(|a| a.binding().scene == r.zone)
                .ok_or("Stoneskin catalog omits a visited area")?;
            if area.identity() != r.area_identity
                || !r.medicine.enabled()
                || !r.real_magic.additional_enabled()
            {
                return Err(
                    "Complete predecessor recovery/medicine upgrade first; preserve save".into(),
                );
            }
            safe_departure(r)?;
            if r.zone == supplier.binding().scene && r.area_shop != new {
                r.area_shop = r.area_shop.extend(before, after)?;
                changed = true;
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_physical(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        world_core::physical::validate_definition()?;
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            safe_departure(r)?;
            let mut matches = areas.iter().filter(|a| a.binding().scene == r.zone);
            let area = matches.next().ok_or(
                "Melee catalog must retain every visited population exactly once; preserve save",
            )?;
            if matches.next().is_some() || area.identity() != r.area_identity {
                return Err("Melee catalog must retain every visited population exactly once; preserve save".into());
            }
            changed |= {
                let portable_data = r.data_mut();
                portable_data.party_battle.physical.adopt(
                    portable_data.career,
                    portable_data.party_battle.attributes,
                    portable_data.tactical.skills,
                    portable_data.afflictions.enabled(),
                )
            }?;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn validate_combat_family_records(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<(), String> {
        self.validate()?;
        for record in &self.records {
            safe_departure(record)?;
            let mut matches = areas.iter().filter(|a| a.binding().scene == record.zone);
            let area = matches
                .next()
                .ok_or("Combat family catalog omits a visited area; preserve save")?;
            if matches.next().is_some()
                || area.identity() != record.area_identity
                || !record.party_battle.attributes.enabled()
                || !record.party_battle.physical.enabled()
                || !record.tactical.skills.enabled()
                || !record.party_battle.tiered_magic()
            {
                return Err("Combat families require exact visited populations and adopted attributes/melee/skills; preserve save".into());
            }
        }
        Ok(())
    }
    fn adopt_combat_skill_extension(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate_combat_family_records(areas)?;
        let mut next = self.clone();
        let mut changed = false;
        for record in &mut next.records {
            changed |= {
                let portable_data = record.data_mut();
                portable_data
                    .tactical
                    .skills
                    .adopt_extension(portable_data.career, true)
            }?;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn combat_family_supplier_binding(
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<
        (
            u64,
            world_core::area_shop::Binding,
            world_core::area_shop::Binding,
        ),
        String,
    > {
        if !world_core::family_weapons::validate_sources(&[after])?
            || before
                .offers()
                .iter()
                .any(|o| world_core::family_weapons::definition(o.item).is_some())
            || after.offers().len()
                != before.offers().len() + world_core::family_weapons::offers()?.len()
        {
            return Err(
                "Combat family upgrade adds only its complete weapon offers; preserve save".into(),
            );
        }
        let mut matches = areas
            .iter()
            .filter(|a| a.binding().area_ordinal == 244 && a.identity() == after.population());
        let area = matches
            .next()
            .ok_or("Combat family supplier population missing")?;
        if matches.next().is_some() {
            return Err("Duplicate combat family supplier; preserve save".into());
        }
        before.validate_area(area)?;
        after.validate_area(area)?;
        let old = world_core::area_shop::Binding::new(before);
        let new = old.extend(before, after)?;
        Ok((area.binding().scene, old, new))
    }
    fn adopt_combat_family_supplies(
        &self,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        let (scene, old, new) = Self::combat_family_supplier_binding(areas, before, after)?;
        self.validate_combat_family_records(areas)?;
        let mut next = self.clone();
        let mut changed = false;
        for record in &mut next.records {
            if !record.tactical.skills.extension_enabled() {
                return Err(
                    "Adopt expanded combat skills before weapon supplies; preserve save".into(),
                );
            }
            if record.zone == scene && record.area_shop != new {
                if record.area_shop != old {
                    return Err("Combat family predecessor shop differs; preserve save".into());
                }
                record.area_shop = new;
                changed = true;
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_combat_families(
        &self,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        // Validate the complete supplier delta before preparing either change.
        Self::combat_family_supplier_binding(areas, before, after)?;
        let mut skills = self.adopt_combat_skill_extension(areas)?;
        if let Some(candidate) = &mut skills {
            candidate.revision = self.revision;
        }
        let candidate = skills.as_ref().unwrap_or(self);
        let supplies = candidate.adopt_combat_family_supplies(areas, before, after)?;
        let Some(mut next) = supplies.or(skills) else {
            return Ok(None);
        };
        // The combined in-memory transaction publishes only one revision/backup.
        next.revision = self.revision;
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn validate_defense_records(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<(), String> {
        self.validate()?;
        for record in &self.records {
            safe_departure(record)?;
            let mut matches = areas.iter().filter(|a| a.binding().scene == record.zone);
            let area = matches
                .next()
                .ok_or("Defense catalog omits a visited area; preserve save")?;
            if matches.next().is_some()
                || area.identity() != record.area_identity
                || !record.party_battle.attributes.enabled()
                || !record.party_battle.physical.enabled()
                || !record.tactical.skills.enabled()
                || !record.tactical.skills.extension_enabled()
                || !record.party_battle.tiered_magic()
            {
                return Err("Defenses require exact visited populations and adopted attributes/melee/skills; preserve save".into());
            }
        }
        Ok(())
    }
    fn adopt_defensive_skills(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate_defense_records(areas)?;
        let mut next = self.clone();
        let mut changed = false;
        for record in &mut next.records {
            changed |= {
                let portable_data = record.data_mut();
                portable_data
                    .tactical
                    .skills
                    .adopt_defense(portable_data.career, true)
            }?;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn defense_supplier_binding(
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<
        (
            u64,
            world_core::area_shop::Binding,
            world_core::area_shop::Binding,
        ),
        String,
    > {
        if !world_core::shield_gear::validate_sources(&[after])?
            || before
                .offers()
                .iter()
                .any(|o| world_core::shield_gear::definition(o.item).is_some())
            || after.offers().len()
                != before.offers().len() + world_core::shield_gear::offers()?.len()
        {
            return Err(
                "Defense upgrade adds only its complete shield offers; preserve save".into(),
            );
        }
        let mut matches = areas
            .iter()
            .filter(|a| a.binding().area_ordinal == 248 && a.identity() == after.population());
        let area = matches
            .next()
            .ok_or("Defense supplier population missing")?;
        if matches.next().is_some() {
            return Err("Duplicate defense supplier; preserve save".into());
        }
        before.validate_area(area)?;
        after.validate_area(area)?;
        let old = world_core::area_shop::Binding::new(before);
        let new = old.extend(before, after)?;
        Ok((area.binding().scene, old, new))
    }
    fn adopt_shield_supplies(
        &self,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        let (scene, old, new) = Self::defense_supplier_binding(areas, before, after)?;
        self.validate_defense_records(areas)?;
        let mut next = self.clone();
        let mut changed = false;
        for record in &mut next.records {
            if !record.tactical.skills.defense_enabled() {
                return Err("Adopt defensive skills before shield supplies; preserve save".into());
            }
            if record.zone == scene && record.area_shop != new {
                if record.area_shop != old {
                    return Err("Defense predecessor shop differs; preserve save".into());
                }
                record.area_shop = new;
                changed = true;
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_defenses(
        &self,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        // Validate the complete supplier delta before preparing either change.
        Self::defense_supplier_binding(areas, before, after)?;
        let mut skills = self.adopt_defensive_skills(areas)?;
        if let Some(candidate) = &mut skills {
            candidate.revision = self.revision;
        }
        let candidate = skills.as_ref().unwrap_or(self);
        let supplies = candidate.adopt_shield_supplies(areas, before, after)?;
        let Some(mut next) = supplies.or(skills) else {
            return Ok(None);
        };
        // The combined in-memory transaction publishes only one revision/backup.
        next.revision = self.revision;
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn validate_ranged_records(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<(), String> {
        self.validate()?;
        for record in &self.records {
            if record.zone == self.active && record.projectile.busy() {
                return Err("Finish ranged action recovery before adoption; preserve save".into());
            }
            if record.zone != self.active && record.projectile.pending().is_some() {
                return Err(
                    "Inactive visit contains an orphaned paid projectile; preserve save".into(),
                );
            }
            safe_departure(record)?;
            let mut matches = areas.iter().filter(|a| a.binding().scene == record.zone);
            let area = matches
                .next()
                .ok_or("Ranged catalog omits a visited area; preserve save")?;
            if matches.next().is_some()
                || area.identity() != record.area_identity
                || !record.party_battle.attributes.enabled()
                || !record.party_battle.physical.enabled()
                || !record.tactical.skills.enabled()
                || !record.tactical.skills.extension_enabled()
                || !record.tactical.skills.defense_enabled()
                || !record.party_battle.tiered_magic()
            {
                return Err("Ranged actions require exact visited populations and adopted attributes/melee/skills; preserve save".into());
            }
        }
        Ok(())
    }
    fn project_ranged_channel(&mut self) {
        // Travel retains a historical copy of character-wide recovery in the
        // source visit. The active record owns its elapsed global channel.
        let projectile = self.active().projectile;
        for record in &mut self.records {
            record.projectile = projectile;
        }
    }
    fn adopt_ranged_skills(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate_ranged_records(areas)?;
        let mut next = self.clone();
        let mut changed = false;
        for record in &mut next.records {
            changed |= {
                let portable_data = record.data_mut();
                portable_data
                    .tactical
                    .skills
                    .adopt_ranged(portable_data.career, true)
            }?;
        }
        if !changed {
            return Ok(None);
        }
        next.project_ranged_channel();
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn ranged_supplier_binding(
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<
        (
            u64,
            world_core::area_shop::Binding,
            world_core::area_shop::Binding,
        ),
        String,
    > {
        if !world_core::ranged_gear::validate_sources(&[after])?
            || before
                .offers()
                .iter()
                .any(|o| world_core::ranged_gear::definition(o.item).is_some())
            || after.offers().len()
                != before.offers().len() + world_core::ranged_gear::offers()?.len()
        {
            return Err(
                "Ranged upgrade adds only its complete ranged offers; preserve save".into(),
            );
        }
        let mut matches = areas
            .iter()
            .filter(|a| a.binding().area_ordinal == 232 && a.identity() == after.population());
        let area = matches.next().ok_or("Ranged supplier population missing")?;
        if matches.next().is_some() {
            return Err("Duplicate ranged supplier; preserve save".into());
        }
        before.validate_area(area)?;
        after.validate_area(area)?;
        let old = world_core::area_shop::Binding::new(before);
        let new = old.extend(before, after)?;
        Ok((area.binding().scene, old, new))
    }
    fn adopt_ranged_supplies(
        &self,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        let (scene, old, new) = Self::ranged_supplier_binding(areas, before, after)?;
        self.validate_ranged_records(areas)?;
        let mut next = self.clone();
        let mut changed = false;
        for record in &mut next.records {
            if !record.tactical.skills.ranged_enabled() {
                return Err("Adopt ranged skills before ranged supplies; preserve save".into());
            }
            if record.zone == scene && record.area_shop != new {
                if record.area_shop != old {
                    return Err("Ranged predecessor shop differs; preserve save".into());
                }
                record.area_shop = new;
                changed = true;
            }
        }
        if !changed {
            return Ok(None);
        }
        next.project_ranged_channel();
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_ranged(
        &self,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        // Validate the complete supplier delta before preparing either change.
        Self::ranged_supplier_binding(areas, before, after)?;
        let mut skills = self.adopt_ranged_skills(areas)?;
        if let Some(candidate) = &mut skills {
            candidate.revision = self.revision;
        }
        let candidate = skills.as_ref().unwrap_or(self);
        let supplies = candidate.adopt_ranged_supplies(areas, before, after)?;
        let Some(mut next) = supplies.or(skills) else {
            return Ok(None);
        };
        // The combined in-memory transaction publishes only one revision/backup.
        next.revision = self.revision;
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_progression_supplies(
        &self,
        areas: &[world_core::area::Definition],
        before: &[world_core::area_shop::Definition],
        after: &[world_core::area_shop::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        if before.len() != world_core::progression_gear::SUPPLIERS.len()
            || after.len() != before.len()
            || !world_core::progression_gear::validate_sources(&after.iter().collect::<Vec<_>>())?
            || before.iter().any(|s| {
                s.offers()
                    .iter()
                    .any(|o| world_core::progression_gear::contains(o.item))
            })
        {
            return Err(
                "Progression upgrade requires both exact predecessor suppliers; preserve save"
                    .into(),
            );
        }
        world_core::progression_gear::validate_populations(
            areas,
            &after.iter().collect::<Vec<_>>(),
        )?;
        let mut bindings = Vec::new();
        for (actor, ordinal) in world_core::progression_gear::SUPPLIERS {
            let mut olds = before.iter().filter(|s| s.actor() == actor);
            let old = olds
                .next()
                .ok_or("Missing progression predecessor supplier")?;
            let mut news = after.iter().filter(|s| s.actor() == actor);
            let new = news.next().ok_or("Missing progression supplier")?;
            if olds.next().is_some()
                || news.next().is_some()
                || new.offers().len()
                    != old.offers().len() + world_core::progression_gear::offers_for(actor)?.len()
            {
                return Err(
                    "Progression upgrade adds only its complete equipment offers; preserve save"
                        .into(),
                );
            }
            let mut populations = areas.iter().filter(|a| {
                a.binding().area_ordinal == ordinal && a.identity() == new.population()
            });
            let area = populations
                .next()
                .ok_or("Progression supplier population missing")?;
            if populations.next().is_some() {
                return Err("Duplicate progression supplier population; preserve save".into());
            }
            old.validate_area(area)?;
            new.validate_area(area)?;
            let previous = world_core::area_shop::Binding::new(old);
            let upgraded = previous.extend(old, new)?;
            bindings.push((area.binding().scene, previous, upgraded));
        }
        let mut next = self.clone();
        let mut changed = false;
        for record in &mut next.records {
            safe_departure(record)?;
            let mut matches = areas.iter().filter(|a| a.binding().scene == record.zone);
            let area = matches
                .next()
                .ok_or("Progression catalog omits a visited area; preserve save")?;
            if matches.next().is_some()
                || area.identity() != record.area_identity
                || !record.party_battle.physical.enabled()
                || !record.party_battle.attributes.enabled()
            {
                return Err("Progression upgrade requires exact visited populations and adopted melee/attributes; preserve save".into());
            }
            if let Some((_, previous, upgraded)) = bindings.iter().find(|b| b.0 == record.zone) {
                if record.area_shop == *upgraded {
                    continue;
                }
                if record.area_shop != *previous {
                    return Err("Progression predecessor shop differs; preserve save".into());
                }
                record.area_shop = *upgraded;
                changed = true;
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    /// One additive stock stage across both existing, unchanged suppliers.
    fn adopt_wave_b_supplies(
        &self,
        areas: &[world_core::area::Definition],
        before: &[world_core::area_shop::Definition],
        after: &[world_core::area_shop::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        use world_core::{area_shop::Binding, wave_b_supplies as supply};
        self.validate()?;
        if before.len() != supply::SUPPLIERS.len()
            || after.len() != before.len()
            || !supply::validate_sources(&after.iter().collect::<Vec<_>>())?
            || before.iter().any(|shop| {
                shop.offers()
                    .iter()
                    .any(|offer| supply::contains(offer.item))
            })
        {
            return Err(
                "Wave B supplies require both exact predecessor shops and complete new stock"
                    .into(),
            );
        }
        let mut bindings = Vec::new();
        for (actor, ordinal) in supply::SUPPLIERS {
            let old: Vec<_> = before.iter().filter(|shop| shop.actor() == actor).collect();
            let new: Vec<_> = after.iter().filter(|shop| shop.actor() == actor).collect();
            if old.len() != 1 || new.len() != 1 {
                return Err("Wave B supplier must occur exactly once".into());
            }
            let populations: Vec<_> = areas
                .iter()
                .filter(|area| {
                    area.binding().area_ordinal == ordinal && area.identity() == old[0].population()
                })
                .collect();
            if populations.len() != 1 {
                return Err("Wave B supplier requires its unchanged unique population".into());
            }
            let area = populations[0];
            if supply::extend_shop(area, old[0])? != *new[0] {
                return Err("Wave B upgrade changes old offers/prices or omits new stock".into());
            }
            let previous = Binding::new(old[0]);
            bindings.push((
                area.binding().scene,
                previous,
                previous.extend(old[0], new[0])?,
            ));
        }
        let mut next = self.clone();
        let mut changed = false;
        for record in &mut next.records {
            safe_departure(record)?;
            if record.projectile.busy() || record.ranged_weapon_skill.used() {
                return Err("Finish paid ranged actions before the Wave B supply upgrade".into());
            }
            let matching: Vec<_> = areas
                .iter()
                .filter(|area| area.binding().scene == record.zone)
                .collect();
            if matching.len() != 1 || matching[0].identity() != record.area_identity {
                return Err(
                    "Wave B catalog must retain every visited population exactly once".into(),
                );
            }
            if let Some((_, previous, upgraded)) = bindings.iter().find(|row| row.0 == record.zone)
            {
                if record.area_shop == *upgraded {
                    continue;
                }
                if record.area_shop != *previous {
                    return Err("Unknown visited Wave B predecessor shop; preserve save".into());
                }
                record.area_shop = *upgraded;
                changed = true;
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_endgame_supplies(
        &self,
        areas: &[world_core::area::Definition],
        before: &[world_core::area_shop::Definition],
        after: &[world_core::area_shop::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        if before.len() != world_core::endgame_gear::SUPPLIERS.len()
            || after.len() != before.len()
            || !world_core::endgame_gear::validate_sources(&after.iter().collect::<Vec<_>>())?
            || before.iter().any(|s| {
                s.offers()
                    .iter()
                    .any(|o| world_core::endgame_gear::contains(o.item))
            })
        {
            return Err(
                "Endgame stock upgrade requires both exact predecessor suppliers; preserve save"
                    .into(),
            );
        }
        world_core::progression_gear::validate_populations(
            areas,
            &after.iter().collect::<Vec<_>>(),
        )?;
        let mut bindings = Vec::new();
        for (actor, ordinal) in world_core::endgame_gear::SUPPLIERS {
            let mut olds = before.iter().filter(|s| s.actor() == actor);
            let old = olds.next().ok_or("Missing endgame predecessor supplier")?;
            let mut news = after.iter().filter(|s| s.actor() == actor);
            let new = news.next().ok_or("Missing endgame supplier")?;
            if olds.next().is_some()
                || news.next().is_some()
                || new.offers().len()
                    != old.offers().len() + world_core::endgame_gear::offers_for(actor)?.len()
            {
                return Err(
                    "Endgame upgrade adds only its complete level 70-75 offers; preserve save"
                        .into(),
                );
            }
            let mut populations = areas.iter().filter(|a| {
                a.binding().area_ordinal == ordinal && a.identity() == new.population()
            });
            let area = populations
                .next()
                .ok_or("Endgame supplier population missing")?;
            if populations.next().is_some() {
                return Err("Duplicate endgame supplier population; preserve save".into());
            }
            old.validate_area(area)?;
            new.validate_area(area)?;
            let previous = world_core::area_shop::Binding::new(old);
            let upgraded = previous.extend(old, new)?;
            bindings.push((area.binding().scene, previous, upgraded));
        }
        let mut next = self.clone();
        let mut changed = false;
        for record in &mut next.records {
            safe_departure(record)?;
            let mut matches = areas.iter().filter(|a| a.binding().scene == record.zone);
            let area = matches
                .next()
                .ok_or("Endgame catalog omits a visited area; preserve save")?;
            if matches.next().is_some()
                || area.identity() != record.area_identity
                || !record.party_battle.physical.enabled()
                || !record.party_battle.attributes.enabled()
            {
                return Err("Endgame upgrade requires exact visited populations and adopted melee/attributes; preserve save".into());
            }
            if let Some((_, previous, upgraded)) = bindings.iter().find(|b| b.0 == record.zone) {
                if record.area_shop == *upgraded {
                    continue;
                }
                if record.area_shop != *previous {
                    return Err("Endgame predecessor shop differs; preserve save".into());
                }
                record.area_shop = *upgraded;
                changed = true;
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_attribute_supplies(
        &self,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        if !world_core::stoneskin::validate_sources(&[after])?
            || !world_core::stat_gear::validate_sources(&[after])?
            || after.offers().len()
                != before.offers().len() + world_core::stat_gear::catalog()?.len()
            || world_core::stat_gear::catalog()?
                .iter()
                .any(|a| before.offer(a.item).is_some())
        {
            return Err(
                "Attribute upgrade adds only its complete stat gear offers; preserve save".into(),
            );
        }
        let old = world_core::area_shop::Binding::new(before);
        let new = old.extend(before, after)?;
        let supplier = areas
            .iter()
            .find(|a| a.identity() == after.population() && a.binding().area_ordinal == 230)
            .ok_or("Attribute supplier population missing")?;
        before.validate_area(supplier)?;
        after.validate_area(supplier)?;
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            let area = areas
                .iter()
                .find(|a| a.binding().scene == r.zone)
                .ok_or("Attribute catalog omits a visited area")?;
            if area.identity() != r.area_identity
                || !r.medicine.enabled()
                || !r.real_magic.additional_enabled()
            {
                return Err(
                    "Complete predecessor recovery/medicine upgrade first; preserve save".into(),
                );
            }
            safe_departure(r)?;
            if r.zone == supplier.binding().scene && r.area_shop != new {
                r.area_shop = r.area_shop.extend(before, after)?;
                changed = true;
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_fountain(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        if !world_core::nation_mission::finale::fountain::available_in(areas)? {
            return Err("Complete Fountain content catalog required; preserve save".into());
        }
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            let area = areas
                .iter()
                .find(|a| a.binding().scene == r.zone)
                .ok_or("Fountain catalog omits a visited area; preserve save")?;
            if area.identity() != r.area_identity
                || !r.rank_seven.enabled()
                || !r.tactical.skills.enabled()
                || !r.real_magic.control_enabled()
            {
                return Err("Upgrade predecessor populations/shared combat before Fountain adoption; preserve save".into());
            }
            changed |= {
                let portable_data = r.data_mut();
                portable_data.afflictions.adopt(portable_data.career, true)
            }?;
            changed |= {
                let portable_data = r.data_mut();
                portable_data.finale.adopt(portable_data.rank_seven, true)
            }?;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_lightbringer(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let mut next = self.clone();
        let mut changed = false;
        for record in &mut next.records {
            let area = areas
                .iter()
                .find(|area| area.binding().scene == record.zone)
                .ok_or("Lightbringer catalog omits a visited area; preserve save")?;
            if area.identity() != record.area_identity || !record.finale.enabled() {
                return Err("Upgrade predecessor populations/finale book before Lightbringer adoption; preserve save".into());
            }
            changed |= {
                let portable_data = record.data_mut();
                portable_data.lightbringer.adopt(portable_data.finale, true)
            }?;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn upgrade_lightbringer(
        &self,
        areas: &[world_core::area::Definition],
        population: Option<&crate::population_migration::Change<'_>>,
    ) -> Result<Option<Self>, String> {
        let mut next = if let Some(change) = population {
            self.migrate_population(change)?
                .unwrap_or_else(|| self.clone())
        } else {
            self.clone()
        };
        if let Some(adopted) = next.adopt_lightbringer(areas)? {
            next = adopted;
        }
        if next == *self {
            return Ok(None);
        }
        // Population migration and capability adoption form one logical upgrade
        // and therefore publish one revision and one exact predecessor backup.
        next.revision = self.revision;
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_rank_seven(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        world_core::nation_mission::rank_seven::validate_pack_definition()?;
        if !world_core::nation_mission::rank_seven::available_in(areas)? {
            return Err("Rank7 mission content pack absent; preserve save".into());
        }
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            let area = areas
                .iter()
                .find(|a| a.binding().scene == r.zone)
                .ok_or("Rank7 catalog omits a visited area; preserve save")?;
            if area.identity() != r.area_identity || !r.item_use.enabled() || !r.stars.enabled() {
                return Err("Complete Stars services and population upgrades before rank7 adoption; preserve save".into());
            }
            changed |= {
                let portable_data = r.data_mut();
                portable_data
                    .rank_seven
                    .adopt(portable_data.royal_mission, true)
            }?;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_royal(&self, areas: &[world_core::area::Definition]) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        if !world_core::nation_mission::royal::available_in(areas)? {
            return Err("Royal mission content pack is absent".into());
        }
        for record in &self.records {
            let area = areas
                .iter()
                .find(|a| a.binding().scene == record.zone)
                .ok_or("Royal mission catalog omits a visited area; preserve save")?;
            if area.identity() != record.area_identity {
                return Err(
                    "Complete the population upgrade before adopting royal missions; preserve save"
                        .into(),
                );
            }
        }
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            changed |= {
                let portable_data = r.data_mut();
                portable_data
                    .royal_mission
                    .adopt(portable_data.real_magic.control_enabled(), true)
            }?;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_control(
        &self,
        area: &world_core::area::Definition,
        shop: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        world_core::control_magic::validate_supplier(shop)?;
        if area.binding().scene != world_core::support_magic::MHAURA
            || area.binding().area_ordinal != 249
            || area.identity() != shop.population()
        {
            return Err("Control supply requires the actual Mhaura population".into());
        }
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            changed |= {
                let portable_data = r.data_mut();
                portable_data.real_magic.adopt_control(
                    portable_data.career,
                    portable_data.tactical.abilities.enabled(),
                )
            }?;
            let rounds = r.combat_rounds();
            r.data_mut().battle_group.controls.prepare_pools(&rounds);
            if r.zone == world_core::support_magic::MHAURA {
                if r.area_identity != shop.population() {
                    return Err("Unknown control supplier population".into());
                }
                let binding = world_core::area_shop::Binding::new(shop);
                if r.area_shop != binding {
                    let mut offers = world_core::support_magic::catalog()[..12]
                        .iter()
                        .map(|e| world_core::area_shop::Offer {
                            item: e.definition.scroll.item(),
                            buy: e.buy,
                            sell: 0,
                        })
                        .collect::<Vec<_>>();
                    offers.sort_by_key(|o| o.item as u32);
                    let before =
                        world_core::area_shop::Definition::new(area, shop.actor(), offers)?;
                    if r.area_shop != world_core::area_shop::Binding::new(&before) {
                        return Err("Unknown predecessor Mhaura support supplier".into());
                    }
                    r.area_shop = binding;
                    changed = true;
                }
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_abilities(&self) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            changed |= {
                let portable_data = r.data_mut();
                portable_data.tactical.abilities.adopt(
                    portable_data.career,
                    portable_data.real_magic.support_enabled(),
                )
            }?;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_support(
        &self,
        shop: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let all_support = world_core::support_magic::catalog();
        let support_catalog = match shop.offers().len() {
            12 => &all_support[..12],
            13 => &all_support[..13],
            14 => &all_support[..14],
            15 => &all_support[..15],
            n if n == all_support.len() => all_support,
            _ => &[],
        };
        if shop.actor() != world_core::support_magic::SUPPLIER
            || support_catalog.is_empty()
            || support_catalog.iter().any(|e| {
                shop.offer(e.definition.scroll.item())
                    != Some(world_core::area_shop::Offer {
                        item: e.definition.scroll.item(),
                        buy: e.buy,
                        sell: 0,
                    })
            })
        {
            return Err("Support adoption requires the complete authored Mhaura supply".into());
        }
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            if !r.tactical.skills.enabled() {
                return Err("Upgrade melee progression before support magic".into());
            }
            changed |= {
                let portable_data = r.data_mut();
                portable_data.real_magic.adopt_support(portable_data.career)
            }?;
            // Gil is character-wide. Activate its zero-balance policy in every
            // record so departure from a formerly shopless area cannot undo it.
            changed |= !r.wallet.enabled();
            r.wallet = r.wallet.prepare();
            if r.zone == world_core::support_magic::MHAURA {
                if r.area_identity != shop.population() {
                    return Err("Unknown Mhaura population".into());
                }
                let binding = world_core::area_shop::Binding::new(shop);
                if r.area_shop != binding {
                    if r.area_shop != Default::default() {
                        return Err("Unknown predecessor Mhaura shop".into());
                    }
                    r.area_shop = binding;
                    r.wallet = r.wallet.prepare();
                    changed = true;
                }
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_melee(&self) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            changed |= r.adopt_melee()?;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_companion_magic(&self) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            if !r.real_magic.party_enabled() {
                return Err("Upgrade party magic before companion toolkit".into());
            }
            changed |= r.party_battle.adopt_tiered_magic()?;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_party_magic(
        &self,
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        if before.population() != after.population()
            || before.actor() != after.actor()
            || before.offers().len() != 29
            || after.offers().len() != 31
            || before
                .offers()
                .iter()
                .any(|o| after.offer(o.item) != Some(*o))
            || world_core::campaign_magic::catalog().iter().any(|e| {
                before.offer(e.definition.scroll.item())
                    != Some(world_core::area_shop::Offer {
                        item: e.definition.scroll.item(),
                        buy: e.buy,
                        sell: 0,
                    })
            })
            || world_core::party_magic::catalog().iter().any(|e| {
                after.offer(e.definition.scroll.item())
                    != Some(world_core::area_shop::Offer {
                        item: e.definition.scroll.item(),
                        buy: e.buy,
                        sell: 0,
                    })
            })
        {
            return Err("Unknown party magic supplier revision".into());
        }
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            changed |= {
                let portable_data = r.data_mut();
                portable_data.real_magic.adopt_party(portable_data.career)
            }?;
            changed |= r.party_battle.adopt_shared_spells()?;
            if r.area_identity == after.population() {
                let old = world_core::area_shop::Binding::new(before);
                let new = world_core::area_shop::Binding::new(after);
                if r.area_shop.enabled() && r.area_shop != old && r.area_shop != new {
                    return Err("Unknown saved party supplier".into());
                }
                changed |= r.area_shop != new;
                r.area_shop = new;
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_magic(
        &self,
        shop: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        if shop.offers().len() != world_core::campaign_magic::catalog().len()
            || world_core::campaign_magic::catalog().iter().any(|e| {
                shop.offer(e.definition.scroll.item())
                    != Some(world_core::area_shop::Offer {
                        item: e.definition.scroll.item(),
                        buy: e.buy,
                        sell: 0,
                    })
            })
        {
            return Err("Unknown magic supply revision".into());
        }
        let mut next = self.clone();
        let mut changed = false;
        for r in &mut next.records {
            if !r.inventory.loadout.enabled() {
                return Err("Upgrade the equipment checkpoint before magic".into());
            }
            changed |= {
                let portable_data = r.data_mut();
                portable_data.real_magic.adopt(portable_data.career)
            }?;
            if r.area_identity == shop.population() {
                let binding = world_core::area_shop::Binding::new(shop);
                if r.area_shop.enabled() && r.area_shop != binding {
                    return Err("Unknown saved magic supplier".into());
                }
                changed |= r.area_shop != binding;
                r.area_shop = binding;
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn adopt_equipment(
        &self,
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        self.validate()?;
        let old = world_core::area_shop::Binding::new(before);
        let new = old.extend(before, after)?;
        // The host only authorizes the source-bound Southern supply expansion.
        if before.population() != after.population()
            || after.offers().len() != before.offers().len() + world_core::loadout::catalog()?.len()
            || world_core::loadout::catalog()?.iter().any(|a| {
                after.offer(a.item)
                    != Some(world_core::area_shop::Offer {
                        item: a.item,
                        buy: a.buy,
                        sell: a.sell,
                    })
            })
        {
            return Err("Equipment migration requires exact armor acquisition offers".into());
        }
        let mut next = self.clone();
        let mut changed = false;
        for record in &mut next.records {
            changed |= {
                let portable_data = record.data_mut();
                portable_data
                    .inventory
                    .enable_loadout(portable_data.career, portable_data.journey)
            }?;
            if record.area_identity == before.population() && record.area_shop.enabled() {
                if record.area_shop != old && record.area_shop != new {
                    return Err("Unknown saved supplier revision; original save retained".into());
                }
                changed |= record.area_shop != new;
                record.area_shop = new;
            }
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn expand_inventory(&self) -> Result<Option<Self>, String> {
        self.validate()?;
        let mut next = self.clone();
        let mut changed = false;
        for record in &mut next.records {
            changed |= {
                let portable_data = record.data_mut();
                portable_data
                    .inventory
                    .expand(portable_data.career, portable_data.journey)
            }?;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    /// Produce a complete candidate without mutating the last committed journal.
    fn migrate_encounters(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if self.records.iter().all(|r| r.career.encounters_enabled()) {
            return Ok(None);
        }
        let mut next = self.clone();
        for record in &mut next.records {
            if !world_core::campaign::nation_play(record.career.campaign()) {
                return Err(
                    "Only an existing San d'Oria campaign can adopt its encounter definitions."
                        .into(),
                );
            }
            safe_departure(record).map_err(|e| {
                format!("Save migration needs a safe checkpoint in every visited area: {e}")
            })?;
            let matching: Vec<_> = areas
                .iter()
                .filter(|a| {
                    a.binding().scene == record.zone && a.identity() == record.area_identity
                })
                .collect();
            if matching.len() != 1 {
                return Err("Migration needs exactly one unchanged population definition for every saved area.".into());
            }
            world_core::enemies::builtin()?.validate_area(matching[0])?;
            record
                .career
                .adopt_encounters(world_core::jobs::ChangeContext {
                    at_job_change_location: true,
                    alive: true,
                    ..Default::default()
                })?;
            // Terminal rounds have already credited their rewards. Preserve all
            // population/respawn/objective state; only dismiss the old combat UI.
            record.practice = None;
            record.bard_tempo.depart_player();
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn migrate_timing(
        &self,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if self
            .records
            .iter()
            .all(|r| world_core::campaign_timing::enabled(r.career))
        {
            return Ok(None);
        }
        let mut next = self.clone();
        for record in &mut next.records {
            if !world_core::campaign::nation_play(record.career.campaign())
                || !record.career.encounters_enabled()
            {
                return Err(
                    "Timing adoption requires encounter-enabled San d'Oria campaign saves.".into(),
                );
            }
            safe_departure(record).map_err(|e| {
                format!("Timing migration needs a safe checkpoint in every visited area: {e}")
            })?;
            let matching: Vec<_> = areas
                .iter()
                .filter(|area| {
                    area.binding().scene == record.zone && area.identity() == record.area_identity
                })
                .collect();
            if matching.len() != 1 {
                return Err("Timing migration needs exactly one unchanged area definition for every saved area.".into());
            }
            world_core::enemies::builtin()?.validate_area(matching[0])?;
            if !record
                .career
                .adopt_campaign_timing(world_core::jobs::ChangeContext {
                    at_job_change_location: true,
                    alive: true,
                    ..Default::default()
                })?
            {
                return Err("Saved campaign timing rules cannot be adopted.".into());
            }
            // A terminal round has already credited its rewards. Drop only its
            // closed combat presentation so no stale cadence survives adoption.
            record.practice = None;
            record.bard_tempo.depart_player();
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn migrate_progression(&self) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        if self.records.iter().all(|record| {
            record.career.campaign().is_some_and(|campaign| {
                world_core::campaign::rules(campaign)
                    .is_ok_and(|rules| record.career.rules_identity() == rules.identity())
            })
        }) {
            return Ok(None);
        }
        let mut next = self.clone();
        for record in &mut next.records {
            if !world_core::campaign::nation_play(record.career.campaign()) {
                return Err(
                    "Progression migration requires a San d'Oria campaign in every visited area."
                        .into(),
                );
            }
            safe_departure(record).map_err(|e| {
                format!("Progression migration needs a safe checkpoint in every visited area: {e}")
            })?;
            if !record
                .career
                .adopt_campaign_progression(world_core::jobs::ChangeContext {
                    at_job_change_location: true,
                    alive: true,
                    ..Default::default()
                })?
            {
                return Err(
                    "A saved area did not adopt the installed progression revision.".into(),
                );
            }
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn migrate_population(
        &self,
        change: &crate::population_migration::Change<'_>,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        change.validate()?;
        let Some(record) = self.record(change.before.binding().scene) else {
            return Ok(None);
        };
        if record.area_identity == change.after.identity() {
            change.validate_current(record.clone())?;
            return Ok(None);
        }
        let field = matches!(
            change.expansion,
            Some(crate::population_migration::Expansion::FieldSpawns)
        );
        for visited in &self.records {
            if field {
                safe_field_growth(visited)?;
            } else {
                safe_departure(visited)?;
            }
        }
        let mut next = self.clone();
        let index = next
            .records
            .binary_search_by_key(&record.zone, |s| s.zone)
            .unwrap();
        next.records[index] = change.apply(record.clone()).map_err(|e| {
            // re770: a fight whose other world-bound records cannot be
            // carried says what to do instead of a bare validator message.
            if field && safe_departure(record).is_err() {
                format!("{e}. This save was taken during a fight, rest or cast: finish it in the previous build (launcher: Switch build), save, then play this build again.")
            } else {
                e
            }
        })?;
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    /// Every record saved in a `before` area of `changes` moved to its
    /// `after` area (`crate::source_rebase`), all in memory as one revision;
    /// `None` when no record is of a changed area. A record saved during a
    /// fight, rest or cast refuses the whole journal.
    fn rebase_sources(
        &self,
        changes: &[crate::source_rebase::Change<'_>],
    ) -> Result<Option<Self>, String> {
        let mut next = self.clone();
        let mut changed = false;
        for (index, record) in self.records.iter().enumerate() {
            let Some(change) = changes.iter().find(|c| c.applies_to(record)) else {
                continue;
            };
            self.require_ordinary()?;
            safe_departure(record).map_err(|e| {
                format!("{e}. This save was taken during a fight, rest or cast: finish it in the previous build, save, then switch again.")
            })?;
            next.records[index] = change.apply(record.clone())?;
            changed = true;
        }
        if !changed {
            return Ok(None);
        }
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    fn migrate_landscape(
        &self,
        change: &crate::landscape_migration::Change<'_>,
    ) -> Result<Option<Self>, String> {
        self.require_ordinary()?;
        change.validate()?;
        let old_scene = change.before.binding().scene;
        let new_scene = change.after.binding().scene;
        let Some(record) = self.record(old_scene) else {
            if let Some(current) = self.record(new_scene) {
                change.validate_current(current.clone())?;
            }
            return Ok(None);
        };
        if self.record(new_scene).is_some() {
            return Err("Both landscape revisions contain progress; preserve the journal for explicit conflict recovery.".into());
        }
        for visited in &self.records {
            safe_departure(visited)?;
        }
        let mut next = self.clone();
        let index = next
            .records
            .binary_search_by_key(&old_scene, |s| s.zone)
            .unwrap();
        next.records[index] = change.apply(record.clone())?;
        if next.active == old_scene {
            next.active = new_scene;
        }
        next.records.sort_by_key(|s| s.zone);
        next.next_revision()?;
        next.validate()?;
        Ok(Some(next))
    }
    pub fn checkpoint(&self, snapshot: Snapshot) -> Result<Self, String> {
        if self.history_regressed(&snapshot) || self.objective_history_regressed(&snapshot) {
            return Err("An unused record cannot erase used native history".into());
        }
        if let Some(previous) = self.active_instance() {
            validate_instance_checkpoint(previous, snapshot.clone())?;
            let mut next = self.clone();
            next.active_instance = Some(Box::new(snapshot.clone()));
            next.next_revision()?;
            next.validate()?;
            return Ok(next);
        }
        if snapshot.zone != self.active {
            return Err("Only the active world may save this character.".into());
        }
        let mut next = self.clone();
        next.upsert(snapshot.clone())?;
        next.next_revision()?;
        next.validate()?;
        Ok(next)
    }
    /// Transaction foundation only: the host must authenticate actual admission
    /// and supported placement before publishing this candidate. No PET or
    /// effects are spawned by this domain/persistence primitive.
    pub fn enter_instance(&self, mut outgoing: Snapshot, inside: Snapshot) -> Result<Self, String> {
        outgoing.bard_runtime.depart_player();
        outgoing.bard_tempo.depart_player();
        self.require_ordinary()?;
        self.validate()?;
        safe_departure(&outgoing)?;
        outgoing.retire_ambient()?;
        inside.validate()?;
        let binding = inside
            .puppetmaster_instance
            .binding()
            .ok_or("Instance admission requires a bound population and attempt")?;
        if outgoing.zone != self.active
            || outgoing.zone != binding.return_scene
            || outgoing.area_identity != binding.return_population
            || outgoing.puppetmaster_instance.active()
            || !outgoing.puppetmaster_instance.adopted()
            || outgoing.pets.player().present()
            || outgoing.pets.hostile().present()
            || inside.pets.player().present()
            || inside.pets.hostile().present()
            || inside.puppetmaster_trial_effects.used()
            || inside.practice.is_some()
            || inside.battle_group.active()
            || inside.ambient.has_rounds()
        {
            return Err("Instance admission requires the adopted quiet return anchor and no fabricated PET/effects".into());
        }
        let mut expected = if outgoing.puppetmaster_trial_runtime.adopted() {
            self.project_arrival_mode(outgoing.clone(), inside.clone(), false)?
        } else {
            outgoing.clone()
        };
        if !{
            let portable_data = expected.data_mut();
            portable_data.puppetmaster_trial.admit_attempt(
                binding.attempt,
                &mut portable_data.inventory,
                portable_data.storage,
            )
        }? || !expected.puppetmaster_instance.bind(binding)?
        {
            return Err("Instance admission requires exactly one fresh paid attempt".into());
        }
        expected.career = world_core::puppetmaster_trial_runtime_context::project_career(
            expected.career,
            expected.puppetmaster_trial,
            expected.puppetmaster_instance,
        )?;
        if expected.puppetmaster_trial_runtime.adopted() {
            let caps = expected.resource_caps();
            {
                let portable_data = expected.data_mut();
                world_core::puppetmaster_trial_travel::clamp_solo_resources(
                    &mut portable_data.health,
                    &mut portable_data.magic,
                    caps,
                )
            };
        }
        if character(&inside) != character(&expected) || bard_counters_regressed(&outgoing, &inside)
        {
            return Err(
                "Instance admission changed character identity, resources or unrelated progress"
                    .into(),
            );
        }
        let mut next = self.clone();
        next.upsert(outgoing.clone())?;
        next.active_instance = Some(Box::new(inside.clone()));
        next.next_revision()?;
        next.validate()?;
        Ok(next)
    }
    /// Project earned current state onto its saved ordinary return world. This
    /// does not authenticate the host's checked exit or commit the transition.
    pub fn instance_arrival(&self, inside: Snapshot, world: Snapshot) -> Result<Snapshot, String> {
        let previous = self
            .active_instance()
            .ok_or("No active instance to leave")?;
        validate_instance_checkpoint(previous.clone(), inside.clone())?;
        let binding = inside
            .puppetmaster_instance
            .binding()
            .ok_or("Missing instance binding")?;
        if world.zone != binding.return_scene
            || world.area_identity != binding.return_population
            || world.puppetmaster_instance.active()
            || inside.puppetmaster_trial.progress.running()
        {
            return Err(
                "Instance exit requires a terminal attempt and its exact ordinary return world"
                    .into(),
            );
        }
        let mut outgoing = inside.clone();
        if !outgoing.puppetmaster_trial.leave_attempt()? || !outgoing.puppetmaster_instance.leave()
        {
            return Err("Instance attempt cannot leave twice or before a terminal result".into());
        }
        outgoing.puppetmaster_trial_effects = Default::default();
        outgoing.career = world_core::puppetmaster_trial_runtime_context::project_career(
            outgoing.career,
            outgoing.puppetmaster_trial,
            outgoing.puppetmaster_instance,
        )?;
        // The existing ordinary arrival projection preserves paid HP/MP and
        // global progress. A defeated owner is not silently healed here.
        self.project_arrival(outgoing.clone(), world.clone())
    }
    /// One checked exit transaction clears only the slot and updates its return
    /// anchor. A historical ordinary Horlais record remains separate and exact.
    pub fn leave_instance(&self, inside: Snapshot, incoming: Snapshot) -> Result<Self, String> {
        let expected = self.instance_arrival(inside.clone(), incoming.clone())?;
        if incoming.practice.is_some()
            || incoming.ambient.has_rounds()
            || character(&incoming) != character(&expected)
            || bard_counters_regressed(&inside, &incoming)
        {
            return Err(
                "Instance return changed paid resources or earned character progress".into(),
            );
        }
        let mut next = self.clone();
        next.active_instance = None;
        next.upsert(incoming.clone())?;
        next.active = incoming.zone;
        next.next_revision()?;
        next.validate()?;
        Ok(next)
    }
    /// Construct arrival from current character state and the last world-local visit.
    /// Terrain/actor placement must still be validated by the destination authority.
    pub fn arrive(&self, outgoing: Snapshot, world: Snapshot) -> Result<Snapshot, String> {
        self.require_ordinary()?;
        if outgoing.zone != self.active || world.zone == outgoing.zone {
            return Err("Arrival requires the active source and a different world.".into());
        }
        safe_departure(&outgoing)?;
        self.project_arrival(outgoing.clone(), world.clone())
    }
    pub(crate) fn fresh_instance_arrival(
        &self,
        outgoing: Snapshot,
        world: Snapshot,
    ) -> Result<Snapshot, String> {
        self.require_ordinary()?;
        safe_departure(&outgoing)?;
        if outgoing.zone != self.active
            || world.zone != world_core::puppetmaster_trial_instance::SCENE
            || world.area_identity != world_core::puppetmaster_trial_instance::derived_population()
            || world.area_objective.enabled()
            || world.area_loot.enabled()
            || world.area_shop.enabled()
            || world.pets.player().present()
            || world.pets.hostile().present()
        {
            return Err("Fresh instance projection requires exact empty derived locals and the active ordinary source".into());
        }
        self.project_arrival_mode(outgoing.clone(), world.clone(), false)
    }
    pub(crate) fn instance_return_anchor(&self) -> Result<Snapshot, String> {
        let inside = self.active_instance().ok_or("No instance return anchor")?;
        let binding = inside
            .puppetmaster_instance
            .binding()
            .ok_or("Missing instance return binding")?;
        let anchor = self
            .record(self.active)
            .ok_or("Missing ordinary return record")?;
        if anchor.zone != binding.return_scene || anchor.area_identity != binding.return_population
        {
            return Err("Ordinary return anchor differs from paid instance binding".into());
        }
        Ok(anchor.clone())
    }
    fn project_arrival(&self, outgoing: Snapshot, world: Snapshot) -> Result<Snapshot, String> {
        self.project_arrival_mode(outgoing.clone(), world.clone(), true)
    }
    fn project_arrival_mode(
        &self,
        outgoing: Snapshot,
        mut world: Snapshot,
        visited: bool,
    ) -> Result<Snapshot, String> {
        if world.mixed.used() && !outgoing.mixed.used() {
            return Err("Arrival would discard the destination's used native history".into());
        }
        // Mixed-native projection follows each overflow's legacy store: owner
        // history is world-owned and Control/Bard overflows follow the
        // world-local Group controls and Bard effects of a visited record. All
        // other components travel with the departing character, whose world
        // bindings departure already released. A first visit has no owner
        // history and empty world-local Control.
        {
            let local = self
                .record(world.zone)
                .filter(|_| visited)
                .map(|record| record.mixed.clone());
            let mut mixed = outgoing.mixed.clone();
            match local {
                Some(local) => {
                    mixed.owners = local.owners;
                    mixed.control = local.control;
                    mixed.bard = local.bard;
                    mixed.captured = local.captured;
                }
                None => {
                    // The fresh world's Group controls start empty; Bard
                    // effects travel with the character as in legacy. CRX1
                    // rows belong to native lives of their own world.
                    mixed.owners = Default::default();
                    mixed.control = Default::default();
                    mixed.captured = Default::default();
                }
            }
            world.mixed = mixed;
        }
        if self.history_regressed(&world)
            || self.history_regressed(&outgoing)
            || self.objective_history_regressed(&outgoing)
        {
            return Err("An unused record cannot erase used native history".into());
        }
        world.validate()?;
        if let Some(visited) = self.record(world.zone).filter(|_| visited) {
            if visited.area_identity != world.area_identity
                || (visited.area_shop.enabled() && visited.area_shop != world.area_shop)
                || (visited.area_loot.enabled() && visited.area_loot != world.area_loot)
                || (visited.area_objective.enabled()
                    && visited.area_objective.identity() != world.area_objective.identity())
            {
                return Err("Destination population differs from its saved visit.".into());
            }
            world.position = visited.position;
            world.motion = visited.motion;
            world.heading = visited.heading;
            world.walked = visited.walked;
            world.yaw = visited.yaw;
            world.pitch = visited.pitch;
            world.distance = visited.distance;
            world.rival = visited.rival;
            // Its clock stands at the tick it was left: the waits of its
            // fallen monsters ran on while the character was elsewhere.
            world.area_combat = visited
                .area_combat
                .elsewhere(outgoing.clock.ticks().saturating_sub(visited.clock.ticks()));
            world.area_motion = visited.area_motion;
            // World-local actor lives travel with their population; receipt
            // admission never crosses the travel transaction.
            world.fire_witness = visited.fire_witness.clone();
            world.fire_witness.retire();
            world.ambient = visited.ambient;
            world.steal_claims = visited.steal_claims;
            world.bard_runtime = visited.bard_runtime;
            world.bard_effects = visited.bard_effects;
            world.marauder = visited.marauder;
            world.secret_weapon = visited.secret_weapon;
            world.fountain = visited.fountain;
            world.battle_group = visited.battle_group;
            world.battle_magic = visited.battle_magic;
            if visited.area_shop.enabled() {
                world.area_shop = visited.area_shop;
            }
            if visited.area_loot.enabled() {
                world.area_loot = visited.area_loot;
            }
            if visited.area_objective.enabled() {
                world.area_objective = visited.area_objective;
            }
        }
        // Player incarnation must not revert to an earlier visit after a
        // death or replacement while this world was inactive. A new arrival
        // is a conservative host boundary; unsupported exhaustion only
        // disables presentation admission.
        if world.fire_witness.recreate_player().is_err() {
            world.fire_witness = world.fire_witness.without_admission();
        }
        world.journey = outgoing.journey;
        world.bard_knowledge = outgoing.bard_knowledge;
        world.bard_tempo = outgoing.bard_tempo;
        world.bard_tempo.depart_player();
        let mut player_music = outgoing.bard_runtime;
        player_music.depart_player();
        world.bard_runtime = world.bard_runtime.with_player_from(&player_music);
        world.bard_effects = world
            .bard_effects
            .with_character_from(&outgoing.bard_effects);
        world.clock = outgoing.clock;
        world.inventory = outgoing.inventory;
        world.nation_mission = outgoing.nation_mission;
        world.other_nations = outgoing.other_nations;
        world.windurst_experiment = outgoing.windurst_experiment;
        world.windurst_charge = outgoing.windurst_charge;
        world.warp_book = outgoing.warp_book;
        // re797: WotG progress and the registered maws are the character's.
        world.wotg = outgoing.wotg;
        // re803: Abyssea progress, cruor and stones are the character's.
        world.abyssea = outgoing.abyssea;
        // re816: Seekers of Adoulin progress, Waypoints and bayld too.
        world.soa = outgoing.soa;
        world.titles = outgoing.titles;
        world.claimed = outgoing.claimed;
        // re876: crafting skills and the satchel are the character's.
        world.crafts = outgoing.crafts;
        // re878: the fishing gear and creel are the character's.
        world.fishing = outgoing.fishing;
        // The meal is the character's: it lasts across areas.
        world.meal = outgoing.meal;
        world.conquest = outgoing.conquest;
        world.roe = outgoing.roe;
        world.mog_room = outgoing.mog_room.clone();
        world.side = outgoing.side.clone();
        world.acp = outgoing.acp;
        world.post75_abilities = outgoing.post75_abilities;
        world.job_kit = outgoing.job_kit.clone();
        world.item_uses = outgoing.item_uses.clone();
        world.dynamis = outgoing.dynamis;
        world.amk = outgoing.amk;
        world.asa = outgoing.asa;
        world.rov = outgoing.rov;
        world.assault = outgoing.assault;
        world.nyzul = outgoing.nyzul;
        world.weapon_points = outgoing.weapon_points;
        world.magic_skills = outgoing.magic_skills;
        world.quest_log = outgoing.quest_log;
        // re823: Trust progress and the called alter egos (who leave once the
        // character stands in another area).
        world.trust = outgoing.trust;
        // re775: the Mog Safe is the character's; no visit travels.
        world.mog_house = world_core::mog_house::Record {
            visit: None,
            safe: outgoing.mog_house.safe,
        };
        world.paladin = outgoing.paladin;
        world.paladin.arrive();
        world.paladin_rewards = outgoing.paladin_rewards;
        world.dark_knight = outgoing.dark_knight;
        world.dark_knight.arrive();
        world.dark_magic = outgoing.dark_magic;
        world.dark_magic.leave_area();
        world.dark_knight_rewards = outgoing.dark_knight_rewards;
        world.ranger = outgoing.ranger;
        world.ranger.arrive();
        world.ranger_rewards = outgoing.ranger_rewards;
        world.samurai = outgoing.samurai;
        world.samurai.arrive();
        world.samurai_rewards = outgoing.samurai_rewards;
        world.pets = outgoing.pets;
        world.pets.arrive();
        world.beastmaster = outgoing.beastmaster;
        world.beastmaster.arrive();
        world.beastmaster_rewards = outgoing.beastmaster_rewards;
        world.dragoon = outgoing.dragoon;
        world.dragoon.arrive();
        world.dragoon_rewards = outgoing.dragoon_rewards;
        world.summoner = outgoing.summoner;
        world.summoner.arrive();
        world.summoner_rewards = outgoing.summoner_rewards;
        world.bard_rewards = outgoing.bard_rewards;
        world.ninja_shadows = outgoing.ninja_shadows;
        world.ninja_runtime = outgoing.ninja_runtime;
        world.blue_book = outgoing.blue_book;
        world.corsair_roll = outgoing.corsair_roll;
        world.dancer_state = outgoing.dancer_state;
        world.key_items = outgoing.key_items;
        world.zilart = outgoing.zilart;
        world.battlefields = outgoing.battlefields;
        world.cop = outgoing.cop;
        world.cop_battlefields = outgoing.cop_battlefields;
        world.aht = outgoing.aht;
        world.aht_battlefields = outgoing.aht_battlefields;
        world.scholar_state = outgoing.scholar_state;
        world.summoner_wards = outgoing.summoner_wards;
        world.summoner_wards.arrive();
        world.puppetmaster = outgoing.puppetmaster;
        world.puppetmaster.arrive();
        world.puppetmaster_rewards = outgoing.puppetmaster_rewards;
        world.puppetmaster_effects = outgoing.puppetmaster_effects;
        world.puppetmaster_effects.arrive();
        world.puppetmaster_triggers = outgoing.puppetmaster_triggers;
        world.puppetmaster_triggers.arrive();
        world.puppetmaster_feedback = outgoing.puppetmaster_feedback;
        world.puppetmaster_feedback.arrive();
        world.puppetmaster_circuits = outgoing.puppetmaster_circuits;
        world.puppetmaster_circuits.arrive();
        world.puppetmaster_damage = outgoing.puppetmaster_damage;
        world.puppetmaster_damage.arrive();
        world.puppetmaster_trial = outgoing.puppetmaster_trial;
        world.puppetmaster_witness = outgoing.puppetmaster_witness;
        world.puppetmaster_instance = outgoing.puppetmaster_instance;
        world.puppetmaster_trial_effects = outgoing.puppetmaster_trial_effects;
        world.puppetmaster_trial_runtime = outgoing.puppetmaster_trial_runtime;
        world.puppetmaster_stringing = outgoing.puppetmaster_stringing;
        world.puppetmaster_auxiliary = outgoing.puppetmaster_auxiliary;
        world.puppetmaster_gear_effects = outgoing.puppetmaster_gear_effects;
        world.puppetmaster_gear_effects.arrive();
        world.puppetmaster_toolkit = outgoing.puppetmaster_toolkit;
        world.puppetmaster_toolkit.arrive();
        world.pet_effects = outgoing.pet_effects;
        {
            let portable_data = world.data_mut();
            portable_data.pet_effects.arrive(portable_data.pets)
        };
        world.royal_mission = outgoing.royal_mission;
        world.stars = outgoing.stars;
        world.steal = outgoing.steal;
        world.special = outgoing.special;
        world.item_use = outgoing.item_use;
        world.medicine = outgoing.medicine;
        world.kazham = outgoing.kazham;
        world.rank_seven = outgoing.rank_seven;
        world.afflictions = outgoing.afflictions;
        world.field_magic = outgoing.field_magic;
        world.field_magic.arrive();
        world.lightbringer = outgoing.lightbringer;
        world.lightbringer.retire();
        world.finale = outgoing.finale;
        world.finale.depart(outgoing_area_ordinal(outgoing.zone));
        // A fresh selected instance deliberately ignores the ordinary visit at
        // the same scene. Its population needs fresh local claims even when
        // that ordinary archive exists; ordinary revisits retain their claims.
        if world.steal.enabled() && (!visited || self.record(world.zone).is_none()) {
            world.steal_claims =
                world_core::steal::Claims::for_population(world.area_identity, world.area_combat);
        }
        world.nation_mission.journey_departure(outgoing.zone);
        world.rank_seven.depart_scene(outgoing.zone);
        world.quests = outgoing.quests;
        world.limit_break = outgoing.limit_break;
        world.storage = outgoing.storage;
        world.wallet = outgoing.wallet;
        world.progression = outgoing.progression;
        world.career = outgoing.career;
        world.party_battle = outgoing.party_battle;
        world.party_battle.arrive();
        if world.zone != outgoing.zone {
            world.career.observe_support_zone();
        }
        world.magic = outgoing.magic;
        world.real_magic = outgoing.real_magic;
        world.real_magic.clear_enemy_magic_effects();
        world.tactical = outgoing.tactical;
        world.party_abilities = outgoing.party_abilities;
        world.enmity = Default::default();
        world.weapon_skills = outgoing.weapon_skills;
        world.support_abilities = outgoing.support_abilities;
        world.mnk_toolkit = outgoing.mnk_toolkit;
        // The discovered chains and open windows belong to the travelling
        // character, so a visited record never restores an expired burst window.
        world.skillchains = outgoing.skillchains;
        world.merits = outgoing.merits;
        world.merit_weapon_skills = outgoing.merit_weapon_skills;
        world.merit_weapon_skill_book = outgoing.merit_weapon_skill_book;
        world.artifacts = outgoing.artifacts;
        world.weapon_skill_unlocks = outgoing.weapon_skill_unlocks;
        world.weapon_skill_effects = Default::default();
        world.projectile = outgoing.projectile;
        world.projectile.cancel();
        world.ranged_weapon_skill.clear();
        {
            let portable_data = world.data_mut();
            portable_data
                .tactical
                .abilities
                .reconcile_casts(portable_data.real_magic, portable_data.party_battle)
        };
        world.sword_study = outgoing.sword_study;
        world.staff_study = outgoing.staff_study;
        world.dagger_study = outgoing.dagger_study;
        world.hand_study = outgoing.hand_study;
        world.poison = Default::default();
        let caps = world.resource_caps();
        world.health.hp = world.health.hp.min(caps.hp);
        world.magic.clamp_to_cap(caps.mp);
        world.loot = outgoing.loot;
        world.role = outgoing.role;
        world.health = outgoing.health;
        world.brace = outgoing.brace;
        world.retire_ambient()?;
        world.practice = None;
        {
            let portable_data = world.data_mut();
            world_core::bard_hostile::depart(
                &mut portable_data.bard_effects,
                &mut portable_data.bard_runtime,
            )
        };
        world.validate()?;
        Ok(world.clone())
    }
    /// One transaction retains departure position and publishes destination state.
    /// Character state must be identical; only destination world-local data may differ.
    pub fn travel(&self, mut outgoing: Snapshot, incoming: Snapshot) -> Result<Self, String> {
        outgoing.bard_runtime.depart_player();
        outgoing.bard_tempo.depart_player();
        self.require_ordinary()?;
        if outgoing.zone != self.active || incoming.zone == outgoing.zone {
            return Err("Travel requires the active source and a different destination.".into());
        }
        safe_departure(&outgoing)?;
        outgoing.retire_ambient()?;
        safe_departure(&incoming)?;
        let mut expected_character = outgoing.clone();
        expected_character.paladin.arrive();
        expected_character.dark_knight.arrive();
        expected_character.ranger.arrive();
        expected_character.samurai.arrive();
        expected_character.pets.arrive();
        expected_character.beastmaster.arrive();
        expected_character.dragoon.arrive();
        expected_character.summoner.arrive();
        expected_character.summoner_wards.arrive();
        expected_character.puppetmaster.arrive();
        expected_character.puppetmaster_effects.arrive();
        expected_character.puppetmaster_triggers.arrive();
        expected_character.puppetmaster_feedback.arrive();
        expected_character.puppetmaster_circuits.arrive();
        expected_character.puppetmaster_damage.arrive();
        expected_character.puppetmaster_toolkit.arrive();
        expected_character.puppetmaster_gear_effects.arrive();
        {
            let portable_data = expected_character.data_mut();
            portable_data.pet_effects.arrive(portable_data.pets)
        };
        expected_character.dark_magic.leave_area();
        let caps = expected_character.resource_caps();
        expected_character.health.hp = expected_character.health.hp.min(caps.hp);
        expected_character.magic.clamp_to_cap(caps.mp);
        expected_character.career.observe_support_zone();
        expected_character.party_battle.arrive();
        expected_character.field_magic.arrive();
        {
            let portable_data = expected_character.data_mut();
            portable_data
                .tactical
                .abilities
                .reconcile_casts(portable_data.real_magic, portable_data.party_battle)
        };
        expected_character
            .nation_mission
            .journey_departure(outgoing.zone);
        expected_character.rank_seven.depart_scene(outgoing.zone);
        expected_character
            .finale
            .depart(outgoing_area_ordinal(outgoing.zone));
        if incoming.practice.is_some()
            || incoming.ambient.has_rounds()
            || character(&incoming) != character(&expected_character)
            || bard_counters_regressed(&outgoing, &incoming)
            || self
                .record(incoming.zone)
                .is_some_and(|prior| bard_counters_regressed(prior, &incoming))
        {
            return Err(
                "Travel changed character progress/resources or retained a destination encounter."
                    .into(),
            );
        }
        let mut next = self.clone();
        next.upsert(outgoing.clone())?;
        next.upsert(incoming.clone())?;
        next.active = incoming.zone;
        next.next_revision()?;
        next.validate()?;
        Ok(next)
    }
    /// Used native history is monotonic for a character: once any record
    /// carries it, an incoming record without it would erase it.
    fn history_regressed(&self, incoming: &Snapshot) -> bool {
        let held = |used: fn(&Snapshot) -> bool| {
            self.records
                .iter()
                .chain(self.active_instance.iter().map(Box::as_ref))
                .any(used)
        };
        held(|r| r.mixed.used()) && !incoming.mixed.used()
            || held(|r| r.bard_rewards.used()) && !incoming.bard_rewards.used()
    }
    // WHE1 and WHC1 follow the active character's ONM1/key ownership. Cached worlds
    // may predate adoption; they receive current shared progress on arrival.
    // Only the live outgoing/current checkpoint must already retain history.
    fn objective_history_regressed(&self, incoming: &Snapshot) -> bool {
        !incoming.windurst_experiment.used()
            && self
                .records
                .iter()
                .chain(self.active_instance.iter().map(Box::as_ref))
                .any(|r| r.windurst_experiment.used())
            || self
                .records
                .iter()
                .chain(self.active_instance.iter().map(Box::as_ref))
                .any(|r| !incoming.windurst_charge.retains_history(r.windurst_charge))
    }
    /// Whether any record needs save148 (and so the journal journal130).
    fn promathia_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.promathia_format())
    }
    /// Whether any record needs save149 (and so the journal journal131).
    fn aht_urhgan_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.aht_urhgan_format())
    }
    fn mixed_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.tail_format())
    }
    fn actor_extension_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.actors_extended())
    }
    fn mog_house_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.mog_house.used())
    }
    fn expansion_jobs_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.career.expansion_used())
    }
    fn retail_merits_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.merits.retail.used())
    }
    fn abyssea_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.abyssea.used())
    }
    fn atma_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.abyssea.atma_used())
    }
    fn soa_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.soa.used())
    }
    fn trust_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.trust.used())
    }
    fn wide_area_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.actors_extended2())
    }
    fn expansion_spells_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.expansion_spells_used())
    }
    fn crystal_war_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.wotg.quests().used())
    }
    fn job_points_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.merits.job_points.used())
    }
    fn wings_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.wotg.used())
    }
    fn warp_network_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.warp_book.used())
    }
    fn fire_witness_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.fire_witness.used())
    }
    pub(crate) fn windurst_charge_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.windurst_charge.used())
    }
    fn windurst_experiment_used(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.windurst_experiment.used())
    }
    /// Conditional journal129: length-framed records (save145 for used
    /// mixed-native history, exact save144 otherwise) and the existing PIS1
    /// instance trailer carrying the actual slot length.
    fn encode_mixed(&self) -> Result<Vec<u8>, String> {
        fn frame(record: &Snapshot) -> Result<Vec<u8>, String> {
            if record.tail_format() {
                record.encode_mixed_save()
            } else {
                Ok(record.encode_extended(144))
            }
        }
        let mut bytes = vec![0; HEADER];
        bytes[..8].copy_from_slice(MAGIC);
        let version = if self.wide_area_used() {
            WIDE_AREA_JOURNAL_VERSION
        } else if self.trust_used() {
            TRUST_JOURNAL_VERSION
        } else if self.soa_used() {
            ADOULIN_JOURNAL_VERSION
        } else if self.atma_used() {
            ATMA_JOURNAL_VERSION
        } else if self.abyssea_used() {
            ABYSSEA_JOURNAL_VERSION
        } else if self.expansion_spells_used() {
            EXPANSION_SPELLS_JOURNAL_VERSION
        } else if self.crystal_war_used() {
            CRYSTAL_WAR_JOURNAL_VERSION
        } else if self.job_points_used() {
            JOB_POINTS_JOURNAL_VERSION
        } else if self.wings_used() {
            WINGS_JOURNAL_VERSION
        } else if self.expansion_jobs_used() {
            EXPANSION_JOBS_JOURNAL_VERSION
        } else if self.retail_merits_used() {
            RETAIL_MERITS_JOURNAL_VERSION
        } else if self.mog_house_used() {
            MOG_HOUSE_JOURNAL_VERSION
        } else if self.actor_extension_used() {
            ACTOR_EXTENSION_JOURNAL_VERSION
        } else if self.warp_network_used() {
            WARP_NETWORK_JOURNAL_VERSION
        } else if self.fire_witness_used() {
            FIRE_WITNESS_JOURNAL_VERSION
        } else if self.windurst_charge_used() {
            WINDURST_CHARGE_JOURNAL_VERSION
        } else if self.windurst_experiment_used() {
            WINDURST_EXPERIMENT_JOURNAL_VERSION
        } else if self.aht_urhgan_used() {
            AHT_URHGAN_JOURNAL_VERSION
        } else if self.promathia_used() {
            PROMATHIA_JOURNAL_VERSION
        } else {
            MIXED_JOURNAL_VERSION
        };
        bytes[8..12].copy_from_slice(&version.to_le_bytes());
        bytes[12..16].copy_from_slice(&(self.records.len() as u32).to_le_bytes());
        bytes[16..24].copy_from_slice(&self.profile.to_le_bytes());
        bytes[24..32].copy_from_slice(&self.revision.to_le_bytes());
        bytes[32..40].copy_from_slice(&self.active.to_le_bytes());
        for record in &self.records {
            let record = frame(record)?;
            bytes.extend_from_slice(&(record.len() as u32).to_le_bytes());
            bytes.extend_from_slice(&record);
        }
        let slot = self.active_instance.as_deref().map(frame).transpose()?;
        bytes.extend_from_slice(b"PIS1");
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&(slot.as_ref().map_or(0, Vec::len) as u32).to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        if let Some(slot) = slot {
            bytes.extend_from_slice(&slot);
        }
        let check = fingerprint(&bytes);
        bytes.extend_from_slice(&check.to_le_bytes());
        Ok(bytes)
    }
    fn decode_mixed(bytes: &[u8]) -> Result<Self, String> {
        let (journal, lowered) = crate::save::noting_lowered(|| Self::decode_mixed_records(bytes));
        let journal = journal?;
        if !lowered && journal.canonical_encode()? != bytes {
            return Err("Noncanonical journal129".into());
        }
        Ok(journal)
    }
    fn decode_mixed_records(bytes: &[u8]) -> Result<Self, String> {
        let wide = bytes.len() >= 12 && bytes[8..12] == WIDE_AREA_JOURNAL_VERSION.to_le_bytes();
        let tru = wide || bytes.len() >= 12 && bytes[8..12] == TRUST_JOURNAL_VERSION.to_le_bytes();
        let soa = tru || bytes.len() >= 12 && bytes[8..12] == ADOULIN_JOURNAL_VERSION.to_le_bytes();
        let aya = soa || bytes.len() >= 12 && bytes[8..12] == ATMA_JOURNAL_VERSION.to_le_bytes();
        let ays = aya || bytes.len() >= 12 && bytes[8..12] == ABYSSEA_JOURNAL_VERSION.to_le_bytes();
        let xsp = ays
            || bytes.len() >= 12 && bytes[8..12] == EXPANSION_SPELLS_JOURNAL_VERSION.to_le_bytes();
        let cwq =
            xsp || bytes.len() >= 12 && bytes[8..12] == CRYSTAL_WAR_JOURNAL_VERSION.to_le_bytes();
        let jpt =
            cwq || bytes.len() >= 12 && bytes[8..12] == JOB_POINTS_JOURNAL_VERSION.to_le_bytes();
        let wtg = jpt || bytes.len() >= 12 && bytes[8..12] == WINGS_JOURNAL_VERSION.to_le_bytes();
        let xj2 = wtg
            || bytes.len() >= 12 && bytes[8..12] == EXPANSION_JOBS_JOURNAL_VERSION.to_le_bytes();
        let rmt =
            xj2 || bytes.len() >= 12 && bytes[8..12] == RETAIL_MERITS_JOURNAL_VERSION.to_le_bytes();
        let mog =
            rmt || bytes.len() >= 12 && bytes[8..12] == MOG_HOUSE_JOURNAL_VERSION.to_le_bytes();
        let actors = mog
            || bytes.len() >= 12 && bytes[8..12] == ACTOR_EXTENSION_JOURNAL_VERSION.to_le_bytes();
        let warp = actors
            || bytes.len() >= 12 && bytes[8..12] == WARP_NETWORK_JOURNAL_VERSION.to_le_bytes();
        let fire =
            warp || bytes.len() >= 12 && bytes[8..12] == FIRE_WITNESS_JOURNAL_VERSION.to_le_bytes();
        let charge = fire
            || bytes.len() >= 12 && bytes[8..12] == WINDURST_CHARGE_JOURNAL_VERSION.to_le_bytes();
        let experiment = charge
            || bytes.len() >= 12
                && bytes[8..12] == WINDURST_EXPERIMENT_JOURNAL_VERSION.to_le_bytes();
        let aht = experiment
            || bytes.len() >= 12 && bytes[8..12] == AHT_URHGAN_JOURNAL_VERSION.to_le_bytes();
        let promathia =
            aht || bytes.len() >= 12 && bytes[8..12] == PROMATHIA_JOURNAL_VERSION.to_le_bytes();
        let record = |bytes: &[u8]| -> Result<Snapshot, String> {
            let version =
                (bytes.len() >= 12).then(|| u32::from_le_bytes(bytes[8..12].try_into().unwrap()));
            if !version.is_some_and(|v| {
                [
                    144u32,
                    crate::save::MIXED_SAVE_VERSION,
                    crate::save::BARD_REWARDS_SAVE_VERSION,
                    crate::save::NINJA_SAVE_VERSION,
                ]
                .contains(&v)
                    || promathia && v == crate::save::PROMATHIA_SAVE_VERSION
                    || aht && v == crate::save::AHT_URHGAN_SAVE_VERSION
                    || experiment && v == crate::save::WINDURST_EXPERIMENT_SAVE_VERSION
                    || charge && v == crate::save::WINDURST_CHARGE_SAVE_VERSION
                    || fire && v == crate::save::FIRE_WITNESS_SAVE_VERSION
                    || warp && v == crate::save::WARP_NETWORK_SAVE_VERSION
                    || actors && v == crate::save::ACTOR_EXTENSION_SAVE_VERSION
                    || mog && v == crate::save::MOG_HOUSE_SAVE_VERSION
                    || rmt && v == crate::save::RETAIL_MERITS_SAVE_VERSION
                    || xj2 && v == crate::save::EXPANSION_JOBS_SAVE_VERSION
                    || wtg && v == crate::save::WINGS_SAVE_VERSION
                    || jpt && v == crate::save::JOB_POINTS_SAVE_VERSION
                    || cwq && v == crate::save::CRYSTAL_WAR_SAVE_VERSION
                    || xsp && v == crate::save::EXPANSION_SPELLS_SAVE_VERSION
                    || ays && v == crate::save::ABYSSEA_SAVE_VERSION
                    || aya && v == crate::save::ATMA_SAVE_VERSION
                    || soa && v == crate::save::ADOULIN_SAVE_VERSION
                    || tru && v == crate::save::TRUST_SAVE_VERSION
                    || wide && v == crate::save::WIDE_AREA_SAVE_VERSION
            }) {
                return Err("Journal129 requires save144 or save145 records".into());
            }
            Snapshot::decode(bytes)
        };
        if bytes.len() < HEADER + INSTANCE_TRAILER + 8
            || bytes.len() > MIXED_MAX_BYTES
            || &bytes[..8] != MAGIC
            || (bytes[8..12] != MIXED_JOURNAL_VERSION.to_le_bytes() && !promathia)
            || bytes[40..48] != [0; 8]
        {
            return Err("Invalid or incompatible character journal.".into());
        }
        let end = bytes.len() - 8;
        if fingerprint(&bytes[..end]) != u64::from_le_bytes(bytes[end..].try_into().unwrap()) {
            return Err("Character journal checksum mismatch.".into());
        }
        let n = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        if !(1..=MAX_WORLDS).contains(&n) {
            return Err("Invalid character journal world count/size.".into());
        }
        let mut at = HEADER;
        let mut take = |len: usize| -> Result<&[u8], String> {
            let out = bytes
                .get(at..at + len)
                .filter(|_| at + len <= end)
                .ok_or("Truncated journal129 frame")?;
            at += len;
            Ok(out)
        };
        let mut records = Vec::with_capacity(n);
        for _ in 0..n {
            let len = u32::from_le_bytes(take(4)?.try_into().unwrap()) as usize;
            if len > crate::save::MIXED_SAVE_MAX {
                return Err("Journal129 record exceeds its bound".into());
            }
            records.push(record(take(len)?)?);
        }
        let trailer = take(INSTANCE_TRAILER)?;
        let slot_len = u32::from_le_bytes(trailer[8..12].try_into().unwrap()) as usize;
        if &trailer[..4] != b"PIS1"
            || trailer[4..8] != 1u32.to_le_bytes()
            || trailer[12..16] != [0; 4]
            || slot_len > crate::save::MIXED_SAVE_MAX
        {
            return Err("Invalid instance journal trailer".into());
        }
        let active_instance = if slot_len == 0 {
            None
        } else {
            Some(Box::new(record(take(slot_len)?)?))
        };
        if at != end {
            return Err("Invalid character journal world count/size.".into());
        }
        let journal = Self {
            profile: u64::from_le_bytes(bytes[16..24].try_into().unwrap()),
            revision: u64::from_le_bytes(bytes[24..32].try_into().unwrap()),
            active: u64::from_le_bytes(bytes[32..40].try_into().unwrap()),
            records,
            active_instance,
            active_presentation: None,
        };
        if !journal.mixed_used() {
            return Err("Journal129 carries no used mixed-native history".into());
        }
        journal.validate()?;
        Ok(journal)
    }
    /// re831: whether a record carries call recasts in memory (decoded
    /// from re830's layout or a sidecar, or taken live).
    pub(crate) fn trust_recasts(&self) -> bool {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|r| r.trust.recast_count() > 0)
    }
    /// The bytes a decoded journal must equal: re830's layout when its
    /// records carry recasts (only re830 wrote them into the journal).
    /// TP records keep the rules identity they were read with.
    fn canonical_encode(&self) -> Result<Vec<u8>, String> {
        world_core::tactical::as_read(|| {
            if self.trust_recasts() {
                crate::save::re830_layout(|| self.encode())
            } else {
                self.encode()
            }
        })
    }
    /// re831 tests: the bytes re830 would have written for this journal.
    #[cfg(test)]
    pub(crate) fn encode_re830(&self) -> Result<Vec<u8>, String> {
        crate::save::re830_layout(|| self.encode())
    }
    /// The records in file order (the sidecar's indices).
    pub(crate) fn snapshots(&self) -> impl Iterator<Item = &Snapshot> {
        self.records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
    }
    pub(crate) fn snapshots_mut(&mut self) -> impl Iterator<Item = &mut Snapshot> {
        self.records
            .iter_mut()
            .chain(self.active_instance.iter_mut().map(Box::as_mut))
    }
    #[cfg(test)]
    pub(crate) fn encode_for_test(&self) -> Result<Vec<u8>, String> {
        self.encode()
    }
    fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        // Every format below writes its records without `Snapshot::encode`,
        // so the HP and MP a record cannot hold on its own (the kept gear and
        // the meal lie beside the file) come down here.
        if !UNCLAMPED.with(std::cell::Cell::get) {
            let mut within = None;
            for (index, record) in self.snapshots().enumerate() {
                if let Some(record) = record.within_record_caps() {
                    within.get_or_insert_with(Vec::new).push((index, record));
                }
            }
            if let Some(within) = within {
                let mut journal = self.clone();
                let mut within = within.into_iter().peekable();
                for (index, record) in journal.snapshots_mut().enumerate() {
                    if let Some((_, lower)) = within.next_if(|(i, _)| *i == index) {
                        *record = lower;
                    }
                }
                return journal.encode();
            }
        }
        if let Some(capsule) = &self.active_presentation {
            let mut predecessor = self.clone();
            predecessor.active_presentation = None;
            return Ok(crate::presentation::wrap(
                MAGIC,
                crate::presentation::JOURNAL_VERSION,
                &predecessor.encode()?,
                &capsule.encode(),
            ));
        }
        if self.mixed_used() {
            return self.encode_mixed();
        }
        let mut bytes = vec![0; HEADER];
        bytes[..8].copy_from_slice(MAGIC);
        let version = if self
            .records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|record| record.ambient_format())
        {
            128u32
        } else if self
            .records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|r| r.bard_tempo_format())
        {
            127u32
        } else if self
            .records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|r| r.bard_format())
        {
            126u32
        } else if self
            .records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|r| world_core::native_recipient_packets::uses_extended_receipts(r.pets))
        {
            125u32
        } else if self
            .records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|r| r.puppetmaster_gear_effects_format())
        {
            124u32
        } else if self
            .records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|r| r.puppetmaster_auxiliary_format())
        {
            123u32
        } else if self
            .records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|r| r.puppetmaster_stringing_format())
        {
            122u32
        } else if self
            .records
            .iter()
            .chain(self.active_instance.iter().map(Box::as_ref))
            .any(|r| r.puppetmaster_trial_runtime_format())
        {
            121u32
        } else if self.active_instance.is_some()
            || self
                .records
                .iter()
                .any(|r| r.puppetmaster_instance.used() || r.puppetmaster_trial_effects.used())
        {
            120u32
        } else if self.records.iter().any(|r| r.puppetmaster_trial_format()) {
            119u32
        } else if self.records.iter().any(|r| r.puppetmaster_toolkit_format()) {
            118u32
        } else if self.records.iter().any(|r| r.puppetmaster_damage_format()) {
            117u32
        } else if self
            .records
            .iter()
            .any(|r| r.puppetmaster_circuits_format())
        {
            116u32
        } else if self
            .records
            .iter()
            .any(|r| r.puppetmaster_feedback_format())
        {
            115u32
        } else if self
            .records
            .iter()
            .any(|r| r.puppetmaster_triggers_format())
        {
            114u32
        } else if self.records.iter().any(|r| r.puppetmaster_effects_format()) {
            113u32
        } else if self.records.iter().any(|r| r.puppetmaster_format()) {
            112u32
        } else if self.records.iter().any(|r| r.summoner_format()) {
            111u32
        } else if self.records.iter().any(|r| r.dragoon_format()) {
            110u32
        } else if self.records.iter().any(|r| r.beastmaster_format()) {
            109u32
        } else if self.records.iter().any(|r| r.pet_format()) {
            108u32
        } else if self.records.iter().any(|r| r.wave_d_sam_format()) {
            107u32
        } else if self.records.iter().any(|r| r.wave_d_rng_format()) {
            106u32
        } else if self.records.iter().any(|r| r.wave_d_drk_format()) {
            105u32
        } else if self.records.iter().any(|r| r.wave_b_format()) {
            104u32
        } else if self.records.iter().any(|r| r.wave_a_format()) {
            103u32
        } else if self.records.iter().any(|r| r.other_nations.used()) {
            102u32
        } else if self.records.iter().any(|r| r.career.roster_xp_used()) {
            101u32
        } else if self
            .records
            .iter()
            .any(|r| r.party_battle.status_cleanse_used())
        {
            100u32
        } else if self
            .records
            .iter()
            .any(|r| r.party_battle.ai_recasts_used())
        {
            99u32
        } else if self.records.iter().any(|r| r.group1_merits.used()) {
            98u32
        } else if self.records.iter().any(|r| {
            r.general_merits.agility()
                + r.general_merits.intelligence()
                + r.general_merits.mind()
                + r.general_merits.charisma()
                > 0
        }) {
            97u32
        } else if self
            .records
            .iter()
            .any(|r| r.general_merits.dexterity() > 0)
        {
            96u32
        } else if self
            .records
            .iter()
            .any(|r| r.party_battle.curse_cursna_used())
        {
            95u32
        } else if self.records.iter().any(|r| r.general_merits.vitality() > 0) {
            94u32
        } else if self
            .records
            .iter()
            .any(|r| r.party_battle.status_recovery_enabled())
        {
            93u32
        } else if self.records.iter().any(|r| r.general_merits.used()) {
            92u32
        } else if self.records.iter().any(|r| r.jab8_format()) {
            90u32
        } else if self.records.iter().any(|r| r.jab7_format()) {
            89u32
        } else if self.records.iter().any(|r| r.thf.enabled()) {
            88u32
        } else if self
            .records
            .iter()
            .any(|r| r.party_battle.traits_extra.enabled())
        {
            87u32
        } else if self.records.iter().any(|r| r.party_battle.traits.enabled()) {
            86u32
        } else if self
            .records
            .iter()
            .any(|r| r.tactical.abilities.momentum_adopted())
        {
            85u32
        } else if self
            .records
            .iter()
            .any(|r| r.party_abilities.enabled() || !r.enmity.is_empty())
        {
            84u32
        } else if self
            .records
            .iter()
            .any(|r| r.weapon_skills.enabled() || !r.weapon_skill_effects.is_empty())
        {
            83u32
        } else if self
            .records
            .iter()
            .any(|r| r.party_battle.race_attributes.enabled())
        {
            82u32
        } else if self
            .records
            .iter()
            .any(|r| r.tactical.skills.ranged_enabled())
        {
            81u32
        } else if self
            .records
            .iter()
            .any(|r| r.tactical.skills.defense_enabled())
        {
            80u32
        } else if self
            .records
            .iter()
            .any(|r| r.tactical.skills.extension_enabled())
        {
            79u32
        } else if self
            .records
            .iter()
            .any(|r| r.party_battle.physical.enabled())
        {
            78u32
        } else if self
            .records
            .iter()
            .any(|r| r.party_battle.attributes.enabled())
        {
            77u32
        } else if self
            .records
            .iter()
            .any(|r| r.party_battle.enhancing.enabled())
        {
            76u32
        } else if self
            .records
            .iter()
            .any(|r| r.party_battle.absorption.enabled())
        {
            75u32
        } else if self.records.iter().any(|r| r.medicine.extra_enabled()) {
            74u32
        } else if self.records.iter().any(|r| r.field_magic.enabled()) {
            73u32
        } else if self.records.iter().any(|r| r.afflictions.extra_enabled()) {
            72u32
        } else if self
            .records
            .iter()
            .any(|r| r.tactical.abilities.healing_enabled())
        {
            71u32
        } else if self
            .records
            .iter()
            .any(|r| r.tactical.abilities.requires_extension_record())
        {
            70u32
        } else if self
            .records
            .iter()
            .any(|r| r.battle_group.requires_extended_record())
        {
            69u32
        } else if self.records.iter().any(|r| r.lightbringer.enabled()) {
            68u32
        } else if self.records.iter().any(|r| r.kazham.enabled()) {
            66u32
        } else if self.records.iter().any(|r| r.medicine.enabled()) {
            65u32
        } else if self
            .records
            .iter()
            .any(|r| r.real_magic.additional_enabled())
        {
            64u32
        } else if self.records.iter().any(|r| r.finale.enabled()) {
            63u32
        } else if self.records.iter().any(|r| r.afflictions.enabled()) {
            62u32
        } else if self.records.iter().any(|r| r.secret_weapon.enabled()) {
            61u32
        } else if self.records.iter().any(|r| r.rank_seven.enabled()) {
            60u32
        } else if self.records.iter().any(|r| r.item_use.enabled()) {
            59u32
        } else if self.records.iter().any(|r| r.maat.enabled()) {
            58u32
        } else if self.records.iter().any(|r| r.special.enabled()) {
            57u32
        } else if self.records.iter().any(|r| r.steal.enabled()) {
            56u32
        } else if self.records.iter().any(|r| r.stars.enabled()) {
            55u32
        } else if self.records.iter().any(|r| r.royal_mission.enabled()) {
            54u32
        } else if self.records.iter().any(|r| r.real_magic.control_enabled()) {
            53u32
        } else if self.records.iter().any(|r| r.tactical.abilities.enabled()) {
            52u32
        } else if self.records.iter().any(|r| r.real_magic.support_enabled()) {
            51u32
        } else if self.records.iter().any(|r| r.tactical.skills.enabled()) {
            50u32
        } else if self.records.iter().any(|r| r.party_battle.tiered_magic()) {
            49u32
        } else if self.records.iter().any(|r| r.real_magic.party_enabled()) {
            48u32
        } else if self.records.iter().any(|r| r.real_magic.expanded()) {
            47u32
        } else if self.records.iter().any(|r| r.inventory.loadout.enabled()) {
            46u32
        } else if self.records.iter().any(|r| r.inventory.expanded()) {
            45u32
        } else if self.records.iter().any(|r| r.limit_break_format()) {
            44u32
        } else if self.records.iter().any(|r| r.shadow_format()) {
            43u32
        } else if self.records.iter().any(|r| r.enemy_magic_format()) {
            42u32
        } else if self.records.iter().any(|r| r.reinforcement_format()) {
            41u32
        } else if self.records.iter().any(|r| r.feiyin_format()) {
            40u32
        } else if self.records.iter().any(|r| r.magicite_format()) {
            39u32
        } else if self.records.iter().any(|r| r.appointment_format()) {
            38u32
        } else if self.records.iter().any(|r| r.midgame_format()) {
            37u32
        } else if self.records.iter().any(|r| r.crystal_format()) {
            36u32
        } else if self.records.iter().any(|r| r.journey_format()) {
            35u32
        } else if self.records.iter().any(|r| r.party_battle.used()) {
            34u32
        } else if self.records.iter().any(|r| r.extended_mission_format()) {
            33u32
        } else if self.records.iter().any(|r| {
            r.career.support().used() || world_core::support_job::has_item(r.inventory, r.storage)
        }) {
            32u32
        } else if self.records.iter().any(|r| r.battle_group.used()) {
            31u32
        } else if self.records.iter().any(|r| !r.quests.is_empty()) {
            30u32
        } else if self.records.iter().any(|r| {
            !r.nation_mission.is_empty()
                || r.inventory.count(world_core::inventory::Item::OrcishAxe) > 0
                || r.storage.count(world_core::inventory::Item::OrcishAxe) > 0
                || r.inventory
                    .count(world_core::inventory::Item::OrcishMailScales)
                    > 0
                || r.storage
                    .count(world_core::inventory::Item::OrcishMailScales)
                    > 0
        }) {
            29u32
        } else if self.records.iter().any(|r| !r.career.party().is_empty()) {
            28u32
        } else if self.records.iter().any(|r| r.storage.enabled()) {
            26u32
        } else if self.records.iter().any(|r| r.loot.rabbit_enabled()) {
            25u32
        } else if self.records.iter().any(|r| r.career.encounters_enabled()) {
            24u32
        } else if self
            .records
            .iter()
            .any(|r| r.wallet.enabled() || r.area_shop.enabled())
        {
            23u32
        } else if self
            .records
            .iter()
            .any(|r| r.area_loot.enabled() || r.loot.materials_enabled())
        {
            22u32
        } else if self.records.iter().any(|r| r.area_motion.enabled()) {
            21u32
        } else if self
            .records
            .iter()
            .any(|r| r.area_objective.equipment_enabled())
        {
            20u32
        } else if self.records.iter().any(|r| r.area_objective.enabled()) {
            19u32
        } else if self.records.iter().any(|r| r.area_combat.enabled()) {
            18u32
        } else if self.records.iter().any(|r| r.area_identity != 0) {
            17u32
        } else if self.records.iter().any(|r| r.hand_study.enabled()) {
            16u32
        } else if self.records.iter().any(|r| r.career.hand_to_hand_enabled()) {
            15u32
        } else if self.records.iter().any(|r| r.dagger_study.enabled()) {
            14u32
        } else if self.records.iter().any(|r| r.staff_study.enabled()) {
            13u32
        } else if self.records.iter().any(|r| r.motion.extended()) {
            12u32
        } else if self.records.iter().any(|r| r.loot.enabled()) {
            11u32
        } else if self
            .records
            .iter()
            .any(|r| r.career.weapon_timing_enabled())
        {
            10u32
        } else if self.records.iter().any(|r| r.sword_study.enabled()) {
            9u32
        } else if self.records.iter().any(|r| r.tactical.enabled()) {
            8u32
        } else if self.records.iter().any(|r| r.career.upgrades_enabled()) {
            7u32
        } else if self.records.iter().any(|r| r.career.equipment_enabled()) {
            6u32
        } else if self.records.iter().any(|r| r.career.real_spells_enabled()) {
            5u32
        } else if self.records.iter().any(|r| r.career.manafont_enabled()) {
            4u32
        } else if self
            .records
            .iter()
            .any(|record| record.health.rest_mode == world_core::health::RestMode::HpMp)
        {
            3u32
        } else if self.records.iter().any(|record| {
            record.career.main().is_some() || record.inventory.requires_career_format()
        }) {
            2u32
        } else {
            1
        };
        bytes[8..12].copy_from_slice(&version.to_le_bytes());
        bytes[12..16].copy_from_slice(&(self.records.len() as u32).to_le_bytes());
        bytes[16..24].copy_from_slice(&self.profile.to_le_bytes());
        bytes[24..32].copy_from_slice(&self.revision.to_le_bytes());
        bytes[32..40].copy_from_slice(&self.active.to_le_bytes());
        for record in &self.records {
            bytes.extend_from_slice(&if version >= 2 {
                record.encode_extended(if version == 128 {
                    144
                } else if version == 127 {
                    143
                } else if version == 126 {
                    142
                } else if version == 125 {
                    141
                } else if version == 124 {
                    140
                } else if version == 123 {
                    139
                } else if version == 122 {
                    138
                } else if version == 121 {
                    137
                } else if version == 120 {
                    136
                } else if version == 119 {
                    135
                } else if version == 118 {
                    134
                } else if version == 117 {
                    133
                } else if version == 116 {
                    132
                } else if version == 115 {
                    131
                } else if version == 114 {
                    130
                } else if version == 113 {
                    129
                } else if version == 112 {
                    128
                } else if version == 111 {
                    127
                } else if version == 110 {
                    126
                } else if version == 109 {
                    125
                } else if version == 108 {
                    124
                } else if version == 107 {
                    123
                } else if version == 106 {
                    122
                } else if version == 105 {
                    121
                } else if version == 104 {
                    120
                } else if version == 103 {
                    119
                } else if version == 102 {
                    118
                } else if version == 101 {
                    117
                } else if version == 100 {
                    116
                } else if version == 99 {
                    115
                } else if version == 98 {
                    114
                } else if version == 97 {
                    113
                } else if version == 96 {
                    112
                } else if version == 95 {
                    111
                } else if version == 94 {
                    110
                } else if version == 93 {
                    109
                } else if version == 92 {
                    108
                } else if version == 90 {
                    104
                } else if version == 89 {
                    103
                } else if version == 88 {
                    102
                } else if version == 87 {
                    101
                } else if version == 86 {
                    100
                } else if version == 85 {
                    99
                } else if version == 84 {
                    98
                } else if version == 83 {
                    97
                } else if version == 82 {
                    96
                } else if version == 81 {
                    95
                } else if version == 80 {
                    94
                } else if version == 79 {
                    93
                } else if version == 78 {
                    92
                } else if version == 77 {
                    91
                } else if version == 76 {
                    90
                } else if version == 75 {
                    89
                } else if version == 74 {
                    88
                } else if version == 73 {
                    87
                } else if version == 72 {
                    86
                } else if version == 71 {
                    85
                } else if version == 70 {
                    84
                } else if version == 69 {
                    83
                } else if version == 68 {
                    82
                } else if version == 67 {
                    81
                } else if version == 66 {
                    80
                } else if version == 65 {
                    79
                } else if version == 64 {
                    78
                } else if version == 63 {
                    77
                } else if version == 62 {
                    76
                } else if version == 61 {
                    75
                } else if version == 60 {
                    74
                } else if version == 59 {
                    73
                } else if version == 58 {
                    72
                } else if version == 57 {
                    71
                } else if version == 56 {
                    70
                } else if version == 55 {
                    69
                } else if version == 54 {
                    68
                } else if version == 53 {
                    67
                } else if version == 52 {
                    66
                } else if version == 51 {
                    65
                } else if version == 50 {
                    64
                } else if version == 49 {
                    63
                } else if version == 48 {
                    62
                } else if version == 47 {
                    61
                } else if version == 46 {
                    60
                } else if version == 45 {
                    59
                } else if version == 44 {
                    58
                } else if version == 43 {
                    57
                } else if version == 42 {
                    56
                } else if version == 41 {
                    55
                } else if version == 40 {
                    54
                } else if version == 39 {
                    53
                } else if version == 38 {
                    52
                } else if version == 37 {
                    51
                } else if version == 36 {
                    50
                } else if version == 35 {
                    49
                } else if version == 34 {
                    48
                } else if version == 33 {
                    47
                } else if version == 32 {
                    46
                } else if version == 31 {
                    45
                } else if version == 30 {
                    44
                } else if version == 29 {
                    43
                } else if version == 28 {
                    42
                } else if version == 27 {
                    40
                } else if version == 26 {
                    39
                } else if version == 25 {
                    38
                } else if version == 24 {
                    37
                } else if version == 23 {
                    36
                } else if version == 22 {
                    35
                } else if version == 21 {
                    34
                } else if version == 20 {
                    33
                } else if version == 19 {
                    32
                } else if version == 18 {
                    31
                } else if version == 17 {
                    30
                } else if version == 16 {
                    29
                } else if version == 15 {
                    28
                } else if version == 14 {
                    27
                } else if version == 13 {
                    26
                } else if version == 12 {
                    25
                } else if version == 11 {
                    24
                } else if version == 10 {
                    23
                } else if version == 9 {
                    22
                } else if version == 8 {
                    21
                } else if version == 7 {
                    20
                } else if version == 6 {
                    19
                } else if version == 5 {
                    18
                } else if version == 4 {
                    17
                } else if version == 3 {
                    16
                } else {
                    15
                })
            } else {
                record.encode()
            });
        }
        if version >= 120 {
            bytes.extend_from_slice(b"PIS1");
            bytes.extend_from_slice(&1u32.to_le_bytes());
            bytes.extend_from_slice(
                &self
                    .active_instance
                    .as_ref()
                    .map_or(0, |_| {
                        if version >= 128 {
                            AMBIENT_SIZE as u32
                        } else if version >= 127 {
                            BARD_TEMPO_SIZE as u32
                        } else if version >= 126 {
                            BARD_SIZE as u32
                        } else if version >= 124 {
                            PUPPETMASTER_GEAR_EFFECTS_SIZE as u32
                        } else if version == 123 {
                            PUPPETMASTER_AUXILIARY_SIZE as u32
                        } else if version == 122 {
                            PUPPETMASTER_STRINGING_SIZE as u32
                        } else if version == 121 {
                            PUPPETMASTER_TRIAL_RUNTIME_SIZE as u32
                        } else {
                            PUPPETMASTER_INSTANCE_SIZE as u32
                        }
                    })
                    .to_le_bytes(),
            );
            bytes.extend_from_slice(&0u32.to_le_bytes());
            if let Some(slot) = self.active_instance.as_deref() {
                bytes.extend_from_slice(&slot.encode_extended(if version == 128 {
                    144
                } else if version == 127 {
                    143
                } else if version == 126 {
                    142
                } else if version == 125 {
                    141
                } else if version == 124 {
                    140
                } else if version == 123 {
                    139
                } else if version == 122 {
                    138
                } else if version == 121 {
                    137
                } else {
                    136
                }));
            }
        }
        let check = fingerprint(&bytes);
        bytes.extend_from_slice(&check.to_le_bytes());
        Ok(bytes)
    }
    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() >= 12 && bytes[8..12] == crate::presentation::JOURNAL_VERSION.to_le_bytes() {
            let (inner, encoded) = crate::presentation::unwrap(
                bytes,
                MAGIC,
                crate::presentation::JOURNAL_VERSION,
                MIXED_MAX_BYTES,
            )?;
            if inner.len() >= 12
                && inner[8..12] == crate::presentation::JOURNAL_VERSION.to_le_bytes()
            {
                return Err("Nested presentation journal wrapper".into());
            }
            let (journal, lowered) = crate::save::noting_lowered(|| Self::decode(inner));
            let mut journal = journal?;
            journal.active_presentation = Some(crate::presentation::Capsule::decode(encoded)?);
            journal.validate()?;
            if !lowered && journal.canonical_encode()? != bytes {
                return Err("Noncanonical presentation journal wrapper".into());
            }
            return Ok(journal);
        }
        if bytes.len() >= 12
            && (bytes[8..12] == MIXED_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == PROMATHIA_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == AHT_URHGAN_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == WINDURST_EXPERIMENT_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == WINDURST_CHARGE_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == FIRE_WITNESS_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == WARP_NETWORK_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == ACTOR_EXTENSION_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == MOG_HOUSE_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == RETAIL_MERITS_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == EXPANSION_JOBS_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == WINGS_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == JOB_POINTS_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == CRYSTAL_WAR_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == EXPANSION_SPELLS_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == ABYSSEA_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == ATMA_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == ADOULIN_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == TRUST_JOURNAL_VERSION.to_le_bytes()
                || bytes[8..12] == WIDE_AREA_JOURNAL_VERSION.to_le_bytes())
        {
            return Self::decode_mixed(bytes);
        }
        if bytes.len() < HEADER + SIZE + 8
            || bytes.len() > MAX_BYTES
            || &bytes[..8] != MAGIC
            || ![
                1u32.to_le_bytes(),
                2u32.to_le_bytes(),
                3u32.to_le_bytes(),
                4u32.to_le_bytes(),
                5u32.to_le_bytes(),
                6u32.to_le_bytes(),
                7u32.to_le_bytes(),
                8u32.to_le_bytes(),
                9u32.to_le_bytes(),
                10u32.to_le_bytes(),
                11u32.to_le_bytes(),
                12u32.to_le_bytes(),
                13u32.to_le_bytes(),
                14u32.to_le_bytes(),
                15u32.to_le_bytes(),
                16u32.to_le_bytes(),
                17u32.to_le_bytes(),
                18u32.to_le_bytes(),
                19u32.to_le_bytes(),
                20u32.to_le_bytes(),
                21u32.to_le_bytes(),
                22u32.to_le_bytes(),
                23u32.to_le_bytes(),
                24u32.to_le_bytes(),
                25u32.to_le_bytes(),
                26u32.to_le_bytes(),
                27u32.to_le_bytes(),
                28u32.to_le_bytes(),
                29u32.to_le_bytes(),
                30u32.to_le_bytes(),
                31u32.to_le_bytes(),
                32u32.to_le_bytes(),
                33u32.to_le_bytes(),
                34u32.to_le_bytes(),
                35u32.to_le_bytes(),
                36u32.to_le_bytes(),
                37u32.to_le_bytes(),
                38u32.to_le_bytes(),
                39u32.to_le_bytes(),
                40u32.to_le_bytes(),
                41u32.to_le_bytes(),
                42u32.to_le_bytes(),
                43u32.to_le_bytes(),
                44u32.to_le_bytes(),
                45u32.to_le_bytes(),
                46u32.to_le_bytes(),
                47u32.to_le_bytes(),
                48u32.to_le_bytes(),
                49u32.to_le_bytes(),
                50u32.to_le_bytes(),
                51u32.to_le_bytes(),
                52u32.to_le_bytes(),
                53u32.to_le_bytes(),
                54u32.to_le_bytes(),
                55u32.to_le_bytes(),
                56u32.to_le_bytes(),
                57u32.to_le_bytes(),
                58u32.to_le_bytes(),
                59u32.to_le_bytes(),
                60u32.to_le_bytes(),
                61u32.to_le_bytes(),
                62u32.to_le_bytes(),
                63u32.to_le_bytes(),
                64u32.to_le_bytes(),
                65u32.to_le_bytes(),
                66u32.to_le_bytes(),
                67u32.to_le_bytes(),
                68u32.to_le_bytes(),
                69u32.to_le_bytes(),
                70u32.to_le_bytes(),
                71u32.to_le_bytes(),
                72u32.to_le_bytes(),
                73u32.to_le_bytes(),
                74u32.to_le_bytes(),
                75u32.to_le_bytes(),
                76u32.to_le_bytes(),
                77u32.to_le_bytes(),
                78u32.to_le_bytes(),
                79u32.to_le_bytes(),
                80u32.to_le_bytes(),
                81u32.to_le_bytes(),
                82u32.to_le_bytes(),
                83u32.to_le_bytes(),
                84u32.to_le_bytes(),
                85u32.to_le_bytes(),
                86u32.to_le_bytes(),
                87u32.to_le_bytes(),
                88u32.to_le_bytes(),
                89u32.to_le_bytes(),
                90u32.to_le_bytes(),
                92u32.to_le_bytes(),
                93u32.to_le_bytes(),
                94u32.to_le_bytes(),
                95u32.to_le_bytes(),
                96u32.to_le_bytes(),
                97u32.to_le_bytes(),
                98u32.to_le_bytes(),
                99u32.to_le_bytes(),
                100u32.to_le_bytes(),
                101u32.to_le_bytes(),
                102u32.to_le_bytes(),
                103u32.to_le_bytes(),
                104u32.to_le_bytes(),
                105u32.to_le_bytes(),
                106u32.to_le_bytes(),
                107u32.to_le_bytes(),
                108u32.to_le_bytes(),
                109u32.to_le_bytes(),
                110u32.to_le_bytes(),
                111u32.to_le_bytes(),
                112u32.to_le_bytes(),
                113u32.to_le_bytes(),
                114u32.to_le_bytes(),
                115u32.to_le_bytes(),
                116u32.to_le_bytes(),
                117u32.to_le_bytes(),
                118u32.to_le_bytes(),
                119u32.to_le_bytes(),
                120u32.to_le_bytes(),
                121u32.to_le_bytes(),
                122u32.to_le_bytes(),
                123u32.to_le_bytes(),
                124u32.to_le_bytes(),
                125u32.to_le_bytes(),
                126u32.to_le_bytes(),
                127u32.to_le_bytes(),
                128u32.to_le_bytes(),
            ]
            .contains(&bytes[8..12].try_into().unwrap())
            || bytes[40..48] != [0; 8]
        {
            return Err("Invalid or incompatible character journal.".into());
        }
        let version = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        let record_size = match version {
            1 => SIZE,
            2 | 3 => CAREER_SIZE,
            4 => MANAFONT_SIZE,
            9 | 10 => STUDY_SIZE,
            11 => MAX_SIZE,
            12 => FALL_SIZE,
            13 => STAFF_SIZE,
            14 | 15 => POISON_SIZE,
            16 => HAND_SIZE,
            17 => AREA_SIZE,
            18 => ENCOUNTER_SIZE,
            19 | 20 => OBJECTIVE_SIZE,
            21 => MOTION_SIZE,
            22 => LOOT_SIZE,
            23 => COMMERCE_SIZE,
            24 | 25 => BATTLE_SIZE,
            26 => STORAGE_SIZE,
            27 => PARTY_SIZE,
            28 => COMPANION_BATTLE_SIZE,
            29 => MISSION_SIZE,
            30 => QUEST_SIZE,
            31..=33 => GROUP_SIZE,
            34 | 35 => PARTY_COMBAT_SIZE,
            36..=41 => CRYSTAL_SIZE,
            44 => LIMIT_SIZE,
            45 => INVENTORY_SIZE,
            46 => EQUIPMENT_SIZE,
            47 => MAGIC75_SIZE,
            48 => PARTY_MAGIC_SIZE,
            49 => COMPANION_MAGIC_SIZE,
            50 => MELEE_SIZE,
            51 => SUPPORT_SIZE,
            52 => ABILITIES_SIZE,
            53 => CONTROL_SIZE,
            54 => ROYAL_SIZE,
            55 => STARS_SIZE,
            56 => STEAL_SIZE,
            57 => SPECIAL_SIZE,
            58 => MAAT_SIZE,
            59 => ITEM_USE_SIZE,
            60 => RANK7_SIZE,
            61 => SECRET_SIZE,
            62 => AFFLICTIONS_SIZE,
            63 => FINALE_SIZE,
            64 => ADDITIONAL_SIZE,
            65 => MEDICINE_SIZE,
            66 => KAZHAM_SIZE,
            67 => LIGHTBRINGER_SIZE,
            68 => LIGHTBRINGER_SIZE,
            69 => crate::save::EXPANDED_GROUP_SIZE,
            70 => crate::save::ABILITY_EXTENSION_SIZE,
            71 => crate::save::HEALING_ABILITIES_SIZE,
            72 => crate::save::DAMAGE_AFFLICTIONS_SIZE,
            73 => crate::save::FIELD_MAGIC_SIZE,
            74 => crate::save::REMEDY_SIZE,
            75 => crate::save::ABSORPTION_SIZE,
            76 => crate::save::ENHANCING_SIZE,
            77 => crate::save::ATTRIBUTES_SIZE,
            78 => crate::save::PHYSICAL_SIZE,
            79 => crate::save::COMBAT_SKILL_EXTENSION_SIZE,
            80 => crate::save::DEFENSE_SIZE,
            81 => crate::save::RANGED_SIZE,
            82 => crate::save::RACE_ATTRIBUTES_SIZE,
            83 => crate::save::WEAPON_SKILLS_SIZE,
            85 => crate::save::MOMENTUM_SIZE,
            86 => crate::save::TRAITS_SIZE,
            87 => crate::save::TRAITS_EXTRA_SIZE,
            88 => crate::save::THF_SIZE,
            89 => crate::save::WEAPON_UNLOCKS_SIZE,
            90 => JAB8_SIZE,
            92 => GENERAL_MERITS_SIZE,
            93 => STATUS_RECOVERY_SIZE,
            94 => GENERAL_VITALITY_SIZE,
            95 => CURSE_CURSNA_SIZE,
            96 => GENERAL_DEXTERITY_SIZE,
            97 => GENERAL_ATTRIBUTE_EXTENSION_SIZE,
            98 => GROUP1_MERITS_SIZE,
            99 => COMPANION_AI_SIZE,
            100 => STATUS_CLEANSE_SIZE,
            101 => ROSTER_XP_SIZE,
            102 => OTHER_NATIONS_SIZE,
            103 => WAVE_A_SIZE,
            104 => WAVE_B_SIZE,
            105 => WAVE_D_DRK_SIZE,
            106 => WAVE_D_RNG_SIZE,
            107 => WAVE_D_SAM_SIZE,
            108 => PET_SIZE,
            109 => BEASTMASTER_SIZE,
            110 => DRAGOON_SIZE,
            111 => SUMMONER_SIZE,
            112 => PUPPETMASTER_SIZE,
            113 => PUPPETMASTER_EFFECTS_SIZE,
            114 => PUPPETMASTER_TRIGGERS_SIZE,
            115 => PUPPETMASTER_FEEDBACK_SIZE,
            116 => PUPPETMASTER_CIRCUITS_SIZE,
            117 => PUPPETMASTER_DAMAGE_SIZE,
            118 => PUPPETMASTER_TOOLKIT_SIZE,
            119 => PUPPETMASTER_TRIAL_SIZE,
            120 => PUPPETMASTER_INSTANCE_SIZE,
            121 => PUPPETMASTER_TRIAL_RUNTIME_SIZE,
            122 => PUPPETMASTER_STRINGING_SIZE,
            123 => PUPPETMASTER_AUXILIARY_SIZE,
            124 | 125 => PUPPETMASTER_GEAR_EFFECTS_SIZE,
            126 => BARD_SIZE,
            127 => BARD_TEMPO_SIZE,
            128 => AMBIENT_SIZE,
            84 => crate::save::ENMITY_SIZE,
            42 | 43 => ENEMY_MAGIC_SIZE,
            8 => TACTICAL_SIZE,
            _ => REAL_SIZE,
        };
        let n = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        if !(1..=MAX_WORLDS).contains(&n) {
            return Err("Invalid character journal world count/size.".into());
        }
        let records_end = HEADER + n * record_size;
        let end = bytes.len() - 8;
        let active_instance = if version >= 120 {
            if end < records_end + INSTANCE_TRAILER {
                return Err("Truncated instance journal trailer".into());
            }
            let trailer = &bytes[records_end..records_end + INSTANCE_TRAILER];
            let slot_bytes = u32::from_le_bytes(trailer[8..12].try_into().unwrap()) as usize;
            if &trailer[..4] != b"PIS1"
                || trailer[4..8] != 1u32.to_le_bytes()
                || trailer[12..16] != [0; 4]
                || ![0, record_size].contains(&slot_bytes)
                || end != records_end + INSTANCE_TRAILER + slot_bytes
            {
                return Err("Invalid instance journal trailer".into());
            }
            if slot_bytes == 0 {
                None
            } else {
                let slot_bytes = &bytes[records_end + INSTANCE_TRAILER..end];
                if slot_bytes[8..12]
                    != (if version == 128 {
                        144u32
                    } else if version == 127 {
                        143u32
                    } else if version == 126 {
                        142u32
                    } else if version == 125 {
                        141u32
                    } else if version == 124 {
                        140u32
                    } else if version == 123 {
                        139u32
                    } else if version == 122 {
                        138u32
                    } else if version == 121 {
                        137u32
                    } else {
                        136u32
                    })
                    .to_le_bytes()
                {
                    return Err(
                        "Instance slot save revision differs from journal runtime revision".into(),
                    );
                }
                Some(Box::new(Snapshot::decode(slot_bytes)?))
            }
        } else {
            if end != records_end {
                return Err("Invalid character journal world count/size.".into());
            }
            None
        };
        for record in bytes[HEADER..records_end].chunks_exact(record_size) {
            let save_version = u32::from_le_bytes(record[8..12].try_into().unwrap());
            if version == 128 && save_version != 144 {
                return Err("Ambient journal requires uniform save144 records".into());
            }
            if version == 127 && save_version != 143 {
                return Err("Bard tempo journal requires uniform save143 records".into());
            }
            if version == 126 && save_version != 142 {
                return Err("Bard journal requires uniform save142 records".into());
            }
            if version == 125 && save_version != 141 {
                return Err("Native recipient journal requires uniform save141 records".into());
            }
            if save_version
                > match version {
                    1 => 14,
                    2 => 15,
                    3 => 16,
                    4 => 17,
                    5 => 18,
                    6 => 19,
                    8 => 21,
                    9 => 22,
                    10 => 23,
                    11 => 24,
                    12 => 25,
                    13 => 26,
                    14 => 27,
                    15 => 28,
                    16 => 29,
                    17 => 30,
                    18 => 31,
                    19 => 32,
                    20 => 33,
                    21 => 34,
                    22 => 35,
                    23 => 36,
                    24 => 37,
                    25 => 38,
                    26 => 39,
                    27 => 40,
                    28 => 42,
                    29 => 43,
                    30 => 44,
                    31 => 45,
                    32 => 46,
                    33 => 47,
                    34 => 48,
                    35 => 49,
                    36 => 50,
                    37 => 51,
                    38 => 52,
                    39 => 53,
                    40 => 54,
                    41 => 55,
                    42 => 56,
                    43 => 57,
                    44 => 58,
                    45 => 59,
                    46 => 60,
                    47 => 61,
                    48 => 62,
                    49 => 63,
                    50 => 64,
                    51 => 65,
                    52 => 66,
                    53 => 67,
                    54 => 68,
                    55 => 69,
                    56 => 70,
                    57 => 71,
                    58 => 72,
                    59 => 73,
                    60 => 74,
                    61 => 75,
                    62 => 76,
                    63 => 77,
                    64 => 78,
                    65 => 79,
                    66 => 80,
                    67 => 81,
                    69 => 83,
                    70 => 84,
                    71 => 85,
                    72 => 86,
                    73 => 87,
                    74 => 88,
                    75 => 89,
                    76 => 90,
                    77 => 91,
                    78 => 92,
                    79 => 93,
                    80 => 94,
                    81 => 95,
                    82 => 96,
                    83 => 97,
                    84 => 98,
                    85 => 99,
                    86 => 100,
                    87 => 101,
                    88 => 102,
                    89 => 103,
                    90 => 104,
                    92 => 108,
                    93 => 109,
                    94 => 110,
                    95 => 111,
                    96 => 112,
                    97 => 113,
                    98 => 114,
                    99 => 115,
                    100 => 116,
                    101 => 117,
                    102 => 118,
                    103 => 119,
                    104 => 120,
                    105 => 121,
                    106 => 122,
                    107 => 123,
                    108 => 124,
                    109 => 125,
                    110 => 126,
                    111 => 127,
                    112 => 128,
                    113 => 129,
                    114 => 130,
                    115 => 131,
                    116 => 132,
                    117 => 133,
                    118 => 134,
                    119 => 135,
                    120 => 136,
                    121 => 137,
                    122 => 138,
                    123 => 139,
                    124 => 140,
                    125 => 141,
                    126 => 142,
                    127 => 143,
                    128 => 144,
                    68 => 82,
                    _ => 20,
                }
            {
                return Err("Journal contains a future save record.".into());
            }
        }
        if fingerprint(&bytes[..end]) != u64::from_le_bytes(bytes[end..].try_into().unwrap()) {
            return Err("Character journal checksum mismatch.".into());
        }
        // Decode directly into the bounded heap collection. A fallible generic
        // iterator retains additional full Snapshot values across nested decode
        // and validation frames; versioned extensions make those values large.
        let mut records = Vec::with_capacity(n);
        for record in bytes[HEADER..records_end].chunks_exact(record_size) {
            records.push(Snapshot::decode(record)?);
        }
        let journal = Self {
            profile: u64::from_le_bytes(bytes[16..24].try_into().unwrap()),
            revision: u64::from_le_bytes(bytes[24..32].try_into().unwrap()),
            active: u64::from_le_bytes(bytes[32..40].try_into().unwrap()),
            records,
            active_instance,
            active_presentation: None,
        };
        journal.validate()?;
        Ok(journal)
    }
}

#[derive(PartialEq)]
struct Character {
    // Character-carried mixed components only; owner history and the
    // Control/Bard overflows are world-local like their legacy stores.
    mixed: world_core::mixed_native::Extensions,
    nation_mission: world_core::nation_mission::Progress,
    other_nations: world_core::other_nations::State,
    windurst_experiment: world_core::windurst_experiment::State,
    windurst_charge: world_core::windurst_charge::State,
    warp_book: world_core::warp_network::Book,
    wotg: world_core::wotg::Progress,
    abyssea: world_core::abyssea::Record,
    soa: world_core::soa::Record,
    titles: world_core::titles::Titles,
    claimed: world_core::item_awards::Claimed,
    crafts: world_core::crafting::Record,
    fishing: world_core::fishing::Record,
    angling: world_core::fishing::Angling,
    meal: world_core::meals::Meal,
    conquest: world_core::conquest::Record,
    roe: world_core::roe::Record,
    mog_room: world_core::mog_room::Record,
    /// The side systems (kept beside the save, `world_host::side_systems`).
    side: world_core::side_systems::Record,
    acp: world_core::acp::Record,
    /// The level 76-99 abilities' recasts and effects
    /// (`world_core::post75_abilities`; kept beside the save,
    /// `world_host::post75_abilities`).
    post75_abilities: world_core::post75_abilities::Record,
    /// (`world_core::job_kit`; kept beside the save, `world_host::job_kit`).
    job_kit: world_core::job_kit::Record,
    item_uses: world_core::item_uses::Record,
    /// Dynamis progress (`world_core::dynamis`; kept beside the save,
    /// `world_host::dynamis`).
    dynamis: world_core::dynamis::Record,
    amk: world_core::amk::Record,
    asa: world_core::asa::Record,
    rov: world_core::rov::Record,
    /// Assault progress (`world_core::assault`; kept beside the save,
    /// `world_host::assault`).
    assault: world_core::assault::Record,
    /// Nyzul Isle progress (`world_core::nyzul`; kept beside the save,
    /// `world_host::nyzul`).
    nyzul: world_core::nyzul::Record,
    /// The Vigil weapons' weapon skill points (`world_core::weapon_points`;
    /// kept beside the save, `world_host::weapon_points`).
    weapon_points: world_core::weapon_points::Record,
    /// The magic skills (kept beside the save, `world_host::magic_skills`).
    magic_skills: world_core::magic_skills::State,
    quest_log: world_core::quest_log::Ledger,
    trust: world_core::trust::Record,
    mog_safe: world_core::storage::Storage,
    paladin: world_core::paladin::State,
    paladin_rewards: world_core::paladin_rewards::Book,
    dark_knight: world_core::dark_knight::State,
    dark_magic: world_core::dark_magic::State,
    dark_knight_rewards: world_core::dark_knight_rewards::Book,
    ranger: world_core::ranger::State,
    ranger_rewards: world_core::ranger_rewards::Book,
    samurai: world_core::samurai::State,
    samurai_rewards: world_core::samurai_rewards::Book,
    pets: world_core::pets::Field,
    beastmaster: world_core::beastmaster::State,
    beastmaster_rewards: world_core::beastmaster_rewards::Book,
    dragoon: world_core::dragoon::State,
    dragoon_rewards: world_core::dragoon_rewards::Book,
    summoner: world_core::summoner::State,
    summoner_rewards: world_core::summoner_rewards::Book,
    bard_rewards: world_core::bard_rewards::Book,
    ninja_shadows: world_core::ninja_shadows::Image,
    ninja_runtime: world_core::ninja_runtime::Runtime,
    blue_book: world_core::blue_set::Book,
    corsair_roll: world_core::corsair_rolls::Runtime,
    dancer_state: world_core::dancer::State,
    key_items: world_core::key_items::KeyItems,
    zilart: world_core::mission_line::Progress,
    battlefields: world_core::battlefield::Record,
    cop: world_core::mission_line::PromathiaProgress,
    cop_battlefields: world_core::battlefield::Ledger<world_core::mission_line::Promathia>,
    aht: world_core::mission_line::AhtUrhganProgress,
    aht_battlefields: world_core::battlefield::Ledger<world_core::mission_line::AhtUrhgan>,
    scholar_state: world_core::scholar::State,
    summoner_wards: world_core::summoner_wards::Field,
    puppetmaster: world_core::puppetmaster::State,
    puppetmaster_rewards: world_core::puppetmaster_rewards::Book,
    puppetmaster_effects: world_core::puppetmaster_effects::Field,
    puppetmaster_triggers: world_core::puppetmaster_triggers::Field,
    puppetmaster_feedback: world_core::puppetmaster_feedback::Field,
    puppetmaster_circuits: world_core::puppetmaster_circuits::Field,
    puppetmaster_damage: world_core::puppetmaster_damage::Field,
    puppetmaster_toolkit: world_core::puppetmaster_toolkit::Field,
    puppetmaster_trial: world_core::puppetmaster_trial::Field,
    puppetmaster_witness: world_core::puppetmaster_trial_witness::Field,
    puppetmaster_instance: world_core::puppetmaster_trial_instance::Field,
    puppetmaster_trial_effects: world_core::puppetmaster_trial_effects::Field,
    puppetmaster_trial_runtime: world_core::puppetmaster_trial_runtime::Field,
    puppetmaster_stringing: world_core::puppetmaster_stringing::Field,
    puppetmaster_auxiliary: world_core::puppetmaster_auxiliary::Field,
    puppetmaster_gear_effects: world_core::puppetmaster_gear_effects::Field,
    bard_knowledge: world_core::bard_knowledge::Book,
    bard_runtime: world_core::bard_runtime::Character,
    bard_effects: world_core::bard_effects::Character,
    bard_tempo: world_core::bard_tempo::Book,
    pet_effects: world_core::pet_effects::Field,
    royal_mission: world_core::nation_mission::royal::Progress,
    stars: world_core::limit_break::stars::Progress,
    steal: world_core::steal::Book,
    special: world_core::special_abilities::State,
    item_use: world_core::item_use::Book,
    medicine: world_core::medicine::State,
    kazham: world_core::kazham::Book,
    rank_seven: world_core::nation_mission::rank_seven::Progress,
    afflictions: world_core::friendly_afflictions::Field,
    field_magic: world_core::field_magic::State,
    finale: world_core::nation_mission::finale::Progress,
    lightbringer_enabled: bool,

    quests: world_core::quests::Progress,
    limit_break: world_core::limit_break::Progress,
    journey: world_core::journey::Journey,
    clock: world_core::clock::WorldClock,
    inventory: world_core::inventory::Bag,
    storage: world_core::storage::Storage,
    wallet: world_core::currency::Wallet,
    progression: world_core::progression::Progress,
    career: world_core::jobs::Career,
    party_battle: world_core::party_battle::State,
    magic: world_core::magic::Magic,
    real_magic: world_core::real_magic::State,
    tactical: world_core::tactical::Tactical,
    projectile: world_core::ranged_combat::State,
    party_abilities: world_core::party_abilities::Book,
    weapon_skills: world_core::weapon_skills::Context,
    support_abilities: world_core::support_abilities::Context,
    mnk_toolkit: world_core::mnk_toolkit::Context,
    merits: world_core::merits::Book,
    general_merits: world_core::merits::GeneralBook,
    group1_merits: world_core::merits::Group1Book,
    artifacts: world_core::artifact_chains::Book,
    weapon_skill_unlocks: world_core::weapon_skill_unlocks::Book,
    sword_study: world_core::sword_study::Study,
    staff_study: world_core::staff_study::Study,
    dagger_study: world_core::dagger_study::Study,
    hand_study: world_core::hand_study::Study,
    loot: world_core::loot::Pool,
    role: world_core::roles::Role,
    health: world_core::health::Health,
    brace: world_core::brace::Brace,
}
fn character(s: &Snapshot) -> Character {
    Character {
        mixed: {
            let mut carried = s.mixed.clone();
            carried.owners = Default::default();
            carried.control = Default::default();
            carried.bard = Default::default();
            carried.captured = Default::default();
            carried
        },
        nation_mission: s.nation_mission,
        other_nations: s.other_nations,
        windurst_experiment: s.windurst_experiment,
        windurst_charge: s.windurst_charge,
        warp_book: s.warp_book,
        wotg: s.wotg,
        abyssea: s.abyssea,
        soa: s.soa,
        titles: s.titles,
        claimed: s.claimed,
        crafts: s.crafts,
        fishing: s.fishing,
        angling: s.angling,
        meal: s.meal,
        conquest: s.conquest,
        roe: s.roe,
        mog_room: s.mog_room.clone(),
        side: s.side.clone(),
        acp: s.acp,
        post75_abilities: s.post75_abilities,
        job_kit: s.job_kit.clone(),
        item_uses: s.item_uses.clone(),
        dynamis: s.dynamis,
        amk: s.amk,
        asa: s.asa,
        rov: s.rov,
        assault: s.assault,
        nyzul: s.nyzul,
        weapon_points: s.weapon_points,
        magic_skills: s.magic_skills,
        quest_log: s.quest_log,
        trust: s.trust,
        mog_safe: s.mog_house.safe,
        paladin: s.paladin,
        paladin_rewards: s.paladin_rewards,
        dark_knight: s.dark_knight,
        dark_magic: s.dark_magic,
        dark_knight_rewards: s.dark_knight_rewards,
        ranger: s.ranger,
        ranger_rewards: s.ranger_rewards,
        samurai: s.samurai,
        samurai_rewards: s.samurai_rewards,
        pets: s.pets,
        beastmaster: s.beastmaster,
        beastmaster_rewards: s.beastmaster_rewards,
        dragoon: s.dragoon,
        dragoon_rewards: s.dragoon_rewards,
        summoner: s.summoner,
        summoner_rewards: s.summoner_rewards,
        bard_rewards: s.bard_rewards,
        ninja_shadows: s.ninja_shadows,
        ninja_runtime: s.ninja_runtime,
        blue_book: s.blue_book,
        corsair_roll: s.corsair_roll,
        dancer_state: s.dancer_state,
        key_items: s.key_items,
        zilart: s.zilart,
        battlefields: s.battlefields,
        cop: s.cop,
        cop_battlefields: s.cop_battlefields,
        aht: s.aht,
        aht_battlefields: s.aht_battlefields,
        scholar_state: s.scholar_state,
        summoner_wards: s.summoner_wards,
        puppetmaster: s.puppetmaster,
        puppetmaster_rewards: s.puppetmaster_rewards,
        puppetmaster_effects: s.puppetmaster_effects,
        puppetmaster_triggers: s.puppetmaster_triggers,
        puppetmaster_feedback: s.puppetmaster_feedback,
        puppetmaster_circuits: s.puppetmaster_circuits,
        puppetmaster_damage: s.puppetmaster_damage,
        puppetmaster_toolkit: s.puppetmaster_toolkit,
        puppetmaster_trial: s.puppetmaster_trial,
        puppetmaster_witness: s.puppetmaster_witness,
        puppetmaster_instance: s.puppetmaster_instance,
        puppetmaster_trial_effects: s.puppetmaster_trial_effects,
        puppetmaster_trial_runtime: s.puppetmaster_trial_runtime,
        puppetmaster_stringing: s.puppetmaster_stringing,
        puppetmaster_auxiliary: s.puppetmaster_auxiliary,
        puppetmaster_gear_effects: s.puppetmaster_gear_effects,
        bard_knowledge: s.bard_knowledge,
        bard_runtime: s.bard_runtime.character(),
        bard_effects: s.bard_effects.character(),
        bard_tempo: s.bard_tempo,
        pet_effects: s.pet_effects,
        royal_mission: s.royal_mission,
        stars: s.stars,
        steal: s.steal,
        special: s.special,
        item_use: s.item_use,
        medicine: s.medicine,
        kazham: s.kazham,
        rank_seven: s.rank_seven,
        afflictions: s.afflictions,
        field_magic: s.field_magic,
        finale: s.finale,
        lightbringer_enabled: s.lightbringer.enabled(),

        quests: s.quests,
        limit_break: s.limit_break,
        journey: s.journey,
        clock: s.clock,
        inventory: s.inventory,
        storage: s.storage,
        wallet: s.wallet,
        progression: s.progression,
        career: s.career,
        party_battle: s.party_battle.without_poses(),
        magic: s.magic,
        real_magic: s.real_magic,
        tactical: s.tactical,
        party_abilities: s.party_abilities,
        weapon_skills: s.weapon_skills,
        support_abilities: s.support_abilities,
        mnk_toolkit: s.mnk_toolkit,
        merits: s.merits,
        general_merits: s.general_merits,
        group1_merits: s.group1_merits,
        artifacts: s.artifacts,
        weapon_skill_unlocks: s.weapon_skill_unlocks,
        projectile: {
            let mut p = s.projectile;
            p.cancel();
            p
        },
        sword_study: s.sword_study,
        staff_study: s.staff_study,
        dagger_study: s.dagger_study,
        hand_study: s.hand_study,
        loot: s.loot,
        role: s.role,
        health: s.health,
        brace: s.brace,
    }
}
/// re770: the in-place check of the additive field spawn upgrade
/// (`Expansion::FieldSpawns`). Unlike [`safe_departure`] the character does
/// not leave its world: the grown population keeps every saved actor row, id,
/// respawn timer and pose (`area_combat`/`area_motion` `extend`), so a fight,
/// rest or cast in progress stays valid and continues after the upgrade (the
/// world-bound combat records are relabelled to the grown population,
/// `population_migration::Change::apply`). Still refused: airborne, defeated,
/// battlefields and scripted formations, charmed or enemy pets, ambient or
/// mixed-native multi-body fights, and unfinished paid item, medicine,
/// Kazham or ranged actions.
fn safe_field_growth(snapshot: &Snapshot) -> Result<(), String> {
    if snapshot.motion.airborne() {
        return Err("Land in the previous build (launcher: Switch build), save, then play this build again.".into());
    }
    snapshot.validate()?;
    if snapshot.pets.player().kind() == Some(world_core::pets::Kind::Charmed)
        || snapshot.pets.hostile().present()
    {
        return Err("Release the charmed or enemy pet in the previous build (launcher: Switch build), save, then play this build again.".into());
    }
    if snapshot.health.hp == 0 {
        return Err("Return home after the defeat in the previous build (launcher: Switch build), save, then play this build again.".into());
    }
    // re774: parked ordinary bodies (ambient rows) are carried by id and
    // their roster relabelled (`population_migration`); formations, trials
    // and the native owner overflow still refuse.
    if snapshot.stars.inside()
        || snapshot.battle_group.active()
        || snapshot.mixed.used()
            && snapshot
                .combat_rounds()
                .into_iter()
                .flatten()
                .any(|r| r.active())
    {
        return Err("Finish the battlefield or the fight with several enemies in the previous build (launcher: Switch build), save, then play this build again.".into());
    }
    if snapshot.projectile.pending().is_some()
        || snapshot.ranged_weapon_skill.used()
        || snapshot.kazham.busy()
        || snapshot.item_use.busy()
        || snapshot.medicine.locked(0)
        || world_core::party::Member::ALL
            .into_iter()
            .any(|m| snapshot.medicine.busy(m as u8))
    {
        return Err("Finish using the item, medicine or shot in the previous build (launcher: Switch build), save, then play this build again.".into());
    }
    Ok(())
}
/// re804: whether a merit record change is only the one-time retail merit
/// adoption (`world_core::authority::retail_merit_actions::adopt`) a host
/// with retail merits performs when it restores a character saved before
/// them: the retail ledger turns active with no rank raised and limit mode
/// off, and the job points are untouched. The adoption has already happened
/// in the restored world, wherever the character stood; refusing to persist
/// it while a fight or a Maat trial runs only refused every save until the
/// fight ended (re798's native141 case: a Ranger trial saved under v109
/// rules could not be saved mid-trial after Continue). A spend, a lowered
/// rank or a limit-mode switch still needs a safe checkpoint.
fn retail_merit_adoption(
    before: &world_core::merits::Book,
    after: &world_core::merits::Book,
) -> bool {
    !before.retail.active()
        && after.retail.active()
        && !after.retail.limit_mode()
        && (0..world_core::retail_merits::COUNT).all(|i| after.retail.rank(i) == 0)
        && before.job_points == after.job_points
}
fn safe_departure(snapshot: &Snapshot) -> Result<(), String> {
    if snapshot.motion.airborne() {
        return Err("Land before travelling.".into());
    }
    snapshot.validate()?;
    if snapshot.pets.player().kind() == Some(world_core::pets::Kind::Charmed)
        || snapshot.pets.hostile().present()
    {
        return Err("Settle scene-owned pet leases before travelling".into());
    }
    if snapshot.health.hp == 0
        || snapshot.stars.inside()
        || snapshot.battle_group.active()
        || snapshot.health.resting.is_some()
        || snapshot.magic.casting.is_some()
        || snapshot.real_magic.cast().is_some()
        || snapshot.paladin.reprisal_cast_ticks() > 0
        || snapshot.dark_magic.cast().is_some()
        || snapshot.projectile.pending().is_some()
        || snapshot.ranged_weapon_skill.used()
        || snapshot.brace.active > 0
        || snapshot.kazham.busy()
        || snapshot.item_use.busy()
        || snapshot.medicine.locked(0)
        || world_core::party::Member::ALL
            .into_iter()
            .any(|m| snapshot.medicine.busy(m as u8))
        || snapshot
            .combat_rounds()
            .into_iter()
            .flatten()
            .any(|r| r.active())
    {
        return Err("Finish combat, casting or rest before travelling.".into());
    }
    Ok(())
}

fn validate_instance_checkpoint(before: Snapshot, after: Snapshot) -> Result<(), String> {
    after.validate()?;
    if before.puppetmaster_instance.binding().is_none()
        || before.clock.ticks() > after.clock.ticks()
        || before.puppetmaster_instance != after.puppetmaster_instance
        || before.zone != after.zone
        || before.area_identity != after.area_identity
        || !after.fire_witness.retains_history(&before.fire_witness)
        || before.puppetmaster_trial.progress.attempt()
            != after.puppetmaster_trial.progress.attempt()
        || !after.puppetmaster_trial.progress.inside()
        || before.puppetmaster_trial.progress.elapsed()
            > after.puppetmaster_trial.progress.elapsed()
        || before.puppetmaster_trial.progress.engaged_ticks()
            > after.puppetmaster_trial.progress.engaged_ticks()
        || !before.puppetmaster_trial.progress.running()
            && before.puppetmaster_trial.progress.phase()
                != after.puppetmaster_trial.progress.phase()
        || before.stars != after.stars
        || before.puppetmaster_auxiliary.adopted() && !after.puppetmaster_auxiliary.adopted()
        || before.puppetmaster_gear_effects.adopted() && !after.puppetmaster_gear_effects.adopted()
        || puppetmaster_source_regressed(&before, &after)
        || bard_regressed(&before, &after)
        || ambient_history_regressed(&before, &after)
    {
        return Err(
            "Active instance checkpoint changed its binding or regressed earned attempt state"
                .into(),
        );
    }
    Ok(())
}

fn puppetmaster_source_regressed(before: &Snapshot, after: &Snapshot) -> bool {
    let b = before.puppetmaster_witness;
    let a = after.puppetmaster_witness;
    let rewritten_origin = match (b.origin(), a.origin()) {
        (Some(old), Some(new)) if old.serial == new.serial => {
            let mut allowed = old;
            if b.phase() == world_core::puppetmaster_trial_witness::Phase::Captured
                && a.phase() == world_core::puppetmaster_trial_witness::Phase::Witnessed
            {
                // The one legal same-serial change records actual resolution.
                allowed.resolution_tick = new.resolution_tick;
            }
            allowed != new
        }
        (Some(old), None) => {
            !(b.phase() == world_core::puppetmaster_trial_witness::Phase::Captured
                && a.phase() == world_core::puppetmaster_trial_witness::Phase::Idle
                || b.phase() == world_core::puppetmaster_trial_witness::Phase::Witnessed
                    && a.phase() == world_core::puppetmaster_trial_witness::Phase::Idle
                    && a.accepted_cycle() > old.cycle)
        }
        _ => false,
    };
    rewritten_origin
        || before.puppetmaster_instance.adopted() && !after.puppetmaster_instance.adopted()
        || before.puppetmaster_trial_runtime.adopted()
            && !after.puppetmaster_trial_runtime.adopted()
        || b.adopted() && !a.adopted()
        || b.next_serial() > a.next_serial()
        || b.last_resolved() > a.last_resolved()
        || b.accepted_cycle() > a.accepted_cycle()
        || b.last_resolved_cycle() > a.last_resolved_cycle()
        || before.puppetmaster_trial.proof.cycle() > after.puppetmaster_trial.proof.cycle()
        || before.puppetmaster_trial.proof.cycle() == after.puppetmaster_trial.proof.cycle()
            && (before.puppetmaster_trial.proof.stage() as u8)
                > after.puppetmaster_trial.proof.stage() as u8
}

fn puppetmaster_stringing_regressed(before: &Snapshot, after: &Snapshot) -> bool {
    let old = before.puppetmaster_stringing;
    let new = after.puppetmaster_stringing;
    old.adopted() && !new.adopted()
        || old.issued() && !new.issued()
        || old.permanent() && !new.permanent()
        || old.issue_serial() > new.issue_serial()
        || old.issue_serial() == new.issue_serial()
            && (old.points() > new.points() || old.last_credit_tick() > new.last_credit_tick())
}

fn ambient_history_regressed(before: &Snapshot, after: &Snapshot) -> bool {
    before.ambient.used()
        && (!after.ambient.used()
            || before.ambient.world() != after.ambient.world()
                && !ambient_rebound_with_population(before, after))
}
/// re774: a population migration of the record (a field spawn growth)
/// relabels its roster history with the record's own new population: the
/// same scene, from the record's old population identity to its new one.
fn ambient_rebound_with_population(before: &Snapshot, after: &Snapshot) -> bool {
    matches!(
        (before.ambient.world(), after.ambient.world()),
        (Some((scene, old)), Some((same, new)))
            if scene == same
                && old == before.area_identity
                && new == after.area_identity
                && old != new
    )
}
fn bard_counters_regressed(before: &Snapshot, after: &Snapshot) -> bool {
    let (old_epoch, old_draws) = before.bard_effects.counters();
    let (new_epoch, new_draws) = after.bard_effects.counters();
    before.bard_runtime.last_serial() > after.bard_runtime.last_serial()
        || old_epoch > new_epoch
        || old_draws > new_draws
}
fn bard_regressed(before: &Snapshot, after: &Snapshot) -> bool {
    // Context validation requires atomic adoption. An absent predecessor has
    // no Bard history to regress and keeps the ordinary pre-Bard path cheap.
    if !before.bard_knowledge.adopted() {
        return false;
    }
    before.bard_knowledge.adopted() && !after.bard_knowledge.adopted()
        || before.bard_runtime.adopted() && !after.bard_runtime.adopted()
        || before.bard_effects.adopted() && !after.bard_effects.adopted()
        || before.bard_tempo.adopted() && !after.bard_tempo.adopted()
        || world_core::bard_catalog::SongId::ALL
            .into_iter()
            .any(|song| {
                matches!(
                    world_core::bard_catalog::definition(song).learning,
                    world_core::bard_catalog::Learning::Scroll
                ) && before.bard_knowledge.knows(song)
                    && !after.bard_knowledge.knows(song)
            })
        || world_core::bard_knowledge::Skill::ALL
            .into_iter()
            .any(|skill| before.bard_knowledge.raw(skill) > after.bard_knowledge.raw(skill))
        || bard_counters_regressed(before, after)
}

fn migration_required(
    before: &Journal,
    after: &Journal,
    landscape_correction: bool,
) -> Result<bool, String> {
    if before.active().bard_knowledge.adopted() != after.active().bard_knowledge.adopted()
        || before.active().bard_runtime.adopted() != after.active().bard_runtime.adopted()
        || before.active().bard_effects.adopted() != after.active().bard_effects.adopted()
        || before.active().bard_tempo.adopted() != after.active().bard_tempo.adopted()
    {
        return Ok(true);
    }
    if !before.records.iter().any(|record| record.wave_b_format())
        && after.records.iter().any(|record| record.wave_b_format())
    {
        return Ok(true);
    }
    if !before.records.iter().any(|record| record.wave_a_format())
        && after.records.iter().any(|record| record.wave_a_format())
    {
        return Ok(true);
    }
    // The active record owns character-wide adoption. Revisiting an older local
    // record must not create a second backup for an already-adopted policy.
    if before.active().puppetmaster_gear_effects.adopted()
        != after.active().puppetmaster_gear_effects.adopted()
    {
        return Ok(true);
    }
    if before.active().puppetmaster_auxiliary.adopted()
        != after.active().puppetmaster_auxiliary.adopted()
    {
        return Ok(true);
    }
    if before.active().puppetmaster_stringing.adopted()
        != after.active().puppetmaster_stringing.adopted()
    {
        return Ok(true);
    }
    if before.active().puppetmaster_witness.adopted()
        != after.active().puppetmaster_witness.adopted()
    {
        return Ok(true);
    }
    if before.active().puppetmaster_toolkit.adopted()
        != after.active().puppetmaster_toolkit.adopted()
        || before.active().puppetmaster_damage.adopted()
            != after.active().puppetmaster_damage.adopted()
        || before.active().puppetmaster_circuits.adopted()
            != after.active().puppetmaster_circuits.adopted()
        || before.active().puppetmaster_feedback.adopted()
            != after.active().puppetmaster_feedback.adopted()
        || before.active().puppetmaster_triggers.adopted()
            != after.active().puppetmaster_triggers.adopted()
        || before.active().puppetmaster_effects.adopted()
            != after.active().puppetmaster_effects.adopted()
        || before.active().party_abilities.enabled() != after.active().party_abilities.enabled()
        || before.active().weapon_skills != after.active().weapon_skills
        || before.active().party_battle.race_attributes
            != after.active().party_battle.race_attributes
        || before.active().tactical.skills.ranged_enabled()
            != after.active().tactical.skills.ranged_enabled()
        || before.active().tactical.skills.defense_enabled()
            != after.active().tactical.skills.defense_enabled()
        || before.active().tactical.skills.extension_enabled()
            != after.active().tactical.skills.extension_enabled()
        || before.active().party_battle.physical.enabled()
            != after.active().party_battle.physical.enabled()
        || before.active().party_battle.attributes.enabled()
            != after.active().party_battle.attributes.enabled()
        || before.active().party_battle.enhancing.enabled()
            != after.active().party_battle.enhancing.enabled()
        || before.active().party_battle.absorption.enabled()
            != after.active().party_battle.absorption.enabled()
        || before.active().medicine.extra_enabled() != after.active().medicine.extra_enabled()
        || before.active().field_magic.enabled() != after.active().field_magic.enabled()
        || before.active().party_battle.recovery_revision()
            != after.active().party_battle.recovery_revision()
        || before.active().afflictions.extra_enabled() != after.active().afflictions.extra_enabled()
        || before.active().tactical.abilities.extension_revision()
            != after.active().tactical.abilities.extension_revision()
        || before.active().tactical.abilities.healing_revision()
            != after.active().tactical.abilities.healing_revision()
        || before.active().tactical.abilities.momentum_revision()
            != after.active().tactical.abilities.momentum_revision()
        || before.active().party_battle.traits.enabled()
            != after.active().party_battle.traits.enabled()
        || before.active().party_battle.traits_extra.enabled()
            != after.active().party_battle.traits_extra.enabled()
        || before.active().thf.enabled() != after.active().thf.enabled()
        || before.active().support_abilities.enabled() != after.active().support_abilities.enabled()
        || before.active().mnk_toolkit.enabled() != after.active().mnk_toolkit.enabled()
        || before.active().merits.used() != after.active().merits.used()
        || before.active().artifacts.used() != after.active().artifacts.used()
        || before.active().weapon_skill_unlocks.learned_count()
            != after.active().weapon_skill_unlocks.learned_count()
        || before.active().merit_weapon_skills.adopted()
            != after.active().merit_weapon_skills.adopted()
        || before.active().merit_weapon_skill_book.learned_count()
            != after.active().merit_weapon_skill_book.learned_count()
    {
        return Ok(true);
    }
    for old in &before.records {
        let Some(new) = after.record(old.zone) else {
            return if landscape_correction {
                Ok(true)
            } else {
                Err("Migration removed a saved area.".into())
            };
        };
        let old_career = old
            .career
            .encode(world_core::job_content::rules_for(old.career)?)?;
        let new_career = new
            .career
            .encode(world_core::job_content::rules_for(new.career)?)?;
        if old_career[..4] != new_career[..4]
            || old_career[8..16] != new_career[8..16]
            || old_career[168..176] != new_career[168..176]
            || old.loot.encode()[..16] != new.loot.encode()[..16]
            || old.nation_mission.encode()[8..12] != new.nation_mission.encode()[8..12]
            || old.real_magic.party_enabled() != new.real_magic.party_enabled()
            || old.party_battle.tiered_magic() != new.party_battle.tiered_magic()
            || old.tactical.skills.enabled() != new.tactical.skills.enabled()
            || old.real_magic.control_enabled() != new.real_magic.control_enabled()
            || old.royal_mission.enabled() != new.royal_mission.enabled()
            || old.stars.enabled() != new.stars.enabled()
            || old.steal.enabled() != new.steal.enabled()
            || old.special.enabled() != new.special.enabled()
            || old.maat.enabled() != new.maat.enabled()
            || old.item_use.enabled() != new.item_use.enabled()
            || old.rank_seven.enabled() != new.rank_seven.enabled()
            || old.afflictions.enabled() != new.afflictions.enabled()
            || old.finale.enabled() != new.finale.enabled()
            || old.lightbringer.enabled() != new.lightbringer.enabled()
            || old.medicine.enabled() != new.medicine.enabled()
            || old.kazham.enabled() != new.kazham.enabled()
            || old.real_magic.additional_enabled() != new.real_magic.additional_enabled()
            || old.party_battle.additional_enabled() != new.party_battle.additional_enabled()
            || old.secret_weapon.enabled() != new.secret_weapon.enabled()
            || old.tactical.abilities.enabled() != new.tactical.abilities.enabled()
            || old.real_magic.support_enabled() != new.real_magic.support_enabled()
            || old.wallet.enabled() != new.wallet.enabled()
            || old.real_magic.expanded() != new.real_magic.expanded()
            || old.inventory.expanded() != new.inventory.expanded()
            || old.inventory.loadout.enabled() != new.inventory.loadout.enabled()
            || old.storage.enabled() != new.storage.enabled()
            || old.area_identity != new.area_identity
            || old.area_objective.identity() != new.area_objective.identity()
            || old.area_loot.identity() != new.area_loot.identity()
            || old.area_shop.identity() != new.area_shop.identity()
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Host-pinned identity and path. Commits compare revisions while holding an OS lock.
pub struct Store {
    path: PathBuf,
    profile: u64,
    race: world_core::attributes::Race,
}
/// Captured at explicit fresh entry; prevents that session overwriting a later save.
pub struct Restart {
    original: Option<Vec<u8>>,
    revision: u64,
    profile: u64,
    path: PathBuf,
}
impl Restart {
    pub(crate) fn requires_windurst_charge_capability(&self) -> bool {
        self.original
            .as_ref()
            .and_then(|bytes| Journal::decode(bytes).ok())
            .is_some_and(|journal| journal.windurst_charge_used())
    }
    /// Positively decoded history in these exact captured bytes. An invalid
    /// record is unknown, not asserted clean; explicit bounded corrupt-reset
    /// policy remains unchanged, and restart later compares every byte.
    pub(crate) fn requires_windurst_capability(&self) -> bool {
        self.original
            .as_ref()
            .and_then(|bytes| Journal::decode(bytes).ok())
            .is_some_and(|journal| journal.active().windurst_experiment.used())
    }
}
impl Store {
    pub fn new(root: &Path, profile: &Profile) -> Result<Self, String> {
        let race = profile.appearance.stat_race();
        let profile = profile_hash(profile)?;
        Ok(Self {
            path: root.join(format!("character-{profile:016x}.journeys")),
            profile,
            race,
        })
    }
    pub fn load(&self) -> Result<Option<Journal>, String> {
        let Some(bytes) = self.read_bytes()? else {
            return Ok(None);
        };
        let mut journal = Journal::decode(&bytes)?;
        if journal.profile != self.profile {
            return Err("Character journal belongs to a different profile.".into());
        }
        journal.validate_race_profile(self.race)?;
        // re831: the running call recasts kept beside these exact bytes.
        crate::trust_recasts::apply(&self.path, &bytes, journal.snapshots_mut());
        crate::quest_answers::apply(&self.path, &bytes, journal.snapshots_mut());
        crate::mission_progress::apply(&self.path, &bytes, journal.snapshots_mut());
        Ok(Some(journal))
    }
    pub fn adopt_bard(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Bard adoption".into());
        }
        let Some(next) = previous.adopt_bard(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_bard_tempo(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Bard tempo adoption".into());
        }
        let Some(next) = previous.adopt_bard_tempo(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_puppetmaster_gear_effects(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before PUP gear effects adoption".into());
        }
        let Some(next) = previous.adopt_puppetmaster_gear_effects(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_puppetmaster_auxiliary(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before PUP auxiliary adoption".into());
        }
        let Some(next) = previous.adopt_puppetmaster_auxiliary(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_puppetmaster_stringing(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Stringing adoption".into());
        }
        let Some(next) = previous.adopt_puppetmaster_stringing(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_puppetmaster_trial_source(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before proof adoption".into());
        }
        let Some(next) = previous.adopt_puppetmaster_trial_source(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_puppetmaster_toolkit(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Puppetmaster adoption".into());
        }
        let Some(next) = previous.adopt_puppetmaster_toolkit(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_puppetmaster_damage(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Puppetmaster adoption".into());
        }
        let Some(next) = previous.adopt_puppetmaster_damage(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_puppetmaster_circuits(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Puppetmaster adoption".into());
        }
        let Some(next) = previous.adopt_puppetmaster_circuits(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_puppetmaster_feedback(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Puppetmaster adoption".into());
        }
        let Some(next) = previous.adopt_puppetmaster_feedback(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_puppetmaster_triggers(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Puppetmaster adoption".into());
        }
        let Some(next) = previous.adopt_puppetmaster_triggers(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_puppetmaster_mechanics(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Puppetmaster adoption".into());
        }
        let Some(next) = previous.adopt_puppetmaster_mechanics(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_party_abilities(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        ready: bool,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before party ability adoption".into());
        }
        let Some(next) = previous.adopt_party_abilities(areas, ready)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_weapon_skills(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        ready: bool,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before weapon skill adoption".into());
        }
        let Some(next) = previous.adopt_weapon_skills(areas, ready)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_race_attributes(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        ready: bool,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before race attribute adoption".into());
        }
        let Some(next) = previous.adopt_race_attributes(areas, self.race, ready)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Explicit offline upgrade, derived from disk and checked against exact
    /// predecessor populations. The normal locked commit backs up before writing.
    pub fn migrate_encounters(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal.")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before migration.".into());
        }
        let Some(next) = previous.migrate_encounters(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Adopt FFXI-aligned campaign timing through the same locked, backed-up
    /// journal replacement used for encounter and population migrations.
    pub fn migrate_timing(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal.")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before timing migration.".into());
        }
        let Some(next) = previous.migrate_timing(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Backed-up adoption updates every visited record together, including
    /// local Steal claim identities. It never grants progression or inventory.
    pub fn adopt_stars(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Stars upgrade".into());
        }
        let Some(next) = previous.adopt_stars(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_item_use(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before item-use upgrade".into());
        }
        let Some(next) = previous.adopt_item_use(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_special(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before special ability upgrade".into());
        }
        let Some(next) = previous.adopt_special(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Adopt all sixteen new regional populations as one disk-derived CAS
    /// transaction. All eighty-four catalog entries and every visited record
    /// validate before the single backed-up publication. No content grants.
    pub fn upgrade_regions(
        &self,
        expected: u64,
        changes: &[crate::population_migration::Change<'_>],
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        use crate::population_migration::Expansion;
        use world_core::regional_content::{self as regional, RegionRole};
        regional::validate_definition()?;
        let regions = regional::regions()?;
        if changes.len() != 16
            || areas.len() != world_core::landscapes::working_catalog().len()
            || regions
                .iter()
                .filter(|r| r.role != RegionRole::Transit)
                .any(|region| {
                    changes
                        .iter()
                        .filter(|change| {
                            change.after.binding().area_ordinal == region.ordinal
                                && matches!(change.expansion, Some(Expansion::Regional { .. }))
                        })
                        .count()
                        != 1
                })
            || world_core::landscapes::working_catalog()
                .iter()
                .any(|verified| {
                    areas
                        .iter()
                        .filter(|area| {
                            area.binding().scene == verified.scene
                                && area.binding().area_ordinal == verified.area
                        })
                        .count()
                        != 1
                })
            || !regional::validate_catalog(areas)?
        {
            return Err("Regional upgrade requires all16 exact non-transit changes and the full84-area catalog; preserve save".into());
        }
        for change in changes {
            change.validate()?;
            if !areas.iter().any(|area| area == change.after) {
                return Err(
                    "Regional change differs from the complete catalog; preserve save".into(),
                );
            }
        }
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before regional upgrade".into());
        }
        // Validate every visit, including unrelated worlds and already-current
        // regions. Reject partial/future populations and paid active actions
        // before preparing a private copy or touching any disk file.
        for record in &previous.records {
            safe_departure(record)?;
            let area = areas
                .iter()
                .find(|area| area.binding().scene == record.zone)
                .ok_or("Regional catalog omits a visited area; preserve save")?;
            if let Some(change) = changes
                .iter()
                .find(|change| change.before.binding().scene == record.zone)
            {
                if record.area_identity == change.after.identity() {
                    change.validate_current(record.clone())?;
                } else if record.area_identity != change.before.identity() {
                    return Err("Unknown saved regional predecessor; preserve save".into());
                }
            } else if record.area_identity != area.identity() {
                return Err("Unrelated visited population changed; preserve save".into());
            }
        }
        let mut next = previous.clone();
        let mut changed = false;
        // Only visited predecessors being upgraded need policy adoption. A
        // current camp's minimally compatible pool is already valid and must
        // remain a true no-op. Project needed zero-grant policies across visits.
        let required_loot = changes
            .iter()
            .filter(|change| {
                previous
                    .record(change.before.binding().scene)
                    .is_some_and(|record| record.area_identity == change.before.identity())
            })
            .filter_map(|change| match change.expansion {
                Some(Expansion::Regional { loot, .. }) => loot,
                _ => None,
            })
            .collect::<Vec<_>>();
        for record in &mut next.records {
            let before = (record.loot, record.wallet);
            for def in &required_loot {
                record.loot = def.prepare_pool(record.loot, record.progression.wins)?;
            }
            if !required_loot.is_empty() {
                record.wallet = record.wallet.prepare();
            }
            changed |= before != (record.loot, record.wallet);
        }
        next.validate()?;
        for change in changes {
            if let Some(updated) = next.migrate_population(change)? {
                next = updated;
                changed = true;
            }
        }
        for record in &next.records {
            if let Some(change) = changes
                .iter()
                .find(|change| change.after.binding().scene == record.zone)
            {
                change.validate_current(record.clone())?;
            }
        }
        if !changed {
            return Ok(false);
        }
        next.revision = expected;
        next.next_revision()?;
        next.validate()?;
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// re749: grow every visited population by its zone's field spawns
    /// (`Expansion::FieldSpawns`), all records in memory first, then one
    /// revision with one exact predecessor backup. Records already current
    /// are validated and kept; an unknown predecessor or an unfinished paid
    /// action rejects without touching the save.
    pub fn upgrade_field_spawns(
        &self,
        expected: u64,
        changes: &[crate::population_migration::Change<'_>],
    ) -> Result<bool, String> {
        use crate::population_migration::Expansion;
        if changes
            .iter()
            .any(|c| !matches!(c.expansion, Some(Expansion::FieldSpawns)))
        {
            return Err("Field spawn upgrade takes only field spawn changes".into());
        }
        for (index, change) in changes.iter().enumerate() {
            change.validate()?;
            if changes[..index]
                .iter()
                .any(|c| c.before.binding().scene == change.before.binding().scene)
            {
                return Err("Duplicate field spawn change".into());
            }
        }
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before the field spawn upgrade".into());
        }
        for record in &previous.records {
            safe_field_growth(record)?;
            if let Some(change) = changes
                .iter()
                .find(|c| c.before.binding().scene == record.zone)
            {
                if record.area_identity == change.after.identity() {
                    change.validate_current(record.clone())?;
                } else if record.area_identity != change.before.identity() {
                    return Err("Unknown saved field predecessor; preserve save".into());
                }
            }
        }
        let mut next = previous.clone();
        let mut changed = false;
        for change in changes {
            if let Some(updated) = next.migrate_population(change)? {
                next = updated;
                changed = true;
            }
        }
        if !changed {
            return Ok(false);
        }
        next.revision = expected;
        next.next_revision()?;
        next.validate()?;
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Validate both additive populations and every visited record in memory,
    /// then publish one revision with one exact predecessor backup. A rejected
    /// later change cannot leave an earlier population partially upgraded.
    pub fn upgrade_rank_seven(
        &self,
        expected: u64,
        changes: &[crate::population_migration::Change<'_>],
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        use world_core::nation_mission::rank_seven as rank;
        if changes.len() != 2
            || [rank::WEST_RONFAURE, rank::HORLAIS]
                .into_iter()
                .any(|scene| {
                    changes
                        .iter()
                        .filter(|c| {
                            c.before.binding().scene == scene
                                && matches!(
                                    c.expansion,
                                    Some(crate::population_migration::Expansion::RankSeven)
                                )
                        })
                        .count()
                        != 1
                })
        {
            return Err(
                "Rank7 upgrade requires both exact population changes; preserve save".into(),
            );
        }
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before rank7 upgrade".into());
        }
        let mut next = previous.clone();
        let mut changed = false;
        for change in changes {
            if let Some(updated) = next.migrate_population(change)? {
                next = updated;
                changed = true;
            }
        }
        if let Some(updated) = next.adopt_rank_seven(areas)? {
            next = updated;
            changed = true;
        }
        if !changed {
            return Ok(false);
        }
        // The transformations above are private, validated intermediate values;
        // the disk transaction has exactly one observable revision.
        next.revision = expected;
        next.next_revision()?;
        next.validate()?;
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Three additive populations and every visited passage book are one
    /// backed-up transaction. An invalid later camp cannot leave a town or
    /// another visited world partially migrated.
    pub fn upgrade_kazham(
        &self,
        expected: u64,
        changes: &[crate::population_migration::Change<'_>],
        areas: &[world_core::area::Definition],
        graph: &crate::connections::Graph,
    ) -> Result<bool, String> {
        use crate::population_migration::Expansion;
        if changes.len() != 3
            || [143, 145, 246].into_iter().any(|ordinal| {
                changes
                    .iter()
                    .filter(|c| {
                        c.after.binding().area_ordinal == ordinal
                            && match ordinal {
                                246 => c.expansion.is_none(),
                                _ => matches!(c.expansion, Some(Expansion::KazhamKeyCamp)),
                            }
                    })
                    .count()
                    != 1
            })
        {
            return Err(
                "Kazham upgrade requires all three explicit town/camp predecessors; preserve save"
                    .into(),
            );
        }
        for change in changes {
            change.validate()?;
            if change.after.binding().area_ordinal == 246 {
                let added = change
                    .after
                    .actors()
                    .iter()
                    .filter(|a| change.before.actor(a.id).is_none())
                    .collect::<Vec<_>>();
                if added.len() != 1
                    || added[0].id != world_core::kazham::GUDDAL
                    || added[0].role != world_core::area::Role::Interactable
                {
                    return Err(
                        "Kazham town upgrade adds only its checked Guddal service; preserve save"
                            .into(),
                    );
                }
                world_core::kazham::validate_stop(change.after)?;
            }
            if !areas
                .iter()
                .any(|a| a.identity() == change.after.identity())
            {
                return Err(
                    "Kazham population change differs from the complete catalog; preserve save"
                        .into(),
                );
            }
        }
        world_core::kazham::validate_acquisition(areas)?;
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Kazham upgrade".into());
        }
        let mut next = previous.clone();
        let mut changed = false;
        for change in changes {
            if let Some(updated) = next.migrate_population(change)? {
                next = updated;
                changed = true;
            }
        }
        if let Some(updated) = next.adopt_kazham(areas, graph)? {
            next = updated;
            changed = true;
        }
        if !changed {
            return Ok(false);
        }
        next.revision = expected;
        next.next_revision()?;
        next.validate()?;
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Explicit, backed-up additive recovery adoption. Never grants a scroll,
    /// MP, progress, or a fresh cast channel.
    /// One atomic upgrade from rank8: exact predecessor backup, every visited
    /// book and additive supply binding; no grants, costs reset or pose changes.
    pub fn upgrade_fountain_recovery(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Fountain upgrade".into());
        }
        let Some(next) = previous.upgrade_fountain_recovery(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Explicit backed-up adoption across all visits. Population extensions and
    /// the complete access/acquisition graph must already be present; no pass,
    /// key, fare, gil, level or resources are granted by this migration.
    pub fn adopt_kazham(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        graph: &crate::connections::Graph,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Kazham upgrade".into());
        }
        let Some(next) = previous.adopt_kazham(areas, graph)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_additional(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before recovery upgrade".into());
        }
        let Some(next) = previous.adopt_additional(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_status_recovery(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Stona/Viruna upgrade".into());
        }
        let Some(next) = previous.adopt_status_recovery_sources(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_cursna(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Cursna upgrade".into());
        }
        let Some(next) = previous.adopt_cursna_sources(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Ordered upgrade for the Esuna/Erase/Sacrifice companion pack. The three
    /// scrolls are already sold, so no shop delta is supplied or required.
    pub fn adopt_status_cleanse(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before the cleanse upgrade".into());
        }
        let Some(next) = previous.adopt_status_cleanse_sources(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_damage_recovery(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before recovery upgrade".into());
        }
        let Some(next) = previous.adopt_recovery_sources(areas, before, after, true)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Exact backed-up supplier expansion; no stock, resource or timer grants.
    pub fn adopt_elemental_area_supplies(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before elemental area upgrade".into());
        }
        let Some(next) = previous.adopt_elemental_area_supplies(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_complete_magic_supplies(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before complete magic upgrade".into());
        }
        let Some(next) = previous.adopt_complete_magic_supplies(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_remedy_supplies(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before remedy upgrade".into());
        }
        let Some(next) = previous.adopt_remedy_supplies(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Exact backed-up additive supplier expansion; preserves prices and resources.
    pub fn adopt_stoneskin_supplies(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before stoneskin upgrade".into());
        }
        let Some(next) = previous.adopt_stoneskin_supplies(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Explicit backed-up melee policy adoption across exact visited populations.
    pub fn adopt_physical(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before melee adoption".into());
        }
        let Some(next) = previous.adopt_physical(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Explicit expanded skill adoption across every exact visited population.
    pub fn adopt_combat_skill_extension(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before combat skill adoption".into());
        }
        let Some(next) = previous.adopt_combat_skill_extension(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Supplier-only additive upgrade after explicit skill adoption.
    pub fn adopt_combat_family_supplies(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before combat family supplies".into());
        }
        let Some(next) = previous.adopt_combat_family_supplies(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// One atomic backed-up transaction for skills and the complete weapon supply.
    pub fn adopt_combat_families(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before combat family upgrade".into());
        }
        let Some(next) = previous.adopt_combat_families(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Explicit defensive skill adoption across every exact visited population.
    pub fn adopt_defensive_skills(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before defensive skill adoption".into());
        }
        let Some(next) = previous.adopt_defensive_skills(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Supplier-only additive upgrade after explicit skill adoption.
    pub fn adopt_shield_supplies(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before defense supplies".into());
        }
        let Some(next) = previous.adopt_shield_supplies(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// One atomic backed-up transaction for skills and the complete weapon supply.
    pub fn adopt_defenses(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before defense upgrade".into());
        }
        let Some(next) = previous.adopt_defenses(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Explicit ranged skill adoption across every exact visited population.
    pub fn adopt_ranged_skills(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before ranged skill adoption".into());
        }
        let Some(next) = previous.adopt_ranged_skills(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Supplier-only additive upgrade after explicit skill adoption.
    pub fn adopt_ranged_supplies(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before ranged supplies".into());
        }
        let Some(next) = previous.adopt_ranged_supplies(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// One atomic backed-up transaction for skills and the complete weapon supply.
    pub fn adopt_ranged(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before ranged upgrade".into());
        }
        let Some(next) = previous.adopt_ranged(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Exact additive leveling supplies at both existing suppliers. No gear grants.
    pub fn adopt_progression_supplies(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &[world_core::area_shop::Definition],
        after: &[world_core::area_shop::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before progression supply upgrade".into());
        }
        let Some(next) = previous.adopt_progression_supplies(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Exact backed-up additive level 70-75 stock at both existing suppliers.
    /// It buys items; it grants no gear, levels or gil.
    pub fn adopt_wave_b_supplies(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &[world_core::area_shop::Definition],
        after: &[world_core::area_shop::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Wave B supply upgrade".into());
        }
        let Some(next) = previous.adopt_wave_b_supplies(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_endgame_supplies(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &[world_core::area_shop::Definition],
        after: &[world_core::area_shop::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before endgame supply upgrade".into());
        }
        let Some(next) = previous.adopt_endgame_supplies(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Exact backed-up additive stat-gear supply upgrade across all visited areas.
    pub fn adopt_attribute_supplies(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before attributes upgrade".into());
        }
        let Some(next) = previous.adopt_attribute_supplies(areas, before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Adopts only the mission book, atomically across every visited world.
    /// It grants no stages, rewards, levels, resources or encounter resets.
    pub fn adopt_fountain(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Fountain adoption".into());
        }
        let Some(next) = previous.adopt_fountain(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Enables the Lightbringer encounter record only after an external pack
    /// validator has checked the complete authored actors, exits and rules.
    /// Every visited population must match exactly; no quest progress/resources
    /// are granted. The locked commit preserves the exact predecessor journal.
    pub fn adopt_lightbringer(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Lightbringer adoption".into());
        }
        let Some(next) = previous.adopt_lightbringer(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Atomically migrates any additive Chateau population and adopts
    /// Lightbringer across every visited area in one backed-up journal commit.
    pub fn upgrade_lightbringer(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
        population: Option<&crate::population_migration::Change<'_>>,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before Lightbringer upgrade".into());
        }
        let Some(next) = previous.upgrade_lightbringer(areas, population)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_rank_seven(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before rank7 upgrade".into());
        }
        let Some(next) = previous.adopt_rank_seven(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_royal(
        &self,
        expected: u64,
        areas: &[world_core::area::Definition],
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before royal mission upgrade".into());
        }
        let Some(next) = previous.adopt_royal(areas)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_control(
        &self,
        expected: u64,
        area: &world_core::area::Definition,
        shop: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before control magic upgrade".into());
        }
        let Some(next) = previous.adopt_control(area, shop)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_abilities(&self, expected: u64) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before job ability upgrade".into());
        }
        let Some(next) = previous.adopt_abilities()? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_support(
        &self,
        expected: u64,
        shop: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before support magic migration".into());
        }
        let Some(next) = previous.adopt_support(shop)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_melee(&self, expected: u64) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before melee upgrade".into());
        }
        let Some(next) = previous.adopt_melee()? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_companion_magic(&self, expected: u64) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before companion toolkit migration".into());
        }
        let Some(next) = previous.adopt_companion_magic()? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_party_magic(
        &self,
        expected: u64,
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before party magic migration".into());
        }
        let Some(next) = previous.adopt_party_magic(before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_magic(
        &self,
        expected: u64,
        shop: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before magic migration".into());
        }
        let Some(next) = previous.adopt_magic(shop)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    pub fn adopt_equipment(
        &self,
        expected: u64,
        before: &world_core::area_shop::Definition,
        after: &world_core::area_shop::Definition,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before equipment migration".into());
        }
        let Some(next) = previous.adopt_equipment(before, after)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Capacity-only, backed-up migration, safe even for an active encounter.
    /// Every visited record is validated before the locked disk replacement.
    pub fn expand_inventory(&self, expected: u64) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal.")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before inventory migration.".into());
        }
        let Some(next) = previous.expand_inventory()? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Extend every saved campaign career at safe checkpoints. Commit backs up
    /// the exact predecessor journal before publishing the new rules identity.
    pub fn migrate_progression(&self, expected: u64) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal.")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before progression migration.".into());
        }
        let Some(next) = previous.migrate_progression()? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Disk-derived, additive population migration. The locked commit preserves an exact
    /// predecessor backup; callers cannot supply replacement character state.
    pub fn migrate_population(
        &self,
        expected: u64,
        change: &crate::population_migration::Change<'_>,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal.")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before migration.".into());
        }
        let Some(next) = previous.migrate_population(change)? else {
            return Ok(false);
        };
        self.commit(Some(expected), &next)?;
        Ok(true)
    }
    /// Move every record of this character saved in an area of the previous
    /// build to the same area of a build made from a patched install
    /// (`crate::source_rebase`), after an exact backup of the journal
    /// (`<journal>.before-migration-r<revision>-<hash>.bak`). `Ok(false)`:
    /// no journal, or no record of a changed area. On refusal the journal is
    /// left exactly as it was.
    pub fn rebase_sources(
        &self,
        changes: &[crate::source_rebase::Change<'_>],
    ) -> Result<bool, String> {
        let Some(previous) = self.load()? else {
            return Ok(false);
        };
        let Some(next) = previous.rebase_sources(changes)? else {
            return Ok(false);
        };
        let original = self.read_bytes()?.ok_or("No saved campaign journal.")?;
        self.backup_migration(previous.revision(), &original)?;
        self.commit(Some(previous.revision()), &next)?;
        Ok(true)
    }
    /// [`Self::rebase_sources`] without writing anything: whether it would
    /// move a record (`Ok(true)`), find nothing to move, or refuse.
    pub fn check_rebase(
        &self,
        changes: &[crate::source_rebase::Change<'_>],
    ) -> Result<bool, String> {
        let Some(previous) = self.load()? else {
            return Ok(false);
        };
        Ok(previous.rebase_sources(changes)?.is_some())
    }
    /// An explicit terrain correction retains earned character/world rewards and
    /// relocates saved poses to the checked entry; unknown predecessors reject.
    pub fn migrate_landscape(
        &self,
        expected: u64,
        change: &crate::landscape_migration::Change<'_>,
    ) -> Result<bool, String> {
        let previous = self.load()?.ok_or("No saved campaign journal.")?;
        if previous.revision() != expected {
            return Err("Campaign changed; reload before landscape correction.".into());
        }
        let Some(next) = previous.migrate_landscape(change)? else {
            return Ok(false);
        };
        self.commit_checked(Some(expected), &next, true)?;
        Ok(true)
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
    fn read_bytes(&self) -> Result<Option<Vec<u8>>, String> {
        let file = match File::open(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("Read character journal: {e}")),
        };
        let mut bytes = Vec::new();
        file.take(crate::presentation::wrapper_max(MIXED_MAX_BYTES) as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > crate::presentation::wrapper_max(MIXED_MAX_BYTES) {
            return Err("Character journal exceeds the supported size.".into());
        }
        Ok(Some(bytes))
    }
    /// Explicit fresh entry may replace a bounded corrupt record when later saved.
    /// Merely selecting fresh never writes or deletes the previous journey.
    pub fn begin_restart(&self) -> Result<Restart, String> {
        let original = self.read_bytes()?;
        if let Some(journal) = original.as_ref().and_then(|b| Journal::decode(b).ok()) {
            journal.validate_race_profile(self.race)?;
        }
        let previous = original
            .as_ref()
            .and_then(|b| Journal::decode(b).ok())
            .filter(|j| j.profile == self.profile)
            .map_or(0, |j| j.revision);
        Ok(Restart {
            original,
            revision: previous
                .checked_add(1)
                .ok_or("Journal revision exhausted.")?,
            profile: self.profile,
            path: self.path.clone(),
        })
    }
    pub fn restart(&self, ticket: &Restart, candidate: &Journal) -> Result<Journal, String> {
        if candidate.profile != self.profile
            || ticket.profile != self.profile
            || ticket.path != self.path
        {
            return Err("Restart belongs to another character.".into());
        }
        candidate.validate_race_profile(self.race)?;
        if ticket
            .original
            .as_ref()
            .and_then(|b| Journal::decode(b).ok())
            .is_some_and(|j| {
                j.active().party_abilities.enabled()
                    && !candidate.active().party_abilities.enabled()
            })
        {
            return Err("Fresh restart cannot remove the adopted party ability policy".into());
        }
        if ticket
            .original
            .as_ref()
            .and_then(|b| Journal::decode(b).ok())
            .is_some_and(|j| {
                j.active().weapon_skills.enabled() && !candidate.active().weapon_skills.enabled()
            })
        {
            return Err("Fresh restart cannot remove the adopted weapon skill policy".into());
        }
        let mut next = candidate.clone();
        next.revision = ticket.revision;
        let bytes = next.encode()?;
        fs::create_dir_all(self.path.parent().ok_or("Journal has no parent")?)
            .map_err(|e| e.to_string())?;
        let _lock = lock(&self.path.with_extension("journeys.lock"))?;
        if self.read_bytes()? != ticket.original {
            return Err(
                "Character journal changed after fresh entry; restart or continue again.".into(),
            );
        }
        // The journey being replaced is kept, byte for byte. It may be one
        // this build cannot read (saved by a newer build that shares the
        // saves folder), and then a fresh entry is the only way in.
        if let Some(original) = &ticket.original {
            Self::write_backup(
                &self.path.with_extension(format!(
                    "journeys.before-restart-{:016x}.bak",
                    fingerprint(original)
                )),
                original,
            )?;
        }
        crate::trust_recasts::write(&self.path, &bytes, next.snapshots());
        crate::quest_answers::write(&self.path, &bytes, next.snapshots());
        crate::mission_progress::write(&self.path, &bytes, next.snapshots());
        SaveStore {
            zone: 0,
            path: self.path.clone(),
        }
        .replace_with(|file| file.write_all(&bytes))?;
        Ok(next)
    }
    pub fn commit(&self, expected: Option<u64>, journal: &Journal) -> Result<(), String> {
        self.commit_checked(expected, journal, false)
    }
    fn commit_checked(
        &self,
        expected: Option<u64>,
        journal: &Journal,
        landscape_correction: bool,
    ) -> Result<(), String> {
        journal.validate_race_profile(self.race)?;
        let bytes = journal.encode()?;
        // Never replace a readable file with one the reader refuses.
        Journal::decode(&bytes).map_err(|e| format!("The save would not read back: {e}"))?;
        if journal.profile != self.profile
            || journal.revision
                != expected
                    .map_or(Some(1), |n| n.checked_add(1))
                    .ok_or("Journal revision exhausted.")?
        {
            return Err("Character journal identity/revision does not match commit.".into());
        }
        fs::create_dir_all(self.path.parent().ok_or("Journal has no parent")?)
            .map_err(|e| e.to_string())?;
        let _lock = lock(&self.path.with_extension("journeys.lock"))?;
        let previous_bytes = self.read_bytes()?;
        let previous = previous_bytes
            .as_ref()
            .map(|b| Journal::decode(b))
            .transpose()?;
        if previous.as_ref().map(Journal::revision) != expected
            || previous.as_ref().is_some_and(|j| j.profile != self.profile)
        {
            return Err("Character journal changed; reload before saving.".into());
        }
        if let (Some(previous), Some(original)) = (&previous, &previous_bytes) {
            previous.validate_race_profile(self.race)?;
            if !journal
                .active_ref()
                .windurst_charge
                .retains_history(previous.active_ref().windurst_charge)
            {
                return Err("Committed Windurst orb history cannot regress; preserve save".into());
            }
            if !journal
                .active_ref()
                .warp_book
                .retains_history(previous.active_ref().warp_book)
            {
                return Err(
                    "Committed teleport registrations cannot regress; preserve save".into(),
                );
            }
            if !journal
                .active_ref()
                .wotg
                .retains_history(previous.active_ref().wotg)
            {
                return Err(
                    "Committed Wings of the Goddess progress cannot regress; preserve save".into(),
                );
            }
            if !journal
                .active_ref()
                .abyssea
                .retains_history(previous.active_ref().abyssea)
            {
                return Err("Committed Abyssea progress cannot regress; preserve save".into());
            }
            if !journal
                .active_ref()
                .soa
                .retains_history(previous.active_ref().soa)
            {
                return Err(
                    "Committed Seekers of Adoulin progress cannot regress; preserve save".into(),
                );
            }
            if !journal
                .active_ref()
                .trust
                .retains_history(previous.active_ref().trust)
            {
                return Err("Committed Trust progress cannot regress; preserve save".into());
            }
            if let Some(before) = previous.active_instance() {
                if let Some(after) = journal.active_instance() {
                    validate_instance_checkpoint(before, after.clone())?;
                } else {
                    let binding = before
                        .puppetmaster_instance
                        .binding()
                        .ok_or("Missing committed instance binding")?;
                    let after = journal.active();
                    let mut expected_career =
                        world_core::puppetmaster_trial_runtime_context::project_career(
                            before.career,
                            after.puppetmaster_trial,
                            after.puppetmaster_instance,
                        )?;
                    expected_career.observe_support_zone();
                    if after.zone != binding.return_scene
                        || after.area_identity != binding.return_population
                        || after.puppetmaster_instance.active()
                        || after.puppetmaster_trial.progress.inside()
                        || after.puppetmaster_trial.progress.running()
                        || after.puppetmaster_trial.progress.attempts()
                            != before.puppetmaster_trial.progress.attempts()
                        || after.puppetmaster_trial.progress.elapsed()
                            < before.puppetmaster_trial.progress.elapsed()
                        || after.puppetmaster_trial.progress.completed()
                            != before.puppetmaster_trial.progress.completed()
                        || after.puppetmaster_trial.progress.phase()
                            == world_core::puppetmaster_trial::progress::Phase::Invited
                        || after.stars != before.stars
                        || after.career != expected_career
                    {
                        return Err("Committed instance must leave to its checked terminal return without granting progress".into());
                    }
                }
            }
            if previous.active().party_abilities.enabled()
                && !journal.active().party_abilities.enabled()
            {
                return Err("Committed party ability policy cannot be removed".into());
            }
            if previous.active().party_abilities.enabled()
                != journal.active().party_abilities.enabled()
            {
                safe_departure(&journal.active())?;
                if journal.active().projectile.busy() || !journal.active().enmity.is_empty() {
                    return Err("Finish combat and projectile before party ability adoption".into());
                }
            }

            if previous.active().weapon_skills.enabled()
                && previous.active().weapon_skills != journal.active().weapon_skills
            {
                return Err("Committed weapon skill policy cannot be removed or changed".into());
            }
            if previous.active().weapon_skills != journal.active().weapon_skills {
                safe_departure(&journal.active())?;
                if journal.active().projectile.busy() {
                    return Err("Finish projectile before weapon skill adoption".into());
                }
            }

            if previous.active().party_battle.race_attributes.enabled()
                && previous.active().party_battle.race_attributes
                    != journal.active().party_battle.race_attributes
            {
                return Err("Committed race attributes cannot be removed or changed".into());
            }
            if previous.active().party_battle.race_attributes
                != journal.active().party_battle.race_attributes
            {
                safe_departure(&previous.active())?;
                if previous.active().projectile.busy() {
                    return Err("Finish projectile before race attribute adoption".into());
                }
            }
            if previous.active().party_battle.traits.enabled()
                && !journal.active().party_battle.traits.enabled()
            {
                return Err("Committed job traits cannot be removed".into());
            }
            if previous.active().party_battle.traits != journal.active().party_battle.traits {
                safe_departure(&previous.active())?;
                if previous.active().projectile.busy() {
                    return Err("Finish projectile before job trait adoption".into());
                }
            }
            if previous.active().party_battle.traits_extra.enabled()
                && !journal.active().party_battle.traits_extra.enabled()
            {
                return Err("Committed job traits extra cannot be removed".into());
            }
            if previous.active().party_battle.traits_extra
                != journal.active().party_battle.traits_extra
            {
                safe_departure(&previous.active())?;
                if previous.active().projectile.busy() {
                    return Err("Finish projectile before job trait extra adoption".into());
                }
            }
            if previous.active().thf.enabled() && !journal.active().thf.enabled() {
                return Err("Committed THF toolkit cannot be removed".into());
            }
            if previous.active().thf != journal.active().thf {
                safe_departure(&previous.active())?;
                if previous.active().projectile.busy() {
                    return Err("Finish projectile before THF toolkit adoption".into());
                }
            }
            if previous.active().support_abilities.enabled()
                && !journal.active().support_abilities.enabled()
            {
                return Err("Committed support abilities cannot be removed".into());
            }
            if previous.active().support_abilities != journal.active().support_abilities {
                safe_departure(&previous.active())?;
                if previous.active().projectile.busy() {
                    return Err("Finish projectile before support ability adoption".into());
                }
            }
            for before in &previous.records {
                if before.ambient.used()
                    && journal
                        .record(before.zone)
                        .is_none_or(|after| ambient_history_regressed(before, after))
                {
                    return Err(
                        "Committed ambient world history cannot be removed or rebound".into(),
                    );
                }
                if journal
                    .record(before.zone)
                    .is_some_and(|after| bard_regressed(before, after))
                {
                    return Err("Committed visited Bard knowledge, skills or allocator counters cannot regress".into());
                }
                if journal.record(before.zone).is_some_and(|after| {
                    before.puppetmaster_auxiliary.adopted()
                        && !after.puppetmaster_auxiliary.adopted()
                        || before.puppetmaster_gear_effects.adopted()
                            && !after.puppetmaster_gear_effects.adopted()
                        || puppetmaster_stringing_regressed(before, after)
                }) {
                    return Err(
                        "Committed visited Puppetmaster policy/history cannot regress".into(),
                    );
                }
            }
            if bard_regressed(&previous.active(), &journal.active()) {
                return Err("Committed Bard knowledge, skills, adoption or allocator counters cannot regress".into());
            }
            if previous.active().puppetmaster_gear_effects.adopted()
                && !journal.active().puppetmaster_gear_effects.adopted()
            {
                return Err("Committed PUP gear effects adoption cannot regress".into());
            }
            if previous.active().puppetmaster_auxiliary.adopted()
                && !journal.active().puppetmaster_auxiliary.adopted()
            {
                return Err("Committed PUP auxiliary adoption cannot regress".into());
            }
            if puppetmaster_stringing_regressed(&previous.active(), &journal.active()) {
                return Err("Committed Stringing history or issue serial cannot regress".into());
            }
            if puppetmaster_source_regressed(&previous.active(), &journal.active()) {
                return Err("Committed Puppetmaster source adoption, proof or lifetime counters cannot regress".into());
            }
            if previous.active().puppetmaster_toolkit.adopted()
                && !journal.active().puppetmaster_toolkit.adopted()
            {
                return Err("Committed Puppetmaster toolkit cannot be removed".into());
            }
            if previous.active().puppetmaster_damage.adopted()
                && !journal.active().puppetmaster_damage.adopted()
            {
                return Err("Committed Puppetmaster damage cannot be removed".into());
            }
            if previous.active().puppetmaster_circuits.adopted()
                && !journal.active().puppetmaster_circuits.adopted()
            {
                return Err("Committed Puppetmaster circuits cannot be removed".into());
            }
            if previous.active().puppetmaster_feedback.adopted()
                && !journal.active().puppetmaster_feedback.adopted()
            {
                return Err("Committed Puppetmaster feedback cannot be removed".into());
            }
            if previous.active().puppetmaster_triggers.adopted()
                && !journal.active().puppetmaster_triggers.adopted()
            {
                return Err("Committed Puppetmaster triggers cannot be removed".into());
            }
            if previous.active().puppetmaster_effects.adopted()
                && !journal.active().puppetmaster_effects.adopted()
            {
                return Err("Committed Puppetmaster mechanics cannot be removed".into());
            }
            if previous.active().mnk_toolkit.enabled() && !journal.active().mnk_toolkit.enabled() {
                return Err("Committed MNK toolkit cannot be removed".into());
            }
            if previous.active().mnk_toolkit != journal.active().mnk_toolkit {
                safe_departure(&previous.active())?;
                if previous.active().projectile.busy() {
                    return Err("Finish projectile before MNK toolkit adoption".into());
                }
            }
            if previous.active().merits != journal.active().merits
                && !retail_merit_adoption(&previous.active().merits, &journal.active().merits)
            {
                safe_departure(&previous.active())?;
                if previous.active().projectile.busy() {
                    return Err("Finish projectile before a merit change".into());
                }
            }
            if previous.active().artifacts != journal.active().artifacts {
                safe_departure(&previous.active())?;
                if previous.active().projectile.busy() {
                    return Err("Finish projectile before an artifact claim".into());
                }
            }
            if previous.active().weapon_skill_unlocks != journal.active().weapon_skill_unlocks {
                safe_departure(&previous.active())?;
                if previous.active().projectile.busy() {
                    return Err("Finish projectile before learning a quested weapon skill".into());
                }
            }
            if previous.active().merit_weapon_skills.adopted()
                && !journal.active().merit_weapon_skills.adopted()
            {
                return Err("Committed merit weapon skills cannot be removed".into());
            }
            if previous.active().merit_weapon_skills != journal.active().merit_weapon_skills {
                safe_departure(&previous.active())?;
                if previous.active().projectile.busy() {
                    return Err("Finish projectile before merit weapon skill adoption".into());
                }
            }
            if migration_required(previous, journal, landscape_correction)?
                || original[8..12] != bytes[8..12]
            {
                self.backup_migration(previous.revision, original)?;
            }
        }
        crate::trust_recasts::write(&self.path, &bytes, journal.snapshots());
        crate::quest_answers::write(&self.path, &bytes, journal.snapshots());
        crate::mission_progress::write(&self.path, &bytes, journal.snapshots());
        SaveStore {
            zone: 0,
            path: self.path.clone(),
        }
        .replace_with(|file| file.write_all(&bytes))
    }
    /// re875: an exact, synced copy of this journal at `revision` before
    /// another character's Party window first changes its equipment this
    /// session (`<journal>.before-companion-equipment-r<revision>-<id>.bak`,
    /// as the migration backups). Refuses when the journal is no longer at
    /// `revision`.
    pub(crate) fn backup_before_companion_change(&self, revision: u64) -> Result<(), String> {
        let original = self.read_bytes()?.ok_or("No saved campaign journal")?;
        if Journal::decode(&original)?.revision != revision {
            return Err("Character journal changed; reload before saving.".into());
        }
        let path = self.path.with_extension(format!(
            "journeys.before-companion-equipment-r{revision}-{:016x}.bak",
            fingerprint(&original)
        ));
        Self::write_backup(&path, &original)?;
        sync_directory(self.path.parent().ok_or("Journal has no parent")?)
            .map_err(|e| format!("Sync companion backup directory: {e}"))
    }
    fn write_backup(path: &Path, original: &[u8]) -> Result<(), String> {
        use std::fs::OpenOptions;
        match OpenOptions::new().write(true).create_new(true).open(path) {
            Ok(mut file) => file
                .write_all(original)
                .and_then(|_| file.sync_all())
                .map_err(|e| format!("Backup failed; original save retained: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let mut bytes = Vec::new();
                File::open(path)
                    .and_then(|f| {
                        f.take(crate::presentation::wrapper_max(MIXED_MAX_BYTES) as u64 + 1)
                            .read_to_end(&mut bytes)
                    })
                    .map_err(|e| format!("Read backup: {e}"))?;
                if bytes != original {
                    return Err("Existing backup differs; original save retained.".into());
                }
                Ok(())
            }
            Err(e) => Err(format!("Create backup; original save retained: {e}")),
        }
    }
    /// Exclusive, synced copy before publishing changed content/codec bindings.
    /// A failed or conflicting backup leaves the live journal byte-for-byte intact.
    fn backup_migration(&self, revision: u64, original: &[u8]) -> Result<(), String> {
        use std::fs::OpenOptions;
        let path = self.path.with_extension(format!(
            "journeys.before-migration-r{revision}-{:016x}.bak",
            fingerprint(original)
        ));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                file.write_all(original)
                    .and_then(|_| file.sync_all())
                    .map_err(|e| format!("Migration backup failed; original save retained: {e}"))?;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let mut bytes = Vec::new();
                File::open(&path)
                    .and_then(|f| {
                        f.take(crate::presentation::wrapper_max(MIXED_MAX_BYTES) as u64 + 1)
                            .read_to_end(&mut bytes)
                    })
                    .map_err(|e| format!("Read migration backup: {e}"))?;
                if bytes != original {
                    return Err("Existing migration backup differs; original save retained.".into());
                }
            }
            Err(e) => {
                return Err(format!(
                    "Create migration backup; original save retained: {e}"
                ));
            }
        }
        sync_directory(self.path.parent().ok_or("Journal has no parent")?)
            .map_err(|e| format!("Sync migration backup directory: {e}"))
    }
}

/// Makes a directory's new entries durable. Unix syncs the directory; on
/// Windows a directory cannot be opened as a file for flushing, and NTFS
/// journals the entry itself, so there is nothing to do.
pub(crate) fn sync_directory(directory: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        File::open(directory).and_then(|directory| directory.sync_all())
    }
    #[cfg(not(unix))]
    {
        let _ = directory;
        Ok(())
    }
}
/// An exclusive lock on a lock file, held for as long as the guard lives.
/// Closing the file releases it, including after process failure, so a lock
/// file is never unlinked: another process may already have it open to lock.
pub(crate) struct Lock {
    _file: File,
}
impl Drop for Lock {
    fn drop(&mut self) {
        // A concurrent fork can briefly inherit this open description before
        // exec closes it. Release our lock explicitly rather than waiting for
        // that unrelated child to close its inherited descriptor.
        let _ = self._file.unlock();
    }
}
/// The commit lock: an exclusive, nonblocking whole-file lock on `path`
/// (`flock` on Linux, `LockFileEx` on Windows), created when absent.
/// The revision a journal's bytes say, unchecked.
pub(crate) fn revision_of(bytes: &[u8]) -> Option<u64> {
    let rev = bytes.get(24..32)?.try_into().ok()?;
    (&bytes[..8] == MAGIC).then_some(u64::from_le_bytes(rev))
}
pub(crate) fn lock(path: &Path) -> Result<Lock, String> {
    use std::fs::OpenOptions;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(|e| e.to_string())?;
    file.try_lock()
        .map_err(|e| format!("Character storage is busy: {e}"))?;
    Ok(Lock { _file: file })
}
/// re875: an open-file-description write lock on byte 1 of `path` (the
/// journal's existing `.journeys.lock`), held for as long as the returned
/// guard lives. It never interacts with the whole-file `flock` the commits
/// take (Linux keeps the two kinds apart), is not dropped when another
/// descriptor of the file closes, and two holders conflict even within one
/// process. `create`: create the lock file when it does not exist yet (else
/// that is an error and nothing is created).
#[cfg(unix)]
pub(crate) fn session_lock(path: &Path, create: bool) -> Result<Lock, String> {
    use std::{fs::OpenOptions, os::fd::AsRawFd};
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(create)
        .truncate(false)
        .open(path)
        .map_err(|e| e.to_string())?;
    // SAFETY: a zeroed `struct flock` is a valid argument once its fields
    // are set; the descriptor is live and owned by the returned guard.
    let mut range: libc::flock = unsafe { std::mem::zeroed() };
    range.l_type = libc::F_WRLCK as _;
    range.l_whence = libc::SEEK_SET as _;
    range.l_start = 1;
    range.l_len = 1;
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_OFD_SETLK, &range) } != 0 {
        return Err(format!(
            "Character is in use: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(Lock { _file: file })
}
/// The session lock where byte-range and whole-file locks are one kind
/// (Windows `LockFileEx`: the commit lock spans every byte, so a range of
/// the same file would conflict with it): an exclusive whole-file lock on
/// the companion `.journeys.session.lock` beside `path`, with the same
/// guard semantics. Without `create`, `path` must already exist and
/// nothing is created when it does not.
#[cfg(not(unix))]
pub(crate) fn session_lock(path: &Path, create: bool) -> Result<Lock, String> {
    use std::fs::OpenOptions;
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(create)
        .truncate(false)
        .open(path)
        .map_err(|e| e.to_string())?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension("session.lock"))
        .map_err(|e| e.to_string())?;
    file.try_lock()
        .map_err(|e| format!("Character is in use: {e}"))?;
    Ok(Lock { _file: file })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wave_b_supplies_upgrade_backs_up_both_shops_atomically_without_character_grants() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_shop::{Binding as ShopBinding, Definition as Shop},
            wave_b_supplies as supply,
        };
        let template = crate::save::tests::wave_a_extended_support_sample();
        let mut areas = Vec::new();
        let mut before = Vec::new();
        let mut after = Vec::new();
        let mut records = Vec::new();
        for (actor, ordinal) in supply::SUPPLIERS {
            let scene = world_core::landscapes::VERIFIED
                .iter()
                .find(|landscape| landscape.area == ordinal)
                .unwrap()
                .scene;
            let area = Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: ordinal,
                    entity_slot: 6720 + u32::from(ordinal),
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: actor,
                    source_row: 1,
                    name: if ordinal == 244 {
                        "Coumuna"
                    } else {
                        "Graegham"
                    }
                    .into(),
                    role: Role::Interactable,
                    home: glam::Vec3::ZERO,
                    radius: 0.3,
                    height: 1.8,
                }],
                glam::Vec3::new(2., 0., 0.),
            )
            .unwrap();
            let old = Shop::new(&area, actor, supply::predecessor_stock(actor).unwrap()).unwrap();
            let new = supply::extend_shop(&area, &old).unwrap();
            let mut record = template.clone();
            record.zone = scene;
            record.position = [2., 0., 0.];
            record.area_identity = area.identity();
            record.area_combat = world_core::area_combat::Population::new(&area);
            record.area_motion =
                world_core::area_motion::Motion::from_population(&area, &record.area_combat, None);
            record.steal_claims = if record.steal.enabled() {
                world_core::steal::Claims::new(&area)
            } else {
                Default::default()
            };
            record.wallet = record.wallet.prepare();
            record.area_shop = ShopBinding::new(&old);
            record.validate().unwrap();
            records.push(record.clone());
            before.push(old);
            after.push(new);
            areas.push(area);
        }
        let mut old = Journal::new(&profile(), records[0].clone()).unwrap();
        old.upsert(records[1].clone()).unwrap();
        let original = old.encode().unwrap();
        let root = std::env::temp_dir().join(format!("ffxi-wave-b-stock-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &old).unwrap();
        assert!(store
            .adopt_wave_b_supplies(0, &areas, &before, &after)
            .is_err());
        assert!(store
            .adopt_wave_b_supplies(1, &areas[..1], &before, &after)
            .is_err());
        let mut duplicate = areas.clone();
        duplicate.push(areas[0].clone());
        assert!(store
            .adopt_wave_b_supplies(1, &duplicate, &before, &after)
            .is_err());
        assert!(store
            .adopt_wave_b_supplies(1, &areas, &before[..1], &after)
            .is_err());
        assert!(store
            .adopt_wave_b_supplies(1, &areas, &before, &after[..1])
            .is_err());
        let mut incomplete = after.clone();
        let mut offers = incomplete[0].offers().to_vec();
        offers.pop();
        incomplete[0] = Shop::new(&areas[0], before[0].actor(), offers).unwrap();
        assert!(store
            .adopt_wave_b_supplies(1, &areas, &before, &incomplete)
            .is_err());
        let mut repriced = after.clone();
        let mut offers = repriced[1].offers().to_vec();
        offers[0].buy += 1;
        repriced[1] = Shop::new(&areas[1], before[1].actor(), offers).unwrap();
        assert!(store
            .adopt_wave_b_supplies(1, &areas, &before, &repriced)
            .is_err());
        assert_eq!(
            fs::read(store.path()).unwrap(),
            original,
            "all refusals preserve the exact old journal"
        );
        assert!(store
            .adopt_wave_b_supplies(1, &areas, &before, &after)
            .unwrap());
        let upgraded = store.load().unwrap().unwrap();
        assert_eq!(upgraded.revision(), 2);
        for record in upgraded.visited_worlds() {
            let mut expected = (old.record(record.zone).unwrap()).clone();
            let shop = after
                .iter()
                .find(|shop| shop.population() == record.area_identity)
                .unwrap();
            expected.area_shop = ShopBinding::new(shop);
            assert_eq!(
                record.clone(),
                expected.clone(),
                "supply upgrade changes only the shop binding"
            );
        }
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        let current_bytes = fs::read(store.path()).unwrap();
        assert!(!store
            .adopt_wave_b_supplies(2, &areas, &before, &after)
            .unwrap());
        assert_eq!(fs::read(store.path()).unwrap(), current_bytes);
        assert!(store
            .adopt_wave_b_supplies(1, &areas, &before, &after)
            .is_err());
        let (_, paid) = crate::save::tests::ranged_projectile_samples();
        let paid_journal = Journal::new(&profile(), paid.clone()).unwrap();
        assert!(paid_journal
            .adopt_wave_b_supplies(&areas, &before, &after)
            .is_err());
        assert!(
            paid_journal
                .arrive(paid.clone(), records[0].clone())
                .is_err(),
            "a paid normal shot blocks travel too"
        );
        fs::remove_dir_all(root).unwrap();
    }
    fn wave_a_destination(mut world: Snapshot) -> Snapshot {
        use world_core::area::{Actor, Binding, Definition, Role};
        let arena = world_core::limit_break::stars::world::for_job(world_core::jobs::Job::Paladin);
        let area = Definition::new_with_spawn(
            Binding {
                scene: arena.scene,
                area_ordinal: arena.ordinal,
                entity_slot: 6720 + u32::from(arena.ordinal),
                entity_source: 1,
                area_source: 1,
            },
            vec![Actor {
                id: world_core::limit_break::stars::maat_actor(world_core::jobs::Job::Warrior),
                source_row: 1,
                name: "Destination Maat fixture".into(),
                role: Role::Hostile,
                home: glam::Vec3::new(8., 0., 0.),
                radius: 0.3,
                height: 1.8,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap();
        world.zone = arena.scene;
        world.position = [0., 0., 0.];
        world.area_identity = area.identity();
        world.area_combat = world_core::area_combat::Population::new(&area);
        world.area_motion =
            world_core::area_motion::Motion::from_population(&area, &world.area_combat, None);
        world.steal_claims = if world.steal.enabled() {
            world_core::steal::Claims::new(&area)
        } else {
            Default::default()
        };
        world.practice = None;
        world.validate().unwrap();
        world
    }
    #[test]
    fn wave_a_journal103_keeps_support_timers_rewards_through_new_and_visited_travel() {
        use world_core::{jobs::Job, paladin::Ability};
        let source = crate::save::tests::wave_a_extended_support_sample();
        let first = Journal::new(&profile(), source.clone()).unwrap();
        let arrival = first
            .arrive(source.clone(), wave_a_destination(source.clone()))
            .unwrap();
        assert_eq!(arrival.career.support().selected(), Some(Job::Paladin));
        assert_eq!(arrival.paladin, source.paladin);
        assert_eq!(arrival.paladin_rewards, source.paladin_rewards);
        assert_eq!(arrival.other_nations, source.other_nations);
        let second = first.travel(source.clone(), arrival.clone()).unwrap();
        let bytes = second.encode().unwrap();
        assert_eq!(&bytes[8..12], &103u32.to_le_bytes());
        assert_eq!(bytes.len(), HEADER + 2 * WAVE_A_SIZE + 8);
        assert_eq!(Journal::decode(&bytes).unwrap(), second);
        let mut progressed = second.active();
        {
            let portable_data = progressed.data_mut();
            portable_data.paladin.tick(portable_data.career, true)
        };
        let mut book = progressed.paladin_rewards.encode();
        book[16] |= 2;
        progressed.paladin_rewards = world_core::paladin_rewards::Book::decode(&book).unwrap();
        assert!(progressed
            .inventory
            .add(world_core::inventory::Item::decode(40_043).unwrap(), 1));
        let checkpointed = second.checkpoint(progressed.clone()).unwrap();
        let revisit = checkpointed
            .arrive(progressed.clone(), source.clone())
            .unwrap();
        assert_eq!(revisit.position, source.position);
        assert_eq!(
            revisit.paladin.recast(Ability::Sentinel),
            source.paladin.recast(Ability::Sentinel) - 1
        );
        assert_eq!(
            revisit.paladin_rewards.count(),
            2,
            "a stale visit cannot restore old rewards"
        );
        assert_eq!(revisit.career.support().selected(), Some(Job::Paladin));
        let returned = checkpointed
            .travel(progressed.clone(), revisit.clone())
            .unwrap();
        assert_eq!(returned.active(), revisit);
        assert_eq!(
            Journal::decode(&returned.encode().unwrap()).unwrap(),
            returned
        );
        let root = std::env::temp_dir().join(format!(
            "ffxi-wave-a-journal103-{}-{}",
            std::process::id(),
            returned.revision()
        ));
        fs::create_dir_all(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &first).unwrap();
        store.commit(Some(first.revision()), &second).unwrap();
        store
            .commit(Some(second.revision()), &checkpointed)
            .unwrap();
        store
            .commit(Some(checkpointed.revision()), &returned)
            .unwrap();
        assert_eq!(store.load().unwrap().unwrap(), returned);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn wave_a_journal_blocks_pending_reprisal_and_clears_only_area_bound_targets() {
        use world_core::paladin::{Ability, UseContext};
        let mut source = crate::save::tests::wave_a_sample();
        assert!({
            let portable_data = source.data_mut();
            portable_data.paladin.learn_reprisal(portable_data.career)
        });
        assert!({
            let portable_data = source.data_mut();
            portable_data.paladin.begin_reprisal(
                portable_data.career,
                portable_data.magic.mana,
                true,
            )
        });
        source.magic.mana -= world_core::paladin::REPRISAL_MP;
        let pending = Journal::new(&profile(), source.clone()).unwrap();
        assert!(pending
            .arrive(source.clone(), wave_a_destination(source.clone()))
            .is_err());
        assert!(source.paladin.cancel_reprisal());
        let recipient = world_core::party::Member::SanDoriaHealer as u32;
        assert!({
            let portable_data = source.data_mut();
            portable_data.paladin.begin(
                portable_data.career,
                Ability::Cover,
                UseContext {
                    ready: true,
                    ally: Some(recipient),
                    ..Default::default()
                },
                Default::default(),
            )
        }
        .is_some());
        assert!({
            let portable_data = source.data_mut();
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
        let journal = Journal::new(&profile(), source.clone()).unwrap();
        let arrived = journal
            .arrive(source.clone(), wave_a_destination(source.clone()))
            .unwrap();
        assert_eq!(arrived.paladin.cover_target(), None);
        assert_eq!(arrived.paladin.remaining(Ability::Cover), 0);
        assert_eq!(
            arrived.paladin.recast(Ability::Cover),
            source.paladin.recast(Ability::Cover)
        );
        assert_eq!(
            arrived.paladin.recast(Ability::Sentinel),
            source.paladin.recast(Ability::Sentinel)
        );
        assert!(arrived.paladin.active(Ability::Sentinel));
        assert_eq!(
            arrived.paladin.reprisal_recast(),
            source.paladin.reprisal_recast()
        );
        assert!(journal.travel(source.clone(), arrived.clone()).is_ok());
    }

    #[test]
    fn wave_a_journal103_retains_legacy_payload_and_backs_up_first_extension() {
        use world_core::paladin::{Ability, UseContext};
        let legacy = crate::save::tests::wave_a_sample();
        let first = Journal::new(&profile(), legacy.clone()).unwrap();
        let old = first.encode().unwrap();
        assert_eq!(&old[8..12], &102u32.to_le_bytes());
        assert_eq!(Journal::decode(&old).unwrap(), first);
        let mut progressed = legacy.clone();
        assert!({
            let portable_data = progressed.data_mut();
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
        let next = first.checkpoint(progressed.clone()).unwrap();
        let bytes = next.encode().unwrap();
        assert_eq!(&bytes[8..12], &103u32.to_le_bytes());
        assert_eq!(
            &bytes[HEADER + 12..HEADER + OTHER_NATIONS_SIZE - 8],
            &old[HEADER + 12..HEADER + OTHER_NATIONS_SIZE - 8]
        );
        assert_eq!(Journal::decode(&bytes).unwrap(), next);
        let mut downgraded = bytes.clone();
        downgraded[8..12].copy_from_slice(&102u32.to_le_bytes());
        checksum(&mut downgraded);
        assert!(Journal::decode(&downgraded).is_err());
        let root = std::env::temp_dir().join(format!(
            "ffxi-wave-a-journal-upgrade-{}-{}",
            std::process::id(),
            next.revision()
        ));
        fs::create_dir_all(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &first).unwrap();
        store.commit(Some(first.revision()), &next).unwrap();
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&old)
        ));
        assert_eq!(fs::read(backup).unwrap(), old);
        assert_eq!(store.load().unwrap().unwrap(), next);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn stars_adoption_backs_up_all_records_and_preserves_paid_earned_state() {
        use glam::Vec3;
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            limit_break::stars::{self, world},
        };
        let mut rows = std::collections::BTreeMap::<u16, Vec<Actor>>::new();
        rows.insert(140, vec![]);
        let mut add = |ordinal, id, role, home| {
            rows.entry(ordinal).or_default().push(Actor {
                id,
                source_row: id & 0xfff,
                name: "Private fixture".into(),
                home,
                radius: 0.3,
                height: 1.8,
                role,
            });
        };
        add(
            243,
            world_core::limit_break::MAAT,
            Role::Interactable,
            Vec3::ZERO,
        );
        for (ordinal, ids) in [
            (141, &[0x0108d053, 0x0108d056, 0x0108d071][..]),
            (142, &[0x0108e001, 0x0108e002, 0x0108e099, 0x0108e09b][..]),
        ] {
            for (i, id) in ids.iter().enumerate() {
                add(
                    ordinal,
                    *id,
                    Role::Hostile,
                    Vec3::new(i as f32 * 3., 0., 8.),
                );
            }
        }
        for (i, s) in stars::SOURCES
            .iter()
            .chain(std::iter::once(&stars::SUMMONER_SOURCE_ROW))
            .chain(std::iter::once(&stars::BARD_SOURCE_ROW))
            .chain(std::iter::once(&stars::NINJA_SOURCE_ROW))
            .chain(std::iter::once(&stars::BLUE_SOURCE_ROW))
            .chain(std::iter::once(&stars::CORSAIR_SOURCE_ROW))
            .chain(std::iter::once(&stars::DANCER_SOURCE_ROW))
            .chain(std::iter::once(&stars::SCHOLAR_SOURCE_ROW))
            .enumerate()
        {
            add(
                s.ordinal,
                s.actor,
                Role::Hostile,
                Vec3::new(i as f32 * 3., 0., 8.),
            );
        }
        for a in world::arenas() {
            add(a.ordinal, a.circle, Role::Interactable, a.circle_home);
            add(a.ordinal, a.exit, Role::Interactable, a.exit_home);
        }
        for o in world::opponents() {
            add(stars::trial(o.job).ordinal, o.actor, Role::Hostile, o.home);
        }
        let areas = rows
            .into_iter()
            .map(|(ordinal, actors)| {
                Definition::new_with_spawn(
                    Binding {
                        scene: world_core::landscapes::VERIFIED
                            .iter()
                            .find(|l| l.area == ordinal)
                            .unwrap()
                            .scene,
                        area_ordinal: ordinal,
                        entity_slot: 6720 + u32::from(ordinal),
                        entity_source: 1,
                        area_source: 2,
                    },
                    actors,
                    Vec3::ZERO,
                )
                .unwrap()
            })
            .collect::<Vec<_>>();
        world::validate_pack(&areas).unwrap();
        let without_summoner = areas
            .iter()
            .filter(|a| a.binding().area_ordinal != stars::SUMMONER_SOURCE_ROW.ordinal)
            .cloned()
            .collect::<Vec<_>>();
        assert!(world::validate_pack(&without_summoner)
            .unwrap_err()
            .contains("area150"));
        assert!(world::validate_pack(&areas[1..]).is_err());
        let fixture = |area: &Definition| {
            let mut s = crate::save::tests::support_sample();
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
                portable_data.special.adopt(portable_data.career, true)
            }
            .unwrap();
            assert!(s.special.begin(
                0,
                world_core::special_abilities::Ability::Chainspell,
                world_core::jobs::Job::RedMage,
                true
            ));
            for _ in 0..7 {
                s.special.tick();
            }
            s.magic.mana -= 7;
            s.zone = area.binding().scene;
            s.area_identity = area.identity();
            s.area_combat = world_core::area_combat::Population::new(area);
            s.area_motion =
                world_core::area_motion::Motion::from_population(area, &s.area_combat, None);
            s.validate().unwrap();
            s
        };
        let mut previous = Journal::new(&profile(), fixture(&areas[0])).unwrap();
        previous.upsert(fixture(&areas[areas.len() - 1])).unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-stars-adoption-{}-{}",
            std::process::id(),
            previous.active().zone
        ));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &previous).unwrap();
        let original = fs::read(store.path()).unwrap();
        assert!(store.adopt_stars(1, &areas[1..]).is_err());
        let mut altered = areas.clone();
        let binding = altered[0].binding();
        altered[0] = Definition::new_with_spawn(binding, vec![], Vec3::ZERO).unwrap();
        assert!(store.adopt_stars(1, &altered).is_err());
        let mut unknown = areas.clone();
        let mut binding = unknown[0].binding();
        binding.entity_source ^= 4;
        unknown[0] =
            Definition::new_with_spawn(binding, unknown[0].actors().to_vec(), Vec3::ZERO).unwrap();
        assert!(store.adopt_stars(1, &unknown).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        assert!(store.adopt_stars(1, &areas).unwrap());
        let adopted = store.load().unwrap().unwrap();
        assert_eq!(adopted.revision(), 2);
        for (before, after) in previous.records.iter().zip(&adopted.records) {
            assert!(after.stars.enabled() && after.steal.enabled());
            let mut same = (after).clone();
            same.stars = before.stars;
            same.steal = before.steal;
            same.steal_claims = before.steal_claims;
            assert_eq!(same, *before);
        }
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        let saved = fs::read(store.path()).unwrap();
        assert!(!store.adopt_stars(2, &areas).unwrap());
        assert_eq!(fs::read(store.path()).unwrap(), saved);
        assert!(store.adopt_stars(1, &areas).is_err());
        assert_eq!(Journal::decode(&saved).unwrap(), adopted);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn journal71_healing_adoption_backs_up_paid_cast_and_travel_cannot_refund_seal() {
        use world_core::{job_abilities::Ability, spellbook::Spell};
        let mut old = crate::save::tests::healing_sample();
        // Existing cooldowns from previous jobs remain legitimate character state.
        old.tactical.abilities.begin(0, Ability::Chakra, true);
        old.tactical.abilities.begin(0, Ability::Convert, true);
        let mut other = old.clone();
        other.zone += 1;
        let prior = Journal::new(&profile(), old.clone()).unwrap();
        let prior = prior
            .travel(old.clone(), other.clone())
            .unwrap()
            .first_commit();
        let original = prior.encode().unwrap();
        assert_eq!(original[8..12], 70u32.to_le_bytes());
        let root =
            std::env::temp_dir().join(format!("ffxi-healing-journal71-{}", std::process::id()));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &prior).unwrap();
        let mut used = prior.active();
        assert!(used.tactical.abilities.begin(0, Ability::DivineSeal, true));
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
        let upgraded = prior.checkpoint(used.clone()).unwrap();
        assert_eq!(upgraded.encode().unwrap()[8..12], 71u32.to_le_bytes());
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r{}-{:016x}.bak",
            prior.revision(),
            fingerprint(&original)
        ));
        fs::write(&backup, b"conflicting backup").unwrap();
        assert!(store.commit(Some(prior.revision()), &upgraded).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        fs::remove_file(&backup).unwrap();
        store.commit(Some(prior.revision()), &upgraded).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), original);
        let restored = Store::new(&root, &profile())
            .unwrap()
            .load()
            .unwrap()
            .unwrap();
        assert_eq!(restored, upgraded);
        assert!(restored.checkpoint(other.clone()).is_err());
        let incoming = (restored.record(old.zone).unwrap()).clone();
        assert!(
            restored.arrive(used.clone(), incoming.clone()).is_err(),
            "a paid cast cannot travel"
        );
        used.real_magic.interrupt();
        {
            let portable_data = used.data_mut();
            portable_data
                .tactical
                .abilities
                .reconcile_casts(portable_data.real_magic, portable_data.party_battle)
        };
        let arrival = restored.arrive(used.clone(), incoming.clone()).unwrap();
        assert_eq!(arrival.health, used.health);
        assert_eq!(arrival.magic, used.magic);
        assert_eq!(arrival.tactical.abilities, used.tactical.abilities);
        assert_eq!(
            arrival.tactical.abilities.remaining(0, Ability::DivineSeal),
            0
        );
        let travelled = restored.travel(used.clone(), arrival).unwrap();
        store.commit(Some(restored.revision()), &travelled).unwrap();
        let continued = store.load().unwrap().unwrap();
        let mut expired = continued.active();
        for _ in 37..36_000 {
            expired.real_magic.advance_tick().unwrap();
            expired.tactical.abilities.tick();
        }
        assert!(expired.tactical.abilities.healing_enabled());
        assert_eq!(expired.tactical.abilities.recast(0, Ability::DivineSeal), 0);
        let ready = continued.checkpoint(expired.clone()).unwrap();
        store.commit(Some(continued.revision()), &ready).unwrap();
        assert_eq!(store.load().unwrap().unwrap(), ready);
        assert_eq!(ready.active().health, used.health);
        assert_eq!(ready.active().magic, used.magic);
        assert_eq!(fs::read(&backup).unwrap(), original);
        assert_eq!(
            fs::read_dir(&root)
                .unwrap()
                .filter_map(Result::ok)
                .filter(|e| e.path().extension().is_some_and(|v| v == "bak"))
                .count(),
            1
        );
        assert!(store.commit(Some(prior.revision()), &upgraded).is_err());
        let mut future = ready.encode().unwrap();
        future[8..12].copy_from_slice(&85u32.to_le_bytes());
        let end = future.len() - 8;
        let hash = fingerprint(&future[..end]);
        future[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Journal::decode(&future).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn journal71_companion_policy_revision_backs_up_exact_revision_one_once() {
        let old = crate::save::tests::companion_healing_sample();
        let before = Journal::new(&profile(), old.clone())
            .unwrap()
            .first_commit();
        let original = before.encode().unwrap();
        assert_eq!(original[8..12], 71u32.to_le_bytes());
        let root = std::env::temp_dir().join(format!(
            "ffxi-companion-healing-journal71-{}",
            std::process::id()
        ));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &before).unwrap();
        let mut paid = old.clone();
        crate::save::tests::start_companion_sealed_cast(&mut paid);
        let after = before.checkpoint(paid.clone()).unwrap();
        assert!(migration_required(&before, &after, false).unwrap());
        assert_eq!(after.encode().unwrap()[8..12], 71u32.to_le_bytes());
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r{}-{:016x}.bak",
            before.revision(),
            fingerprint(&original)
        ));
        fs::write(&backup, b"conflict").unwrap();
        assert!(store.commit(Some(before.revision()), &after).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        fs::remove_file(&backup).unwrap();
        store.commit(Some(before.revision()), &after).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), original);
        let restored = Store::new(&root, &profile())
            .unwrap()
            .load()
            .unwrap()
            .unwrap();
        assert_eq!(restored, after);
        assert!(restored.checkpoint(old.clone()).is_err());
        paid.party_battle
            .set_order(world_core::party_battle::Order::Hold);
        {
            let portable_data = paid.data_mut();
            portable_data
                .tactical
                .abilities
                .reconcile_casts(portable_data.real_magic, portable_data.party_battle)
        };
        let mp = paid
            .party_battle
            .actor(world_core::party::Member::SanDoriaHealer)
            .mp;
        for _ in 0..36_000 {
            paid.tactical.abilities.tick();
        }
        assert_eq!(paid.tactical.abilities.healing_revision(), 2);
        assert_eq!(
            paid.party_battle
                .actor(world_core::party::Member::SanDoriaHealer)
                .mp,
            mp
        );
        let expired = restored.checkpoint(paid.clone()).unwrap();
        assert!(!migration_required(&restored, &expired, false).unwrap());
        store.commit(Some(restored.revision()), &expired).unwrap();
        assert_eq!(store.load().unwrap().unwrap(), expired);
        assert_eq!(fs::read(&backup).unwrap(), original);
        assert_eq!(
            fs::read_dir(&root)
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "bak"))
                .count(),
            1
        );
        assert!(store.commit(Some(before.revision()), &after).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn journal72_damage_affliction_adoption_backs_up_once_and_travel_cannot_drop_statuses() {
        use world_core::friendly_afflictions::Effect;
        let old = crate::save::tests::damage_affliction_sample();
        let mut other = old.clone();
        other.zone += 1;
        let prior = Journal::new(&profile(), old.clone())
            .unwrap()
            .travel(old.clone(), other.clone())
            .unwrap()
            .first_commit();
        let original = prior.encode().unwrap();
        assert_eq!(original[8..12], 71u32.to_le_bytes());
        let root = std::env::temp_dir().join(format!(
            "ffxi-damage-afflictions-journal72-{}",
            std::process::id()
        ));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &prior).unwrap();
        let mut used = prior.active();
        used.afflictions.apply(0, Effect::Poison, 600);
        used.afflictions.apply(0, Effect::Blind, 600);
        for _ in 0..37 {
            used.afflictions.tick();
        }
        let adopted = prior.checkpoint(used.clone()).unwrap();
        assert_eq!(adopted.encode().unwrap()[8..12], 72u32.to_le_bytes());
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r{}-{:016x}.bak",
            prior.revision(),
            fingerprint(&original)
        ));
        fs::write(&backup, b"conflict").unwrap();
        assert!(store.commit(Some(prior.revision()), &adopted).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        fs::remove_file(&backup).unwrap();
        store.commit(Some(prior.revision()), &adopted).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), original);
        let restored = Store::new(&root, &profile())
            .unwrap()
            .load()
            .unwrap()
            .unwrap();
        assert_eq!(restored, adopted);
        assert!(restored.checkpoint(other.clone()).is_err());
        let incoming = (restored.record(old.zone).unwrap()).clone();
        let arrival = restored.arrive(used.clone(), incoming.clone()).unwrap();
        assert_eq!(arrival.afflictions, used.afflictions);
        let travelled = restored.travel(used.clone(), arrival).unwrap();
        store.commit(Some(restored.revision()), &travelled).unwrap();
        let mut expired = travelled.active();
        let hp = expired.health.hp;
        for _ in 37..600 {
            expired.health.hp -= expired.afflictions.tick()[0];
        }
        assert_eq!(expired.health.hp, hp - 3);
        assert_eq!(expired.afflictions.label(0), None);
        assert!(expired.afflictions.extra_enabled());
        let done = travelled.checkpoint(expired.clone()).unwrap();
        assert!(!migration_required(&travelled, &done, false).unwrap());
        store.commit(Some(travelled.revision()), &done).unwrap();
        assert_eq!(store.load().unwrap().unwrap(), done);
        assert_eq!(fs::read(&backup).unwrap(), original);
        assert_eq!(
            fs::read_dir(&root)
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "bak"))
                .count(),
            1
        );
        assert!(store.commit(Some(prior.revision()), &adopted).is_err());
        let mut future = done.encode().unwrap();
        future[8..12].copy_from_slice(&85u32.to_le_bytes());
        let end = future.len() - 8;
        let hash = fingerprint(&future[..end]);
        future[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Journal::decode(&future).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn stoneskin_journal76_exact_backup_cas_downgrade_and_travel() {
        let (old, paid) = crate::save::tests::stoneskin_samples();
        let before = Journal::new(&profile(), old.clone())
            .unwrap()
            .first_commit();
        let bytes = before.encode().unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-stoneskin-journal76-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &before).unwrap();
        let next = before.checkpoint(paid.clone()).unwrap();
        assert_eq!(next.encode().unwrap()[8..12], 76u32.to_le_bytes());
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&bytes)
        ));
        fs::write(&backup, b"conflict").unwrap();
        assert!(store.commit(Some(1), &next).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        fs::remove_file(&backup).unwrap();
        store.commit(Some(1), &next).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), bytes);
        assert_eq!(store.load().unwrap().unwrap(), next);
        assert!(next.checkpoint(old.clone()).is_err());
        assert!(store.commit(Some(1), &next).is_err());
        let mut a = crate::save::tests::damage_recovery_authority(paid.clone());
        for _ in 37..420 {
            a.advance(1. / 60.).unwrap();
        }
        let done = crate::snapshot_checkpoint(&(a.checkpoint()), 42, crate::saved_camera(&(paid)));
        let finished = next.checkpoint(done.clone()).unwrap();
        store.commit(Some(next.revision()), &finished).unwrap();
        assert_eq!(finished.active().party_battle.enhancing.player_raw(), 10);
        let mut destination = old;
        destination.zone += 1;
        let arrival = finished.arrive(done.clone(), destination).unwrap();
        assert_eq!(arrival.party_battle.enhancing, done.party_battle.enhancing);
        assert_eq!(
            arrival.party_battle.absorption,
            done.party_battle.absorption
        );
        assert_eq!(arrival.magic.mana, done.magic.mana);
        assert_eq!(arrival.inventory, done.inventory);
        let travelled = finished.travel(done.clone(), arrival).unwrap();
        store.commit(Some(finished.revision()), &travelled).unwrap();
        assert_eq!(store.load().unwrap().unwrap(), travelled);
        let mut future = travelled.encode().unwrap();
        future[8..12].copy_from_slice(&85u32.to_le_bytes());
        let end = future.len() - 8;
        let h = fingerprint(&future[..end]);
        future[end..].copy_from_slice(&h.to_le_bytes());
        assert!(Journal::decode(&future).is_err());
        assert_eq!(fs::read(&backup).unwrap(), bytes);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn race_attributes_private_revision_bounds_and_context_downgrade() {
        use world_core::{
            area::{Binding, Definition},
            attributes::Race,
        };
        let (_, paid) = crate::save::tests::ranged_samples();
        let mut authority = crate::save::tests::damage_recovery_authority(paid.clone());
        for _ in 37..420 {
            authority.advance(1. / 60.).unwrap();
        }
        let idle =
            crate::snapshot_checkpoint(&(authority.checkpoint()), 42, crate::saved_camera(&(paid)));
        let area = Definition::new_with_spawn(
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
        .unwrap();
        let old = Journal::new(&profile(), idle.clone()).unwrap();
        let before = old.encode().unwrap();
        assert_eq!(before[8..12], 81u32.to_le_bytes());
        let mut near = old.clone();
        near.revision = u64::MAX - 1;
        let upgraded = near
            .adopt_race_attributes(std::slice::from_ref(&area), Race::Hume, true)
            .unwrap()
            .unwrap();
        assert_eq!(upgraded.revision(), u64::MAX);
        assert_eq!(upgraded.encode().unwrap()[8..12], 82u32.to_le_bytes());
        assert!(upgraded
            .adopt_race_attributes(std::slice::from_ref(&area), Race::Hume, true)
            .unwrap()
            .is_none());
        let mut exhausted = old.clone();
        exhausted.revision = u64::MAX;
        let unchanged = exhausted.clone();
        assert!(exhausted
            .adopt_race_attributes(std::slice::from_ref(&area), Race::Hume, true)
            .is_err());
        assert_eq!(exhausted, unchanged);
        let mut normalized = upgraded.active();
        normalized.party_battle.race_attributes = Default::default();
        assert_eq!(normalized.clone(), idle.clone());
        assert!(upgraded.checkpoint(normalized.clone()).is_err());
        let mut foreign = idle.clone();
        {
            let portable_data = foreign.data_mut();
            portable_data.party_battle.race_attributes.adopt(
                portable_data.career,
                portable_data.inventory,
                portable_data.party_battle.attributes,
                Race::Elvaan,
                true,
            )
        }
        .unwrap();
        foreign.validate().unwrap();
        assert!(Journal::new(&profile(), foreign.clone()).is_err());
        let mut forged = upgraded.clone();
        forged.records[0] = foreign.clone();
        assert!(forged.validate_race_profile(Race::Hume).is_err());
        let mut future = upgraded.encode().unwrap();
        future[8..12].copy_from_slice(&85u32.to_le_bytes());
        let end = future.len() - 8;
        let hash = fingerprint(&future[..end]);
        future[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Journal::decode(&future).is_err());
        assert_eq!(old.encode().unwrap(), before);
    }
    // Bound the default-stack peak: fixture construction does not share a
    // frame with the long transaction/overflow/backup regression below.
    #[inline(never)]
    fn ranged_journal81_fixture() -> (
        Journal,
        Vec<world_core::area::Definition>,
        world_core::area_shop::Definition,
        world_core::area_shop::Definition,
    ) {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_shop::Definition as Shop,
        };
        let (_, paid) = crate::save::tests::ranged_samples();
        let mut authority = crate::save::tests::damage_recovery_authority(paid.clone());
        for _ in 37..420 {
            authority.advance(1. / 60.).unwrap();
        }
        let mut template =
            crate::snapshot_checkpoint(&(authority.checkpoint()), 42, crate::saved_camera(&(paid)));
        {
            let portable_data = template.data_mut();
            portable_data.tactical.skills.restore_ranged(
                &[0; world_core::melee_skills::RANGED_RECORD_SIZE],
                portable_data.career,
            )
        }
        .unwrap();
        // The cast that ended meanwhile trained a skill, which a record's
        // bytes do not hold (`crate::magic_skills`).
        template.data_mut().magic_skills = Default::default();
        template.wallet = template.wallet.prepare();
        let supplier = Definition::new_with_spawn(
            Binding {
                scene: 1000,
                area_ordinal: 232,
                entity_slot: 6964,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: world_core::ranged_gear::SUPPLIER,
                source_row: 1,
                name: "Fontoumant".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap();
        let unrelated = Definition::new_with_spawn(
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
        .unwrap();
        let mut offers = world_core::ranged_gear::predecessor_offers().unwrap();
        let before =
            Shop::new(&supplier, world_core::ranged_gear::SUPPLIER, offers.clone()).unwrap();
        offers.extend(world_core::ranged_gear::offers().unwrap());
        let after = Shop::new(&supplier, before.actor(), offers).unwrap();
        let mut local = template.clone();
        local.zone = 1000;
        local.area_identity = supplier.identity();
        local.area_combat = world_core::area_combat::Population::new(&supplier);
        local.area_motion =
            world_core::area_motion::Motion::from_population(&supplier, &local.area_combat, None);
        local.area_shop = world_core::area_shop::Binding::new(&before);
        let first = Journal::new(&profile(), local.clone()).unwrap();
        let arrival = first.arrive(first.active(), template.clone()).unwrap();
        let old = first
            .travel(first.active(), arrival)
            .unwrap()
            .first_commit();
        let areas = vec![supplier, unrelated];
        (old, areas, before, after)
    }
    #[test]
    fn ranged_journal81_combined_atomic_partial_overflow_backup_cas_and_travel() {
        use world_core::area_shop::Definition as Shop;
        let (old, areas, before, after) = ranged_journal81_fixture();
        assert!(old.adopt_ranged_supplies(&areas, &before, &after).is_err());
        let skills = old.adopt_ranged_skills(&areas).unwrap().unwrap();
        assert!(skills.adopt_ranged_skills(&areas).unwrap().is_none());
        assert!(skills
            .adopt_ranged_supplies(&areas, &before, &after)
            .unwrap()
            .is_some());
        let skill_only_combined = skills
            .adopt_ranged(&areas, &before, &after)
            .unwrap()
            .unwrap();
        assert_eq!(skill_only_combined.revision(), skills.revision() + 1);
        assert!(skill_only_combined
            .adopt_ranged(&areas, &before, &after)
            .unwrap()
            .is_none());
        let mut supply_only = old.clone();
        supply_only
            .records
            .iter_mut()
            .find(|r| r.zone == 1000)
            .unwrap()
            .area_shop = world_core::area_shop::Binding::new(&after);
        let supply_only_combined = supply_only
            .adopt_ranged(&areas, &before, &after)
            .unwrap()
            .unwrap();
        assert_eq!(supply_only_combined.revision(), old.revision() + 1);
        assert!(supply_only_combined
            .active()
            .tactical
            .skills
            .ranged_enabled());
        let mut near_limit = old.clone();
        near_limit.revision = u64::MAX - 1;
        let at_limit = near_limit
            .adopt_ranged(&areas, &before, &after)
            .unwrap()
            .unwrap();
        assert_eq!(at_limit.revision(), u64::MAX);
        assert!(at_limit
            .adopt_ranged(&areas, &before, &after)
            .unwrap()
            .is_none());
        let mut exhausted = old.clone();
        exhausted.revision = u64::MAX;
        let unchanged = exhausted.clone();
        assert!(exhausted.adopt_ranged(&areas, &before, &after).is_err());
        assert_eq!(exhausted, unchanged);
        let mut missing_defenses = old.clone();
        let record = &mut missing_defenses.records[0];
        {
            let portable_data = record.data_mut();
            portable_data.tactical.skills.restore_defense(
                &[0; world_core::melee_skills::DEFENSE_RECORD_SIZE],
                portable_data.career,
            )
        }
        .unwrap();
        assert!(missing_defenses
            .adopt_ranged(&areas, &before, &after)
            .is_err());
        let (_, fighting) = crate::save::tests::field_magic_samples();
        let busy = Journal::new(&profile(), fighting).unwrap();
        let error = busy.adopt_ranged(&areas, &before, &after).unwrap_err();
        assert!(error.contains("Finish combat"), "{error}");
        let bytes = old.encode().unwrap();
        assert_eq!(bytes[8..12], 80u32.to_le_bytes());
        let root = std::env::temp_dir().join(format!(
            "ffxi-ranged-journal81-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &old).unwrap();
        assert!(store.adopt_ranged(0, &areas, &before, &after).is_err());
        assert!(store.adopt_ranged(1, &areas[..1], &before, &after).is_err());
        let mut duplicates = areas.clone();
        duplicates.push(areas[1].clone());
        assert!(store.adopt_ranged(1, &duplicates, &before, &after).is_err());
        let mut changed = after.offers().to_vec();
        changed[0].buy += 1;
        let changed = Shop::new(&areas[0], before.actor(), changed).unwrap();
        assert!(store.adopt_ranged(1, &areas, &before, &changed).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&bytes)
        ));
        fs::write(&backup, b"conflict").unwrap();
        assert!(store.adopt_ranged(1, &areas, &before, &after).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        assert_eq!(fs::read(&backup).unwrap(), b"conflict");
        fs::remove_file(&backup).unwrap();
        assert!(store.adopt_ranged(1, &areas, &before, &after).unwrap());
        let upgraded = store.load().unwrap().unwrap();
        assert_eq!(upgraded.revision(), 2);
        assert_eq!(upgraded.encode().unwrap()[8..12], 81u32.to_le_bytes());
        for previous in old.visited_worlds() {
            let mut updated = (upgraded.record(previous.zone).unwrap()).clone();
            assert!(updated.tactical.skills.ranged_enabled());
            assert_eq!(
                updated.tactical.skills.encode(),
                previous.tactical.skills.encode()
            );
            for skill in world_core::melee_skills::Skill::RANGED {
                assert_eq!(updated.tactical.skills.raw(skill), 0);
            }
            {
                let portable_data = updated.data_mut();
                portable_data.tactical.skills.restore_ranged(
                    &[0; world_core::melee_skills::RANGED_RECORD_SIZE],
                    portable_data.career,
                )
            }
            .unwrap();
            if previous.zone == 1000 {
                assert_eq!(
                    updated.area_shop,
                    world_core::area_shop::Binding::new(&after)
                );
            }
            updated.area_shop = previous.area_shop;
            assert_eq!(updated.clone(), previous);
        }
        let adopted_bytes = fs::read(store.path()).unwrap();
        assert!(!store.adopt_ranged(2, &areas, &before, &after).unwrap());
        assert!(!store.adopt_ranged_skills(2, &areas).unwrap());
        assert!(!store
            .adopt_ranged_supplies(2, &areas, &before, &after)
            .unwrap());
        assert!(store.adopt_ranged(1, &areas, &before, &after).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), adopted_bytes);
        let mut downgrade = upgraded.active();
        {
            let portable_data = downgrade.data_mut();
            portable_data.tactical.skills.restore_ranged(
                &[0; world_core::melee_skills::RANGED_RECORD_SIZE],
                portable_data.career,
            )
        }
        .unwrap();
        assert!(upgraded.checkpoint(downgrade.clone()).is_err());
        let mut destination = (upgraded.record(1000).unwrap()).clone();
        {
            let portable_data = destination.data_mut();
            portable_data.tactical.skills.restore_ranged(
                &[0; world_core::melee_skills::RANGED_RECORD_SIZE],
                portable_data.career,
            )
        }
        .unwrap();
        let arrival = upgraded
            .arrive(upgraded.active(), destination.clone())
            .unwrap();
        assert!(arrival.tactical.skills.ranged_enabled());
        let travelled = upgraded.travel(upgraded.active(), arrival).unwrap();
        // Use an actually paid last-unit shot to retain only its spent recovery
        // while travelling through an otherwise idle adopted journal.
        let (_, paid_shot) = crate::save::tests::ranged_projectile_samples();
        let mut cooling = upgraded.active();
        cooling.projectile = paid_shot.projectile;
        assert!(cooling.projectile.cancel());
        assert_eq!(
            cooling.projectile.remaining(),
            world_core::ranged_combat::RECOVERY
        );
        let cooling_journal = upgraded.checkpoint(cooling.clone()).unwrap();
        assert!(cooling_journal
            .adopt_ranged(&areas, &before, &after)
            .unwrap_err()
            .contains("recovery"));
        let arrival = cooling_journal
            .arrive(cooling.clone(), destination.clone())
            .unwrap();
        assert_eq!(arrival.projectile, cooling.projectile);
        assert_eq!(arrival.inventory, cooling.inventory);
        assert!(arrival.projectile.pending().is_none());
        let mut erased = arrival.clone();
        erased.projectile = Default::default();
        assert!(cooling_journal.travel(cooling.clone(), erased).is_err());
        let cooling_travelled = cooling_journal.travel(cooling.clone(), arrival).unwrap();
        assert_eq!(
            Journal::decode(&cooling_travelled.encode().unwrap()).unwrap(),
            cooling_travelled
        );
        assert!(cooling_travelled
            .adopt_ranged(&areas, &before, &after)
            .unwrap_err()
            .contains("recovery"));
        let mut elapsed = cooling_travelled.active();
        let spent_inventory = elapsed.inventory;
        let spent_storage = elapsed.storage;
        let spent_wallet = elapsed.wallet;
        while elapsed.projectile.busy() {
            assert!(elapsed.projectile.tick().is_none());
        }
        let elapsed = cooling_travelled.checkpoint(elapsed.clone()).unwrap();
        assert!(elapsed.record(cooling.zone).unwrap().projectile.busy());
        assert!(elapsed.active().projectile.idle());
        let exact = elapsed.encode().unwrap();
        assert!(elapsed
            .adopt_ranged(&areas, &before, &after)
            .unwrap()
            .is_none());
        assert!(elapsed
            .adopt_ranged_supplies(&areas, &before, &after)
            .unwrap()
            .is_none());
        assert_eq!(elapsed.encode().unwrap(), exact);
        // A genuine remaining supplier delta projects the idle authoritative
        // channel to old visits in the same transaction, with no refund.
        let mut supplier_pending = elapsed.clone();
        supplier_pending
            .records
            .iter_mut()
            .find(|r| r.zone == 1000)
            .unwrap()
            .area_shop = world_core::area_shop::Binding::new(&before);
        for combined in [false, true] {
            let updated = if combined {
                supplier_pending.adopt_ranged(&areas, &before, &after)
            } else {
                supplier_pending.adopt_ranged_supplies(&areas, &before, &after)
            }
            .unwrap()
            .unwrap();
            assert_eq!(updated.revision(), supplier_pending.revision() + 1);
            assert!(updated.visited_worlds().all(|r| r.projectile.idle()));
            assert_eq!(updated.active().inventory, spent_inventory);
            assert_eq!(updated.active().storage, spent_storage);
            assert_eq!(updated.active().wallet, spent_wallet);
            assert!(updated
                .adopt_ranged(&areas, &before, &after)
                .unwrap()
                .is_none());
        }
        let mut orphan = paid_shot.clone();
        while orphan.projectile.aiming() {
            let _ = orphan.projectile.tick();
        }
        orphan.validate().unwrap();
        let mut orphaned_visit = elapsed.clone();
        *orphaned_visit
            .records
            .iter_mut()
            .find(|r| r.zone == 42)
            .unwrap() = orphan;
        assert!(orphaned_visit
            .adopt_ranged(&areas, &before, &after)
            .unwrap_err()
            .contains("orphaned"));
        let fighting = Journal::new(&profile(), paid_shot.clone()).unwrap();
        assert!(fighting.arrive(paid_shot, destination.clone()).is_err());
        assert!(!migration_required(&upgraded, &travelled, false).unwrap());
        store.commit(Some(upgraded.revision()), &travelled).unwrap();
        assert_eq!(store.load().unwrap().unwrap(), travelled);
        assert_eq!(fs::read(&backup).unwrap(), bytes);
        assert_eq!(
            fs::read_dir(&root)
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "bak"))
                .count(),
            1
        );
        let mut future = travelled.encode().unwrap();
        future[8..12].copy_from_slice(&85u32.to_le_bytes());
        let end = future.len() - 8;
        let hash = fingerprint(&future[..end]);
        future[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Journal::decode(&future).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn defenses_journal80_combined_atomic_partial_overflow_backup_cas_and_travel() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_shop::Definition as Shop,
        };
        let (_, paid) = crate::save::tests::defense_samples();
        let mut authority = crate::save::tests::damage_recovery_authority(paid.clone());
        for _ in 37..420 {
            authority.advance(1. / 60.).unwrap();
        }
        let mut template =
            crate::snapshot_checkpoint(&(authority.checkpoint()), 42, crate::saved_camera(&(paid)));
        {
            let portable_data = template.data_mut();
            portable_data.tactical.skills.restore_defense(
                &[0; world_core::melee_skills::DEFENSE_RECORD_SIZE],
                portable_data.career,
            )
        }
        .unwrap();
        template.wallet = template.wallet.prepare();
        let supplier = Definition::new_with_spawn(
            Binding {
                scene: 1000,
                area_ordinal: 248,
                entity_slot: 6964,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: world_core::progression_gear::ARMOR_SUPPLIER,
                source_row: 1,
                name: "Graegham".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap();
        let unrelated = Definition::new_with_spawn(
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
        .unwrap();
        let mut offers = world_core::progression_gear::predecessor_offers(
            world_core::progression_gear::ARMOR_SUPPLIER,
        )
        .unwrap();
        offers.extend(
            world_core::progression_gear::offers_for(world_core::progression_gear::ARMOR_SUPPLIER)
                .unwrap(),
        );
        let before = Shop::new(
            &supplier,
            world_core::progression_gear::ARMOR_SUPPLIER,
            offers.clone(),
        )
        .unwrap();
        offers.extend(world_core::shield_gear::offers().unwrap());
        let after = Shop::new(&supplier, before.actor(), offers).unwrap();
        let mut local = template.clone();
        local.zone = 1000;
        local.area_identity = supplier.identity();
        local.area_combat = world_core::area_combat::Population::new(&supplier);
        local.area_motion =
            world_core::area_motion::Motion::from_population(&supplier, &local.area_combat, None);
        local.area_shop = world_core::area_shop::Binding::new(&before);
        let first = Journal::new(&profile(), local.clone()).unwrap();
        let arrival = first.arrive(first.active(), template.clone()).unwrap();
        let old = first
            .travel(first.active(), arrival)
            .unwrap()
            .first_commit();
        let areas = vec![supplier, unrelated];
        assert!(old.adopt_shield_supplies(&areas, &before, &after).is_err());
        let skills = old.adopt_defensive_skills(&areas).unwrap().unwrap();
        assert!(skills.adopt_defensive_skills(&areas).unwrap().is_none());
        assert!(skills
            .adopt_shield_supplies(&areas, &before, &after)
            .unwrap()
            .is_some());
        let skill_only_combined = skills
            .adopt_defenses(&areas, &before, &after)
            .unwrap()
            .unwrap();
        assert_eq!(skill_only_combined.revision(), skills.revision() + 1);
        assert!(skill_only_combined
            .adopt_defenses(&areas, &before, &after)
            .unwrap()
            .is_none());
        let mut supply_only = old.clone();
        supply_only
            .records
            .iter_mut()
            .find(|r| r.zone == 1000)
            .unwrap()
            .area_shop = world_core::area_shop::Binding::new(&after);
        let supply_only_combined = supply_only
            .adopt_defenses(&areas, &before, &after)
            .unwrap()
            .unwrap();
        assert_eq!(supply_only_combined.revision(), old.revision() + 1);
        assert!(supply_only_combined
            .active()
            .tactical
            .skills
            .defense_enabled());
        let mut near_limit = old.clone();
        near_limit.revision = u64::MAX - 1;
        let at_limit = near_limit
            .adopt_defenses(&areas, &before, &after)
            .unwrap()
            .unwrap();
        assert_eq!(at_limit.revision(), u64::MAX);
        assert!(at_limit
            .adopt_defenses(&areas, &before, &after)
            .unwrap()
            .is_none());
        let mut exhausted = old.clone();
        exhausted.revision = u64::MAX;
        let unchanged = exhausted.clone();
        assert!(exhausted.adopt_defenses(&areas, &before, &after).is_err());
        assert_eq!(exhausted, unchanged);
        let mut missing_families = old.clone();
        let record = &mut missing_families.records[0];
        {
            let portable_data = record.data_mut();
            portable_data.tactical.skills.restore_extension(
                &[0; world_core::melee_skills::EXTENSION_RECORD_SIZE],
                portable_data.career,
            )
        }
        .unwrap();
        assert!(missing_families
            .adopt_defenses(&areas, &before, &after)
            .is_err());
        let (_, fighting) = crate::save::tests::field_magic_samples();
        let busy = Journal::new(&profile(), fighting).unwrap();
        let error = busy.adopt_defenses(&areas, &before, &after).unwrap_err();
        assert!(error.contains("Finish combat"), "{error}");
        let bytes = old.encode().unwrap();
        assert_eq!(bytes[8..12], 79u32.to_le_bytes());
        let root = std::env::temp_dir().join(format!(
            "ffxi-defenses-journal80-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &old).unwrap();
        assert!(store.adopt_defenses(0, &areas, &before, &after).is_err());
        assert!(store
            .adopt_defenses(1, &areas[..1], &before, &after)
            .is_err());
        let mut duplicates = areas.clone();
        duplicates.push(areas[1].clone());
        assert!(store
            .adopt_defenses(1, &duplicates, &before, &after)
            .is_err());
        let mut changed = after.offers().to_vec();
        changed[0].buy += 1;
        let changed = Shop::new(&areas[0], before.actor(), changed).unwrap();
        assert!(store.adopt_defenses(1, &areas, &before, &changed).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&bytes)
        ));
        fs::write(&backup, b"conflict").unwrap();
        assert!(store.adopt_defenses(1, &areas, &before, &after).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        assert_eq!(fs::read(&backup).unwrap(), b"conflict");
        fs::remove_file(&backup).unwrap();
        assert!(store.adopt_defenses(1, &areas, &before, &after).unwrap());
        let upgraded = store.load().unwrap().unwrap();
        assert_eq!(upgraded.revision(), 2);
        assert_eq!(upgraded.encode().unwrap()[8..12], 80u32.to_le_bytes());
        for previous in old.visited_worlds() {
            let mut updated = (upgraded.record(previous.zone).unwrap()).clone();
            assert!(updated.tactical.skills.defense_enabled());
            assert_eq!(
                updated.tactical.skills.encode(),
                previous.tactical.skills.encode()
            );
            for skill in world_core::melee_skills::Skill::DEFENSIVE {
                assert_eq!(updated.tactical.skills.raw(skill), 0);
            }
            {
                let portable_data = updated.data_mut();
                portable_data.tactical.skills.restore_defense(
                    &[0; world_core::melee_skills::DEFENSE_RECORD_SIZE],
                    portable_data.career,
                )
            }
            .unwrap();
            if previous.zone == 1000 {
                assert_eq!(
                    updated.area_shop,
                    world_core::area_shop::Binding::new(&after)
                );
            }
            updated.area_shop = previous.area_shop;
            assert_eq!(updated.clone(), previous);
        }
        let adopted_bytes = fs::read(store.path()).unwrap();
        assert!(!store.adopt_defenses(2, &areas, &before, &after).unwrap());
        assert!(!store.adopt_defensive_skills(2, &areas).unwrap());
        assert!(!store
            .adopt_shield_supplies(2, &areas, &before, &after)
            .unwrap());
        assert!(store.adopt_defenses(1, &areas, &before, &after).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), adopted_bytes);
        let mut downgrade = upgraded.active();
        {
            let portable_data = downgrade.data_mut();
            portable_data.tactical.skills.restore_defense(
                &[0; world_core::melee_skills::DEFENSE_RECORD_SIZE],
                portable_data.career,
            )
        }
        .unwrap();
        assert!(upgraded.checkpoint(downgrade.clone()).is_err());
        let mut destination = (upgraded.record(1000).unwrap()).clone();
        {
            let portable_data = destination.data_mut();
            portable_data.tactical.skills.restore_defense(
                &[0; world_core::melee_skills::DEFENSE_RECORD_SIZE],
                portable_data.career,
            )
        }
        .unwrap();
        let arrival = upgraded
            .arrive(upgraded.active(), destination.clone())
            .unwrap();
        assert!(arrival.tactical.skills.defense_enabled());
        let travelled = upgraded.travel(upgraded.active(), arrival).unwrap();
        assert!(!migration_required(&upgraded, &travelled, false).unwrap());
        store.commit(Some(upgraded.revision()), &travelled).unwrap();
        assert_eq!(store.load().unwrap().unwrap(), travelled);
        assert_eq!(fs::read(&backup).unwrap(), bytes);
        assert_eq!(
            fs::read_dir(&root)
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "bak"))
                .count(),
            1
        );
        let mut future = travelled.encode().unwrap();
        future[8..12].copy_from_slice(&85u32.to_le_bytes());
        let end = future.len() - 8;
        let hash = fingerprint(&future[..end]);
        future[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Journal::decode(&future).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn combat_families_journal79_combined_atomic_backup_cas_downgrade_and_travel() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_shop::Definition as Shop,
        };
        let (_, paid) = crate::save::tests::combat_family_samples();
        let mut authority = crate::save::tests::damage_recovery_authority(paid.clone());
        for _ in 37..420 {
            authority.advance(1. / 60.).unwrap();
        }
        let mut template =
            crate::snapshot_checkpoint(&(authority.checkpoint()), 42, crate::saved_camera(&(paid)));
        {
            let portable_data = template.data_mut();
            portable_data.tactical.skills.restore_extension(
                &[0; world_core::melee_skills::EXTENSION_RECORD_SIZE],
                portable_data.career,
            )
        }
        .unwrap();
        template.wallet = template.wallet.prepare();
        let supplier = Definition::new_with_spawn(
            Binding {
                scene: 1000,
                area_ordinal: 244,
                entity_slot: 6964,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: world_core::progression_gear::WEAPON_SUPPLIER,
                source_row: 1,
                name: "Coumuna".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap();
        let unrelated = Definition::new_with_spawn(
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
        .unwrap();
        let mut offers = world_core::progression_gear::predecessor_offers(
            world_core::progression_gear::WEAPON_SUPPLIER,
        )
        .unwrap();
        offers.extend(
            world_core::progression_gear::offers_for(world_core::progression_gear::WEAPON_SUPPLIER)
                .unwrap(),
        );
        let before = Shop::new(
            &supplier,
            world_core::progression_gear::WEAPON_SUPPLIER,
            offers.clone(),
        )
        .unwrap();
        offers.extend(world_core::family_weapons::offers().unwrap());
        let after = Shop::new(&supplier, before.actor(), offers).unwrap();
        let mut local = template.clone();
        local.zone = 1000;
        local.area_identity = supplier.identity();
        local.area_combat = world_core::area_combat::Population::new(&supplier);
        local.area_motion =
            world_core::area_motion::Motion::from_population(&supplier, &local.area_combat, None);
        local.area_shop = world_core::area_shop::Binding::new(&before);
        let first = Journal::new(&profile(), local.clone()).unwrap();
        let arrival = first.arrive(first.active(), template.clone()).unwrap();
        let old = first
            .travel(first.active(), arrival)
            .unwrap()
            .first_commit();
        let areas = vec![supplier, unrelated];
        assert!(old
            .adopt_combat_family_supplies(&areas, &before, &after)
            .is_err());
        let skills = old.adopt_combat_skill_extension(&areas).unwrap().unwrap();
        assert!(skills
            .adopt_combat_skill_extension(&areas)
            .unwrap()
            .is_none());
        assert!(skills
            .adopt_combat_family_supplies(&areas, &before, &after)
            .unwrap()
            .is_some());
        let bytes = old.encode().unwrap();
        assert_eq!(bytes[8..12], 78u32.to_le_bytes());
        let root = std::env::temp_dir().join(format!(
            "ffxi-combat-families-journal79-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &old).unwrap();
        assert!(store
            .adopt_combat_families(0, &areas, &before, &after)
            .is_err());
        assert!(store
            .adopt_combat_families(1, &areas[..1], &before, &after)
            .is_err());
        let mut duplicates = areas.clone();
        duplicates.push(areas[1].clone());
        assert!(store
            .adopt_combat_families(1, &duplicates, &before, &after)
            .is_err());
        let mut changed = after.offers().to_vec();
        changed[0].buy += 1;
        let changed = Shop::new(&areas[0], before.actor(), changed).unwrap();
        assert!(store
            .adopt_combat_families(1, &areas, &before, &changed)
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&bytes)
        ));
        fs::write(&backup, b"conflict").unwrap();
        assert!(store
            .adopt_combat_families(1, &areas, &before, &after)
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        assert_eq!(fs::read(&backup).unwrap(), b"conflict");
        fs::remove_file(&backup).unwrap();
        assert!(store
            .adopt_combat_families(1, &areas, &before, &after)
            .unwrap());
        let upgraded = store.load().unwrap().unwrap();
        assert_eq!(upgraded.revision(), 2);
        assert_eq!(upgraded.encode().unwrap()[8..12], 79u32.to_le_bytes());
        for previous in old.visited_worlds() {
            let mut updated = (upgraded.record(previous.zone).unwrap()).clone();
            assert!(updated.tactical.skills.extension_enabled());
            assert_eq!(
                updated.tactical.skills.encode(),
                previous.tactical.skills.encode()
            );
            for skill in world_core::melee_skills::Skill::EXTENDED {
                assert_eq!(updated.tactical.skills.raw(skill), 0);
            }
            {
                let portable_data = updated.data_mut();
                portable_data.tactical.skills.restore_extension(
                    &[0; world_core::melee_skills::EXTENSION_RECORD_SIZE],
                    portable_data.career,
                )
            }
            .unwrap();
            if previous.zone == 1000 {
                assert_eq!(
                    updated.area_shop,
                    world_core::area_shop::Binding::new(&after)
                );
            }
            updated.area_shop = previous.area_shop;
            assert_eq!(updated.clone(), previous);
        }
        let adopted_bytes = fs::read(store.path()).unwrap();
        assert!(!store
            .adopt_combat_families(2, &areas, &before, &after)
            .unwrap());
        assert!(!store.adopt_combat_skill_extension(2, &areas).unwrap());
        assert!(!store
            .adopt_combat_family_supplies(2, &areas, &before, &after)
            .unwrap());
        assert!(store
            .adopt_combat_families(1, &areas, &before, &after)
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), adopted_bytes);
        let mut downgrade = upgraded.active();
        {
            let portable_data = downgrade.data_mut();
            portable_data.tactical.skills.restore_extension(
                &[0; world_core::melee_skills::EXTENSION_RECORD_SIZE],
                portable_data.career,
            )
        }
        .unwrap();
        assert!(upgraded.checkpoint(downgrade.clone()).is_err());
        let mut destination = (upgraded.record(1000).unwrap()).clone();
        {
            let portable_data = destination.data_mut();
            portable_data.tactical.skills.restore_extension(
                &[0; world_core::melee_skills::EXTENSION_RECORD_SIZE],
                portable_data.career,
            )
        }
        .unwrap();
        let arrival = upgraded
            .arrive(upgraded.active(), destination.clone())
            .unwrap();
        assert!(arrival.tactical.skills.extension_enabled());
        let travelled = upgraded.travel(upgraded.active(), arrival).unwrap();
        assert!(!migration_required(&upgraded, &travelled, false).unwrap());
        store.commit(Some(upgraded.revision()), &travelled).unwrap();
        assert_eq!(store.load().unwrap().unwrap(), travelled);
        assert_eq!(fs::read(&backup).unwrap(), bytes);
        assert_eq!(
            fs::read_dir(&root)
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "bak"))
                .count(),
            1
        );
        let mut future = travelled.encode().unwrap();
        future[8..12].copy_from_slice(&85u32.to_le_bytes());
        let end = future.len() - 8;
        let hash = fingerprint(&future[..end]);
        future[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Journal::decode(&future).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn progression_supplies_exact_backup_all_visits_idempotence_and_no_grants() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_shop::Definition as Shop,
        };
        let (_, paid) = crate::save::tests::physical_samples();
        let mut authority = crate::save::tests::damage_recovery_authority(paid.clone());
        for _ in 37..420 {
            authority.advance(1. / 60.).unwrap();
        }
        let mut template =
            crate::snapshot_checkpoint(&(authority.checkpoint()), 42, crate::saved_camera(&(paid)));
        template.wallet = template.wallet.prepare();
        // Isolate supplier adoption from first-time empty wallet/storage setup.
        let mut storage = [0; world_core::storage::RECORD_SIZE];
        storage[..4].copy_from_slice(b"STO1");
        storage[4..8].copy_from_slice(&1u32.to_le_bytes());
        template.storage = world_core::storage::Storage::decode(&storage, template.career).unwrap();
        let mut areas = Vec::new();
        let mut before = Vec::new();
        let mut after = Vec::new();
        for (i, (actor, ordinal)) in world_core::progression_gear::SUPPLIERS
            .into_iter()
            .enumerate()
        {
            let area = Definition::new_with_spawn(
                Binding {
                    scene: 1000 + i as u64,
                    area_ordinal: ordinal,
                    entity_slot: 6964 + i as u32,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: actor,
                    source_row: 1,
                    name: format!("Supplier{i}"),
                    home: glam::Vec3::ZERO,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                }],
                glam::Vec3::ZERO,
            )
            .unwrap();
            let old = Shop::new(
                &area,
                actor,
                world_core::progression_gear::predecessor_offers(actor).unwrap(),
            )
            .unwrap();
            after.push(world_core::progression_gear::extend_shop(&area, &old).unwrap());
            before.push(old);
            areas.push(area);
        }
        let bind = |i: usize| {
            let area = &areas[i];
            let mut s = template.clone();
            s.zone = area.binding().scene;
            s.area_identity = area.identity();
            s.area_combat = world_core::area_combat::Population::new(area);
            s.area_motion =
                world_core::area_motion::Motion::from_population(area, &s.area_combat, None);
            s.area_shop = world_core::area_shop::Binding::new(&before[i]);
            s.clone()
        };
        let unrelated = Definition::new_with_spawn(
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
        .unwrap();
        let first = Journal::new(&profile(), template.clone()).unwrap();
        let arrival = first.arrive(first.active(), bind(0)).unwrap();
        let first = first.travel(first.active(), arrival.clone()).unwrap();
        let arrival = first.arrive(first.active(), bind(1)).unwrap();
        let old = first
            .travel(first.active(), arrival.clone())
            .unwrap()
            .first_commit();
        areas.push(unrelated);
        let bytes = old.encode().unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-progression-supplies-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &old).unwrap();
        assert!(store
            .adopt_progression_supplies(0, &areas, &before, &after)
            .is_err());
        assert!(store
            .adopt_progression_supplies(1, &areas[..1], &before, &after)
            .is_err());
        let mut duplicate = areas.clone();
        duplicate.push(areas[1].clone());
        assert!(store
            .adopt_progression_supplies(1, &duplicate, &before, &after)
            .is_err());
        assert!(store
            .adopt_progression_supplies(1, &areas, &before[..1], &after)
            .is_err());
        assert!(store
            .adopt_progression_supplies(1, &areas, &before, &after[..1])
            .is_err());
        let mut unadopted = old.clone();
        unadopted.records[0].party_battle.physical = Default::default();
        assert!(unadopted
            .adopt_progression_supplies(&areas, &before, &after)
            .is_err());
        let (_, fighting) = crate::save::tests::field_magic_samples();
        let busy = Journal::new(&profile(), fighting).unwrap();
        assert!(busy
            .adopt_progression_supplies(&areas, &before, &after)
            .is_err());
        let mut changed = after.clone();
        let mut offers = after[0].offers().to_vec();
        offers
            .iter_mut()
            .find(|o| !world_core::progression_gear::contains(o.item))
            .unwrap()
            .buy += 1;
        changed[0] = Shop::new(&areas[0], before[0].actor(), offers).unwrap();
        assert!(store
            .adopt_progression_supplies(1, &areas, &before, &changed)
            .is_err());
        let mut offers = after[0].offers().to_vec();
        offers
            .iter_mut()
            .find(|o| world_core::progression_gear::contains(o.item))
            .unwrap()
            .buy += 1;
        changed[0] = Shop::new(&areas[0], before[0].actor(), offers).unwrap();
        assert!(store
            .adopt_progression_supplies(1, &areas, &before, &changed)
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&bytes)
        ));
        fs::write(&backup, b"conflict").unwrap();
        assert!(store
            .adopt_progression_supplies(1, &areas, &before, &after)
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        fs::remove_file(&backup).unwrap();
        assert!(store
            .adopt_progression_supplies(1, &areas, &before, &after)
            .unwrap());
        let upgraded = store.load().unwrap().unwrap();
        assert_eq!(upgraded.revision(), 2);
        assert_eq!(upgraded.encode().unwrap()[8..12], 78u32.to_le_bytes());
        for previous in old.visited_worlds() {
            let mut updated = (upgraded.record(previous.zone).unwrap()).clone();
            if let Some(i) = areas[..2]
                .iter()
                .position(|a| a.binding().scene == previous.zone)
            {
                assert_eq!(
                    updated.area_shop,
                    world_core::area_shop::Binding::new(&after[i])
                );
            } else {
                assert_eq!(updated.clone(), previous);
            }
            updated.area_shop = previous.area_shop;
            assert_eq!(updated.clone(), previous);
        }
        let adopted_bytes = fs::read(store.path()).unwrap();
        assert!(!store
            .adopt_progression_supplies(2, &areas, &before, &after)
            .unwrap());
        assert!(store
            .adopt_progression_supplies(1, &areas, &before, &after)
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), adopted_bytes);
        assert_eq!(fs::read(&backup).unwrap(), bytes);
        let mut downgraded = upgraded.active();
        downgraded.area_shop = old.active().area_shop;
        assert!(upgraded.checkpoint(downgraded.clone()).is_err());
        let mut acquired = upgraded.active();
        let weapon =
            world_core::progression_gear::offers_for(world_core::progression_gear::WEAPON_SUPPLIER)
                .unwrap()[0]
                .item;
        let armor =
            world_core::progression_gear::offers_for(world_core::progression_gear::ARMOR_SUPPLIER)
                .unwrap()[0]
                .item;
        assert!(acquired.inventory.add(weapon, 1));
        assert!(acquired.inventory.add(armor, 1));
        assert!({
            let portable_data = acquired.data_mut();
            portable_data
                .storage
                .transfer(&mut portable_data.inventory, armor, 1, 1, true)
        });
        let saved = upgraded.checkpoint(acquired.clone()).unwrap();
        assert!(!migration_required(&upgraded, &saved, false).unwrap());
        store.commit(Some(upgraded.revision()), &saved).unwrap();
        let arrival = saved.arrive(acquired.clone(), template.clone()).unwrap();
        assert_eq!(arrival.inventory, acquired.inventory);
        assert_eq!(arrival.storage, acquired.storage);
        let travelled = saved.travel(acquired.clone(), arrival.clone()).unwrap();
        assert!(!migration_required(&saved, &travelled, false).unwrap());
        store.commit(Some(saved.revision()), &travelled).unwrap();
        assert_eq!(store.load().unwrap().unwrap(), travelled);
        assert_eq!(fs::read(&backup).unwrap(), bytes);
        assert_eq!(
            fs::read_dir(&root)
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "bak"))
                .count(),
            1
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn endgame_supplies_exact_backup_all_visits_idempotence_and_equipped_modifier() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_shop::Definition as Shop,
            equipment_mods::{Active, Kind},
            inventory::Item,
            loadout::Slot,
        };
        let (_, paid) = crate::save::tests::physical_samples();
        let mut authority = crate::save::tests::damage_recovery_authority(paid.clone());
        for _ in 37..420 {
            authority.advance(1. / 60.).unwrap();
        }
        let mut template =
            crate::snapshot_checkpoint(&(authority.checkpoint()), 42, crate::saved_camera(&(paid)));
        template.wallet = template.wallet.prepare();
        // A save104 character: the JAB8 adoption bit is the only version input here.
        assert!({
            let portable_data = template.data_mut();
            portable_data
                .merit_weapon_skills
                .adopt(portable_data.career, true)
        }
        .unwrap());
        // Isolate supplier adoption from first-time empty wallet/storage setup.
        let mut storage = [0; world_core::storage::RECORD_SIZE];
        storage[..4].copy_from_slice(b"STO1");
        storage[4..8].copy_from_slice(&1u32.to_le_bytes());
        template.storage = world_core::storage::Storage::decode(&storage, template.career).unwrap();
        // The authored rows gate on main-job level 70-75; the earned level-cap
        // career and its limit-break proof are built through the strict codecs.
        let initial = template.career;
        let rules = world_core::campaign::level_seventy_rules().unwrap();
        let mut encoded = initial
            .encode(world_core::job_content::rules_for(initial).unwrap())
            .unwrap();
        encoded[8..16].copy_from_slice(&rules.identity().to_le_bytes());
        // The main job's earned EXP sits at the record's ordinary xp offset.
        let xp = 16 + (template.career.main().unwrap() as usize - 1) * 4;
        encoded[xp..xp + 4].copy_from_slice(
            &world_core::campaign::progression()
                .unwrap()
                .threshold(70)
                .unwrap()
                .to_le_bytes(),
        );
        let career = world_core::jobs::Career::decode(&encoded, rules).unwrap();
        assert_eq!(
            world_core::melee_skills::career_level(career),
            world_core::equipment_mods::LEVEL_MIN
        );
        let mut proof = [0; world_core::limit_break::RECORD_SIZE];
        proof[..8].copy_from_slice(b"FFXILIMT");
        proof[8..12].copy_from_slice(&4u32.to_le_bytes());
        proof[12..16].copy_from_slice(
            &(world_core::limit_break::QUEST_ID | (2u32 << 8) | (15 << 10)).to_le_bytes(),
        );
        let identity = world_core::limit_break::identity()
            ^ world_core::limit_break::mountains::identity()
            ^ world_core::limit_break::crests::identity()
            ^ world_core::limit_break::clouds::identity();
        proof[16..24].copy_from_slice(&identity.to_le_bytes());
        proof[24] = 2;
        proof[25] = 2 | (7 << 2);
        proof[26] = 2 | (7 << 2) | (5 << 5);
        proof[27] = 15;
        template.limit_break = world_core::limit_break::Progress::decode(&proof, career).unwrap();
        template.career = career;
        // The r90-ish stock: predecessor + leveling + the packs that shipped before.
        let mut areas = Vec::new();
        let mut before = Vec::new();
        let mut after = Vec::new();
        for (i, (actor, ordinal)) in world_core::endgame_gear::SUPPLIERS.into_iter().enumerate() {
            let area = Definition::new_with_spawn(
                Binding {
                    scene: 1000 + i as u64,
                    area_ordinal: ordinal,
                    entity_slot: 6964 + i as u32,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: actor,
                    source_row: 1,
                    name: format!("Endgame supplier{i}"),
                    home: glam::Vec3::ZERO,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                }],
                glam::Vec3::ZERO,
            )
            .unwrap();
            let old = Shop::new(
                &area,
                actor,
                world_core::endgame_gear::predecessor_stock(actor).unwrap(),
            )
            .unwrap();
            let mut stock = old.offers().to_vec();
            stock.extend(world_core::endgame_gear::offers_for(actor).unwrap());
            after.push(Shop::new(&area, actor, stock).unwrap());
            before.push(old);
            areas.push(area);
        }
        assert_eq!(
            (before[0].offers().len(), before[1].offers().len()),
            (60, 62)
        );
        assert_eq!((after[0].offers().len(), after[1].offers().len()), (62, 66));
        let bind = |i: usize| {
            let area = &areas[i];
            let mut s = template.clone();
            s.zone = area.binding().scene;
            s.area_identity = area.identity();
            s.area_combat = world_core::area_combat::Population::new(area);
            s.area_motion =
                world_core::area_motion::Motion::from_population(area, &s.area_combat, None);
            s.area_shop = world_core::area_shop::Binding::new(&before[i]);
            s.clone()
        };
        let unrelated = Definition::new_with_spawn(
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
        .unwrap();
        let first = Journal::new(&profile(), template.clone()).unwrap();
        let arrival = first.arrive(first.active(), bind(0)).unwrap();
        let first = first.travel(first.active(), arrival.clone()).unwrap();
        let arrival = first.arrive(first.active(), bind(1)).unwrap();
        let old = first
            .travel(first.active(), arrival.clone())
            .unwrap()
            .first_commit();
        areas.push(unrelated);
        let bytes = old.encode().unwrap();
        // The old save loads as journal r90 at the frozen JAB8 record extent.
        assert_eq!(bytes[8..12], 90u32.to_le_bytes());
        assert_eq!(
            bytes.len(),
            crate::journal::HEADER + old.visited_worlds().count() * crate::save::JAB8_SIZE + 8
        );
        let root = std::env::temp_dir().join(format!(
            "ffxi-endgame-supplies-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &old).unwrap();
        // Refusals keep the file, the revision and the backup untouched.
        assert!(store
            .adopt_endgame_supplies(0, &areas, &before, &after)
            .is_err());
        assert!(store
            .adopt_endgame_supplies(1, &areas[..1], &before, &after)
            .is_err());
        let mut duplicate = areas.clone();
        duplicate.push(areas[1].clone());
        assert!(store
            .adopt_endgame_supplies(1, &duplicate, &before, &after)
            .is_err());
        assert!(store
            .adopt_endgame_supplies(1, &areas, &before[..1], &after)
            .is_err());
        assert!(store
            .adopt_endgame_supplies(1, &areas, &before, &after[..1])
            .is_err());
        // An already-endgame precursor cannot adopt twice, and a partial or
        // repriced delta is refused rather than written.
        assert!(old.adopt_endgame_supplies(&areas, &after, &after).is_err());
        let mut partial = after.clone();
        partial[1] = before[1].clone();
        assert!(store
            .adopt_endgame_supplies(1, &areas, &before, &partial)
            .is_err());
        let mut repriced = after.clone();
        let mut offers = after[1].offers().to_vec();
        offers
            .iter_mut()
            .find(|o| world_core::endgame_gear::contains(o.item))
            .unwrap()
            .buy += 1;
        repriced[1] = Shop::new(&areas[1], before[1].actor(), offers).unwrap();
        assert!(store
            .adopt_endgame_supplies(1, &areas, &before, &repriced)
            .is_err());
        let mut legacy = after.clone();
        let mut offers = after[0].offers().to_vec();
        offers
            .iter_mut()
            .find(|o| !world_core::endgame_gear::contains(o.item))
            .unwrap()
            .buy += 1;
        legacy[0] = Shop::new(&areas[0], before[0].actor(), offers).unwrap();
        assert!(store
            .adopt_endgame_supplies(1, &areas, &before, &legacy)
            .is_err());
        let mut unadopted = old.clone();
        unadopted.records[0].party_battle.physical = Default::default();
        assert!(unadopted
            .adopt_endgame_supplies(&areas, &before, &after)
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&bytes)
        ));
        fs::write(&backup, b"conflict").unwrap();
        assert!(store
            .adopt_endgame_supplies(1, &areas, &before, &after)
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        fs::remove_file(&backup).unwrap();
        // One atomic revision, exact predecessor backup, both visited bindings rebound.
        assert!(store
            .adopt_endgame_supplies(1, &areas, &before, &after)
            .unwrap());
        let upgraded = store.load().unwrap().unwrap();
        // One journal revision (r90 -> r91 in production) and no other move.
        assert_eq!(upgraded.revision(), old.revision() + 1);
        assert_eq!(upgraded.encode().unwrap()[8..12], 90u32.to_le_bytes());
        assert_eq!(
            upgraded.encode().unwrap().len(),
            crate::journal::HEADER + upgraded.visited_worlds().count() * crate::save::JAB8_SIZE + 8
        );
        for previous in old.visited_worlds() {
            let mut updated = (upgraded.record(previous.zone).unwrap()).clone();
            if let Some(i) = areas[..2]
                .iter()
                .position(|a| a.binding().scene == previous.zone)
            {
                assert_eq!(
                    updated.area_shop,
                    world_core::area_shop::Binding::new(&after[i])
                );
            } else {
                assert_eq!(updated.clone(), previous);
            }
            updated.area_shop = previous.area_shop;
            assert_eq!(updated.clone(), previous);
        }
        let adopted_bytes = fs::read(store.path()).unwrap();
        assert!(!store
            .adopt_endgame_supplies(upgraded.revision(), &areas, &before, &after)
            .unwrap());
        assert!(store
            .adopt_endgame_supplies(old.revision(), &areas, &before, &after)
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), adopted_bytes);
        assert_eq!(fs::read(&backup).unwrap(), bytes);
        assert_eq!(
            fs::read_dir(&root)
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "bak"))
                .count(),
            1
        );
        // An old save loads and the adopted shops sell all six owned items; the
        // equipped one activates its authored EQG1 modifier. No grants: the gil
        // is spent and every item is bought.
        let mut bought = upgraded.active();
        let mut funded = [0; world_core::currency::RECORD_SIZE];
        funded[..4].copy_from_slice(b"GIL1");
        funded[8..16].copy_from_slice(&world_core::currency::rules_identity().to_le_bytes());
        funded[16..20].copy_from_slice(&300_000u32.to_le_bytes());
        bought.wallet = world_core::currency::Wallet::decode(&funded).unwrap();
        // Both adopted shops sell the complete authored stock at the authored price.
        for row in world_core::endgame_gear::rows().unwrap() {
            let shop = after
                .iter()
                .find(|shop| shop.actor() == row.supplier)
                .unwrap();
            assert_eq!(
                shop.offer(row.item),
                Some(world_core::area_shop::Offer {
                    item: row.item,
                    buy: row.buy,
                    sell: 0,
                })
            );
        }
        // The four armor rows are bought (the two ranged rows need the separately
        // adopted ranged rules before they may be carried).
        for shop in &after {
            for offer in shop.offers() {
                if world_core::equipment_mods::armor_definition(offer.item).is_some() {
                    {
                        let portable_data = bought.data_mut();
                        shop.trade(
                            &mut portable_data.inventory,
                            &mut portable_data.wallet,
                            offer.item,
                            1,
                            false,
                        )
                    }
                    .unwrap();
                }
            }
        }
        for row in world_core::endgame_gear::rows().unwrap() {
            assert_eq!(
                bought.inventory.count(row.item) > 0,
                world_core::equipment_mods::armor_definition(row.item).is_some()
            );
        }
        assert_eq!(bought.wallet.gil(), 300_000 - 160_000);
        assert_eq!(Active::of(bought.inventory), Active::default());
        assert!({
            let portable_data = bought.data_mut();
            portable_data.inventory.equip_slot(
                Slot::Back,
                Some(Item::AuthoredHasteGear),
                portable_data.career,
            )
        });
        assert!(Active::of(bought.inventory).contains(Kind::Haste));
        assert_eq!(
            world_core::equipment_mods::cast_percent(bought.inventory),
            85
        );
        assert_eq!(old.active().encode()[8..12], 104u32.to_le_bytes());
        let saved = upgraded.checkpoint(bought.clone()).unwrap();
        assert_eq!(saved.active().inventory, bought.inventory);
        // Frozen extents and versions: the adoption writes no new save byte and
        // adds no record; only the journal revision moves.
        assert_eq!(crate::save::WEAPON_UNLOCKS_SIZE, 22_698);
        assert_eq!(crate::save::JAB8_SIZE, 22_827);
        // The two in-place record revisions are untouched by this stock.
        assert_eq!(
            world_core::weapon_skills::REVISION1_IDENTITY,
            0xf983_4d2b_b8a1_3f52
        );
        assert_eq!(world_core::steal::REVISION1_IDENTITY, 0xeb0d_9473_7053_c30d);
        let saved_bytes = saved.active().encode();
        assert_eq!(saved_bytes.len(), crate::save::JAB8_SIZE);
        assert_eq!(saved_bytes[8..12], 104u32.to_le_bytes());
        assert!(!migration_required(&upgraded, &saved, false).unwrap());
        store.commit(Some(upgraded.revision()), &saved).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), bytes);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn physical_journal78_exact_backup_cas_downgrade_and_travel() {
        let (old, paid) = crate::save::tests::physical_samples();
        let before = Journal::new(&profile(), old.clone())
            .unwrap()
            .first_commit();
        let bytes = before.encode().unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-physical-journal78-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &before).unwrap();
        let next = before.checkpoint(paid.clone()).unwrap();
        assert_eq!(next.encode().unwrap()[8..12], 78u32.to_le_bytes());
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&bytes)
        ));
        fs::write(&backup, b"conflict").unwrap();
        assert!(store.commit(Some(1), &next).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        fs::remove_file(&backup).unwrap();
        store.commit(Some(1), &next).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), bytes);
        assert_eq!(store.load().unwrap().unwrap(), next);
        assert!(next.checkpoint(old.clone()).is_err());
        assert!(store.commit(Some(1), &next).is_err());
        let mut a = crate::save::tests::damage_recovery_authority(paid.clone());
        for _ in 37..420 {
            a.advance(1. / 60.).unwrap();
        }
        let done = crate::snapshot_checkpoint(&(a.checkpoint()), 42, crate::saved_camera(&(paid)));
        let finished = next.checkpoint(done.clone()).unwrap();
        assert!(!migration_required(&next, &finished, false).unwrap());
        store.commit(Some(next.revision()), &finished).unwrap();
        assert_eq!(finished.active().party_battle.enhancing.player_raw(), 10);
        let mut destination = old.clone();
        destination.zone += 1;
        let arrival = finished.arrive(done.clone(), destination).unwrap();
        assert_eq!(arrival.party_battle.enhancing, done.party_battle.enhancing);
        assert_eq!(
            arrival.party_battle.absorption,
            done.party_battle.absorption
        );
        assert_eq!(arrival.party_battle.physical, done.party_battle.physical);
        assert_eq!(
            arrival.party_battle.attributes,
            done.party_battle.attributes
        );
        assert_eq!(arrival.tactical.skills, done.tactical.skills);
        assert_eq!(arrival.magic.mana, done.magic.mana);
        assert_eq!(arrival.inventory, done.inventory);
        let travelled = finished.travel(done.clone(), arrival.clone()).unwrap();
        assert!(!migration_required(&finished, &travelled, false).unwrap());
        store.commit(Some(finished.revision()), &travelled).unwrap();
        assert_eq!(store.load().unwrap().unwrap(), travelled);
        let back = travelled.arrive(arrival.clone(), old).unwrap();
        assert!(back.party_battle.physical.enabled());
        assert_eq!(back.inventory, done.inventory);
        assert_eq!(back.tactical.skills, done.tactical.skills);
        let returned = travelled.travel(arrival, back).unwrap();
        assert!(!migration_required(&travelled, &returned, false).unwrap());
        store.commit(Some(travelled.revision()), &returned).unwrap();
        assert_eq!(store.load().unwrap().unwrap(), returned);
        assert_eq!(
            fs::read_dir(store.path().parent().unwrap())
                .unwrap()
                .filter_map(Result::ok)
                .filter(|e| e.path().extension().is_some_and(|v| v == "bak"))
                .count(),
            1
        );
        let mut future = returned.encode().unwrap();
        future[8..12].copy_from_slice(&85u32.to_le_bytes());
        let end = future.len() - 8;
        let h = fingerprint(&future[..end]);
        future[end..].copy_from_slice(&h.to_le_bytes());
        assert!(Journal::decode(&future).is_err());
        assert_eq!(fs::read(&backup).unwrap(), bytes);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn physical_store_adoption_exact_visits_atomic_idempotent_and_no_grants() {
        use world_core::area::{Binding, Definition};
        let (paid, _) = crate::save::tests::physical_samples();
        let mut authority = crate::save::tests::damage_recovery_authority(paid.clone());
        for _ in 37..420 {
            authority.advance(1. / 60.).unwrap();
        }
        let template =
            crate::snapshot_checkpoint(&(authority.checkpoint()), 42, crate::saved_camera(&(paid)));
        let area = |scene, source| {
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: 100,
                    entity_slot: 6820,
                    entity_source: source,
                    area_source: 92,
                },
                vec![],
                glam::Vec3::ZERO,
            )
            .unwrap()
        };
        let areas = vec![area(42, 91), area(43, 91)];
        let bind = |area: &Definition| {
            let mut s = template.clone();
            s.zone = area.binding().scene;
            s.area_identity = area.identity();
            s.area_combat = world_core::area_combat::Population::new(area);
            s.area_motion =
                world_core::area_motion::Motion::from_population(area, &s.area_combat, None);
            s
        };
        let first = Journal::new(&profile(), bind(&areas[0])).unwrap();
        let arrival = {
            let portable_data = &first;
            portable_data.arrive(portable_data.active(), bind(&areas[1]))
        }
        .unwrap();
        let old = {
            let portable_data = &first;
            portable_data.travel(portable_data.active(), arrival.clone())
        }
        .unwrap()
        .first_commit();
        let bytes = old.encode().unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-physical-adoption-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &old).unwrap();
        for invalid in [
            vec![area(42, 91)],
            vec![area(42, 91), area(43, 99)],
            vec![area(42, 91), area(43, 91), area(43, 99)],
            vec![area(42, 91), area(43, 91), area(43, 91)],
        ] {
            assert!(store.adopt_physical(1, &invalid).is_err());
            assert_eq!(fs::read(store.path()).unwrap(), bytes);
        }
        assert!(store.adopt_physical(0, &areas).is_err());
        let (_, mut fighting) = crate::save::tests::field_magic_samples();
        {
            let portable_data = fighting.data_mut();
            portable_data.party_battle.attributes.adopt(
                portable_data.career,
                portable_data.inventory,
                true,
            )
        }
        .unwrap();
        assert!(fighting.practice.is_some_and(|round| round.active()));
        let busy = Journal::new(&profile(), fighting).unwrap().first_commit();
        let busy_bytes = busy.encode().unwrap();
        let busy_root = root.join("combat");
        let busy_store = Store::new(&busy_root, &profile()).unwrap();
        busy_store.commit(None, &busy).unwrap();
        let error = busy_store.adopt_physical(1, &areas).unwrap_err();
        assert!(error.contains("Finish combat"), "{error}");
        assert_eq!(fs::read(busy_store.path()).unwrap(), busy_bytes);
        assert_eq!(busy.encode().unwrap(), busy_bytes);
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&bytes)
        ));
        fs::write(&backup, b"conflict").unwrap();
        assert!(store.adopt_physical(1, &areas).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        assert_eq!(fs::read(&backup).unwrap(), b"conflict");
        fs::remove_file(&backup).unwrap();
        assert!(store.adopt_physical(1, &areas).unwrap());
        let next = store.load().unwrap().unwrap();
        assert_eq!(next.revision(), 2);
        assert_eq!(next.encode().unwrap()[8..12], 78u32.to_le_bytes());
        assert_eq!(next.world_count(), old.world_count());
        for previous in old.visited_worlds() {
            let mut updated = (next.record(previous.zone).unwrap()).clone();
            assert!(updated.party_battle.physical.enabled());
            updated.party_battle.physical = Default::default();
            assert_eq!(updated.clone(), previous);
        }
        assert_eq!(fs::read(&backup).unwrap(), bytes);
        let adopted_bytes = fs::read(store.path()).unwrap();
        assert!(!store.adopt_physical(2, &areas).unwrap());
        assert!(store.adopt_physical(1, &areas).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), adopted_bytes);
        assert_eq!(fs::read(&backup).unwrap(), bytes);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn attributes_journal77_exact_backup_cas_downgrade_and_travel() {
        let (old, paid) = crate::save::tests::attribute_samples();
        let before = Journal::new(&profile(), old.clone())
            .unwrap()
            .first_commit();
        let bytes = before.encode().unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-stoneskin-journal76-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &before).unwrap();
        let next = before.checkpoint(paid.clone()).unwrap();
        assert_eq!(next.encode().unwrap()[8..12], 77u32.to_le_bytes());
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&bytes)
        ));
        fs::write(&backup, b"conflict").unwrap();
        assert!(store.commit(Some(1), &next).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        fs::remove_file(&backup).unwrap();
        store.commit(Some(1), &next).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), bytes);
        assert_eq!(store.load().unwrap().unwrap(), next);
        assert!(next.checkpoint(old.clone()).is_err());
        assert!(store.commit(Some(1), &next).is_err());
        let mut a = crate::save::tests::damage_recovery_authority(paid.clone());
        for _ in 37..420 {
            a.advance(1. / 60.).unwrap();
        }
        let done = crate::snapshot_checkpoint(&(a.checkpoint()), 42, crate::saved_camera(&(paid)));
        let finished = next.checkpoint(done.clone()).unwrap();
        store.commit(Some(next.revision()), &finished).unwrap();
        assert_eq!(finished.active().party_battle.enhancing.player_raw(), 10);
        let mut destination = old;
        destination.zone += 1;
        let arrival = finished.arrive(done.clone(), destination).unwrap();
        assert_eq!(arrival.party_battle.enhancing, done.party_battle.enhancing);
        assert_eq!(
            arrival.party_battle.absorption,
            done.party_battle.absorption
        );
        assert_eq!(arrival.magic.mana, done.magic.mana);
        assert_eq!(arrival.inventory, done.inventory);
        let travelled = finished.travel(done.clone(), arrival).unwrap();
        store.commit(Some(finished.revision()), &travelled).unwrap();
        assert_eq!(store.load().unwrap().unwrap(), travelled);
        let mut future = travelled.encode().unwrap();
        future[8..12].copy_from_slice(&85u32.to_le_bytes());
        let end = future.len() - 8;
        let h = fingerprint(&future[..end]);
        future[end..].copy_from_slice(&h.to_le_bytes());
        assert!(Journal::decode(&future).is_err());
        assert_eq!(fs::read(&backup).unwrap(), bytes);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn absorption_journal75_backs_up_exact_bytes_rejects_downgrade_and_retains_pool_on_travel() {
        let (old, adopted) = crate::save::tests::absorption_samples();
        let profile = profile();
        let before = Journal::new(&profile, old.clone()).unwrap().first_commit();
        let original = before.encode().unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-absorption-journal75-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(&root, &profile).unwrap();
        store.commit(None, &before).unwrap();
        let next = before.checkpoint(adopted.clone()).unwrap();
        assert_eq!(next.encode().unwrap()[8..12], 75u32.to_le_bytes());
        assert!(migration_required(&before, &next, false).unwrap());
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        fs::write(&backup, b"conflict").unwrap();
        assert!(store.commit(Some(1), &next).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        fs::remove_file(&backup).unwrap();
        store.commit(Some(1), &next).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), original);
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded, next);
        assert!(loaded.checkpoint(old.clone()).is_err());
        assert!(store.commit(Some(1), &next).is_err());
        let mut a = crate::save::tests::damage_recovery_authority(adopted);
        for _ in 0..143 {
            a.advance(1. / 60.).unwrap();
        }
        let outgoing =
            crate::snapshot_checkpoint(&(a.checkpoint()), old.zone, crate::saved_camera(&(old)));
        let done = loaded.checkpoint(outgoing.clone()).unwrap();
        assert!(!migration_required(&loaded, &done, false).unwrap());
        store.commit(Some(loaded.revision()), &done).unwrap();
        let mut incoming = old;
        incoming.zone = 43;
        let area = world_core::area::Definition::new_with_spawn(
            world_core::area::Binding {
                scene: 43,
                area_ordinal: 101,
                entity_slot: 6821,
                entity_source: 91,
                area_source: 92,
            },
            vec![],
            glam::Vec3::ZERO,
        )
        .unwrap();
        incoming.area_identity = area.identity();
        incoming.area_combat = world_core::area_combat::Population::new(&area);
        incoming.area_motion =
            world_core::area_motion::Motion::from_population(&area, &incoming.area_combat, None);
        let arrival = done.arrive(outgoing.clone(), incoming).unwrap();
        assert_eq!(
            arrival.party_battle.absorption,
            outgoing.party_battle.absorption
        );
        assert_eq!(arrival.inventory, outgoing.inventory);
        assert_eq!(arrival.health.hp, outgoing.health.hp);
        assert_eq!(arrival.magic.mana, outgoing.magic.mana);
        let travelled = done.travel(outgoing.clone(), arrival).unwrap();
        store.commit(Some(done.revision()), &travelled).unwrap();
        assert_eq!(store.load().unwrap().unwrap(), travelled);
        assert_eq!(fs::read(&backup).unwrap(), original);
        let mut expired = travelled.active();
        for _ in 0..600 {
            expired.party_battle.absorption.tick();
        }
        assert!(expired.party_battle.absorption.enabled());
        assert_eq!(expired.party_battle.absorption.at(0).capacity, 0);
        let finished = travelled.checkpoint(expired.clone()).unwrap();
        assert!(!migration_required(&travelled, &finished, false).unwrap());
        store.commit(Some(travelled.revision()), &finished).unwrap();
        assert_eq!(
            fs::read_dir(&root)
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "bak"))
                .count(),
            1
        );
        let mut future = finished.encode().unwrap();
        future[8..12].copy_from_slice(&85u32.to_le_bytes());
        let tail = future.len() - 8;
        let hash = fingerprint(&future[..tail]);
        future[tail..].copy_from_slice(&hash.to_le_bytes());
        assert!(Journal::decode(&future).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn remedy_journal74_backs_up_exact_bytes_and_retains_stocks_costs_and_refs_on_travel() {
        let (old, paid) = crate::save::tests::remedy_samples();
        let profile = profile();
        let before = Journal::new(&profile, old.clone()).unwrap().first_commit();
        let original = before.encode().unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-remedy-journal74-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(&root, &profile).unwrap();
        store.commit(None, &before).unwrap();
        let next = before.checkpoint(paid.clone()).unwrap();
        assert_eq!(next.encode().unwrap()[8..12], 74u32.to_le_bytes());
        assert!(migration_required(&before, &next, false).unwrap());
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        fs::write(&backup, b"conflict").unwrap();
        assert!(store.commit(Some(1), &next).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        fs::remove_file(&backup).unwrap();
        store.commit(Some(1), &next).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), original);
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded, next);
        assert!(loaded.checkpoint(old.clone()).is_err());
        assert!(store.commit(Some(1), &next).is_err());
        let mut a = crate::save::tests::damage_recovery_authority(paid.clone());
        for _ in 0..143 {
            a.advance(1. / 60.).unwrap();
        }
        let outgoing =
            crate::snapshot_checkpoint(&(a.checkpoint()), 42, crate::saved_camera(&(paid)));
        assert_eq!(
            outgoing
                .inventory
                .count(world_core::inventory::Item::Antidote),
            2
        );
        assert!(outgoing.medicine.extra_enabled());
        let done = loaded.checkpoint(outgoing.clone()).unwrap();
        assert!(!migration_required(&loaded, &done, false).unwrap());
        store.commit(Some(loaded.revision()), &done).unwrap();
        let mut incoming = old;
        incoming.zone = 43;
        let area = world_core::area::Definition::new_with_spawn(
            world_core::area::Binding {
                scene: 43,
                area_ordinal: 101,
                entity_slot: 6821,
                entity_source: 91,
                area_source: 92,
            },
            vec![],
            glam::Vec3::ZERO,
        )
        .unwrap();
        incoming.area_identity = area.identity();
        incoming.area_combat = world_core::area_combat::Population::new(&area);
        incoming.area_motion =
            world_core::area_motion::Motion::from_population(&area, &incoming.area_combat, None);
        let arrival = done.arrive(outgoing.clone(), incoming).unwrap();
        assert_eq!(arrival.medicine, outgoing.medicine);
        assert_eq!(arrival.inventory, outgoing.inventory);
        let travelled = done.travel(outgoing.clone(), arrival).unwrap();
        store.commit(Some(done.revision()), &travelled).unwrap();
        assert_eq!(store.load().unwrap().unwrap(), travelled);
        assert_eq!(fs::read(&backup).unwrap(), original);
        assert_eq!(
            fs::read_dir(&root)
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|v| v == "bak"))
                .count(),
            1
        );
        let mut future = travelled.encode().unwrap();
        future[8..12].copy_from_slice(&85u32.to_le_bytes());
        let end = future.len() - 8;
        let hash = fingerprint(&future[..end]);
        future[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Journal::decode(&future).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn elemental_area_supply_upgrade_preserves_records_and_exact_backup() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_shop, elemental_area_magic,
        };
        let supplier = elemental_area_magic::SUPPLIER;
        let area = |scene, ordinal, actors| {
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: ordinal,
                    entity_slot: 6720 + u32::from(ordinal),
                    entity_source: 1,
                    area_source: 2,
                },
                actors,
                glam::Vec3::ZERO,
            )
            .unwrap()
        };
        let areas = vec![
            area(
                42,
                232,
                vec![Actor {
                    id: supplier,
                    source_row: 1,
                    name: "Fontoumant".into(),
                    home: glam::Vec3::new(2., 0., 2.),
                    radius: 0.3,
                    height: 1.,
                    role: Role::Interactable,
                }],
            ),
            area(43, 231, vec![]),
        ];
        let before =
            area_shop::Definition::new(&areas[0], supplier, vec![world_core::medicine::offer()])
                .unwrap();
        let after = elemental_area_magic::extend_shop(&areas[0], &before).unwrap();
        let (template, _) = crate::save::tests::remedy_samples();
        let bind = |area: &Definition| {
            let mut s = template.clone();
            s.zone = area.binding().scene;
            s.area_identity = area.identity();
            s.area_combat = world_core::area_combat::Population::new(area);
            s.area_motion =
                world_core::area_motion::Motion::from_population(area, &s.area_combat, None);
            s.area_shop = if area.binding().scene == 42 {
                area_shop::Binding::new(&before)
            } else {
                Default::default()
            };
            s.wallet = s.wallet.prepare();
            s
        };
        let profile = profile();
        let first = Journal::new(&profile, bind(&areas[0])).unwrap();
        let incoming = {
            let portable_data = &first;
            portable_data.arrive(portable_data.active(), bind(&areas[1]))
        }
        .unwrap();
        let old = {
            let portable_data = &first;
            portable_data.travel(portable_data.active(), incoming.clone())
        }
        .unwrap()
        .first_commit();
        let original = old.encode().unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-elemental-area-supplies-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(&root, &profile).unwrap();
        store.commit(None, &old).unwrap();
        assert!(store
            .adopt_elemental_area_supplies(1, &areas[..1], &before, &after)
            .is_err());
        let mut wrong = after.offers().to_vec();
        wrong
            .iter_mut()
            .find(|o| o.item == world_core::spellbook::Scroll::Stonega.item())
            .unwrap()
            .buy += 1;
        let wrong = area_shop::Definition::new(&areas[0], supplier, wrong).unwrap();
        assert!(store
            .adopt_elemental_area_supplies(1, &areas, &before, &wrong)
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        assert!(store
            .adopt_elemental_area_supplies(1, &areas, &before, &after)
            .unwrap());
        let next = store.load().unwrap().unwrap();
        for previous in old.visited_worlds() {
            let mut updated = (next.record(previous.zone).unwrap()).clone();
            if previous.zone == 42 {
                assert_eq!(updated.area_shop, area_shop::Binding::new(&after));
                updated.area_shop = previous.area_shop;
            }
            assert_eq!(updated.clone(), previous);
        }
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        assert!(!store
            .adopt_elemental_area_supplies(2, &areas, &before, &after)
            .unwrap());
        assert!(store
            .adopt_elemental_area_supplies(1, &areas, &before, &after)
            .is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn complete_magic_supply_upgrade_preserves_records_and_exact_backup() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_shop, complete_magic,
        };
        let supplier = complete_magic::SUPPLIER;
        let area = |scene, ordinal, actors| {
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: ordinal,
                    entity_slot: 6720 + u32::from(ordinal),
                    entity_source: 1,
                    area_source: 2,
                },
                actors,
                glam::Vec3::ZERO,
            )
            .unwrap()
        };
        let areas = vec![
            area(
                42,
                232,
                vec![Actor {
                    id: supplier,
                    source_row: 1,
                    name: "Fontoumant".into(),
                    home: glam::Vec3::new(2., 0., 2.),
                    radius: 0.3,
                    height: 1.,
                    role: Role::Interactable,
                }],
            ),
            area(43, 231, vec![]),
        ];
        let before =
            area_shop::Definition::new(&areas[0], supplier, vec![world_core::medicine::offer()])
                .unwrap();
        let after = complete_magic::extend_shop(&areas[0], &before).unwrap();
        let (template, _) = crate::save::tests::remedy_samples();
        let bind = |area: &Definition| {
            let mut s = template.clone();
            s.zone = area.binding().scene;
            s.area_identity = area.identity();
            s.area_combat = world_core::area_combat::Population::new(area);
            s.area_motion =
                world_core::area_motion::Motion::from_population(area, &s.area_combat, None);
            s.area_shop = if area.binding().scene == 42 {
                area_shop::Binding::new(&before)
            } else {
                Default::default()
            };
            s.wallet = s.wallet.prepare();
            s
        };
        let profile = profile();
        let first = Journal::new(&profile, bind(&areas[0])).unwrap();
        let incoming = {
            let portable_data = &first;
            portable_data.arrive(portable_data.active(), bind(&areas[1]))
        }
        .unwrap();
        let old = {
            let portable_data = &first;
            portable_data.travel(portable_data.active(), incoming.clone())
        }
        .unwrap()
        .first_commit();
        let original = old.encode().unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-complete-magic-supplies-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(&root, &profile).unwrap();
        store.commit(None, &old).unwrap();
        assert!(store
            .adopt_complete_magic_supplies(1, &areas[..1], &before, &after)
            .is_err());
        let mut wrong = after.offers().to_vec();
        wrong
            .iter_mut()
            .find(|o| o.item == world_core::spellbook::Scroll::Warp.item())
            .unwrap()
            .buy += 1;
        let wrong = area_shop::Definition::new(&areas[0], supplier, wrong).unwrap();
        assert!(store
            .adopt_complete_magic_supplies(1, &areas, &before, &wrong)
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        assert!(store
            .adopt_complete_magic_supplies(1, &areas, &before, &after)
            .unwrap());
        let next = store.load().unwrap().unwrap();
        for previous in old.visited_worlds() {
            let mut updated = (next.record(previous.zone).unwrap()).clone();
            if previous.zone == 42 {
                assert_eq!(updated.area_shop, area_shop::Binding::new(&after));
                updated.area_shop = previous.area_shop;
            }
            assert_eq!(updated.clone(), previous);
        }
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        assert!(!store
            .adopt_complete_magic_supplies(2, &areas, &before, &after)
            .unwrap());
        assert!(store
            .adopt_complete_magic_supplies(1, &areas, &before, &after)
            .is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn remedy_supply_upgrade_changes_only_the_binding_and_repeats_without_grants() {
        remedy_supply_upgrade(false);
        remedy_supply_upgrade(true);
    }
    fn remedy_supply_upgrade(has_old_remedies: bool) {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_shop, medicine,
        };
        let supplier = world_core::additional_magic::SUPPLIER;
        let area = |scene, ordinal, actors| {
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: ordinal,
                    entity_slot: 6720 + u32::from(ordinal),
                    entity_source: 1,
                    area_source: 2,
                },
                actors,
                glam::Vec3::ZERO,
            )
            .unwrap()
        };
        let areas = vec![
            area(
                42,
                230,
                vec![Actor {
                    id: supplier,
                    source_row: 1,
                    name: "Valeriano".into(),
                    home: glam::Vec3::new(2., 0., 2.),
                    radius: 0.3,
                    height: 1.,
                    role: Role::Interactable,
                }],
            ),
            area(43, 231, vec![]),
        ];
        let mut predecessor = vec![medicine::offer()];
        if has_old_remedies {
            predecessor.extend(
                [
                    world_core::inventory::Item::Antidote,
                    world_core::inventory::Item::EyeDrops,
                ]
                .map(medicine::remedy_offer),
            );
        }
        let before = area_shop::Definition::new(&areas[0], supplier, predecessor).unwrap();
        let mut offers = before.offers().to_vec();
        offers.extend(
            medicine::DAMAGE_ITEMS
                .into_iter()
                .filter(|i| before.offer(*i).is_none())
                .map(medicine::remedy_offer),
        );
        let after = area_shop::Definition::new(&areas[0], supplier, offers).unwrap();
        let (template, _) = crate::save::tests::remedy_samples();
        let bind = |area: &Definition| {
            let mut s = template.clone();
            s.zone = area.binding().scene;
            s.area_identity = area.identity();
            s.area_combat = world_core::area_combat::Population::new(area);
            s.area_motion =
                world_core::area_motion::Motion::from_population(area, &s.area_combat, None);
            s.area_shop = if area.binding().scene == 42 {
                area_shop::Binding::new(&before)
            } else {
                Default::default()
            };
            s.wallet = s.wallet.prepare();
            s
        };
        let profile = profile();
        let first = Journal::new(&profile, bind(&areas[0])).unwrap();
        let incoming = {
            let portable_data = &first;
            portable_data.arrive(portable_data.active(), bind(&areas[1]))
        }
        .unwrap();
        let old = {
            let portable_data = &first;
            portable_data.travel(portable_data.active(), incoming.clone())
        }
        .unwrap()
        .first_commit();
        let original = old.encode().unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-remedy-supplies-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            crate::test_dir_serial()
        ));
        let store = Store::new(&root, &profile).unwrap();
        store.commit(None, &old).unwrap();
        assert!(store
            .adopt_remedy_supplies(1, &areas[..1], &before, &after)
            .is_err());
        let mut wrong = after.offers().to_vec();
        wrong
            .iter_mut()
            .find(|o| o.item == world_core::inventory::Item::Antidote)
            .unwrap()
            .buy += 1;
        let wrong = area_shop::Definition::new(&areas[0], supplier, wrong).unwrap();
        assert!(store
            .adopt_remedy_supplies(1, &areas, &before, &wrong)
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        assert!(store
            .adopt_remedy_supplies(1, &areas, &before, &after)
            .unwrap());
        let next = store.load().unwrap().unwrap();
        for previous in old.visited_worlds() {
            let mut updated = (next.record(previous.zone).unwrap()).clone();
            if previous.zone == 42 {
                assert_eq!(updated.area_shop, area_shop::Binding::new(&after));
                updated.area_shop = previous.area_shop;
            }
            assert_eq!(updated.clone(), previous);
        }
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        assert!(!store
            .adopt_remedy_supplies(2, &areas, &before, &after)
            .unwrap());
        assert!(store
            .adopt_remedy_supplies(1, &areas, &before, &after)
            .is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn stoneskin_supply_upgrade_changes_only_the_binding_and_repeats_without_grants() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_shop, medicine,
        };
        let supplier = world_core::additional_magic::SUPPLIER;
        let area = |scene, ordinal, actors| {
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: ordinal,
                    entity_slot: 6720 + u32::from(ordinal),
                    entity_source: 1,
                    area_source: 2,
                },
                actors,
                glam::Vec3::ZERO,
            )
            .unwrap()
        };
        let areas = vec![
            area(
                42,
                230,
                vec![Actor {
                    id: supplier,
                    source_row: 1,
                    name: "Valeriano".into(),
                    home: glam::Vec3::new(2., 0., 2.),
                    radius: 0.3,
                    height: 1.,
                    role: Role::Interactable,
                }],
            ),
            area(43, 231, vec![]),
        ];
        let before = area_shop::Definition::new(
            &areas[0],
            supplier,
            world_core::additional_magic::EVERY
                .map(world_core::additional_magic::offer)
                .into_iter()
                .chain([medicine::offer()])
                .collect(),
        )
        .unwrap();
        let mut offers = before.offers().to_vec();
        offers.push(world_core::stoneskin::offer());
        let after = area_shop::Definition::new(&areas[0], supplier, offers).unwrap();
        let (template, _) = crate::save::tests::remedy_samples();
        let bind = |area: &Definition| {
            let mut s = template.clone();
            s.zone = area.binding().scene;
            s.area_identity = area.identity();
            s.area_combat = world_core::area_combat::Population::new(area);
            s.area_motion =
                world_core::area_motion::Motion::from_population(area, &s.area_combat, None);
            s.area_shop = if area.binding().scene == 42 {
                area_shop::Binding::new(&before)
            } else {
                Default::default()
            };
            s.wallet = s.wallet.prepare();
            s
        };
        let profile = profile();
        let first = Journal::new(&profile, bind(&areas[0])).unwrap();
        let incoming = {
            let portable_data = &first;
            portable_data.arrive(portable_data.active(), bind(&areas[1]))
        }
        .unwrap();
        let old = {
            let portable_data = &first;
            portable_data.travel(portable_data.active(), incoming.clone())
        }
        .unwrap()
        .first_commit();
        let original = old.encode().unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-stoneskin-supplies-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(&root, &profile).unwrap();
        store.commit(None, &old).unwrap();
        assert!(store
            .adopt_stoneskin_supplies(1, &areas[..1], &before, &after)
            .is_err());
        let mut wrong = after.offers().to_vec();
        wrong
            .iter_mut()
            .find(|o| o.item == world_core::inventory::Item::StoneskinScroll)
            .unwrap()
            .buy += 1;
        let wrong = area_shop::Definition::new(&areas[0], supplier, wrong).unwrap();
        assert!(store
            .adopt_stoneskin_supplies(1, &areas, &before, &wrong)
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        assert!(store
            .adopt_stoneskin_supplies(1, &areas, &before, &after)
            .unwrap());
        let next = store.load().unwrap().unwrap();
        for previous in old.visited_worlds() {
            let mut updated = (next.record(previous.zone).unwrap()).clone();
            if previous.zone == 42 {
                assert_eq!(updated.area_shop, area_shop::Binding::new(&after));
                updated.area_shop = previous.area_shop;
            }
            assert_eq!(updated.clone(), previous);
        }
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        assert!(!store
            .adopt_stoneskin_supplies(2, &areas, &before, &after)
            .unwrap());
        assert!(store
            .adopt_stoneskin_supplies(1, &areas, &before, &after)
            .is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn attributes_supply_upgrade_changes_only_the_binding_and_repeats_without_grants() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_shop, medicine,
        };
        let supplier = world_core::additional_magic::SUPPLIER;
        let area = |scene, ordinal, actors| {
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: ordinal,
                    entity_slot: 6720 + u32::from(ordinal),
                    entity_source: 1,
                    area_source: 2,
                },
                actors,
                glam::Vec3::ZERO,
            )
            .unwrap()
        };
        let areas = vec![
            area(
                42,
                230,
                vec![Actor {
                    id: supplier,
                    source_row: 1,
                    name: "Valeriano".into(),
                    home: glam::Vec3::new(2., 0., 2.),
                    radius: 0.3,
                    height: 1.,
                    role: Role::Interactable,
                }],
            ),
            area(43, 231, vec![]),
        ];
        let before = area_shop::Definition::new(
            &areas[0],
            supplier,
            world_core::additional_magic::EVERY
                .map(world_core::additional_magic::offer)
                .into_iter()
                .chain([medicine::offer(), world_core::stoneskin::offer()])
                .collect(),
        )
        .unwrap();
        let mut offers = before.offers().to_vec();
        offers.extend(world_core::stat_gear::offers().unwrap());
        let after = area_shop::Definition::new(&areas[0], supplier, offers).unwrap();
        let (template, _) = crate::save::tests::remedy_samples();
        let bind = |area: &Definition| {
            let mut s = template.clone();
            s.zone = area.binding().scene;
            s.area_identity = area.identity();
            s.area_combat = world_core::area_combat::Population::new(area);
            s.area_motion =
                world_core::area_motion::Motion::from_population(area, &s.area_combat, None);
            s.area_shop = if area.binding().scene == 42 {
                area_shop::Binding::new(&before)
            } else {
                Default::default()
            };
            s.wallet = s.wallet.prepare();
            s
        };
        let profile = profile();
        let first = Journal::new(&profile, bind(&areas[0])).unwrap();
        let incoming = {
            let portable_data = &first;
            portable_data.arrive(portable_data.active(), bind(&areas[1]))
        }
        .unwrap();
        let old = {
            let portable_data = &first;
            portable_data.travel(portable_data.active(), incoming.clone())
        }
        .unwrap()
        .first_commit();
        let original = old.encode().unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-attribute-supplies-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(&root, &profile).unwrap();
        store.commit(None, &old).unwrap();
        assert!(store
            .adopt_attribute_supplies(1, &areas[..1], &before, &after)
            .is_err());
        let mut wrong = after.offers().to_vec();
        wrong
            .iter_mut()
            .find(|o| o.item == world_core::inventory::Item::SaintlyRing)
            .unwrap()
            .buy += 1;
        let wrong = area_shop::Definition::new(&areas[0], supplier, wrong).unwrap();
        assert!(store
            .adopt_attribute_supplies(1, &areas, &before, &wrong)
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        assert!(store
            .adopt_attribute_supplies(1, &areas, &before, &after)
            .unwrap());
        let next = store.load().unwrap().unwrap();
        for previous in old.visited_worlds() {
            let mut updated = (next.record(previous.zone).unwrap()).clone();
            if previous.zone == 42 {
                assert_eq!(updated.area_shop, area_shop::Binding::new(&after));
                updated.area_shop = previous.area_shop;
            }
            assert_eq!(updated.clone(), previous);
        }
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        assert!(!store
            .adopt_attribute_supplies(2, &areas, &before, &after)
            .unwrap());
        assert!(store
            .adopt_attribute_supplies(1, &areas, &before, &after)
            .is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn field_cast_journal73_adopts_once_exact_backup_rejects_downgrade_and_retains_travel_marker() {
        use world_core::authority::{Command, Request};
        let (old, paid) = crate::save::tests::field_magic_samples();
        let before = Journal::new(&profile(), old.clone())
            .unwrap()
            .first_commit();
        let original = before.encode().unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-field-magic-journal73-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &before).unwrap();
        let next = before.checkpoint(paid.clone()).unwrap();
        assert_eq!(next.encode().unwrap()[8..12], 73u32.to_le_bytes());
        assert!(migration_required(&before, &next, false).unwrap());
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r{}-{:016x}.bak",
            before.revision(),
            fingerprint(&original)
        ));
        fs::write(&backup, b"conflict").unwrap();
        assert!(store.commit(Some(before.revision()), &next).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        fs::remove_file(&backup).unwrap();
        store.commit(Some(before.revision()), &next).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), original);
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded, next);
        assert!(loaded.checkpoint(old.clone()).is_err());
        assert!(store.commit(Some(before.revision()), &next).is_err());
        let mut a = crate::save::tests::field_magic_authority(paid.clone());
        a.set_chase_range(0.);
        assert!(a
            .receive(
                &Request {
                    sequence: a.next_sequence(),
                    command: Command::Input {
                        movement: glam::Vec2::Y,
                        yaw: 0.
                    }
                }
                .encode()
                .unwrap()
            )
            .unwrap());
        for _ in 0..360 {
            if !a.state().practice.is_some_and(|r| r.active()) {
                break;
            }
            a.advance(1. / 60.).unwrap();
        }
        assert!(
            a.state()
                .practice
                .is_some_and(|r| r.outcome == world_core::practice::Outcome::Stopped),
            "{:?}",
            a.state().practice
        );
        assert!(a
            .receive(
                &Request {
                    sequence: a.next_sequence(),
                    command: Command::Input {
                        movement: glam::Vec2::ZERO,
                        yaw: 0.
                    }
                }
                .encode()
                .unwrap()
            )
            .unwrap());
        let departed =
            crate::snapshot_checkpoint(&(a.checkpoint()), 42, crate::saved_camera(&(paid)));
        assert!(departed.field_magic.enabled());
        assert!(departed.field_magic.ids().next().is_none());
        let done = loaded.checkpoint(departed.clone()).unwrap();
        assert!(!migration_required(&loaded, &done, false).unwrap());
        store.commit(Some(loaded.revision()), &done).unwrap();
        let mut incoming = old;
        incoming.zone = 43;
        let area = world_core::area::Definition::new_with_spawn(
            world_core::area::Binding {
                scene: 43,
                area_ordinal: 101,
                entity_slot: 6821,
                entity_source: 91,
                area_source: 92,
            },
            vec![],
            glam::Vec3::ZERO,
        )
        .unwrap();
        incoming.area_identity = area.identity();
        incoming.area_combat = world_core::area_combat::Population::new(&area);
        incoming.area_motion =
            world_core::area_motion::Motion::from_population(&area, &incoming.area_combat, None);
        let arrival = done.arrive(departed.clone(), incoming).unwrap();
        assert!(arrival.field_magic.enabled());
        assert!(arrival.field_magic.ids().next().is_none());
        let travelled = done.travel(departed.clone(), arrival).unwrap();
        assert!(!migration_required(&done, &travelled, false).unwrap());
        store.commit(Some(done.revision()), &travelled).unwrap();
        assert_eq!(store.load().unwrap().unwrap(), travelled);
        assert_eq!(fs::read(&backup).unwrap(), original);
        assert_eq!(
            fs::read_dir(&root)
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|v| v == "bak"))
                .count(),
            1
        );
        let mut future = travelled.encode().unwrap();
        future[8..12].copy_from_slice(&85u32.to_le_bytes());
        let end = future.len() - 8;
        let hash = fingerprint(&future[..end]);
        future[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Journal::decode(&future).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn npc_recovery_revision_two_backs_up_same_version_and_preserves_paid_travel_state() {
        use world_core::party::Member;
        let (old, paid) = crate::save::tests::damage_recovery_samples();
        let before = Journal::new(&profile(), old.clone())
            .unwrap()
            .first_commit();
        let original = before.encode().unwrap();
        assert_eq!(original[8..12], 72u32.to_le_bytes());
        let root = std::env::temp_dir().join(format!(
            "ffxi-npc-recovery-rev2-journal-{}",
            std::process::id()
        ));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &before).unwrap();
        let next = before.checkpoint(paid.clone()).unwrap();
        assert_eq!(next.encode().unwrap()[8..12], 72u32.to_le_bytes());
        assert!(migration_required(&before, &next, false).unwrap());
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r{}-{:016x}.bak",
            before.revision(),
            fingerprint(&original)
        ));
        fs::write(&backup, b"conflict").unwrap();
        assert!(store.commit(Some(before.revision()), &next).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        fs::remove_file(&backup).unwrap();
        store.commit(Some(before.revision()), &next).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), original);
        let loaded = Store::new(&root, &profile())
            .unwrap()
            .load()
            .unwrap()
            .unwrap();
        assert_eq!(loaded, next);
        assert!(loaded.checkpoint(old.clone()).is_err());
        let mut incoming = old.clone();
        incoming.zone += 1;
        let area = world_core::area::Definition::new_with_spawn(
            world_core::area::Binding {
                scene: incoming.zone,
                area_ordinal: 101,
                entity_slot: 6821,
                entity_source: 91,
                area_source: 92,
            },
            vec![],
            glam::Vec3::ZERO,
        )
        .unwrap();
        incoming.area_identity = area.identity();
        incoming.area_combat = world_core::area_combat::Population::new(&area);
        incoming.area_motion =
            world_core::area_motion::Motion::from_population(&area, &incoming.area_combat, None);
        incoming.party_battle = incoming.party_battle.without_poses();
        let cancelled = loaded.arrive(paid.clone(), incoming.clone()).unwrap();
        assert!(cancelled
            .party_battle
            .casting_pose(Member::SanDoriaHealer)
            .is_none());
        assert_eq!(
            cancelled.party_battle.actor(Member::SanDoriaHealer).mp,
            paid.party_battle.actor(Member::SanDoriaHealer).mp
        );
        assert_eq!(
            cancelled.party_battle.spell_recast(
                Member::SanDoriaHealer,
                world_core::spellbook::Spell::Poisona
            ),
            paid.party_battle.spell_recast(
                Member::SanDoriaHealer,
                world_core::spellbook::Spell::Poisona
            )
        );
        let arrival = cancelled;
        assert_eq!(arrival.party_battle.recovery_revision(), 2);
        assert_eq!(
            arrival.party_battle.actor(Member::SanDoriaHealer).mp,
            paid.party_battle.actor(Member::SanDoriaHealer).mp
        );
        let travelled = loaded.travel(paid, arrival).unwrap();
        assert!(!migration_required(&loaded, &travelled, false).unwrap());
        store.commit(Some(loaded.revision()), &travelled).unwrap();
        assert_eq!(store.load().unwrap().unwrap(), travelled);
        assert_eq!(fs::read(&backup).unwrap(), original);
        assert_eq!(
            fs::read_dir(&root)
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "bak"))
                .count(),
            1
        );
        assert!(store.commit(Some(before.revision()), &next).is_err());
        let mut group = old;
        group.afflictions.apply(
            Member::SanDoriaHealer as u8,
            world_core::friendly_afflictions::Effect::Poison,
            900,
        );
        assert!(group.tactical.abilities.begin(
            Member::SanDoriaHealer as u8,
            world_core::job_abilities::Ability::DivineSeal,
            true,
        ));
        let mut a = crate::save::tests::damage_recovery_authority(group.clone());
        a.advance(1. / 60.).unwrap();
        let sealed =
            crate::snapshot_checkpoint(&(a.checkpoint()), 42, crate::saved_camera(&(group)));
        assert!(sealed
            .tactical
            .abilities
            .sealed_spell(Member::SanDoriaHealer as u8)
            .is_some());
        let sealed_journal = Journal::new(&profile(), sealed.clone()).unwrap();
        let arrival = sealed_journal.arrive(sealed.clone(), incoming).unwrap();
        assert_eq!(
            arrival
                .tactical
                .abilities
                .sealed_spell(Member::SanDoriaHealer as u8),
            None
        );
        assert_eq!(
            arrival.party_battle.actor(Member::SanDoriaHealer).mp,
            sealed.party_battle.actor(Member::SanDoriaHealer).mp
        );
        assert_eq!(
            arrival.tactical.abilities.recast(
                Member::SanDoriaHealer as u8,
                world_core::job_abilities::Ability::DivineSeal
            ),
            sealed.tactical.abilities.recast(
                Member::SanDoriaHealer as u8,
                world_core::job_abilities::Ability::DivineSeal
            )
        );
        assert!(sealed_journal.travel(sealed.clone(), arrival).is_ok());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn convert_revision_backs_up_same_version_journal_once_and_preserves_resources_on_travel() {
        use world_core::job_abilities::Ability;
        let mut old = crate::save::tests::support_sample();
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
        old.tactical.abilities.begin(0, Ability::Chakra, true);
        let mut other = old.clone();
        other.zone += 1;
        let prior = Journal::new(&profile(), old.clone()).unwrap();
        let prior = prior
            .travel(old.clone(), other.clone())
            .unwrap()
            .first_commit();
        let original = prior.encode().unwrap();
        assert_eq!(original[8..12], 70u32.to_le_bytes());
        let root =
            std::env::temp_dir().join(format!("ffxi-convert-journal-{}", std::process::id()));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &prior).unwrap();
        let mut used = prior.active();
        used.health.hp = 17;
        used.magic.mana = world_core::resources::caps(used.career).mp;
        assert!(used.tactical.abilities.begin(0, Ability::Convert, true));
        let upgraded = prior.checkpoint(used.clone()).unwrap();
        assert_eq!(upgraded.encode().unwrap()[8..12], 70u32.to_le_bytes());
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r{}-{:016x}.bak",
            prior.revision(),
            fingerprint(&original)
        ));
        fs::write(&backup, b"conflicting backup").unwrap();
        assert!(store.commit(Some(prior.revision()), &upgraded).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        fs::remove_file(&backup).unwrap();
        store.commit(Some(prior.revision()), &upgraded).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), original);
        let restored = Store::new(&root, &profile())
            .unwrap()
            .load()
            .unwrap()
            .unwrap();
        assert_eq!(restored, upgraded);
        assert!(
            restored.checkpoint(other.clone()).is_err(),
            "rev2 must not downgrade to rev1"
        );
        let incoming = (restored.record(old.zone).unwrap()).clone();
        let arrival = restored.arrive(used.clone(), incoming.clone()).unwrap();
        assert_eq!(arrival.health, used.health);
        assert_eq!(arrival.magic, used.magic);
        assert_eq!(arrival.tactical.abilities, used.tactical.abilities);
        let travelled = restored.travel(used.clone(), arrival).unwrap();
        store.commit(Some(restored.revision()), &travelled).unwrap();
        let continued = store.load().unwrap().unwrap();
        let mut expired = continued.active();
        for _ in 0..36_000 {
            expired.tactical.abilities.tick();
        }
        assert_eq!(expired.tactical.abilities.extension_revision(), 2);
        let ready = continued.checkpoint(expired.clone()).unwrap();
        store.commit(Some(continued.revision()), &ready).unwrap();
        assert_eq!(store.load().unwrap().unwrap(), ready);
        assert_eq!(ready.active().health, used.health);
        assert_eq!(ready.active().magic, used.magic);
        assert_eq!(fs::read(&backup).unwrap(), original);
        assert_eq!(
            fs::read_dir(&root)
                .unwrap()
                .filter_map(Result::ok)
                .filter(|entry| entry.path().extension().is_some_and(|e| e == "bak"))
                .count(),
            1
        );
        assert!(store.commit(Some(prior.revision()), &upgraded).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn journal70_instant_cooldown_backs_up_once_and_travels_through_fresh_disk_loads() {
        use world_core::job_abilities::Ability;
        let mut old = crate::save::tests::support_sample();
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
        let mut other = old.clone();
        other.zone += 1;
        let prior = Journal::new(&profile(), old.clone()).unwrap();
        let prior = prior
            .travel(old.clone(), other.clone())
            .unwrap()
            .first_commit();
        let original = prior.encode().unwrap();
        assert_eq!(original[8..12], 52u32.to_le_bytes());
        let root =
            std::env::temp_dir().join(format!("ffxi-instant-journal70-{}", std::process::id()));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &prior).unwrap();
        let mut used = prior.active();
        assert!(used.tactical.abilities.begin(0, Ability::Chakra, true));
        for _ in 0..37 {
            used.tactical.abilities.tick();
        }
        let upgraded = prior.checkpoint(used.clone()).unwrap();
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r{}-{:016x}.bak",
            prior.revision(),
            fingerprint(&original)
        ));
        fs::write(&backup, b"conflicting backup").unwrap();
        assert!(store.commit(Some(prior.revision()), &upgraded).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        fs::remove_file(&backup).unwrap();
        store.commit(Some(prior.revision()), &upgraded).unwrap();
        let restored = Store::new(&root, &profile())
            .unwrap()
            .load()
            .unwrap()
            .unwrap();
        assert_eq!(restored, upgraded);
        assert_eq!(restored.encode().unwrap()[8..12], 70u32.to_le_bytes());
        assert_eq!(fs::read(&backup).unwrap(), original);
        let incoming = (restored.record(old.zone).unwrap()).clone();
        let arrival = restored.arrive(used.clone(), incoming.clone()).unwrap();
        assert_eq!(arrival.tactical.abilities, used.tactical.abilities);
        assert_eq!(arrival.inventory, used.inventory);
        assert_eq!(arrival.magic, used.magic);
        assert_eq!(arrival.health, used.health);
        let travelled = restored.travel(used.clone(), arrival).unwrap();
        store.commit(Some(restored.revision()), &travelled).unwrap();
        let continued = store.load().unwrap().unwrap();
        assert_eq!(
            continued
                .active()
                .tactical
                .abilities
                .recast(0, Ability::Chakra),
            17_963
        );
        assert!(continued.checkpoint(old.clone()).is_err());
        let mut expired = continued.active();
        for _ in 37..18_000 {
            expired.tactical.abilities.tick();
        }
        let ready = continued.checkpoint(expired.clone()).unwrap();
        store.commit(Some(continued.revision()), &ready).unwrap();
        assert_eq!(store.load().unwrap().unwrap(), ready);
        assert_eq!(ready.encode().unwrap()[8..12], 70u32.to_le_bytes());
        assert_eq!(fs::read(&backup).unwrap(), original);
        let backups = fs::read_dir(&root)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.path().extension().is_some_and(|e| e == "bak"))
            .count();
        assert_eq!(backups, 1);
        assert!(store.commit(Some(prior.revision()), &upgraded).is_err());
        assert_eq!(store.load().unwrap().unwrap(), ready);
        let mut future = ready.encode().unwrap();
        future[8..12].copy_from_slice(&85u32.to_le_bytes());
        let end = future.len() - 8;
        let checksum = fingerprint(&future[..end]);
        future[end..].copy_from_slice(&checksum.to_le_bytes());
        assert!(Journal::decode(&future).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn journal68_roundtrips_adoption_without_downgrading_or_changing_resources() {
        let mut old = crate::save::ordinary_ability_tests::fountain_book_sample();
        {
            let portable_data = old.data_mut();
            portable_data.kazham.adopt(portable_data.career, true)
        }
        .unwrap();
        let prior = Journal::new(&profile(), old.clone()).unwrap();
        let original = prior.encode().unwrap();
        assert_eq!(original[8..12], 66u32.to_le_bytes());
        let mut upgraded = prior.clone();
        for record in &mut upgraded.records {
            {
                let portable_data = record.data_mut();
                portable_data.lightbringer.adopt(portable_data.finale, true)
            }
            .unwrap();
        }
        let bytes = upgraded.encode().unwrap();
        assert_eq!(bytes[8..12], 68u32.to_le_bytes());
        assert_eq!(Journal::decode(&bytes).unwrap(), upgraded);
        assert_eq!(Journal::decode(&original).unwrap(), prior);
        assert!(upgraded.upsert(old.clone()).is_err());
        let mut restored = upgraded.active();
        restored.lightbringer = old.lightbringer;
        assert_eq!(restored.clone(), old.clone());
    }
    #[test]
    fn lightbringer_adoption_backs_up_exact_journal_and_is_idempotent() {
        let mut old = crate::save::ordinary_ability_tests::fountain_book_sample();
        {
            let portable_data = old.data_mut();
            portable_data.kazham.adopt(portable_data.career, true)
        }
        .unwrap();
        let area = world_core::area::Definition::new_with_spawn(
            world_core::area::Binding {
                scene: old.zone,
                area_ordinal: 139,
                entity_slot: 6859,
                entity_source: 1,
                area_source: 2,
            },
            vec![],
            glam::Vec3::ZERO,
        )
        .unwrap();
        assert_eq!(area.identity(), old.area_identity);
        let journal = Journal::new(&profile(), old.clone()).unwrap();
        let original = journal.encode().unwrap();
        assert_eq!(original[8..12], 66u32.to_le_bytes());
        let root =
            std::env::temp_dir().join(format!("ffxi-lightbringer-adoption-{}", std::process::id()));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &journal).unwrap();
        assert!(store
            .upgrade_lightbringer(1, std::slice::from_ref(&area), None)
            .unwrap());
        let migrated = store.load().unwrap().unwrap();
        assert_eq!(migrated.revision(), 2);
        assert_eq!(migrated.encode().unwrap()[8..12], 68u32.to_le_bytes());
        let before = journal.active();
        let after = migrated.active();
        let mut normalized = after.clone();
        normalized.lightbringer = before.lightbringer;
        assert_eq!(
            normalized.clone(),
            before.clone(),
            "adoption changed earned/local state"
        );
        assert!(after.lightbringer.enabled());
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        let bytes = fs::read(store.path()).unwrap();
        assert!(!store
            .upgrade_lightbringer(2, std::slice::from_ref(&area), None)
            .unwrap());
        assert!(store.upgrade_lightbringer(1, &[area], None).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        let _ = fs::remove_dir_all(root);
    }
    #[test]
    fn lightbringer_population_and_adoption_commit_together() {
        use world_core::area::{Actor, Binding, Definition, Role};
        let mut old = crate::save::ordinary_ability_tests::fountain_book_sample();
        {
            let portable_data = old.data_mut();
            portable_data.kazham.adopt(portable_data.career, true)
        }
        .unwrap();
        let before_area = Definition::new_with_spawn(
            Binding {
                scene: old.zone,
                area_ordinal: 139,
                entity_slot: 6859,
                entity_source: 1,
                area_source: 2,
            },
            vec![],
            glam::Vec3::ZERO,
        )
        .unwrap();
        assert_eq!(before_area.identity(), old.area_identity);
        let after_area = Definition::new_with_spawn(
            before_area.binding(),
            vec![Actor {
                id: 0x0109_fffa,
                source_row: 1000,
                name: "Fixture Rahal".into(),
                home: glam::Vec3::new(4., 0., 0.),
                radius: 0.4,
                height: 1.7,
                role: Role::Interactable,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap();
        let collision = world_core::collision::CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]);
        let change = crate::population_migration::Change {
            expansion: None,
            before: &before_area,
            after: &after_area,
            collision: &collision,
            objective: None,
            loot: None,
            shop: None,
        };
        let journal = Journal::new(&profile(), old.clone()).unwrap();
        let original = journal.encode().unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-lightbringer-combined-upgrade-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &journal).unwrap();

        // Population validation can succeed while mission adoption fails. Neither
        // intermediate state nor a backup may escape the single transaction.
        assert!(store.upgrade_lightbringer(1, &[], Some(&change)).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert!(!backup.exists());

        assert!(store
            .upgrade_lightbringer(1, std::slice::from_ref(&after_area), Some(&change))
            .unwrap());
        let migrated = store.load().unwrap().unwrap();
        assert_eq!(migrated.revision(), 2);
        let record = migrated.active();
        assert_eq!(record.area_identity, after_area.identity());
        assert!(record.lightbringer.enabled());
        assert_eq!(fs::read(backup).unwrap(), original);
        let committed = fs::read(store.path()).unwrap();
        assert!(!store
            .upgrade_lightbringer(2, std::slice::from_ref(&after_area), Some(&change))
            .unwrap());
        assert_eq!(fs::read(store.path()).unwrap(), committed);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn fountain_adoption_backs_up_journal62_and_preserves_every_visited_record_idempotently() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            nation_mission::finale,
        };
        let area = |ordinal: u16, ids: &[(u32, Role)]| {
            Definition::new_with_spawn(
                Binding {
                    scene: world_core::landscapes::VERIFIED
                        .iter()
                        .find(|a| a.area == ordinal)
                        .unwrap()
                        .scene,
                    area_ordinal: ordinal,
                    entity_slot: 6720 + u32::from(ordinal),
                    entity_source: 1,
                    area_source: 2,
                },
                ids.iter()
                    .enumerate()
                    .map(|(i, (id, role))| Actor {
                        id: *id,
                        source_row: i as u32 + 1,
                        name: format!("Private Fountain {i}"),
                        role: *role,
                        home: glam::Vec3::new(8. * i as f32, 0., 8.),
                        radius: 0.3,
                        height: 1.8,
                    })
                    .collect(),
                glam::Vec3::ZERO,
            )
            .unwrap()
        };
        let areas = vec![
            area(
                230,
                &[
                    (world_core::nation_mission::ENDRACION, Role::Interactable),
                    (world_core::additional_magic::SUPPLIER, Role::Interactable),
                ],
            ),
            area(
                233,
                &[(
                    world_core::nation_mission::journey::HALVER,
                    Role::Interactable,
                )],
            ),
            area(231, &[]),
            area(
                208,
                &[
                    (finale::FOUNTAIN, Role::Interactable),
                    (finale::SEA_MONKS[0], Role::Hostile),
                    (finale::SEA_MONKS[1], Role::Hostile),
                ],
            ),
        ];
        assert!(finale::fountain::available_in(&areas).unwrap());
        let before_shop = world_core::area_shop::Definition::new(
            &areas[0],
            world_core::additional_magic::SUPPLIER,
            vec![world_core::area_shop::Offer {
                item: world_core::inventory::Item::TrainingSalve,
                buy: 5,
                sell: 0,
            }],
        )
        .unwrap();
        let mut offers = before_shop.offers().to_vec();
        offers
            .extend(world_core::additional_magic::SPELLS.map(world_core::additional_magic::offer));
        offers.push(world_core::medicine::offer());
        let after_shop =
            world_core::area_shop::Definition::new(&areas[0], before_shop.actor(), offers).unwrap();
        let bind = |a: &Definition| {
            let mut s = crate::save::ordinary_ability_tests::affliction_sample();
            s.secret_weapon = Default::default();
            s.zone = a.binding().scene;
            s.area_identity = a.identity();
            s.area_combat = world_core::area_combat::Population::new(a);
            s.area_motion =
                world_core::area_motion::Motion::from_population(a, &s.area_combat, None);
            s.wallet = s.wallet.prepare();
            if a.binding().area_ordinal == 230 {
                s.area_shop = world_core::area_shop::Binding::new(&before_shop);
            }
            s.validate().unwrap();
            s.clone()
        };
        let profile = Profile::new("FountainMigration".into()).unwrap();
        let root =
            std::env::temp_dir().join(format!("ffxi-fountain-adoption-{}", std::process::id()));
        let store = Store::new(&root, &profile).unwrap();
        let s = bind(&areas[0]);
        let first = Journal::new(&profile, s.clone()).unwrap();
        store.commit(None, &first).unwrap();
        let destination = first.arrive(s.clone(), bind(&areas[1])).unwrap();
        let old = first.travel(s.clone(), destination.clone()).unwrap();
        store.commit(Some(1), &old).unwrap();
        let original = fs::read(store.path()).unwrap();
        assert_eq!(original[8..12], 62u32.to_le_bytes());
        assert!(store.adopt_fountain(2, &areas[..3]).is_err());
        let mut wrong = areas.clone();
        let mut actors = wrong[0].actors().to_vec();
        actors[0].name.push_str(" changed");
        wrong[0] =
            Definition::new_with_spawn(wrong[0].binding(), actors, glam::Vec3::ZERO).unwrap();
        assert!(store.adopt_fountain(2, &wrong).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        assert!(store.adopt_fountain(2, &areas).unwrap());
        let next = store.load().unwrap().unwrap();
        assert_eq!(next.revision(), 3);
        for prior in old.visited_worlds() {
            let mut after = (next.record(prior.zone).unwrap()).clone();
            assert!(after.finale.enabled());
            assert_eq!(after.finale.active(), None);
            after.finale = prior.finale;
            assert_eq!(
                after.clone(),
                prior,
                "adoption changed earned or local state"
            );
        }
        let bytes = fs::read(store.path()).unwrap();
        assert_eq!(bytes[8..12], 63u32.to_le_bytes());
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r2-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(&backup).unwrap(), original);
        assert!(!store.adopt_fountain(3, &areas).unwrap());
        assert!(store.adopt_fountain(2, &areas).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        assert_eq!(fs::read(backup).unwrap(), original);
        let mut downgrade = next.active();
        downgrade.finale = Default::default();
        assert!(next.checkpoint(downgrade.clone()).is_err());
        assert!(store
            .upgrade_fountain_recovery(3, &areas[..3], &before_shop, &after_shop)
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        let mut wrong_offers = after_shop.offers().to_vec();
        let row = wrong_offers
            .iter_mut()
            .find(|o| o.item == world_core::inventory::Item::TrainingSalve)
            .unwrap();
        row.buy += 1;
        let changed_shop =
            world_core::area_shop::Definition::new(&areas[0], after_shop.actor(), wrong_offers)
                .unwrap();
        assert!(store
            .upgrade_fountain_recovery(3, &areas, &before_shop, &changed_shop)
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        assert!(store
            .upgrade_fountain_recovery(3, &areas, &before_shop, &after_shop)
            .unwrap());
        let current = store.load().unwrap().unwrap();
        assert_eq!(current.revision(), 4);
        for prior in next.visited_worlds() {
            let mut after = (current.record(prior.zone).unwrap()).clone();
            assert!(
                after.medicine.enabled()
                    && after.real_magic.additional_enabled()
                    && after.party_battle.additional_enabled()
            );
            assert_eq!(
                after
                    .medicine
                    .stock(world_core::party::Member::SanDoriaHealer),
                0
            );
            after.medicine = prior.medicine;
            after.real_magic = prior.real_magic;
            after.party_battle = prior.party_battle;
            if prior.zone == areas[0].binding().scene {
                assert_eq!(
                    after.area_shop,
                    world_core::area_shop::Binding::new(&after_shop)
                );
                after.area_shop = prior.area_shop;
            }
            assert_eq!(
                after.clone(),
                prior,
                "combined adoption changed earned/cost/local state"
            );
        }
        let committed = fs::read(store.path()).unwrap();
        assert_eq!(committed[8..12], 65u32.to_le_bytes());
        let combined_backup = store.path().with_extension(format!(
            "journeys.before-migration-r3-{:016x}.bak",
            fingerprint(&bytes)
        ));
        assert_eq!(fs::read(combined_backup).unwrap(), bytes);
        assert!(!store
            .upgrade_fountain_recovery(4, &areas, &before_shop, &after_shop)
            .unwrap());
        assert_eq!(fs::read(store.path()).unwrap(), committed);
        assert!(store
            .upgrade_fountain_recovery(3, &areas, &before_shop, &after_shop)
            .is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn journal62_retains_friendly_effects_across_travel_and_backs_up_exact_journal61() {
        let profile = Profile::new("FriendlyCodecFixture".into()).unwrap();
        let next = crate::save::ordinary_ability_tests::affliction_sample();
        let mut old = next.clone();
        old.afflictions = Default::default();
        let root =
            std::env::temp_dir().join(format!("ffxi-friendly-journal-{}", std::process::id()));
        let store = Store::new(&root, &profile).unwrap();
        let before = Journal::new(&profile, old.clone()).unwrap();
        store.commit(None, &before).unwrap();
        let original = fs::read(store.path()).unwrap();
        assert_eq!(original[8..12], 61u32.to_le_bytes());
        let after = before.checkpoint(next.clone()).unwrap();
        store.commit(Some(1), &after).unwrap();
        let bytes = fs::read(store.path()).unwrap();
        assert_eq!(bytes[8..12], 62u32.to_le_bytes());
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.active(), next.clone());
        assert_eq!(Journal::decode(&bytes).unwrap().encode().unwrap(), bytes);
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(&backup).unwrap(), original);
        assert!(loaded.checkpoint(old.clone()).is_err());
        assert!(std::panic::catch_unwind(|| next.encode_extended(75)).is_err());
        // Synthetic destination: actual travel projection, no full-world route replay.
        let area = world_core::area::Definition::new_with_spawn(
            world_core::area::Binding {
                scene: 42,
                area_ordinal: 100,
                entity_slot: 6820,
                entity_source: 91,
                area_source: 92,
            },
            vec![],
            glam::Vec3::ZERO,
        )
        .unwrap();
        let mut world = old.clone();
        world.zone = 42;
        world.secret_weapon = Default::default();
        world.area_identity = area.identity();
        world.area_combat = world_core::area_combat::Population::new(&area);
        world.area_motion =
            world_core::area_motion::Motion::from_population(&area, &world.area_combat, None);
        let arrival = loaded.arrive(next.clone(), world.clone()).unwrap();
        assert_eq!(arrival.afflictions, next.afflictions);
        let traveled = loaded.travel(next.clone(), arrival).unwrap();
        store.commit(Some(2), &traveled).unwrap();
        let mut updated = traveled.active();
        updated.afflictions.tick();
        let traveled = traveled.checkpoint(updated.clone()).unwrap();
        store.commit(Some(3), &traveled).unwrap();
        let returned = traveled.arrive(updated.clone(), old.clone()).unwrap();
        assert_eq!(
            returned.afflictions, updated.afflictions,
            "old visit resurrected effects"
        );
        let mut cleared = returned.clone();
        cleared.afflictions.cure(0);
        assert!(
            traveled.travel(updated.clone(), cleared).is_err(),
            "travel silently removed a status"
        );
        let returned = traveled.travel(updated.clone(), returned).unwrap();
        store.commit(Some(4), &returned).unwrap();
        let exact = fs::read(store.path()).unwrap();
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.active().afflictions, updated.afflictions);
        assert_eq!(fs::read(backup).unwrap(), original);
        assert!(
            store.commit(Some(2), &loaded).is_err(),
            "stale writer accepted"
        );
        assert_eq!(fs::read(store.path()).unwrap(), exact);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn journal61_keeps_area_controller_with_exact_save74_backup_and_rejects_downgrade() {
        let profile = Profile::new("SecretCodecFixture".into()).unwrap();
        let next = crate::save::ordinary_ability_tests::secret_sample();
        let mut old = next.clone();
        old.secret_weapon = Default::default();
        let root = std::env::temp_dir().join(format!("ffxi-secret-journal-{}", std::process::id()));
        let store = Store::new(&root, &profile).unwrap();
        let before = Journal::new(&profile, old.clone()).unwrap();
        store.commit(None, &before).unwrap();
        let original = fs::read(store.path()).unwrap();
        assert_eq!(original[8..12], 60u32.to_le_bytes());
        let after = before.checkpoint(next.clone()).unwrap();
        store.commit(Some(1), &after).unwrap();
        let bytes = fs::read(store.path()).unwrap();
        assert_eq!(bytes[8..12], 61u32.to_le_bytes());
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.active(), next.clone());
        assert_eq!(Journal::decode(&bytes).unwrap().encode().unwrap(), bytes);
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        assert!(loaded.checkpoint(old.clone()).is_err());
        let mut retained = loaded.active();
        retained.secret_weapon = Default::default();
        assert_eq!(retained.clone(), old.clone());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn journal60_backs_up_rank7_adoption_keeps_paid_state_and_rejects_downgrade() {
        let profile = Profile::new("RankSevenCodecFixture".into()).unwrap();
        let next = crate::save::ordinary_ability_tests::rank7_sample();
        let mut old = next.clone();
        old.rank_seven = Default::default();
        let root = std::env::temp_dir().join(format!("ffxi-rank7-journal-{}", std::process::id()));
        let store = Store::new(&root, &profile).unwrap();
        let before = Journal::new(&profile, old.clone()).unwrap();
        store.commit(None, &before).unwrap();
        let original = fs::read(store.path()).unwrap();
        assert_eq!(original[8..12], 59u32.to_le_bytes());
        let after = before.checkpoint(next.clone()).unwrap();
        store.commit(Some(1), &after).unwrap();
        let bytes = fs::read(store.path()).unwrap();
        assert_eq!(bytes[8..12], 60u32.to_le_bytes());
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.active(), next.clone());
        assert_eq!(Journal::decode(&bytes).unwrap().encode().unwrap(), bytes);
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        assert!(loaded.checkpoint(old.clone()).is_err());
        let mut retained = loaded.active();
        retained.rank_seven = Default::default();
        assert_eq!(retained.clone(), old.clone());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn journal58_preserves_local_paid_maat_and_backs_up_first_record_adoption() {
        let profile = Profile::new("MaatCodecFixture".into()).unwrap();
        let old = crate::save::ordinary_ability_tests::solo_sample();
        let mut next = crate::save::ordinary_ability_tests::maat_sample();
        let root = std::env::temp_dir().join(format!("ffxi-maat-journal-{}", std::process::id()));
        let store = Store::new(&root, &profile).unwrap();
        let before = Journal::new(&profile, old.clone()).unwrap();
        store.commit(None, &before).unwrap();
        let old_bytes = fs::read(store.path()).unwrap();
        let after = before.checkpoint(next.clone()).unwrap();
        store.commit(Some(1), &after).unwrap();
        let bytes = fs::read(store.path()).unwrap();
        assert_eq!(&bytes[8..12], &58u32.to_le_bytes());
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.active().zone, next.zone);
        assert_eq!(loaded.record(next.zone), Some(&next));
        assert_eq!(Journal::decode(&bytes).unwrap().encode().unwrap(), bytes);
        let backups = fs::read_dir(&root)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().contains("before-migration"))
            .collect::<Vec<_>>();
        assert!(
            backups
                .iter()
                .any(|e| fs::read(e.path()).is_ok_and(|b| b == old_bytes)),
            "missing exact old journal backup"
        );
        next.maat = Default::default();
        assert!(loaded.checkpoint(next.clone()).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn steal_journal56_carries_paid_book_and_keeps_claims_local_across_return() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_combat::Population,
            area_motion::Motion,
        };
        let bind = |s: &mut Snapshot, id, ordinal| {
            let area = Definition::new(
                Binding {
                    scene: s.zone,
                    area_ordinal: ordinal,
                    entity_slot: 6720 + u32::from(ordinal),
                    entity_source: 1,
                    area_source: 1,
                },
                vec![Actor {
                    id,
                    source_row: 1,
                    name: "Private Steal claim".into(),
                    role: Role::Hostile,
                    home: glam::Vec3::new(8., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                }],
            )
            .unwrap();
            s.area_identity = area.identity();
            s.area_combat = Population::new(&area);
            s.area_motion = Motion::from_population(&area, &s.area_combat, None);
            area
        };
        let mut s = crate::save::tests::support_sample();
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
        let source = bind(&mut s, 0x01093199, 147);
        let profile = Profile::new("StealFixture".into()).unwrap();
        let before = Journal::new(&profile, s.clone()).unwrap();
        let old_bytes = before.encode().unwrap();
        {
            let portable_data = s.data_mut();
            portable_data.steal.adopt(portable_data.career, true)
        }
        .unwrap();
        s.steal_claims = world_core::steal::Claims::new(&source);
        s.steal.begin(0, true, 0x01093199, 0).unwrap();
        assert!(s.steal_claims.mark(0x01093199));
        let adopted = before.checkpoint(s.clone()).unwrap();
        let bytes = adopted.encode().unwrap();
        assert_eq!(&bytes[8..12], &56u32.to_le_bytes());
        assert_eq!(Journal::decode(&bytes).unwrap(), adopted);
        assert!(migration_required(&before, &adopted, false).unwrap());
        let root = std::env::temp_dir().join(format!(
            "ffxi-steal-journal56-{}-{:016x}",
            std::process::id(),
            fingerprint(&bytes)
        ));
        let store = Store::new(&root, &profile).unwrap();
        store.commit(None, &before).unwrap();
        store.commit(Some(before.revision()), &adopted).unwrap();
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&old_bytes)
        ));
        assert_eq!(std::fs::read(backup).unwrap(), old_bytes);
        let mut fresh = s.clone();
        fresh.zone = 43;
        fresh.steal = Default::default();
        fresh.steal_claims = Default::default();
        bind(&mut fresh, 0x0109717f, 151);
        let mut arrival = adopted.arrive(s.clone(), fresh.clone()).unwrap();
        assert_eq!(arrival.steal, s.steal);
        assert!(!arrival.steal_claims.spent(0x0109717f));
        assert!(!arrival.steal_claims.spent(0x01093199));
        let travelled = adopted.travel(s.clone(), arrival.clone()).unwrap();
        arrival.steal.tick();
        let saved = travelled.checkpoint(arrival.clone()).unwrap();
        let returning = saved.arrive(arrival.clone(), s.clone()).unwrap();
        assert_eq!(returning.steal.recast(0), world_core::steal::RECAST - 1);
        assert!(returning.steal_claims.spent(0x01093199));
        let back = saved.travel(arrival, returning.clone()).unwrap();
        assert_eq!(Journal::decode(&back.encode().unwrap()).unwrap(), back);
        let mut downgrade = returning;
        downgrade.steal = Default::default();
        downgrade.steal_claims = Default::default();
        assert!(back.checkpoint(downgrade).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn stars_journal55_retains_prior_bytes_and_projects_character_state() {
        let mut s = crate::save::tests::support_sample();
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
        let profile = Profile::new("StarsFixture".into()).unwrap();
        let old = Journal::new(&profile, s.clone()).unwrap();
        let bytes = old.encode().unwrap();
        assert_eq!(&bytes[8..12], &54u32.to_le_bytes());
        {
            let portable_data = s.data_mut();
            portable_data.stars.adopt(portable_data.career, true, true)
        }
        .unwrap();
        let next = old.checkpoint(s.clone()).unwrap();
        let saved = next.encode().unwrap();
        assert_eq!(&saved[8..12], &55u32.to_le_bytes());
        assert_eq!(saved.len(), HEADER + STARS_SIZE + 8);
        assert_eq!(Journal::decode(&saved).unwrap(), next);
        assert_eq!(Journal::decode(&bytes).unwrap(), old);
        assert!(
            migration_required(&old, &next, false).unwrap(),
            "new capability requires exact backup"
        );
        let root = std::env::temp_dir().join(format!(
            "ffxi-stars-journal55-{}-{}",
            std::process::id(),
            crate::save::fingerprint(&saved)
        ));
        let store = Store::new(&root, &profile).unwrap();
        store.commit(None, &old).unwrap();
        store.commit(Some(1), &next).unwrap();
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&bytes)
        ));
        assert_eq!(std::fs::read(backup).unwrap(), bytes);
        assert_eq!(store.load().unwrap().unwrap(), next);
        let mut world = s.clone();
        world.zone = 43;
        world.position = [0., 0., 0.];
        let arrival = next.arrive(s.clone(), world.clone()).unwrap();
        assert_eq!(arrival.stars, s.stars);
        let travelled = next.travel(s.clone(), arrival).unwrap();
        assert_eq!(
            Journal::decode(&travelled.encode().unwrap()).unwrap(),
            travelled
        );
        let mut downgraded = next.active();
        downgraded.stars = Default::default();
        assert!(next.checkpoint(downgraded.clone()).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn royal_journal54_requires_complete_populations_backs_up_and_carries_progress() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            nation_mission::{self, royal},
        };
        type FixtureArea = (u16, u64, Vec<(u32, Role)>);
        let rows: Vec<FixtureArea> = vec![
            (
                172,
                royal::ZERUHN,
                vec![(royal::LASTHENES, Role::Interactable)],
            ),
            (173, royal::KORROLOKA, vec![]),
            (114, royal::EAST_ALTEPA, vec![]),
            (
                125,
                royal::WEST_ALTEPA,
                vec![
                    (royal::DREAMROSE, Role::Interactable),
                    (royal::SABOTENDER, Role::Hostile),
                ],
            ),
            (234, 0xb719ea50f241525e, vec![]),
            (
                233,
                nation_mission::journey::CHATEAU,
                vec![
                    (nation_mission::journey::HALVER, Role::Interactable),
                    (nation_mission::rank_three::PRINCE_DOOR, Role::Interactable),
                    (
                        nation_mission::shadow_lord::GREAT_HALL[0],
                        Role::Interactable,
                    ),
                    (royal::GARDENER, Role::Interactable),
                ],
            ),
            (
                190,
                nation_mission::TOMB_SCENE,
                vec![
                    (royal::STONE_DOOR, Role::Interactable),
                    (royal::TOMB, Role::Interactable),
                    (royal::SKELETONS[0], Role::Hostile),
                    (royal::SKELETONS[1], Role::Hostile),
                    (royal::SKELETONS[2], Role::Hostile),
                ],
            ),
            (
                230,
                world_core::campaign::SOUTHERN_SAN_DORIA,
                vec![(nation_mission::ENDRACION, Role::Interactable)],
            ),
        ];
        // Private source-shaped fixtures; no client assets or ordinary profiles.
        let areas: Vec<_> = rows
            .into_iter()
            .map(|(ordinal, scene, actors)| {
                Definition::new_with_spawn(
                    Binding {
                        scene,
                        area_ordinal: ordinal,
                        entity_slot: 6720 + u32::from(ordinal),
                        entity_source: 91,
                        area_source: 92,
                    },
                    actors
                        .into_iter()
                        .enumerate()
                        .map(|(i, (id, role))| Actor {
                            id,
                            source_row: i as u32 + 1,
                            name: format!("Private actor {i}"),
                            home: glam::Vec3::new(5. * i as f32, 0., 10.),
                            radius: 0.3,
                            height: 1.8,
                            role,
                        })
                        .collect(),
                    glam::Vec3::ZERO,
                )
                .unwrap()
            })
            .collect();
        assert!(royal::available_in(&areas).unwrap());
        assert!(!royal::available_in(&[]).unwrap());
        assert!(royal::available_in(&areas[1..]).is_err());
        let mut missing = areas.clone();
        let binding = missing[0].binding();
        missing[0] = Definition::new_with_spawn(binding, vec![], glam::Vec3::ZERO).unwrap();
        assert!(royal::available_in(&missing).is_err());
        let snapshot = |area: &Definition| {
            let mut r = crate::save::tests::support_sample();
            {
                let portable_data = r.data_mut();
                portable_data.real_magic.adopt_support(portable_data.career)
            }
            .unwrap();
            {
                let portable_data = r.data_mut();
                portable_data
                    .tactical
                    .abilities
                    .adopt(portable_data.career, true)
            }
            .unwrap();
            {
                let portable_data = r.data_mut();
                portable_data
                    .real_magic
                    .adopt_control(portable_data.career, true)
            }
            .unwrap();
            r.zone = area.binding().scene;
            r.area_identity = area.identity();
            r.area_combat = world_core::area_combat::Population::new(area);
            r.area_motion =
                world_core::area_motion::Motion::from_population(area, &r.area_combat, None);
            r.validate().unwrap();
            r
        };
        let source = snapshot(&areas[5]);
        let destination = snapshot(&areas[7]);
        let mut old = Journal::new(&profile(), source.clone()).unwrap();
        old.upsert(destination.clone()).unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-royal-journal54-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &old).unwrap();
        let original = fs::read(store.path()).unwrap();
        assert_eq!(&original[8..12], &53u32.to_le_bytes());
        assert!(store.adopt_royal(1, &areas[1..]).is_err());
        let mut wrong = old.clone();
        wrong.records[0].area_identity ^= 1;
        assert!(wrong.adopt_royal(&areas).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        assert!(store.adopt_royal(1, &areas).unwrap());
        let adopted = store.load().unwrap().unwrap();
        assert_eq!(adopted.revision(), 2);
        assert!(adopted.records.iter().all(|r| r.royal_mission.enabled()));
        assert_eq!(&adopted.encode().unwrap()[8..12], &54u32.to_le_bytes());
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        let current = fs::read(store.path()).unwrap();
        assert!(!store.adopt_royal(2, &areas).unwrap());
        assert_eq!(fs::read(store.path()).unwrap(), current);
        assert!(store.adopt_royal(1, &areas).is_err());
        assert!(adopted.checkpoint(source.clone()).is_err());
        let arrived = adopted
            .arrive(adopted.active(), destination.clone())
            .unwrap();
        assert_eq!(arrived.royal_mission, adopted.active().royal_mission);
        assert_eq!(arrived.career, source.career);
        assert_eq!(arrived.wallet, source.wallet);
        let travelled = adopted.travel(adopted.active(), arrived).unwrap();
        assert_eq!(
            Journal::decode(&travelled.encode().unwrap()).unwrap(),
            travelled
        );
        assert_eq!(Journal::decode(&original).unwrap(), old);
        assert!(store.adopt_special(2, &areas[1..]).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), current);
        assert!(store.adopt_special(2, &areas).unwrap());
        let specials = store.load().unwrap().unwrap();
        assert_eq!(specials.revision(), 3);
        assert!(specials.records.iter().all(|r| r.special.enabled()));
        let special_bytes = specials.encode().unwrap();
        assert_eq!(&special_bytes[8..12], &57u32.to_le_bytes());
        assert_eq!(Journal::decode(&special_bytes).unwrap(), specials);
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r2-{:016x}.bak",
            fingerprint(&current)
        ));
        assert_eq!(fs::read(backup).unwrap(), current);
        assert!(!store.adopt_special(3, &areas).unwrap());
        assert_eq!(fs::read(store.path()).unwrap(), special_bytes);
        let mut normalized = specials.active();
        normalized.special = Default::default();
        assert_eq!(normalized.clone(), adopted.active());
        assert!(specials.checkpoint(normalized.clone()).is_err());
        let arrival = specials
            .arrive(specials.active(), destination.clone())
            .unwrap();
        assert_eq!(arrival.special, specials.active().special);
        let next = specials.travel(specials.active(), arrival).unwrap();
        assert_eq!(Journal::decode(&next.encode().unwrap()).unwrap(), next);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn support_journal51_mixed_records_all_record_adoption_and_travel() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            campaign::Campaign,
            jobs::{Career, Job},
        };
        let area = Definition::new_with_spawn(
            Binding {
                scene: world_core::support_magic::MHAURA,
                area_ordinal: 249,
                entity_slot: 6969,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: world_core::support_magic::SUPPLIER,
                source_row: 1,
                name: "Supplier fixture".into(),
                role: Role::Interactable,
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap();
        let shop = world_core::area_shop::Definition::new(
            &area,
            world_core::support_magic::SUPPLIER,
            world_core::support_magic::catalog()
                .iter()
                .map(|e| world_core::area_shop::Offer {
                    item: e.definition.scroll.item(),
                    buy: e.buy,
                    sell: 0,
                })
                .collect(),
        )
        .unwrap();
        let mut old = sample(42);
        old.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        old.magic.mana = world_core::resources::caps(old.career).mp;
        {
            let portable_data = old.data_mut();
            portable_data
                .inventory
                .enable_loadout(portable_data.career, portable_data.journey)
        }
        .unwrap();
        {
            let portable_data = old.data_mut();
            portable_data.real_magic.adopt(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = old.data_mut();
            portable_data.real_magic.adopt_party(portable_data.career)
        }
        .unwrap();
        old.party_battle.adopt_tiered_magic().unwrap();
        old.tactical = world_core::tactical::Tactical::start(old.career).unwrap();
        old.adopt_melee().unwrap();
        let mut other = old.clone();
        other.zone = 43;
        let mut journal = Journal::new(&profile(), old.clone()).unwrap();
        journal.records.push(other.clone());
        let original = journal.encode().unwrap();
        let mut current = old.clone();
        {
            let portable_data = current.data_mut();
            portable_data.real_magic.adopt_support(portable_data.career)
        }
        .unwrap();
        let mixed = journal.checkpoint(current.clone()).unwrap();
        let bytes = mixed.encode().unwrap();
        assert_eq!(&bytes[8..12], &51u32.to_le_bytes());
        assert_eq!(Journal::decode(&bytes).unwrap(), mixed);
        assert_eq!(*mixed.record(43).unwrap(), other.clone());
        assert!(mixed.checkpoint(old.clone()).is_err());
        let adopted = mixed.adopt_support(&shop).unwrap().unwrap();
        assert!(adopted
            .records
            .iter()
            .all(|r| r.real_magic.support_enabled()));
        assert!(adopted.adopt_support(&shop).unwrap().is_none());
        assert!(adopted
            .records
            .iter()
            .all(|r| r.wallet.enabled() && r.wallet.gil() == 0));
        let current = adopted.active();
        let arrival = adopted.arrive(current.clone(), other.clone()).unwrap();
        assert!(arrival.real_magic.support_enabled());
        let travelled = adopted.travel(current.clone(), arrival.clone()).unwrap();
        assert_eq!(
            Journal::decode(&travelled.encode().unwrap()).unwrap(),
            travelled
        );
        let original_support = travelled.encode().unwrap();
        let upgraded = travelled.adopt_abilities().unwrap().unwrap();
        assert!(upgraded
            .records
            .iter()
            .all(|r| r.tactical.abilities.enabled()));
        assert_eq!(&upgraded.encode().unwrap()[8..12], &52u32.to_le_bytes());
        assert_eq!(
            Journal::decode(&upgraded.encode().unwrap()).unwrap(),
            upgraded
        );
        assert!(upgraded.adopt_abilities().unwrap().is_none());
        assert!(upgraded.checkpoint(travelled.active()).is_err());
        let arrival = upgraded
            .arrive(upgraded.active(), upgraded.record(42).unwrap().clone())
            .unwrap();
        assert!(arrival.tactical.abilities.enabled());
        let control_offers = world_core::control_magic::catalog()
            .iter()
            .chain(world_core::support_magic::catalog())
            .chain(world_core::party_magic::catalog())
            .filter(|e| e.buy > 0)
            .map(|e| world_core::area_shop::Offer {
                item: e.definition.scroll.item(),
                buy: e.buy,
                sell: 0,
            })
            .collect::<Vec<_>>();
        let control_shop = world_core::area_shop::Definition::new(
            &area,
            world_core::support_magic::SUPPLIER,
            control_offers,
        )
        .unwrap();
        let controlled = upgraded
            .adopt_control(&area, &control_shop)
            .unwrap()
            .unwrap();
        assert!(controlled
            .records
            .iter()
            .all(|r| r.real_magic.control_enabled()));
        assert_eq!(&controlled.encode().unwrap()[8..12], &53u32.to_le_bytes());
        assert_eq!(
            Journal::decode(&controlled.encode().unwrap()).unwrap(),
            controlled
        );
        assert!(controlled
            .adopt_control(&area, &control_shop)
            .unwrap()
            .is_none());
        assert!(controlled.checkpoint(upgraded.active()).is_err());
        let destination = controlled
            .arrive(controlled.active(), controlled.record(42).unwrap().clone())
            .unwrap();
        assert!(destination.real_magic.control_enabled());
        assert_eq!(Journal::decode(&original_support).unwrap(), travelled);
        assert_eq!(Journal::decode(&original).unwrap(), journal);
    }
    #[test]
    fn melee_journal50_mixed_records_all_record_adoption_and_travel() {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
            melee_skills::Skill,
        };
        let mut old = sample(42);
        old.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        old.magic.mana = world_core::resources::caps(old.career).mp;
        {
            let portable_data = old.data_mut();
            portable_data
                .inventory
                .enable_loadout(portable_data.career, portable_data.journey)
        }
        .unwrap();
        {
            let portable_data = old.data_mut();
            portable_data.real_magic.adopt(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = old.data_mut();
            portable_data.real_magic.adopt_party(portable_data.career)
        }
        .unwrap();
        old.party_battle.adopt_tiered_magic().unwrap();
        old.tactical = world_core::tactical::Tactical::start(old.career).unwrap();
        old.sword_study = world_core::sword_study::Study::from_skill_projection(4);
        let mut other = old.clone();
        other.zone = 43;
        let mut journal = Journal::new(&profile(), old.clone()).unwrap();
        journal.records.push(other.clone());
        let original = journal.encode().unwrap();
        let mut modern = old.clone();
        modern.adopt_melee().unwrap();
        let mixed = journal.checkpoint(modern.clone()).unwrap();
        let bytes = mixed.encode().unwrap();
        assert_eq!(&bytes[8..12], &50u32.to_le_bytes());
        assert_eq!(Journal::decode(&bytes).unwrap(), mixed);
        assert_eq!(*mixed.record(43).unwrap(), other.clone());
        assert!(mixed.checkpoint(old.clone()).is_err());
        let adopted = mixed.adopt_melee().unwrap().unwrap();
        assert!(adopted.adopt_melee().unwrap().is_none());
        assert!(adopted
            .records
            .iter()
            .all(|r| r.tactical.skills.raw(Skill::Sword) == 40));
        let arrival = adopted.arrive(modern.clone(), other.clone()).unwrap();
        assert_eq!(arrival.tactical.skills, modern.tactical.skills);
        let travelled = adopted.travel(modern.clone(), arrival).unwrap();
        assert_eq!(
            Journal::decode(&travelled.encode().unwrap()).unwrap(),
            travelled
        );
        assert_eq!(Journal::decode(&original).unwrap(), journal);
    }
    #[test]
    fn companion_journal49_keeps_older_records_and_carries_unrecruited_policy() {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
        };
        let mut old = sample(42);
        old.career = Career::start_campaign(Job::WhiteMage, Campaign::SanDoria).unwrap();
        old.magic.mana = 40;
        {
            let portable_data = old.data_mut();
            portable_data
                .inventory
                .enable_loadout(portable_data.career, portable_data.journey)
        }
        .unwrap();
        {
            let portable_data = old.data_mut();
            portable_data.real_magic.adopt(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = old.data_mut();
            portable_data.real_magic.adopt_party(portable_data.career)
        }
        .unwrap();
        let mut other = old.clone();
        other.zone = 43;
        let mut journal = Journal::new(&profile(), old.clone()).unwrap();
        journal.records.push(other.clone());
        let original = journal.encode().unwrap();
        let mut current = old.clone();
        current.party_battle.adopt_tiered_magic().unwrap();
        journal = journal.checkpoint(current.clone()).unwrap();
        let bytes = journal.encode().unwrap();
        assert_eq!(&bytes[8..12], &49u32.to_le_bytes());
        let decoded = Journal::decode(&bytes).unwrap();
        assert_eq!(decoded, journal);
        assert_eq!(*decoded.record(43).unwrap(), other.clone());
        assert!(decoded.clone().checkpoint(old.clone()).is_err());
        let arrived = decoded.arrive(current.clone(), other.clone()).unwrap();
        assert!(arrived.party_battle.tiered_magic());
        let travelled = decoded.travel(current.clone(), arrived).unwrap();
        assert_eq!(
            Journal::decode(&travelled.encode().unwrap()).unwrap(),
            travelled
        );
        assert_eq!(Journal::decode(&original).unwrap().active(), old.clone());
        // Adoption is all-record and idempotent; incomplete old books reject.
        let adopted = decoded.adopt_companion_magic().unwrap().unwrap();
        assert!(adopted.adopt_companion_magic().unwrap().is_none());
        for r in &adopted.records {
            assert!(r.party_battle.tiered_magic());
        }
        let mut bad = old.clone();
        bad.real_magic = Default::default();
        assert!(Journal::new(&profile(), bad.clone())
            .unwrap()
            .adopt_companion_magic()
            .is_err());
    }
    #[test]
    fn party_journal48_keeps_legacy_records_and_shared_rules_on_travel() {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
            party::Member,
            party_battle::State,
        };
        let mut old = sample(42);
        old.career = Career::start_campaign(Job::WhiteMage, Campaign::SanDoria).unwrap();
        old.magic.mana = 40;
        {
            let portable_data = old.data_mut();
            portable_data
                .inventory
                .enable_loadout(portable_data.career, portable_data.journey)
        }
        .unwrap();
        let mut other = old.clone();
        other.zone = 43;
        let mut journal = Journal::new(&profile(), old.clone()).unwrap();
        journal.records.push(other.clone());
        let original = journal.encode().unwrap();
        let mut current = old.clone();
        {
            let portable_data = current.data_mut();
            portable_data.real_magic.adopt(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = current.data_mut();
            portable_data.real_magic.adopt_party(portable_data.career)
        }
        .unwrap();
        current
            .career
            .recruit_companion(Member::SanDoriaHealer)
            .unwrap();
        current
            .career
            .invite_companion(Member::SanDoriaHealer)
            .unwrap();
        current.party_battle = State::adopt(current.career).unwrap();
        current.party_battle.adopt_shared_spells().unwrap();
        current
            .career
            .recruit_companion(Member::SanDoriaGuardian)
            .unwrap();
        current
            .career
            .invite_companion(Member::SanDoriaGuardian)
            .unwrap();
        // Private recovery fixture: travel must retain a reduced cap and timer.
        current
            .party_battle
            .hurt(Member::SanDoriaGuardian, u16::MAX);
        let mut recovery = current.party_battle.encode_recovery();
        let guardian = (Member::SanDoriaGuardian as usize - 1) * 2 + 16;
        recovery[guardian..guardian + 2].copy_from_slice(&12345u16.to_le_bytes());
        current.party_battle.restore_recovery(&recovery).unwrap();
        current.party_battle.hurt(Member::SanDoriaHealer, 7);
        journal = journal.checkpoint(current.clone()).unwrap();
        let bytes = journal.encode().unwrap();
        assert_eq!(&bytes[8..12], &48u32.to_le_bytes());
        let decoded = Journal::decode(&bytes).unwrap();
        assert_eq!(decoded, journal);
        assert_eq!(*decoded.record(43).unwrap(), other.clone());
        let arrived = decoded.arrive(current.clone(), other.clone()).unwrap();
        assert_eq!(arrived.real_magic, current.real_magic);
        assert_eq!(arrived.party_battle, current.party_battle);
        assert_eq!(
            arrived
                .party_battle
                .weakness_ticks(Member::SanDoriaGuardian),
            12345
        );
        let travelled = decoded.travel(current.clone(), arrived).unwrap();
        assert_eq!(
            Journal::decode(&travelled.encode().unwrap()).unwrap(),
            travelled
        );
        assert_eq!(Journal::decode(&original).unwrap().active(), old.clone());
    }
    #[test]
    fn magic_journal47_keeps_legacy_records_and_carries_learned_magic_on_travel() {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
        };
        let mut old = sample(42);
        old.career = Career::start_campaign(Job::WhiteMage, Campaign::SanDoria).unwrap();
        old.magic.mana = 40;
        {
            let portable_data = old.data_mut();
            portable_data
                .inventory
                .enable_loadout(portable_data.career, portable_data.journey)
        }
        .unwrap();
        let mut other = old.clone();
        other.zone = 43;
        let mut journal = Journal::new(&profile(), old.clone()).unwrap();
        journal.records.push(other.clone());
        let legacy = journal.encode().unwrap();
        assert_eq!(&legacy[8..12], &46u32.to_le_bytes());
        let mut current = old.clone();
        {
            let portable_data = current.data_mut();
            portable_data.real_magic.adopt(portable_data.career)
        }
        .unwrap();
        journal = journal.checkpoint(current.clone()).unwrap();
        let bytes = journal.encode().unwrap();
        assert_eq!(&bytes[8..12], &47u32.to_le_bytes());
        let decoded = Journal::decode(&bytes).unwrap();
        assert_eq!(decoded, journal);
        assert_eq!(*decoded.record(43).unwrap(), other.clone());
        let arrived = decoded.arrive(current.clone(), other.clone()).unwrap();
        assert_eq!(arrived.real_magic, current.real_magic);
        let travelled = decoded.travel(current.clone(), arrived).unwrap();
        assert_eq!(
            Journal::decode(&travelled.encode().unwrap())
                .unwrap()
                .active()
                .real_magic,
            current.real_magic
        );
        assert_eq!(Journal::decode(&legacy).unwrap().active(), old.clone());
    }
    #[test]
    fn equipment_journal46_keeps_mixed_legacy_records_and_carries_armor_on_travel() {
        use world_core::{
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
            loadout::Slot,
        };
        let mut old = sample(42);
        old.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        old.magic.mana = 0;
        {
            let portable_data = old.data_mut();
            portable_data
                .inventory
                .expand(portable_data.career, portable_data.journey)
        }
        .unwrap();
        let mut other = old.clone();
        other.zone = 43;
        let mut journal = Journal::new(&profile(), old.clone()).unwrap();
        journal.records.push(other.clone());
        let original = journal.encode().unwrap();
        let mut current = old.clone();
        {
            let portable_data = current.data_mut();
            portable_data
                .inventory
                .enable_loadout(portable_data.career, portable_data.journey)
        }
        .unwrap();
        current.inventory.add(Item::BronzeHarness, 1);
        {
            let portable_data = current.data_mut();
            portable_data.inventory.equip_slot(
                Slot::Body,
                Some(Item::BronzeHarness),
                portable_data.career,
            )
        };
        journal = journal.checkpoint(current.clone()).unwrap();
        let bytes = journal.encode().unwrap();
        assert_eq!(&bytes[8..12], &46u32.to_le_bytes());
        let decoded = Journal::decode(&bytes).unwrap();
        assert_eq!(decoded, journal);
        assert_eq!(*decoded.record(43).unwrap(), other.clone());
        let arrived = decoded.arrive(current.clone(), other.clone()).unwrap();
        assert_eq!(arrived.inventory, current.inventory);
        let travelled = decoded.travel(current.clone(), arrived).unwrap();
        assert_eq!(
            Journal::decode(&travelled.encode().unwrap())
                .unwrap()
                .active()
                .inventory,
            current.inventory
        );
        assert_eq!(Journal::decode(&original).unwrap().active(), old.clone());
    }
    #[test]
    fn inventory_migration_backs_up_every_record_and_preserves_travel_restart() {
        use world_core::{
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
        };
        let root = std::env::temp_dir().join(format!(
            "ffxi-bag-migration-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        let mut saved = sample(42);
        saved.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        saved.magic.mana = 0;
        saved.health.hp = 17;
        saved.inventory.add(Item::OnionSword, 1);
        {
            let portable_data = saved.data_mut();
            portable_data
                .inventory
                .equip(Some(Item::OnionSword), portable_data.career)
        };
        let mut old = Journal::new(&profile(), saved.clone()).unwrap();
        let mut other = saved.clone();
        other.zone = 43;
        other.inventory.add(Item::StoneScroll, 2);
        old.records.push(other.clone());
        store.commit(None, &old).unwrap();
        let original = fs::read(store.path()).unwrap();
        assert_eq!(
            Journal::decode(&original).unwrap().encode().unwrap(),
            original
        );
        assert!(store.expand_inventory(old.revision()).unwrap());
        let next = store.load().unwrap().unwrap();
        assert_eq!(&next.encode().unwrap()[8..12], &45u32.to_le_bytes());
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        for record in &old.records {
            let mut expected = (record).clone();
            {
                let portable_data = expected.data_mut();
                portable_data
                    .inventory
                    .expand(portable_data.career, portable_data.journey)
            }
            .unwrap();
            assert_eq!(*next.record(record.zone).unwrap(), expected);
        }
        let after = fs::read(store.path()).unwrap();
        assert!(!store.expand_inventory(next.revision()).unwrap());
        assert_eq!(fs::read(store.path()).unwrap(), after);
        assert!(store.expand_inventory(old.revision()).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), after);
        let mut active = next.active();
        // An equipped weapon stored beyond slot8 must survive both codecs.
        active.inventory.stacks[29] = active.inventory.stacks[1];
        active.inventory.stacks[1] = Default::default();
        let checkpoint = next.checkpoint(active.clone()).unwrap();
        store.commit(Some(next.revision()), &checkpoint).unwrap();
        let travel = checkpoint.arrive(active.clone(), other.clone()).unwrap();
        assert_eq!(travel.inventory, active.inventory);
        let travelled = checkpoint.travel(active.clone(), travel).unwrap();
        store
            .commit(Some(checkpoint.revision()), &travelled)
            .unwrap();
        assert_eq!(
            store.load().unwrap().unwrap().active().inventory,
            active.inventory
        );
        let mut downgrade = active.clone();
        downgrade.inventory = saved.inventory;
        assert!(travelled.checkpoint(downgrade.clone()).is_err());
        assert!(std::panic::catch_unwind(|| active.encode_extended(58)).is_err());
        // A conflicting backup must leave the predecessor byte-for-byte intact.
        let blocked_store = Store::new(&root, &Profile::new("BlockedBag".into()).unwrap()).unwrap();
        let blocked =
            Journal::new(&Profile::new("BlockedBag".into()).unwrap(), saved.clone()).unwrap();
        blocked_store.commit(None, &blocked).unwrap();
        let bytes = fs::read(blocked_store.path()).unwrap();
        let backup = blocked_store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&bytes)
        ));
        fs::write(backup, b"conflicting backup").unwrap();
        assert!(blocked_store
            .expand_inventory(1)
            .unwrap_err()
            .contains("backup differs"));
        assert_eq!(fs::read(blocked_store.path()).unwrap(), bytes);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn inventory_migration_rejects_legacy_campaign_mixes_without_partial_changes() {
        let mut saved = sample(42);
        saved.career = world_core::jobs::Career::start_campaign(
            world_core::jobs::Job::Warrior,
            world_core::campaign::Campaign::SanDoria,
        )
        .unwrap();
        saved.magic.mana = 0;
        let mut journal = Journal::new(&profile(), saved.clone()).unwrap();
        journal.records.push(sample(43));
        let before = journal.encode().unwrap();
        assert!(journal.expand_inventory().is_err());
        assert_eq!(journal.encode().unwrap(), before);
    }
    #[test]
    fn clouds_save58_and_journal44_keep_assignments_partial_seals_and_earned_seventy() {
        use world_core::{
            campaign::{self, Campaign},
            inventory::Item,
            jobs::{Career, Job},
            limit_break::{self as lb, clouds},
        };
        let mut saved = sample(42);
        let c = Career::start_campaign(Job::WhiteMage, Campaign::SanDoria).unwrap();
        let mut bytes = c
            .encode(world_core::job_content::rules_for(c).unwrap())
            .unwrap();
        let r = campaign::level_sixty_five_rules().unwrap();
        bytes[8..16].copy_from_slice(&r.identity().to_le_bytes());
        saved.career = Career::decode(&bytes, r).unwrap();
        saved
            .career
            .award(campaign::progression().unwrap().threshold(61).unwrap(), r)
            .unwrap();
        saved.magic.mana = 0;
        let mut previous = [0u8; 32];
        previous[..8].copy_from_slice(b"FFXILIMT");
        previous[8..12].copy_from_slice(&3u32.to_le_bytes());
        previous[12..16].copy_from_slice(&lb::QUEST_ID.to_le_bytes());
        previous[16..24].copy_from_slice(
            &(lb::identity() ^ lb::mountains::identity() ^ lb::crests::identity()).to_le_bytes(),
        );
        previous[24] = 2;
        previous[25] = 30;
        previous[26] = 190;
        previous[27] = 15;
        previous[28] = 128;
        saved.limit_break = lb::Progress::decode(&previous, saved.career).unwrap();
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
        let hp = saved.health.hp;
        assert_eq!(
            {
                let portable_data = saved.data_mut();
                portable_data
                    .limit_break
                    .visit_maat_with_seed(&mut portable_data.career, 991)
            }
            .unwrap(),
            Some((clouds::QUEST_ID, false))
        );
        assert!(saved.inventory.add(Item::KindredSeal, 4));
        let profile = crate::identity::Profile::new("CloudsCodec".into()).unwrap();
        let mut journal = crate::journal::Journal::new(&profile, saved.clone()).unwrap();
        for g in [2, 0, 3, 1] {
            let r = &clouds::recipients().unwrap()
                [g * 8 + usize::from(saved.limit_break.clouds.option(g))];
            assert!({
                let portable_data = saved.data_mut();
                portable_data
                    .limit_break
                    .clouds
                    .trade(r, &mut portable_data.inventory)
            });
            let encoded = saved.encode();
            assert_eq!(&encoded[8..12], &58u32.to_le_bytes());
            assert_eq!(encoded.len(), crate::save::LIMIT_SIZE);
            saved = Snapshot::decode(&encoded).unwrap();
            journal = journal.checkpoint(saved.clone()).unwrap();
            let bytes = journal.encode().unwrap();
            assert_eq!(&bytes[8..12], &44u32.to_le_bytes());
            journal = crate::journal::Journal::decode(&bytes).unwrap();
            assert_eq!(journal.active(), saved.clone());
        }
        assert_eq!(saved.inventory.count(Item::KindredSeal), 0);
        assert_eq!(
            {
                let portable_data = saved.data_mut();
                portable_data
                    .limit_break
                    .visit_maat(&mut portable_data.career)
            }
            .unwrap(),
            Some((clouds::QUEST_ID, true))
        );
        assert_eq!(saved.health.hp, hp);
        assert_eq!(saved.magic.mana, 0);
        assert_eq!(
            world_core::job_content::rules_for(saved.career)
                .unwrap()
                .level_cap(),
            70
        );
        let final_bytes = saved.encode();
        assert_eq!(Snapshot::decode(&final_bytes).unwrap(), saved.clone());
        let done = journal.checkpoint(saved.clone()).unwrap();
        let mut other = saved.clone();
        other.zone = saved.zone + 1;
        let arrival = done.arrive(saved.clone(), other.clone()).unwrap();
        let travel = done.travel(saved.clone(), arrival).unwrap();
        let restored = crate::journal::Journal::decode(&travel.encode().unwrap()).unwrap();
        assert_eq!(restored.active().career, saved.career);
        assert_eq!(restored.active().limit_break, saved.limit_break);
        assert_eq!(
            restored.record(saved.zone).unwrap().limit_break,
            saved.limit_break
        );
        let mut incompatible = final_bytes;
        incompatible[crate::save::ENEMY_MAGIC_SIZE + 16] ^= 1;
        let end = incompatible.len() - 8;
        let checksum = fingerprint(&incompatible[..end]);
        incompatible[end..].copy_from_slice(&checksum.to_le_bytes());
        assert!(Snapshot::decode(&incompatible).is_err());
    }

    #[test]
    fn limit_break_journal44_backs_up_migration_and_carries_unlock_between_worlds() {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
            limit_break::ITEMS,
        };
        let mut saved = sample(42);
        saved.career = Career::start_campaign(Job::WhiteMage, Campaign::SanDoria).unwrap();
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
        let root = std::env::temp_dir().join(format!(
            "ffxi-limit-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        let old = Journal::new(&profile(), saved.clone()).unwrap();
        store.commit(None, &old).unwrap();
        let original = fs::read(store.path()).unwrap();
        assert!({
            let portable_data = saved.data_mut();
            portable_data.limit_break.accept(portable_data.career)
        }
        .unwrap());
        let accepted = old.checkpoint(saved.clone()).unwrap();
        store.commit(Some(old.revision()), &accepted).unwrap();
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        for item in ITEMS {
            assert!(saved.inventory.add(item, 1));
        }
        assert!({
            let portable_data = saved.data_mut();
            portable_data
                .limit_break
                .hand_in(&mut portable_data.career, &mut portable_data.inventory)
        }
        .unwrap());
        let done = accepted.checkpoint(saved.clone()).unwrap();
        store.commit(Some(accepted.revision()), &done).unwrap();
        assert_eq!(&done.encode().unwrap()[8..12], &44u32.to_le_bytes());
        let arrival = done.arrive(saved.clone(), sample(43)).unwrap();
        let travel = done.travel(saved.clone(), arrival.clone()).unwrap();
        store.commit(Some(done.revision()), &travel).unwrap();
        let restored = store.load().unwrap().unwrap();
        assert!(restored.active().limit_break.completed());
        assert_eq!(restored.active().career, saved.career);
        assert_eq!(restored.record(42).unwrap().limit_break, saved.limit_break);
        let mut down = restored.encode().unwrap();
        down[8..12].copy_from_slice(&43u32.to_le_bytes());
        let end = down.len() - 8;
        let sum = fingerprint(&down[..end]);
        down[end..].copy_from_slice(&sum.to_le_bytes());
        assert!(Journal::decode(&down).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn shadow_journal43_backs_up_rank5_and_preserves_briefing_across_travel() {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
            nation_mission::{journey, Id, Progress},
        };
        let mut saved = sample(journey::CHATEAU);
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
        let root = std::env::temp_dir().join(format!(
            "ffxi-shadow-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        let old = Journal::new(&profile(), saved.clone()).unwrap();
        store.commit(None, &old).unwrap();
        let original = fs::read(store.path()).unwrap();
        assert!(saved.nation_mission.accept(Id::ShadowLord));
        {
            let portable_data = saved.data_mut();
            portable_data.nation_mission.visit_shadow(
                journey::CHATEAU,
                journey::HALVER,
                &mut portable_data.wallet,
            )
        }
        .unwrap();
        let next = old.checkpoint(saved.clone()).unwrap();
        let bytes = next.encode().unwrap();
        assert_eq!(&bytes[8..12], &43u32.to_le_bytes());
        store.commit(Some(old.revision()), &next).unwrap();
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        let arrival = next
            .arrive(
                saved.clone(),
                sample(world_core::nation_mission::shadow_lord::THRONE),
            )
            .unwrap();
        let travel = next.travel(saved.clone(), arrival.clone()).unwrap();
        store.commit(Some(next.revision()), &travel).unwrap();
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.active(), arrival.clone());
        assert_eq!(loaded.active().nation_mission.stage(), 1);
        assert_eq!(loaded.active().career, saved.career);
        let mut down = bytes;
        down[8..12].copy_from_slice(&42u32.to_le_bytes());
        let end = down.len() - 8;
        let h = fingerprint(&down[..end]);
        down[end..].copy_from_slice(&h.to_le_bytes());
        assert!(Journal::decode(&down).unwrap_err().contains("future save"));
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn enemy_magic_journal42_backs_up_exact_older_journal_and_restores_policy() {
        let mut saved = sample(42);
        let root = std::env::temp_dir().join(format!(
            "ffxi-magic-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        let old = Journal::new(&profile(), saved.clone()).unwrap();
        store.commit(None, &old).unwrap();
        let original = fs::read(store.path()).unwrap();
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
        let next = old.checkpoint(saved.clone()).unwrap();
        let b = next.encode().unwrap();
        assert_eq!(&b[8..12], &42u32.to_le_bytes());
        store.commit(Some(old.revision()), &next).unwrap();
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        assert_eq!(store.load().unwrap().unwrap().active(), saved.clone());
        let mut down = b;
        down[8..12].copy_from_slice(&41u32.to_le_bytes());
        let end = down.len() - 8;
        let h = fingerprint(&down[..end]);
        down[end..].copy_from_slice(&h.to_le_bytes());
        assert!(Journal::decode(&down).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn combo_v16_mixed_old_rows_transfer_study_and_reject_downgrade() {
        use world_core::{
            hand_study::Study,
            jobs::{Career, ChangeContext, Job},
            tactical::Tactical,
        };
        let mut s = sample(126);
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
        s.hand_study = Study::start(s.tactical, s.career).unwrap();
        let mut b = s.hand_study.encode();
        b[4..6].copy_from_slice(&5u16.to_le_bytes());
        s.hand_study = Study::decode(&b).unwrap();
        let mut j = Journal::new(&profile(), sample(118)).unwrap();
        j.upsert(s.clone()).unwrap();
        j.active = 126;
        let b = j.encode().unwrap();
        assert_eq!(&b[8..12], &16u32.to_le_bytes());
        assert_eq!(b.len(), HEADER + 2 * 720 + 8);
        assert_eq!(Journal::decode(&b).unwrap(), j.clone());
        let mut bad = b;
        bad[8..12].copy_from_slice(&15u32.to_le_bytes());
        checksum(&mut bad);
        assert!(Journal::decode(&bad).is_err());
        let arrival = j.arrive(s.clone(), sample(125)).unwrap();
        assert_eq!(arrival.hand_study, s.hand_study);
        assert_eq!(arrival.career, s.career);
        arrival.validate().unwrap();
    }
    #[test]
    fn hand_to_hand_v15_keeps_mixed_legacy_rows_and_shared_career_kit() {
        use world_core::{
            inventory::Item,
            jobs::{Career, ChangeContext, Job},
        };
        let mut source = sample(126);
        source.career = Career::start_timed(Job::Monk).unwrap();
        source.magic.mana = 0;
        assert!({
            let portable_data = source.data_mut();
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
            let portable_data = source.data_mut();
            portable_data
                .inventory
                .equip(Some(Item::Cesti), portable_data.career)
        });
        // Keep the second world on the same legacy record baseline; the shared
        // support fixture now carries newer tactical-skill state and promotes
        // the whole journal beyond the format this migration test covers.
        let mut journal = Journal::new(&profile(), sample(125)).unwrap();
        journal.upsert(source.clone()).unwrap();
        journal.active = 126;
        let bytes = journal.encode().unwrap();
        assert_eq!(&bytes[8..12], &15u32.to_le_bytes());
        assert_eq!(bytes.len(), HEADER + 2 * 704 + 8);
        assert_eq!(Journal::decode(&bytes).unwrap(), journal.clone());
        let mut bad = bytes.clone();
        bad[8..12].copy_from_slice(&14u32.to_le_bytes());
        checksum(&mut bad);
        assert!(Journal::decode(&bad).is_err());
        let arrival = journal.arrive(source.clone(), sample(125)).unwrap();
        assert!(arrival.career.hand_to_hand_enabled());
        assert_eq!(arrival.inventory.weapon, Some(Item::Cesti));
        assert_eq!(arrival.inventory.count(Item::Cesti), 1);
        arrival.validate().unwrap();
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

    fn sample(zone: u64) -> Snapshot {
        Snapshot::new(crate::save::SnapshotData {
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
            fire_witness: Default::default(),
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
            zone,
            position: [0., 0., 0.],
            motion: Default::default(),
            heading: 0.,
            walked: 0.,
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
            journey: Default::default(),
            clock: Default::default(),
            inventory: Default::default(),
            progression: Default::default(),
            career: Default::default(),
            magic: Default::default(),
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
            role: Default::default(),
            health: Default::default(),
            brace: Default::default(),
            rival: None,
            practice: None,
        })
    }

    #[test]
    fn journal_r92_round_trips_general_merits_and_r90_remains_readable() {
        use world_core::merits;
        let mut saved = crate::save::tests::support_sample();
        let legacy = Journal::new(&profile(), saved.clone()).unwrap();
        let old = legacy.encode().unwrap();
        assert_eq!(Journal::decode(&old).unwrap(), legacy);
        saved.merits.earn(merits::POINTS_PER_EXCESS);
        {
            let portable_data = saved.data_mut();
            portable_data
                .general_merits
                .spend_strength(&mut portable_data.merits)
        }
        .unwrap();
        let current = Journal::new(&profile(), saved.clone()).unwrap();
        let bytes = current.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 92);
        assert_eq!(bytes.len(), HEADER + GENERAL_MERITS_SIZE + 8);
        assert_eq!(Journal::decode(&bytes).unwrap(), current);
        assert_eq!(Journal::decode(&old).unwrap(), legacy);
    }
    #[test]
    fn journal_r93_round_trips_stona_viruna_save109_and_r92_remains_readable() {
        let mut journal = Journal::new(&profile(), crate::save::tests::support_sample()).unwrap();
        let old = journal.encode().unwrap();
        let record = journal.records.get_mut(0).unwrap();
        record.career = world_core::jobs::Career::start_campaign(
            world_core::jobs::Job::Warrior,
            world_core::campaign::Campaign::SanDoria,
        )
        .unwrap();
        record.magic = Default::default();
        record.real_magic = Default::default();
        {
            let portable_data = record.data_mut();
            portable_data.real_magic.adopt(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = record.data_mut();
            portable_data.real_magic.adopt_party(portable_data.career)
        }
        .unwrap();
        {
            let portable_data = record.data_mut();
            portable_data.real_magic.adopt_support(portable_data.career)
        }
        .unwrap();
        record.magic.mana = world_core::resources::caps(record.career).mp;
        for member in world_core::party::Member::ALL {
            record.career.recruit_companion(member).unwrap();
        }
        for member in world_core::party::Member::ALL[..5].iter().copied() {
            record.career.invite_companion(member).unwrap();
        }
        record.party_battle = world_core::party_battle::State::adopt(record.career).unwrap();
        record.party_battle.adopt_tiered_magic().unwrap();
        record.party_battle.adopt_status_recovery().unwrap();
        let bytes = journal.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 93);
        assert_eq!(bytes.len(), HEADER + STATUS_RECOVERY_SIZE + 8);
        assert_eq!(Journal::decode(&bytes).unwrap(), journal.clone());
        let legacy = Journal::decode(&old).unwrap();
        assert!(!legacy.active().party_battle.status_recovery_enabled());
    }
    #[test]
    fn journal_r94_round_trips_vitality_merits_and_preserves_pre_r94_decoding() {
        use world_core::merits;
        let mut saved = crate::save::tests::support_sample();
        let legacy = Journal::new(&profile(), saved.clone()).unwrap();
        let old = legacy.encode().unwrap();
        saved.merits.earn(merits::POINTS_PER_EXCESS);
        {
            let portable_data = saved.data_mut();
            portable_data
                .general_merits
                .spend_vitality(&mut portable_data.merits)
        }
        .unwrap();
        let current = Journal::new(&profile(), saved.clone()).unwrap();
        let bytes = current.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 94);
        assert_eq!(bytes.len(), HEADER + GENERAL_VITALITY_SIZE + 8);
        assert_eq!(Journal::decode(&bytes).unwrap(), current);
        assert_eq!(Journal::decode(&old).unwrap(), legacy);
    }
    #[test]
    fn journal_r95_appends_combat_curse_and_keeps_r94_readable() {
        let mut saved = crate::save::tests::companion_healing_sample();
        saved.merits.earn(world_core::merits::POINTS_PER_EXCESS);
        {
            let portable_data = saved.data_mut();
            portable_data
                .general_merits
                .spend_vitality(&mut portable_data.merits)
        }
        .unwrap();
        let mut journal = Journal::new(&profile(), saved.clone()).unwrap();
        let old = journal.encode().unwrap();
        assert_eq!(u32::from_le_bytes(old[8..12].try_into().unwrap()), 94);
        journal.records[0].party_battle.apply_combat_curse(0);
        journal.records[0].party_battle.apply_combat_curse(1);
        let bytes = journal.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 95);
        assert_eq!(bytes.len(), HEADER + CURSE_CURSNA_SIZE + 8);
        assert_eq!(Journal::decode(&bytes).unwrap(), journal);
        let legacy = Journal::decode(&old).unwrap();
        assert_eq!(legacy.active().general_merits.vitality(), 1);
        assert_eq!(legacy.active().party_battle.combat_curse().remaining(0), 0);
    }
    #[test]
    fn journal_r96_appends_dexterity_merits_and_keeps_r95_readable() {
        let mut saved = crate::save::tests::companion_healing_sample();
        saved.party_battle.apply_combat_curse(0);
        let legacy = Journal::new(&profile(), saved.clone()).unwrap();
        let old = legacy.encode().unwrap();
        assert_eq!(u32::from_le_bytes(old[8..12].try_into().unwrap()), 95);
        saved.merits.earn(world_core::merits::POINTS_PER_EXCESS);
        {
            let portable_data = saved.data_mut();
            portable_data
                .general_merits
                .spend_dexterity(&mut portable_data.merits)
        }
        .unwrap();
        let current = Journal::new(&profile(), saved.clone()).unwrap();
        let bytes = current.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 96);
        assert_eq!(bytes.len(), HEADER + GENERAL_DEXTERITY_SIZE + 8);
        assert_eq!(Journal::decode(&bytes).unwrap(), current);
        let decoded_legacy = Journal::decode(&old).unwrap();
        assert_eq!(decoded_legacy, legacy);
        assert_eq!(decoded_legacy.active().general_merits.dexterity(), 0);
    }
    #[test]
    fn journal_r97_appends_remaining_attributes_and_keeps_r96_readable() {
        let mut saved = crate::save::tests::companion_healing_sample();
        saved.merits.earn(world_core::merits::POINTS_PER_EXCESS * 5);
        {
            let portable_data = saved.data_mut();
            portable_data
                .general_merits
                .spend_dexterity(&mut portable_data.merits)
        }
        .unwrap();
        saved.party_battle.apply_combat_curse(0);
        let old = Journal::new(&profile(), saved.clone()).unwrap();
        let old_bytes = old.encode().unwrap();
        assert_eq!(u32::from_le_bytes(old_bytes[8..12].try_into().unwrap()), 96);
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
        let current = Journal::new(&profile(), saved.clone()).unwrap();
        let bytes = current.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 97);
        assert_eq!(bytes.len(), HEADER + GENERAL_ATTRIBUTE_EXTENSION_SIZE + 8);
        assert_eq!(Journal::decode(&bytes).unwrap(), current);
        let decoded_old = Journal::decode(&old_bytes).unwrap();
        assert_eq!(decoded_old.active().general_merits.dexterity(), 1);
        assert_eq!(decoded_old.active().general_merits.agility(), 0);
    }
    #[test]
    fn journal_r98_appends_group1_merits_and_keeps_r97_readable() {
        let mut saved = crate::save::tests::companion_healing_sample();
        saved.merits.earn(world_core::merits::POINTS_PER_EXCESS * 9);
        {
            let portable_data = saved.data_mut();
            portable_data
                .general_merits
                .spend_agility(&mut portable_data.merits)
        }
        .unwrap();
        let old = Journal::new(&profile(), saved.clone()).unwrap();
        let old_bytes = old.encode().unwrap();
        assert_eq!(u32::from_le_bytes(old_bytes[8..12].try_into().unwrap()), 97);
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
        let current = Journal::new(&profile(), saved.clone()).unwrap();
        let bytes = current.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 98);
        assert_eq!(bytes.len(), HEADER + GROUP1_MERITS_SIZE + 8);
        assert_eq!(Journal::decode(&bytes).unwrap(), current);
        assert_eq!(
            Journal::decode(&bytes).unwrap().active().group1_merits.hp(),
            1
        );
        assert_eq!(
            Journal::decode(&bytes).unwrap().active().group1_merits.mp(),
            1
        );
        assert_eq!(
            Journal::decode(&bytes)
                .unwrap()
                .active()
                .group1_merits
                .enhancing(),
            1
        );
        assert_eq!(
            Journal::decode(&bytes)
                .unwrap()
                .active()
                .group1_merits
                .elemental(),
            1
        );
        assert_eq!(
            Journal::decode(&bytes)
                .unwrap()
                .active()
                .group1_merits
                .healing(),
            1
        );
        assert_eq!(
            Journal::decode(&bytes)
                .unwrap()
                .active()
                .group1_merits
                .divine(),
            1
        );
        assert_eq!(
            Journal::decode(&bytes)
                .unwrap()
                .active()
                .group1_merits
                .enfeebling(),
            1
        );
        let decoded_old = Journal::decode(&old_bytes).unwrap();
        assert_eq!(decoded_old.active().general_merits.agility(), 1);
        assert_eq!(decoded_old.active().group1_merits.evasion(), 0);
        assert_eq!(decoded_old.active().group1_merits.hp(), 0);
        assert_eq!(decoded_old.active().group1_merits.mp(), 0);
    }
    #[test]
    fn journal_r99_appends_companion_ai_cooldowns_and_keeps_r98_payload() {
        let mut saved = crate::save::tests::companion_healing_sample();
        saved.merits.earn(world_core::merits::POINTS_PER_EXCESS);
        {
            let portable_data = saved.data_mut();
            portable_data
                .group1_merits
                .spend_evasion(&mut portable_data.merits)
        }
        .unwrap();
        let predecessor = Journal::new(&profile(), saved.clone()).unwrap();
        let predecessor_bytes = predecessor.encode().unwrap();
        assert_eq!(
            u32::from_le_bytes(predecessor_bytes[8..12].try_into().unwrap()),
            98
        );
        saved.party_battle.adopt_ai_recasts().unwrap();
        let current = Journal::new(&profile(), saved.clone()).unwrap();
        let bytes = current.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 99);
        assert_eq!(bytes.len(), HEADER + COMPANION_AI_SIZE + 8);
        assert_eq!(
            &bytes[HEADER..HEADER + 8],
            &predecessor_bytes[HEADER..HEADER + 8]
        );
        assert_eq!(
            &bytes[HEADER + 12..HEADER + GROUP1_MERITS_SIZE - 8],
            &predecessor_bytes[HEADER + 12..HEADER + GROUP1_MERITS_SIZE - 8]
        );
        assert_eq!(Journal::decode(&bytes).unwrap(), current);
        let old = Journal::decode(&predecessor_bytes).unwrap();
        assert!(!old.active().party_battle.ai_recasts_used());
    }
    /// A journal record carries a whole save, so a save116 or save117 record must
    /// survive the journal's own version/size agreement. The cleanse adoption
    /// batch changed save alone and left journal version 99 pinned to the save115
    /// extent, which made a cleanse-adopted character's journal undecodable.
    #[test]
    fn journal_roundtrips_save116_and_save117_records() {
        let mut saved = crate::save::tests::companion_healing_sample();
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
        assert_eq!(
            u32::from_le_bytes(saved.encode()[8..12].try_into().unwrap()),
            116
        );

        // Version 100 carries save116 records.
        let cleanse = Journal::new(&profile(), saved.clone()).unwrap();
        let bytes = cleanse.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 100);
        let decoded = Journal::decode(&bytes).unwrap();
        assert_eq!(decoded, cleanse);
        assert!(decoded.active().party_battle.status_cleanse_enabled());
        assert_eq!(
            decoded.active().encode(),
            cleanse.active().encode(),
            "the record bytes survive the journal round trip"
        );

        // Version 101 carries save117 records with roster-only experience.
        let mut paladin = world_core::jobs::Career::start_campaign_encounters(
            world_core::jobs::Job::Paladin,
            world_core::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let rules = world_core::job_content::rules_for(paladin).unwrap();
        paladin.award(500, rules).unwrap();
        let mut next = saved.clone();
        next.career
            .restore_roster_xp(&paladin.encode_roster_xp())
            .unwrap();
        assert_eq!(
            u32::from_le_bytes(next.encode()[8..12].try_into().unwrap()),
            117
        );
        let roster = Journal::new(&profile(), next.clone()).unwrap();
        let bytes = roster.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 101);
        let decoded = Journal::decode(&bytes).unwrap();
        assert_eq!(decoded, roster);
        assert_eq!(
            decoded
                .active()
                .career
                .xp_of(world_core::jobs::Job::Paladin),
            500
        );
        // The journal refuses a record wider than its own revision allows.
        let mut forged = bytes.clone();
        forged[8..12].copy_from_slice(&100u32.to_le_bytes());
        let sum = fingerprint(&forged[..forged.len() - 8]);
        let at = forged.len() - 8;
        forged[at..].copy_from_slice(&sum.to_le_bytes());
        assert!(Journal::decode(&forged).is_err());

        // Version 102 carries save118 records with other-nation progress.
        let mut served = next.clone();
        let mut state = world_core::other_nations::State::default();
        assert!(state
            .adopt(world_core::other_nations::Nation::Bastok)
            .unwrap());
        assert!(state.accept(world_core::other_nations::Nation::Bastok));
        served.other_nations = state;
        let newest = Journal::new(&profile(), served.clone()).unwrap();
        let bytes = newest.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 102);
        let decoded = Journal::decode(&bytes).unwrap();
        assert_eq!(decoded, newest);
        assert_eq!(
            decoded.active().other_nations.nation(),
            Some(world_core::other_nations::Nation::Bastok)
        );
    }
    #[test]
    fn cleanse_adoption_requires_the_preceding_packs_and_is_idempotent() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_shop,
        };
        let supplier = world_core::additional_magic::SUPPLIER;
        let area = Definition::new_with_spawn(
            Binding {
                scene: world_core::landscapes::VERIFIED
                    .iter()
                    .find(|row| row.area == 230)
                    .unwrap()
                    .scene,
                area_ordinal: 230,
                entity_slot: 6950,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: supplier,
                source_row: 1,
                name: "Status Magic Supplier".into(),
                role: Role::Interactable,
                home: glam::Vec3::new(4., 0., 4.),
                radius: 0.3,
                height: 1.8,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap();
        let before = area_shop::Definition::new(
            &area,
            supplier,
            world_core::additional_magic::EVERY
                .map(world_core::additional_magic::offer)
                .to_vec(),
        )
        .unwrap();
        let sample = || {
            let mut saved = crate::save::tests::companion_healing_sample();
            saved.zone = area.binding().scene;
            saved.area_identity = area.identity();
            saved.area_combat = world_core::area_combat::Population::new(&area);
            saved.area_motion =
                world_core::area_motion::Motion::from_population(&area, &saved.area_combat, None);
            saved.area_shop = area_shop::Binding::new(&before);
            saved.wallet = saved.wallet.prepare();
            saved.clone()
        };

        // The ordered predecessor packs must already be recorded.
        let early = Journal::new(&profile(), sample()).unwrap();
        assert!(early
            .adopt_status_cleanse_sources(std::slice::from_ref(&area))
            .is_err());

        let mut saved = sample();
        saved.party_battle.adopt_status_recovery().unwrap();
        saved.party_battle.adopt_cursna().unwrap();
        let journal = Journal::new(&profile(), saved.clone()).unwrap();
        let next = journal
            .adopt_status_cleanse_sources(std::slice::from_ref(&area))
            .unwrap()
            .unwrap();
        assert!(next.active().party_battle.status_cleanse_enabled());
        // All three scrolls are already sold, so adoption moves no shop state.
        assert_eq!(next.active().area_shop, journal.active().area_shop);
        // A second pass records nothing.
        assert!(next
            .adopt_status_cleanse_sources(std::slice::from_ref(&area))
            .unwrap()
            .is_none());
    }
    #[test]
    fn status_recovery_supplier_adoption_adds_only_scrolls_without_granting_knowledge() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_shop,
            party::Member,
        };
        let supplier = world_core::additional_magic::SUPPLIER;
        let area = Definition::new_with_spawn(
            Binding {
                scene: world_core::landscapes::VERIFIED
                    .iter()
                    .find(|row| row.area == 230)
                    .unwrap()
                    .scene,
                area_ordinal: 230,
                entity_slot: 6950,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: supplier,
                source_row: 1,
                name: "Status Magic Supplier".into(),
                role: Role::Interactable,
                home: glam::Vec3::new(4., 0., 4.),
                radius: 0.3,
                height: 1.8,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap();
        let before = area_shop::Definition::new(
            &area,
            supplier,
            world_core::additional_magic::EVERY
                .map(world_core::additional_magic::offer)
                .to_vec(),
        )
        .unwrap();
        let mut offers = before.offers().to_vec();
        offers.extend(
            world_core::additional_magic::STATUS_RECOVERY
                .map(world_core::additional_magic::status_recovery_offer),
        );
        let after = area_shop::Definition::new(&area, supplier, offers).unwrap();
        assert!(world_core::additional_magic::validate_status_recovery_sources(&[&after]).unwrap());

        let mut saved = crate::save::tests::companion_healing_sample();
        saved.zone = area.binding().scene;
        saved.area_identity = area.identity();
        saved.area_combat = world_core::area_combat::Population::new(&area);
        saved.area_motion =
            world_core::area_motion::Motion::from_population(&area, &saved.area_combat, None);
        saved.area_shop = area_shop::Binding::new(&before);
        saved.wallet = saved.wallet.prepare();
        let journal = Journal::new(&profile(), saved.clone()).unwrap();
        let next = journal
            .adopt_status_recovery_sources(std::slice::from_ref(&area), &before, &after)
            .unwrap()
            .unwrap();
        let upgraded = next.active();
        assert!(upgraded.party_battle.status_recovery_enabled());
        assert_eq!(upgraded.area_shop, area_shop::Binding::new(&after));
        assert!(!upgraded
            .real_magic
            .knows(upgraded.career, world_core::spellbook::Spell::Stona));
        assert!(!upgraded
            .real_magic
            .knows(upgraded.career, world_core::spellbook::Spell::Viruna));
        assert_eq!(upgraded.career, journal.active().career);
        assert_eq!(upgraded.inventory, journal.active().inventory);
        assert!(upgraded.career.party().is_active(Member::SanDoriaHealer));

        let mut cursna_offers = after.offers().to_vec();
        cursna_offers.push(world_core::additional_magic::cursna_offer());
        let after_cursna = area_shop::Definition::new(&area, supplier, cursna_offers).unwrap();
        assert!(world_core::additional_magic::validate_cursna_sources(&[&after_cursna]).unwrap());
        let cursna_next = next
            .adopt_cursna_sources(std::slice::from_ref(&area), &after, &after_cursna)
            .unwrap()
            .unwrap();
        let upgraded_cursna = cursna_next.active();
        assert!(upgraded_cursna.party_battle.cursna_enabled());
        assert_eq!(
            upgraded_cursna.area_shop,
            area_shop::Binding::new(&after_cursna)
        );
        assert!(!upgraded_cursna
            .real_magic
            .knows(upgraded_cursna.career, world_core::spellbook::Spell::Cursna));
        assert_eq!(upgraded_cursna.career, upgraded.career);
        assert_eq!(upgraded_cursna.inventory, upgraded.inventory);
    }
    #[test]
    fn companion_resources_travel_as_character_state_in_journal28() {
        let mut departure = sample(71);
        departure.career = world_core::jobs::Career::start_campaign(
            world_core::jobs::Job::Warrior,
            world_core::campaign::Campaign::SanDoria,
        )
        .unwrap();
        departure.magic.mana = 0;
        departure
            .career
            .recruit_companion(world_core::party::Member::SanDoriaHealer)
            .unwrap();
        departure
            .career
            .invite_companion(world_core::party::Member::SanDoriaHealer)
            .unwrap();
        assert!(departure.career.begin_healer_companion_cure());
        for _ in 0..60 {
            departure.career.tick_abilities();
        }
        let journal = Journal::new(&profile(), departure.clone()).unwrap();
        let mut destination = sample(72);
        destination.career = departure.career;
        destination.magic.mana = 0;
        let arrival = journal
            .travel(departure.clone(), destination.clone())
            .unwrap();
        let bytes = arrival.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 28);
        assert_eq!(bytes.len(), HEADER + 2 * COMPANION_BATTLE_SIZE + 8);
        let loaded = Journal::decode(&bytes).unwrap();
        assert_eq!(loaded.active().career.party(), departure.career.party());
        assert_eq!(loaded.active().career.healer_companion_mp(), 16);
        assert_eq!(loaded.active().career.healer_companion_cure_recast(), 240);
        assert_eq!(
            loaded.record(71).unwrap().career.party(),
            departure.career.party()
        );
        assert_eq!(
            loaded.record(72).unwrap().career.party(),
            departure.career.party()
        );
    }
    #[test]
    fn area_v17_mixed_rows_keep_content_world_local_and_reject_changed_visits() {
        let mut area = sample(71);
        area.area_identity = 91;
        let old = sample(99);
        let initial = Journal::new(&profile(), area.clone()).unwrap();
        let mixed = initial.travel(area.clone(), old.clone()).unwrap();
        let bytes = mixed.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 17);
        assert_eq!(bytes.len(), HEADER + 2 * AREA_SIZE + 8);
        let copy = Journal::decode(&bytes).unwrap();
        assert_eq!(copy.record(71).unwrap().area_identity, 91);
        assert_eq!(copy.record(99).unwrap().area_identity, 0);
        let incoming = copy.arrive(old.clone(), area.clone()).unwrap();
        assert_eq!(incoming.area_identity, 91);
        let returned = copy.travel(old.clone(), incoming).unwrap();
        assert_eq!(returned.active().area_identity, 91);
        let changed = Snapshot::new(crate::save::SnapshotData {
            area_identity: 92,
            ..(area.clone()).data().clone()
        });
        assert!(copy.arrive(old.clone(), changed.clone()).is_err());
        assert!(copy.travel(old.clone(), changed.clone()).is_err());
        assert!(returned.checkpoint(changed.clone()).is_err());
        let mut downgraded = bytes.clone();
        downgraded[8..12].copy_from_slice(&16u32.to_le_bytes());
        checksum(&mut downgraded);
        assert!(Journal::decode(&downgraded).is_err());
        assert_eq!(
            Journal::decode(
                &Journal::new(&profile(), old.clone())
                    .unwrap()
                    .encode()
                    .unwrap()
            )
            .unwrap()
            .active()
            .area_identity,
            0
        );
    }
    #[test]
    fn fire_witness_journal_and_capsule_share_the_committed_revision() {
        use world_core::area::{Actor, Binding, Definition, Role};
        let root = std::env::temp_dir().join(format!(
            "ffxi-fire-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let area = Definition::new(
            Binding {
                scene: 126,
                area_ordinal: 100,
                entity_slot: 6820,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: 0x01064006,
                source_row: 6,
                name: "Target".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
        )
        .unwrap();
        let mut snapshot = sample(126);
        snapshot.area_identity = area.identity();
        snapshot.area_combat = world_core::area_combat::Population::new(&area);
        snapshot.area_motion =
            world_core::area_motion::Motion::from_population(&area, &snapshot.area_combat, None);
        let ids: Vec<_> = snapshot.area_combat.ids().collect();
        snapshot
            .fire_witness
            .begin_area(area.identity(), &ids)
            .unwrap();
        let source = snapshot.fire_witness.player_life().unwrap();
        let target = snapshot.fire_witness.creature_life(ids[0]).unwrap();
        let tick = snapshot.clock.ticks();
        let receipt = snapshot
            .fire_witness
            .accept(area.identity(), source, target, tick, 9)
            .unwrap();
        snapshot
            .fire_witness
            .finish(receipt.action, tick, 3, true, None)
            .unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        let journal = Journal::new(&profile(), snapshot.clone())
            .unwrap()
            .with_presentation(b"candidate".to_vec())
            .unwrap();
        store.commit(None, &journal).unwrap();
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.active().fire_witness, snapshot.fire_witness);
        let capsule = loaded.active_presentation().unwrap();
        let active = loaded.active();
        capsule.validate(&active, loaded.revision()).unwrap();
        let mut stale = loaded.active().clone();
        stale.fire_witness.recreate(target.actor).unwrap();
        assert!(capsule.validate(&stale, loaded.revision()).is_err());
        let mut rollback = active.clone();
        rollback.fire_witness = Default::default();
        assert!(
            loaded.checkpoint(rollback).is_err(),
            "used serial history must not be erased"
        );
        let mut retired = active.clone();
        retired.fire_witness = retired.fire_witness.without_admission();
        let next = loaded.checkpoint(retired).unwrap();
        assert!(next.active_presentation().is_none());
        fs::remove_dir_all(root).unwrap();
    }
    fn profile() -> Profile {
        Profile::new("Explorer".into()).unwrap()
    }
    #[test]
    fn rank_ten_heir_reward_survives_fresh_on_disk_journal_restart() {
        use world_core::{inventory::Item, nation_mission::finale};

        let profile = profile();
        let snapshot = crate::save::ordinary_ability_tests::rank_ten_heir_sample();
        let journal = Journal::new(&profile, snapshot.clone()).unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-heir-journal-restart-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(&root, &profile).unwrap();
        store.commit(None, &journal).unwrap();
        let committed_bytes = fs::read(store.path()).unwrap();
        assert_eq!(committed_bytes, journal.encode().unwrap());

        // Reload through a new Store value, as a fresh process would after the
        // player closes the game and chooses Continue.
        let restarted = Store::new(&root, &profile)
            .unwrap()
            .load()
            .unwrap()
            .unwrap();
        assert_eq!(restarted, journal);
        assert_eq!(restarted.active().finale.rank(8), 10);
        assert!(restarted
            .active()
            .finale
            .completed(finale::Mission::HeirToTheLight));
        assert!(restarted.active().lightbringer.enabled());
        assert_eq!(restarted.active().inventory.count(Item::SanDorianFlag), 1);
        assert_eq!(restarted.active().wallet.gil(), 100_000);
        let mut resumed_claim = restarted.active();
        let duplicate_gil = resumed_claim.wallet.gil();
        let duplicate_flags = resumed_claim.inventory.count(Item::SanDorianFlag);
        let storage = resumed_claim.storage;
        assert!(!{
            let portable_data = resumed_claim.data_mut();
            portable_data.finale.arrive(
                230,
                1,
                &mut portable_data.wallet,
                &mut portable_data.inventory,
                storage,
            )
        });
        assert_eq!(resumed_claim.wallet.gil(), duplicate_gil);
        assert_eq!(
            resumed_claim.inventory.count(Item::SanDorianFlag),
            duplicate_flags
        );
        assert_eq!(restarted.encode().unwrap(), committed_bytes);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn reinforcement_journal41_backs_up_prior_bytes_and_rejects_downgrade() {
        let mut saved = sample(42);
        let root = std::env::temp_dir().join(format!(
            "ffxi-wave-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        let prior = Journal::new(&profile(), saved.clone()).unwrap();
        store.commit(None, &prior).unwrap();
        let original = fs::read(store.path()).unwrap();
        let mut record = [0; world_core::battle_group::RECORD_SIZE];
        record[..8].copy_from_slice(b"FFXIGRUP");
        record[8..12].copy_from_slice(&2u32.to_le_bytes());
        saved.battle_group =
            world_core::battle_group::Group::decode(&record, saved.career).unwrap();
        let waves = prior.checkpoint(saved.clone()).unwrap();
        let bytes = waves.encode().unwrap();
        assert_eq!(&bytes[8..12], &41u32.to_le_bytes());
        store.commit(Some(prior.revision()), &waves).unwrap();
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        assert_eq!(store.load().unwrap().unwrap().active(), saved.clone());
        let mut old = bytes;
        old[8..12].copy_from_slice(&40u32.to_le_bytes());
        let end = old.len() - 8;
        let hash = fingerprint(&old[..end]);
        old[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Journal::decode(&old).unwrap_err().contains("future save"));
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn feiyin_journal40_backs_up_rank5_then_preserves_seal_on_travel_and_restart() {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
            nation_mission::{feiyin, journey, Id, Progress},
        };
        let mut city = sample(journey::CHATEAU);
        city.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        city.magic.clamp_to_cap(0);
        let mut record = vec![0; 32];
        record[..8].copy_from_slice(b"FFXIMISS");
        record[8..12].copy_from_slice(&9u32.to_le_bytes());
        record[12..16].copy_from_slice(&1023u32.to_le_bytes());
        record[18..20].copy_from_slice(&10u16.to_le_bytes());
        record[23] = 1;
        record[26] = 1;
        record[27..29].copy_from_slice(&1663u16.to_le_bytes());
        record[29] = 7;
        city.nation_mission = Progress::decode(&record).unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-feiyin-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        let old = Journal::new(&profile(), city.clone()).unwrap();
        store.commit(None, &old).unwrap();
        let original = fs::read(store.path()).unwrap();
        assert!(city.nation_mission.accept(Id::RuinsOfFeiYin));
        city.nation_mission
            .visit_feiyin(journey::CHATEAU, journey::HALVER)
            .unwrap();
        let seal = old.checkpoint(city.clone()).unwrap();
        let bytes = seal.encode().unwrap();
        assert_eq!(&bytes[8..12], &40u32.to_le_bytes());
        store.commit(Some(old.revision()), &seal).unwrap();
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        let arrival = seal.arrive(city.clone(), sample(feiyin::FEIYIN)).unwrap();
        let travel = seal.travel(city.clone(), arrival.clone()).unwrap();
        store.commit(Some(seal.revision()), &travel).unwrap();
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.active(), arrival.clone());
        assert_eq!(
            loaded.active().nation_mission.feiyin_keys(),
            vec!["New Fei'Yin Seal"]
        );
        assert_eq!(loaded.active().career, city.career);
        assert_eq!(loaded.active().wallet, city.wallet);
        let mut down = bytes;
        down[8..12].copy_from_slice(&39u32.to_le_bytes());
        let end = down.len() - 8;
        let h = fingerprint(&down[..end]);
        down[end..].copy_from_slice(&h.to_le_bytes());
        assert!(Journal::decode(&down).unwrap_err().contains("future save"));
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn magicite_save53_journal39_backs_up_access_quest_and_keeps_it_across_travel() {
        use world_core::{
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
            nation_mission::magicite,
        };
        let mut city = sample(magicite::LOWER_JEUNO);
        city.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        city.magic.clamp_to_cap(0);
        let root = std::env::temp_dir().join(format!(
            "ffxi-magicite-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        let old = Journal::new(&profile(), city.clone()).unwrap();
        store.commit(None, &old).unwrap();
        let original = fs::read(store.path()).unwrap();
        {
            let portable_data = city.data_mut();
            portable_data.nation_mission.visit_magicite(
                magicite::LOWER_JEUNO,
                magicite::GHEBI,
                &mut portable_data.inventory,
                &mut portable_data.wallet,
            )
        }
        .unwrap();
        let accepted = old.checkpoint(city.clone()).unwrap();
        assert_eq!(&accepted.encode().unwrap()[8..12], &39u32.to_le_bytes());
        store.commit(Some(old.revision()), &accepted).unwrap();
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        let mut port = accepted
            .arrive(city.clone(), sample(magicite::PORT_BASTOK))
            .unwrap();
        let visited = accepted.travel(city.clone(), port.clone()).unwrap();
        store.commit(Some(accepted.revision()), &visited).unwrap();
        {
            let portable_data = port.data_mut();
            portable_data.nation_mission.visit_magicite(
                magicite::PORT_BASTOK,
                magicite::SILVER_OWL,
                &mut portable_data.inventory,
                &mut portable_data.wallet,
            )
        }
        .unwrap();
        let applied = visited.checkpoint(port.clone()).unwrap();
        store.commit(Some(visited.revision()), &applied).unwrap();
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.active(), port.clone());
        let mut back = loaded
            .arrive(port.clone(), sample(magicite::LOWER_JEUNO))
            .unwrap();
        let returned = loaded.travel(port.clone(), back.clone()).unwrap();
        store.commit(Some(loaded.revision()), &returned).unwrap();
        {
            let portable_data = back.data_mut();
            portable_data.nation_mission.visit_magicite(
                magicite::LOWER_JEUNO,
                magicite::GHEBI,
                &mut portable_data.inventory,
                &mut portable_data.wallet,
            )
        }
        .unwrap();
        let joined = returned.checkpoint(back.clone()).unwrap();
        store.commit(Some(returned.revision()), &joined).unwrap();
        let loaded = store.load().unwrap().unwrap();
        assert!(loaded.active().nation_mission.has_tenshodo_membership());
        assert_eq!(loaded.active().inventory.count(Item::TenshodoInvite), 1);
        assert_eq!(loaded.active().nation_mission.rank(), 1);
        assert_eq!(
            {
                let mut loaded_world = loaded.active();
                let portable_data = back.data_mut();
                loaded_world.nation_mission.visit_magicite(
                    magicite::LOWER_JEUNO,
                    magicite::GHEBI,
                    &mut portable_data.inventory,
                    &mut portable_data.wallet,
                )
            },
            None
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn crystal_save50_journal36_backups_and_distinct_repeat_counts_survive_restart() {
        use world_core::{
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
            nation_mission::{crystal_spring, journey, Id, Progress},
        };
        let mut source = sample(journey::CHATEAU);
        source.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        source.magic.clamp_to_cap(0);
        let mut mission = [0; 24];
        mission[..8].copy_from_slice(b"FFXIMISS");
        mission[8..12].copy_from_slice(&6u32.to_le_bytes());
        mission[12..16].copy_from_slice(&127u32.to_le_bytes());
        mission[18..20].copy_from_slice(&7u16.to_le_bytes());
        mission[23] = 2;
        source.nation_mission = Progress::decode(&mission).unwrap();
        let old = Journal::new(&profile(), source.clone()).unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-crystal-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &old).unwrap();
        let original = fs::read(store.path()).unwrap();
        assert!(source.inventory.add(Item::CrystalBass, 3));
        let bought = old.checkpoint(source.clone()).unwrap();
        let encoded = source.encode();
        assert_eq!(encoded.len(), CRYSTAL_SIZE);
        assert_eq!(&encoded[8..12], &50u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&encoded).unwrap(), source.clone());
        let mut padding = encoded.clone();
        padding[PARTY_COMBAT_SIZE - 8] = 1;
        checksum(&mut padding);
        assert!(
            Snapshot::decode(&padding).is_err(),
            "unused old-schema extension must stay zero"
        );
        assert!(std::panic::catch_unwind(|| source.encode_extended(49)).is_err());
        assert_eq!(&bought.encode().unwrap()[8..12], &36u32.to_le_bytes());
        store.commit(Some(old.revision()), &bought).unwrap();
        let backup = fs::read_dir(&root)
            .unwrap()
            .filter_map(Result::ok)
            .find(|e| e.path().extension().is_some_and(|e| e == "bak"))
            .unwrap();
        assert_eq!(fs::read(backup.path()).unwrap(), original);
        assert!(source.nation_mission.accept(Id::CrystalSpring));
        assert!({
            let portable_data = source.data_mut();
            portable_data
                .nation_mission
                .trade_crystal(&mut portable_data.inventory)
        });
        let traded = bought.checkpoint(source.clone()).unwrap();
        store.commit(Some(bought.revision()), &traded).unwrap();
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.active(), source.clone());
        assert_eq!(loaded.active().nation_mission.stage(), 1);
        source
            .nation_mission
            .visit_crystal(journey::CHATEAU, journey::HALVER)
            .unwrap();
        source
            .nation_mission
            .visit_crystal(journey::CHATEAU, crystal_spring::CHALVATOT)
            .unwrap();
        assert!(source.nation_mission.accept(Id::CrystalSpring));
        assert!({
            let portable_data = source.data_mut();
            portable_data
                .nation_mission
                .trade_crystal(&mut portable_data.inventory)
        });
        let final_log = loaded.checkpoint(source.clone()).unwrap();
        store.commit(Some(loaded.revision()), &final_log).unwrap();
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.active().nation_mission.crystal_completions(), 2);
        assert_eq!(loaded.active().nation_mission.infiltrate_completions(), 1);
        assert_eq!(loaded.active().nation_mission.davoi_completions(), 1);
        assert_eq!(loaded.active().inventory.count(Item::CrystalBass), 1);
        assert_eq!(loaded.active().nation_mission.journey_route(), 2);
        let mut downgraded = loaded.active().encode();
        downgraded[8..12].copy_from_slice(&49u32.to_le_bytes());
        checksum(&mut downgraded);
        assert!(Snapshot::decode(&downgraded).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rank_three_inner_schema_backs_up_journal35_and_preserves_report_over_travel() {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
            nation_mission::{journey, rank_three, Id, Progress},
        };
        let mut source = sample(journey::CHATEAU);
        source.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        source.magic.clamp_to_cap(0);
        source.wallet = source.wallet.prepare();
        let mut gil = source.wallet.encode();
        gil[16..20].copy_from_slice(&3150u32.to_le_bytes());
        source.wallet = world_core::currency::Wallet::decode(&gil).unwrap();
        let mut record = [0; 24];
        record[..8].copy_from_slice(b"FFXIMISS");
        record[8..12].copy_from_slice(&5u32.to_le_bytes());
        record[12..16].copy_from_slice(&63u32.to_le_bytes());
        record[18..20].copy_from_slice(&6u16.to_le_bytes());
        record[23] = 2;
        source.nation_mission = Progress::decode(&record).unwrap();
        let old = Journal::new(&profile(), source.clone()).unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-rank3-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &old).unwrap();
        let original = fs::read(store.path()).unwrap();
        assert!(source.nation_mission.accept(Id::InfiltrateDavoi));
        source
            .nation_mission
            .visit_rank_three(journey::CHATEAU, rank_three::PRINCE_DOOR)
            .unwrap();
        let current = old.checkpoint(source.clone()).unwrap();
        assert_eq!(&current.encode().unwrap()[8..12], &35u32.to_le_bytes());
        store.commit(Some(old.revision()), &current).unwrap();
        let backup = fs::read_dir(&root)
            .unwrap()
            .filter_map(Result::ok)
            .find(|e| e.path().extension().is_some_and(|s| s == "bak"))
            .unwrap();
        assert_eq!(fs::read(backup.path()).unwrap(), original);
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.active(), source.clone());
        let arrived = loaded
            .arrive(
                source.clone(),
                sample(world_core::nation_mission::DAVOI_SCENE),
            )
            .unwrap();
        let traveled = loaded.travel(source.clone(), arrived.clone()).unwrap();
        let mut scout = traveled.active();
        scout
            .nation_mission
            .visit_rank_three(
                world_core::nation_mission::DAVOI_SCENE,
                rank_three::QUEMARICOND,
            )
            .unwrap();
        let reported = traveled.checkpoint(scout.clone()).unwrap();
        let returned = reported
            .arrive(scout.clone(), sample(journey::CHATEAU))
            .unwrap();
        let traveled = reported.travel(scout.clone(), returned.clone()).unwrap();
        assert_eq!(
            Journal::decode(&traveled.encode().unwrap()).unwrap(),
            traveled
        );
        assert_eq!(traveled.active().wallet.gil(), 3150);
        assert_eq!(
            traveled.active().nation_mission.infiltrate_keys(),
            vec!["Royal Knights' Davoi Report"]
        );
        assert_eq!(traveled.active().nation_mission.journey_route(), 2);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn journey_save49_journal35_backs_up_progress_preserves_logout_and_loses_loaded_gravel_on_zone()
    {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
            nation_mission::{journey, Id, Progress},
        };
        let mut source = sample(journey::PALBOROUGH);
        source.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        source.magic.clamp_to_cap(0);
        source.wallet = source.wallet.prepare();
        let mut record = [0u8; 24];
        record[..8].copy_from_slice(b"FFXIMISS");
        record[8..12].copy_from_slice(&4u32.to_le_bytes());
        record[12..16].copy_from_slice(&31u32.to_le_bytes());
        record[18..20].copy_from_slice(&5u16.to_le_bytes());
        source.nation_mission = Progress::decode(&record).unwrap();
        let old = Journal::new(&profile(), source.clone()).unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-journey-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &old).unwrap();
        let before = fs::read(store.path()).unwrap();
        assert!(source.nation_mission.accept(Id::JourneyAbroad));
        for (scene, actor) in [
            (journey::CHATEAU, journey::HALVER),
            (journey::METALWORKS, journey::SAVAE),
            (journey::METALWORKS, journey::PIUS),
            (journey::METALWORKS, journey::GROHM),
        ] {
            assert!({
                let portable_data = source.data_mut();
                portable_data.nation_mission.visit_journey(
                    scene,
                    actor,
                    &mut portable_data.inventory,
                )
            });
        }
        assert!({
            let portable_data = source.data_mut();
            portable_data.nation_mission.trade_journey(
                journey::PALBOROUGH,
                journey::SEAM,
                &mut portable_data.inventory,
                &mut portable_data.wallet,
            )
        });
        assert!({
            let portable_data = source.data_mut();
            portable_data.nation_mission.trade_journey(
                journey::PALBOROUGH,
                journey::LID,
                &mut portable_data.inventory,
                &mut portable_data.wallet,
            )
        });
        let current = old.checkpoint(source.clone()).unwrap();
        assert_eq!(&source.encode()[8..12], &49u32.to_le_bytes());
        assert_eq!(&current.encode().unwrap()[8..12], &35u32.to_le_bytes());
        assert!(std::panic::catch_unwind(|| source.encode_extended(48)).is_err());
        store.commit(Some(old.revision()), &current).unwrap();
        let backups = fs::read_dir(&root)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|s| s == "bak"))
            .collect::<Vec<_>>();
        assert_eq!(backups.len(), 1);
        assert_eq!(fs::read(backups[0].path()).unwrap(), before);
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.active(), source.clone());
        assert_eq!(loaded.active().nation_mission.stage(), 5);
        let arrived = loaded
            .arrive(source.clone(), sample(journey::METALWORKS))
            .unwrap();
        assert_eq!(arrived.nation_mission.stage(), 4);
        assert_eq!(arrived.inventory, source.inventory);
        let traveled = loaded.travel(source.clone(), arrived.clone()).unwrap();
        assert_eq!(
            Journal::decode(&traveled.encode().unwrap()).unwrap(),
            traveled
        );
        let mut old_envelope = current.encode().unwrap();
        old_envelope[8..12].copy_from_slice(&34u32.to_le_bytes());
        checksum(&mut old_envelope);
        assert!(Journal::decode(&old_envelope).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn nation_mission_journal29_travels_and_backs_up_the_prior_schema() {
        use world_core::{
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
            nation_mission::Id,
        };
        let root = std::env::temp_dir().join(format!(
            "ffxi-nation-mission-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        let mut town = sample(71);
        town.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        {
            let portable_data = town.data_mut();
            portable_data
                .magic
                .clamp_to_cap(world_core::resources::caps(portable_data.career).mp)
        };
        let prior = Journal::new(&profile(), town.clone()).unwrap();
        store.commit(None, &prior).unwrap();
        let original = fs::read(store.path()).unwrap();
        assert!(town.nation_mission.accept(Id::SmashTheOrcishScouts));
        let accepted = prior.checkpoint(town.clone()).unwrap();
        store.commit(Some(1), &accepted).unwrap();
        let bytes = fs::read(store.path()).unwrap();
        assert_eq!(&bytes[8..12], &29u32.to_le_bytes());
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        let mut field = accepted.arrive(town.clone(), sample(99)).unwrap();
        assert_eq!(field.nation_mission, town.nation_mission);
        let visited = accepted.travel(town.clone(), field.clone()).unwrap();
        assert!(field.inventory.add(Item::OrcishAxe, 1));
        {
            let portable_data = field.data_mut();
            portable_data
                .nation_mission
                .observe_bag(portable_data.inventory)
        };
        let traveled = visited.checkpoint(field.clone()).unwrap();
        let reloaded = Journal::decode(&traveled.encode().unwrap()).unwrap();
        assert_eq!(reloaded.active(), field.clone());
        let mut returned = reloaded.arrive(field.clone(), sample(71)).unwrap();
        assert_eq!(returned.nation_mission.stage(), 1);
        assert_eq!(returned.inventory.count(Item::OrcishAxe), 1);
        let back = reloaded.travel(field.clone(), returned.clone()).unwrap();
        assert!({
            let portable_data = returned.data_mut();
            portable_data
                .nation_mission
                .hand_in_orcish_axe(&mut portable_data.inventory)
        });
        let completed = back.checkpoint(returned.clone()).unwrap();
        let reopened = Journal::decode(&completed.encode().unwrap()).unwrap();
        assert!(reopened
            .active()
            .nation_mission
            .completed(Id::SmashTheOrcishScouts));
        assert_eq!(reopened.active().inventory.count(Item::OrcishAxe), 0);
        assert_eq!(
            reopened
                .arrive(returned.clone(), sample(99))
                .unwrap()
                .nation_mission,
            returned.nation_mission
        );
        // Inner mission-schema changes also back up the exact prior journal,
        // although the enclosing journal version remains 29.
        let completed_disk = accepted.checkpoint(returned.clone()).unwrap();
        store
            .commit(Some(accepted.revision()), &completed_disk)
            .unwrap();
        let before_bat = fs::read(store.path()).unwrap();
        assert!(returned.nation_mission.accept(Id::BatHunt));
        assert!(returned.nation_mission.visit_tombstone());
        let investigating = completed_disk.checkpoint(returned.clone()).unwrap();
        store
            .commit(Some(completed_disk.revision()), &investigating)
            .unwrap();
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r{}-{:016x}.bak",
            completed_disk.revision(),
            fingerprint(&before_bat)
        ));
        assert_eq!(fs::read(backup).unwrap(), before_bat);
        let mut tomb = investigating.arrive(returned.clone(), sample(99)).unwrap();
        let entered = investigating
            .travel(returned.clone(), tomb.clone())
            .unwrap();
        assert!(tomb.inventory.add(Item::OrcishMailScales, 1));
        {
            let portable_data = tomb.data_mut();
            portable_data
                .nation_mission
                .observe_bag(portable_data.inventory)
        };
        let saved = entered.checkpoint(tomb.clone()).unwrap();
        let reloaded = Journal::decode(&saved.encode().unwrap()).unwrap();
        let mut home = reloaded.arrive(tomb.clone(), sample(71)).unwrap();
        let arrived = reloaded.travel(tomb.clone(), home.clone()).unwrap();
        assert!(home.nation_mission.examined_tombstone());
        assert_eq!(
            {
                let portable_data = home.data_mut();
                portable_data
                    .nation_mission
                    .hand_in(&mut portable_data.inventory)
            },
            Some(Id::BatHunt)
        );
        assert_eq!(home.inventory.count(Item::OrcishMailScales), 0);
        let reported = arrived.checkpoint(home.clone()).unwrap();
        assert!(Journal::decode(&reported.encode().unwrap())
            .unwrap()
            .active()
            .nation_mission
            .completed(Id::BatHunt));
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn quest_journal30_keeps_deliveries_across_travel_and_backs_up_upgrade() {
        use world_core::{
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
            nation_mission::Id,
        };
        let root = std::env::temp_dir().join(format!(
            "ffxi-quest-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        let mut town = sample(71);
        town.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        {
            let portable_data = town.data_mut();
            portable_data
                .magic
                .clamp_to_cap(world_core::resources::caps(portable_data.career).mp)
        };
        town.wallet = town.wallet.prepare();
        town.loot = {
            let portable_data = town.data_mut();
            portable_data
                .loot
                .prepare_rabbit(portable_data.progression.wins)
        }
        .unwrap();
        town.nation_mission.accept(Id::SmashTheOrcishScouts);
        let initial = Journal::new(&profile(), town.clone()).unwrap();
        store.commit(None, &initial).unwrap();
        let old = fs::read(store.path()).unwrap();
        assert_eq!(&old[8..12], &29u32.to_le_bytes());
        town.quests.accept(1).unwrap();
        let accepted = initial.checkpoint(town.clone()).unwrap();
        store.commit(Some(1), &accepted).unwrap();
        assert_eq!(
            &fs::read(store.path()).unwrap()[8..12],
            &30u32.to_le_bytes()
        );
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&old)
        ));
        assert_eq!(fs::read(backup).unwrap(), old);
        let mut field = accepted.arrive(town.clone(), sample(99)).unwrap();
        let visited = accepted.travel(town.clone(), field.clone()).unwrap();
        field.inventory.add(Item::BatWing, 4);
        let collected = visited.checkpoint(field.clone()).unwrap();
        let decoded = Journal::decode(&collected.encode().unwrap()).unwrap();
        let mut home = decoded.arrive(field.clone(), sample(71)).unwrap();
        let returned = decoded.travel(field.clone(), home.clone()).unwrap();
        assert!(home.quests.accepted(1));
        assert_eq!(
            {
                let portable_data = home.data_mut();
                portable_data.quests.hand_in(
                    1,
                    &mut portable_data.inventory,
                    &mut portable_data.wallet,
                )
            }
            .unwrap(),
            Some(200)
        );
        let delivered = returned.checkpoint(home.clone()).unwrap();
        let mut continued = Journal::decode(&delivered.encode().unwrap())
            .unwrap()
            .active();
        assert_eq!(continued.quests.completions(1), 1);
        assert_eq!(continued.wallet.gil(), 200);
        assert_eq!(
            {
                let portable_data = continued.data_mut();
                portable_data.quests.hand_in(
                    1,
                    &mut portable_data.inventory,
                    &mut portable_data.wallet,
                )
            }
            .unwrap(),
            None
        );
        assert_eq!(continued.inventory.count(Item::BatWing), 2);
        assert!(continued.quests.accept(1).unwrap());
        assert_eq!(
            {
                let portable_data = continued.data_mut();
                portable_data.quests.hand_in(
                    1,
                    &mut portable_data.inventory,
                    &mut portable_data.wallet,
                )
            }
            .unwrap(),
            Some(200)
        );
        let copy =
            Journal::decode(&delivered.checkpoint(continued).unwrap().encode().unwrap()).unwrap();
        assert_eq!(copy.active().quests.completions(1), 2);
        assert_eq!(copy.active().wallet.gil(), 400);
        let mut bad = copy.active().encode();
        bad[MISSION_SIZE - 8 + 16 + 8] ^= 1;
        checksum(&mut bad);
        assert!(Snapshot::decode(&bad).is_err());
        assert!(std::panic::catch_unwind(|| copy.active().encode_extended(43)).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn party_save48_journal34_backs_up_mid_cast_and_keeps_resources_through_travel() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            authority::{Authority, Command, Request},
            campaign::Campaign,
            jobs::{Career, Job},
            party::Member,
            party_battle,
        };
        let zone = 0xcf4bef0af0fb23d6;
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: zone,
                    area_ordinal: 100,
                    entity_slot: 6820,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: 0x01064006,
                    source_row: 6,
                    name: "Wild Rabbit".into(),
                    role: Role::Hostile,
                    home: glam::Vec3::new(2., 0., 0.),
                    radius: 0.3,
                    height: 1.2,
                }],
                glam::Vec3::ZERO,
            )
            .unwrap(),
        );
        let make = || {
            Authority::new_area(
                world_core::collision::CollisionWorld::new([
                    [[-20., 0., -20.], [20., 0., 20.], [20., 0., -20.]],
                    [[-20., 0., -20.], [-20., 0., 20.], [20., 0., 20.]],
                ]),
                glam::Vec2::ZERO,
                zone,
                area.clone(),
            )
            .unwrap()
        };
        let mut host = make();
        let mut cp = host.checkpoint();
        cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        cp.career.recruit_companion(Member::SanDoriaHealer).unwrap();
        cp.career.invite_companion(Member::SanDoriaHealer).unwrap();
        cp.magic.clamp_to_cap(0);
        cp.health.hp = 50;
        host.restore(cp.clone()).unwrap();
        let camera = crate::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        let old = crate::snapshot_checkpoint(&(host.checkpoint()), zone, camera);
        let old_journal = Journal::new(&profile(), old.clone()).unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-party-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &old_journal).unwrap();
        let original = fs::read(store.path()).unwrap();
        let mut cp = host.checkpoint();
        cp.party_battle = party_battle::State::adopt(cp.career).unwrap();
        for m in Member::ALL {
            cp.career.recruit_companion(m).unwrap();
        }
        for m in [
            Member::SanDoriaGuardian,
            Member::SanDoriaVanguard,
            Member::SanDoriaMage,
            Member::SanDoriaSupport,
        ] {
            cp.career.invite_companion(m).unwrap();
        }
        host.restore(cp.clone()).unwrap();
        for command in [
            Command::SelectTarget(Some(0x01064006)),
            Command::Engage,
            Command::SetAutoAttack(false),
        ] {
            assert!(host
                .request(Request {
                    sequence: host.next_sequence(),
                    command
                })
                .unwrap());
        }
        for _ in 0..8 {
            host.advance(1. / 60.).unwrap();
        }
        let saved = crate::snapshot_checkpoint(&(host.checkpoint()), zone, camera);
        saved.validate().unwrap();
        assert!(saved.party_battle.actor(Member::SanDoriaHealer).cast < u16::MAX);
        assert_eq!(saved.party_battle.actor(Member::SanDoriaHealer).mp, 16);
        assert_eq!(&saved.encode()[8..12], &48u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
        let checkpoint = old_journal.checkpoint(saved.clone()).unwrap();
        store.commit(Some(1), &checkpoint).unwrap();
        assert_eq!(&checkpoint.encode().unwrap()[8..12], &34u32.to_le_bytes());
        assert_eq!(store.load().unwrap().unwrap(), checkpoint);
        assert!(std::panic::catch_unwind(|| saved.encode_extended(47)).is_err());
        let backups = fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "bak"))
            .collect::<Vec<_>>();
        assert!(backups.iter().any(|p| fs::read(p).unwrap() == original));
        let mut restarted = make();
        restarted
            .restore(crate::checkpoint(&(saved.clone())))
            .unwrap();
        assert_eq!(restarted.checkpoint(), host.checkpoint());
        for _ in 0..20 {
            host.advance(1. / 60.).unwrap();
            restarted.advance(1. / 60.).unwrap();
            assert_eq!(host.checkpoint(), restarted.checkpoint());
        }
        // Travel cancels incomplete NPC actions without restoring paid MP.
        if host.state().practice.is_some_and(|r| r.active()) {
            assert!(host
                .request(Request {
                    sequence: host.next_sequence(),
                    command: Command::Disengage
                })
                .unwrap());
        } else {
            assert_eq!(
                host.state().practice.unwrap().outcome,
                world_core::practice::Outcome::Won
            );
            assert_eq!(host.state().progression.wins, 1);
        }

        let outgoing = crate::snapshot_checkpoint(&(host.checkpoint()), zone, camera);
        outgoing.validate().unwrap();
        let current = checkpoint.checkpoint(outgoing.clone()).unwrap();
        let mut target = sample(72);
        let town = Definition::new_with_spawn(
            Binding {
                scene: 72,
                area_ordinal: 230,
                entity_slot: 6950,
                entity_source: 91,
                area_source: 92,
            },
            vec![],
            glam::Vec3::ZERO,
        )
        .unwrap();
        target.area_identity = town.identity();
        target.area_combat = world_core::area_combat::Population::new(&town);
        target.area_motion =
            world_core::area_motion::Motion::from_population(&town, &target.area_combat, None);
        let incoming = current.arrive(outgoing.clone(), target.clone()).unwrap();
        assert_eq!(
            incoming.party_battle.actor(Member::SanDoriaHealer).mp,
            outgoing.party_battle.actor(Member::SanDoriaHealer).mp
        );
        assert!(!incoming.party_battle.actor(Member::SanDoriaHealer).placed);
        assert_eq!(
            incoming.party_battle.actor(Member::SanDoriaHealer).cast,
            u16::MAX
        );
        let travel = current.travel(outgoing.clone(), incoming).unwrap();
        // (The objectives' record has a file of its own.)
        let bytes = travel.encode().unwrap();
        assert_eq!(Journal::decode(&bytes).unwrap().encode().unwrap(), bytes);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rank_two_save47_journal33_preserves_keeper_spare_sword_and_exact_backup() {
        use world_core::{
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
            nation_mission::{self, Id},
        };
        let mut saved = sample(nation_mission::LATHEINE_SCENE);
        saved.career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data
                .magic
                .clamp_to_cap(world_core::resources::caps(portable_data.career).mp)
        };
        saved.wallet = saved.wallet.prepare();
        {
            let saved = saved.data_mut();
            let p = &mut saved.nation_mission;
            assert!(p.accept(Id::SmashTheOrcishScouts));
            saved.inventory.add(Item::OrcishAxe, 1);
            p.report(&mut saved.inventory, &mut saved.wallet).unwrap();
            assert!(p.accept(Id::BatHunt));
            p.visit_tombstone();
            saved.inventory.add(Item::OrcishMailScales, 1);
            p.report(&mut saved.inventory, &mut saved.wallet).unwrap();
            assert!(p.accept(Id::SaveTheChildren));
            p.visit_arnau();
            p.enter_rescue();
            for id in nation_mission::RESCUE_BOSSES {
                p.rescue_victory(id);
            }
            p.visit_hut();
            p.report(&mut saved.inventory, &mut saved.wallet).unwrap();
        }
        let root = std::env::temp_dir().join(format!(
            "ffxi-rank-two-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        let old = Journal::new(&profile(), saved.clone()).unwrap();
        store.commit(None, &old).unwrap();
        let previous = fs::read(store.path()).unwrap();
        assert!(saved.nation_mission.accept_with_seed(Id::RescueDrill, 2));
        let checkpoint = old.checkpoint(saved.clone()).unwrap();
        store.commit(Some(1), &checkpoint).unwrap();
        assert_eq!(&saved.encode()[8..12], &47u32.to_le_bytes());
        assert_eq!(&checkpoint.encode().unwrap()[8..12], &33u32.to_le_bytes());
        saved = store.load().unwrap().unwrap().active();
        for (scene, actor) in [
            (nation_mission::LATHEINE_SCENE, nation_mission::VICORPASSE),
            (nation_mission::ORDELLE_SCENE, nation_mission::RUILLONT),
        ] {
            {
                let portable_data = saved.data_mut();
                portable_data.nation_mission.visit_rank_two(
                    scene,
                    actor,
                    &mut portable_data.inventory,
                )
            }
            .unwrap();
        }
        assert!(saved.inventory.add(Item::BronzeSword, 1));
        assert_eq!(
            {
                let portable_data = saved.data_mut();
                portable_data.nation_mission.visit_rank_two(
                    nation_mission::LATHEINE_SCENE,
                    nation_mission::SWORD_KEEPERS[0],
                    &mut portable_data.inventory,
                )
            },
            None
        );
        {
            let portable_data = saved.data_mut();
            portable_data.nation_mission.visit_rank_two(
                nation_mission::LATHEINE_SCENE,
                nation_mission::SWORD_KEEPERS[2],
                &mut portable_data.inventory,
            )
        }
        .unwrap();
        assert_eq!(saved.inventory.count(Item::BronzeSword), 2);
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
        assert!(std::panic::catch_unwind(|| saved.encode_extended(46)).is_err());
        let mut downgrade = saved.encode();
        downgrade[8..12].copy_from_slice(&46u32.to_le_bytes());
        checksum(&mut downgrade);
        assert!(Snapshot::decode(&downgrade).is_err());
        let delivered = checkpoint.checkpoint(saved.clone()).unwrap();
        store.commit(Some(2), &delivered).unwrap();
        assert_eq!(store.load().unwrap().unwrap(), delivered);
        saved = store.load().unwrap().unwrap().active();
        assert!({
            let portable_data = saved.data_mut();
            portable_data
                .nation_mission
                .trade_drill_sword(&mut portable_data.inventory)
        });
        assert!(!{
            let portable_data = saved.data_mut();
            portable_data
                .nation_mission
                .trade_drill_sword(&mut portable_data.inventory)
        });
        assert_eq!(saved.inventory.count(Item::BronzeSword), 1);
        let backup = fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "bak"))
            .any(|p| fs::read(p).unwrap() == previous);
        assert!(backup);
        // A spare sword on its own also needs the new envelope, even before the quest.
        let mut spare = sample(nation_mission::LATHEINE_SCENE);
        spare.career = saved.career;
        {
            let portable_data = spare.data_mut();
            portable_data
                .magic
                .clamp_to_cap(world_core::resources::caps(portable_data.career).mp)
        };
        assert!(spare.inventory.add(Item::BronzeSword, 2));
        assert_eq!(&spare.encode()[8..12], &47u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&spare.encode()).unwrap(), spare.clone());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn support_save46_journal32_keeps_ordered_progress_zone_unlock_and_exact_backups() {
        use world_core::{
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
            support_job,
        };
        let mut saved = sample(support_job::SELBINA);
        saved.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        let rules = world_core::job_content::rules_for(saved.career).unwrap();
        saved.career.award(39750, rules).unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data
                .magic
                .clamp_to_cap(world_core::resources::caps(portable_data.career).mp)
        };
        let area = world_core::area::Definition::new_with_spawn(
            world_core::area::Binding {
                scene: support_job::SELBINA,
                area_ordinal: 248,
                entity_slot: 6968,
                entity_source: 91,
                area_source: 92,
            },
            vec![],
            glam::Vec3::ZERO,
        )
        .unwrap();
        saved.area_identity = area.identity();
        saved.area_combat = world_core::area_combat::Population::new(&area);
        saved.area_motion =
            world_core::area_motion::Motion::from_population(&area, &saved.area_combat, None);
        let old = Journal::new(&profile(), saved.clone()).unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-support-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &old).unwrap();
        let previous = fs::read(store.path()).unwrap();
        saved.career.accept_elder_memories().unwrap();
        saved.inventory.add(Item::DamselflyWorm, 1);
        let accepted = old.checkpoint(saved.clone()).unwrap();
        store.commit(Some(1), &accepted).unwrap();
        assert_eq!(&accepted.encode().unwrap()[8..12], &32u32.to_le_bytes());
        assert_eq!(&saved.encode()[8..12], &46u32.to_le_bytes());
        assert_eq!(
            Journal::decode(&accepted.encode().unwrap()).unwrap(),
            accepted
        );
        assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
        for item in support_job::ITEMS {
            if saved.inventory.count(item) == 0 {
                saved.inventory.add(item, 1);
            }
            assert_eq!(
                {
                    let portable_data = saved.data_mut();
                    portable_data
                        .career
                        .trade_elder_memories(&mut portable_data.inventory)
                },
                Some(item)
            );
        }
        assert!(saved.career.support().pending_zone());
        let completed = accepted.checkpoint(saved.clone()).unwrap();
        store.commit(Some(2), &completed).unwrap();
        let mut target = sample(support_job::DUNES);
        target.career = saved.career;
        target.magic.clamp_to_cap(0);
        let destination = world_core::area::Definition::new_with_spawn(
            world_core::area::Binding {
                scene: support_job::DUNES,
                area_ordinal: 103,
                entity_slot: 6823,
                entity_source: 91,
                area_source: 92,
            },
            vec![],
            glam::Vec3::ZERO,
        )
        .unwrap();
        target.area_identity = destination.identity();
        target.area_combat = world_core::area_combat::Population::new(&destination);
        target.area_motion = world_core::area_motion::Motion::from_population(
            &destination,
            &target.area_combat,
            None,
        );
        let arrival = completed.arrive(saved.clone(), target.clone()).unwrap();
        assert!(arrival.career.support().ready());
        assert!(!saved.career.support().ready());
        let arrived = completed.travel(saved.clone(), arrival.clone()).unwrap();
        store.commit(Some(3), &arrived).unwrap();
        assert!(store
            .load()
            .unwrap()
            .unwrap()
            .active()
            .career
            .support()
            .ready());
        assert_eq!(arrived.world_count(), 2);
        let returning = arrived.arrive(arrival, saved.clone()).unwrap();
        assert!(
            returning.career.support().ready(),
            "active character progress overrides stale visited-world copies"
        );
        let mut bad = saved.encode();
        bad[8..12].copy_from_slice(&45u32.to_le_bytes());
        checksum(&mut bad);
        assert!(Snapshot::decode(&bad).is_err());
        assert!(std::panic::catch_unwind(|| saved.encode_extended(45)).is_err());
        let backup = fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "bak"))
            .any(|p| fs::read(p).unwrap() == previous);
        assert!(backup);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn group_save45_journal31_preserves_all_attack_timers_and_upgrade_backup() {
        use glam::{Vec2, Vec3};
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            authority::{Authority, Command, Request},
            campaign::Campaign,
            collision::CollisionWorld,
            inventory::Item,
            jobs::{Career, Job},
            nation_mission::{self, Id},
        };
        let scene = nation_mission::GHELSBA_SCENE;
        let actors = [
            (
                nation_mission::HUT_DOOR,
                Role::Interactable,
                Vec3::new(0., 0., -2.),
            ),
            (
                nation_mission::RESCUE_BOSSES[0],
                Role::Hostile,
                Vec3::new(2., 0., 0.),
            ),
            (
                nation_mission::RESCUE_BOSSES[1],
                Role::Hostile,
                Vec3::new(0., 0., 2.),
            ),
            (
                nation_mission::RESCUE_BOSSES[2],
                Role::Hostile,
                Vec3::new(-2., 0., 0.),
            ),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (id, role, home))| Actor {
            id,
            source_row: i as u32 + 1,
            name: format!("Actor{id:x}"),
            role,
            home,
            radius: 0.3,
            height: 1.8,
        })
        .collect();
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: 140,
                    entity_slot: 6860,
                    entity_source: 91,
                    area_source: 92,
                },
                actors,
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut authority = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            scene,
            area,
        )
        .unwrap();
        let mut cp = authority.checkpoint();
        cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        {
            let portable_data = cp.data_mut();
            portable_data.career.award(
                28350,
                world_core::job_content::rules_for(portable_data.career).unwrap(),
            )
        }
        .unwrap();
        cp.health.hp = world_core::resources::caps(cp.career).hp;
        {
            let portable_data = cp.data_mut();
            portable_data
                .magic
                .clamp_to_cap(world_core::resources::caps(portable_data.career).mp)
        };
        cp.wallet = cp.wallet.prepare();
        cp.nation_mission.accept(Id::SmashTheOrcishScouts);
        cp.inventory.add(Item::OrcishAxe, 1);
        {
            let portable_data = cp.data_mut();
            portable_data
                .nation_mission
                .hand_in(&mut portable_data.inventory)
        };
        cp.nation_mission.accept(Id::BatHunt);
        cp.inventory.add(Item::OrcishMailScales, 1);
        cp.nation_mission.visit_tombstone();
        {
            let portable_data = cp.data_mut();
            portable_data
                .nation_mission
                .hand_in(&mut portable_data.inventory)
        };
        cp.nation_mission.accept(Id::SaveTheChildren);
        cp.nation_mission.visit_arnau();
        authority.restore(cp.clone()).unwrap();
        let camera = crate::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        let initial = crate::snapshot(authority.state(), scene, camera);
        assert_eq!(&initial.encode()[8..12], &43u32.to_le_bytes());
        let root = std::env::temp_dir().join(format!(
            "ffxi-group-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        let before = Journal::new(&profile(), initial.clone()).unwrap();
        store.commit(None, &before).unwrap();
        let original = fs::read(store.path()).unwrap();
        assert!(authority
            .request(Request {
                sequence: 0,
                command: Command::Interact
            })
            .unwrap());
        assert!(authority
            .request(Request {
                sequence: 1,
                command: Command::EnterBattlefield
            })
            .unwrap());
        for _ in 0..230 {
            authority.advance(1. / 60.).unwrap();
        }
        let mut current = crate::snapshot(authority.state(), scene, camera);
        // The rank points ride in the conquest sidecar, not in this record.
        assert!(current.conquest.rank().is_some());
        current.data_mut().conquest = Default::default();
        let encoded = current.encode();
        assert_eq!(&encoded[8..12], &45u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&encoded).unwrap(), current.clone());
        let next = before.checkpoint(current.clone()).unwrap();
        store.commit(Some(1), &next).unwrap();
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(
            &fs::read(store.path()).unwrap()[8..12],
            &31u32.to_le_bytes()
        );
        assert_eq!(loaded.active(), current.clone());
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        let mut saved = authority.checkpoint();
        saved.data_mut().conquest = Default::default();
        authority
            .restore(crate::checkpoint(&(loaded.active())))
            .unwrap();
        assert_eq!(authority.checkpoint(), saved.clone());
        for _ in 0..60 {
            authority.advance(1. / 60.).unwrap();
        }
        assert_eq!(
            authority.state().health.hp,
            current.health.hp,
            "loaded past impacts do not replay"
        );
        let mut bad = encoded;
        bad[QUEST_SIZE - 8 + 24] ^= 1;
        checksum(&mut bad);
        assert!(Snapshot::decode(&bad).is_err());
        assert!(std::panic::catch_unwind(|| current.encode_extended(44)).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    fn checksum(bytes: &mut [u8]) {
        let end = bytes.len() - 8;
        let sum = fingerprint(&bytes[..end]);
        bytes[end..].copy_from_slice(&sum.to_le_bytes());
    }
    #[test]
    fn enemy_loot_v11_travels_as_character_state_and_rejects_replacement() {
        let mut source = sample(126);
        source.progression.wins = 1;
        let mut loot = world_core::loot::Pool::start().encode();
        loot[16..20]
            .copy_from_slice(&(world_core::inventory::Item::TrainingSalve as u32).to_le_bytes());
        loot[20..22].copy_from_slice(&1u16.to_le_bytes());
        source.loot = world_core::loot::Pool::decode(&loot, 1).unwrap();
        let mut journal = Journal::new(&profile(), source.clone()).unwrap();
        let bytes = journal.encode().unwrap();
        assert_eq!(&bytes[8..12], &11u32.to_le_bytes());
        assert_eq!(Journal::decode(&bytes).unwrap().active().loot, source.loot);
        let arrival = journal.arrive(source.clone(), sample(118)).unwrap();
        assert_eq!(arrival.loot, source.loot);
        let mut forged = arrival.clone();
        forged.loot = Default::default();
        assert!(journal.travel(source.clone(), forged.clone()).is_err());
        journal = journal.travel(source.clone(), arrival.clone()).unwrap();
        let returned = journal.arrive(arrival.clone(), sample(126)).unwrap();
        assert_eq!(returned.loot, source.loot);
        let mut old = bytes;
        old[8..12].copy_from_slice(&10u32.to_le_bytes());
        checksum(&mut old);
        assert!(Journal::decode(&old).is_err());
    }
    #[test]
    fn timing_journal_v10_keeps_old_visit_and_rejects_downgrade() {
        use world_core::{
            inventory::Item,
            jobs::{Career, Job},
            practice::Round,
        };
        let mut source = sample(126);
        source.career = Career::start_timed(Job::Warrior).unwrap();
        source.magic.clamp_to_cap(0);
        source.inventory.add(Item::OnionSword, 1);
        source.inventory.weapon = Some(Item::OnionSword);
        let mut round = Round::default();
        assert!(round.attack_with_timing(29, 228));
        round.tick_events(true, false);
        source.practice = Some(round);
        let mut journal = Journal::new(&profile(), sample(118)).unwrap();
        journal.upsert(source.clone()).unwrap();
        journal.active = 126;
        let bytes = journal.encode().unwrap();
        assert_eq!(&bytes[8..12], &10u32.to_le_bytes());
        assert_eq!(
            Journal::decode(&bytes).unwrap().record(126).cloned(),
            Some(source.clone())
        );
        let mut old = bytes;
        old[8..12].copy_from_slice(&9u32.to_le_bytes());
        checksum(&mut old);
        assert!(Journal::decode(&old).is_err());
    }
    #[cfg(unix)]
    #[test]
    fn guard_drop_unlocks_despite_an_inherited_open_description() {
        use std::os::fd::{AsRawFd, FromRawFd};
        let root = std::env::temp_dir().join(format!(
            "ffxi-lock-inherited-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let path = root.join("journeys.lock");
        let owner = lock(&path).unwrap();
        // dup models the shared open description inherited by fork without
        // running any Rust operations in a forked multithreaded child.
        // SAFETY: source descriptor is live; successful dup gives a new owned FD.
        let duplicate = unsafe { libc::dup(owner._file.as_raw_fd()) };
        assert!(duplicate >= 0);
        // SAFETY: this test owns the successful duplicate exactly once.
        let inherited = unsafe { File::from_raw_fd(duplicate) };
        assert!(lock(&path).is_err());
        drop(owner);
        let next = lock(&path).expect("inherited descriptor retained released lock");
        drop(inherited);
        assert!(
            lock(&path).is_err(),
            "old descriptor released a newer owner's lock"
        );
        drop(next);
        drop(lock(&path).unwrap());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn recovery_journal_v3_keeps_old_visits_and_rejects_downgrade() {
        let legacy = Journal::new(&profile(), sample(126)).unwrap();
        let incoming = {
            let portable_data = &legacy;
            portable_data.arrive(portable_data.active(), sample(118))
        }
        .unwrap();
        let traveled = {
            let portable_data = &legacy;
            portable_data.travel(portable_data.active(), incoming.clone())
        }
        .unwrap();
        let mut resting = traveled.active();
        resting.health.rest_mode = world_core::health::RestMode::HpMp;
        resting.health.resting = Some(119);
        resting.magic.mana = 37;
        let journal = traveled.checkpoint(resting.clone()).unwrap();
        let bytes = journal.encode().unwrap();
        assert_eq!(&bytes[8..12], &3u32.to_le_bytes());
        assert_eq!(bytes.len(), HEADER + 2 * CAREER_SIZE + 8);
        let restored = Journal::decode(&bytes).unwrap();
        assert_eq!(restored, journal);
        assert_eq!(restored.active(), resting.clone());
        assert_eq!(
            restored
                .records
                .iter()
                .find(|record| record.zone == 126)
                .unwrap()
                .health
                .rest_mode,
            world_core::health::RestMode::HpOnly
        );
        assert!(restored.travel(resting.clone(), sample(126)).is_err());
        let mut downgrade = bytes;
        downgrade[8..12].copy_from_slice(&2u32.to_le_bytes());
        checksum(&mut downgrade);
        assert!(Journal::decode(&downgrade).is_err());
    }

    #[test]
    fn manafont_journal_v4_keeps_legacy_visits_and_timers_across_travel() {
        let legacy = Journal::new(&profile(), sample(126)).unwrap();
        let incoming = {
            let portable_data = &legacy;
            portable_data.arrive(portable_data.active(), sample(118))
        }
        .unwrap();
        let traveled = {
            let portable_data = &legacy;
            portable_data.travel(portable_data.active(), incoming.clone())
        }
        .unwrap();
        let mut source = traveled.active();
        source.career = world_core::jobs::Career::start(
            world_core::jobs::Job::BlackMage,
            world_core::job_content::prototype().unwrap(),
        );
        assert!(source.career.begin_manafont());
        source.career.tick_abilities();
        let journal = traveled.checkpoint(source.clone()).unwrap();
        let bytes = journal.encode().unwrap();
        assert_eq!(&bytes[8..12], &4u32.to_le_bytes());
        assert_eq!(bytes.len(), HEADER + 2 * MANAFONT_SIZE + 8);
        let loaded = Journal::decode(&bytes).unwrap();
        assert_eq!(loaded, journal);
        assert_eq!(
            loaded
                .records
                .iter()
                .find(|record| record.zone == 126)
                .unwrap()
                .career,
            world_core::jobs::Career::default()
        );
        let returned = loaded.arrive(source.clone(), sample(126)).unwrap();
        assert_eq!(returned.career, source.career);
        let mut downgrade = bytes;
        downgrade[8..12].copy_from_slice(&3u32.to_le_bytes());
        checksum(&mut downgrade);
        assert!(Journal::decode(&downgrade).is_err());
    }

    #[test]
    fn hunt_reward_v7_mixed_records_travel_and_downgrade_rejection() {
        use world_core::{
            inventory::Item,
            jobs::{Career, ChangeContext, Job},
            journey::Journey,
        };
        let mut source = sample(126);
        source.career = Career::start_equipped(Job::Monk).unwrap();
        source.magic.clamp_to_cap(0);
        source.journey = Journey::ForestCleared;
        source.rival = Some(world_core::rival::Rival::new(glam::Vec3::ZERO).record);
        source.progression.wins = 1;
        assert!({
            let portable_data = source.data_mut();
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
            let portable_data = source.data_mut();
            portable_data
                .inventory
                .equip(Some(Item::AshStaff), portable_data.career)
        });
        let mut journal = Journal::new(&profile(), sample(118)).unwrap();
        journal.upsert(source.clone()).unwrap();
        journal.active = source.zone;
        let bytes = journal.encode().unwrap();
        assert_eq!(&bytes[8..12], &7u32.to_le_bytes());
        let loaded = Journal::decode(&bytes).unwrap();
        assert_eq!(loaded, journal.clone());
        assert_eq!(loaded.record(118).unwrap().career, Career::default());
        let mut destination = sample(125);
        destination.rival = source.rival;
        let incoming = loaded.arrive(source.clone(), destination.clone()).unwrap();
        assert_eq!(incoming.inventory, source.inventory);
        assert_eq!(incoming.career, source.career);
        let traveled = loaded.travel(source.clone(), incoming.clone()).unwrap();
        let returned = traveled.arrive(incoming, sample(126)).unwrap();
        assert_eq!(returned.inventory, source.inventory);
        assert_eq!(returned.career, source.career);
        let mut bad = bytes;
        bad[8..12].copy_from_slice(&6u32.to_le_bytes());
        checksum(&mut bad);
        assert!(Journal::decode(&bad).is_err());
    }
    #[test]
    fn sword_v9_keeps_legacy_visits_and_rejects_proficiency_replacement() {
        let legacy = sample(126);
        let mut source = sample(118);
        source.career =
            world_core::jobs::Career::start_equipped(world_core::jobs::Job::Warrior).unwrap();
        source.magic.clamp_to_cap(0);
        let mut tp = [0u8; 16];
        tp[..4].copy_from_slice(b"TPC1");
        tp[8..].copy_from_slice(&world_core::tactical::identity().to_le_bytes());
        source.tactical = world_core::tactical::Tactical::decode(&tp).unwrap();
        let mut study = [0u8; 16];
        study[..4].copy_from_slice(b"SWP1");
        study[4..6].copy_from_slice(&5u16.to_le_bytes());
        study[8..].copy_from_slice(&world_core::sword_study::identity().to_le_bytes());
        source.sword_study = world_core::sword_study::Study::decode(&study).unwrap();
        let mut journal = Journal::new(&profile(), legacy.clone()).unwrap();
        journal.active = 118;
        journal.upsert(source.clone()).unwrap();
        let bytes = journal.encode().unwrap();
        assert_eq!(&bytes[8..12], &9u32.to_le_bytes());
        assert_eq!(bytes.len(), HEADER + 2 * 504 + 8);
        let loaded = Journal::decode(&bytes).unwrap();
        assert!(!loaded.record(126).unwrap().sword_study.enabled());
        assert_eq!(loaded.active(), source.clone());
        let returned = loaded.arrive(source.clone(), legacy.clone()).unwrap();
        assert_eq!(returned.sword_study, source.sword_study);
        let mut forged = returned.clone();
        forged.sword_study = Default::default();
        assert!(loaded.travel(source.clone(), forged).is_err());
        assert!(loaded
            .travel(source.clone(), returned)
            .unwrap()
            .active()
            .sword_study
            .learned());
        let mut down = bytes;
        down[8..12].copy_from_slice(&8u32.to_le_bytes());
        checksum(&mut down);
        assert!(Journal::decode(&down).is_err());
    }

    #[test]
    fn dagger_v14_carries_study_across_legacy_worlds_and_rejects_replacement() {
        let legacy = sample(126);
        let mut source = sample(118);
        source.career =
            world_core::jobs::Career::start_equipped(world_core::jobs::Job::Thief).unwrap();
        source.magic.mana = 0;
        source.tactical = world_core::tactical::Tactical::start(source.career).unwrap();
        let mut study = world_core::dagger_study::Study::start(source.tactical, source.career)
            .unwrap()
            .encode();
        study[4..6].copy_from_slice(&5u16.to_le_bytes());
        source.dagger_study = world_core::dagger_study::Study::decode(&study).unwrap();
        let mut journal = Journal::new(&profile(), legacy.clone()).unwrap();
        journal.active = 118;
        journal.upsert(source.clone()).unwrap();
        let bytes = journal.encode().unwrap();
        assert_eq!(&bytes[8..12], &14u32.to_le_bytes());
        assert_eq!(bytes.len(), HEADER + 2 * 704 + 8);
        let loaded = Journal::decode(&bytes).unwrap();
        assert_eq!(loaded.active(), source.clone());
        assert!(!loaded.record(126).unwrap().dagger_study.enabled());
        let returned = loaded.arrive(source.clone(), legacy.clone()).unwrap();
        assert_eq!(returned.dagger_study, source.dagger_study);
        assert!(returned.poison.effect().is_none());
        let mut bad = returned.clone();
        bad.dagger_study = Default::default();
        assert!(loaded.travel(source.clone(), bad).is_err());
        let traveled = loaded.travel(source.clone(), returned).unwrap();
        assert!(traveled.active().dagger_study.learned());
        let mut down = bytes;
        down[8..12].copy_from_slice(&13u32.to_le_bytes());
        checksum(&mut down);
        assert!(Journal::decode(&down).is_err());
    }

    #[test]
    fn staff_v13_keeps_legacy_visits_and_rejects_proficiency_replacement() {
        let legacy = sample(126);
        let mut source = sample(118);
        source.career =
            world_core::jobs::Career::start_equipped(world_core::jobs::Job::BlackMage).unwrap();
        let mut tp = [0u8; 16];
        tp[..4].copy_from_slice(b"TPC1");
        tp[8..].copy_from_slice(&world_core::tactical::identity().to_le_bytes());
        source.tactical = world_core::tactical::Tactical::decode(&tp).unwrap();
        let mut study = [0u8; 16];
        study[..4].copy_from_slice(b"STP1");
        study[4..6].copy_from_slice(&5u16.to_le_bytes());
        study[8..].copy_from_slice(&world_core::staff_study::identity().to_le_bytes());
        source.staff_study = world_core::staff_study::Study::decode(&study).unwrap();
        let mut journal = Journal::new(&profile(), legacy.clone()).unwrap();
        journal.active = 118;
        journal.upsert(source.clone()).unwrap();
        let bytes = journal.encode().unwrap();
        assert_eq!(&bytes[8..12], &13u32.to_le_bytes());
        assert_eq!(bytes.len(), HEADER + 2 * STAFF_SIZE + 8);
        let loaded = Journal::decode(&bytes).unwrap();
        assert!(!loaded.record(126).unwrap().staff_study.enabled());
        assert_eq!(loaded.active(), source.clone());
        let returned = loaded.arrive(source.clone(), legacy.clone()).unwrap();
        assert_eq!(returned.staff_study, source.staff_study);
        let mut forged = returned.clone();
        forged.staff_study = Default::default();
        assert!(loaded.travel(source.clone(), forged).is_err());
        assert!(loaded
            .travel(source.clone(), returned)
            .unwrap()
            .active()
            .staff_study
            .learned());
        let mut down = bytes;
        down[8..12].copy_from_slice(&12u32.to_le_bytes());
        checksum(&mut down);
        assert!(Journal::decode(&down).is_err());
    }

    #[test]
    fn tactical_v8_preserves_points_and_rejects_travel_replacement() {
        let mut source = sample(126);
        source.career =
            world_core::jobs::Career::start_equipped(world_core::jobs::Job::Warrior).unwrap();
        source.magic.clamp_to_cap(0);
        let mut tp = [0u8; 16];
        tp[..4].copy_from_slice(b"TPC1");
        tp[4..6].copy_from_slice(&950u16.to_le_bytes());
        tp[8..].copy_from_slice(&world_core::tactical::identity().to_le_bytes());
        source.tactical = world_core::tactical::Tactical::decode(&tp).unwrap();
        let journal = Journal::new(&profile(), source.clone()).unwrap();
        let incoming = journal.arrive(source.clone(), sample(118)).unwrap();
        assert_eq!(incoming.tactical, source.tactical);
        let journal = journal.travel(source.clone(), incoming.clone()).unwrap();
        let bytes = journal.encode().unwrap();
        assert_eq!(&bytes[8..12], &8u32.to_le_bytes());
        let restored = Journal::decode(&bytes).unwrap();
        assert_eq!(restored.active().tactical, source.tactical);
        let returned = restored.arrive(restored.active(), sample(126)).unwrap();
        assert_eq!(returned.tactical, source.tactical);
        let mut forged = returned.clone();
        forged.tactical = Default::default();
        assert!(restored.travel(restored.active(), forged.clone()).is_err());
        let mut down = bytes;
        down[8..12].copy_from_slice(&7u32.to_le_bytes());
        checksum(&mut down);
        assert!(Journal::decode(&down).is_err());
    }

    #[test]
    fn equipment_v6_travel_and_codec_preserve_owned_equipped_weapon() {
        use world_core::{
            inventory::Item,
            jobs::{Career, Job},
        };
        let mut source = sample(126);
        source.career = Career::start_equipped(Job::Warrior).unwrap();
        source.magic.clamp_to_cap(0);
        assert!(source.inventory.add(Item::OnionSword, 1));
        assert!({
            let portable_data = source.data_mut();
            portable_data
                .inventory
                .equip(Some(Item::OnionSword), portable_data.career)
        });
        let journal = Journal::new(&profile(), source.clone()).unwrap();
        let incoming = journal.arrive(source.clone(), sample(118)).unwrap();
        assert_eq!(incoming.inventory, source.inventory);
        let journal = journal.travel(source.clone(), incoming.clone()).unwrap();
        let bytes = journal.encode().unwrap();
        assert_eq!(&bytes[8..12], &6u32.to_le_bytes());
        let restored = Journal::decode(&bytes).unwrap();
        assert_eq!(restored.active().inventory, source.inventory);
        assert_eq!(
            restored
                .arrive(restored.active(), sample(126))
                .unwrap()
                .inventory,
            source.inventory
        );
        let mut old = bytes;
        old[8..12].copy_from_slice(&5u32.to_le_bytes());
        checksum(&mut old);
        assert!(Journal::decode(&old).is_err());
    }
    #[test]
    fn real_journal_v5_disk_travel_preserves_recasts_and_legacy_visits() {
        use world_core::{
            jobs::{Career, Job, SpellId},
            spellbook::Spell,
        };
        let legacy = Journal::new(&profile(), sample(126)).unwrap();
        let incoming = {
            let portable_data = &legacy;
            portable_data.arrive(portable_data.active(), sample(118))
        }
        .unwrap();
        let traveled = {
            let portable_data = &legacy;
            portable_data.travel(portable_data.active(), incoming.clone())
        }
        .unwrap();
        let mut source = traveled.active();
        source.career = Career::start_real(Job::WhiteMage).unwrap();
        source
            .career
            .learn(
                SpellId::new(Spell::Cure as u16).unwrap(),
                world_core::job_content::real_spell_rules().unwrap(),
            )
            .unwrap();
        source.health.hp = 70;
        assert!({
            let portable_data = source.data_mut();
            portable_data.real_magic.begin(
                Spell::Cure,
                None,
                portable_data.career,
                &mut portable_data.magic.mana,
            )
        }
        .unwrap());
        assert!(traveled.arrive(source.clone(), sample(126)).is_err());
        source.real_magic.interrupt();
        let journal = traveled.checkpoint(source.clone()).unwrap();
        let bytes = journal.encode().unwrap();
        assert_eq!(&bytes[8..12], &5u32.to_le_bytes());
        assert_eq!(bytes.len(), HEADER + 2 * REAL_SIZE + 8);
        let loaded = Journal::decode(&bytes).unwrap();
        assert_eq!(loaded, journal);
        assert_eq!(loaded.record(126).unwrap().career, Career::default());
        let returned = loaded.arrive(source.clone(), sample(126)).unwrap();
        assert_eq!(returned.real_magic, source.real_magic);
        assert_eq!(returned.magic.mana, source.magic.mana);
        let mut forged = returned.clone();
        forged.real_magic = Default::default();
        assert!(loaded.travel(source.clone(), forged.clone()).is_err());
        let next = loaded.travel(source.clone(), returned.clone()).unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-real-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &legacy).unwrap();
        store.commit(Some(legacy.revision), &traveled).unwrap();
        store.commit(Some(traveled.revision), &journal).unwrap();
        store.commit(Some(journal.revision), &next).unwrap();
        assert_eq!(
            Store::new(&root, &profile()).unwrap().load().unwrap(),
            Some(next)
        );
        let mut downgrade = bytes;
        downgrade[8..12].copy_from_slice(&4u32.to_le_bytes());
        checksum(&mut downgrade);
        assert!(Journal::decode(&downgrade).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn career_journal_v2_carries_progress_and_rejects_travel_replacement() {
        use world_core::jobs::{Career, Job, SpellId};
        let rules = world_core::job_content::prototype().unwrap();
        let legacy = Journal::new(&profile(), sample(126)).unwrap();
        let legacy_bytes = legacy.encode().unwrap();
        assert_eq!(
            Journal::decode(&legacy_bytes).unwrap().encode().unwrap(),
            legacy_bytes
        );
        let mut source = legacy.active();
        source.career = resource_career(Job::WhiteMage, rules);
        source.career.award(250, rules).unwrap();
        source
            .career
            .learn(
                SpellId::new(world_core::job_content::STARTER_HEALING).unwrap(),
                rules,
            )
            .unwrap();
        let journal = legacy.checkpoint(source.clone()).unwrap();
        let incoming = journal.arrive(source.clone(), sample(118)).unwrap();
        assert_eq!(incoming.career, source.career);
        let traveled = journal.travel(source.clone(), incoming.clone()).unwrap();
        let bytes = traveled.encode().unwrap();
        assert_eq!(&bytes[8..12], &2u32.to_le_bytes());
        assert_eq!(bytes.len(), HEADER + 2 * CAREER_SIZE + 8);
        let loaded = Journal::decode(&bytes).unwrap();
        assert_eq!(loaded, traveled);
        let returned = loaded.arrive(loaded.active(), sample(126)).unwrap();
        assert_eq!(returned.career, source.career);
        let mut changed = incoming.clone();
        changed.career.award(1, rules).unwrap();
        assert!(journal.travel(source.clone(), changed.clone()).is_err());
        changed.career = Career::default();
        assert!(journal.travel(source.clone(), changed.clone()).is_err());
        assert_eq!(journal.active(), source.clone());
        let mut bad = bytes;
        bad[8..12].copy_from_slice(&1u32.to_le_bytes());
        checksum(&mut bad);
        assert!(Journal::decode(&bad).is_err());
    }

    #[test]
    fn mixed_legacy_career_worlds_upgrade_to_v2_without_discarding_local_visits() {
        use world_core::jobs::Job;
        let rules = world_core::job_content::prototype().unwrap();
        let first = sample(126);
        let mut second = sample(118);
        second.position = [7., 0., 9.];
        let old = Journal::new(&profile(), first.clone())
            .unwrap()
            .travel(first.clone(), second.clone())
            .unwrap();
        let mut active = old.active();
        active.career = resource_career(Job::Monk, rules);
        {
            let portable_data = active.data_mut();
            portable_data
                .magic
                .clamp_to_cap(world_core::resources::caps(portable_data.career).mp)
        };
        active.career.award(100, rules).unwrap();
        let upgraded = old.checkpoint(active.clone()).unwrap();
        let loaded = Journal::decode(&upgraded.encode().unwrap()).unwrap();
        assert_eq!(loaded.record(126).unwrap(), &first);
        assert_eq!(loaded.record(118).unwrap(), &active);
        let arrival = loaded.arrive(active.clone(), sample(126)).unwrap();
        assert_eq!(arrival.position, first.position);
        assert_eq!(arrival.career, active.career);
    }

    #[test]
    fn travel_preserves_character_and_records_both_worlds_atomically() {
        let mut source = sample(126);
        source.position = [4., 0., 7.];
        source.walked = 23.;
        source.yaw = 1.2;
        source.distance = 8.;
        source.journey = world_core::journey::Journey::Complete;
        source.inventory = world_core::inventory::Bag::legacy(source.journey);
        assert!(source.inventory.exchange());
        assert!(source.inventory.toggle_weapon());
        source.progression.wins = 4;
        source.health.hp = 86;
        source.magic.mana = 30;
        source.brace.cooldown = 60;
        source.role = world_core::roles::Role::Guard;
        let journal = Journal::new(&profile(), source.clone()).unwrap();
        let mut target = source.clone();
        target.zone = 125;
        target.position = [2., 0., 3.];
        target.walked = 1.;
        let next = journal.travel(source.clone(), target.clone()).unwrap();
        assert_eq!(next.active(), target.clone());
        assert_eq!(*next.record(126).unwrap(), source.clone());
        assert_eq!(journal.world_count(), 1);
        assert_eq!(Journal::decode(&next.encode().unwrap()).unwrap(), next);
        let mut changed = target.clone();
        changed.inventory = world_core::inventory::Bag::default();
        assert!(journal.travel(source.clone(), changed.clone()).is_err());
        changed = target.clone();
        changed.progression.wins += 1;
        assert!(journal.travel(source.clone(), changed.clone()).is_err());
        let mut fighting = sample(126);
        fighting.practice = Some(world_core::practice::Round::default());
        assert!(Journal::new(&profile(), fighting.clone())
            .unwrap()
            .travel(fighting.clone(), sample(125))
            .is_err());
        assert!(next.checkpoint(source.clone()).is_err());
        assert_eq!(next.checkpoint(target.clone()).unwrap().revision(), 3);
        let mut progressed = target.clone();
        progressed.progression.wins += 1;
        progressed
            .inventory
            .remove(world_core::inventory::Item::TrainingSalve, 1);
        let arrived = next.arrive(progressed.clone(), sample(126)).unwrap();
        assert_eq!(arrived.position, source.position);
        assert_eq!(arrived.inventory, progressed.inventory);
        assert_eq!(arrived.progression, progressed.progression);
        assert_eq!(arrived.journey, source.journey);
        assert_eq!(arrived.practice, None);
        let returned = next.travel(progressed.clone(), arrived.clone()).unwrap();
        assert_eq!(
            returned.record(125).unwrap().inventory,
            progressed.inventory
        );
        assert_eq!(returned.active(), arrived.clone());
    }
    #[test]
    fn bounded_codec_rejects_corruption_duplicates_order_and_missing_active() {
        let journal = Journal::new(&profile(), sample(2))
            .unwrap()
            .travel(sample(2), sample(1))
            .unwrap();
        let bytes = journal.encode().unwrap();
        for end in 0..bytes.len() {
            assert!(Journal::decode(&bytes[..end]).is_err());
        }
        let mut bad = bytes.clone();
        bad[HEADER + 20] ^= 1;
        assert!(Journal::decode(&bad).is_err());
        bad = bytes.clone();
        bad[40] = 1;
        checksum(&mut bad);
        assert!(Journal::decode(&bad).is_err());
        bad = bytes.clone();
        bad[32..40].copy_from_slice(&3u64.to_le_bytes());
        checksum(&mut bad);
        assert!(Journal::decode(&bad).is_err());
        bad = bytes.clone();
        let first = bad[HEADER..HEADER + SIZE].to_vec();
        bad[HEADER + SIZE..HEADER + 2 * SIZE].copy_from_slice(&first);
        checksum(&mut bad);
        assert!(Journal::decode(&bad).is_err());
        bad = bytes.clone();
        let first = bad[HEADER..HEADER + SIZE].to_vec();
        let second = bad[HEADER + SIZE..HEADER + 2 * SIZE].to_vec();
        bad[HEADER..HEADER + SIZE].copy_from_slice(&second);
        bad[HEADER + SIZE..HEADER + 2 * SIZE].copy_from_slice(&first);
        checksum(&mut bad);
        assert!(Journal::decode(&bad).is_err());
        let mut full = Journal::new(&profile(), sample(1)).unwrap();
        for zone in 2..=MAX_WORLDS as u64 {
            full = {
                let portable_data = &mut full;
                portable_data.travel(portable_data.active(), sample(zone))
            }
            .unwrap();
        }
        assert_eq!(full.world_count(), MAX_WORLDS);
        assert!({
            let portable_data = &mut full;
            portable_data.travel(portable_data.active(), sample(MAX_WORLDS as u64 + 1))
        }
        .is_err());
        assert_eq!(
            Journal::decode(&full.encode().unwrap()).unwrap(),
            full.clone()
        );
    }
    #[test]
    fn child_lock_probe() {
        let Some(path) = std::env::var_os("FFXI_JOURNAL_TEST_LOCK") else {
            return;
        };
        let path = PathBuf::from(path);
        let _lock = lock(&path).unwrap();
        fs::write(path.with_extension("ready"), b"locked").unwrap();
        let mut byte = [0];
        let _ = std::io::stdin().read_exact(&mut byte);
    }
    #[test]
    fn process_lock_blocks_another_writer_and_recovers_after_child_is_killed() {
        use std::{
            process::{Command, Stdio},
            time::{Duration, Instant},
        };
        struct Child(std::process::Child);
        impl Drop for Child {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
        let root = std::env::temp_dir().join(format!(
            "ffxi-journal-process-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        let lock_path = store.path.with_extension("journeys.lock");
        let ready = lock_path.with_extension("ready");
        let mut child = Child(
            Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "journal::tests::child_lock_probe", "--nocapture"])
                .env("FFXI_JOURNAL_TEST_LOCK", &lock_path)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .spawn()
                .unwrap(),
        );
        // re881: a harness bound only (a loaded machine may take seconds to
        // start the child test binary); an early exit still fails at once.
        let until = Instant::now() + Duration::from_secs(60);
        while !ready.exists() {
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "lock child exited before ready"
            );
            assert!(Instant::now() < until, "lock child did not become ready");
            std::thread::sleep(Duration::from_millis(10));
        }
        let journal = Journal::new(&profile(), sample(126)).unwrap();
        assert!(store.commit(None, &journal).unwrap_err().contains("busy"));
        assert_eq!(store.load().unwrap(), None);
        child.0.kill().unwrap();
        child.0.wait().unwrap();
        // Windows releases a dead process's locks soon after it exits, not
        // necessarily by the time it is reaped.
        #[cfg(windows)]
        {
            let until = Instant::now() + Duration::from_secs(10);
            while store.commit(None, &journal).is_err() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(50));
            }
            assert_eq!(store.load().unwrap(), Some(journal.clone()));
        }
        #[cfg(not(windows))]
        store.commit(None, &journal).unwrap();
        assert_eq!(store.load().unwrap(), Some(journal.clone()));
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn landscape_correction_keeps_character_progress_and_exact_backup_and_rejects_conflicts() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_combat::Population,
            area_motion::Motion,
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
        };
        let old_scene = 0xa091a9722cc49366;
        let new_scene = 0x0665d6aeb5ff364f;
        let world = world_core::collision::CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]);
        let binding = Binding {
            scene: old_scene,
            area_ordinal: 102,
            entity_slot: 6822,
            entity_source: 91,
            area_source: 92,
        };
        let actor = Actor {
            id: 0x0106600d,
            source_row: 13,
            name: "Akbaba".into(),
            home: glam::Vec3::new(5., 0., 0.),
            radius: 0.3,
            height: 1.2,
            role: Role::Hostile,
        };
        let before =
            Definition::new_with_spawn(binding, vec![actor.clone()], glam::Vec3::ZERO).unwrap();
        let mut actor2 = actor;
        actor2.home.x = 9.;
        let after = Definition::new_with_spawn(
            Binding {
                scene: new_scene,
                ..binding
            },
            vec![actor2],
            glam::Vec3::new(-5., 0., 0.),
        )
        .unwrap();
        let change = crate::landscape_migration::Change {
            before: &before,
            after: &after,
            collision: &world,
            objective: None,
            loot: None,
            shop: None,
        };
        let mut saved = sample(old_scene);
        saved.area_identity = before.identity();
        saved.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        {
            let portable_data = saved.data_mut();
            portable_data.career.award(
                175,
                world_core::job_content::rules_for(portable_data.career).unwrap(),
            )
        }
        .unwrap();
        saved.magic.mana = world_core::resources::caps(saved.career).mp;
        saved.area_combat = Population::new(&before);
        let mut timers = saved.area_combat.encode();
        timers[20..22].copy_from_slice(&500u16.to_le_bytes());
        saved.area_combat = Population::decode(&timers).unwrap();
        saved.area_motion = Motion::from_population(&before, &saved.area_combat, None);
        saved.loot = {
            let portable_data = saved.data_mut();
            portable_data
                .loot
                .prepare_rabbit(portable_data.progression.wins)
        }
        .unwrap();
        saved.wallet = saved.wallet.prepare();
        saved.quests.accept(1).unwrap();
        saved.quests.accept(2).unwrap();
        saved.inventory.add(Item::RabbitHide, 3);
        {
            let portable_data = saved.data_mut();
            portable_data
                .quests
                .hand_in(2, &mut portable_data.inventory, &mut portable_data.wallet)
        }
        .unwrap();
        let original = Journal::new(&profile(), saved.clone()).unwrap();
        let mut busy = original.clone();
        busy.records[0].health.resting = Some(0);
        assert!(busy.migrate_landscape(&change).is_err());
        let mut conflict = original.clone();
        conflict.upsert(sample(new_scene)).unwrap();
        assert!(conflict.migrate_landscape(&change).is_err());
        let root =
            std::env::temp_dir().join(format!("ffxi-landscape-migration-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &original).unwrap();
        let bytes = fs::read(store.path()).unwrap();
        assert!(store.migrate_landscape(0, &change).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        assert!(store.migrate_landscape(1, &change).unwrap());
        let current = store.load().unwrap().unwrap();
        assert_eq!(current.active().zone, new_scene);
        assert_eq!(current.active().position, [-5., 0., 0.]);
        assert!(character(&current.active()) == character(&saved));
        assert_eq!(
            current.active().area_combat.remaining(0x0106600d),
            Some(500)
        );
        assert_eq!(current.world_count(), original.world_count());
        assert!(!store.migrate_landscape(2, &change).unwrap());
        let backup = fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.extension().is_some_and(|e| e == "bak"))
            .unwrap();
        assert_eq!(fs::read(backup).unwrap(), bytes);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn empty_transit_adopts_first_camp_with_exact_backup_and_no_past_rewards() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_combat::Population,
            area_loot::{Drop, Material},
            area_motion::Motion,
            area_shop::Offer,
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
        };
        let world = world_core::collision::CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]);
        let old = Definition::new_with_spawn(
            Binding {
                scene: 71,
                area_ordinal: 126,
                entity_slot: 6846,
                entity_source: 91,
                area_source: 92,
            },
            vec![],
            glam::Vec3::ZERO,
        )
        .unwrap();
        let actor = |id, role, x| Actor {
            id,
            source_row: id & 4095,
            name: format!("Fixture{id}"),
            home: glam::Vec3::new(x, 0., 0.),
            radius: 0.3,
            height: 1.5,
            role,
        };
        let new = Definition::new_with_spawn(
            old.binding(),
            vec![
                actor(0x0107e013, Role::Hostile, 8.),
                actor(0x0107e1d4, Role::Interactable, -8.),
            ],
            old.spawn().unwrap(),
        )
        .unwrap();
        let loot = world_core::area_loot::Definition::new(
            &new,
            vec![Drop {
                actor: 0x0107e013,
                material: Material::RockSalt,
                count: 1,
            }],
        )
        .unwrap();
        let shop = world_core::area_shop::Definition::new(
            &new,
            0x0107e1d4,
            vec![Offer {
                item: Item::RockSalt,
                buy: 0,
                sell: 4,
            }],
        )
        .unwrap();
        let objective =
            world_core::area_objective::Definition::new(&new, 0x0107e1d4, vec![0x0107e013], 3, 500)
                .unwrap();
        let change = crate::population_migration::Change {
            before: &old,
            after: &new,
            collision: &world,
            objective: None,
            loot: None,
            shop: None,
            expansion: Some(crate::population_migration::Expansion::Loot {
                loot: &loot,
                shop: Some(&shop),
            }),
        };
        change.validate().unwrap();
        let mut saved = sample(71);
        saved.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        let old_rules = world_core::campaign::level_twenty_rules().unwrap();
        let current_rules = world_core::job_content::rules_for(saved.career).unwrap();
        let mut career = saved.career.encode(current_rules).unwrap();
        career[8..16].copy_from_slice(&old_rules.identity().to_le_bytes());
        saved.career = Career::decode(&career, old_rules).unwrap();
        saved.career.award(48350, old_rules).unwrap();
        saved.magic.mana = 0;
        saved.area_identity = old.identity();
        saved.area_combat = Population::new(&old);
        saved.area_motion = Motion::from_population(&old, &saved.area_combat, None);
        let root = std::env::temp_dir().join(format!(
            "ffxi-empty-camp-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        let original = Journal::new(&profile(), saved.clone()).unwrap();
        store.commit(None, &original).unwrap();
        let bytes = fs::read(store.path()).unwrap();
        assert!(store.migrate_population(1, &change).unwrap());
        let upgraded = store.load().unwrap().unwrap();
        let active = upgraded.active();
        assert_eq!(active.career, saved.career);
        assert_eq!(active.inventory, saved.inventory);
        assert_eq!(active.progression, saved.progression);
        assert_eq!(active.position, saved.position);
        assert_eq!(active.area_combat.remaining(0x0107e013), Some(0));
        assert!(!active.area_loot.enabled());
        assert!(!active.area_shop.enabled());
        assert!(!store.migrate_population(2, &change).unwrap());
        let backup = fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.extension().is_some_and(|e| e == "bak"))
            .unwrap();
        assert_eq!(fs::read(backup).unwrap(), bytes);
        // Entering the new service activates bindings, not retrospective kill credit.
        let mut active = active.clone();
        active.area_loot = world_core::area_loot::Binding::new(&loot);
        active.area_shop = world_core::area_shop::Binding::new(&shop);
        active.area_objective = world_core::area_objective::Progress::new(&objective);
        active.loot = active.loot.prepare_midgame(0).unwrap();
        active.wallet = active.wallet.prepare();
        let checkpoint = upgraded.checkpoint(active.clone()).unwrap();
        store.commit(Some(2), &checkpoint).unwrap();
        assert!(!store.migrate_population(3, &change).unwrap());
        assert!(store.migrate_progression(3).unwrap());
        let migrated = store.load().unwrap().unwrap().active();
        let rules = world_core::job_content::rules_for(migrated.career).unwrap();
        assert_eq!(rules.level_cap(), 50);
        assert_eq!(
            migrated
                .career
                .progress(Job::Warrior, rules)
                .unwrap()
                .total_xp,
            48350
        );
        assert_eq!(migrated.health, saved.health);
        assert_eq!(migrated.position, saved.position);
        assert!(!store.migrate_population(4, &change).unwrap());
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.active().inventory.count(Item::RockSalt), 0);
        assert_eq!(
            u32::from_le_bytes(fs::read(store.path()).unwrap()[8..12].try_into().unwrap()),
            37
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn additive_npc_migration_preserves_rewards_timers_and_all_character_state_with_backup() {
        additive_population_migration(false);
    }
    #[test]
    fn additive_encounters_preserve_rewards_poses_cooldowns_and_storage_with_backup() {
        additive_population_migration(true);
    }
    fn additive_population_migration(expanding: bool) {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_combat::Population,
            area_loot::{Drop, Material},
            area_motion::Motion,
            area_shop::Offer,
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
        };
        let world = world_core::collision::CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]);
        let actor = |id, role, x| Actor {
            id,
            source_row: id & 4095,
            name: format!("Fixture{id}"),
            home: glam::Vec3::new(x, 0., 0.),
            radius: 0.3,
            height: 1.5,
            role,
        };
        let old = Definition::new_with_spawn(
            Binding {
                scene: 71,
                area_ordinal: 101,
                entity_slot: 6820,
                entity_source: 91,
                area_source: 92,
            },
            vec![
                actor(0x0106503f, Role::Hostile, 8.),
                actor(0x01065272, Role::Interactable, -8.),
            ],
            glam::Vec3::ZERO,
        )
        .unwrap();
        let mut actors = old.actors().to_vec();
        actors.push(actor(
            if expanding { 0x010650bd } else { 0x01065273 },
            if expanding {
                Role::Hostile
            } else {
                Role::Interactable
            },
            12.,
        ));
        let new =
            Definition::new_with_spawn(old.binding(), actors.clone(), glam::Vec3::ZERO).unwrap();
        let objective =
            world_core::area_objective::Definition::new(&old, 0x01065272, vec![0x0106503f], 1, 75)
                .unwrap();
        let loot = world_core::area_loot::Definition::new(
            &old,
            vec![Drop {
                actor: 0x0106503f,
                material: Material::RabbitHide,
                count: 1,
            }],
        )
        .unwrap();
        let shop = world_core::area_shop::Definition::new(
            &old,
            0x01065272,
            vec![Offer {
                item: Item::RabbitHide,
                buy: 0,
                sell: 20,
            }],
        )
        .unwrap();
        let expanded_loot = world_core::area_loot::Definition::new(&new, {
            let mut rows = loot.offers().to_vec();
            if expanding {
                rows.push(Drop {
                    actor: 0x010650bd,
                    material: Material::BombAsh,
                    count: 1,
                });
            }
            rows
        })
        .unwrap();
        let expanded_shop = world_core::area_shop::Definition::new(&new, shop.actor(), {
            let mut rows = shop.offers().to_vec();
            if expanding {
                rows.push(Offer {
                    item: Item::BombAsh,
                    buy: 0,
                    sell: 15,
                });
            }
            rows
        })
        .unwrap();
        let change = crate::population_migration::Change {
            expansion: expanding.then_some(crate::population_migration::Expansion::Loot {
                loot: &expanded_loot,
                shop: Some(&expanded_shop),
            }),
            before: &old,
            after: &new,
            collision: &world,
            objective: Some(&objective),
            loot: Some(&loot),
            shop: Some(&shop),
        };
        let mut record = sample(71);
        record.area_identity = old.identity();
        record.career =
            Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        {
            let portable_data = record.data_mut();
            portable_data.career.award(
                175,
                world_core::job_content::rules_for(portable_data.career).unwrap(),
            )
        }
        .unwrap();
        record.magic.mana = world_core::resources::caps(record.career).mp;
        record.progression.wins = 1;
        record.area_combat = Population::new(&old);
        let mut population = record.area_combat.encode();
        population[20..22].copy_from_slice(&500u16.to_le_bytes());
        record.area_combat = Population::decode(&population).unwrap();
        record.area_motion = Motion::from_population(&old, &record.area_combat, None);
        let mut progress = world_core::area_objective::Progress::new(&objective).encode();
        progress[4] = world_core::area_objective::Phase::Claimed as u8;
        progress[6..8].copy_from_slice(&1u16.to_le_bytes());
        progress[10] = Job::Warrior as u8;
        record.area_objective = world_core::area_objective::Progress::decode(
            &progress,
            old.identity(),
            1,
            record.career,
        )
        .unwrap();
        record.area_loot = world_core::area_loot::Binding::new(&loot);
        record.area_shop = world_core::area_shop::Binding::new(&shop);
        record.loot = record.loot.prepare_rabbit(1).unwrap();
        record.wallet = record.wallet.prepare();
        assert!(record.inventory.add(Item::RabbitHide, 2));
        assert!({
            let portable_data = record.data_mut();
            portable_data.storage.transfer(
                &mut portable_data.inventory,
                Item::RabbitHide,
                1,
                2,
                true,
            )
        });
        // Population additions must preserve accepted and completed city quests too.
        record.quests.accept(1).unwrap();
        record.quests.accept(2).unwrap();
        record.inventory.add(Item::RabbitHide, 3);
        assert_eq!(
            {
                let portable_data = record.data_mut();
                portable_data.quests.hand_in(
                    2,
                    &mut portable_data.inventory,
                    &mut portable_data.wallet,
                )
            }
            .unwrap(),
            Some(120)
        );
        record.validate().unwrap();
        if expanding {
            assert!(crate::population_migration::Change {
                expansion: None,
                ..change
            }
            .validate()
            .is_err());
            let mut occupied = record.clone();
            occupied.position = [12., 0., 0.];
            // A monster added where the player stands is no obstacle.
            assert!(change.apply(occupied.clone()).is_ok());
            let mut changed_drops = expanded_loot.offers().to_vec();
            changed_drops[0].count += 1;
            let changed_loot = world_core::area_loot::Definition::new(&new, changed_drops).unwrap();
            assert!(crate::population_migration::Change {
                expansion: Some(crate::population_migration::Expansion::Loot {
                    loot: &changed_loot,
                    shop: Some(&expanded_shop)
                }),
                ..change
            }
            .validate()
            .is_err());
            let mut changed_offers = expanded_shop.offers().to_vec();
            changed_offers
                .iter_mut()
                .find(|o| o.item == Item::RabbitHide)
                .unwrap()
                .sell += 1;
            let changed_shop =
                world_core::area_shop::Definition::new(&new, shop.actor(), changed_offers).unwrap();
            assert!(crate::population_migration::Change {
                expansion: Some(crate::population_migration::Expansion::Loot {
                    loot: &expanded_loot,
                    shop: Some(&changed_shop)
                }),
                ..change
            }
            .validate()
            .is_err());
            assert!(crate::population_migration::Change {
                expansion: Some(crate::population_migration::Expansion::Loot {
                    loot: &loot.rebind(&new).unwrap(),
                    shop: Some(&expanded_shop)
                }),
                ..change
            }
            .validate()
            .is_err());
            let bomb_shop = world_core::area_shop::Definition::new(
                &new,
                0x01065272,
                vec![Offer {
                    item: Item::BombAsh,
                    buy: 0,
                    sell: 50,
                }],
            )
            .unwrap();
            let new_shop_change = crate::population_migration::Change {
                expansion: Some(crate::population_migration::Expansion::Loot {
                    loot: &expanded_loot,
                    shop: Some(&bomb_shop),
                }),
                shop: None,
                ..change
            };
            new_shop_change.validate().unwrap();
            let buy_offer = world_core::area_shop::Definition::new(
                &new,
                0x01065272,
                vec![Offer {
                    item: Item::BombAsh,
                    buy: 100,
                    sell: 50,
                }],
            )
            .unwrap();
            assert!(crate::population_migration::Change {
                expansion: Some(crate::population_migration::Expansion::Loot {
                    loot: &expanded_loot,
                    shop: Some(&buy_offer),
                }),
                ..new_shop_change
            }
            .validate()
            .is_err());
            let unrelated_offer = world_core::area_shop::Definition::new(
                &new,
                0x01065272,
                vec![Offer {
                    item: Item::RabbitHide,
                    buy: 0,
                    sell: 20,
                }],
            )
            .unwrap();
            assert!(crate::population_migration::Change {
                expansion: Some(crate::population_migration::Expansion::Loot {
                    loot: &expanded_loot,
                    shop: Some(&unrelated_offer),
                }),
                ..new_shop_change
            }
            .validate()
            .is_err());
        }
        let mut journal = Journal::new(&profile(), record.clone()).unwrap();
        let other = sample(72);
        journal.upsert(other.clone()).unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-pop-migration-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            crate::test_dir_serial()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        store.commit(None, &journal).unwrap();
        let original = fs::read(store.path()).unwrap();
        assert!(store.migrate_population(0, &change).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        let blocked = Definition::new_with_spawn(
            old.binding(),
            {
                let mut a = old.actors().to_vec();
                a.push(actor(0x01065273, Role::Interactable, 0.5));
                a
            },
            glam::Vec3::ZERO,
        )
        .unwrap();
        assert!(store
            .migrate_population(
                1,
                &crate::population_migration::Change {
                    after: &blocked,
                    ..change
                }
            )
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        let missing = crate::population_migration::Change {
            objective: None,
            ..change
        };
        assert!(store.migrate_population(1, &missing).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        actors[0].home.x += 1.;
        let moved = Definition::new_with_spawn(old.binding(), actors, glam::Vec3::ZERO).unwrap();
        assert!(store
            .migrate_population(
                1,
                &crate::population_migration::Change {
                    after: &moved,
                    ..change
                }
            )
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        if expanding {
            let backup = store.path.with_extension(format!(
                "journeys.before-migration-r1-{:016x}.bak",
                fingerprint(&original)
            ));
            fs::write(&backup, b"conflicting backup").unwrap();
            assert!(store
                .migrate_population(1, &change)
                .unwrap_err()
                .contains("backup differs"));
            assert_eq!(fs::read(store.path()).unwrap(), original);
            fs::remove_file(backup).unwrap();
        }
        assert!(store.migrate_population(1, &change).unwrap());
        let migrated = store.load().unwrap().unwrap();
        let mut expected = record.clone();
        expected.area_identity = new.identity();
        if expanding {
            expected.area_combat = {
                let portable_data = record.data_mut();
                portable_data
                    .area_combat
                    .extend(&old, &new, portable_data.practice)
            }
            .unwrap();
            expected.area_motion = {
                let portable_data = record.data_mut();
                portable_data.area_motion.extend(
                    &old,
                    &new,
                    &portable_data.area_combat,
                    portable_data.practice,
                )
            }
            .unwrap();
            assert_eq!(expected.area_combat.remaining(0x0106503f), Some(500));
            assert_eq!(expected.area_combat.remaining(0x010650bd), Some(0));
            assert_eq!(
                expected.area_motion.pose(0x0106503f),
                record.area_motion.pose(0x0106503f)
            );
            let pose = expected.area_motion.pose(0x010650bd).unwrap();
            assert_eq!(pose.position, new.actor(0x010650bd).unwrap().home);
            assert_eq!(pose.phase, world_core::area_motion::Phase::Ready);
        }
        expected.area_objective = {
            let portable_data = record.data_mut();
            portable_data.area_objective.migrate_population(
                &objective,
                &objective.rebind(&new).unwrap(),
                1,
                portable_data.career,
            )
        }
        .unwrap();
        expected.area_loot = world_core::area_loot::Binding::new(&expanded_loot);
        expected.area_shop = world_core::area_shop::Binding::new(&expanded_shop);
        assert_eq!(migrated.active(), expected.clone());
        assert_eq!(migrated.record(72), journal.record(72));
        let collision = world_core::collision::CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]);
        let authority = world_core::authority::Authority::new_area_with_objective(
            collision,
            glam::Vec2::ZERO,
            71,
            std::sync::Arc::new(new.clone()),
            std::sync::Arc::new(objective.rebind(&new).unwrap()),
        )
        .unwrap()
        .with_area_loot(std::sync::Arc::new(expanded_loot.clone()))
        .unwrap()
        .with_area_shop(std::sync::Arc::new(expanded_shop.clone()))
        .unwrap();
        let mut fresh_host = crate::Host::diagnostic(authority);
        fresh_host.apply_snapshot(migrated.active()).unwrap();
        assert_eq!(fresh_host.checkpoint().storage, record.storage);
        assert_eq!(fresh_host.checkpoint().area_combat, expected.area_combat);
        assert_eq!(fresh_host.checkpoint().area_motion, expected.area_motion);

        let backups: Vec<_> = fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.to_string_lossy().contains("before-migration"))
            .collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(fs::read(&backups[0]).unwrap(), original);
        let published = fs::read(store.path()).unwrap();
        assert!(!store.migrate_population(2, &change).unwrap());
        assert_eq!(fs::read(store.path()).unwrap(), published);
        if !expanding {
            assert!(!store
                .migrate_population(
                    2,
                    &crate::population_migration::Change {
                        objective: None,
                        loot: None,
                        shop: None,
                        ..change
                    }
                )
                .unwrap());
            assert_eq!(fs::read(store.path()).unwrap(), published);
        }
        if expanding {
            let mut offers = expanded_shop.offers().to_vec();
            offers
                .iter_mut()
                .find(|o| o.item == Item::BombAsh)
                .unwrap()
                .sell += 1;
            let other_shop =
                world_core::area_shop::Definition::new(&new, shop.actor(), offers).unwrap();
            let other = crate::population_migration::Change {
                expansion: Some(crate::population_migration::Expansion::Loot {
                    loot: &expanded_loot,
                    shop: Some(&other_shop),
                }),
                ..change
            };
            // Same population is not proof of an already-applied content revision.
            assert!(store.migrate_population(2, &other).is_err());
            assert_eq!(fs::read(store.path()).unwrap(), published);
        }
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn explicit_campaign_migration_preserves_progress_backs_up_and_defers_active_fights() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_combat::Population,
            campaign::Campaign,
            jobs::{Career, Job},
            practice::{Opponent, Round},
        };
        let root = std::env::temp_dir().join(format!(
            "ffxi-enemy-migration-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let id = 0x01064006;
        let area = Definition::new(
            Binding {
                scene: 126,
                area_ordinal: 100,
                entity_slot: 6820,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id,
                source_row: 6,
                name: "Fixture".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
        )
        .unwrap();
        let mut snapshot = sample(126);
        snapshot.area_identity = area.identity();
        snapshot.area_combat = Population::new(&area);
        snapshot.career = Career::start_campaign(Job::WhiteMage, Campaign::SanDoria).unwrap();
        let mut old_career = snapshot
            .career
            .encode(world_core::job_content::rules_for(snapshot.career).unwrap())
            .unwrap();
        old_career[168..176]
            .copy_from_slice(&world_core::weapon_timing::identity(false).to_le_bytes());
        snapshot.career = Career::decode(
            &old_career,
            world_core::job_content::rules_for(snapshot.career).unwrap(),
        )
        .unwrap();
        {
            let portable_data = snapshot.data_mut();
            portable_data.career.award(
                135,
                world_core::job_content::rules_for(portable_data.career).unwrap(),
            )
        }
        .unwrap();
        snapshot.practice = Some(Round::for_opponent(Opponent::Area(id), 100));
        let store = Store::new(&root, &profile()).unwrap();
        let journal = Journal::new(&profile(), snapshot.clone()).unwrap();
        store.commit(None, &journal).unwrap();
        let inflight = fs::read(store.path()).unwrap();
        assert!(store
            .migrate_encounters(1, std::slice::from_ref(&area))
            .unwrap_err()
            .contains("safe checkpoint"));
        assert_eq!(fs::read(store.path()).unwrap(), inflight);
        snapshot.practice = None;
        let resting = journal.checkpoint(snapshot.clone()).unwrap();
        store.commit(Some(1), &resting).unwrap();
        let original = fs::read(store.path()).unwrap();
        assert!(store.migrate_encounters(2, &[]).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        assert!(store
            .migrate_encounters(1, std::slice::from_ref(&area))
            .is_err());
        assert!(store
            .migrate_encounters(2, std::slice::from_ref(&area))
            .unwrap());
        let upgraded = store.load().unwrap().unwrap();
        let mut expected = snapshot.clone();
        expected
            .career
            .adopt_encounters(world_core::jobs::ChangeContext {
                at_job_change_location: true,
                alive: true,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(upgraded.active(), expected.clone());
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r2-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        let committed = fs::read(store.path()).unwrap();
        assert_eq!(&committed[8..12], &24u32.to_le_bytes());
        assert!(!store
            .migrate_encounters(3, std::slice::from_ref(&area))
            .unwrap());
        assert_eq!(fs::read(store.path()).unwrap(), committed);
        let before_timing = committed;
        assert!(store
            .migrate_timing(3, std::slice::from_ref(&area))
            .unwrap());
        let migrated = store.load().unwrap().unwrap();
        let mut expected_timing = expected.clone();
        expected_timing
            .career
            .adopt_campaign_timing(world_core::jobs::ChangeContext {
                at_job_change_location: true,
                alive: true,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(migrated.active(), expected_timing.clone());
        let timing_backup = store.path.with_extension(format!(
            "journeys.before-migration-r3-{:016x}.bak",
            fingerprint(&before_timing)
        ));
        assert_eq!(fs::read(timing_backup).unwrap(), before_timing);
        let migrated_bytes = fs::read(store.path()).unwrap();
        assert!(!store.migrate_timing(4, &[area]).unwrap());
        assert_eq!(fs::read(store.path()).unwrap(), migrated_bytes);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn level_sixteen_campaign_save_explicitly_adopts_current_cap_and_keeps_exact_backup() {
        use world_core::{
            campaign::{self, Campaign},
            jobs::{Career, Job},
        };
        let root = std::env::temp_dir().join(format!(
            "ffxi-level10-progression-migration-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let current = campaign::rules(Campaign::SanDoria).unwrap();
        let predecessor = campaign::level_sixteen_rules().unwrap();
        let mut snapshot = sample(126);
        let mut career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        let mut bytes = career.encode(current).unwrap();
        bytes[8..16].copy_from_slice(&predecessor.identity().to_le_bytes());
        career = Career::decode(&bytes, predecessor).unwrap();
        career.award(31_950, predecessor).unwrap();
        snapshot.career = career;
        snapshot.magic.mana = world_core::resources::caps(career).mp;
        let store = Store::new(&root, &profile()).unwrap();
        store
            .commit(None, &Journal::new(&profile(), snapshot.clone()).unwrap())
            .unwrap();
        let original = fs::read(store.path()).unwrap();
        assert!(store.migrate_progression(1).unwrap());
        let upgraded = store.load().unwrap().unwrap();
        let career = upgraded.active().career;
        let rules = world_core::job_content::rules_for(career).unwrap();
        assert_eq!(rules.level_cap(), world_core::campaign::SUPPORTED_LEVEL);
        assert_eq!(career.progress(Job::Warrior, rules).unwrap().level, 16);
        assert_eq!(
            career.progress(Job::Warrior, rules).unwrap().total_xp,
            31_950
        );
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        assert!(!store.migrate_progression(2).unwrap());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn progression_migration_keeps_old_save_loadable_and_backs_up_before_awarding_new_levels() {
        use world_core::{
            campaign::{self, Campaign},
            jobs::{Career, Job, SpellId},
            spellbook::Spell,
        };
        let root = std::env::temp_dir().join(format!(
            "ffxi-progression-migration-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let current = campaign::rules(Campaign::SanDoria).unwrap();
        let predecessor = campaign::predecessor_rules(Campaign::SanDoria).unwrap();
        let mut snapshot = sample(126);
        let mut career = Career::start_campaign(Job::WhiteMage, Campaign::SanDoria).unwrap();
        let mut bytes = career.encode(current).unwrap();
        bytes[8..16].copy_from_slice(&predecessor.identity().to_le_bytes());
        career = Career::decode(&bytes, predecessor).unwrap();
        career.award(3500, predecessor).unwrap();
        career
            .learn(SpellId::new(Spell::Cure as u16).unwrap(), predecessor)
            .unwrap();
        snapshot.career = career;
        snapshot.magic.mana = world_core::resources::caps(career).mp;
        {
            let portable_data = snapshot.data_mut();
            portable_data
                .real_magic
                .begin(Spell::Cure, None, career, &mut portable_data.magic.mana)
        }
        .unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        let journal = Journal::new(&profile(), snapshot.clone()).unwrap();
        store.commit(None, &journal).unwrap();
        let inflight = fs::read(store.path()).unwrap();
        assert!(store
            .migrate_progression(1)
            .unwrap_err()
            .contains("safe checkpoint"));
        assert_eq!(fs::read(store.path()).unwrap(), inflight);

        snapshot.real_magic.interrupt();
        let checkpoint = journal.checkpoint(snapshot.clone()).unwrap();
        store.commit(Some(1), &checkpoint).unwrap();
        let original = fs::read(store.path()).unwrap();
        assert!(store.migrate_progression(1).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        assert!(store.migrate_progression(2).unwrap());
        let upgraded = store.load().unwrap().unwrap();
        let mut career = upgraded.active().career;
        let rules = world_core::job_content::rules_for(career).unwrap();
        assert_eq!(rules.level_cap(), world_core::campaign::SUPPORTED_LEVEL);
        assert_eq!(career.progress(Job::WhiteMage, rules).unwrap().level, 5);
        assert_eq!(
            career.progress(Job::WhiteMage, rules).unwrap().total_xp,
            3500
        );
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r2-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        assert!(!store.migrate_progression(3).unwrap());
        career.award(1500, rules).unwrap();
        assert_eq!(career.progress(Job::WhiteMage, rules).unwrap().level, 6);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn content_upgrade_backs_up_exact_original_and_conflicting_backup_blocks_commit() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-migration-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        let old = Journal::new(&profile(), sample(126)).unwrap();
        store.commit(None, &old).unwrap();
        let original = fs::read(store.path()).unwrap();
        let mut updated = old.active();
        updated.career =
            world_core::jobs::Career::start_timed(world_core::jobs::Job::WhiteMage).unwrap();
        let next = old.checkpoint(updated.clone()).unwrap();
        assert!(migration_required(&old, &next, false).unwrap());
        let backup = store.path.with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        fs::write(&backup, b"conflicting recovery file").unwrap();
        assert!(store
            .commit(Some(1), &next)
            .unwrap_err()
            .contains("backup differs"));
        assert_eq!(fs::read(store.path()).unwrap(), original);
        assert_eq!(fs::read(&backup).unwrap(), b"conflicting recovery file");
        fs::remove_file(&backup).unwrap();
        store.commit(Some(1), &next).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), original);
        assert_eq!(
            Journal::decode(&fs::read(&backup).unwrap()).unwrap(),
            old.clone()
        );
        let mut ordinary = next.active();
        ordinary.walked += 1.;
        {
            let portable_data = ordinary.data_mut();
            portable_data.career.award(
                30,
                world_core::job_content::rules_for(portable_data.career).unwrap(),
            )
        }
        .unwrap();
        let latest = next.checkpoint(ordinary.clone()).unwrap();
        assert!(!migration_required(&next, &latest, false).unwrap());
        store.commit(Some(2), &latest).unwrap();
        assert_eq!(
            fs::read_dir(&root)
                .unwrap()
                .filter(|e| e
                    .as_ref()
                    .unwrap()
                    .path()
                    .extension()
                    .is_some_and(|e| e == "bak"))
                .count(),
            1
        );
        // A campaign is selected at fresh creation, never by an ordinary save.
        ordinary.career = world_core::jobs::Career::start_campaign(
            world_core::jobs::Job::WhiteMage,
            world_core::campaign::Campaign::SanDoria,
        )
        .unwrap();
        assert!(latest.checkpoint(ordinary.clone()).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn durable_commit_rejects_stale_writers_foreign_identity_and_busy_lock() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::new(&root, &profile()).unwrap();
        let journal = Journal::new(&profile(), sample(126)).unwrap();
        assert_eq!(store.load().unwrap(), None);
        store.commit(None, &journal).unwrap();
        let original = fs::read(&store.path).unwrap();
        assert!(store.commit(None, &journal).is_err());
        let next = journal.travel(sample(126), sample(125)).unwrap();
        {
            let guard = lock(&store.path.with_extension("journeys.lock")).unwrap();
            assert!(store.commit(Some(1), &next).is_err());
            assert_eq!(fs::read(&store.path).unwrap(), original);
            drop(guard);
        }
        store.commit(Some(1), &next).unwrap();
        assert_eq!(
            Store::new(&root, &profile()).unwrap().load().unwrap(),
            Some(next.clone())
        );
        let other = Journal::new(&Profile::new("Other".into()).unwrap(), sample(126)).unwrap();
        assert!(store.commit(None, &other).is_err());
        let committed = fs::read(&store.path).unwrap();
        let mut corrupted = committed.clone();
        corrupted[HEADER + 20] ^= 1;
        fs::write(&store.path, &corrupted).unwrap();
        assert!(store.load().is_err());
        assert!(store.commit(None, &journal).is_err());
        assert_eq!(fs::read(&store.path).unwrap(), corrupted);
        fs::write(&store.path, other.encode().unwrap()).unwrap();
        assert!(store.load().is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn recovery_adoption_keeps_all_worlds_backs_up_and_rejects_partial_or_changed_sources() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_shop::{self, Offer},
            inventory::Item,
        };
        let area = |ordinal: u16, actors| {
            Definition::new_with_spawn(
                Binding {
                    scene: world_core::landscapes::VERIFIED
                        .iter()
                        .find(|r| r.area == ordinal)
                        .unwrap()
                        .scene,
                    area_ordinal: ordinal,
                    entity_slot: 6720 + u32::from(ordinal),
                    entity_source: 1,
                    area_source: 2,
                },
                actors,
                glam::Vec3::ZERO,
            )
            .unwrap()
        };
        let areas = vec![
            area(
                230,
                vec![Actor {
                    id: world_core::additional_magic::SUPPLIER,
                    source_row: 1,
                    name: "Private Recovery Shop".into(),
                    role: Role::Interactable,
                    home: glam::Vec3::new(4., 0., 4.),
                    radius: 0.3,
                    height: 1.8,
                }],
            ),
            area(231, vec![]),
        ];
        let before = area_shop::Definition::new(
            &areas[0],
            world_core::additional_magic::SUPPLIER,
            vec![Offer {
                item: Item::TrainingSalve,
                buy: 5,
                sell: 0,
            }],
        )
        .unwrap();
        let mut offers = before.offers().to_vec();
        offers
            .extend(world_core::additional_magic::SPELLS.map(world_core::additional_magic::offer));
        let after = area_shop::Definition::new(&areas[0], before.actor(), offers).unwrap();
        let bind = |a: &Definition| {
            let mut s = crate::save::tests::support_sample();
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
            s.zone = a.binding().scene;
            s.area_identity = a.identity();
            s.area_combat = world_core::area_combat::Population::new(a);
            s.area_motion =
                world_core::area_motion::Motion::from_population(a, &s.area_combat, None);
            if a.binding().area_ordinal == 230 {
                s.area_shop = area_shop::Binding::new(&before);
            }
            s.wallet = s.wallet.prepare();
            s.validate().unwrap();
            s
        };
        let root =
            std::env::temp_dir().join(format!("ffxi-recovery-migration-{}", std::process::id()));
        let profile = Profile::new("RecoveryMigration".into()).unwrap();
        let store = Store::new(&root, &profile).unwrap();
        let first = Journal::new(&profile, bind(&areas[0])).unwrap();
        store.commit(None, &first).unwrap();
        let arrived = {
            let portable_data = &first;
            portable_data.arrive(portable_data.active(), bind(&areas[1]))
        }
        .unwrap();
        let old = {
            let portable_data = &first;
            portable_data.travel(portable_data.active(), arrived.clone())
        }
        .unwrap();
        store.commit(Some(1), &old).unwrap();
        let original = fs::read(store.path()).unwrap();
        assert!(store
            .adopt_additional(2, &areas[..1], &before, &after)
            .is_err());
        let mut wrong_offers = after.offers().to_vec();
        wrong_offers[0].buy += 1;
        let wrong = area_shop::Definition::new(&areas[0], before.actor(), wrong_offers).unwrap();
        assert!(store.adopt_additional(2, &areas, &before, &wrong).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        assert!(store.adopt_additional(2, &areas, &before, &after).unwrap());
        let current = store.load().unwrap().unwrap();
        assert_eq!(current.revision(), 3);
        for prior in old.visited_worlds() {
            let mut next = (current.record(prior.zone).unwrap()).clone();
            assert!(
                next.real_magic.additional_enabled()
                    && next.party_battle.additional_enabled()
                    && next.afflictions.enabled()
            );
            assert!(!next
                .real_magic
                .knows(next.career, world_core::spellbook::Spell::Paralyna));
            next.real_magic = prior.real_magic;
            next.party_battle = prior.party_battle;
            next.afflictions = prior.afflictions;
            if prior.zone == areas[0].binding().scene {
                assert_eq!(next.area_shop, area_shop::Binding::new(&after));
                next.area_shop = prior.area_shop;
            }
            assert_eq!(next.clone(), prior);
        }
        let bytes = fs::read(store.path()).unwrap();
        assert_eq!(bytes[8..12], 64u32.to_le_bytes());
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r{}-{:016x}.bak",
            old.revision(),
            fingerprint(&original)
        ));
        assert_eq!(fs::read(&backup).unwrap(), original);
        assert!(!store.adopt_additional(3, &areas, &before, &after).unwrap());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        assert!(store.adopt_additional(2, &areas, &before, &after).is_err());
        assert_eq!(fs::read(backup).unwrap(), original);
        let mut added = after.offers().to_vec();
        added.extend(
            world_core::additional_magic::DAMAGE_SPELLS.map(world_core::additional_magic::offer),
        );
        let damage = area_shop::Definition::new(&areas[0], after.actor(), added).unwrap();
        let previous = store.load().unwrap().unwrap();
        let previous_bytes = fs::read(store.path()).unwrap();
        assert!(store
            .adopt_damage_recovery(3, &areas, &after, &damage)
            .unwrap());
        let upgraded = store.load().unwrap().unwrap();
        assert_eq!(upgraded.revision(), 4);
        for prior in previous.visited_worlds() {
            let mut next = (upgraded.record(prior.zone).unwrap()).clone();
            if prior.zone == areas[0].binding().scene {
                assert_eq!(next.area_shop, area_shop::Binding::new(&damage));
                next.area_shop = prior.area_shop;
            }
            assert_eq!(
                next.clone(),
                prior,
                "new acquisition must not grant knowledge, resources or progression"
            );
        }
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r3-{:016x}.bak",
            fingerprint(&previous_bytes)
        ));
        assert_eq!(fs::read(backup).unwrap(), previous_bytes);
        assert!(!store
            .adopt_damage_recovery(4, &areas, &after, &damage)
            .unwrap());
        assert!(store
            .adopt_damage_recovery(3, &areas, &after, &damage)
            .is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn medicine_journal65_retains_stock_across_visits_and_restart_without_regrant() {
        use world_core::{inventory::Item, party::Member};
        let mut s = crate::save::tests::support_sample();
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
        {
            let portable_data = s.data_mut();
            portable_data.medicine.adopt(portable_data.career, true)
        }
        .unwrap();
        let m = Member::SanDoriaHealer;
        s.career.recruit_companion(m).unwrap();
        assert!(s.inventory.add(Item::EchoDrops, 7));
        assert!({
            let portable_data = s.data_mut();
            portable_data
                .medicine
                .transfer(&mut portable_data.inventory, m, 3, true)
        });
        s.validate().unwrap();
        let p = Profile::new("MedicineTravel".into()).unwrap();
        let first = Journal::new(&p, s.clone()).unwrap();
        let mut world = s.clone();
        world.zone += 1;
        let arrival = first.arrive(s.clone(), world.clone()).unwrap();
        assert_eq!(arrival.medicine, s.medicine);
        assert_eq!(arrival.inventory.count(Item::EchoDrops), 4);
        let next = first.travel(s.clone(), arrival).unwrap();
        let b = next.encode().unwrap();
        assert_eq!(b[8..12], 65u32.to_le_bytes());
        let loaded = Journal::decode(&b).unwrap();
        assert_eq!(loaded, next);
        let mut outgoing = loaded.active();
        assert!(outgoing.medicine.consume_companion(m));
        let returned = loaded.arrive(outgoing.clone(), s.clone()).unwrap();
        assert_eq!(returned.medicine.stock(m), 2);
        assert_eq!(returned.inventory.count(Item::EchoDrops), 4);
    }
}

#[cfg(test)]
mod kazham_migration_tests {
    use super::*;
    #[test]
    fn kazham_journal66_adoption_backs_up_all_visits_once_and_never_grants_pass_or_keys() {
        let (areas, walking) = crate::kazham::tests::pack();
        let graph = walking.clone().with_kazham_services(&areas).unwrap();
        let bind = |area: &world_core::area::Definition| {
            let mut s = crate::save::tests::support_sample();
            s.zone = area.binding().scene;
            s.area_identity = area.identity();
            s.area_combat = world_core::area_combat::Population::new(area);
            s.area_motion =
                world_core::area_motion::Motion::from_population(area, &s.area_combat, None);
            s.wallet = s.wallet.prepare();
            s.validate().unwrap();
            s
        };
        let first = bind(areas.last().unwrap());
        let profile = Profile::new("KazhamMigration".into()).unwrap();
        let initial = Journal::new(&profile, first.clone()).unwrap();
        let incoming = initial.arrive(first.clone(), bind(&areas[2])).unwrap();
        let old = initial
            .travel(first.clone(), incoming.clone())
            .unwrap()
            .first_commit();
        let root = std::env::temp_dir().join(format!(
            "ffxi-kazham-migration-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::new(&root, &profile).unwrap();
        store.commit(None, &old).unwrap();
        let original = fs::read(store.path()).unwrap();
        let prior = store.load().unwrap().unwrap();
        let revision = prior.revision();
        assert!(store.adopt_kazham(revision, &areas, &walking).is_err());
        assert!(store.adopt_kazham(revision, &areas[..5], &graph).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        assert!(store.adopt_kazham(revision, &areas, &graph).unwrap());
        let next = store.load().unwrap().unwrap();
        assert_eq!(next.revision(), revision + 1);
        assert_eq!(next.world_count(), prior.world_count());
        for r in &next.records {
            assert!(r.kazham.enabled());
            assert!(!r.kazham.accepted());
            assert!(!r.kazham.has_pass());
            assert_eq!(r.kazham.pending_count(), 0);
            assert!(!r.kazham.busy());
            let mut restored = (r).clone();
            restored.kazham = Default::default();
            assert_eq!(Some(&restored), prior.record(r.zone));
        }
        let bytes = fs::read(store.path()).unwrap();
        assert_eq!(bytes[8..12], 66u32.to_le_bytes());
        assert_eq!(Journal::decode(&bytes).unwrap(), next);
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r{revision}-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        assert!(!store.adopt_kazham(next.revision(), &areas, &graph).unwrap());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        assert!(store.adopt_kazham(revision, &areas, &graph).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        let mut downgrade = next.active();
        downgrade.kazham = Default::default();
        assert!(next.checkpoint(downgrade.clone()).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod kazham_combined_tests {
    use super::*;
    #[test]
    fn kazham_three_population_upgrade_is_atomic_on_late_rejection_and_repeats_without_grants() {
        use crate::population_migration::{Change, Expansion};
        use world_core::{area::Definition, collision::CollisionWorld};
        let (areas, walking) = crate::kazham::tests::pack();
        let graph = walking.clone().with_kazham_services(&areas).unwrap();
        let after = areas
            .iter()
            .filter(|a| [143, 145, 246].contains(&a.binding().area_ordinal))
            .cloned()
            .collect::<Vec<_>>();
        let before = after
            .iter()
            .map(|a| Definition::new_with_spawn(a.binding(), vec![], a.spawn().unwrap()).unwrap())
            .collect::<Vec<_>>();
        let collision = CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]);
        let changes = before
            .iter()
            .zip(&after)
            .map(|(b, a)| Change {
                before: b,
                after: a,
                collision: &collision,
                expansion: if a.binding().area_ordinal == 246 {
                    None
                } else {
                    Some(Expansion::KazhamKeyCamp)
                },
                objective: None,
                loot: None,
                shop: None,
            })
            .collect::<Vec<_>>();
        let bind = |a: &Definition| {
            let mut s = crate::save::tests::support_sample();
            s.career
                .adopt_encounters(world_core::jobs::ChangeContext {
                    at_job_change_location: true,
                    alive: true,
                    ..Default::default()
                })
                .unwrap();
            s.zone = a.binding().scene;
            s.area_identity = a.identity();
            s.area_combat = world_core::area_combat::Population::new(a);
            s.area_motion =
                world_core::area_motion::Motion::from_population(a, &s.area_combat, None);
            s.position = [0.; 3];
            s.motion = Default::default();
            s.health.hp = 17;
            s.validate().unwrap();
            s
        };
        let profile = Profile::new("KazhamCombined".into()).unwrap();
        let mut old = Journal::new(&profile, bind(&before[0])).unwrap();
        for a in &before[1..] {
            let source = old.active();
            let target = old.arrive(source.clone(), bind(a)).unwrap();
            old = old.travel(source.clone(), target.clone()).unwrap();
        }
        let old = old.first_commit();
        let root = std::env::temp_dir().join(format!(
            "ffxi-kazham-combined-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let store = Store::new(&root, &profile).unwrap();
        store.commit(None, &old).unwrap();
        let original = fs::read(store.path()).unwrap();
        // All three populations can transform in memory before missing service
        // binding is detected. The disk still receives no partial publication.
        assert!(store.upgrade_kazham(1, &changes, &areas, &walking).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        assert!(store
            .upgrade_kazham(1, &changes[..2], &areas, &graph)
            .is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        assert_eq!(
            fs::read_dir(&root)
                .unwrap()
                .filter(|p| p
                    .as_ref()
                    .unwrap()
                    .path()
                    .extension()
                    .is_some_and(|e| e == "bak"))
                .count(),
            0
        );
        assert!(store.upgrade_kazham(1, &changes, &areas, &graph).unwrap());
        let next = store.load().unwrap().unwrap();
        assert_eq!(next.revision(), 2);
        assert_eq!(next.world_count(), 3);
        for current in next.visited_worlds() {
            let prior = old.record(current.zone).unwrap();
            assert!(current.kazham.enabled());
            assert!(!current.kazham.has_pass());
            assert!(!current.kazham.accepted());
            let mut restored = current;
            restored.area_identity = prior.area_identity;
            restored.area_combat = prior.area_combat;
            restored.area_motion = prior.area_motion;
            restored.steal_claims = prior.steal_claims;
            restored.kazham = prior.kazham;
            assert_eq!(&restored, prior);
        }
        let backup = store.path().with_extension(format!(
            "journeys.before-migration-r1-{:016x}.bak",
            fingerprint(&original)
        ));
        assert_eq!(fs::read(backup).unwrap(), original);
        let migrated = fs::read(store.path()).unwrap();
        assert!(!store.upgrade_kazham(2, &changes, &areas, &graph).unwrap());
        assert_eq!(fs::read(store.path()).unwrap(), migrated);
        assert!(store.upgrade_kazham(1, &changes, &areas, &graph).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), migrated);
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
#[path = "expansion_job_save_tests.rs"]
mod expansion_job_save_tests;
#[cfg(test)]
#[path = "field_spawn_combat_migration_tests.rs"]
mod field_spawn_combat_migration_tests;
#[cfg(test)]
#[path = "field_spawn_migration_tests.rs"]
mod field_spawn_migration_tests;
#[cfg(test)]
#[path = "job_points_save_tests.rs"]
mod job_points_save_tests;
#[cfg(test)]
#[path = "mog_house_save_tests.rs"]
mod mog_house_save_tests;
#[cfg(test)]
#[path = "regional_migration_tests.rs"]
mod regional_migration_tests;
#[cfg(test)]
#[path = "retail_merit_save_tests.rs"]
mod retail_merit_save_tests;
#[cfg(test)]
#[path = "source_rebase_tests.rs"]
mod source_rebase_tests;
#[cfg(test)]
#[path = "wide_area_save_tests.rs"]
mod wide_area_save_tests;
#[cfg(test)]
#[path = "wings_save_tests.rs"]
mod wings_save_tests;

#[cfg(test)]
mod mixed_native_tests;

#[cfg(test)]
#[path = "abyssea_save_tests.rs"]
mod abyssea_save_tests;
#[cfg(test)]
#[path = "crystal_war_save_tests.rs"]
mod crystal_war_save_tests;
#[cfg(test)]
#[path = "expansion_spells_save_tests.rs"]
mod expansion_spells_save_tests;
#[cfg(test)]
mod windurst_charge_tests;
