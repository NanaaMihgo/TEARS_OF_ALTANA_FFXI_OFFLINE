//! Captured paid Bard cast/ability clocks, independent of live authority state.
//! These channels grant no effects, resources, skills, knowledge or job access.
use crate::{
    bard_catalog::{self as catalog, Family, SongId, TargetKind},
    bard_music::{self as music, Ability, Aim, Capture, Key, Origin, Quote, Source},
    pets::{Recipient, Target},
};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/bard-runtime.txt");
pub const RECORD_SIZE: usize = 4096;
const CHANNEL_SIZE: usize = 1024;
const PENDING_AT: usize = 656;
const PENDING_SIZE: usize = 256;
const PLAYER_AT: usize = 80;
const ENEMY_AT: usize = PLAYER_AT + CHANNEL_SIZE;

pub fn identity() -> u64 {
    static ID: OnceLock<u64> = OnceLock::new();
    *ID.get_or_init(|| {
        crate::area::fingerprint(
            &[
                b"bard-runtime-independent-v1\0".as_slice(),
                SOURCE.as_bytes(),
                &music::identity().to_le_bytes(),
            ]
            .concat(),
        )
    })
}
pub fn validate_definition() -> Result<(), String> {
    music::validate_definition()?;
    if SOURCE.lines().collect::<Vec<_>>() != [
        "FFXI_BARD_RUNTIME 1",
        "record BRU1 revision1 fixed4096 zero-unadopted independent-not-live",
        "layout header32 enemy-key48 player1024 enemy1024 reserved1968",
        "channel songs78-times8 abilities4-times8 pending256 reserved112",
        "song-clock remaining-u16 paid-u16 relevant-merit-u8 haste-u8 nightingale-u8 reserved-zero",
        "policy song-clock exact-common-recast-proof starts-at-accepted-zero-MP-zero-TP no-refund",
        "ability-clock elapsed-u32 captured-rank-u8 cancelled-u8 paid-u8 reserved-zero",
        "ability SoulVoice main1 recast432000 window10800 shared-special-required-zero",
        "ability Pianissimo main45 recast900 window3600 consume-next-PartyArea-single-target no-halfcast",
        "ability Nightingale main75 merit-index5 ranks1-5 recast72000-minus9000-per-extra-rank window3600",
        "ability Troubadour main75 merit-index6 ranks1-5 recast72000-minus9000-per-extra-rank window3600",
        "pending origin40 world16 quote64 aim64 remaining-u16 once-only-ready monotonic-global-serial",
        "policy source-player-and-one-bound-enemy no-overwrite no-enemy-channel-inheritance no-serial-reset",
        "policy identity-full-Origin independent-merge-may-share-serial-across-distinct-sources allocate-above-both-maxima",
        "policy travel-cancels-player-pending-only KO-job-change-cancels-player-pending-and-windows keeps-paid-cooldowns",
        "policy captured-flags-stay-exact no-ordinary-HP-damage-interruption no-resource-or-effect-or-skill-grant",
    ] { return Err("Unknown Bard runtime policy".into()); }
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct SongClock {
    remaining: u16,
    paid: u16,
    merit: u8,
    haste: u8,
    nightingale: bool,
}
impl SongClock {
    fn from_quote(quote: Quote) -> Self {
        Self {
            remaining: quote.recast,
            paid: quote.recast,
            merit: relevant_merit(quote),
            haste: quote.capture.magic_haste,
            nightingale: quote.capture.nightingale,
        }
    }
    fn validate(self, song: SongId) -> Result<(), String> {
        if self == Self::default() {
            return Ok(());
        }
        if self.remaining == 0
            || self.remaining > self.paid
            || self.paid != music::recast_ticks(song, self.merit, self.haste, self.nightingale)?
        {
            return Err("Bard song clock differs from its captured paid policy".into());
        }
        Ok(())
    }
    fn matches(self, quote: Quote) -> bool {
        self.paid == quote.recast
            && self.merit == relevant_merit(quote)
            && self.haste == quote.capture.magic_haste
            && self.nightingale == quote.capture.nightingale
    }
    fn tick(&mut self) {
        self.remaining = self.remaining.saturating_sub(1);
        if self.remaining == 0 {
            *self = Self::default();
        }
    }
}
fn relevant_merit(quote: Quote) -> u8 {
    if !quote.capture.main_bard || quote.capture.level < 75 {
        return 0;
    }
    match catalog::definition(quote.song).family {
        Family::Lullaby => quote.capture.ranks[0],
        Family::Finale => quote.capture.ranks[1],
        _ => 0,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct AbilityClock {
    elapsed: u32,
    rank: u8,
    cancelled: bool,
    paid: bool,
}
fn ability_policy(ability: Ability, rank: u8) -> Result<(u32, u16), String> {
    match ability {
        Ability::SoulVoice if rank == 0 => Ok((432_000, 10_800)),
        Ability::Pianissimo if rank == 0 => Ok((900, 3600)),
        Ability::Nightingale | Ability::Troubadour if (1..=5).contains(&rank) => {
            Ok((72_000 - 9000 * u32::from(rank - 1), 3600))
        }
        _ => Err("Invalid captured Bard ability rank".into()),
    }
}
impl AbilityClock {
    fn recast(self, ability: Ability) -> u32 {
        if !self.paid {
            return 0;
        }
        ability_policy(ability, self.rank)
            .map_or(0, |(recast, _)| recast.saturating_sub(self.elapsed))
    }
    fn remaining(self, ability: Ability) -> u16 {
        if !self.paid || self.cancelled {
            return 0;
        }
        ability_policy(ability, self.rank).map_or(0, |(_, window)| {
            u32::from(window).saturating_sub(self.elapsed) as u16
        })
    }
    fn validate(self, ability: Ability) -> Result<(), String> {
        if !self.paid {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Unpaid Bard ability clock".into())
            };
        }
        let (recast, window) = ability_policy(ability, self.rank)?;
        let end = if self.cancelled {
            recast
        } else {
            recast.max(u32::from(window))
        };
        if self.elapsed >= end {
            return Err("Exhausted Bard ability clock is noncanonical".into());
        }
        Ok(())
    }
    fn normalize(&mut self, ability: Ability) {
        if self.paid && self.recast(ability) == 0 && self.remaining(ability) == 0 {
            *self = Self::default();
        }
    }
    fn cancel_window(&mut self, ability: Ability) {
        if self.paid {
            self.cancelled = true;
            self.normalize(ability);
        }
    }
    fn tick(&mut self, ability: Ability) {
        if self.paid {
            self.elapsed += 1;
            self.normalize(ability);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pending {
    pub origin: Origin,
    pub world: (u64, u64),
    pub quote: Quote,
    pub aim: Aim,
    pub remaining: u16,
}
fn validate_aim(source: Source, world: (u64, u64), quote: Quote, aim: Aim) -> Result<(), String> {
    source.validate()?;
    aim.validate()?;
    if world.0 == 0 || world.1 == 0 {
        return Err("Bard cast requires its actual world binding".into());
    }
    if let Source::Enemy(key) = source {
        if (key.scene, key.population) != world {
            return Err("Bard enemy cast world differs from its life".into());
        }
    }
    let piano = quote.capture.pianissimo;
    let target = catalog::definition(quote.song).target;
    let valid = match (source, target, aim) {
        (Source::Player, TargetKind::PartyArea, Aim::Party) => !piano,
        (Source::Player, TargetKind::PartyArea, Aim::Friendly(_)) => piano,
        (Source::Player, TargetKind::FriendlySingle, Aim::Friendly(_)) => !piano,
        (Source::Enemy(_), TargetKind::PartyArea, Aim::EnemyParty) => !piano,
        (Source::Enemy(_), TargetKind::PartyArea, Aim::BeneficialEnemy(key)) => {
            piano && (key.scene, key.population) == world
        }
        (Source::Enemy(_), TargetKind::FriendlySingle, Aim::BeneficialEnemy(key)) => {
            !piano && (key.scene, key.population) == world
        }
        (Source::Player, TargetKind::EnemySingle | TargetKind::EnemyArea, Aim::Hostile(key)) => {
            !piano
                && (key.scene, key.population) == world
                && matches!(
                    key.target,
                    Target::Enemy(_) | Target::Friendly(Recipient::HostilePet { .. })
                )
        }
        (Source::Enemy(_), TargetKind::EnemySingle | TargetKind::EnemyArea, Aim::Hostile(key)) => {
            !piano
                && matches!(
                    key.target,
                    Target::Friendly(
                        Recipient::Player | Recipient::Companion(_) | Recipient::PlayerPet { .. }
                    )
                )
        }
        _ => false,
    };
    if !valid {
        return Err("Bard song aim differs from its source side or target family".into());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Channel {
    songs: [SongClock; 78],
    abilities: [AbilityClock; 4],
    pending: Option<Pending>,
}
impl Default for Channel {
    fn default() -> Self {
        Self {
            songs: [SongClock::default(); 78],
            abilities: [AbilityClock::default(); 4],
            pending: None,
        }
    }
}
impl Channel {
    fn validate(self, source: Source, last_serial: u64) -> Result<(), String> {
        for song in SongId::ALL {
            self.songs[song.index()].validate(song)?;
        }
        for ability in Ability::ALL {
            self.abilities[ability.index()].validate(ability)?;
        }
        if let Some(pending) = self.pending {
            pending.origin.validate()?;
            pending.quote.validate()?;
            validate_aim(source, pending.world, pending.quote, pending.aim)?;
            if pending.origin.source != source
                || pending.origin.serial > last_serial
                || pending.remaining > pending.quote.casting
            {
                return Err("Bard pending source, serial or casting extent differs".into());
            }
            let clock = self.songs[pending.quote.song.index()];
            let expected = pending
                .quote
                .recast
                .saturating_sub(pending.quote.casting - pending.remaining);
            if pending.remaining > 0 && clock.remaining != expected
                || pending.remaining == 0 && clock.remaining > expected
                || clock != SongClock::default() && !clock.matches(pending.quote)
            {
                return Err("Bard pending paid recast proof differs".into());
            }
        }
        Ok(())
    }
    fn tick(&mut self) {
        for song in &mut self.songs {
            song.tick();
        }
        for ability in Ability::ALL {
            self.abilities[ability.index()].tick(ability);
        }
        if let Some(pending) = &mut self.pending {
            pending.remaining = pending.remaining.saturating_sub(1);
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Runtime {
    adopted: bool,
    last_serial: u64,
    player: Channel,
    enemy_key: Option<Key>,
    enemy: Channel,
}
/// Equality-only character projection. Enemy state and serial allocation are
/// world/merge concerns and deliberately do not participate in this view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Character {
    adopted: bool,
    player: Channel,
}
impl Runtime {
    pub fn adopted(self) -> bool {
        self.adopted
    }
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn adopt(&mut self) -> bool {
        let changed = !self.adopted;
        self.adopted = true;
        changed
    }
    pub fn last_serial(self) -> u64 {
        self.last_serial
    }
    pub fn enemy_key(&self) -> Option<Key> {
        self.enemy_key
    }
    pub fn character(&self) -> Character {
        Character {
            adopted: self.adopted,
            player: self.player,
        }
    }
    fn channel(&self, source: Source) -> Option<&Channel> {
        match source {
            Source::Player if self.adopted => Some(&self.player),
            Source::Enemy(key) if self.adopted && self.enemy_key == Some(key) => Some(&self.enemy),
            _ => None,
        }
    }
    fn channel_mut(&mut self, source: Source) -> Option<&mut Channel> {
        match source {
            Source::Player if self.adopted => Some(&mut self.player),
            Source::Enemy(key) if self.adopted && self.enemy_key == Some(key) => {
                Some(&mut self.enemy)
            }
            _ => None,
        }
    }
    pub fn bind_enemy(&mut self, key: Key) -> Result<bool, String> {
        self.validate()?;
        Source::Enemy(key).validate()?;
        if !self.adopted {
            return Err("Adopt Bard runtime before binding a caster".into());
        }
        if let Some(current) = self.enemy_key {
            if current == key {
                return Ok(false);
            }
            return Err("Retire the exact previous Bard caster before another binding".into());
        }
        self.enemy_key = Some(key);
        Ok(true)
    }
    pub fn retire_enemy(&mut self, key: Key) -> Result<bool, String> {
        self.validate()?;
        Source::Enemy(key).validate()?;
        match self.enemy_key {
            None => Ok(false),
            Some(current) if current == key => {
                self.enemy_key = None;
                self.enemy = Channel::default();
                Ok(true)
            }
            _ => Err("Bard retirement differs from the bound caster life".into()),
        }
    }
    pub fn pending(&self, source: Source) -> Option<Pending> {
        self.channel(source).and_then(|c| c.pending)
    }
    /// The special ability's shorter wait (`crate::ability_wait::rest`).
    pub(crate) fn rest_special(&mut self, less: u32) {
        if let Some(channel) = self.channel_mut(Source::Player) {
            let clock = &mut channel.abilities[Ability::SoulVoice.index()];
            let mut recast = clock.recast(Ability::SoulVoice);
            let was = recast;
            crate::ability_wait::rest(&mut recast, 7200 * 60, less);
            clock.elapsed += was - recast;
        }
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        for a in [
            Ability::Pianissimo,
            Ability::Nightingale,
            Ability::Troubadour,
        ] {
            let Some(channel) = self.channel_mut(Source::Player) else {
                return;
            };
            let clock = &mut channel.abilities[a.index()];
            let recast = clock.recast(a);
            if recast > 1 && clock.remaining(a) == 0 {
                clock.elapsed += extra.min(recast - 1);
            }
        }
    }
    /// Worn haste and Fast Cast (`crate::ability_wait::tick_spells`).
    pub(crate) fn hasten_spells(&mut self, extra: u32) {
        let Some(channel) = self.channel_mut(Source::Player) else {
            return;
        };
        let singing = channel.pending.map(|p| p.quote.song.index());
        for (i, clock) in channel.songs.iter_mut().enumerate() {
            if singing != Some(i) {
                crate::ability_wait::cut(&mut clock.remaining, extra);
            }
        }
    }
    pub fn song_recast(&self, source: Source, song: SongId) -> u16 {
        self.channel(source)
            .map_or(0, |c| c.songs[song.index()].remaining)
    }
    pub fn ability_recast(&self, source: Source, ability: Ability) -> u32 {
        self.channel(source)
            .map_or(0, |c| c.abilities[ability.index()].recast(ability))
    }
    pub fn ability_remaining(&self, source: Source, ability: Ability) -> u16 {
        self.channel(source)
            .map_or(0, |c| c.abilities[ability.index()].remaining(ability))
    }
    pub fn flags(&self, source: Source, song: SongId) -> (bool, bool, bool, bool) {
        (
            self.ability_remaining(source, Ability::SoulVoice) > 0,
            self.ability_remaining(source, Ability::Nightingale) > 0,
            self.ability_remaining(source, Ability::Troubadour) > 0,
            self.ability_remaining(source, Ability::Pianissimo) > 0
                && catalog::definition(song).target == TargetKind::PartyArea,
        )
    }
    pub fn begin(
        &mut self,
        source: Source,
        world: (u64, u64),
        quote: Quote,
        aim: Aim,
    ) -> Result<bool, String> {
        self.validate()?;
        quote.validate()?;
        validate_aim(source, world, quote, aim)?;
        let channel = self
            .channel(source)
            .ok_or("Bard cast source is not adopted/bound")?;
        if self.flags(source, quote.song)
            != (
                quote.capture.soul_voice,
                quote.capture.nightingale,
                quote.capture.troubadour,
                quote.capture.pianissimo,
            )
        {
            return Err("Bard quote flags differ from actual active ability windows".into());
        }
        if channel.pending.is_some() || channel.songs[quote.song.index()].remaining > 0 {
            return Ok(false);
        }
        let serial = self
            .last_serial
            .checked_add(1)
            .ok_or("Bard cast serial exhausted")?;
        let mut next = *self;
        next.last_serial = serial;
        let channel = next.channel_mut(source).unwrap();
        channel.songs[quote.song.index()] = SongClock::from_quote(quote);
        channel.pending = Some(Pending {
            origin: Origin { source, serial },
            world,
            quote,
            aim,
            remaining: quote.casting,
        });
        if quote.capture.pianissimo {
            channel.abilities[Ability::Pianissimo.index()].cancel_window(Ability::Pianissimo);
        }
        next.validate()?;
        *self = next;
        Ok(true)
    }
    pub fn use_ability(
        &mut self,
        source: Source,
        ability: Ability,
        capture: Capture,
        shared_sp: u32,
    ) -> Result<bool, String> {
        self.validate()?;
        capture.validate()?;
        let channel = self
            .channel(source)
            .ok_or("Bard ability source is not adopted/bound")?;
        if !capture.main_bard {
            return Err("Bard abilities require the actual main Bard".into());
        }
        let rank = match ability {
            Ability::SoulVoice if capture.level >= 1 => 0,
            Ability::Pianissimo if capture.level >= 45 => 0,
            Ability::Nightingale if capture.level >= 75 && capture.ranks[5] > 0 => capture.ranks[5],
            Ability::Troubadour if capture.level >= 75 && capture.ranks[6] > 0 => capture.ranks[6],
            _ => {
                return Err(
                    "Bard ability lacks its natural level or earned merit permission".into(),
                )
            }
        };
        if channel.abilities[ability.index()].recast(ability) > 0
            || channel.abilities[ability.index()].remaining(ability) > 0
            || ability == Ability::SoulVoice && shared_sp > 0
        {
            return Ok(false);
        }
        let mut next = *self;
        next.channel_mut(source).unwrap().abilities[ability.index()] = AbilityClock {
            elapsed: 0,
            rank,
            cancelled: false,
            paid: true,
        };
        next.validate()?;
        *self = next;
        Ok(true)
    }
    /// The player's pending song sung `percent` on already.
    pub fn hurry(&mut self, percent: u32) {
        if let Some(p) = &mut self.player.pending {
            let clock = &mut self.player.songs[p.quote.song.index()];
            let ahead = (u32::from(p.remaining) * percent.min(90) / 100) as u16;
            if p.remaining > ahead && clock.remaining > ahead {
                p.remaining -= ahead;
                clock.remaining -= ahead;
            }
        }
    }
    /// Takes `ticks` off the player's recast of `song`.
    pub fn shorten_recast(&mut self, song: SongId, ticks: u16) {
        let clock = &mut self.player.songs[song.index()];
        clock.remaining = clock.remaining.saturating_sub(ticks);
        if clock.remaining == 0 {
            *clock = SongClock::default();
        }
    }
    pub fn take_ready(&mut self, source: Source) -> Result<Option<Pending>, String> {
        self.validate()?;
        let channel = self
            .channel_mut(source)
            .ok_or("Bard release source is not adopted/bound")?;
        if channel
            .pending
            .is_some_and(|pending| pending.remaining == 0)
        {
            Ok(channel.pending.take())
        } else {
            Ok(None)
        }
    }
    pub fn interrupt(&mut self, source: Source) -> bool {
        let Some(channel) = self.channel_mut(source) else {
            return false;
        };
        let Some(pending) = channel.pending.take() else {
            return false;
        };
        // The player's interrupted song is ready again; an enemy's stays paid.
        if source == Source::Player {
            channel.songs[pending.quote.song.index()] = SongClock::default();
        }
        true
    }
    pub fn tick(&mut self) {
        if self.adopted {
            self.player.tick();
            self.enemy.tick();
        }
    }
    pub fn depart_player(&mut self) {
        self.player.pending = None;
    }
    pub fn ko_or_job_change(&mut self) {
        self.depart_player();
        for ability in Ability::ALL {
            self.player.abilities[ability.index()].cancel_window(ability);
        }
    }
    pub fn with_player_from(&self, other: &Self) -> Self {
        Self {
            adopted: self.adopted || other.adopted,
            last_serial: self.last_serial.max(other.last_serial),
            player: other.player,
            enemy_key: self.enemy_key,
            enemy: self.enemy,
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        validate_definition()?;
        if !self.adopted {
            return if *self == Self::default() {
                Ok(())
            } else {
                Err("Unadopted Bard runtime contains paid state".into())
            };
        }
        self.player.validate(Source::Player, self.last_serial)?;
        if let Some(key) = self.enemy_key {
            Source::Enemy(key).validate()?;
            self.enemy.validate(Source::Enemy(key), self.last_serial)?;
        } else if self.enemy != Channel::default() {
            return Err("Bard enemy channel lacks its exact caster life".into());
        }
        Ok(())
    }
    pub fn encode(&self) -> [u8; RECORD_SIZE] {
        let mut bytes = [0; RECORD_SIZE];
        if !self.used() {
            return bytes;
        }
        bytes[..4].copy_from_slice(b"BRU1");
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        bytes[8..16].copy_from_slice(&identity().to_le_bytes());
        bytes[16..20].copy_from_slice(&u32::from(self.adopted).to_le_bytes());
        bytes[24..32].copy_from_slice(&self.last_serial.to_le_bytes());
        if let Some(key) = self.enemy_key {
            bytes[32..80].copy_from_slice(&key.encode().expect("private canonical Bard caster"));
        }
        encode_channel(&self.player, &mut bytes[PLAYER_AT..ENEMY_AT]);
        encode_channel(&self.enemy, &mut bytes[ENEMY_AT..ENEMY_AT + CHANNEL_SIZE]);
        bytes
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Unknown Bard runtime extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        if &bytes[..4] != b"BRU1"
            || get32(bytes, 4) != 1
            || get64(bytes, 8) != identity()
            || get32(bytes, 16) != 1
            || bytes[20..24]
                .iter()
                .chain(bytes[ENEMY_AT + CHANNEL_SIZE..].iter())
                .any(|b| *b != 0)
        {
            return Err("Unknown or noncanonical Bard runtime header".into());
        }
        let runtime = Self {
            adopted: true,
            last_serial: get64(bytes, 24),
            enemy_key: if bytes[32..80].iter().all(|b| *b == 0) {
                None
            } else {
                Some(Key::decode(&bytes[32..80])?)
            },
            player: decode_channel(&bytes[PLAYER_AT..ENEMY_AT])?,
            enemy: decode_channel(&bytes[ENEMY_AT..ENEMY_AT + CHANNEL_SIZE])?,
        };
        runtime.validate()?;
        if runtime.encode() != bytes {
            return Err("Noncanonical Bard runtime padding or flags".into());
        }
        Ok(runtime)
    }
}
fn encode_channel(channel: &Channel, bytes: &mut [u8]) {
    for (i, clock) in channel.songs.iter().enumerate() {
        let at = i * 8;
        bytes[at..at + 2].copy_from_slice(&clock.remaining.to_le_bytes());
        bytes[at + 2..at + 4].copy_from_slice(&clock.paid.to_le_bytes());
        bytes[at + 4] = clock.merit;
        bytes[at + 5] = clock.haste;
        bytes[at + 6] = u8::from(clock.nightingale);
    }
    for ability in Ability::ALL {
        let at = 624 + ability.index() * 8;
        let clock = channel.abilities[ability.index()];
        bytes[at..at + 4].copy_from_slice(&clock.elapsed.to_le_bytes());
        bytes[at + 4] = clock.rank;
        bytes[at + 5] = u8::from(clock.cancelled);
        bytes[at + 6] = u8::from(clock.paid);
    }
    if let Some(pending) = channel.pending {
        let bytes = &mut bytes[PENDING_AT..PENDING_AT + PENDING_SIZE];
        bytes[0] = 1;
        bytes[8..48].copy_from_slice(
            &pending
                .origin
                .encode()
                .expect("private canonical Bard origin"),
        );
        bytes[48..56].copy_from_slice(&pending.world.0.to_le_bytes());
        bytes[56..64].copy_from_slice(&pending.world.1.to_le_bytes());
        bytes[64..128].copy_from_slice(
            &pending
                .quote
                .encode()
                .expect("private canonical Bard quote"),
        );
        bytes[128..192].copy_from_slice(&pending.aim.encode().expect("private canonical Bard aim"));
        bytes[192..194].copy_from_slice(&pending.remaining.to_le_bytes());
    }
}
fn decode_channel(bytes: &[u8]) -> Result<Channel, String> {
    let mut channel = Channel::default();
    for (i, clock) in channel.songs.iter_mut().enumerate() {
        let at = i * 8;
        *clock = SongClock {
            remaining: get16(bytes, at),
            paid: get16(bytes, at + 2),
            merit: bytes[at + 4],
            haste: bytes[at + 5],
            nightingale: boolean(bytes[at + 6])?,
        };
    }
    for ability in Ability::ALL {
        let at = 624 + ability.index() * 8;
        channel.abilities[ability.index()] = AbilityClock {
            elapsed: get32(bytes, at),
            rank: bytes[at + 4],
            cancelled: boolean(bytes[at + 5])?,
            paid: boolean(bytes[at + 6])?,
        };
    }
    let pending = &bytes[PENDING_AT..PENDING_AT + PENDING_SIZE];
    channel.pending = match pending[0] {
        0 => None,
        1 => Some(Pending {
            origin: Origin::decode(&pending[8..48])?,
            world: (get64(pending, 48), get64(pending, 56)),
            quote: Quote::decode(&pending[64..128])?,
            aim: Aim::decode(&pending[128..192])?,
            remaining: get16(pending, 192),
        }),
        _ => return Err("Unknown Bard pending flag".into()),
    };
    Ok(channel)
}
fn boolean(value: u8) -> Result<bool, String> {
    match value {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("Unknown Bard runtime boolean".into()),
    }
}
fn get16(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
}
fn get32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}
fn get64(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;
    const WORLD: (u64, u64) = (11, 22);
    fn song(native: u16) -> SongId {
        SongId::new(native).unwrap()
    }
    fn capture() -> Capture {
        Capture {
            main_bard: true,
            level: 75,
            singing: 225,
            instrument_skill: 0,
            instrument: None,
            charisma: 75,
            ranks: [0; 9],
            magic_haste: 0,
            soul_voice: false,
            nightingale: false,
            troubadour: false,
            pianissimo: false,
        }
    }
    fn enemy(actor: u32, epoch: u64) -> Key {
        Key {
            target: Target::Enemy(actor),
            scene: WORLD.0,
            population: WORLD.1,
            epoch,
        }
    }
    fn player_life() -> Key {
        Key {
            target: Target::Friendly(Recipient::Player),
            scene: 0,
            population: 0,
            epoch: 1,
        }
    }
    fn quote(runtime: &Runtime, source: Source, native: u16, mut captured: Capture) -> Quote {
        let (sv, night, trouble, piano) = runtime.flags(source, song(native));
        captured.soul_voice = sv;
        captured.nightingale = night;
        captured.troubadour = trouble;
        captured.pianissimo = piano;
        music::quote(song(native), captured).unwrap()
    }
    fn adopted() -> Runtime {
        let mut r = Runtime::default();
        assert!(r.adopt());
        r
    }
    fn ticks(runtime: &mut Runtime, ticks: u32) {
        for _ in 0..ticks {
            runtime.tick();
        }
    }

    #[test]
    fn bard_runtime_paid_cast_ticks_ready_once_and_retains_full_capture_past_recast_expiry() {
        let mut runtime = Runtime::default();
        assert_eq!(runtime.encode(), [0; RECORD_SIZE]);
        assert_eq!(Runtime::decode(&runtime.encode()).unwrap(), runtime);
        let q = music::quote(song(368), capture()).unwrap();
        assert!(runtime
            .begin(Source::Player, WORLD, q, Aim::Hostile(enemy(100, 1)))
            .is_err());
        runtime.adopt();
        assert!(!runtime.adopt());
        assert!(runtime
            .begin(Source::Player, WORLD, q, Aim::Hostile(enemy(100, 1)))
            .unwrap());
        let paid = runtime;
        assert!(!runtime
            .begin(Source::Player, WORLD, q, Aim::Hostile(enemy(100, 1)))
            .unwrap());
        assert_eq!(
            runtime, paid,
            "duplicate admission has no debit/serial mutation"
        );
        assert!(runtime.take_ready(Source::Player).unwrap().is_none());
        assert_eq!(runtime, paid, "readiness query does not tick");
        ticks(&mut runtime, 17);
        let mut cold = Runtime::decode(&runtime.encode()).unwrap();
        assert_eq!(cold, runtime);
        ticks(&mut runtime, u32::from(q.casting) - 17);
        ticks(&mut cold, u32::from(q.casting) - 17);
        assert_eq!(cold, runtime);
        assert_eq!(runtime.pending(Source::Player).unwrap().remaining, 0);
        ticks(&mut runtime, u32::from(q.recast) + 7);
        assert_eq!(runtime.song_recast(Source::Player, q.song), 0);
        let mut cold = Runtime::decode(&runtime.encode()).unwrap();
        let ready = cold.take_ready(Source::Player).unwrap().unwrap();
        assert_eq!(ready.quote, q);
        assert_eq!(
            ready.origin,
            Origin {
                source: Source::Player,
                serial: 1
            }
        );
        assert_eq!(ready.world, WORLD);
        assert_eq!(ready.aim, Aim::Hostile(enemy(100, 1)));
        assert!(cold.take_ready(Source::Player).unwrap().is_none());
        assert_eq!(cold.last_serial(), 1);
        assert_eq!(Runtime::decode(&cold.encode()).unwrap(), cold);
    }

    #[test]
    fn bard_runtime_enemy_binding_is_exact_two_channels_are_independent_and_serial_never_rewinds() {
        let mut runtime = adopted();
        let first = enemy(100, 1);
        let second = enemy(101, 2);
        assert!(runtime.bind_enemy(first).unwrap());
        assert!(!runtime.bind_enemy(first).unwrap());
        let before = runtime;
        assert!(runtime.bind_enemy(second).is_err());
        assert!(runtime.retire_enemy(second).is_err());
        assert_eq!(runtime, before);
        let npc = Source::Enemy(first);
        let q = quote(&runtime, npc, 368, capture());
        assert!(runtime
            .begin(npc, WORLD, q, Aim::Hostile(player_life()))
            .unwrap());
        assert!(runtime
            .begin(Source::Player, WORLD, q, Aim::Hostile(first))
            .unwrap());
        assert_eq!(runtime.pending(npc).unwrap().origin.serial, 1);
        assert_eq!(runtime.pending(Source::Player).unwrap().origin.serial, 2);
        assert_eq!(runtime.song_recast(npc, q.song), q.recast);
        assert!(runtime.interrupt(Source::Player));
        assert!(!runtime.interrupt(Source::Player));
        assert!(runtime.pending(npc).is_some());
        assert!(runtime.retire_enemy(first).unwrap());
        assert_eq!(runtime.last_serial(), 2);
        assert!(runtime.bind_enemy(second).unwrap());
        assert!(runtime.pending(Source::Enemy(second)).is_none());
        assert_eq!(runtime.song_recast(Source::Enemy(second), q.song), 0);
        assert!(runtime
            .begin(Source::Enemy(second), WORLD, q, Aim::Hostile(player_life()))
            .unwrap());
        assert_eq!(
            runtime
                .pending(Source::Enemy(second))
                .unwrap()
                .origin
                .serial,
            3
        );
        assert_eq!(Runtime::decode(&runtime.encode()).unwrap(), runtime);
    }

    #[test]
    fn bard_runtime_precondition_failures_preserve_payment_flags_world_and_target_side() {
        let mut runtime = adopted();
        let hostile = music::quote(song(368), capture()).unwrap();
        let beneficial = music::quote(song(389), capture()).unwrap();
        let npc = Source::Enemy(enemy(100, 1));
        runtime.bind_enemy(enemy(100, 1)).unwrap();
        for (source, world, q, aim) in [
            (
                Source::Player,
                (0, 22),
                hostile,
                Aim::Hostile(enemy(100, 1)),
            ),
            (Source::Player, WORLD, hostile, Aim::Hostile(player_life())),
            (
                Source::Player,
                WORLD,
                hostile,
                Aim::Hostile(Key {
                    scene: 12,
                    ..enemy(100, 1)
                }),
            ),
            (Source::Player, WORLD, beneficial, Aim::EnemyParty),
            (
                Source::Player,
                WORLD,
                beneficial,
                Aim::Friendly(Recipient::Player),
            ),
            (npc, WORLD, beneficial, Aim::Party),
            (npc, WORLD, hostile, Aim::Hostile(enemy(101, 2))),
            (
                Source::Enemy(enemy(100, 2)),
                WORLD,
                hostile,
                Aim::Hostile(player_life()),
            ),
        ] {
            let before = runtime;
            assert!(runtime.begin(source, world, q, aim).is_err());
            assert_eq!(runtime, before);
        }
        let mut active = capture();
        active.soul_voice = true;
        let forged_window = music::quote(song(368), active).unwrap();
        let before = runtime;
        assert!(runtime
            .begin(
                Source::Player,
                WORLD,
                forged_window,
                Aim::Hostile(enemy(100, 1))
            )
            .is_err());
        assert_eq!(runtime, before);
        runtime.last_serial = u64::MAX;
        let before = runtime;
        assert!(runtime
            .begin(Source::Player, WORLD, hostile, Aim::Hostile(enemy(100, 1)))
            .is_err());
        assert_eq!(
            runtime, before,
            "overflow cannot debit a song or consume a token"
        );
    }

    #[test]
    fn bard_runtime_abilities_use_natural_merit_and_shared_sp_gates_and_piano_only_consumes_party_song(
    ) {
        let mut runtime = adopted();
        let mut c = capture();
        let before = runtime;
        assert!(!runtime
            .use_ability(Source::Player, Ability::SoulVoice, c, 1)
            .unwrap());
        assert_eq!(runtime, before);
        c.main_bard = false;
        assert!(runtime
            .use_ability(Source::Player, Ability::SoulVoice, c, 0)
            .is_err());
        c.main_bard = true;
        c.level = 44;
        assert!(runtime
            .use_ability(Source::Player, Ability::Pianissimo, c, 0)
            .is_err());
        c.level = 45;
        assert!(runtime
            .use_ability(Source::Player, Ability::Pianissimo, c, 0)
            .unwrap());
        assert_eq!(
            runtime.ability_recast(Source::Player, Ability::Pianissimo),
            900
        );
        assert_eq!(
            runtime.ability_remaining(Source::Player, Ability::Pianissimo),
            3600
        );
        let single = quote(&runtime, Source::Player, 401, c);
        assert!(!single.capture.pianissimo);
        assert_eq!(single.casting, 240);
        assert!(runtime
            .begin(
                Source::Player,
                WORLD,
                single,
                Aim::Friendly(Recipient::Player)
            )
            .unwrap());
        assert_eq!(
            runtime.ability_remaining(Source::Player, Ability::Pianissimo),
            3600
        );
        runtime.interrupt(Source::Player);
        let party = quote(&runtime, Source::Player, 389, c);
        assert!(party.capture.pianissimo);
        assert_eq!(party.casting, 480, "Pianissimo does not halve cast time");
        let before = runtime;
        assert!(runtime
            .begin(Source::Player, WORLD, party, Aim::Party)
            .is_err());
        assert_eq!(runtime, before, "wrong target does not consume Piano");
        assert!(runtime
            .begin(
                Source::Player,
                WORLD,
                party,
                Aim::Friendly(Recipient::Player)
            )
            .unwrap());
        assert_eq!(
            runtime.ability_remaining(Source::Player, Ability::Pianissimo),
            0
        );
        assert_eq!(
            runtime.ability_recast(Source::Player, Ability::Pianissimo),
            900
        );
        runtime.interrupt(Source::Player);
        assert_eq!(runtime.song_recast(Source::Player, party.song), 0);
        c.level = 75;
        assert!(runtime
            .use_ability(Source::Player, Ability::Nightingale, c, 0)
            .is_err());
        c.ranks[5] = 5;
        c.ranks[6] = 5;
        assert!(runtime
            .use_ability(Source::Player, Ability::Nightingale, c, 0)
            .unwrap());
        assert!(runtime
            .use_ability(Source::Player, Ability::Troubadour, c, 0)
            .unwrap());
        assert_eq!(
            runtime.ability_recast(Source::Player, Ability::Nightingale),
            36_000
        );
        assert_eq!(
            runtime.ability_recast(Source::Player, Ability::Troubadour),
            36_000
        );
        assert!(runtime
            .use_ability(Source::Player, Ability::SoulVoice, c, 0)
            .unwrap());
        assert_eq!(
            runtime.ability_recast(Source::Player, Ability::SoulVoice),
            432_000
        );
        assert_eq!(
            runtime.ability_remaining(Source::Player, Ability::SoulVoice),
            10_800
        );
        let paid = quote(&runtime, Source::Player, 368, c);
        assert!(paid.capture.soul_voice && paid.capture.nightingale && paid.capture.troubadour);
        assert_eq!(paid.casting, 90);
        assert!(runtime
            .begin(Source::Player, WORLD, paid, Aim::Hostile(enemy(100, 1)))
            .unwrap());
        ticks(&mut runtime, 3600);
        assert_eq!(
            runtime.ability_remaining(Source::Player, Ability::Nightingale),
            0
        );
        assert_eq!(
            runtime.ability_recast(Source::Player, Ability::Nightingale),
            32_400
        );
        assert_eq!(
            runtime.pending(Source::Player).unwrap().quote,
            paid,
            "finished snapshots outlive ability windows"
        );
        assert_eq!(Runtime::decode(&runtime.encode()).unwrap(), runtime);
    }

    #[test]
    fn bard_runtime_piano_window_can_outlive_recast_and_consumption_canonicalizes_exhausted_proof()
    {
        let mut runtime = adopted();
        assert!(runtime
            .use_ability(Source::Player, Ability::Pianissimo, capture(), 0)
            .unwrap());
        ticks(&mut runtime, 901);
        assert_eq!(
            runtime.ability_recast(Source::Player, Ability::Pianissimo),
            0
        );
        assert_eq!(
            runtime.ability_remaining(Source::Player, Ability::Pianissimo),
            2699
        );
        let before = runtime;
        assert!(!runtime
            .use_ability(Source::Player, Ability::Pianissimo, capture(), 0)
            .unwrap());
        assert_eq!(
            runtime, before,
            "active token cannot be refreshed at cooldown completion"
        );
        let q = quote(&runtime, Source::Player, 389, capture());
        assert!(runtime
            .begin(Source::Player, WORLD, q, Aim::Friendly(Recipient::Player))
            .unwrap());
        assert_eq!(
            runtime.player.abilities[Ability::Pianissimo.index()],
            AbilityClock::default()
        );
        assert_eq!(Runtime::decode(&runtime.encode()).unwrap(), runtime);
        let mut expired = adopted();
        expired
            .use_ability(Source::Player, Ability::Pianissimo, capture(), 0)
            .unwrap();
        ticks(&mut expired, 3600);
        assert_eq!(
            expired.player.abilities[Ability::Pianissimo.index()],
            AbilityClock::default()
        );
    }

    #[test]
    fn bard_runtime_travel_and_job_change_keep_paid_clocks_and_world_channel_during_character_copy()
    {
        let mut world = adopted();
        let npc = Source::Enemy(enemy(100, 1));
        world.bind_enemy(enemy(100, 1)).unwrap();
        let npc_quote = quote(&world, npc, 389, capture());
        world.begin(npc, WORLD, npc_quote, Aim::EnemyParty).unwrap();
        let native_before = world.enemy;
        let mut character = adopted();
        character
            .use_ability(Source::Player, Ability::SoulVoice, capture(), 0)
            .unwrap();
        let q = quote(&character, Source::Player, 368, capture());
        character
            .begin(Source::Player, WORLD, q, Aim::Hostile(enemy(101, 2)))
            .unwrap();
        ticks(&mut character, 17);
        // Independent pure histories may both have serial1. Full Source+serial
        // origins remain distinct; merging preserves both paid pending casts.
        let mut independent_merge = world.with_player_from(&character);
        assert_eq!(independent_merge.pending(npc).unwrap().origin.serial, 1);
        assert_eq!(
            independent_merge
                .pending(Source::Player)
                .unwrap()
                .origin
                .serial,
            1
        );
        assert_ne!(
            independent_merge.pending(npc).unwrap().origin,
            independent_merge.pending(Source::Player).unwrap().origin
        );
        assert_eq!(
            Runtime::decode(&independent_merge.encode()).unwrap(),
            independent_merge
        );
        independent_merge.interrupt(Source::Player);
        let next_quote = quote(&independent_merge, Source::Player, 389, capture());
        assert!(independent_merge
            .begin(Source::Player, WORLD, next_quote, Aim::Party)
            .unwrap());
        assert_eq!(independent_merge.last_serial(), 2);
        assert_eq!(independent_merge.pending(npc), world.pending(npc));
        let recast = character.song_recast(Source::Player, q.song);
        let special = character.ability_recast(Source::Player, Ability::SoulVoice);
        character.depart_player();
        assert!(character.pending(Source::Player).is_none());
        assert_eq!(character.song_recast(Source::Player, q.song), recast);
        assert_eq!(
            character.ability_recast(Source::Player, Ability::SoulVoice),
            special
        );
        assert!(character.ability_remaining(Source::Player, Ability::SoulVoice) > 0);
        let copied = world.with_player_from(&character);
        assert_eq!(copied.enemy, native_before);
        assert_eq!(copied.enemy_key, world.enemy_key);
        assert_eq!(copied.player, character.player);
        assert_eq!(
            copied.last_serial(),
            world.last_serial().max(character.last_serial())
        );
        assert_eq!(Runtime::decode(&copied.encode()).unwrap(), copied);
        character.ko_or_job_change();
        assert_eq!(
            character.ability_remaining(Source::Player, Ability::SoulVoice),
            0
        );
        assert_eq!(
            character.ability_recast(Source::Player, Ability::SoulVoice),
            special
        );
        assert_eq!(character.song_recast(Source::Player, q.song), recast);
        assert_eq!(Runtime::decode(&character.encode()).unwrap(), character);
    }

    #[test]
    fn bard_runtime_codec_refuses_reserved_flags_unknown_tags_stale_clocks_and_pending_proof_drift()
    {
        let mut runtime = adopted();
        let q = quote(&runtime, Source::Player, 368, capture());
        runtime
            .begin(Source::Player, WORLD, q, Aim::Hostile(enemy(100, 1)))
            .unwrap();
        let bytes = runtime.encode();
        for at in [
            0,
            4,
            8,
            16,
            20,
            32,
            PLAYER_AT + 7,
            PLAYER_AT + PENDING_AT + 1,
            PLAYER_AT + PENDING_AT + 194,
            ENEMY_AT + CHANNEL_SIZE,
            RECORD_SIZE - 1,
        ] {
            let mut bad = bytes;
            bad[at] ^= 0x80;
            assert!(
                Runtime::decode(&bad).is_err(),
                "header/reserved offset {at}"
            );
        }
        for (at, value) in [
            (PLAYER_AT + 6, 2),
            (PLAYER_AT + 5, 44),
            (PLAYER_AT + 4, 1),
            (PLAYER_AT + PENDING_AT, 2),
        ] {
            let mut bad = bytes;
            bad[at] = value;
            assert!(Runtime::decode(&bad).is_err(), "invalid proof/tag {at}");
        }
        let mut bad = bytes;
        bad[PLAYER_AT + 2] ^= 1;
        assert!(
            Runtime::decode(&bad).is_err(),
            "paid recast recomputes rather than trusting a bound"
        );
        let mut bad = bytes;
        bad[PLAYER_AT + PENDING_AT + 192..PLAYER_AT + PENDING_AT + 194]
            .copy_from_slice(&(q.casting + 1).to_le_bytes());
        assert!(Runtime::decode(&bad).is_err());
        let mut bad = bytes;
        bad[24..32].fill(0);
        assert!(
            Runtime::decode(&bad).is_err(),
            "last serial cannot precede pending origin"
        );
        let mut bad = bytes;
        bad[PLAYER_AT + PENDING_AT + 48..PLAYER_AT + PENDING_AT + 56].fill(0);
        assert!(Runtime::decode(&bad).is_err());
        assert!(Runtime::decode(&bytes[..RECORD_SIZE - 1]).is_err());
        assert!(Runtime::decode(&[0; RECORD_SIZE + 1]).is_err());
        let mut ability = adopted();
        ability
            .use_ability(Source::Player, Ability::SoulVoice, capture(), 0)
            .unwrap();
        let mut bad = ability.encode();
        bad[PLAYER_AT + 624 + 4] = 1;
        assert!(
            Runtime::decode(&bad).is_err(),
            "SP never takes a merit rank"
        );
        let mut bad = ability.encode();
        bad[PLAYER_AT + 624..PLAYER_AT + 628].copy_from_slice(&432_000u32.to_le_bytes());
        assert!(
            Runtime::decode(&bad).is_err(),
            "expired proof must be all-zero"
        );
    }
}
