//! Live Bard requests and the first actual beneficial consumers. The job gate
//! remains closed until every family, earned chain and presentation is verified.
use super::*;
use crate::{
    bard_catalog::{self as catalog, Family, InstrumentKind, SongId, TargetKind},
    bard_effects::{BuffTarget, Pulse},
    bard_knowledge::{self as knowledge, Merit, Skill},
    bard_music::{self as music, Ability, Aim, Capture, Source},
    jobs::Job,
    loadout::Slot,
    party::Member,
    pets::{Recipient, Target},
};

/// A bounded intent. The server derives world/life keys and captured statistics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BardTarget {
    Party,
    Friendly(Recipient),
    Hostile(Target),
}
impl BardTarget {
    pub(super) fn encode(self, b: &mut [u8]) -> Result<(), String> {
        if b.len() != 10 {
            return Err("Wrong Bard target payload extent".into());
        }
        match self {
            Self::Party => b[0] = 1,
            Self::Friendly(Recipient::Player) => b[0] = 2,
            Self::Friendly(Recipient::Companion(m)) => {
                b[0] = 3;
                b[1] = m as u8;
            }
            Self::Hostile(Target::Enemy(id)) if id != 0 => {
                b[0] = 4;
                b[2..6].copy_from_slice(&id.to_le_bytes());
            }
            Self::Hostile(Target::Friendly(Recipient::HostilePet { owner, generation }))
                if owner != 0 && generation != 0 =>
            {
                b[0] = 5;
                b[2..6].copy_from_slice(&owner.to_le_bytes());
                b[6..10].copy_from_slice(&generation.to_le_bytes());
            }
            _ => return Err("Invalid Bard intent target".into()),
        }
        Ok(())
    }
    pub(super) fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != 10 {
            return Err("Wrong Bard target payload extent".into());
        }
        let id = u32::from_le_bytes(b[2..6].try_into().unwrap());
        let generation = u32::from_le_bytes(b[6..10].try_into().unwrap());
        let v = match b[0] {
            1 => Self::Party,
            2 => Self::Friendly(Recipient::Player),
            3 => Self::Friendly(Recipient::Companion(Member::decode(b[1])?)),
            4 => Self::Hostile(Target::Enemy(id)),
            5 => Self::Hostile(Target::Friendly(Recipient::HostilePet {
                owner: id,
                generation,
            })),
            _ => return Err("Unknown Bard target tag".into()),
        };
        let mut canonical = [0; 10];
        v.encode(&mut canonical)?;
        if canonical != b {
            return Err("Noncanonical Bard target payload".into());
        }
        Ok(v)
    }
}

pub(super) fn live_family(f: Family) -> bool {
    matches!(
        f,
        Family::Paeon
            | Family::Ballad
            | Family::Minne
            | Family::Minuet
            | Family::Madrigal
            | Family::Prelude
            | Family::Mambo
            | Family::Etude
            | Family::March
    )
}
fn hostile_family(song: SongId, hostile: bool, enfeebling: bool, sleep: bool) -> bool {
    let family = catalog::definition(song).family;
    hostile
        && (family == Family::Requiem
            || enfeebling && matches!(family, Family::Threnody | Family::Finale | Family::Elegy)
            || sleep && crate::bard_sleep::lullaby(song.native()))
}
fn consumer_blocker(
    family: Family,
    shared_physical: bool,
    tempo_ready: bool,
) -> Option<&'static str> {
    if !live_family(family) {
        Some("This song family awaits its actual live consumer")
    } else if family == Family::March && !tempo_ready {
        Some("Complete master tempo training first")
    } else if !matches!(family, Family::Paeon | Family::Ballad) && !shared_physical {
        Some("Starts by itself once you are out of combat")
    } else {
        None
    }
}
fn scene(s: &State) -> (u64, u64) {
    s.area
        .as_ref()
        .map_or((0, 0), |a| (a.binding().scene, a.identity()))
}
fn recipient_position(s: &State, r: Recipient) -> Option<Vec3> {
    match r {
        Recipient::Player => (s.health.hp > 0).then_some(s.player.position),
        Recipient::Companion(m) => s
            .friendly_position(Some(m))
            .filter(|_| s.party_battle.actor(m).hp > 0),
        _ => None,
    }
}
fn reachable(s: &State, r: Recipient, range: u16) -> bool {
    recipient_position(s, r).is_some_and(|p| {
        p.distance_squared(s.player.position) <= (f32::from(range) / 100.).powi(2)
            && s.collision
                .segment_hit(s.player.position + Vec3::Y, p + Vec3::Y)
                .is_none()
    })
}
fn basic_blocker(s: &State) -> Option<&'static str> {
    if !s.bard_available || !s.bard_knowledge.adopted() {
        return Some("Starts by itself once you are out of combat");
    }
    if s.bard_runtime.pending(Source::Player).is_some() {
        return Some("Already singing");
    }
    if s.afflictions.silenced(0) {
        return Some("Silenced");
    }
    if s.party_battle.traits_extra.petrified(0) || s.player_action_blocked() {
        return Some("Cannot act now");
    }
    if s.battle_group.active() && s.health.hp == 0 {
        return Some("Downed");
    }
    if s.projectile.busy()
        || s.ranger.channel().is_some()
        || s.summoner.summon().is_some()
        || s.summoner.payment().is_some()
        || s.brace.active > 0
    {
        return Some("Finish the current paid action");
    }
    if s.after_cast() {
        return Some("Recovering after spellcasting");
    }
    s.lifecycle_with_combat(false, true)
}
/// The worn gear's quicker singing: the song just begun starts as many ticks
/// on as the percent takes off, so its clocks stay those of its quote.
pub(super) fn hurry(s: &mut State) {
    let percent = s.gear(crate::gear_mods::Mod::SongCast).clamp(0, 50) as u32;
    s.bard_runtime.hurry(percent);
}
fn capture(s: &State, song: SongId) -> Result<Capture, String> {
    let level = knowledge::effective_level(s.career);
    if level == 0 {
        return Err("No effective Bard career".into());
    }
    let gear = crate::bard_equipment::master(s.bard_knowledge.adopted(), s.career, s.inventory);
    let instrument = if s.career.main() == Some(Job::Bard) {
        s.inventory
            .equipped(Slot::Range)
            .and_then(|item| {
                crate::bard_gear::INSTRUMENTS
                    .iter()
                    .find(|r| u32::from(r.native) == item as u32)
            })
            .map(|r| r.native)
    } else {
        None
    };
    // What the worn gear adds: to the three skills, and to a song's family
    // when no instrument of the Bard policy already carries it.
    use crate::gear_mods::{add, Mod};
    let family = if instrument.is_none() {
        s.gear_song(catalog::definition(song).family)
    } else {
        0
    };
    // The Singing, String and Wind skill gifts (main job at 99).
    let gift = |m| s.merits.job_points.gift_bonus(m, s.career);
    let instrument_skill = instrument
        .and_then(crate::bard_gear::instrument)
        .map_or(0, |r| match r.kind {
            InstrumentKind::Wind => {
                s.bard_knowledge.effective(s.career, Skill::Wind) / 10
                    + gear.wind
                    + gift(crate::job_points::modifier::WIND)
                    + s.gear(Mod::WindSkill).max(0) as u16
            }
            InstrumentKind::String => {
                s.bard_knowledge.effective(s.career, Skill::String) / 10
                    + gear.string
                    + gift(crate::job_points::modifier::STRING)
                    + s.gear(Mod::StringSkill).max(0) as u16
            }
        });
    let (soul_voice, nightingale, troubadour, pianissimo) =
        s.bard_runtime.flags(Source::Player, song);
    Ok(Capture {
        main_bard: s.career.main() == Some(Job::Bard),
        level,
        singing: add(
            s.bard_knowledge.effective(s.career, Skill::Singing) / 10
                + gear.singing
                + gift(crate::job_points::modifier::SINGING),
            s.gear(Mod::Singing),
        )
        .min(500)
            + family,
        instrument_skill: instrument_skill.min(500),
        instrument,
        charisma: s
            .player_attributes()
            .get(crate::attributes::Attribute::Charisma),
        ranks: Merit::ALL.map(|m| s.bard_knowledge.rank(m)),
        magic_haste: if s.bard_tempo.adopted() {
            super::bard_tempo_actions::capture(s, 0).total()
        } else {
            s.real_magic
                .effects
                .haste_percent(0)
                .max(s.summoner_wards.haste_percent(0))
                .min(43) as u8
        },
        soul_voice,
        nightingale,
        troubadour,
        pianissimo,
    })
}
pub(super) fn station_blocker(s: &State) -> Option<&'static str> {
    if !crate::campaign::nation_play(s.career.campaign()) || !s.career.encounters_enabled() {
        return Some("Bard policy requires the San d'Oria encounter campaign");
    }
    if s.pets.player().present()
        || s.pets.hostile().present()
        || s.battle_group.active()
        || s.auto_attack.is_some()
    {
        return Some("Finish encounters and dismiss pets first");
    }
    if s.projectile.busy()
        || s.ranger.channel().is_some()
        || s.summoner.summon().is_some()
        || s.summoner.payment().is_some()
        || s.brace.active > 0
    {
        return Some("Finish paid actions before adoption");
    }
    if let Some(reason) = s.lifecycle_blocker(false) {
        return Some(reason);
    }
    if s.packs_anywhere {
        return None;
    }
    let Some(area) = s.area.as_deref() else {
        return Some("Visit Endracion");
    };
    let Some(npc) = area.actor(0x010e6061) else {
        return Some("Endracion is absent");
    };
    if area.binding().scene != crate::campaign::SOUTHERN_SAN_DORIA
        || area.binding().area_ordinal != 230
        || crate::landscapes::validate(area).is_err()
        || npc.name != "Endracion"
        || npc.role != crate::area::Role::Interactable
    {
        return Some("Visit the checked Endracion service");
    }
    if area.standing(npc).distance_squared(s.player.position) > 6.25
        || s.collision
            .segment_hit(area.standing(npc) + Vec3::Y, s.player.position + Vec3::Y)
            .is_some()
    {
        return Some("Approach Endracion within range and sight");
    }
    None
}
/// Start the three Bard records together (`super::automatic_packs`); they
/// hold no song, skill or item.
pub(super) fn start_bard(s: &mut State) -> Result<(), String> {
    let before = (s.bard_knowledge, s.bard_runtime, s.bard_effects);
    s.bard_knowledge.adopt();
    s.bard_runtime.adopt();
    s.bard_effects.adopt();
    if let Err(reason) = validate_records(s) {
        (s.bard_knowledge, s.bard_runtime, s.bard_effects) = before;
        return Err(reason);
    }
    Ok(())
}
impl State {
    pub fn bard_adoption_blocker(&self) -> Option<&'static str> {
        if !self.bard_available {
            return Some("Bard policy unavailable in this catalog");
        }
        if self.bard_knowledge.adopted() {
            return Some("Bard policy already adopted");
        }
        station_blocker(self)
    }
    pub fn bard_scroll_learning_blocker(&self, song: SongId) -> Option<&'static str> {
        if !self.bard_available || !self.bard_knowledge.adopted() {
            return Some("Starts by itself once you are out of combat");
        }
        if let Some(reason) = self.scroll_learning_blocker() {
            return Some(reason);
        }
        if self.bard_runtime.pending(Source::Player).is_some() {
            return Some("Singing");
        }
        let Some(item) = crate::bard_items::scroll(song) else {
            return Some("No ordinary scroll for this song");
        };
        if knowledge::effective_level(self.career) < catalog::definition(song).level {
            return Some("Current job/level cannot learn");
        }
        if self.inventory.count(item) == 0 {
            return Some("Item not owned");
        }
        if self.bard_knowledge.knows(song) {
            return Some("Already learned");
        }
        None
    }
    pub fn bard_song_blocker(&self, song: SongId, target: BardTarget) -> Option<&'static str> {
        if let Some(reason) = basic_blocker(self) {
            return Some(reason);
        }
        let d = catalog::definition(song);
        if let Some(reason) = consumer_blocker(
            d.family,
            self.party_battle.physical.enabled()
                && self.party_battle.attributes.enabled()
                && self.tactical.skills.enabled(),
            self.bard_tempo_available && self.bard_tempo.adopted(),
        ) {
            if !hostile_family(
                song,
                self.bard_hostile_available,
                self.bard_enfeebling_available,
                self.bard_sleep_available,
            ) {
                return Some(reason);
            }
        }
        if song.native() == crate::bard_sleep::HORDE && !self.bard_horde_available {
            return Some("Horde Lullaby awaits its complete census policy");
        }
        if d.family == Family::Elegy && !self.bard_elegy_available {
            return Some("Elegy awaits its captured-recovery policy");
        }
        if !self.bard_knowledge.knows(song) {
            return Some("Learn the actual Bard scroll first");
        }
        if knowledge::effective_level(self.career) < d.level {
            return Some("Bard level too low");
        }
        if self.bard_runtime.song_recast(Source::Player, song) > 0 {
            return Some("Song recast");
        }
        let piano = self.bard_runtime.flags(Source::Player, song).3;
        match (d.target, target) {
            (TargetKind::PartyArea, BardTarget::Party) if !piano => {}
            (TargetKind::PartyArea, BardTarget::Friendly(r))
                if piano && reachable(self, r, 2000) => {}
            (TargetKind::FriendlySingle, BardTarget::Friendly(r)) if reachable(self, r, 2000) => {}
            (TargetKind::EnemySingle | TargetKind::EnemyArea, BardTarget::Hostile(target))
                if hostile_family(
                    song,
                    self.bard_hostile_available,
                    self.bard_enfeebling_available,
                    self.bard_sleep_available,
                ) =>
            {
                if let Some(reason) = super::bard_hostile_actions::target_blocker(self, target) {
                    return Some(reason);
                }
            }
            _ => return Some("Choose a valid song recipient within range and sight"),
        }
        None
    }
}
impl State {
    fn bard_supplier_blocker(&self) -> Option<&'static str> {
        if !self.bard_available {
            return Some("This catalog lacks the Bard song policy");
        }
        if let Some(reason) = self.lifecycle_blocker(true) {
            return Some(reason);
        }
        if self.area.as_ref().is_none_or(|a| {
            a.binding().scene != crate::campaign::SOUTHERN_SAN_DORIA
                || a.binding().area_ordinal != crate::bard_items::SUPPLIER_AREA
                || a.actor(crate::bard_items::SUPPLIER)
                    .is_none_or(|a| a.role != crate::area::Role::Interactable)
        }) || !self.npcs.iter().any(|n| {
            n.id == crate::bard_items::SUPPLIER
                && n.position.distance_squared(self.player.position) <= 2.5 * 2.5
                && self
                    .collision
                    .segment_hit(n.position + Vec3::Y, self.player.position + Vec3::Y)
                    .is_none()
        }) {
            return Some("Speak with Valeriano in Southern San d'Oria");
        }
        None
    }
    /// Preview of `UseBardAbility`: the same checks on a copied runtime.
    pub fn bard_ability_blocker(
        &self,
        ability: crate::bard_music::Ability,
    ) -> Option<&'static str> {
        if let Some(reason) = basic_blocker(self).filter(|r| *r != cast_actions::MOVING) {
            return Some(reason);
        }
        let Ok(c) = capture(self, SongId::new(378).expect("Paeon dictionary")) else {
            return Some("Bard capture unavailable");
        };
        let mut runtime = self.bard_runtime;
        match runtime.use_ability(Source::Player, ability, c, self.shared_special_recast()) {
            Ok(true) => None,
            Ok(false) => Some("Not ready or not yet earned"),
            Err(_) => Some("This ability is unavailable"),
        }
    }
    /// Preview of `SpendBardMerit`: the same checks on copied books.
    pub fn bard_merit_blocker(&self, merit: knowledge::Merit) -> Option<&'static str> {
        if !self.bard_available {
            return Some("This catalog lacks the Bard song policy");
        }
        if let Some(reason) = self.merit_station_blocker() {
            return Some(reason);
        }
        if self.bard_runtime.pending(Source::Player).is_some() {
            return Some("Finish singing first");
        }
        let mut book = self.bard_knowledge;
        let mut pool = self.merits;
        match book.spend(self.career, &mut pool, merit) {
            Ok(true) if merit_budget(self, book, pool) => None,
            Ok(_) => Some("No eligible merit point or rank"),
            Err(_) => Some("This merit is unavailable"),
        }
    }
    /// Preview of `RespecBardMerits`: the same checks on copied books.
    pub fn bard_merit_respec_blocker(&self) -> Option<&'static str> {
        if !self.bard_available {
            return Some("This catalog lacks the Bard song policy");
        }
        if let Some(reason) = self.merit_station_blocker() {
            return Some(reason);
        }
        if self.bard_runtime.pending(Source::Player).is_some() {
            return Some("Finish singing first");
        }
        let mut book = self.bard_knowledge;
        let mut pool = self.merits;
        match book.respec(self.career, &mut pool) {
            Ok(refunded) if refunded > 0 && merit_budget(self, book, pool) => None,
            Ok(_) => Some("No Bard merit allocation to refund"),
            Err(_) => Some("Bard merit respec is unavailable"),
        }
    }
    /// Authored offline paid acquisition of a basic merchant-lead instrument.
    pub fn bard_instrument_buy_blocker(
        &self,
        item: crate::inventory::Item,
    ) -> Option<&'static str> {
        let Some(price) = crate::bard_items::basic_instrument_price(item) else {
            return Some("Valeriano does not stock this instrument");
        };
        if let Some(reason) = self.bard_supplier_blocker() {
            return Some(reason);
        }
        if !self.wallet.enabled() || self.wallet.gil() < price {
            return Some("Not enough gil for this instrument");
        }
        if self.inventory.count(item) > 0 {
            return Some("This instrument is already carried");
        }
        let mut bag = self.inventory;
        (!bag.add(item, 1)).then_some("Make one space in your bag")
    }
    /// Authored offline paid acquisition of an ordinary (scroll-learned) song.
    pub fn bard_scroll_buy_blocker(&self, song: SongId) -> Option<&'static str> {
        if catalog::definition(song).learning != catalog::Learning::Scroll {
            return Some("This song is learned through merits, not a scroll");
        }
        let Some(item) = crate::bard_items::scroll(song) else {
            return Some("This song has no native scroll");
        };
        if let Some(reason) = self.bard_supplier_blocker() {
            return Some(reason);
        }
        if !self.wallet.enabled() || self.wallet.gil() < crate::bard_items::scroll_price(song) {
            return Some("Not enough gil for this song scroll");
        }
        if self.bard_knowledge.knows(song) || self.inventory.count(item) > 0 {
            return Some("This song is already learned or carried");
        }
        let mut bag = self.inventory;
        (!bag.add(item, 1)).then_some("Make one space in your bag")
    }
}
impl Authority {
    pub fn with_bard_content(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Bard policy before creation or restore".into());
        }
        if available {
            crate::bard_context::validate_definition()?;
            crate::bard_items::validate_definition()?;
        }
        self.state.bard_available = available;
        Ok(self)
    }
    pub fn bard_adoption_blocker(&self) -> Option<&'static str> {
        if self.movement != Vec2::ZERO {
            return Some("Stop moving first");
        }
        self.state.bard_adoption_blocker()
    }
    pub(super) fn adopt_bard(&mut self) -> Result<bool, String> {
        if self.bard_adoption_blocker().is_some() {
            return Ok(false);
        }
        let mut next = self.state.clone();
        next.bard_knowledge.adopt();
        next.bard_runtime.adopt();
        next.bard_effects.adopt();
        validate_records(&next)?;
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(
                "Adopted Bard music at Endracion; no songs, skills, items or resources granted.",
            ),
        );
        self.state = next;
        Ok(true)
    }
    pub(super) fn buy_bard_instrument(
        &mut self,
        item: crate::inventory::Item,
    ) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.bard_instrument_buy_blocker(item).is_some() {
            return Ok(false);
        }
        let price =
            crate::bard_items::basic_instrument_price(item).ok_or("Not a basic instrument")?;
        let mut staged = self.state.clone();
        if !staged.wallet.debit(price) || !staged.inventory.add(item, 1) {
            return Ok(false);
        }
        staged.battle.push(
            staged.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent("Purchased an instrument from Valeriano."),
        );
        self.state = staged;
        Ok(true)
    }
    pub(super) fn buy_bard_scroll(&mut self, song: SongId) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.bard_scroll_buy_blocker(song).is_some() {
            return Ok(false);
        }
        let item = crate::bard_items::scroll(song).ok_or("Bard song lacks its native scroll")?;
        let mut staged = self.state.clone();
        if !staged.wallet.debit(crate::bard_items::scroll_price(song))
            || !staged.inventory.add(item, 1)
        {
            return Ok(false);
        }
        staged.battle.push(
            staged.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent("Purchased a Bard song scroll from Valeriano."),
        );
        self.state = staged;
        Ok(true)
    }
    pub(super) fn learn_bard_song(&mut self, song: SongId) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.bard_scroll_learning_blocker(song).is_some() {
            return Ok(false);
        }
        let item = crate::bard_items::scroll(song).unwrap();
        let mut bag = self.state.inventory;
        let mut book = self.state.bard_knowledge;
        if !bag.remove(item, 1) || !book.learn(song)? {
            return Ok(false);
        }
        self.state.inventory = bag;
        self.state.bard_knowledge = book;
        Ok(true)
    }
    pub(super) fn cast_bard_song(
        &mut self,
        song: SongId,
        target: BardTarget,
    ) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.bard_song_blocker(song, target).is_some() {
            return Ok(false);
        }
        let quote = music::quote(song, capture(&self.state, song)?)?;
        if let BardTarget::Hostile(target) = target {
            return super::bard_hostile_actions::cast(&mut self.state, quote, target);
        }
        let aim = match target {
            BardTarget::Party => Aim::Party,
            BardTarget::Friendly(r) => Aim::Friendly(r),
            _ => return Ok(false),
        };
        let begun =
            self.state
                .bard_runtime
                .begin(Source::Player, scene(&self.state), quote, aim)?;
        if begun {
            hurry(&mut self.state);
        }
        Ok(begun)
    }
    pub(super) fn use_bard_ability(&mut self, ability: Ability) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || basic_blocker(&self.state).is_some() {
            return Ok(false);
        }
        let c = capture(&self.state, SongId::new(378).expect("Paeon dictionary"))?;
        let shared = self.state.shared_special_recast();
        self.state
            .bard_runtime
            .use_ability(Source::Player, ability, c, shared)
    }
    pub(super) fn spend_bard_merit(&mut self, merit: Merit) -> Result<bool, String> {
        if !self.state.bard_available
            || self.movement != Vec2::ZERO
            || self.state.merit_station_blocker().is_some()
            || self.state.bard_runtime.pending(Source::Player).is_some()
        {
            return Ok(false);
        }
        let mut book = self.state.bard_knowledge;
        let mut pool = self.state.merits;
        if !book.spend(self.state.career, &mut pool, merit)? {
            return Ok(false);
        }
        if !merit_budget(&self.state, book, pool) {
            return Err("Bard allocation exceeds the conserved earned pool".into());
        }
        self.state.bard_knowledge = book;
        self.state.merits = pool;
        Ok(true)
    }
    pub(super) fn respec_bard_merits(&mut self) -> Result<bool, String> {
        if !self.state.bard_available
            || self.movement != Vec2::ZERO
            || self.state.merit_station_blocker().is_some()
            || self.state.bard_runtime.pending(Source::Player).is_some()
        {
            return Ok(false);
        }
        let mut book = self.state.bard_knowledge;
        let mut pool = self.state.merits;
        let refunded = book.respec(self.state.career, &mut pool)?;
        if refunded == 0 {
            return Ok(false);
        }
        if !merit_budget(&self.state, book, pool) {
            return Err("Bard refund exceeds conserved earned pool".into());
        }
        self.state.bard_knowledge = book;
        self.state.merits = pool;
        self.state.bard_runtime.ko_or_job_change();
        Ok(true)
    }
}
fn merit_budget(s: &State, book: knowledge::Book, pool: crate::merits::Book) -> bool {
    let used = u64::from(pool.points())
        + u64::from(pool.spent())
        + u64::from(s.general_merits.spent())
        + u64::from(s.group1_merits.spent())
        + u64::from(s.merit_weapon_skill_book.learned_count())
            * u64::from(crate::merit_weapon_skills::COST)
        + u64::from(s.paladin_rewards.spent())
        + u64::from(s.dark_knight_rewards.spent())
        + u64::from(s.ranger_rewards.spent())
        + u64::from(s.samurai_rewards.spent())
        + u64::from(s.beastmaster_rewards.spent())
        + u64::from(s.dragoon_rewards.spent())
        + u64::from(s.summoner_rewards.spent())
        + u64::from(s.puppetmaster_rewards.spent())
        + u64::from(book.spent_group(1))
        + u64::from(book.spent_group(2));
    used <= u64::from(pool.earned())
}
/// The Bard rules start by themselves: with the first Bard item a character
/// holds (a scroll or an instrument from any source; a save refuses one
/// without them) and with Bard as its main or support job. The master tempo
/// that Marches need starts with the job. Nothing is granted.
pub(super) fn settle_policy(s: &mut State) {
    if !s.bard_available
        || s.bard_knowledge.adopted() && (s.bard_tempo.adopted() || !s.bard_tempo_available)
        || !crate::campaign::nation_play(s.career.campaign())
        || !s.career.encounters_enabled()
        || s.puppetmaster_instance.active()
    {
        return;
    }
    let bard =
        s.career.main() == Some(Job::Bard) || s.career.support().selected() == Some(Job::Bard);
    if !s.bard_knowledge.adopted() && (bard || crate::bard_items::owned(s.inventory, s.storage)) {
        s.bard_knowledge.adopt();
        s.bard_runtime.adopt();
        s.bard_effects.adopt();
    }
    if bard && s.bard_tempo_available && s.bard_knowledge.adopted() {
        s.bard_tempo.adopt();
    }
}
fn validate_records(s: &State) -> Result<(), String> {
    let (scene, population) = scene(s);
    crate::bard_context::validate(crate::bard_context::Records {
        knowledge: &s.bard_knowledge,
        runtime: &s.bard_runtime,
        effects: &s.bard_effects,
        career: s.career,
        inventory: s.inventory,
        storage: s.storage,
        scene,
        population,
    })
}
pub(super) fn validate_checkpoint(
    cp: &Checkpoint,
    scene: u64,
    hostile_available: bool,
    enfeebling_available: bool,
    sleep_available: bool,
) -> Result<(), String> {
    crate::bard_context::validate(crate::bard_context::Records {
        knowledge: &cp.bard_knowledge,
        runtime: &cp.bard_runtime,
        effects: &cp.bard_effects,
        career: cp.career,
        inventory: cp.inventory,
        storage: cp.storage,
        scene,
        population: cp.area_identity,
    })?;
    let shared_physical = cp.party_battle.physical.enabled()
        && cp.party_battle.attributes.enabled()
        && cp.tactical.skills.enabled();
    if let Some(pending) = cp.bard_runtime.pending(Source::Player) {
        if let Some(reason) = consumer_blocker(
            catalog::definition(pending.quote.song).family,
            shared_physical,
            cp.bard_tempo.adopted(),
        ) {
            if !hostile_family(
                pending.quote.song,
                hostile_available,
                enfeebling_available,
                sleep_available,
            ) {
                return Err(format!("Saved Bard work cannot resume: {reason}"));
            }
        }
        if !matches!(
            pending.aim,
            Aim::Party | Aim::Friendly(Recipient::Player | Recipient::Companion(_))
        ) && !(matches!(pending.aim, Aim::Hostile(_))
            && hostile_family(
                pending.quote.song,
                hostile_available,
                enfeebling_available,
                sleep_available,
            ))
        {
            return Err("Saved Bard work has no live recipient consumer".into());
        }
    }
    // Pending enemy songs resume only through the enemy driver's consumers;
    // the caster's life is checked with the hostile keys. Enemy ability
    // windows still have no consumer.
    if cp.bard_runtime.enemy_key().is_some_and(|key| {
        cp.bard_runtime
            .pending(Source::Enemy(key))
            .is_some_and(|p| {
                !hostile_available
                    || !super::bard_enemy_actions::consumer_for(
                        p,
                        hostile_available,
                        enfeebling_available,
                    )
            })
            || Ability::ALL.into_iter().any(|ability| {
                // Soul Voice's window is consumed by the singer's quotes.
                (ability != Ability::SoulVoice || !hostile_available)
                    && cp
                        .bard_runtime
                        .ability_remaining(Source::Enemy(key), ability)
                        > 0
            })
    }) {
        return Err("Saved native Bard work has no live consumer".into());
    }
    for (target, song) in cp.bard_effects.expanded(&cp.mixed.bard).beneficial_songs() {
        // Only the bound enemy singer's own Minuet has a native consumer.
        if let BuffTarget::Enemy(key) = target {
            if !hostile_available
                || cp.bard_runtime.enemy_key() != Some(key)
                || catalog::definition(song).family != Family::Minuet
            {
                return Err("Saved native Bard effect has no live consumer".into());
            }
            continue;
        }
        if let Some(reason) = consumer_blocker(
            catalog::definition(song).family,
            shared_physical,
            cp.bard_tempo.adopted(),
        ) {
            return Err(format!("Saved Bard effect cannot resume: {reason}"));
        }
    }
    if cp
        .bard_effects
        .expanded(&cp.mixed.bard)
        .harmful_effects()
        .any(|(key, song, origin)| {
            !hostile_family(
                song,
                hostile_available,
                enfeebling_available,
                sleep_available,
            ) || catalog::definition(song).family == Family::Finale
                || match origin.source {
                    Source::Player => key.target == Target::Friendly(Recipient::Player),
                    // Only the enemy driver's Requiem lands on the player.
                    Source::Enemy(_) => {
                        key.target != Target::Friendly(Recipient::Player)
                            || catalog::definition(song).family != Family::Requiem
                    }
                }
        })
        || std::iter::once(Recipient::Player)
            .chain(Member::ALL.into_iter().map(Recipient::Companion))
            .any(|recipient| {
                cp.bard_effects
                    .expanded(&cp.mixed.bard)
                    .recovery(recipient)
                    .is_some()
            })
    {
        return Err("Saved hostile or recovery Bard effect has no live consumer".into());
    }
    if cp.bard_runtime.pending(Source::Player).is_some()
        && (cp.health.hp == 0
            || cp.motion.airborne()
            || cp.afflictions.silenced(0)
            || cp.party_battle.traits_extra.petrified(0)
            || cp.real_magic.cast().is_some()
            || cp.magic.casting.is_some()
            || cp.dark_magic.cast().is_some()
            || cp.item_use.busy()
            || cp.projectile.busy()
            || cp.ranger.channel().is_some()
            || cp.summoner.summon().is_some()
            || cp.summoner.payment().is_some()
            || cp.brace.active > 0
            || cp.health.resting.is_some()
            || cp.practice.is_some_and(|r| r.player_swing.is_some()))
    {
        return Err("Saved singing conflicts with an actual action or life".into());
    }
    Ok(())
}
/// Equipment/cap reductions clamp actual resources immediately, without a heal
/// or dependence on another job's optional PGE adoption.
pub(super) fn reconcile_resources(s: &mut State) -> Result<(), String> {
    if !s.bard_knowledge.adopted() {
        return Ok(());
    }
    super::bard_hostile_actions::reconcile(s);
    let caps = s.resource_caps();
    s.health.hp = s.health.hp.min(caps.hp);
    s.magic.clamp_to_cap(caps.mp);
    if let Some(round) = s.practice.as_mut() {
        round.sync_character(s.career, s.health.hp)?;
        s.battle_group.synchronize(round, s.career, s.health.hp)?;
    }
    Ok(())
}

/// Only accepted unpaused frames. Ordinary HP damage is deliberately absent
/// from interruption: singing has its own historically qualified rule.
pub(super) fn tick(s: &mut State, native_wake: bool) -> Result<bool, String> {
    if !s.bard_knowledge.adopted() {
        return Ok(false);
    }
    super::bard_hostile_actions::reconcile(s);
    super::bard_enemy_actions::reconcile(s);
    let eligible = std::array::from_fn(|i| {
        if i == 0 {
            s.health.hp > 0
        } else {
            let m = Member::ALL[i - 1];
            s.career.party().is_active(m)
                && s.party_battle.actor(m).placed
                && s.party_battle.actor(m).hp > 0
        }
    });
    if s.health.hp == 0 {
        bard_fx!(s).on_friendly_ko(Recipient::Player);
        s.bard_runtime.ko_or_job_change();
    }
    for m in Member::ALL {
        if s.career.party().is_active(m) && s.party_battle.actor(m).hp == 0 {
            bard_fx!(s).on_friendly_ko(Recipient::Companion(m));
        }
    }
    if s.moving
        || s.player.motion.airborne()
        || s.afflictions.silenced(0)
        || s.player_action_blocked()
        || s.party_battle.traits_extra.petrified(0)
    {
        s.bard_runtime.interrupt(Source::Player);
    }
    // Resource pulses precede a newly completed song's first phase, so no free
    // pulse occurs at admission or release and pause cannot bank work.
    let mut primary_fatal = false;
    for pulse in bard_fx!(s).tick(eligible)? {
        match pulse {
            Pulse::Resources {
                recipient: Recipient::Player,
                hp,
                mp,
                ..
            } => {
                let before = s.health.hp;
                if hp > 0 {
                    s.player_heal(hp);
                }
                if s.health.hp > before {
                    s.battle.push(
                        s.clock.ticks(),
                        crate::battle::Kind::Healed {
                            amount: s.health.hp - before,
                            source: crate::battle::Source::BardSong,
                        },
                    );
                }
                if mp > 0 {
                    s.magic.mana = s.magic.mana.saturating_add(mp).min(s.resource_caps().mp);
                }
            }
            Pulse::Resources {
                recipient: Recipient::Companion(m),
                hp,
                mp,
                ..
            } => {
                s.party_battle.heal_member(s.career.party(), m, hp);
                s.party_battle.refresh_member(s.career.party(), m, mp);
            }
            Pulse::Damage {
                key,
                amount,
                origin,
            } => {
                primary_fatal |=
                    super::bard_hostile_actions::pulse(s, key, amount, origin, native_wake)?;
            }
            Pulse::Resources { .. } | Pulse::EnemyHeal { .. } => {
                return Err("This native Bard pulse requires its actual consumer".into());
            }
        }
    }
    s.bard_runtime.tick();
    super::bard_enemy_actions::release(s)?;
    // Keep ready paid work until its release succeeds. In particular, a draw
    // counter error must not discard the cast before reporting the failure.
    if let Some(pending) = s
        .bard_runtime
        .pending(Source::Player)
        .filter(|p| p.remaining == 0)
    {
        if pending.world != scene(s) || s.health.hp == 0 {
            s.bard_runtime.take_ready(Source::Player)?;
            return Ok(primary_fatal);
        }
        let q = pending.quote;
        let hostile = hostile_family(
            q.song,
            s.bard_hostile_available,
            s.bard_enfeebling_available,
            s.bard_sleep_available,
        );
        if !live_family(catalog::definition(q.song).family) && !hostile {
            return Err("Unimplemented live Bard family in a paid cast".into());
        }
        let foe = match pending.aim {
            Aim::Hostile(_) => s.practice.filter(|r| r.active()),
            _ => None,
        };
        super::train_magic(s, q.song.native(), foe);
        let mut applied = false;
        let recipients = match pending.aim {
            Aim::Hostile(_) if hostile => {
                applied = super::bard_hostile_actions::release(s, pending)?;
                vec![]
            }
            Aim::Party => std::iter::once(Recipient::Player)
                .chain(s.career.party().members().map(Recipient::Companion))
                .filter(|r| reachable(s, *r, q.radius))
                .collect::<Vec<_>>(),
            Aim::Friendly(r) => {
                if reachable(s, r, q.range) {
                    vec![r]
                } else {
                    vec![]
                }
            }
            _ => return Err("Unsupported Bard release side".into()),
        };
        for r in recipients {
            applied |= bard_fx!(s).apply_beneficial(BuffTarget::Friendly(r), pending.origin, q)?;
        }
        if applied {
            s.bard_knowledge.award_successful_song(
                s.career,
                q.capture
                    .instrument
                    .and_then(crate::bard_gear::instrument)
                    .map(|r| r.kind),
            )?;
        }
        s.bard_runtime.take_ready(Source::Player)?;
        // The worn gear's shorter song recast, from the song's end.
        let less = s.gear_ticks(crate::gear_mods::Mod::SongRecast, 600);
        s.bard_runtime.shorten_recast(q.song, less);
    }
    reconcile_resources(s)?;
    Ok(primary_fatal)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::{
        area::{Actor, Binding, Definition, Role},
        collision::CollisionWorld,
        jobs::Career,
    };
    use std::sync::Arc;
    fn send(h: &mut Authority, command: Command) -> bool {
        h.receive(
            &Request {
                sequence: h.next_sequence(),
                command,
            }
            .encode()
            .unwrap(),
        )
        .unwrap()
    }
    fn song(id: u16) -> SongId {
        SongId::new(id).unwrap()
    }
    fn step(h: &mut Authority, n: u16) {
        for _ in 0..n {
            h.advance(1. / 60.).unwrap();
        }
    }
    pub(in crate::authority) fn fixture(level: u8, physical: bool) -> Authority {
        fixture_config(level, physical, false, true)
    }
    fn fixture_config(level: u8, physical: bool, shop: bool, adopt: bool) -> Authority {
        fixture_hostile_config(level, physical, shop, adopt, false)
    }
    fn fixture_hostile_config(
        level: u8,
        physical: bool,
        shop: bool,
        adopt: bool,
        hostile: bool,
    ) -> Authority {
        fixture_consumer_config(level, physical, shop, adopt, hostile, false)
    }
    fn fixture_consumer_config(
        level: u8,
        physical: bool,
        shop: bool,
        adopt: bool,
        hostile: bool,
        enfeebling: bool,
    ) -> Authority {
        // Analytical floor, exact service identity and typed career/progression.
        // No SelectJob17 admission, original source quest or native art claim.
        let area = Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: crate::campaign::SOUTHERN_SAN_DORIA,
                    area_ordinal: 230,
                    entity_slot: 6950,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: 0x010e6061,
                    source_row: 1,
                    name: "Endracion".into(),
                    home: Vec3::new(0., 0., 2.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                }],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        // Short of the retail Endracion (x -112.8), who would else move there.
        let world = CollisionWorld::new([
            [[-112., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
            [[-112., 0., -200.], [-112., 0., 200.], [200., 0., 200.]],
        ]);
        let mut h =
            Authority::new_area(world, Vec2::ZERO, crate::campaign::SOUTHERN_SAN_DORIA, area)
                .unwrap()
                .with_control_content(true)
                .unwrap()
                .with_clouds_content(true)
                .unwrap()
                .with_royal_content(true)
                .unwrap()
                .with_stars_content(true)
                .unwrap()
                .with_attribute_content(true)
                .unwrap()
                .with_physical_content(true)
                .unwrap()
                .with_party_ability_content(hostile)
                .unwrap()
                .with_bard_content(true)
                .unwrap()
                .with_bard_hostile_content(hostile)
                .unwrap()
                .with_bard_enfeebling_content(enfeebling)
                .unwrap()
                .with_additional_content(enfeebling)
                .unwrap()
                .with_bard_tempo_content(true)
                .unwrap()
                .with_item_use_content(true)
                .unwrap();
        if shop {
            // Analytical binary sidecar only; these are NOT delivered source
            // offers or permission to vend earned Bard artifacts.
            let def = crate::area_shop::Definition::new(
                h.state.area.as_ref().unwrap(),
                0x010e6061,
                vec![
                    crate::area_shop::Offer {
                        item: crate::inventory::Item::Cornette,
                        buy: 10,
                        sell: 1,
                    },
                    crate::area_shop::Offer {
                        item: crate::inventory::Item::ChoralRoundlet,
                        buy: 20,
                        sell: 1,
                    },
                ],
            )
            .unwrap();
            let def =
                crate::area_shop::Definition::decode(&def.encode(), h.state.area.as_ref().unwrap())
                    .unwrap();
            h = h.with_area_shop(Arc::new(def)).unwrap();
        }
        let mut cp = h.checkpoint();
        let mut prior_stars = None;
        let mut c =
            Career::start_campaign_encounters(Job::Bard, crate::campaign::Campaign::SanDoria)
                .unwrap();
        if level > 50 {
            c.unlock_first_limit_break().unwrap();
        }
        if level > 55 {
            c.unlock_mountains().unwrap();
        }
        if level > 60 {
            c.unlock_crests().unwrap();
        }
        if level > 65 {
            c.unlock_clouds().unwrap();
        }
        if level > 70 {
            // Analytical prior WAR cap receipt, built with typed Stars events.
            // This supplies no Bard trial result, original acquisition proof or
            // ordinary job admission. Earlier cap history uses the existing
            // typed completed-fixture helper and remains separately qualified.
            let mut prior = Career::start_campaign_encounters(
                Job::Warrior,
                crate::campaign::Campaign::SanDoria,
            )
            .unwrap();
            for unlock in [
                Career::unlock_first_limit_break,
                Career::unlock_mountains,
                Career::unlock_crests,
                Career::unlock_clouds,
            ] {
                unlock(&mut prior).unwrap();
            }
            prior
                .award(
                    crate::campaign::progression()
                        .unwrap()
                        .threshold(70)
                        .unwrap(),
                    crate::job_content::rules_for(prior).unwrap(),
                )
                .unwrap();
            let mut stars = crate::limit_break::stars::Progress::default();
            stars.adopt(prior, true, true).unwrap();
            stars.accept(prior, true).unwrap();
            let trial = crate::limit_break::stars::trial(Job::Warrior);
            let mut bag = crate::inventory::Bag::default();
            assert!(bag.add(trial.testimony, 1));
            assert!(stars.invite(prior, bag));
            assert!(stars.admit(&mut prior, trial.ordinal, &mut bag));
            assert!(stars.engage());
            assert!(stars.damage_resolved(true, 0));
            assert!(stars.leave(&mut prior).unwrap());
            assert!(stars.report(&mut prior).unwrap());
            assert!(prior
                .change_main(
                    Job::Bard,
                    crate::jobs::ChangeContext {
                        alive: true,
                        at_job_change_location: true,
                        ..Default::default()
                    },
                    crate::job_content::rules_for(prior).unwrap()
                )
                .unwrap());
            c = prior;
            prior_stars = Some(stars);
        }
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        cp.career = c;
        cp.tactical = crate::tactical::Tactical::start(c).unwrap();
        {
            let cp = cp.data_mut();
            cp.inventory.enable_loadout(c, cp.journey).unwrap();
        }
        cp.magic.mana = 0;
        cp.health.hp = crate::resources::caps(c).hp;
        if physical {
            cp.career.recruit_companion(Member::SanDoriaHealer).unwrap();
            c = cp.career;
            cp.party_battle = crate::party_battle::State::adopt(c).unwrap();
            cp.party_battle.adopt_shared_spells().unwrap();
            cp.party_battle.adopt_tiered_magic().unwrap();
            cp.real_magic.adopt(c).unwrap();
            cp.real_magic.adopt_party(c).unwrap();
            cp.real_magic.adopt_support(c).unwrap();
            cp.tactical.abilities.adopt(c, true).unwrap();
            cp.real_magic.adopt_control(c, true).unwrap();
            cp.afflictions.adopt(c, true).unwrap();
            cp.tactical.skills.adopt(c, [0; 4]).unwrap();
            {
                let cp = cp.data_mut();
                cp.party_battle
                    .attributes
                    .adopt(c, cp.inventory, true)
                    .unwrap();
            }
            {
                let cp = cp.data_mut();
                cp.party_battle
                    .physical
                    .adopt(c, cp.party_battle.attributes, cp.tactical.skills, true)
                    .unwrap();
            }
        }
        if physical {
            crate::melee_skills::project_studies(&mut cp);
        }
        if let Some(stars) = prior_stars {
            cp.stars = stars;
            cp.limit_break = crate::limit_break::completed_fixture_progress();
            cp.royal_mission.adopt(true, true).unwrap();
        }
        h.restore(cp.clone()).unwrap();
        assert_eq!(h.bard_adoption_blocker(), None);
        if adopt {
            assert!(send(&mut h, Command::AdoptBard));
        }
        h
    }
    fn field_fixture(level: u8, physical: bool) -> Authority {
        // Transfer typed prior progress into an analytical field carrying an
        // actual defined area100 enemy. The city has no native hostile census.
        // This is not ordinary Host travel or original Bard admission.
        field_from(fixture(level, physical), false)
    }
    pub(in crate::authority) fn hostile_fixture(
        level: u8,
        physical: bool,
        durable: bool,
        available: bool,
    ) -> Authority {
        let mut h = field_from(
            fixture_hostile_config(level, physical, false, true, available),
            durable,
        );
        if physical {
            assert!(send(
                &mut h,
                Command::PartyOrder(crate::party_battle::Order::Hold)
            ));
        }
        h
    }
    pub(in crate::authority) fn enfeebling_fixture(
        level: u8,
        physical: bool,
        durable: bool,
        available: bool,
    ) -> Authority {
        let mut h = field_from(
            fixture_consumer_config(level, physical, false, true, true, available),
            durable,
        );
        if physical {
            assert!(send(
                &mut h,
                Command::PartyOrder(crate::party_battle::Order::Hold)
            ));
        }
        h
    }
    fn field_from(home: Authority, durable_enemy: bool) -> Authority {
        // The stronger authored profile survives a complete paid recovery; its
        // analytical placement is no native route/model or retail-stat proof.
        let (ordinal, slot, id) = if durable_enemy {
            (124, 6844, 0x0107c006)
        } else {
            (100, 6820, 0x01064007)
        };
        let area = Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: 42,
                    area_ordinal: ordinal,
                    entity_slot: slot,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id,
                    source_row: 2,
                    name: "Defined field enemy".into(),
                    home: Vec3::new(2., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                }],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut field = Authority::new_area(
            CollisionWorld::new([
                [[-100., 0., -100.], [100., 0., 100.], [100., 0., -100.]],
                [[-100., 0., -100.], [-100., 0., 100.], [100., 0., 100.]],
            ]),
            Vec2::ZERO,
            42,
            area,
        )
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_clouds_content(true)
        .unwrap()
        .with_royal_content(true)
        .unwrap()
        .with_stars_content(true)
        .unwrap()
        .with_attribute_content(true)
        .unwrap()
        .with_physical_content(true)
        .unwrap()
        .with_party_ability_content(home.state.party_abilities_available)
        .unwrap()
        .with_bard_content(true)
        .unwrap()
        .with_bard_hostile_content(home.state.bard_hostile_available)
        .unwrap()
        .with_bard_enfeebling_content(home.state.bard_enfeebling_available)
        .unwrap()
        .with_additional_content(home.state.additional_available)
        .unwrap()
        .with_bard_tempo_content(true)
        .unwrap()
        .with_item_use_content(true)
        .unwrap();
        let fresh = field.checkpoint();
        let mut cp = home.checkpoint();
        cp.area_identity = fresh.area_identity;
        cp.area_combat = fresh.area_combat;
        cp.area_motion = fresh.area_motion;
        field.restore(cp.clone()).unwrap();
        field
    }
    fn learn(h: &mut Authority, id: u16) {
        let item = crate::bard_items::scroll(song(id)).unwrap();
        assert!(h.state.inventory.add(item, 1));
        assert!(send(h, Command::LearnBardSong(song(id))));
        assert_eq!(h.state.inventory.count(item), 0);
    }
    fn cast(h: &mut Authority, id: u16, target: BardTarget) {
        assert_eq!(h.state.bard_song_blocker(song(id), target), None);
        assert!(send(
            h,
            Command::CastBardSong {
                song: song(id),
                target
            }
        ));
    }
    fn finish(h: &mut Authority) {
        let n = h
            .state
            .bard_runtime
            .pending(Source::Player)
            .unwrap()
            .remaining;
        step(h, n);
        assert!(h.state.bard_runtime.pending(Source::Player).is_none());
    }
    #[test]
    fn bard_tempo_actual_advancing_and_victory_march_stack_with_owned_instrument_capacity() {
        use crate::{bard_tempo::Channel, inventory::Item, loadout::Slot};
        let mut home = fixture(75, true);
        assert!(home.state.bard_tempo.adopted());
        // Explicit analytical prior item ownership; actual equip and both paid
        // song casts below do not prove the instrument's earned source route.
        assert!(home.state.inventory.add(Item::Cornette, 1));
        assert!(send(
            &mut home,
            Command::EquipSlot {
                slot: Slot::Range,
                item: Some(Item::Cornette)
            }
        ));
        learn(&mut home, 419);
        learn(&mut home, 420);
        cast(&mut home, 419, BardTarget::Party);
        let first = home
            .state
            .bard_runtime
            .pending(Source::Player)
            .unwrap()
            .quote;
        assert_eq!(first.capacity, 2);
        finish(&mut home);
        cast(&mut home, 420, BardTarget::Party);
        let second = home
            .state
            .bard_runtime
            .pending(Source::Player)
            .unwrap()
            .quote;
        assert_eq!(second.capacity, 2);
        assert_eq!(u16::from(second.capture.magic_haste), first.power);
        finish(&mut home);
        let songs: Vec<_> = home
            .state
            .bard_effects
            .beneficial_songs()
            .filter(|(target, _)| *target == BuffTarget::Friendly(Recipient::Player))
            .map(|(_, song)| song)
            .collect();
        assert_eq!(songs, vec![song(419), song(420)]);
        let haste = home.state.bard_modifiers(Recipient::Player).haste;
        assert_eq!(u16::from(haste), (first.power + second.power).min(43));
        assert_eq!(home.state.bard_knowledge.raw(Skill::Singing), 2);
        assert_eq!(home.state.bard_knowledge.raw(Skill::Wind), 2);
        let mut h = field_from(home, true);
        assert!(send(&mut h, Command::SelectTarget(Some(0x0107c006))));
        assert!(send(&mut h, Command::Engage));
        assert!(send(&mut h, Command::SetAutoAttack(false)));
        assert!(send(&mut h, Command::Attack));
        assert_eq!(
            h.state
                .bard_tempo
                .receipt(Channel::PlayerMelee)
                .unwrap()
                .march,
            haste
        );
        h.restore(h.checkpoint()).unwrap();
    }
    #[test]
    fn bard_tempo_actual_march_requires_adoption_and_next_song_keeps_paid_capture_after_replacement(
    ) {
        let mut h = fixture(40, true);
        learn(&mut h, 419);
        // A save from before the policy followed the job.
        h.state.bard_tempo = Default::default();
        assert_eq!(
            h.state.bard_song_blocker(song(419), BardTarget::Party),
            Some("Complete master tempo training first")
        );
        let before = (
            h.state.career,
            h.state.inventory,
            h.state.magic,
            h.state.health,
        );
        step(&mut h, 1);
        assert!(h.state.bard_tempo.adopted());
        assert_eq!(
            before,
            (
                h.state.career,
                h.state.inventory,
                h.state.magic,
                h.state.health
            )
        );
        assert_eq!(h.state.bard_tempo.receipts().count(), 0);
        cast(&mut h, 419, BardTarget::Party);
        assert_eq!(
            h.state
                .bard_runtime
                .pending(Source::Player)
                .unwrap()
                .quote
                .capture
                .magic_haste,
            0
        );
        finish(&mut h);
        let haste = h.state.bard_modifiers(Recipient::Player).haste;
        assert!(haste > 0);
        assert_eq!(h.state.bard_knowledge.raw(Skill::Singing), 1);
        h.preflight_restore(h.checkpoint()).unwrap();

        learn(&mut h, 378);
        cast(&mut h, 378, BardTarget::Party);
        let pending = h.state.bard_runtime.pending(Source::Player).unwrap();
        assert_eq!(pending.quote.capture.magic_haste, haste);
        assert_eq!(
            pending.quote.recast,
            (1440 * u32::from(100 - haste) / 100) as u16
        );
        assert_eq!(
            h.state.bard_tempo.receipts().count(),
            0,
            "Bard songs already own a captured BRU recast"
        );
        let paid = pending.quote.recast;
        let windup = pending.remaining;
        step(&mut h, 11);
        h.restore(h.checkpoint()).unwrap();
        assert_eq!(
            h.state.bard_runtime.pending(Source::Player).unwrap().quote,
            pending.quote
        );
        finish(&mut h);
        assert_eq!(h.state.bard_modifiers(Recipient::Player).haste, 0);
        assert_eq!(
            h.state.bard_runtime.song_recast(Source::Player, song(378)),
            paid - windup
        );
        assert_eq!(h.state.bard_knowledge.raw(Skill::Singing), 2);
        h.preflight_restore(h.checkpoint()).unwrap();
    }

    #[test]
    fn bard_tempo_actual_march_manual_and_automatic_melee_keep_base_proof_across_restore_and_expiry(
    ) {
        use crate::bard_tempo::Channel;
        for automatic in [false, true] {
            for expire in [false, true] {
                let mut home = fixture(40, true);
                assert!(home.state.bard_tempo.adopted());
                learn(&mut home, 419);
                cast(&mut home, 419, BardTarget::Party);
                let duration = home
                    .state
                    .bard_runtime
                    .pending(Source::Player)
                    .unwrap()
                    .quote
                    .duration;
                finish(&mut home);
                if expire {
                    // Real quiet ticks age the actual paid song to its final
                    // two ticks. Field transfer below is an analytical fixture,
                    // not an ordinary travel or acquired-song route claim.
                    step(&mut home, u16::try_from(duration - 2).unwrap());
                }
                let mut h = field_from(home, true);
                let haste = h.state.bard_modifiers(Recipient::Player).haste;
                assert!(haste > 0);
                assert!(send(&mut h, Command::SelectTarget(Some(0x0107c006))));
                assert!(send(&mut h, Command::Engage));
                if automatic {
                    step(&mut h, 1);
                    assert!(send(&mut h, Command::SetAutoAttack(false)));
                } else {
                    assert!(send(&mut h, Command::SetAutoAttack(false)));
                    assert!(send(&mut h, Command::Attack));
                }
                let receipt = h.state.bard_tempo.receipt(Channel::PlayerMelee).unwrap();
                let round = h.state.practice.unwrap();
                assert!(round.player_swing.is_some());
                assert_eq!(receipt.base_paid, u32::from(round.cycle_ticks));
                assert_eq!(receipt.hands, round.hands() as u8);
                assert_eq!(receipt.march, haste);
                assert_eq!(
                    u32::from(h.state.effective_melee_paid()),
                    receipt.effective_paid(Channel::PlayerMelee).unwrap()
                );
                assert!(h.state.effective_melee_remaining() < round.cooldown);
                h.restore(h.checkpoint()).unwrap();
                assert_eq!(h.state.auto_attack, None);
                let remaining = h.state.effective_melee_remaining();
                let base_remaining = h.state.practice.unwrap().cooldown;
                step(&mut h, 3);
                if expire {
                    assert_eq!(h.state.bard_modifiers(Recipient::Player).haste, 0);
                }
                assert_eq!(
                    h.state
                        .bard_tempo
                        .receipt(Channel::PlayerMelee)
                        .unwrap()
                        .march,
                    haste
                );
                let before_queries = h.checkpoint();
                assert_eq!(
                    u32::from(h.state.effective_melee_paid()),
                    receipt.effective_paid(Channel::PlayerMelee).unwrap()
                );
                let _ = h.state.effective_melee_remaining();
                assert_eq!(
                    h.checkpoint(),
                    before_queries,
                    "HUD timing queries must be read-only"
                );
                assert!(
                    h.state.practice.unwrap().player_swing.is_some(),
                    "tempo must not shorten the paid weapon pose"
                );
                if expire {
                    let paid_recovery = h.state.practice.unwrap().cooldown;
                    assert!(send(&mut h, Command::Disengage));
                    assert!(h.state.practice.unwrap().player_swing.is_none());
                    assert_eq!(h.state.practice.unwrap().cooldown, paid_recovery);
                    assert_eq!(
                        h.state
                            .bard_tempo
                            .receipt(Channel::PlayerMelee)
                            .unwrap()
                            .march,
                        haste
                    );
                }
                h.preflight_restore(h.checkpoint()).unwrap();
                step(&mut h, remaining - 3);
                let round = h.state.practice.unwrap();
                assert!(
                    round.active(),
                    "the defined800HP enemy must survive one paid swing"
                );
                assert_eq!(round.cooldown, 0);
                assert!(round.player_swing.is_none());
                assert!(h.state.bard_tempo.receipt(Channel::PlayerMelee).is_none());
                assert!(remaining < base_remaining);
                h.preflight_restore(h.checkpoint()).unwrap();
            }
        }
    }
    #[test]
    fn bard_tempo_actual_march_survives_actual_job_switch_and_cure_payment_release_or_interrupt() {
        use crate::{
            bard_tempo::Channel,
            spellbook::{Scroll, Spell},
        };
        for interrupt in [false, true] {
            let mut h = fixture(40, true);
            assert!(h.state.bard_tempo.adopted());
            // Typed analytical prior RDM40/Cure history. This is not an earned
            // leveling/acquisition route or permission to select gated Bard.
            let mut cp = h.checkpoint();
            let context = crate::jobs::ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            };
            let rules = crate::job_content::rules_for(cp.career).unwrap();
            assert!(cp.career.change_main(Job::RedMage, context, rules).unwrap());
            cp.career
                .award(
                    crate::campaign::progression()
                        .unwrap()
                        .threshold(40)
                        .unwrap(),
                    rules,
                )
                .unwrap();
            assert!(cp.inventory.add(Scroll::Cure.item(), 1));
            {
                let cp = cp.data_mut();
                assert!(cp
                    .real_magic
                    .learn_scroll(&mut cp.career, &mut cp.inventory, Scroll::Cure, cp.journey)
                    .unwrap());
            }
            assert!(cp.career.change_main(Job::Bard, context, rules).unwrap());
            h.restore(cp.clone()).unwrap();
            learn(&mut h, 419);
            cast(&mut h, 419, BardTarget::Party);
            finish(&mut h);
            let haste = h.state.bard_modifiers(Recipient::Player).haste;
            assert!(haste > 0);
            // Trusted local relocation on an analytical floor, then the actual
            // checked home-station command. No ordinary walked-route claim.
            h.relocate_within_area(crate::campaign::INITIAL_HOME.into(), 0.)
                .unwrap();
            assert_eq!(h.state.job_choice_blocker(Job::RedMage), None);
            assert!(send(&mut h, Command::SelectJob(Job::RedMage)));
            assert_eq!(h.state.bard_modifiers(Recipient::Player).haste, haste);
            assert_eq!(h.state.magic.mana, 0, "changing jobs must not grant MP");
            let definition = h.state.real_magic.definition(Spell::Cure);
            assert!(send(&mut h, Command::Rest));
            for _ in 0..3600 {
                if h.state.magic.mana >= definition.mp {
                    break;
                }
                step(&mut h, 1);
            }
            assert!(h.state.magic.mana >= definition.mp);
            // A rest that filled everything has ended itself.
            if h.state.health.resting.is_some() {
                assert!(send(&mut h, Command::Rest));
            }
            // Qualified injury seed; MP came from actual paid rest pulses.
            let mut cp = h.checkpoint();
            {
                let cp = cp.data_mut();
                cp.health.hp = cp.health.hp.saturating_sub(70);
            }
            h.restore(cp.clone()).unwrap();
            // The song's own pause after casting may outlast the rest.
            while h.state.after_cast() {
                step(&mut h, 1);
            }
            assert_eq!(h.state.real_spell_blocker_for(Spell::Cure, None), None);
            let hp = h.state.health.hp;
            let mp = h.state.magic.mana;
            assert!(send(
                &mut h,
                Command::CastFriendly {
                    spell: Spell::Cure,
                    member: None
                }
            ));
            assert_eq!(h.state.magic.mana, mp - definition.mp);
            let row = h
                .state
                .bard_tempo
                .receipt(Channel::PlayerSpell(Spell::Cure))
                .unwrap();
            assert_eq!(row.base_paid, u32::from(definition.recast_ticks));
            assert_eq!(row.march, haste);
            let before = h.checkpoint();
            assert!(!send(
                &mut h,
                Command::CastFriendly {
                    spell: Spell::Cure,
                    member: None
                }
            ));
            assert_eq!(
                h.checkpoint(),
                before,
                "busy/recast refusal must not repay or replace the receipt"
            );
            step(&mut h, 17);
            assert_eq!(
                h.state.real_magic.remaining(Spell::Cure),
                definition.recast_ticks - 17
            );
            h.restore(h.checkpoint()).unwrap();
            if interrupt {
                assert!(send(
                    &mut h,
                    Command::Input {
                        movement: Vec2::X,
                        yaw: 0.
                    }
                ));
                assert!(h.state.real_magic.cast().is_none());
                assert!(send(
                    &mut h,
                    Command::Input {
                        movement: Vec2::ZERO,
                        yaw: 0.
                    }
                ));
                assert_eq!(h.state.health.hp, hp);
            } else {
                while h.state.real_magic.cast().is_some() {
                    step(&mut h, 1);
                }
                assert!(h.state.health.hp > hp);
            }
            assert_eq!(
                h.state.magic.mana,
                mp - if interrupt { 0 } else { definition.mp },
                "one payment, returned by an interruption"
            );
            let raw = h.state.real_magic.remaining(Spell::Cure);
            let effective = h.state.effective_spell_recast(Spell::Cure);
            if interrupt {
                assert_eq!((raw, effective), (0, 0), "ready again");
                step(&mut h, 1);
            } else {
                assert!(effective < raw);
                step(&mut h, effective);
            }
            assert_eq!(h.state.real_magic.remaining(Spell::Cure), 0);
            assert!(h
                .state
                .bard_tempo
                .receipt(Channel::PlayerSpell(Spell::Cure))
                .is_none());
            h.preflight_restore(h.checkpoint()).unwrap();
        }
    }
    #[test]
    fn bard_tempo_paid_warp_candidate_discards_player_recovery_with_its_round() {
        use crate::{bard_tempo::Channel, inventory::Item};
        let mut home = fixture(75, true);
        assert!(home.state.bard_tempo.adopted());
        home.state
            .item_use
            .adopt(home.state.career, home.state.stars.enabled())
            .unwrap();
        assert!(home.state.inventory.add(Item::InstantWarp, 1));
        learn(&mut home, 419);
        cast(&mut home, 419, BardTarget::Party);
        finish(&mut home);
        let mut h = field_from(home, true);
        assert!(send(&mut h, Command::SelectTarget(Some(0x0107c006))));
        assert!(send(&mut h, Command::Engage));
        assert!(send(&mut h, Command::SetAutoAttack(false)));
        assert!(send(&mut h, Command::Attack));
        let paid = h.state.bard_tempo.receipt(Channel::PlayerMelee).unwrap();
        assert!(send(&mut h, Command::UseInstantWarp));
        assert!(h.state.practice.unwrap().player_swing.is_none());
        assert_eq!(h.state.bard_tempo.receipt(Channel::PlayerMelee), Some(paid));
        // Isolate the actual admitted item's ready boundary while retaining
        // another valid paid producer. This is a staged checkpoint regression,
        // not a claim of ordinary simultaneous full-world clock advancement.
        for _ in 0..crate::item_use::WARP_TICKS {
            h.state.item_use.tick(false);
        }
        h.preflight_restore(h.checkpoint()).unwrap();
        let live = h.checkpoint();
        let next = h
            .paid_warp_checkpoint(h.state.item_use.ready().unwrap())
            .unwrap();
        assert_eq!(
            h.checkpoint(),
            live,
            "staging must not publish payment/departure"
        );
        assert!(next.practice.is_none());
        assert!(next.bard_tempo.adopted());
        assert!(next.bard_tempo.receipt(Channel::PlayerMelee).is_none());
        assert_eq!(next.inventory.count(Item::InstantWarp), 0);
        assert_eq!(next.real_magic, live.real_magic);
        h.restore(next.clone()).unwrap();
    }
    #[test]
    fn bard_tempo_defeat_and_home_recovery_retire_only_the_discarded_player_payment() {
        use crate::bard_tempo::Channel;
        let mut home = fixture(40, true);
        assert!(home.state.bard_tempo.adopted());
        learn(&mut home, 419);
        cast(&mut home, 419, BardTarget::Party);
        finish(&mut home);
        let mut h = field_from(home, true);
        assert!(send(&mut h, Command::SelectTarget(Some(0x0107c006))));
        assert!(send(&mut h, Command::Engage));
        assert!(send(&mut h, Command::SetAutoAttack(false)));
        assert!(send(&mut h, Command::Attack));
        assert!(h.state.bard_tempo.receipt(Channel::PlayerMelee).is_some());
        // The actual damage adapter and next full frame exercise defeat. This
        // isolates lethal contact from the separately tested native hit roll;
        // it is not a claim that this authored enemy landed an ordinary hit.
        let hp = h.state.health.hp;
        assert_eq!(hurt_player(&mut h.state, u16::MAX), hp);
        step(&mut h, 1);
        assert_eq!(h.state.health.hp, 0);
        assert_eq!(
            h.state.practice.unwrap().outcome,
            crate::practice::Outcome::Lost
        );
        assert!(h.state.bard_tempo.receipt(Channel::PlayerMelee).is_none());
        assert_eq!(h.state.bard_modifiers(Recipient::Player).haste, 0);
        h.restore(h.checkpoint()).unwrap();
        assert!(send(&mut h, Command::Respawn));
        let dead = h.checkpoint();
        let recovered = h.recovered_checkpoint().unwrap();
        assert_eq!(h.checkpoint(), dead, "home recovery must remain staged");
        assert!(recovered.practice.is_none());
        assert!(recovered.bard_tempo.adopted());
        assert!(recovered.bard_tempo.receipt(Channel::PlayerMelee).is_none());
        h.restore(recovered.clone()).unwrap();
        assert_eq!(h.state.health.hp, h.state.resource_caps().hp);
    }
    #[test]
    fn bard_authority_learning_and_rejected_sources_are_atomic_without_skill_or_resource_grants() {
        let mut h = fixture(1, false);
        let hp = h.state.health;
        let mana = h.state.magic;
        let raw = h.state.bard_knowledge.raw(Skill::Singing);
        assert!(!send(&mut h, Command::AdoptBard));
        assert!(!send(&mut h, Command::LearnBardSong(song(389))));
        learn(&mut h, 389);
        let scroll = crate::bard_items::scroll(song(389)).unwrap();
        assert!(h.state.inventory.add(scroll, 1));
        let bag = h.state.inventory;
        assert!(!send(&mut h, Command::LearnBardSong(song(389))));
        assert_eq!(h.state.inventory, bag);
        let high = crate::bard_items::scroll(song(465)).unwrap();
        assert!(h.state.inventory.add(high, 1));
        let bag = h.state.inventory;
        assert!(!send(&mut h, Command::LearnBardSong(song(465))));
        assert_eq!(h.state.inventory, bag);
        assert_eq!(h.state.health, hp);
        assert_eq!(h.state.magic, mana);
        assert_eq!(h.state.bard_knowledge.raw(Skill::Singing), raw);
        // Bard is admitted by its row; this fixture still refuses the new
        // selection (catalog policy set or job-station location).
        assert!(crate::job_access::enabled(Job::Bard));
        assert!(h.state.job_choice_blocker(Job::Bard).is_some());
        assert!(!send(&mut h, Command::SelectJob(Job::Bard)));
    }
    #[test]
    fn bard_authority_singing_suspends_real_autoattack_and_restores_before_resuming_melee() {
        for cold_restore in [false, true] {
            let mut h = field_fixture(40, false);
            learn(&mut h, 378);
            assert!(send(&mut h, Command::SelectTarget(Some(0x01064007))));
            assert_eq!(h.state.engage_blocker(), None);
            assert!(send(&mut h, Command::Engage));
            let opponent = h.state.practice.unwrap().opponent;
            assert_eq!(h.state.auto_attack, Some(opponent));
            let enemy_hp = h.state.practice.unwrap().enemy_hp;
            let singer_hp = h.state.health.hp;
            cast(&mut h, 378, BardTarget::Party);
            assert_eq!(h.state.action_blocker(Action::Strike), Some("Singing"));
            assert!(!send(&mut h, Command::Attack));
            // Actual unpaused combat ticks may hit the singer, but cannot schedule
            // or resolve a player weapon swing. Restore a mid-song combat save.
            step(&mut h, 90);
            assert!(h.state.bard_runtime.pending(Source::Player).is_some());
            assert!(h.state.practice.unwrap().player_swing.is_none());
            assert_eq!(h.state.practice.unwrap().enemy_hp, enemy_hp);
            let cp = h.checkpoint();
            if cold_restore {
                h.restore(cp.clone()).unwrap();
                // Autoattack is session input, not durable progress. Continue
                // requires fresh intent after the saved song has finished.
                assert_eq!(h.state.auto_attack, None);
            } else {
                h.preflight_restore(cp.clone()).unwrap();
                assert_eq!(h.state.auto_attack, Some(opponent));
            }
            while h.state.bard_runtime.pending(Source::Player).is_some() {
                step(&mut h, 1);
                assert!(h.state.practice.unwrap().player_swing.is_none());
                assert_eq!(h.state.practice.unwrap().enemy_hp, enemy_hp);
            }
            assert!(
                h.state.health.hp < singer_hp,
                "real incoming hits must not interrupt singing"
            );
            assert_eq!(h.state.bard_knowledge.raw(Skill::Singing), 1);
            if cold_restore {
                assert!(send(&mut h, Command::SetAutoAttack(true)));
            }
            assert_eq!(h.state.auto_attack, Some(opponent));
            step(&mut h, 1);
            assert!(h.state.practice.unwrap().player_swing.is_some());
            let cp = h.checkpoint();
            h.restore(cp.clone()).unwrap();
        }
    }
    #[test]
    fn bard_authority_restore_refuses_unsupported_work_but_preserves_inert_paid_history() {
        let mut h = field_fixture(75, true);
        learn(&mut h, 368);
        let world = scene(&h.state);
        let q = music::quote(song(368), capture(&h.state, song(368)).unwrap()).unwrap();
        let mut cp = h.checkpoint();
        let key = cp
            .bard_effects
            .ensure_key(Target::Enemy(0x01064007), world)
            .unwrap();
        assert!(cp
            .bard_runtime
            .begin(Source::Player, world, q, Aim::Hostile(key))
            .unwrap());
        assert!(h
            .restore(cp.clone())
            .unwrap_err()
            .contains("Saved Bard work cannot resume"));
        assert!(h.state.bard_runtime.pending(Source::Player).is_none());
        assert!(cp.bard_runtime.interrupt(Source::Player));
        // Valid empty life keys need no active consumer.
        h.restore(cp.clone()).unwrap();
        assert_eq!(
            h.state.bard_runtime.song_recast(Source::Player, song(368)),
            0
        );
        let baseline = h.checkpoint();
        let origin = music::Origin {
            source: Source::Player,
            serial: 50,
        };
        cp = baseline.clone();
        cp.bard_tempo = Default::default();
        let march = music::quote(song(419), capture(&h.state, song(419)).unwrap()).unwrap();
        cp.bard_effects
            .apply_beneficial(BuffTarget::Friendly(Recipient::Player), origin, march)
            .unwrap();
        assert!(h
            .restore(cp.clone())
            .unwrap_err()
            .contains("Saved Bard effect cannot resume"));
        for id in [368, 421] {
            cp = baseline.clone();
            let harmful = music::quote(song(id), capture(&h.state, song(id)).unwrap()).unwrap();
            cp.bard_effects
                .apply_hostile(key, origin, harmful, 1)
                .unwrap();
            assert!(h
                .restore(cp.clone())
                .unwrap_err()
                .contains("Saved hostile or recovery Bard effect"));
        }
        cp = baseline.clone();
        let paeon = music::quote(song(378), capture(&h.state, song(378)).unwrap()).unwrap();
        cp.bard_effects
            .apply_beneficial(
                BuffTarget::Enemy(key),
                music::Origin {
                    source: Source::Enemy(key),
                    serial: 1,
                },
                paeon,
            )
            .unwrap();
        assert!(h
            .restore(cp.clone())
            .unwrap_err()
            .contains("Saved native Bard effect"));
        cp = baseline.clone();
        cp.bard_runtime.bind_enemy(key).unwrap();
        assert!(cp
            .bard_runtime
            .begin(Source::Enemy(key), world, paeon, Aim::EnemyParty)
            .unwrap());
        assert!(h
            .restore(cp.clone())
            .unwrap_err()
            .contains("Saved native Bard work"));
        cp = baseline.clone();
        cp.bard_runtime.bind_enemy(key).unwrap();
        assert!(cp
            .bard_runtime
            .use_ability(
                Source::Enemy(key),
                Ability::SoulVoice,
                capture(&h.state, song(378)).unwrap(),
                0
            )
            .unwrap());
        assert!(h
            .restore(cp.clone())
            .unwrap_err()
            .contains("Saved native Bard work"));
        cp = baseline.clone();
        let hymn = music::quote(song(464), capture(&h.state, song(464)).unwrap()).unwrap();
        cp.bard_effects
            .apply_beneficial(BuffTarget::Friendly(Recipient::Player), origin, hymn)
            .unwrap();
        cp.bard_effects.on_friendly_ko(Recipient::Player);
        assert!(cp.bard_effects.recovery(Recipient::Player).is_some());
        assert!(h
            .restore(cp.clone())
            .unwrap_err()
            .contains("Saved hostile or recovery Bard effect"));
        assert_eq!(h.checkpoint(), baseline);
    }
    #[test]
    fn bard_authority_retained_scalar_buff_requires_actual_shared_consumers() {
        // A scalar buff needs its real shared consumers even on a valid record.
        let origin = music::Origin {
            source: Source::Player,
            serial: 50,
        };
        let mut resource_only = fixture(40, false);
        let mut cp = resource_only.checkpoint();
        let minne =
            music::quote(song(389), capture(&resource_only.state, song(389)).unwrap()).unwrap();
        cp.bard_effects
            .apply_beneficial(BuffTarget::Friendly(Recipient::Player), origin, minne)
            .unwrap();
        assert!(resource_only
            .restore(cp.clone())
            .unwrap_err()
            .contains("Saved Bard effect cannot resume"));
    }
    #[test]
    fn bard_authority_binary_shop_needs_its_content_and_refuses_duplicate_bard_holdings() {
        use crate::inventory::Item;
        let mut h = fixture_config(40, false, true, false);
        assert!(h.state.wallet.credit(100));
        let actor = 0x010e6061;
        let buy = Command::BuyShop {
            actor,
            item: Item::Cornette,
            count: 1,
        };
        // A level-40 Bard main at Endracion first earns the authored Paper
        // Knife quest piece (22K); the next interaction opens conversation.
        assert!(send(&mut h, Command::Interact));
        assert!(h
            .state
            .bard_rewards
            .claimed(crate::artifact_chains::Piece::Weapon));
        assert_eq!(h.state.inventory.count(Item::PaperKnife), 1);
        assert!(send(&mut h, Command::Interact));
        assert!(send(&mut h, Command::OpenShop(actor)));
        // The policy follows the job; no command of its own is needed.
        assert!(h.state.bard_knowledge.adopted());
        h.state.bard_available = false;
        assert!(!send(&mut h, buy));
        assert_eq!(h.state.wallet.gil(), 100);
        assert_eq!(h.state.inventory.count(Item::Cornette), 0);
        h.state.bard_available = true;
        assert!(send(&mut h, buy));
        assert_eq!(h.state.wallet.gil(), 90);
        assert_eq!(h.state.inventory.count(Item::Cornette), 1);
        let artifact = Command::BuyShop {
            actor,
            item: Item::ChoralRoundlet,
            count: 1,
        };
        assert!(send(&mut h, artifact));
        assert_eq!(h.state.wallet.gil(), 70);
        assert!(send(&mut h, Command::CloseShop));
        // Domain storage setup isolates the ordinary purchase's cross-container
        // rare guard; this is not a walk to the home storage service.
        assert!(h
            .state
            .storage
            .transfer(&mut h.state.inventory, Item::ChoralRoundlet, 1, 1, true));
        assert!(send(&mut h, Command::Interact));
        assert!(send(&mut h, Command::OpenShop(actor)));
        let before = h.checkpoint();
        assert!(!send(&mut h, artifact));
        assert_eq!(h.checkpoint(), before);
        assert_eq!(h.state.storage.count(Item::ChoralRoundlet), 1);
        assert!(send(&mut h, Command::CloseShop));
        let cp = h.checkpoint();
        h.restore(cp.clone()).unwrap();
    }
    #[test]
    fn bard_authority_item_panel_and_commands_share_scroll_and_instrument_eligibility() {
        let mut h = fixture(40, false);
        let scroll = crate::bard_items::scroll(song(378)).unwrap();
        assert!(h.state.inventory.add(scroll, 1));
        assert_eq!(h.state.item_use_blocker(scroll), None);
        assert_eq!(
            item_use_command(scroll),
            Some(Command::LearnBardSong(song(378)))
        );
        assert!(send(&mut h, item_use_command(scroll).unwrap()));
        assert!(h.state.inventory.add(scroll, 1));
        assert_eq!(h.state.item_use_blocker(scroll), Some("Already learned"));
        let before = h.state.inventory;
        assert!(!send(&mut h, item_use_command(scroll).unwrap()));
        assert_eq!(h.state.inventory, before);
        let instrument = crate::inventory::Item::Cornette;
        assert!(h.state.inventory.add(instrument, 1));
        assert_eq!(h.state.item_use_blocker(instrument), None);
        assert!(send(&mut h, item_use_command(instrument).unwrap()));
        assert_eq!(h.state.inventory.equipped(Slot::Range), Some(instrument));
        assert_eq!(
            h.state.item_use_blocker(instrument),
            Some("Already equipped")
        );
        assert!(send(
            &mut h,
            Command::EquipSlot {
                slot: Slot::Range,
                item: None
            }
        ));
        h.state.bard_available = false;
        assert!(h.state.item_use_blocker(instrument).is_some());
        assert!(h.state.item_use_blocker(scroll).is_some());
        assert!(!send(
            &mut h,
            Command::EquipSlot {
                slot: Slot::Range,
                item: Some(instrument)
            }
        ));
        assert_eq!(h.state.inventory.equipped(Slot::Range), None);
    }
    #[test]
    fn bard_authority_actual_paeon_is_paid_paused_released_once_and_heals_on_its_real_phase() {
        let mut h = fixture(5, false);
        learn(&mut h, 378);
        h.state.health.hp = 50;
        cast(&mut h, 378, BardTarget::Party);
        let pending = h.state.bard_runtime.pending(Source::Player).unwrap();
        assert_eq!(h.state.magic.mana, 0);
        assert_eq!(h.state.tactical.amount(), 0);
        assert!(!send(
            &mut h,
            Command::CastBardSong {
                song: song(378),
                target: BardTarget::Party
            }
        ));
        assert!(send(&mut h, Command::TogglePause));
        step(&mut h, 90);
        assert_eq!(h.state.bard_runtime.pending(Source::Player), Some(pending));
        assert!(send(&mut h, Command::TogglePause));
        finish(&mut h);
        assert_eq!(h.state.health.hp, 50);
        assert_eq!(h.state.bard_knowledge.raw(Skill::Singing), 1);
        step(&mut h, 179);
        assert_eq!(h.state.health.hp, 50);
        step(&mut h, 1);
        assert_eq!(h.state.health.hp, 51);
        step(&mut h, 180);
        assert_eq!(h.state.health.hp, 52);
        assert_eq!(h.state.bard_knowledge.raw(Skill::Singing), 1);
        let cp = h.checkpoint();
        h.restore(cp.clone()).unwrap();
        step(&mut h, 180);
        assert_eq!(h.state.health.hp, 53);
    }
    #[test]
    fn bard_authority_movement_silence_and_ko_cancel_without_refund_but_hp_damage_does_not() {
        let mut h = fixture(10, false);
        learn(&mut h, 378);
        cast(&mut h, 378, BardTarget::Party);
        step(&mut h, 12);
        h.state.health.hp -= 10;
        step(&mut h, 1);
        assert!(h.state.bard_runtime.pending(Source::Player).is_some());
        assert!(send(
            &mut h,
            Command::Input {
                movement: Vec2::X,
                yaw: 0.
            }
        ));
        step(&mut h, 1);
        assert!(h.state.bard_runtime.pending(Source::Player).is_none());
        assert_eq!(
            h.state.bard_runtime.song_recast(Source::Player, song(378)),
            0
        );
        assert_eq!(h.state.bard_knowledge.raw(Skill::Singing), 0);
        let mut h = fixture(10, false);
        learn(&mut h, 378);
        cast(&mut h, 378, BardTarget::Party);
        h.state.afflictions.adopt(h.state.career, true).unwrap();
        assert!(h
            .state
            .afflictions
            .apply(0, crate::friendly_afflictions::Effect::Silence, 600));
        step(&mut h, 1);
        assert!(h.state.bard_runtime.pending(Source::Player).is_none());
        assert_eq!(
            h.state.bard_runtime.song_recast(Source::Player, song(378)),
            0
        );
        let mut h = fixture(10, false);
        learn(&mut h, 378);
        assert!(send(&mut h, Command::UseBardAbility(Ability::SoulVoice)));
        cast(&mut h, 378, BardTarget::Party);
        h.state.health.hp = 0;
        step(&mut h, 1);
        assert!(h.state.bard_runtime.pending(Source::Player).is_none());
        assert_eq!(
            h.state
                .bard_runtime
                .ability_remaining(Source::Player, Ability::SoulVoice),
            0
        );
        assert!(h.state.shared_special_recast() > 0);
    }
    #[test]
    fn bard_authority_real_instruments_train_only_captured_skill_and_stat_families_modify_real_fighters(
    ) {
        let mut h = fixture(40, true);
        learn(&mut h, 394);
        learn(&mut h, 389);
        let cornette = crate::inventory::Item::decode(17344).unwrap();
        assert!(h.state.inventory.add(cornette, 1));
        assert!(send(
            &mut h,
            Command::EquipSlot {
                slot: Slot::Range,
                item: Some(cornette)
            }
        ));
        let before = crate::physical::player(&h.state);
        cast(&mut h, 394, BardTarget::Party);
        finish(&mut h);
        let minuet = crate::physical::player(&h.state);
        assert!(minuet.attack > before.attack);
        assert_eq!(minuet.defense, before.defense);
        assert_eq!(h.state.bard_knowledge.raw(Skill::Wind), 1);
        assert_eq!(h.state.bard_knowledge.raw(Skill::String), 0);
        cast(&mut h, 389, BardTarget::Party);
        finish(&mut h);
        let both = crate::physical::player(&h.state);
        assert!(both.defense > minuet.defense);
        assert_eq!(both.attack, minuet.attack);
        assert_eq!(h.state.bard_knowledge.raw(Skill::Singing), 2);
        assert_eq!(h.state.bard_knowledge.raw(Skill::Wind), 2);
    }
    #[test]
    fn bard_authority_pianissimo_samples_real_recipient_at_release_and_no_effect_does_not_train() {
        let mut h = fixture(45, false);
        learn(&mut h, 378);
        let m = Member::SanDoriaHealer;
        h.state.career.recruit_companion(m).unwrap();
        h.state.career.invite_companion(m).unwrap();
        h.state.party_battle = crate::party_battle::State::adopt(h.state.career).unwrap();
        h.state
            .party_battle
            .set_order(crate::party_battle::Order::Hold);
        step(&mut h, 1);
        assert!(h.state.party_battle.actor(m).placed);
        assert!(send(&mut h, Command::UseBardAbility(Ability::Pianissimo)));
        cast(&mut h, 378, BardTarget::Friendly(Recipient::Companion(m)));
        let pending = h.state.bard_runtime.pending(Source::Player).unwrap();
        assert_eq!(pending.quote.casting, 480);
        assert_eq!(pending.aim, Aim::Friendly(Recipient::Companion(m)));
        assert_eq!(
            h.state
                .bard_runtime
                .ability_remaining(Source::Player, Ability::Pianissimo),
            0
        );
        // A real scene-unplacement between acceptance and release must not be
        // repaired by a captured AoE list. Test the release adapter directly;
        // the ordinary party motor would place the companion on the next frame.
        for _ in 0..pending.remaining - 1 {
            h.state.bard_runtime.tick();
        }
        h.state.party_battle.arrive();
        tick(&mut h.state, true).unwrap();
        assert_eq!(h.state.bard_knowledge.raw(Skill::Singing), 0);
        assert_eq!(
            h.state.bard_effects.modifiers(Recipient::Player),
            Default::default()
        );
        assert!(h.state.bard_runtime.song_recast(Source::Player, song(378)) > 0);
    }
    #[test]
    fn bard_authority_ballad_restores_actual_companion_mp_and_no_player_native_mp() {
        let mut h = fixture(25, false);
        learn(&mut h, 386);
        let m = Member::SanDoriaHealer;
        h.state.career.recruit_companion(m).unwrap();
        h.state.career.invite_companion(m).unwrap();
        h.state.party_battle = crate::party_battle::State::adopt(h.state.career).unwrap();
        h.state
            .party_battle
            .set_order(crate::party_battle::Order::Hold);
        step(&mut h, 1);
        h.state.party_battle.drain_mp(m, 10);
        let before = h.state.party_battle.actor(m).mp;
        cast(&mut h, 386, BardTarget::Party);
        finish(&mut h);
        assert_eq!(h.state.party_battle.actor(m).mp, before);
        step(&mut h, 180);
        assert_eq!(h.state.party_battle.actor(m).mp, before + 1);
        assert_eq!(h.state.magic.mana, 0);
    }
    #[test]
    fn bard_authority_native_equipment_hp_attributes_and_skills_apply_once_without_healing() {
        let mut h = fixture(75, true);
        let hp = h.state.health.hp;
        let cap = h.state.resource_caps().hp;
        let attrs = h.state.player_attributes();
        for row in crate::bard_gear::ARTIFACTS {
            let item = crate::inventory::Item::decode(u32::from(row.native)).unwrap();
            assert!(h.state.inventory.add(item, 1));
            assert!(send(
                &mut h,
                Command::EquipSlot {
                    slot: row.piece.slot(),
                    item: Some(item)
                }
            ));
        }
        assert_eq!(h.state.health.hp, hp);
        assert_eq!(h.state.resource_caps().hp, cap + 60);
        assert_eq!(h.state.inventory.loadout.defense(), 105);
        let after = h.state.player_attributes();
        assert_eq!(after.0[6], attrs.0[6] + 6);
        assert_eq!(after.0[3], attrs.0[3] + 5);
        assert_eq!(
            crate::melee_skills::weapon(h.state.inventory),
            crate::melee_skills::Skill::Dagger
        );
        let c = capture(&h.state, song(378)).unwrap();
        assert_eq!(c.singing, 5);
        assert_eq!(c.instrument_skill, 0);
        assert_eq!(h.state.bard_knowledge.raw(Skill::Singing), 0);
        let cp = h.checkpoint();
        assert_eq!(checkpoint_resource_caps(&cp), h.state.resource_caps());
        assert_eq!(
            crate::melee_skills::cap(Job::Bard, 75, crate::melee_skills::Skill::Sword),
            220
        );
        assert!(!crate::melee_skills::RANKS.contains(&"C-"));
        assert!(!h.state.puppetmaster_gear_effects.adopted());
        h.state.player_heal(9999);
        assert_eq!(h.state.health.hp, cap + 60);
        assert!(send(
            &mut h,
            Command::EquipSlot {
                slot: Slot::Feet,
                item: None
            }
        ));
        assert_eq!(h.state.health.hp, cap + 50);
        h.preflight_restore(h.checkpoint()).unwrap();
        assert!(send(
            &mut h,
            Command::EquipSlot {
                slot: Slot::Feet,
                item: Some(crate::inventory::Item::decode(14098).unwrap())
            }
        ));
        assert_eq!(h.state.health.hp, cap + 50, "re-equipping HP never heals");
    }
    #[test]
    fn bard_wire_intents_are_canonical_bounded_and_never_submit_stats_or_friendly_pets() {
        let s = song(378);
        for command in [
            Command::AdoptBard,
            Command::LearnBardSong(s),
            Command::CastBardSong {
                song: s,
                target: BardTarget::Party,
            },
            Command::CastBardSong {
                song: s,
                target: BardTarget::Friendly(Recipient::Companion(Member::SanDoriaMage)),
            },
            Command::CastBardSong {
                song: s,
                target: BardTarget::Hostile(Target::Enemy(17)),
            },
            Command::CastBardSong {
                song: s,
                target: BardTarget::Hostile(Target::Friendly(Recipient::HostilePet {
                    owner: 17,
                    generation: 3,
                })),
            },
            Command::UseBardAbility(Ability::SoulVoice),
            Command::SpendBardMerit(Merit::MadrigalEffect),
            Command::RespecBardMerits,
        ] {
            let r = Request {
                sequence: 7,
                command,
            };
            assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
        }
        let mut bad = Request {
            sequence: 1,
            command: Command::CastBardSong {
                song: s,
                target: BardTarget::Party,
            },
        }
        .encode()
        .unwrap();
        bad[28] = 1;
        assert!(Request::decode(&bad).is_err());
        bad[28] = 0;
        bad[22] = 0;
        assert!(Request::decode(&bad).is_err());
        let invalid = Command::CastBardSong {
            song: s,
            target: BardTarget::Friendly(Recipient::PlayerPet { generation: 1 }),
        };
        assert!(Request {
            sequence: 0,
            command: invalid
        }
        .encode()
        .is_err());
        let mut h = fixture(40, false);
        learn(&mut h, 368);
        let before = h.state.bard_runtime;
        assert!(!send(
            &mut h,
            Command::CastBardSong {
                song: song(368),
                target: BardTarget::Hostile(Target::Enemy(17))
            }
        ));
        assert_eq!(h.state.bard_runtime, before);
        assert!(crate::job_access::enabled(Job::Bard));
        assert_eq!(
            crate::jobs::Job::ROSTER
                .into_iter()
                .filter(|job| crate::job_access::enabled(*job))
                .count(),
            22
        );
    }

    /// Valeriano placed beside the analytical Southern San d'Oria fixture,
    /// as the predecessor Beastmaster supplier proof does.
    fn scroll_supplier() -> Authority {
        let mut h = fixture(75, true);
        let old = h.state.area.clone().unwrap();
        let mut actors = old.actors().to_vec();
        actors.push(Actor {
            id: crate::bard_items::SUPPLIER,
            source_row: 128,
            name: "Valeriano".into(),
            home: Vec3::new(2., 0., 0.),
            radius: 0.3,
            height: 1.8,
            role: Role::Interactable,
        });
        let area = Arc::new(Definition::new_with_spawn(old.binding(), actors, Vec3::ZERO).unwrap());
        h.state.npcs.push(crate::interaction::Npc {
            id: crate::bard_items::SUPPLIER,
            name: "Valeriano".into(),
            position: Vec3::new(2., 0., 0.),
            pages: Vec::new(),
        });
        h.state.area_combat = crate::area_combat::Population::new(&area);
        h.state.area_motion =
            crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
        h.state.area = Some(area);
        h.state.wallet = h.state.wallet.prepare();
        assert!(h.state.wallet.credit(100_000));
        h
    }
    #[test]
    fn bard_scroll_purchase_from_valeriano_then_actual_learning_and_atomic_refusals() {
        let mut h = scroll_supplier();
        let requiem = song(368); // Foe Requiem: an ordinary scroll-learned song
        let item = crate::bard_items::scroll(requiem).unwrap();
        let price = crate::bard_items::scroll_price(requiem);
        assert_eq!(h.state.bard_scroll_buy_blocker(requiem), None);
        let gil = h.state.wallet.gil();
        assert!(send(&mut h, Command::BuyBardScroll(requiem)));
        assert_eq!(h.state.wallet.gil(), gil - price);
        assert_eq!(h.state.inventory.count(item), 1);
        // A carried scroll refuses a second purchase unchanged.
        let carried = h.checkpoint();
        assert!(!send(&mut h, Command::BuyBardScroll(requiem)));
        assert_eq!(h.checkpoint(), carried);
        // The actual learning command consumes it.
        assert!(send(&mut h, Command::LearnBardSong(requiem)));
        assert_eq!(h.state.inventory.count(item), 0);
        assert!(h.state.bard_knowledge.knows(requiem));
        // Learned songs, merit songs, absent gil and absent supplier refuse.
        let learned = h.checkpoint();
        assert!(!send(&mut h, Command::BuyBardScroll(requiem)));
        assert_eq!(h.checkpoint(), learned);
        // Foe Sirvente (468) is a merit permission, never a purchasable scroll.
        let merit = song(468);
        assert_ne!(
            crate::bard_catalog::definition(merit).learning,
            crate::bard_catalog::Learning::Scroll
        );
        assert_eq!(
            h.state.bard_scroll_buy_blocker(merit),
            Some("This song is learned through merits, not a scroll")
        );
        let other = song(369);
        let mut poor = scroll_supplier();
        poor.state.wallet = Default::default();
        poor.state.wallet = poor.state.wallet.prepare();
        let before = poor.checkpoint();
        assert!(!send(&mut poor, Command::BuyBardScroll(other)));
        assert_eq!(poor.checkpoint(), before);
        let mut away = scroll_supplier();
        away.state.player.position = Vec3::new(60., 0., 60.);
        assert_eq!(
            away.state.bard_scroll_buy_blocker(other),
            Some("Speak with Valeriano in Southern San d'Oria")
        );
        // The intent round-trips on the wire.
        let request = Request {
            sequence: 9,
            command: Command::BuyBardScroll(other),
        };
        assert_eq!(
            Request::decode(&request.encode().unwrap()).unwrap(),
            request
        );
    }

    #[test]
    fn bard_basic_instrument_purchase_is_bounded_to_merchant_leads_and_atomic() {
        use crate::inventory::Item;
        let mut h = scroll_supplier();
        let gil = h.state.wallet.gil();
        assert!(send(&mut h, Command::BuyBardInstrument(Item::Flute)));
        assert_eq!(h.state.wallet.gil(), gil - 150);
        assert_eq!(h.state.inventory.count(Item::Flute), 1);
        // Stack-one instruments: a carried copy refuses unchanged.
        let carried = h.checkpoint();
        assert!(!send(&mut h, Command::BuyBardInstrument(Item::Flute)));
        assert_eq!(h.checkpoint(), carried);
        // Quest and crafted instruments are never stock.
        for item in [Item::SirenFlute, Item::AngelsFlute] {
            assert_eq!(
                h.state.bard_instrument_buy_blocker(item),
                Some("Valeriano does not stock this instrument")
            );
            let before = h.checkpoint();
            assert!(!send(&mut h, Command::BuyBardInstrument(item)));
            assert_eq!(h.checkpoint(), before);
        }
        let request = Request {
            sequence: 3,
            command: Command::BuyBardInstrument(Item::Gemshorn),
        };
        assert_eq!(
            Request::decode(&request.encode().unwrap()).unwrap(),
            request
        );
    }

    #[test]
    fn bard_preview_blockers_match_actual_ability_merit_and_respec_acceptance() {
        // A refused request may return Err (atomic) or Ok(false); both mean
        // not accepted and must leave the authority unchanged.
        fn attempt(h: &mut Authority, command: Command) -> bool {
            matches!(
                h.request(Request {
                    sequence: h.next_sequence(),
                    command,
                }),
                Ok(true)
            )
        }
        let mut h = fixture(75, true);
        for ability in crate::bard_music::Ability::ALL {
            let expected = h.state.bard_ability_blocker(ability).is_none();
            let before = h.checkpoint();
            let accepted = attempt(&mut h, Command::UseBardAbility(ability));
            assert_eq!(accepted, expected, "{ability:?}");
            if !accepted {
                assert_eq!(h.checkpoint(), before);
            }
        }
        for merit in Merit::ALL {
            let expected = h.state.bard_merit_blocker(merit).is_none();
            let before = h.checkpoint();
            let accepted = attempt(&mut h, Command::SpendBardMerit(merit));
            assert_eq!(accepted, expected, "{merit:?}");
            if !accepted {
                assert_eq!(h.checkpoint(), before);
            }
        }
        let expected = h.state.bard_merit_respec_blocker().is_none();
        let before = h.checkpoint();
        let accepted = attempt(&mut h, Command::RespecBardMerits);
        assert_eq!(accepted, expected);
        if !accepted {
            assert_eq!(h.checkpoint(), before);
        }
    }
}
