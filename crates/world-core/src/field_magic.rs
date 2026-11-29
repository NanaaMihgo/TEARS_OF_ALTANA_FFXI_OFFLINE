//! Bounded ordinary enemy casting. Paid MP and casts survive Continue; the
//! actor list is encounter-local while adoption remains character-global.
use crate::{practice::Round, spellbook::Spell};
pub mod expanded;

pub const SOURCE: &str = include_str!("../content/campaign/field-affliction-magic.txt");
pub const MAX_CASTERS: usize = 11;
pub const RECORD_SIZE: usize = 32 + MAX_CASTERS * 24;
pub const ACTORS: [u32; 2] = [0x0107801d, 0x01078062];
pub const MP: u16 = 100;
pub const DURATION: u16 = 3600;
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).eq([
        "FFXI_FIELD_AFFLICTION_MAGIC 1",
        "caster 120 0x0107801d enemy53 revisions1,2 mp100",
        "caster 120 0x01078062 enemy54 revisions1,2 mp100",
        "rotation poison220 blind254 shared-spell-costs-and-timing duration3600 magnitude1-10",
        "policy initial180 aftercast180 interrupted120 paralyzed120 no-mp-or-recast-on-paralysis",
        "policy range20 living-active-defender selected-at-start line-of-sight single-target",
        "policy sleep-silence-damage-interrupt paid-start retain-costs pause-freeze no-offline-ticks",
        "policy shared-saved-resistance-tiers duration-only no-retarget-or-refill-during-encounter",
        "record NFC1 revision1 fixed296 actors11 first-eligible-encounter-permanent-adoption",
    ]) { return Err("Unknown field affliction magic policy; preserve save".into()); }
    crate::control_magic::validate_definition()
}
fn identity() -> u64 {
    let mut b = SOURCE.as_bytes().to_vec();
    b.extend(crate::control_magic::SOURCE.as_bytes());
    b.extend(crate::friendly_afflictions::EXTRA_SOURCE.as_bytes());
    crate::area::fingerprint(&b)
}
fn legacy_identity() -> u64 {
    let legacy_source = SOURCE
        .replace("enemy53 revisions1,2", "enemy53 revision1")
        .replace("enemy54 revisions1,2", "enemy54 revision1");
    let mut b = legacy_source.into_bytes();
    b.extend(crate::control_magic::SOURCE.as_bytes());
    b.extend(crate::friendly_afflictions::EXTRA_SOURCE.as_bytes());
    crate::area::fingerprint(&b)
}
pub fn eligible(scene: u64, r: Round) -> bool {
    scene != 0
        && r.active()
        && ACTORS.iter().enumerate().any(|(i, id)| {
            r.opponent.npc_id() == *id
                && r.enemy_reference()
                    .is_some_and(|v| v.id == 53 + i as u32 && matches!(v.revision, 1 | 2))
        })
}
pub fn validate_pack(areas: &[crate::area::Definition]) -> Result<(), String> {
    validate_definition()?;
    for id in ACTORS {
        let matches = areas
            .iter()
            .filter(|a| a.actor(id).is_some())
            .collect::<Vec<_>>();
        if matches.len() != 1
            || matches[0].binding().area_ordinal != 120
            || matches[0]
                .actor(id)
                .is_none_or(|a| a.role != crate::area::Role::Hostile)
        {
            return Err("Field casting requires both ordinary Sauromugue Theologists".into());
        }
        crate::enemies::builtin()?.validate_area(matches[0])?;
    }
    Ok(())
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Caster {
    id: u32,
    mp: u16,
    spell: Option<Spell>,
    target: u8,
    next_blind: bool,
    elapsed: u16,
    recasts: [u16; 2],
    delay: u16,
    hp: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    enabled: bool,
    casters: [Caster; MAX_CASTERS],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Cast(u32, Spell, u8),
    Resolve(u32, Spell, u8),
    Interrupted(u32, Spell),
    Paralyzed(u32),
    Resisted(u32, Spell, u8),
}
impl Event {
    pub fn line(self) -> String {
        match self {
            Self::Cast(_, s, _) => {
                format!("Yagudo Theologist begins casting {}.", s.definition().label)
            }
            Self::Resolve(_, s, _) => format!("Yagudo Theologist casts {}.", s.definition().label),
            Self::Interrupted(_, s) => {
                format!(
                    "Yagudo Theologist's {} is interrupted.",
                    s.definition().label
                )
            }
            Self::Paralyzed(_) => "Yagudo Theologist: paralysis prevents the spell.".into(),
            Self::Resisted(_, s, _) => format!("{} is resisted.", s.definition().label),
        }
    }
}
pub struct Context {
    pub id: u32,
    pub asleep: bool,
    pub silenced: bool,
    pub paralyzed: bool,
    pub defender: u8,
    pub available: [bool; 7],
    pub in_range: [bool; 7],
    /// CRX1 captured recovery still holding each spell slot after its legacy
    /// recast reached zero.
    pub held: [bool; 2],
}
pub fn slot_index(s: Spell) -> usize {
    index(s)
}
fn index(s: Spell) -> usize {
    usize::from(s == Spell::Blind)
}
fn cancel(c: &mut Caster) -> Option<Event> {
    let s = c.spell.take()?;
    c.target = 0;
    c.elapsed = 0;
    c.delay = 120;
    Some(Event::Interrupted(c.id, s))
}
impl State {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn ids(self) -> impl Iterator<Item = u32> {
        self.casters.into_iter().filter(|c| c.id != 0).map(|c| c.id)
    }
    pub fn mp(self, id: u32) -> Option<u16> {
        self.casters
            .iter()
            .find(|c| c.id == id && id != 0)
            .map(|c| c.mp)
    }
    pub fn drain_mp(&mut self, id: u32, n: u16) -> u16 {
        let Some(c) = self.casters.iter_mut().find(|c| c.id == id && id != 0) else {
            return 0;
        };
        let taken = n.min(c.mp);
        c.mp -= taken;
        taken
    }
    pub fn casting(self, id: u32) -> Option<(Spell, u16, u8)> {
        let c = self.casters.iter().find(|c| c.id == id)?;
        Some((c.spell?, c.elapsed, c.target))
    }
    /// Cancel the admitted spell without refunding MP or its paid recast.
    pub fn cancel_cast(&mut self, id: u32) -> Option<Event> {
        self.casters
            .iter_mut()
            .find(|c| c.id == id && id != 0)
            .and_then(cancel)
    }
    pub fn busy(self, id: u32) -> bool {
        self.casters
            .iter()
            .any(|c| c.id == id && (c.spell.is_some() || c.delay > 0))
    }
    pub fn arrive(&mut self) {
        self.casters = [Caster::default(); MAX_CASTERS];
    }
    pub fn prepare(&mut self, scene: u64, rounds: &[Option<Round>]) {
        for r in rounds.iter().flatten().filter(|r| eligible(scene, **r)) {
            let id = r.opponent.npc_id();
            if self.casters.iter().any(|c| c.id == id) {
                continue;
            }
            let Some(c) = self.casters.iter_mut().find(|c| c.id == 0) else {
                continue;
            };
            self.enabled = true;
            *c = Caster {
                id,
                mp: MP,
                delay: 180,
                hp: r.enemy_hp,
                ..Default::default()
            };
        }
        self.casters
            .sort_by_key(|c| if c.id == 0 { u32::MAX } else { c.id });
    }
    pub fn reconcile(&mut self, scene: u64, rounds: &[Option<Round>]) -> Vec<Event> {
        let mut events = vec![];
        for c in self.casters.iter_mut().filter(|c| c.id != 0) {
            let r = rounds
                .iter()
                .flatten()
                .find(|r| r.opponent.npc_id() == c.id && eligible(scene, **r));
            if r.is_none_or(|r| r.enemy_hp < c.hp) {
                if let Some(e) = cancel(c) {
                    events.push(e)
                }
            }
            if let Some(r) = r {
                c.hp = r.enemy_hp;
            } else {
                *c = Default::default();
            }
        }
        self.casters
            .sort_by_key(|c| if c.id == 0 { u32::MAX } else { c.id });
        events
    }
    pub fn needs_roll(self, id: u32, ctx: &Context) -> bool {
        self.casters.iter().find(|c| c.id == id).is_some_and(|c| {
            let s = if c.next_blind {
                Spell::Blind
            } else {
                Spell::Poison
            };
            c.spell.is_none()
                && c.delay <= 1
                && c.recasts[index(s)] <= 1
                && c.mp >= s.definition().mp
                && !ctx.asleep
                && !ctx.silenced
                && ctx.defender < 7
                && ctx.available[ctx.defender as usize]
                && ctx.in_range[ctx.defender as usize]
        })
    }
    /// The legacy recast of an actual caster's spell slot.
    pub fn recast(&self, id: u32, slot: usize) -> Option<u16> {
        self.casters
            .iter()
            .find(|c| c.id == id && id != 0)
            .and_then(|c| c.recasts.get(slot).copied())
    }
    pub fn tick(&mut self, contexts: &[Context]) -> Vec<Event> {
        let mut events = vec![];
        for c in self.casters.iter_mut().filter(|c| c.id != 0) {
            c.delay = c.delay.saturating_sub(1);
            for n in &mut c.recasts {
                *n = n.saturating_sub(1);
            }
            let Some(ctx) = contexts.iter().find(|v| v.id == c.id) else {
                continue;
            };
            if ctx.asleep || ctx.silenced {
                if let Some(e) = cancel(c) {
                    events.push(e)
                }
                continue;
            }
            if let Some(s) = c.spell {
                c.elapsed += 1;
                if c.elapsed >= s.definition().casting_ticks {
                    let target = c.target;
                    c.spell = None;
                    c.target = 0;
                    c.elapsed = 0;
                    c.delay = 180;
                    if ctx.available[target as usize] && ctx.in_range[target as usize] {
                        events.push(Event::Resolve(c.id, s, target));
                    }
                }
                continue;
            }
            let s = if c.next_blind {
                Spell::Blind
            } else {
                Spell::Poison
            };
            let d = s.definition();
            if c.delay > 0
                || c.recasts[index(s)] > 0
                || ctx.held[index(s)]
                || c.mp < d.mp
                || ctx.defender >= 7
                || !ctx.available[ctx.defender as usize]
                || !ctx.in_range[ctx.defender as usize]
            {
                continue;
            }
            if ctx.paralyzed {
                c.delay = 120;
                events.push(Event::Paralyzed(c.id));
                continue;
            }
            c.mp -= d.mp;
            c.spell = Some(s);
            c.target = ctx.defender;
            c.recasts[index(s)] = d.recast_ticks;
            c.next_blind = !c.next_blind;
            events.push(Event::Cast(c.id, s, c.target));
        }
        events
    }
    pub fn validate(self, scene: u64, rounds: &[Option<Round>], ready: bool) -> Result<(), String> {
        validate_definition()?;
        if !self.enabled {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Disabled field magic contains state".into())
            };
        }
        if !ready {
            return Err("Field magic requires shared control and recovery rules".into());
        }
        let mut prior = 0;
        for c in self.casters {
            if c.id == 0 {
                if c != Caster::default() {
                    return Err("Nonzero field caster tail".into());
                }
                continue;
            }
            if c.id <= prior
                || !ACTORS.contains(&c.id)
                || c.mp > MP
                || c.delay > 180
                || c.target > 6
                || c.recasts[0] > Spell::Poison.definition().recast_ticks
                || c.recasts[1] > Spell::Blind.definition().recast_ticks
                || c.spell.is_none() && (c.elapsed != 0 || c.target != 0)
                || c.spell.is_some_and(|s| {
                    ![Spell::Poison, Spell::Blind].contains(&s)
                        || c.elapsed >= s.definition().casting_ticks
                        || c.next_blind != (s == Spell::Poison)
                        || c.delay != 0
                        || c.recasts[index(s)] != s.definition().recast_ticks - c.elapsed
                })
                || !rounds.iter().flatten().any(|r| {
                    r.opponent.npc_id() == c.id && r.enemy_hp == c.hp && eligible(scene, *r)
                })
            {
                return Err("Invalid/orphaned field caster; preserve save".into());
            }
            prior = c.id;
        }
        let mut canonical = self;
        canonical
            .casters
            .sort_by_key(|c| if c.id == 0 { u32::MAX } else { c.id });
        if canonical != self {
            return Err("Noncanonical field caster order".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            return b;
        }
        b[..4].copy_from_slice(b"NFC1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16] = self.casters.iter().filter(|c| c.id != 0).count() as u8;
        for (i, c) in self.casters.iter().enumerate() {
            let at = 32 + i * 24;
            b[at..at + 4].copy_from_slice(&c.id.to_le_bytes());
            for (n, v) in [
                (4, c.mp),
                (6, c.spell.map_or(0, |s| s as u16)),
                (10, c.elapsed),
                (12, c.recasts[0]),
                (14, c.recasts[1]),
                (16, c.delay),
                (18, c.hp),
            ] {
                b[at + n..at + n + 2].copy_from_slice(&v.to_le_bytes());
            }
            b[at + 8] = c.target;
            b[at + 9] = u8::from(c.next_blind);
        }
        b
    }
    pub fn decode(
        b: &[u8],
        scene: u64,
        rounds: &[Option<Round>],
        ready: bool,
    ) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown field magic extent".into());
        }
        if b == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        if &b[..4] != b"NFC1"
            || b[4..8] != 1u32.to_le_bytes()
            || (b[8..16] != identity().to_le_bytes() && b[8..16] != legacy_identity().to_le_bytes())
            || b[16] as usize > MAX_CASTERS
            || b[17..32].iter().any(|v| *v != 0)
            || b[32 + b[16] as usize * 24..].iter().any(|v| *v != 0)
        {
            return Err("Unknown field magic record/revision; preserve save".into());
        }
        let mut s = Self {
            enabled: true,
            ..Default::default()
        };
        for (i, c) in s.casters.iter_mut().take(b[16] as usize).enumerate() {
            let at = 32 + i * 24;
            let word = |n| u16::from_le_bytes(b[at + n..at + n + 2].try_into().unwrap());
            if b[at + 9] > 1 || b[at + 20..at + 24] != [0; 4] {
                return Err("Unknown field caster flags".into());
            }
            *c = Caster {
                id: u32::from_le_bytes(b[at..at + 4].try_into().unwrap()),
                mp: word(4),
                spell: if word(6) == 0 {
                    None
                } else {
                    Some(Spell::decode(word(6))?)
                },
                target: b[at + 8],
                next_blind: b[at + 9] != 0,
                elapsed: word(10),
                recasts: [word(12), word(14)],
                delay: word(16),
                hp: word(18),
            };
            if c.id == 0 {
                return Err("Empty counted field caster".into());
            }
        }
        s.validate(scene, rounds, ready)?;
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn round() -> Round {
        let c = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::WhiteMage,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        Round::for_career(
            crate::practice::Opponent::Area(ACTORS[0]),
            crate::resources::caps(c).hp,
            c,
        )
        .unwrap()
    }
    fn context() -> Context {
        Context {
            id: ACTORS[0],
            asleep: false,
            silenced: false,
            paralyzed: false,
            defender: 0,
            available: [true; 7],
            in_range: [true; 7],
            held: [false; 2],
        }
    }
    fn paid() -> (State, Round) {
        let r = round();
        let mut s = State::default();
        s.prepare(1, &[Some(r)]);
        for _ in 0..179 {
            assert!(s.tick(&[context()]).is_empty());
        }
        assert_eq!(
            s.tick(&[context()]),
            [Event::Cast(ACTORS[0], Spell::Poison, 0)]
        );
        assert_eq!(s.mp(ACTORS[0]), Some(95));
        (s, r)
    }
    #[test]
    fn paid_cast_continue_rotation_targets_finite_mp_and_strict_codecs() {
        let (mut s, r) = paid();
        for _ in 0..31 {
            s.tick(&[context()]);
        }
        let bytes = s.encode();
        assert_eq!(bytes.len(), 296);
        let mut continued = State::decode(&bytes, 1, &[Some(r)], true).unwrap();
        assert_eq!(continued, s);
        let mut predecessor = bytes;
        predecessor[8..16].copy_from_slice(&legacy_identity().to_le_bytes());
        assert_eq!(
            State::decode(&predecessor, 1, &[Some(r)], true).unwrap(),
            s,
            "the previous field-caster policy identity remains readable"
        );
        let mut ctx = context();
        ctx.defender = 1;
        for _ in 31..59 {
            assert!(s.tick(&[context()]).is_empty());
            continued.tick(&[context()]);
        }
        assert_eq!(
            s.tick(&[ctx]),
            [Event::Resolve(ACTORS[0], Spell::Poison, 0)]
        );
        continued.tick(&[context()]);
        assert_eq!(s, continued);
        for _ in 0..179 {
            assert!(s.tick(&[context()]).is_empty());
        }
        assert_eq!(
            s.tick(&[context()]),
            [Event::Cast(ACTORS[0], Spell::Blind, 0)]
        );
        assert_eq!(s.mp(ACTORS[0]), Some(90));
        assert_eq!(s.drain_mp(ACTORS[0], 999), 90);
        s.prepare(1, &[Some(r)]);
        assert_eq!(s.mp(ACTORS[0]), Some(0));
        for at in [
            0, 4, 8, 16, 17, 32, 36, 38, 40, 41, 42, 44, 47, 48, 50, 52, 295,
        ] {
            let mut bad = bytes;
            bad[at] ^= 128;
            assert!(
                State::decode(&bad, 1, &[Some(r)], true).is_err(),
                "offset {at}"
            );
        }
        assert!(State::decode(&bytes, 1, &[Some(r)], false).is_err());
        assert!(State::decode(&bytes, 1, &[], true).is_err());
        s.reconcile(1, &[]);
        assert!(s.enabled());
        assert_eq!(s.mp(ACTORS[0]), None);
        assert_eq!(State::decode(&s.encode(), 1, &[], true).unwrap(), s);
    }
    #[test]
    fn interruption_paralysis_sleep_silence_and_lost_target_never_refund_or_retarget() {
        let (mut s, mut r) = paid();
        r.enemy_hp -= 1;
        assert_eq!(
            s.reconcile(1, &[Some(r)]),
            [Event::Interrupted(ACTORS[0], Spell::Poison)]
        );
        assert_eq!(s.mp(ACTORS[0]), Some(95));
        assert!(s.casting(ACTORS[0]).is_none());
        let cd = s.casters[0].recasts[0];
        assert_eq!(cd, 300);
        for asleep in [true, false] {
            let (mut s, _) = paid();
            let mut ctx = context();
            ctx.asleep = asleep;
            ctx.silenced = !asleep;
            assert_eq!(
                s.tick(&[ctx]),
                [Event::Interrupted(ACTORS[0], Spell::Poison)]
            );
            assert_eq!(s.mp(ACTORS[0]), Some(95));
            assert!(s.casters[0].recasts[0] > 0);
        }
        let mut s = State::default();
        s.prepare(1, &[Some(round())]);
        s.casters[0].delay = 1;
        let mut ctx = context();
        ctx.paralyzed = true;
        assert_eq!(s.tick(&[ctx]), [Event::Paralyzed(ACTORS[0])]);
        assert_eq!(s.mp(ACTORS[0]), Some(100));
        assert_eq!(s.casters[0].recasts, [0; 2]);
        assert_eq!(s.casters[0].delay, 120);
        let (mut s, _) = paid();
        for _ in 0..59 {
            s.tick(&[context()]);
        }
        let mut ctx = context();
        ctx.available[0] = false;
        ctx.defender = 1;
        assert!(s.tick(&[ctx]).is_empty());
        assert_eq!(s.mp(ACTORS[0]), Some(95));
        assert!(s.casting(ACTORS[0]).is_none());
        let mut s = State::default();
        s.prepare(1, &[Some(round())]);
        s.casters[0].delay = 1;
        let mut ctx = context();
        ctx.in_range[0] = false;
        assert!(s.tick(&[ctx]).is_empty());
        assert_eq!(s.mp(ACTORS[0]), Some(100));
        s.arrive();
        assert!(s.enabled());
        assert!(s.ids().next().is_none());
    }
}
