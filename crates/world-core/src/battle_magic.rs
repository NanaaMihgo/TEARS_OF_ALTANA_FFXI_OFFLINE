//! Independently authored bounded enemy casting and party Sleep. No server code.
//! Documented spell timing; MP pools, rotation, impact and interruption are authored.
use crate::{battle_group::Group, enemies::Reference, practice::Round};
use std::sync::OnceLock;
pub const RECORD_SIZE: usize = 160;
const SOURCE: &str = include_str!("../content/campaign/battle_magic.txt");
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Spell {
    Freeze = 1,
    SleepgaII = 2,
    Stone = 3,
}
impl Spell {
    pub fn label(self) -> &'static str {
        match self {
            Self::Freeze => "Freeze",
            Self::SleepgaII => "Sleepga II",
            Self::Stone => "Stone",
        }
    }
    pub fn mp(self) -> u16 {
        match self {
            Self::Freeze => 307,
            Self::SleepgaII => 58,
            Self::Stone => crate::spellbook::Spell::Stone.definition().mp,
        }
    }
    pub fn cast_ticks(self) -> u16 {
        match self {
            Self::Freeze => 1065,
            Self::SleepgaII => 210,
            Self::Stone => crate::spellbook::Spell::Stone.definition().casting_ticks,
        }
    }
    pub fn recast_ticks(self) -> u16 {
        match self {
            Self::Freeze => 2490,
            Self::SleepgaII => 2700,
            Self::Stone => crate::spellbook::Spell::Stone.definition().recast_ticks,
        }
    }
    fn index(self) -> usize {
        self as usize - 1
    }
    fn decode(v: u8) -> Result<Self, String> {
        match v {
            1 => Ok(Self::Freeze),
            2 => Ok(Self::SleepgaII),
            3 => Ok(Self::Stone),
            _ => Err("Unknown enemy spell; preserve save".into()),
        }
    }
}
#[derive(Clone, Debug)]
pub struct Policy {
    pub reference: Reference,
    pub scene: u64,
    pub actors: [u32; 3],
    pub mp: [u16; 3],
    pub freeze_damage: u16,
    pub stone_damage: u16,
}
impl Policy {
    pub fn parse(source: &str) -> Result<Self, String> {
        let mut lines = source
            .lines()
            .filter(|s| !s.is_empty() && !s.starts_with('#'));
        if lines.next() != Some("FFXI_BATTLE_MAGIC 1") {
            return Err("Unknown enemy magic catalog".into());
        }
        let row = lines.next().ok_or("Missing enemy magic policy")?;
        let f: Vec<_> = row.split_whitespace().collect();
        if f.len() != 12
            || f[0] != "policy"
            || !["sandoria.feiyin.casters", "sandoria.royal.casters"].contains(&f[3])
            || lines.next().is_some()
        {
            return Err("Invalid enemy magic policy row".into());
        }
        let n = |s: &str| -> Result<u32, String> {
            s.strip_prefix("0x")
                .map_or_else(|| s.parse(), |s| u32::from_str_radix(s, 16))
                .map_err(|_| "Invalid enemy magic integer".into())
        };
        let reference = Reference {
            id: n(f[1])?,
            revision: n(f[2])?,
            fingerprint: crate::area::fingerprint(row.as_bytes())
                ^ if f[3] == "sandoria.feiyin.casters" {
                    timing_identity()
                } else {
                    crate::area::fingerprint(b"royal-casters-v1:dummy0:two-BLM-sleepgaII-freeze:paid-MP:no-manafont:think480;start720/960;per-caster-aoe;interrupt-and-control")
                },
        };
        let scene = u64::from_str_radix(f[4], 16).map_err(|_| "Invalid enemy magic scene")?;
        let actors = [n(f[5])?, n(f[6])?, n(f[7])?];
        let small = |s| -> Result<u16, String> {
            u16::try_from(n(s)?).map_err(|_| "Enemy magic value overflow".into())
        };
        let mp = [small(f[8])?, small(f[9])?, small(f[9])?];
        let policy = Self {
            reference,
            scene,
            actors,
            mp,
            freeze_damage: small(f[10])?,
            stone_damage: small(f[11])?,
        };
        let royal = f[3] == "sandoria.royal.casters";
        if reference.id != if royal { 2 } else { 1 }
            || reference.revision != 1
            || scene == 0
            || actors
                .iter()
                .enumerate()
                .any(|(i, id)| if royal && i == 0 { *id != 0 } else { *id <= 3 })
            || actors[0] == actors[1]
            || actors[0] == actors[2]
            || actors[1] == actors[2]
            || (royal && mp[0] != 0)
            || mp[usize::from(royal)..].contains(&0)
            || policy.freeze_damage == 0
            || policy.stone_damage == 0
        {
            return Err("Invalid enemy magic values".into());
        }
        Ok(policy)
    }
}
impl Policy {
    fn rotates(&self, i: usize) -> bool {
        self.reference.id == 2 || i == 0
    }
    fn font_eligible(&self, i: usize) -> bool {
        self.reference.id == 1 && i == 0
    }
}
pub fn policy(id: u32) -> Result<&'static Policy, String> {
    match id {
        1 => builtin(),
        2 => {
            static P: OnceLock<Result<Policy, String>> = OnceLock::new();
            P.get_or_init(|| Policy::parse(include_str!("../content/campaign/royal-magic.txt")))
                .as_ref()
                .map_err(Clone::clone)
        }
        _ => Err("Unknown enemy magic policy; preserve save".into()),
    }
}
fn resolve(reference: Reference) -> Result<&'static Policy, String> {
    let p = policy(reference.id)?;
    if p.reference != reference {
        return Err("Unknown enemy magic revision; preserve save".into());
    }
    Ok(p)
}
fn timing_identity() -> u64 {
    crate::area::fingerprint(b"enemy-magic-v1:60Hz:Freeze307/1065/2490;SleepgaII58/210/2700/5400;Stone4/30/120;range20;aoe10;manafont1800/free/no-damage-interrupt;paid-start/recast-impact;think480;start360/720/960;boss-sleep-freeze;stone-sorcerers;damage-interrupt;boss-font50percent-once")
}
/// Gate N4 (engine-authored balance, docs/CAMPAIGN.md "Battlefield
/// balance"): an enemy caster's damage spell (the Fei'Yin and Royal casters'
/// Stone and Freeze, flat authored impacts) loses
/// `SPELL_LEVEL_STEP_PERCENT` per level its target stands above the caster,
/// down to `SPELL_LEVEL_FLOOR_PERCENT`. A target at or below the caster's
/// level takes the authored impact unchanged (San d'Oria's lv 50 fights and a
/// solo lv 50 character are unaffected); the earned limit breaks are what
/// make the rank-5 casters survivable, as the melee level corrections already
/// do for their swings.
pub const SPELL_LEVEL_STEP_PERCENT: u32 = 8;
pub const SPELL_LEVEL_FLOOR_PERCENT: u32 = 40;
pub fn level_corrected(amount: u16, caster_level: u8, target_level: u8) -> u16 {
    let above = u32::from(target_level.saturating_sub(caster_level));
    let pct = 100u32
        .saturating_sub(above * SPELL_LEVEL_STEP_PERCENT)
        .max(SPELL_LEVEL_FLOOR_PERCENT);
    if pct == 100 || amount == 0 {
        return amount;
    }
    ((u32::from(amount) * pct + 50) / 100).max(1) as u16
}
pub fn builtin() -> Result<&'static Policy, String> {
    static P: OnceLock<Result<Policy, String>> = OnceLock::new();
    P.get_or_init(|| Policy::parse(SOURCE))
        .as_ref()
        .map_err(Clone::clone)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Caster {
    id: u32,
    mp: u16,
    spell: u8,
    target: u8,
    elapsed: u16,
    delay: u16,
    hp: u16,
    recasts: [u16; 3],
    font: u16,
    font_used: bool,
    next: u8,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    policy: Option<Reference>,
    active: bool,
    casters: [Caster; 3],
    sleep: [u16; 7],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Cast(u32, Spell, u8),
    Interrupted(u32, Spell),
    Impact(u32, Spell, u8, u16),
    Manafont(u32),
    Slept(u8),
    Woke(u8),
}
/// World-derived positions/visibility stay out of durable state.
#[derive(Clone, Copy)]
pub struct Targets {
    pub available: [bool; 7],
    pub in_range: [[bool; 7]; 3],
    pub area: [[bool; 7]; 3],
    pub defender: u8,
}
impl State {
    pub fn used(self) -> bool {
        self.policy.is_some()
    }
    pub fn active(self) -> bool {
        self.active
    }
    pub fn sleep_ticks(self, target: u8) -> u16 {
        self.sleep.get(usize::from(target)).copied().unwrap_or(0)
    }
    pub fn asleep(self, target: u8) -> bool {
        self.sleep_ticks(target) > 0
    }
    pub(crate) fn reduce_sleep(&mut self, target: u8, divisor: u16) {
        if let Some(t) = self.sleep.get_mut(usize::from(target)) {
            *t /= divisor.max(1);
        }
    }
    pub fn wake(&mut self, target: u8) -> bool {
        let Some(t) = self.sleep.get_mut(usize::from(target)) else {
            return false;
        };
        let was = *t > 0;
        *t = 0;
        was
    }
    pub fn casting(self, id: u32) -> Option<(Spell, u16, u8)> {
        let c = self.casters.iter().find(|c| c.id == id)?;
        Some((Spell::decode(c.spell).ok()?, c.elapsed, c.target))
    }
    /// Cancel a paid cast whose typed world recipient ceased to exist. The
    /// caster keeps every spent MP and existing recast; no fallback retarget.
    pub(crate) fn cancel_cast(&mut self, id: u32) -> Option<Event> {
        let caster = self
            .casters
            .iter_mut()
            .find(|c| c.id == id && c.spell != 0)?;
        let spell = Spell::decode(caster.spell).ok()?;
        caster.spell = 0;
        caster.elapsed = 0;
        caster.target = 0;
        caster.delay = 480;
        Some(Event::Interrupted(id, spell))
    }
    pub fn manafont_ticks(self, id: u32) -> u16 {
        self.casters
            .iter()
            .find(|c| c.id == id)
            .map_or(0, |c| c.font)
    }
    pub(crate) fn drain_mp(&mut self, id: u32, requested: u16) -> u16 {
        let Some(c) = self.casters.iter_mut().find(|c| c.id == id) else {
            return 0;
        };
        let n = c.mp.min(requested);
        c.mp -= n;
        n
    }
    pub fn mp(self, id: u32) -> Option<u16> {
        self.casters.iter().find(|c| c.id == id).map(|c| c.mp)
    }
    pub fn begin(group: Group, primary: Round) -> Result<Self, String> {
        if group.magic_policy().is_none() {
            return Ok(Self::default());
        }
        let p = policy(group.magic_policy().ok_or("Missing magic policy")?)?;
        if group.magic_policy() != Some(p.reference.id) {
            return Err("Unknown battlefield magic policy".into());
        }
        let rounds = group.rounds(Some(primary));
        let mut value = Self {
            policy: Some(p.reference),
            active: true,
            ..Self::default()
        };
        for (i, c) in value.casters.iter_mut().enumerate() {
            if p.actors[i] == 0 {
                continue;
            }
            let r = rounds
                .iter()
                .flatten()
                .find(|r| r.opponent.npc_id() == p.actors[i])
                .ok_or("Missing caster encounter")?;
            *c = Caster {
                id: p.actors[i],
                mp: p.mp[i],
                delay: [360, 720, 960][i],
                hp: r.enemy_hp,
                next: if p.rotates(i) { 2 } else { 3 },
                ..Caster::default()
            };
        }
        Ok(value)
    }
    pub fn reconcile(&mut self, group: Group, primary: Option<Round>) -> Vec<Event> {
        if !self.active {
            return vec![];
        }
        if !group.active() {
            self.active = false;
            self.casters = [Caster::default(); 3];
            self.sleep = [0; 7];
            return vec![];
        }
        let rounds = group.rounds(primary);
        let mut events = Vec::new();
        for c in &mut self.casters {
            let r = rounds
                .iter()
                .flatten()
                .find(|r| r.opponent.npc_id() == c.id);
            let hp = r.map_or(0, |r| r.enemy_hp);
            let stopped = r.is_none_or(|r| !r.active());
            if c.spell != 0 && (stopped || hp < c.hp && c.font == 0) {
                events.push(Event::Interrupted(
                    c.id,
                    Spell::decode(c.spell).expect("checked spell"),
                ));
                c.spell = 0;
                c.elapsed = 0;
                c.target = 0;
                c.delay = 480;
            }
            c.hp = hp;
        }
        events
    }
    pub fn tick(
        &mut self,
        group: Group,
        primary: Option<Round>,
        targets: Targets,
    ) -> Result<Vec<Event>, String> {
        self.tick_with_sleep(group, primary, targets, &[])
    }
    /// External current-life sleep augments the frozen Control field without
    /// copying a timer into this record or suspending its independent clocks.
    pub fn tick_with_sleep(
        &mut self,
        group: Group,
        primary: Option<Round>,
        targets: Targets,
        external_asleep: &[u32],
    ) -> Result<Vec<Event>, String> {
        self.tick_controlled_with_sleep(group, primary, targets, [false; 3], external_asleep)
    }
    #[allow(dead_code)] // Retained compatibility wrapper; the live adapter adds sleep context.
    pub(crate) fn tick_controlled(
        &mut self,
        group: Group,
        primary: Option<Round>,
        targets: Targets,
        paralyzed: [bool; 3],
    ) -> Result<Vec<Event>, String> {
        self.tick_controlled_with_sleep(group, primary, targets, paralyzed, &[])
    }
    pub(crate) fn tick_controlled_with_sleep(
        &mut self,
        group: Group,
        primary: Option<Round>,
        targets: Targets,
        paralyzed: [bool; 3],
        external_asleep: &[u32],
    ) -> Result<Vec<Event>, String> {
        self.tick_with_defenders(
            group,
            primary,
            targets,
            paralyzed,
            [targets.defender; 3],
            external_asleep,
        )
    }
    /// World-derived per-caster recipients, used only at new-cast admission.
    /// `targets.area[i]` must be centered on that caster's stored cast target,
    /// or on `defenders[i]` when idle. Paid casts retain their saved target.
    #[allow(dead_code)] // Retained compatibility wrapper; the live adapter adds sleep context.
    pub(crate) fn tick_per_enemy(
        &mut self,
        group: Group,
        primary: Option<Round>,
        targets: Targets,
        paralyzed: [bool; 3],
        defenders: [u8; 3],
    ) -> Result<Vec<Event>, String> {
        self.tick_per_enemy_with_sleep(group, primary, targets, paralyzed, defenders, &[])
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_per_enemy_with_sleep(
        &mut self,
        group: Group,
        primary: Option<Round>,
        targets: Targets,
        paralyzed: [bool; 3],
        defenders: [u8; 3],
        external_asleep: &[u32],
    ) -> Result<Vec<Event>, String> {
        if defenders.into_iter().any(|target| target > 6) {
            return Err("Unknown per-caster defender".into());
        }
        self.tick_with_defenders(
            group,
            primary,
            targets,
            paralyzed,
            defenders,
            external_asleep,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn tick_with_defenders(
        &mut self,
        group: Group,
        primary: Option<Round>,
        targets: Targets,
        paralyzed: [bool; 3],
        defenders: [u8; 3],
        external_asleep: &[u32],
    ) -> Result<Vec<Event>, String> {
        let mut events = self.reconcile(group, primary);
        if !self.active {
            return Ok(events);
        }
        let p = resolve(self.policy.ok_or("Missing caster policy")?)?;
        for (i, t) in self.sleep.iter_mut().enumerate() {
            if !targets.available[i] {
                *t = 0
            } else if *t > 0 {
                *t -= 1;
                if *t == 0 {
                    events.push(Event::Woke(i as u8));
                }
            }
        }
        for (i, c) in self.casters.iter_mut().enumerate() {
            c.font = c.font.saturating_sub(1);
            for r in &mut c.recasts {
                *r = r.saturating_sub(1)
            }
            if c.hp == 0 {
                continue;
            }
            if external_asleep.contains(&c.id)
                || group.controls.asleep(c.id)
                || group.controls.silenced(c.id)
                || group.controls.stunned(c.id)
            {
                if c.spell != 0 {
                    events.push(Event::Interrupted(c.id, Spell::decode(c.spell)?));
                    c.spell = 0;
                    c.elapsed = 0;
                    c.target = 0;
                    c.delay = 480;
                }
                continue;
            }
            if p.font_eligible(i) && !c.font_used {
                let r = group
                    .rounds(primary)
                    .into_iter()
                    .flatten()
                    .find(|r| r.opponent.npc_id() == c.id)
                    .ok_or("Missing boss round")?;
                if u32::from(r.enemy_hp) * 2 <= u32::from(r.max_hp()) {
                    c.font_used = true;
                    c.font = 1800;
                    events.push(Event::Manafont(c.id));
                }
            }
            if c.spell != 0 {
                let spell = Spell::decode(c.spell)?;
                if !targets.available[usize::from(c.target)]
                    || !targets.in_range[i][usize::from(c.target)]
                {
                    events.push(Event::Interrupted(c.id, spell));
                    c.spell = 0;
                    c.elapsed = 0;
                    c.target = 0;
                    c.delay = 480;
                    continue;
                }
                c.elapsed += 1;
                if c.elapsed == spell.cast_ticks() && paralyzed[i] {
                    events.push(Event::Interrupted(c.id, spell));
                    c.recasts[spell.index()] = spell.recast_ticks();
                    c.spell = 0;
                    c.elapsed = 0;
                    c.target = 0;
                    c.delay = 480;
                    continue;
                }
                if c.elapsed == spell.cast_ticks() {
                    let target = c.target;
                    let amount = match spell {
                        Spell::Freeze => p.freeze_damage,
                        Spell::Stone => p.stone_damage,
                        Spell::SleepgaII => 0,
                    };
                    if spell == Spell::SleepgaII {
                        for (j, near) in targets.area[i].into_iter().enumerate() {
                            if near && targets.available[j] {
                                self.sleep[j] = 5400;
                                events.push(Event::Slept(j as u8));
                            }
                        }
                    }
                    events.push(Event::Impact(c.id, spell, target, amount));
                    c.recasts[spell.index()] = spell.recast_ticks();
                    c.spell = 0;
                    c.elapsed = 0;
                    c.target = 0;
                    c.delay = 480;
                    if p.rotates(i) {
                        c.next = if spell == Spell::SleepgaII { 1 } else { 2 };
                    }
                }
                continue;
            }
            if c.delay > 0 {
                c.delay -= 1;
                continue;
            }
            let spell = Spell::decode(c.next)?;
            let target = usize::from(defenders[i]);
            if c.recasts[spell.index()] != 0
                || !targets.available[target]
                || !targets.in_range[i][target]
                || c.mp < spell.mp() && c.font == 0
            {
                continue;
            }
            if c.font == 0 {
                c.mp -= spell.mp();
            }
            c.spell = spell as u8;
            c.target = defenders[i];
            c.elapsed = 0;
            events.push(Event::Cast(c.id, spell, c.target));
        }
        Ok(events)
    }
    pub fn validate(
        self,
        group: Group,
        primary: Option<Round>,
        scene: u64,
        party: crate::party::Party,
    ) -> Result<(), String> {
        if !self.used() {
            return if self == Self::default() && group.magic_policy().is_none() {
                Ok(())
            } else {
                Err("Missing enemy magic state; preserve save".into())
            };
        }
        let p = resolve(self.policy.ok_or("Missing caster policy")?)?;
        if self.policy != Some(p.reference) {
            return Err("Unknown enemy magic revision; preserve save".into());
        }
        if self.active != (group.active() && group.magic_policy().is_some()) {
            return Err("Enemy magic/formation mismatch".into());
        }
        if !self.active {
            return if self.casters == [Caster::default(); 3] && self.sleep == [0; 7] {
                Ok(())
            } else {
                Err("Inactive enemy magic has live state".into())
            };
        }
        if scene != p.scene || group.magic_policy() != Some(p.reference.id) {
            return Err("Enemy magic scene/policy mismatch".into());
        }
        let rounds = group.rounds(primary);
        for (i, c) in self.casters.iter().enumerate() {
            if p.actors[i] == 0 {
                if *c != Caster::default() {
                    return Err("Unused caster slot has live state".into());
                }
                continue;
            }
            let r = rounds
                .iter()
                .flatten()
                .find(|r| r.opponent.npc_id() == c.id)
                .ok_or("Caster absent from battlefield")?;
            if c.id != p.actors[i]
                || c.mp > p.mp[i]
                || c.hp != r.enemy_hp
                || c.delay > 960
                || c.font > 1800
                || c.font > 0 && !c.font_used
                || !p.font_eligible(i) && (c.font_used || c.font > 0)
                || c.next != 3 && !p.rotates(i)
                || ![1, 2].contains(&c.next) && p.rotates(i)
                || c.target > 6
            {
                return Err("Invalid enemy caster state".into());
            }
            if c.recasts
                .iter()
                .enumerate()
                .any(|(j, n)| *n > Spell::decode(j as u8 + 1).unwrap().recast_ticks())
            {
                return Err("Invalid enemy recast".into());
            }
            if c.spell == 0 {
                if c.elapsed != 0 || c.target != 0 {
                    return Err("Idle enemy has a cast target".into());
                }
            } else {
                let s = Spell::decode(c.spell)?;
                if c.elapsed >= s.cast_ticks()
                    || !r.active()
                    || c.recasts[s.index()] > 0
                    || (p.rotates(i) && s == Spell::Stone || !p.rotates(i) && s != Spell::Stone)
                    || c.target > 0 && !party.is_active(crate::party::Member::decode(c.target)?)
                {
                    return Err("Invalid pending enemy spell".into());
                }
            }
        }
        for (i, t) in self.sleep.iter().enumerate() {
            if *t > 5400
                || i > 0 && *t > 0 && !party.is_active(crate::party::Member::decode(i as u8)?)
            {
                return Err("Invalid party Sleep".into());
            }
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return b;
        }
        b[..8].copy_from_slice(b"FFXIBMAG");
        b[8..12].copy_from_slice(&1u32.to_le_bytes());
        b[12] = u8::from(self.active);
        b[16..32].copy_from_slice(&self.policy.unwrap().encode());
        for (c, row) in self.casters.iter().zip(b[32..128].as_chunks_mut::<32>().0) {
            row[..4].copy_from_slice(&c.id.to_le_bytes());
            row[4..6].copy_from_slice(&c.mp.to_le_bytes());
            row[6] = c.spell;
            row[7] = c.target;
            for (v, at) in [
                c.elapsed,
                c.delay,
                c.hp,
                c.recasts[0],
                c.recasts[1],
                c.recasts[2],
                c.font,
            ]
            .into_iter()
            .zip([8, 10, 12, 14, 16, 18, 20])
            {
                row[at..at + 2].copy_from_slice(&v.to_le_bytes());
            }
            row[22] = u8::from(c.font_used);
            row[23] = c.next;
        }
        for (t, row) in self.sleep.iter().zip(b[128..142].as_chunks_mut::<2>().0) {
            row.copy_from_slice(&t.to_le_bytes())
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid enemy magic extent".into());
        }
        if b == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        if &b[..8] != b"FFXIBMAG"
            || b[8..12] != 1u32.to_le_bytes()
            || b[12] > 1
            || b[13..16] != [0; 3]
            || b[142..].iter().any(|v| *v != 0)
        {
            return Err("Invalid enemy magic header/padding".into());
        }
        let mut s = Self {
            policy: Some(Reference {
                id: u32::from_le_bytes(b[16..20].try_into().unwrap()),
                revision: u32::from_le_bytes(b[20..24].try_into().unwrap()),
                fingerprint: u64::from_le_bytes(b[24..32].try_into().unwrap()),
            }),
            active: b[12] == 1,
            ..Self::default()
        };
        resolve(s.policy.ok_or("Missing caster policy")?)?;
        for (c, row) in s.casters.iter_mut().zip(b[32..128].as_chunks::<32>().0) {
            if row[22] > 1 || row[24..] != [0; 8] {
                return Err("Noncanonical enemy caster flags/padding".into());
            }
            let n = |at| u16::from_le_bytes(row[at..at + 2].try_into().unwrap());
            *c = Caster {
                id: u32::from_le_bytes(row[..4].try_into().unwrap()),
                mp: n(4),
                spell: row[6],
                target: row[7],
                elapsed: n(8),
                delay: n(10),
                hp: n(12),
                recasts: [n(14), n(16), n(18)],
                font: n(20),
                font_used: row[22] == 1,
                next: row[23],
            };
        }
        for (t, row) in s.sleep.iter_mut().zip(b[128..142].as_chunks::<2>().0) {
            *t = u16::from_le_bytes(*row)
        }
        if s.encode() != b {
            return Err("Noncanonical enemy magic".into());
        }
        Ok(s)
    }
}

impl Event {
    pub fn line(self) -> String {
        let who = |id| {
            if id == crate::nation_mission::royal::SKELETONS[1] {
                "Corrupted Soffeil"
            } else if id == crate::nation_mission::royal::SKELETONS[2] {
                "Corrupted Ulbrig"
            } else if id == builtin().expect("checked magic").actors[0] {
                "Archlich Taber'quoan"
            } else {
                "Ancient Sorcerer"
            }
        };
        let target = |t| {
            if t == 0 {
                "You"
            } else {
                crate::party_battle::label(
                    crate::party::Member::decode(t).expect("checked party target"),
                )
            }
        };
        match self {
            Self::Cast(id, s, t) => {
                format!("{} starts casting {} on {}.", who(id), s.label(), target(t))
            }
            Self::Interrupted(id, s) => format!("{}'s {} was interrupted.", who(id), s.label()),
            Self::Impact(id, s, t, n) => {
                if n == 0 {
                    format!("{} casts {}.", who(id), s.label())
                } else {
                    format!("{}'s {} hits {} for {n}.", who(id), s.label(), target(t))
                }
            }
            Self::Manafont(id) => format!("{} uses Manafont.", who(id)),
            Self::Slept(t) => format!("{} fell asleep.", target(t)),
            Self::Woke(t) => format!(
                "{} {}.",
                target(t),
                if t == 0 { "wake up" } else { "wakes up" }
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (crate::jobs::Career, Group, Round, State, Targets) {
        let career = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let f = crate::battle_group::builtin().unwrap().current(4).unwrap();
        let r =
            Round::for_career(crate::practice::Opponent::Area(f.members[0]), 100, career).unwrap();
        let g = Group::begin(f, r, career).unwrap();
        let s = State::begin(g, r).unwrap();
        let targets = Targets {
            available: [true, false, false, false, false, false, false],
            in_range: [[true; 7]; 3],
            area: [[true; 7]; 3],
            defender: 0,
        };
        (career, g, r, s, targets)
    }
    fn eab1_two_casters() -> (crate::jobs::Career, Group, Round, State, Targets) {
        let (mut career, _, _, _, mut targets) = fixture();
        for member in [
            crate::party::Member::SanDoriaVanguard,
            crate::party::Member::SanDoriaGuardian,
        ] {
            career.recruit_companion(member).unwrap();
            career.invite_companion(member).unwrap();
        }
        let f = crate::battle_group::builtin().unwrap().current(7).unwrap();
        let round =
            Round::for_career(crate::practice::Opponent::Area(f.members[0]), 100, career).unwrap();
        let group = Group::begin(f, round, career).unwrap();
        let mut state = State::begin(group, round).unwrap();
        // Controlled ready clocks; MP, policy, cast duration and recasts remain real.
        state.casters[1].delay = 0;
        state.casters[2].delay = 0;
        targets.available[1] = true;
        targets.available[2] = true;
        targets.area = [[false; 7]; 3];
        targets.area[1][1] = true;
        targets.area[2][2] = true;
        (career, group, round, state, targets)
    }
    #[test]
    fn eab1_per_enemy_casts_pay_independently_and_keep_paid_targets_after_continue() {
        let (career, group, round, mut state, targets) = eab1_two_casters();
        let a = crate::nation_mission::royal::SKELETONS[1];
        let b = crate::nation_mission::royal::SKELETONS[2];
        let initial = [state.mp(a).unwrap(), state.mp(b).unwrap()];
        let events = state
            .tick_per_enemy(group, Some(round), targets, [false; 3], [0, 1, 2])
            .unwrap();
        assert_eq!(
            events,
            vec![
                Event::Cast(a, Spell::SleepgaII, 1),
                Event::Cast(b, Spell::SleepgaII, 2)
            ]
        );
        assert_eq!(state.mp(a), Some(initial[0] - Spell::SleepgaII.mp()));
        assert_eq!(state.mp(b), Some(initial[1] - Spell::SleepgaII.mp()));
        let paid = state.encode();
        let mut resumed = State::decode(&paid).unwrap();
        resumed
            .validate(group, Some(round), policy(2).unwrap().scene, career.party())
            .unwrap();
        for _ in 0..Spell::SleepgaII.cast_ticks() - 1 {
            // New enmity recipients are reversed, but these casts are already paid.
            let events = resumed
                .tick_per_enemy(group, Some(round), targets, [false; 3], [0, 2, 1])
                .unwrap();
            assert!(!events
                .iter()
                .any(|event| matches!(event, Event::Impact(..))));
        }
        let events = resumed
            .tick_per_enemy(group, Some(round), targets, [false; 3], [0, 2, 1])
            .unwrap();
        assert_eq!(
            events,
            vec![
                Event::Slept(1),
                Event::Impact(a, Spell::SleepgaII, 1, 0),
                Event::Slept(2),
                Event::Impact(b, Spell::SleepgaII, 2, 0)
            ]
        );
        assert!(!resumed.asleep(0));
        assert_eq!(resumed.mp(a), Some(initial[0] - Spell::SleepgaII.mp()));
        assert_eq!(resumed.mp(b), Some(initial[1] - Spell::SleepgaII.mp()));
        assert_eq!(State::decode(&resumed.encode()).unwrap(), resumed);
    }
    #[test]
    fn eab1_per_enemy_admission_checks_own_range_and_pending_cast_own_recipient() {
        let (_, group, round, mut state, mut targets) = eab1_two_casters();
        let a = crate::nation_mission::royal::SKELETONS[1];
        let b = crate::nation_mission::royal::SKELETONS[2];
        let initial = state;
        assert!(state
            .tick_per_enemy(group, Some(round), targets, [false; 3], [0, 7, 2])
            .is_err());
        assert_eq!(state, initial);
        targets.in_range[1][1] = false;
        let events = state
            .tick_per_enemy(group, Some(round), targets, [false; 3], [0, 1, 2])
            .unwrap();
        assert_eq!(events, vec![Event::Cast(b, Spell::SleepgaII, 2)]);
        assert_eq!(state.mp(a), initial.mp(a));
        let paid = state.mp(b);
        targets.in_range[1][1] = true;
        targets.available[2] = false;
        let events = state
            .tick_per_enemy(group, Some(round), targets, [false; 3], [0, 1, 1])
            .unwrap();
        assert_eq!(
            events,
            vec![
                Event::Cast(a, Spell::SleepgaII, 1),
                Event::Interrupted(b, Spell::SleepgaII)
            ]
        );
        assert_eq!(
            state.mp(b),
            paid,
            "lost paid target cannot redirect or refund"
        );
        assert_eq!(state.casting(a), Some((Spell::SleepgaII, 0, 1)));
        assert_eq!(state.casting(b), None);
    }
    #[test]
    fn eab1_per_enemy_adapter_preserves_legacy_wrapper_events_and_bytes() {
        let (_, group, round, state, targets) = fixture();
        let mut legacy = state;
        let mut adapted = state;
        for tick in 0..2400 {
            let old = legacy.tick(group, Some(round), targets).unwrap();
            let new = adapted
                .tick_per_enemy(
                    group,
                    Some(round),
                    targets,
                    [false; 3],
                    [targets.defender; 3],
                )
                .unwrap();
            assert_eq!(old, new, "tick {tick}");
            assert_eq!(legacy.encode(), adapted.encode(), "tick {tick}");
            if tick == 400 {
                adapted = State::decode(&adapted.encode()).unwrap();
            }
        }
    }
    #[test]
    fn royal_two_casters_pay_independently_and_preserve_per_caster_area_and_resume() {
        let (c, _, _, _, mut t) = fixture();
        let f = crate::battle_group::builtin().unwrap().current(7).unwrap();
        let r = Round::for_career(crate::practice::Opponent::Area(f.members[0]), 100, c).unwrap();
        let mut g = Group::begin(f, r, c).unwrap();
        let mut s = State::begin(g, r).unwrap();
        assert_eq!(s.casters[0], Caster::default());
        assert_eq!(s.mp(crate::nation_mission::royal::SKELETONS[0]), None);
        let a = crate::nation_mission::royal::SKELETONS[1];
        let b = crate::nation_mission::royal::SKELETONS[2];
        t.area[1][0] = false;
        t.area[2][0] = true;
        for _ in 0..721 {
            s.tick(g, Some(r), t).unwrap();
        }
        assert_eq!(s.casting(a), Some((Spell::SleepgaII, 0, 0)));
        assert_eq!(s.mp(a), Some(642));
        assert_eq!(s.mp(b), Some(700));
        let before = s.encode();
        s = State::decode(&before).unwrap();
        s.validate(g, Some(r), policy(2).unwrap().scene, c.party())
            .unwrap();
        for _ in 0..210 {
            s.tick(g, Some(r), t).unwrap();
        }
        assert!(
            !s.asleep(0),
            "the other caster's center cannot leak into this spell"
        );
        for _ in 0..240 {
            s.tick(g, Some(r), t).unwrap();
        }
        assert!(s.asleep(0));
        assert_eq!(s.mp(b), Some(642));
        assert!(s.casters.iter().all(|c| !c.font_used && c.font == 0));
        // Silence interrupts a paid cast without touching the other mage's MP.
        for _ in 0..242 {
            s.tick(g, Some(r), t).unwrap();
        }
        assert!(s.casting(a).is_some());
        let paid = s.mp(a).unwrap();
        g.controls.apply(a, crate::spellbook::Spell::Silence, 1);
        let events = s.tick(g, Some(r), t).unwrap();
        assert!(events
            .iter()
            .any(|e| matches!(e, Event::Interrupted(id, _) if *id == a)));
        assert_eq!(s.mp(a), Some(paid));
        assert_eq!(State::decode(&s.encode()).unwrap(), s);
        s.validate(g, Some(r), policy(2).unwrap().scene, c.party())
            .unwrap();
    }
    #[test]
    fn bard_sleep_empty_context_keeps_every_legacy_entrypoint_event_and_byte_exact() {
        let (_, group, round, initial, targets) = fixture();
        let mut plain = initial;
        let mut plain_context = initial;
        let mut controlled = initial;
        let mut controlled_context = initial;
        let mut per_enemy = initial;
        let mut per_enemy_context = initial;
        for _ in 0..1200 {
            assert_eq!(
                plain.tick(group, Some(round), targets).unwrap(),
                plain_context
                    .tick_with_sleep(group, Some(round), targets, &[])
                    .unwrap()
            );
            assert_eq!(plain.encode(), plain_context.encode());
            assert_eq!(
                controlled
                    .tick_controlled(group, Some(round), targets, [false; 3])
                    .unwrap(),
                controlled_context
                    .tick_controlled_with_sleep(group, Some(round), targets, [false; 3], &[])
                    .unwrap()
            );
            assert_eq!(controlled.encode(), controlled_context.encode());
            assert_eq!(
                per_enemy
                    .tick_per_enemy(group, Some(round), targets, [false; 3], [0; 3])
                    .unwrap(),
                per_enemy_context
                    .tick_per_enemy_with_sleep(group, Some(round), targets, [false; 3], [0; 3], &[])
                    .unwrap()
            );
            assert_eq!(per_enemy.encode(), per_enemy_context.encode());
        }
    }
    #[test]
    fn bard_sleep_external_context_cancels_real_paid_pending_but_preserves_costs_and_other_clocks()
    {
        let (career, group, round, mut state, targets) = fixture();
        let actor = round.opponent.npc_id();
        // Reach a naturally admitted Freeze after the completed Sleepga II.
        // Both MP payments and the older recast come from the real producer.
        for _ in 0..2000 {
            if state
                .casting(actor)
                .is_some_and(|(spell, _, _)| spell == Spell::Freeze)
            {
                break;
            }
            state.tick(group, Some(round), targets).unwrap();
        }
        assert_eq!(state.casting(actor), Some((Spell::Freeze, 0, 0)));
        let paid = state.mp(actor);
        let before = state;
        assert!(before.casters[0].recasts[Spell::SleepgaII.index()] > 0);
        let mut ordinary = before;
        ordinary
            .tick_controlled(group, Some(round), targets, [false; 3])
            .unwrap();
        let events = state
            .tick_controlled_with_sleep(group, Some(round), targets, [false; 3], &[actor])
            .unwrap();
        assert!(events.contains(&Event::Interrupted(actor, Spell::Freeze)));
        assert_eq!(state.casting(actor), None);
        assert_eq!(state.mp(actor), paid);
        assert_eq!(state.casters[0].delay, 480);
        for index in 0..3 {
            assert_eq!(
                state.casters[0].recasts[index],
                before.casters[0].recasts[index].saturating_sub(1)
            );
        }
        assert_eq!(&state.casters[1..], &ordinary.casters[1..]);
        state
            .validate(group, Some(round), builtin().unwrap().scene, career.party())
            .unwrap();
        let mut cold = State::decode(&state.encode()).unwrap();
        let other_before = state.casters[1..].to_vec();
        for _ in 0..600 {
            let events = state
                .tick_per_enemy_with_sleep(
                    group,
                    Some(round),
                    targets,
                    [false; 3],
                    [0; 3],
                    &[actor],
                )
                .unwrap();
            let continued = cold
                .tick_per_enemy_with_sleep(
                    group,
                    Some(round),
                    targets,
                    [false; 3],
                    [0; 3],
                    &[actor],
                )
                .unwrap();
            assert_eq!(events, continued);
            assert!(!events.iter().any(|event| matches!(event, Event::Cast(id,_,_) | Event::Interrupted(id,_) | Event::Manafont(id) if *id == actor)));
            assert_eq!(state.encode(), cold.encode());
            assert_eq!(state.casting(actor), None);
            assert_eq!(state.mp(actor), paid);
        }
        assert_ne!(
            &state.casters[1..],
            other_before.as_slice(),
            "other caster clocks cannot pause with the sleeping boss"
        );
        assert_eq!(
            state.casters[0].delay, 480,
            "sleep retains the existing interrupted think-delay policy"
        );
        assert_eq!(
            state.casters[0].recasts[Spell::SleepgaII.index()],
            before.casters[0].recasts[Spell::SleepgaII.index()].saturating_sub(601)
        );
        let mut resumed = State::decode(&state.encode()).unwrap();
        let events = resumed
            .tick_with_sleep(group, Some(round), targets, &[])
            .unwrap();
        assert!(!events
            .iter()
            .any(|event| matches!(event, Event::Cast(id,_,_) if *id == actor)));
        assert_eq!(resumed.casters[0].delay, 479);
        assert_eq!(resumed.mp(actor), paid);
        resumed
            .validate(group, Some(round), builtin().unwrap().scene, career.party())
            .unwrap();
    }
    #[test]
    fn costs_cast_timing_sleep_recast_and_roundtrip_are_exact() {
        let (c, g, r, mut s, t) = fixture();
        for _ in 0..360 {
            assert!(s.tick(g, Some(r), t).unwrap().is_empty())
        }
        assert_eq!(
            s.tick(g, Some(r), t).unwrap(),
            vec![Event::Cast(r.opponent.npc_id(), Spell::SleepgaII, 0)]
        );
        assert_eq!(s.mp(r.opponent.npc_id()), Some(542));
        for _ in 0..209 {
            assert!(s.tick(g, Some(r), t).unwrap().is_empty())
        }
        assert_eq!(s.sleep_ticks(0), 0);
        assert_eq!(State::decode(&s.encode()).unwrap(), s);
        s.validate(g, Some(r), builtin().unwrap().scene, c.party())
            .unwrap();
        let e = s.tick(g, Some(r), t).unwrap();
        assert!(e.contains(&Event::Slept(0)));
        assert_eq!(s.sleep_ticks(0), 5400);
        assert_eq!(s.casters[0].recasts[1], 2700);
        assert!(s.wake(0));
        assert!(!s.wake(0));
        // Freeze is the next boss spell; other casters remain independent.
        for _ in 0..480 {
            s.tick(g, Some(r), t).unwrap();
        }
        assert!(s.tick(g, Some(r), t).unwrap().contains(&Event::Cast(
            r.opponent.npc_id(),
            Spell::Freeze,
            0
        )));
        assert_eq!(s.mp(r.opponent.npc_id()), Some(235));
        for _ in 0..1064 {
            let e = s.tick(g, Some(r), t).unwrap();
            assert!(!e
                .iter()
                .any(|e| matches!(e, Event::Impact(_, Spell::Freeze, _, _))));
        }
        assert!(s.tick(g, Some(r), t).unwrap().contains(&Event::Impact(
            r.opponent.npc_id(),
            Spell::Freeze,
            0,
            240
        )));
        assert_eq!(s.casters[0].recasts[0], 2490);
    }
    #[test]
    fn interruption_spends_mp_manafont_protects_cast_and_never_refills() {
        let (_, g, mut r, mut s, t) = fixture();
        s.casters[0].delay = 0;
        s.tick(g, Some(r), t).unwrap();
        let paid = s.casters[0].mp;
        r.enemy_hp -= 1;
        assert!(s
            .reconcile(g, Some(r))
            .iter()
            .any(|e| matches!(e, Event::Interrupted(_, Spell::SleepgaII))));
        assert_eq!(s.casters[0].mp, paid);
        r.enemy_hp = r.max_hp() / 2;
        assert!(s
            .tick(g, Some(r), t)
            .unwrap()
            .contains(&Event::Manafont(r.opponent.npc_id())));
        assert_eq!(s.manafont_ticks(r.opponent.npc_id()), 1800);
        s.casters[0].delay = 0;
        s.casters[0].mp = 0;
        s.casters[0].next = 1;
        assert!(s.tick(g, Some(r), t).unwrap().contains(&Event::Cast(
            r.opponent.npc_id(),
            Spell::Freeze,
            0
        )));
        r.enemy_hp -= 1;
        assert!(s.reconcile(g, Some(r)).is_empty());
        assert!(s.casting(r.opponent.npc_id()).is_some());
        assert_eq!(s.mp(r.opponent.npc_id()), Some(0));
        let mut blocked = t;
        blocked.in_range[0][0] = false;
        assert!(s
            .tick(g, Some(r), blocked)
            .unwrap()
            .contains(&Event::Interrupted(r.opponent.npc_id(), Spell::Freeze)));
        s.casters[0].font = 0;
        assert!(!s
            .tick(g, Some(r), t)
            .unwrap()
            .iter()
            .any(|e| matches!(e, Event::Manafont(_))));
    }
    #[test]
    fn legacy_group_has_no_magic_and_finished_state_clears_sleep_casts() {
        let (c, _, mut r, _, _) = fixture();
        let catalog = crate::battle_group::builtin().unwrap();
        let source = include_str!("../content/campaign/formations.txt");
        let row = source
            .lines()
            .find(|l| l.starts_with("formation 4 2 "))
            .unwrap();
        let old =
            crate::battle_group::Catalog::parse(&format!("FFXI_FORMATIONS 4\n{row}\n")).unwrap();
        let g = Group::begin(old.current(4).unwrap(), r, c).unwrap();
        assert_eq!(State::begin(g, r).unwrap(), State::default());
        let mut g = Group::begin(catalog.current(4).unwrap(), r, c).unwrap();
        let mut s = State::begin(g, r).unwrap();
        s.sleep[0] = 5400;
        r.finish(crate::practice::Outcome::Stopped);
        g.synchronize(&mut r, c, 100).unwrap();
        g.advance_target(&mut r, &mut Default::default());
        s.reconcile(g, Some(r));
        assert!(!s.active());
        assert!(s.used());
        assert_eq!(s.sleep, [0; 7]);
        s.validate(g, Some(r), 0, c.party()).unwrap();
        let mut bad = s.encode();
        bad[142] = 1;
        assert!(State::decode(&bad).is_err());
    }
    #[test]
    fn control_silence_and_paralysis_interrupt_real_enemy_casts_without_refunding_mp() {
        use crate::spellbook::Spell as PlayerSpell;
        let (_, mut g, r, mut state, t) = fixture();
        for _ in 0..361 {
            state.tick(g, Some(r), t).unwrap();
        }
        let id = r.opponent.npc_id();
        assert!(state.casting(id).is_some());
        let paid = state.mp(id);
        assert!(g.controls.apply(id, PlayerSpell::Silence, 1));
        let events = state.tick_controlled(g, Some(r), t, [false; 3]).unwrap();
        assert!(events.contains(&Event::Interrupted(id, Spell::SleepgaII)));
        assert_eq!(state.mp(id), paid);
        assert!(state.casting(id).is_none());
        for _ in 0..100 {
            assert!(!state
                .tick_controlled(g, Some(r), t, [false; 3])
                .unwrap()
                .iter()
                .any(|e| matches!(e,Event::Cast(actor,_,_)if *actor==id)));
        }
        assert_eq!(State::decode(&state.encode()).unwrap(), state);
        let (_, mut g, r, mut state, t) = fixture();
        for _ in 0..361 {
            state.tick(g, Some(r), t).unwrap();
        }
        let paid = state.mp(id);
        state.casters[0].elapsed = Spell::SleepgaII.cast_ticks() - 1;
        g.controls.apply(id, PlayerSpell::Paralyze, 1);
        let events = state
            .tick_controlled(g, Some(r), t, [true, false, false])
            .unwrap();
        assert!(events.contains(&Event::Interrupted(id, Spell::SleepgaII)));
        assert_eq!(state.mp(id), paid);
        assert_eq!(state.sleep_ticks(0), 0);
        assert_eq!(State::decode(&state.encode()).unwrap(), state);
    }
}
#[cfg(test)]
mod n4_level_tests {
    #[test]
    fn enemy_spell_damage_falls_only_for_higher_level_targets() {
        use super::level_corrected as c;
        assert_eq!(c(60, 50, 50), 60);
        assert_eq!(c(60, 50, 40), 60);
        assert_eq!(c(60, 50, 55), 36);
        assert_eq!(c(240, 50, 55), 144);
        assert_eq!(c(60, 50, 70), 24); // floor 40%
        assert_eq!(c(0, 50, 70), 0);
    }
}
