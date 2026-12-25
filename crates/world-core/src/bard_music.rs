//! Captured, canonical Bard cast quotes and typed lifetime references.
//! These standalone primitives do not authorize a cast or deliver a live effect.
//! Numerical policies are authored in bard-music.txt; historical qualifications
//! and remaining live consumers are recorded in the implementation contract.
use crate::{
    bard_catalog::{self as catalog, Family, SongId, TargetKind},
    bard_gear,
    party::Member,
    pets::{Recipient, Target},
};

pub const SOURCE: &str = include_str!("../content/campaign/bard-music.txt");
pub const QUOTE_SIZE: usize = 64;
pub const KEY_SIZE: usize = 48;
pub const ORIGIN_SIZE: usize = 40;
pub const AIM_SIZE: usize = 64;

pub fn identity() -> u64 {
    let mut bytes = SOURCE.as_bytes().to_vec();
    for song in SongId::ALL {
        let d = catalog::definition(song);
        bytes.extend_from_slice(&song.native().to_le_bytes());
        // The first music policy freezes semantic inputs too. BKN1's learned
        // ordering remains independent of future target/timing policy revisions.
        bytes.extend_from_slice(&[
            d.level,
            d.family as u8,
            d.tier,
            d.target as u8,
            d.cast_element as u8,
            d.affected_element.map_or(255, |e| e as u8),
            d.ailment.map_or(255, |a| a as u8),
            match d.learning {
                catalog::Learning::Scroll => 0,
                catalog::Learning::Merit(catalog::MeritSong::FoeSirvente) => 1,
                catalog::Learning::Merit(catalog::MeritSong::AdventurersDirge) => 2,
            },
        ]);
    }
    bytes.extend_from_slice(&bard_gear::identity().to_le_bytes());
    crate::area::fingerprint(&bytes)
}
pub fn validate_definition() -> Result<(), String> {
    catalog::validate_definition()?;
    bard_gear::validate_definition()?;
    validate_source(SOURCE)
}
/// Freeze the exact authored coefficient/qualification text with the compiled
/// projection. Changing policy intentionally requires a new reviewed identity.
fn validate_source(source: &str) -> Result<(), String> {
    const POLICY_FINGERPRINT: u64 = 0x6ae8b38c06b53d9a;
    if crate::area::fingerprint(source.as_bytes()) != POLICY_FINGERPRINT {
        return Err("Bard music coefficients or qualifications differ".into());
    }
    Ok(())
}

/// An effect recipient's life, not just an actor number. Character-bound lives
/// deliberately have no scene; hostile lives retain both world identities.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub target: Target,
    pub scene: u64,
    pub population: u64,
    pub epoch: u64,
}
impl Key {
    pub fn validate(&self) -> Result<(), String> {
        let world_bound = match self.target {
            Target::Enemy(id) => {
                if id == 0 {
                    return Err("Zero Bard enemy actor".into());
                }
                true
            }
            Target::Friendly(Recipient::HostilePet { owner, generation }) => {
                if owner == 0 || generation == 0 {
                    return Err("Invalid Bard hostile pet life".into());
                }
                true
            }
            Target::Friendly(Recipient::PlayerPet { generation }) => {
                if generation == 0 {
                    return Err("Invalid Bard player pet life".into());
                }
                false
            }
            Target::Friendly(Recipient::Player | Recipient::Companion(_)) => false,
        };
        if self.epoch == 0
            || if world_bound {
                self.scene == 0 || self.population == 0
            } else {
                self.scene != 0 || self.population != 0
            }
        {
            return Err("Invalid Bard life/world binding".into());
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<[u8; KEY_SIZE], String> {
        self.validate()?;
        let mut b = [0; KEY_SIZE];
        match self.target {
            Target::Enemy(id) => {
                b[0] = 1;
                put32(&mut b, 4, id);
            }
            Target::Friendly(Recipient::Player) => b[0] = 2,
            Target::Friendly(Recipient::Companion(member)) => {
                b[0] = 3;
                b[1] = member as u8;
            }
            Target::Friendly(Recipient::PlayerPet { generation }) => {
                b[0] = 4;
                put32(&mut b, 8, generation);
            }
            Target::Friendly(Recipient::HostilePet { owner, generation }) => {
                b[0] = 5;
                put32(&mut b, 4, owner);
                put32(&mut b, 8, generation);
            }
        }
        put64(&mut b, 16, self.scene);
        put64(&mut b, 24, self.population);
        put64(&mut b, 32, self.epoch);
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        length(b, KEY_SIZE)?;
        let target = match b[0] {
            1 => Target::Enemy(get32(b, 4)),
            2 => Target::Friendly(Recipient::Player),
            3 => Target::Friendly(Recipient::Companion(Member::decode(b[1])?)),
            4 => Target::Friendly(Recipient::PlayerPet {
                generation: get32(b, 8),
            }),
            5 => Target::Friendly(Recipient::HostilePet {
                owner: get32(b, 4),
                generation: get32(b, 8),
            }),
            _ => return Err("Unknown Bard life target".into()),
        };
        let v = Self {
            target,
            scene: get64(b, 16),
            population: get64(b, 24),
            epoch: get64(b, 32),
        };
        canonical(b, &v.encode()?)?;
        Ok(v)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Player,
    Enemy(Key),
}
impl Source {
    pub fn validate(&self) -> Result<(), String> {
        if let Self::Enemy(key) = self {
            key.validate()?;
            if !matches!(key.target, Target::Enemy(_)) {
                return Err("Bard caster must be a native enemy".into());
            }
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Origin {
    pub source: Source,
    pub serial: u64,
}
impl Origin {
    pub fn validate(&self) -> Result<(), String> {
        self.source.validate()?;
        if self.serial == 0 {
            return Err("Zero Bard cast serial".into());
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<[u8; ORIGIN_SIZE], String> {
        self.validate()?;
        let mut b = [0; ORIGIN_SIZE];
        b[0] = 1;
        if let Source::Enemy(key) = self.source {
            b[0] = 2;
            let Target::Enemy(actor) = key.target else {
                unreachable!()
            };
            put32(&mut b, 4, actor);
            put64(&mut b, 8, key.scene);
            put64(&mut b, 16, key.population);
            put64(&mut b, 24, key.epoch);
        }
        put64(&mut b, 32, self.serial);
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        length(b, ORIGIN_SIZE)?;
        let source = match b[0] {
            1 => Source::Player,
            2 => Source::Enemy(Key {
                target: Target::Enemy(get32(b, 4)),
                scene: get64(b, 8),
                population: get64(b, 16),
                epoch: get64(b, 24),
            }),
            _ => return Err("Unknown Bard origin".into()),
        };
        let v = Self {
            source,
            serial: get64(b, 32),
        };
        canonical(b, &v.encode()?)?;
        Ok(v)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    Party,
    Friendly(Recipient),
    Hostile(Key),
    EnemyParty,
    BeneficialEnemy(Key),
}
impl Aim {
    pub fn validate(&self) -> Result<(), String> {
        match *self {
            Self::Friendly(Recipient::Player | Recipient::Companion(_))
            | Self::Party
            | Self::EnemyParty => Ok(()),
            Self::Friendly(_) => Err("Ordinary Bard buffs exclude pets".into()),
            Self::Hostile(k) => k.validate(),
            Self::BeneficialEnemy(k) => {
                k.validate()?;
                if matches!(k.target, Target::Enemy(_)) {
                    Ok(())
                } else {
                    Err("Bard enemy buff needs native life".into())
                }
            }
        }
    }
    pub fn encode(&self) -> Result<[u8; AIM_SIZE], String> {
        self.validate()?;
        let mut b = [0; AIM_SIZE];
        match *self {
            Self::Party => b[0] = 1,
            Self::Friendly(Recipient::Player) => b[0] = 2,
            Self::Friendly(Recipient::Companion(m)) => {
                b[0] = 3;
                b[8] = m as u8;
            }
            Self::Hostile(k) => {
                b[0] = 4;
                b[8..56].copy_from_slice(&k.encode()?);
            }
            Self::EnemyParty => b[0] = 5,
            Self::BeneficialEnemy(k) => {
                b[0] = 6;
                b[8..56].copy_from_slice(&k.encode()?);
            }
            Self::Friendly(_) => unreachable!(),
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        length(b, AIM_SIZE)?;
        let v = match b[0] {
            1 => Self::Party,
            2 => Self::Friendly(Recipient::Player),
            3 => Self::Friendly(Recipient::Companion(Member::decode(b[8])?)),
            4 => Self::Hostile(Key::decode(&b[8..56])?),
            5 => Self::EnemyParty,
            6 => Self::BeneficialEnemy(Key::decode(&b[8..56])?),
            _ => return Err("Unknown Bard aim".into()),
        };
        canonical(b, &v.encode()?)?;
        Ok(v)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ability {
    SoulVoice = 1,
    Pianissimo = 2,
    Nightingale = 3,
    Troubadour = 4,
}
impl Ability {
    pub const ALL: [Self; 4] = [
        Self::SoulVoice,
        Self::Pianissimo,
        Self::Nightingale,
        Self::Troubadour,
    ];
    pub const fn index(self) -> usize {
        self as usize - 1
    }
    pub fn decode(n: u8) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|a| *a as u8 == n)
            .ok_or_else(|| "Unknown Bard ability".into())
    }
    pub const fn label(self) -> &'static str {
        match self {
            Self::SoulVoice => "Soul Voice",
            Self::Pianissimo => "Pianissimo",
            Self::Nightingale => "Nightingale",
            Self::Troubadour => "Troubadour",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capture {
    pub main_bard: bool,
    pub level: u8,
    pub singing: u16,
    pub instrument_skill: u16,
    pub instrument: Option<u16>,
    pub charisma: u16,
    pub ranks: [u8; 9],
    pub magic_haste: u8,
    pub soul_voice: bool,
    pub nightingale: bool,
    pub troubadour: bool,
    pub pianissimo: bool,
}
/// The most singing a capture holds: the skill's 500, and six levels of a
/// song's family from worn gear (`crate::gear_mods`) at 100 each.
pub const MOST_SINGING: u16 = 1100;
impl Capture {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=crate::post75::MAX_LEVEL).contains(&self.level)
            || self.singing > MOST_SINGING
            || self.instrument_skill > 500
            || !(1..=999).contains(&self.charisma)
            || self.magic_haste > 43
            || self.ranks.iter().any(|r| *r > 5)
            || self.ranks[..5].iter().sum::<u8>() > 10
            || self.ranks[5..].iter().sum::<u8>() > 10
        {
            return Err("Invalid Bard cast capture".into());
        }
        match self.instrument {
            Some(id) => {
                let gear = bard_gear::instrument(id).ok_or("Unknown Bard instrument")?;
                if !self.main_bard || self.level < gear.level {
                    return Err("Bard instrument is not eligible".into());
                }
            }
            None if self.instrument_skill != 0 => {
                return Err("Voice cannot capture instrument skill".into())
            }
            None => {}
        }
        if (self.soul_voice && !self.main_bard)
            || (self.pianissimo && (!self.main_bard || self.level < 45))
            || (self.nightingale && (!self.main_bard || self.level < 75 || self.ranks[5] == 0))
            || (self.troubadour && (!self.main_bard || self.level < 75 || self.ranks[6] == 0))
        {
            return Err("Ineligible Bard ability capture".into());
        }
        Ok(())
    }
    fn merit(self, i: usize) -> u16 {
        if self.main_bard && self.level >= 75 {
            u16::from(self.ranks[i])
        } else {
            0
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quote {
    pub song: SongId,
    pub capture: Capture,
    pub power: u16,
    pub min_power: u16,
    pub duration: u32,
    pub casting: u16,
    pub recast: u16,
    pub pulse: u16,
    pub decay: u16,
    pub range: u16,
    pub radius: u16,
    pub capacity: u8,
    pub recovery: u8,
}
impl Quote {
    pub fn validate(&self) -> Result<(), String> {
        if quote(self.song, self.capture)? != *self {
            return Err("Bard quote disagrees with captured policy".into());
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<[u8; QUOTE_SIZE], String> {
        self.validate()?;
        let mut b = [0; QUOTE_SIZE];
        let c = self.capture;
        put16(&mut b, 0, self.song.native());
        b[2] = u8::from(c.main_bard)
            | (u8::from(c.soul_voice) << 1)
            | (u8::from(c.nightingale) << 2)
            | (u8::from(c.troubadour) << 3)
            | (u8::from(c.pianissimo) << 4);
        b[3] = c.level;
        put16(&mut b, 4, c.singing);
        put16(&mut b, 6, c.instrument_skill);
        put16(&mut b, 8, c.instrument.unwrap_or(0));
        put16(&mut b, 10, c.charisma);
        b[12..21].copy_from_slice(&c.ranks);
        b[21] = c.magic_haste;
        put16(&mut b, 24, self.power);
        put16(&mut b, 26, self.min_power);
        put32(&mut b, 28, self.duration);
        for (at, v) in [
            (32, self.casting),
            (34, self.recast),
            (36, self.pulse),
            (38, self.decay),
            (40, self.range),
            (42, self.radius),
        ] {
            put16(&mut b, at, v);
        }
        b[44] = self.capacity;
        b[45] = self.recovery;
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        length(b, QUOTE_SIZE)?;
        let instrument = get16(b, 8);
        let capture = Capture {
            main_bard: b[2] & 1 != 0,
            level: b[3],
            singing: get16(b, 4),
            instrument_skill: get16(b, 6),
            instrument: (instrument != 0).then_some(instrument),
            charisma: get16(b, 10),
            ranks: b[12..21].try_into().unwrap(),
            magic_haste: b[21],
            soul_voice: b[2] & 2 != 0,
            nightingale: b[2] & 4 != 0,
            troubadour: b[2] & 8 != 0,
            pianissimo: b[2] & 16 != 0,
        };
        let v = quote(
            SongId::new(get16(b, 0)).ok_or("Unknown Bard song quote")?,
            capture,
        )?;
        canonical(b, &v.encode()?)?;
        Ok(v)
    }
}

/// Compact recast receipt projection shared with the standalone runtime codec.
/// This proves arithmetic, not the caller's learned/earned permission.
pub fn recast_ticks(
    song: SongId,
    merit_rank: u8,
    magic_haste: u8,
    nightingale: bool,
) -> Result<u16, String> {
    let family = catalog::definition(song).family;
    if merit_rank > 5
        || magic_haste > 43
        || (merit_rank != 0 && !matches!(family, Family::Lullaby | Family::Finale))
    {
        return Err("Invalid Bard recast receipt".into());
    }
    let mut ticks = if song.native() == 465 || family == Family::Virelai {
        3600u32
    } else {
        1440u32
    };
    ticks -= u32::from(merit_rank) * 60;
    if nightingale {
        ticks /= 2;
    }
    Ok((ticks * (100 - u32::from(magic_haste)) / 100).max(1) as u16)
}

/// Produce policy values from authentic inputs. The caller must still establish
/// career, learned permissions, actual equipment, live windows, world and targets.
pub fn quote(song: SongId, c: Capture) -> Result<Quote, String> {
    c.validate()?;
    let d = catalog::definition(song);
    if c.level < d.level {
        return Err("Bard song exceeds effective level".into());
    }
    let tier = u16::from(d.tier);
    let k = (c.singing + c.instrument_skill) / 100;
    let n = c
        .instrument
        .map_or(0, |id| u16::from(bard_gear::bonus_points(id, d.family)));
    let mut duration = match d.family {
        Family::Requiem => 60,
        Family::Lullaby => 30,
        Family::Elegy => {
            if tier == 1 {
                120
            } else {
                180
            }
        }
        Family::Threnody => 60,
        Family::Virelai => 30,
        Family::Finale => 0,
        _ => 120,
    } * 60;
    duration = duration * (100 + u32::from(n) * 10) / 100;
    if c.troubadour {
        duration *= 2;
    }
    let mut casting = if d.target == TargetKind::FriendlySingle
        || matches!(d.family, Family::Hymnus | Family::Mazurka | Family::Virelai)
    {
        4 * 60
    } else if matches!(d.target, TargetKind::EnemySingle | TargetKind::EnemyArea) {
        2 * 60
    } else {
        8 * 60
    };
    let rank = match d.family {
        Family::Lullaby => c.merit(0) as u8,
        Family::Finale => c.merit(1) as u8,
        _ => 0,
    };
    let recast = recast_ticks(song, rank, c.magic_haste, c.nightingale)?;
    if c.nightingale {
        casting /= 2;
    }
    if c.troubadour {
        casting = casting * 3 / 2;
    }
    let mut power = match d.family {
        Family::Requiem => tier + n.saturating_sub(1),
        Family::Paeon => {
            let thresholds = [138, 194, 306, 363, 411];
            tier + u16::from(c.singing + c.instrument_skill >= thresholds[usize::from(d.tier - 1)])
                + n
        }
        Family::Ballad => tier,
        Family::Minne => 8 * tier + k + 3 * n + c.merit(2),
        Family::Minuet => 10 * tier + k + 5 * n / 2 + c.merit(3),
        Family::Madrigal => 6 + 4 * tier + k + n + c.merit(4),
        Family::Prelude => 10 + 5 * tier + k + n,
        Family::Mambo => 4 + 4 * tier + k + n,
        Family::AilmentResistance => 10 + 5 * tier + k,
        Family::March => {
            if tier == 1 {
                5 + k + n
            } else {
                7 + k + n
            }
        }
        Family::Etude => {
            if tier == 1 {
                3 + k + n
            } else {
                8 + k + n
            }
        }
        Family::Carol => 50 + k,
        Family::Threnody => 40 + k + 5 * n,
        Family::Elegy => {
            if tier == 1 {
                25 + n
            } else {
                50
            }
        }
        Family::Lullaby | Family::Finale | Family::Hymnus | Family::Virelai => 1,
        Family::Mazurka => {
            if song.native() == 467 {
                12
            } else {
                25
            }
        }
        Family::Sirvente => c.merit(7) * 10,
        Family::Dirge => c.merit(8) * 10,
    };
    if matches!(d.family, Family::Sirvente | Family::Dirge) && power == 0 {
        return Err("Bard merit song requires its earned rank".into());
    }
    let mut recovery = u8::from(d.family == Family::Hymnus);
    if c.soul_voice {
        match d.family {
            Family::Requiem
            | Family::Paeon
            | Family::Ballad
            | Family::Minne
            | Family::Minuet
            | Family::Madrigal
            | Family::Prelude
            | Family::Mambo
            | Family::AilmentResistance
            | Family::March
            | Family::Etude
            | Family::Carol => power *= 2,
            Family::Threnody | Family::Elegy | Family::Lullaby | Family::Virelai => duration *= 2,
            Family::Hymnus => recovery = 2,
            Family::Finale | Family::Mazurka | Family::Sirvente | Family::Dirge => {}
        }
    }
    if d.family == Family::AilmentResistance {
        power = power.min(95);
    }
    if d.family == Family::March {
        power = power.min(43);
    }
    let decay = if d.family == Family::Etude && tier == 2 {
        600
    } else {
        0
    };
    let pulse = if matches!(d.family, Family::Requiem | Family::Paeon | Family::Ballad) {
        180
    } else {
        0
    };
    let radius = match c.instrument.and_then(bard_gear::instrument).map(|i| i.kind) {
        None => 800,
        Some(catalog::InstrumentKind::Wind) => 1000,
        Some(catalog::InstrumentKind::String) => {
            (500 + u32::from(c.instrument_skill) * 100 / 15).min(2000) as u16
        }
    };
    Ok(Quote {
        song,
        capture: c,
        power,
        min_power: if decay > 0 {
            if c.soul_voice {
                2
            } else {
                1
            }
        } else {
            power
        },
        duration,
        casting: casting.max(1),
        recast,
        pulse,
        decay,
        range: 2000,
        radius,
        capacity: if c.instrument.is_some() { 2 } else { 1 },
        recovery,
    })
}
fn length(b: &[u8], n: usize) -> Result<(), String> {
    if b.len() == n {
        Ok(())
    } else {
        Err("Wrong Bard primitive extent".into())
    }
}
fn canonical(b: &[u8], encoded: &[u8]) -> Result<(), String> {
    if b == encoded {
        Ok(())
    } else {
        Err("Noncanonical Bard primitive; preserve state".into())
    }
}
fn put16(b: &mut [u8], at: usize, n: u16) {
    b[at..at + 2].copy_from_slice(&n.to_le_bytes());
}
fn put32(b: &mut [u8], at: usize, n: u32) {
    b[at..at + 4].copy_from_slice(&n.to_le_bytes());
}
fn put64(b: &mut [u8], at: usize, n: u64) {
    b[at..at + 8].copy_from_slice(&n.to_le_bytes());
}
fn get16(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(b[at..at + 2].try_into().unwrap())
}
fn get32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}
fn get64(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn capture() -> Capture {
        Capture {
            main_bard: true,
            level: 75,
            singing: 225,
            instrument_skill: 225,
            instrument: Some(17345),
            charisma: 80,
            ranks: [0; 9],
            magic_haste: 0,
            soul_voice: false,
            nightingale: false,
            troubadour: false,
            pianissimo: false,
        }
    }
    fn q(id: u16, c: Capture) -> Quote {
        quote(SongId::new(id).unwrap(), c).unwrap()
    }
    #[test]
    fn policy_validation_refuses_coefficient_and_scope_drift() {
        validate_definition().unwrap();
        for (from, to) in [
            ("pulse180", "pulse90"),
            ("Minne8tier", "Minne80tier"),
            ("fieldonly", "allareas"),
            ("no407/416", "allow407/416"),
        ] {
            let changed = SOURCE.replace(from, to);
            assert_ne!(changed, SOURCE);
            assert!(validate_source(&changed).is_err());
        }
        assert!(validate_source("FFXI_BARD_MUSIC 1\n").is_err());
    }
    #[test]
    fn every_candidate_roundtrips_and_refuses_modified_statistics() {
        validate_definition().unwrap();
        let mut c = capture();
        c.ranks[7] = 1;
        c.ranks[8] = 1;
        for song in SongId::ALL {
            let v = quote(song, c).unwrap();
            let bytes = v.encode().unwrap();
            assert_eq!(Quote::decode(&bytes).unwrap(), v);
            for i in (22..24).chain(24..QUOTE_SIZE) {
                let mut bad = bytes;
                bad[i] ^= 128;
                assert!(
                    Quote::decode(&bad).is_err(),
                    "accepted mutation at {i} for {}",
                    song.native()
                );
            }
        }
        assert!(Quote::decode(&[0; QUOTE_SIZE]).is_err());
        assert!(Quote::decode(&[0; QUOTE_SIZE - 1]).is_err());
    }
    #[test]
    fn lifetime_keys_and_origins_preserve_world_and_reject_sentinels() {
        let targets = [
            Target::Enemy(77),
            Target::Friendly(Recipient::Player),
            Target::Friendly(Recipient::Companion(Member::SanDoriaHealer)),
            Target::Friendly(Recipient::PlayerPet { generation: 9 }),
            Target::Friendly(Recipient::HostilePet {
                owner: 77,
                generation: 11,
            }),
        ];
        for target in targets {
            let world = matches!(
                target,
                Target::Enemy(_) | Target::Friendly(Recipient::HostilePet { .. })
            );
            let key = Key {
                target,
                scene: if world { 13 } else { 0 },
                population: if world { 17 } else { 0 },
                epoch: 1,
            };
            let b = key.encode().unwrap();
            assert_eq!(Key::decode(&b).unwrap(), key);
            let mut bad = b;
            bad[47] = 1;
            assert!(Key::decode(&bad).is_err());
            assert!(Key { epoch: 0, ..key }.validate().is_err());
            if !world {
                assert!(Key { scene: 13, ..key }.validate().is_err());
            }
        }
        assert!(Key {
            target: Target::Enemy(0),
            scene: 1,
            population: 2,
            epoch: 1
        }
        .validate()
        .is_err());
        for source in [
            Source::Player,
            Source::Enemy(Key {
                target: Target::Enemy(77),
                scene: 13,
                population: 17,
                epoch: 19,
            }),
        ] {
            let v = Origin { source, serial: 23 };
            let b = v.encode().unwrap();
            assert_eq!(Origin::decode(&b).unwrap(), v);
            let mut bad = b;
            bad[1] = 1;
            assert!(Origin::decode(&bad).is_err());
            assert!(Origin { serial: 0, ..v }.validate().is_err());
        }
    }
    #[test]
    fn aim_is_strict_typed_and_never_ordinary_pet_buff() {
        let key = Key {
            target: Target::Enemy(77),
            scene: 13,
            population: 17,
            epoch: 19,
        };
        for aim in [
            Aim::Party,
            Aim::Friendly(Recipient::Player),
            Aim::Friendly(Recipient::Companion(Member::SanDoriaSupport)),
            Aim::Hostile(key),
            Aim::EnemyParty,
            Aim::BeneficialEnemy(key),
        ] {
            let b = aim.encode().unwrap();
            assert_eq!(Aim::decode(&b).unwrap(), aim);
            let mut bad = b;
            bad[63] = 1;
            assert!(Aim::decode(&bad).is_err());
        }
        assert!(Aim::Friendly(Recipient::PlayerPet { generation: 1 })
            .validate()
            .is_err());
        assert!(Member::decode(7).is_err());
    }
    #[test]
    fn instruments_and_soul_voice_change_named_families_differently() {
        let c = capture();
        let base = q(368, c);
        let mut siren = c;
        siren.instrument = Some(17346);
        let better = q(368, siren);
        assert_eq!(better.power, base.power + 1);
        assert_eq!(better.duration, base.duration * 120 / 100);
        let mut cornette = c;
        cornette.instrument = Some(17344);
        assert_eq!(q(394, cornette).power, q(394, c).power + 2);
        let mut sv = c;
        sv.soul_voice = true;
        assert_eq!(q(368, sv).power, base.power * 2);
        assert_eq!(q(368, sv).duration, base.duration);
        assert_eq!(q(422, sv).power, q(422, c).power);
        assert_eq!(q(422, sv).duration, q(422, c).duration * 2);
        assert_eq!(q(465, sv).power, q(465, c).power);
        assert_eq!(q(464, sv).recovery, 2);
        assert_eq!(q(431, sv).min_power, 2);
        assert_eq!(q(431, sv).decay, 600);
    }
    #[test]
    fn captures_are_bounded_and_support_is_voice_only_without_main_merits() {
        let mut c = capture();
        c.main_bard = false;
        assert!(q_result(368, c).is_err());
        c.instrument = None;
        c.instrument_skill = 0;
        assert!(q_result(368, c).is_ok());
        c.ranks[7] = 5;
        assert!(q_result(468, c).is_err());
        c.soul_voice = true;
        assert!(c.validate().is_err());
        let mut c = capture();
        c.ranks = [5; 9];
        assert!(c.validate().is_err());
        c = capture();
        c.singing = MOST_SINGING + 1;
        assert!(c.validate().is_err());
        c = capture();
        c.instrument = Some(17362);
        c.level = 60;
        assert!(c.validate().is_err());
        c = capture();
        c.level = 1;
        assert!(q_result(368, c).is_err());
    }
    fn q_result(id: u16, c: Capture) -> Result<Quote, String> {
        quote(SongId::new(id).unwrap(), c)
    }
    #[test]
    fn recast_capture_and_pre2012_singles_survive_window_changes() {
        let mut c = capture();
        c.ranks[5] = 1;
        c.ranks[6] = 1;
        c.nightingale = true;
        c.troubadour = true;
        c.magic_haste = 20;
        let v = q(466, c);
        assert_eq!(v.casting, 180);
        assert_eq!(v.recast, 1440);
        assert_eq!(v.duration, 3600);
        let bytes = v.encode().unwrap();
        let plain = q(466, capture());
        assert_ne!(v, plain);
        assert_eq!(Quote::decode(&bytes).unwrap(), v);
        for id in [401, 402, 468, 469] {
            let mut c = capture();
            c.ranks[7] = 1;
            c.ranks[8] = 1;
            assert_eq!(q(id, c).casting, 240);
        }
        assert_eq!(q(463, capture()).casting, 120);
    }
}
