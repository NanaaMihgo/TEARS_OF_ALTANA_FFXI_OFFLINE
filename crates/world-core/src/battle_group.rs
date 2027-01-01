//! Bounded active linked enemies. One primary round owns player actions; each
//! additional enemy retains its own HP, swing and recovery. No global NPC growth.
pub(crate) mod room;

use crate::{
    area::{fingerprint, Definition as Area, Role},
    enemies::Reference,
    jobs::Career,
    practice::{Opponent, Outcome, Round},
};
use std::sync::OnceLock;
/// re759: how far from a target an attack may be engaged (the engage
/// command's range; melee still closes to reach).
pub const ENGAGE_RANGE: f32 = 10.;
/// ENGINE-AUTHORED: how far a fighting field monster and the player may be
/// apart before the fight stops (the targeting range; LandSandBoat's
/// monsters have no such bound, only the time without sensing the target).
pub const CHASE_RANGE: f32 = 50.;
pub const MAX_OTHERS: usize = 10;
pub const LEGACY_MAX_OTHERS: usize = 7;
pub const LEGACY_RECORD_SIZE: usize = 32 + LEGACY_MAX_OTHERS * 80;
pub const RECORD_SIZE: usize = 32 + MAX_OTHERS * 80;
const SOURCE: &str = include_str!("../content/campaign/formations.txt");
#[derive(Clone, Debug)]
pub struct Reinforcements {
    pub interval_ticks: u16,
    pub stagger_ticks: u16,
    pub entry: glam::Vec3,
    pub actors: Vec<u32>,
}
impl Reinforcements {
    fn first_tick(&self, id: u32) -> Option<u32> {
        let index = self.actors.iter().position(|a| *a == id)? as u32;
        Some(
            (index / 2 + 1) * u32::from(self.interval_ticks)
                + (index % 2) * u32::from(self.stagger_ticks),
        )
    }
    fn due(&self, id: u32, elapsed: u16) -> bool {
        let Some(first) = self.first_tick(id) else {
            return false;
        };
        let elapsed = u32::from(elapsed);
        let cycle = u32::from(self.interval_ticks) * (self.actors.len() as u32 / 2);
        elapsed >= first && (elapsed - first) % cycle < 180
    }
}
#[derive(Clone, Debug)]
pub struct Formation {
    pub reference: Reference,
    pub key: String,
    pub area: u16,
    pub scene: u64,
    pub trigger: u32,
    pub limit_ticks: u32,
    pub room_transport: bool,
    /// Versioned engine-authored room containment; zero retains legacy home leashes.
    pub room_policy: u32,
    pub optional_rank_seven: bool,
    pub optional_fountain: bool,
    pub optional_lightbringer: bool,
    pub optional_rank_ten: bool,
    /// Optional later-nation encounters; the entrance can be an injected mission NPC.
    pub optional_nations: bool,
    /// Victory requires this actor only; surviving attendants disengage without rewards.
    pub victory_actor: Option<u32>,
    pub reinforcements: Option<Reinforcements>,
    pub magic_policy: Option<u32>,
    pub second_phase: Option<u32>,
    pub members: Vec<u32>,
}
#[derive(Clone, Debug)]
pub struct Catalog {
    formations: Vec<Formation>,
}
impl Catalog {
    /// re749: every actor a formation of this scene names (trigger, members,
    /// reinforcements); these stand where their scripts expect them.
    pub(crate) fn scene_actors(&self, scene: u64) -> Vec<u32> {
        let mut out = Vec::new();
        for f in self.formations.iter().filter(|f| f.scene == scene) {
            out.push(f.trigger);
            out.extend(f.members.iter().copied());
            if let Some(r) = &f.reinforcements {
                out.extend(r.actors.iter().copied());
            }
        }
        out
    }
    pub fn parse(source: &str) -> Result<Self, String> {
        if source.len() > 32 * 1024 {
            return Err("Formation catalog exceeds32KiB".into());
        }
        let mut lines = source
            .lines()
            .filter(|s| !s.is_empty() && !s.starts_with('#'));
        let version = match lines.next() {
            Some("FFXI_FORMATIONS 1") => 1,
            Some("FFXI_FORMATIONS 2") => 2,
            Some("FFXI_FORMATIONS 3") => 3,
            Some("FFXI_FORMATIONS 4") => 4,
            Some("FFXI_FORMATIONS 5") => 5,
            Some("FFXI_FORMATIONS 6") => 6,
            Some("FFXI_FORMATIONS 7") => 7,
            Some("FFXI_FORMATIONS 8") => 8,
            Some("FFXI_FORMATIONS 9") => 9,
            Some("FFXI_FORMATIONS 10") => 10,
            Some("FFXI_FORMATIONS 11") => 11,
            Some("FFXI_FORMATIONS 12") => 12,
            Some("FFXI_FORMATIONS 13") => 13,
            _ => return Err("Unknown formation catalog".into()),
        };
        let n = |s: &str| -> Result<u32, String> {
            s.strip_prefix("0x")
                .map_or_else(|| s.parse(), |s| u32::from_str_radix(s, 16))
                .map_err(|_| "Invalid formation integer".into())
        };
        let mut formations = Vec::new();
        for line in lines {
            let f: Vec<_> = line.split_whitespace().collect();
            if !((if version >= 7 { 9 } else { 10 })..=22).contains(&f.len())
                || f[0] != "formation"
                || formations.len() == 128
            {
                return Err("Invalid formation row".into());
            }
            let (id, revision, area, trigger) = (n(f[1])?, n(f[2])?, n(f[4])?, n(f[6])?);
            let limit = n(f[7])?;
            let scene = u64::from_str_radix(f[5], 16).map_err(|_| "Invalid formation scene")?;
            let room_transport = version >= 2 && f[8] == "room";
            let mut start = if room_transport { 9 } else { 8 };
            let optional_rank_seven = version >= 8 && f.get(start) == Some(&"pack=rank7");
            if optional_rank_seven {
                start += 1;
            }
            let optional_fountain = version >= 9 && f.get(start) == Some(&"pack=fountain");
            if optional_fountain {
                start += 1;
            }
            let optional_lightbringer = version >= 10 && f.get(start) == Some(&"pack=lightbringer");
            if optional_lightbringer {
                start += 1;
            }
            let optional_rank_ten = version >= 11 && f.get(start) == Some(&"pack=rank10");
            if optional_rank_ten {
                start += 1;
            }
            let optional_nations = version >= 12 && f.get(start) == Some(&"pack=nations");
            if optional_nations {
                start += 1;
            }
            let room_policy =
                if version >= 13 && f.get(start).is_some_and(|s| s.starts_with("bounds=")) {
                    let policy = n(&f[start][7..])?;
                    start += 1;
                    if policy != room::SAINTLY
                        || id != 17
                        || revision != 2
                        || !room_transport
                        || !optional_nations
                    {
                        return Err("Invalid authored room policy".into());
                    }
                    policy
                } else {
                    0
                };
            let victory_actor =
                if version >= 3 && f.get(start).is_some_and(|s| s.starts_with("boss=")) {
                    let id = n(&f[start][5..])?;
                    start += 1;
                    Some(id)
                } else {
                    None
                };
            let reinforcements =
                if version >= 4 && f.get(start).is_some_and(|s| s.starts_with("waves=")) {
                    let (timing, ids) = f[start][6..]
                        .split_once(':')
                        .ok_or("Wave policy requires timing and IDs")?;
                    let (timing, entry) = timing
                        .split_once(';')
                        .ok_or("Wave policy requires a native entry")?;
                    let xyz = entry
                        .split(',')
                        .map(|n| {
                            n.parse::<f32>()
                                .map_err(|_| "Invalid reinforcement coordinate")
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    if xyz.len() != 3 || xyz.iter().any(|n| !n.is_finite() || n.abs() > 100000.) {
                        return Err("Invalid reinforcement entry".into());
                    }
                    let entry = glam::Vec3::new(xyz[0], xyz[1], xyz[2]);
                    let (interval, stagger) = timing
                        .split_once(',')
                        .ok_or("Wave policy requires interval,stagger")?;
                    let (interval, stagger) = (n(interval)?, n(stagger)?);
                    let actors = ids.split(',').map(n).collect::<Result<Vec<_>, _>>()?;
                    if !(300..=6000).contains(&interval)
                        || !(1..interval).contains(&stagger)
                        || !(2..=6).contains(&actors.len())
                        || actors.len() % 2 != 0
                        || actors
                            .iter()
                            .enumerate()
                            .any(|(i, id)| actors[..i].contains(id))
                    {
                        return Err("Invalid reinforcement cadence or actors".into());
                    }
                    start += 1;
                    Some(Reinforcements {
                        interval_ticks: interval as u16,
                        stagger_ticks: stagger as u16,
                        entry,
                        actors,
                    })
                } else {
                    None
                };
            let magic_policy =
                if version >= 5 && f.get(start).is_some_and(|s| s.starts_with("magic=")) {
                    let id = n(f[start].strip_prefix("magic=").unwrap())?;
                    start += 1;
                    Some(id)
                } else {
                    None
                };
            let second_phase =
                if version >= 6 && f.get(start).is_some_and(|s| s.starts_with("phase2=")) {
                    let id = n(&f[start][7..])?;
                    start += 1;
                    Some(id)
                } else {
                    None
                };
            let mut members = f[start..]
                .iter()
                .map(|s| n(s))
                .collect::<Result<Vec<_>, _>>()?;
            members.sort();
            if id == 0
                || revision == 0
                || !(1..u32::from(crate::area::MAX_AREA_ORDINAL_END)).contains(&area)
                || scene == 0
                || f[5].len() != 16
                || trigger <= 3
                || !(60..=108000).contains(&limit)
                || second_phase.is_none() && limit > 65535 && !optional_rank_seven
                || second_phase.is_some_and(|id| {
                    members.len() != 2
                        || id != members[1]
                        || victory_actor != Some(id)
                        || !room_transport
                        || reinforcements.is_some()
                        || magic_policy.is_some()
                })
                || f[3].len() > 64
                || f[3].is_empty()
                || !f[3]
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.')
                || members.iter().any(|id| *id <= 3 || *id == trigger)
                || !((if version >= 7 { 1 } else { 2 })..=MAX_OTHERS + 1).contains(&members.len())
                || members.windows(2).any(|m| m[0] == m[1])
                || room_policy != 0
                    && (scene != 0x294e4a17fa8580c9 || area != 146 || members != room::MEMBERS)
                || victory_actor.is_some_and(|id| !members.contains(&id))
                || reinforcements.as_ref().is_some_and(|w| {
                    !room_transport
                        || victory_actor.is_none()
                        || w.actors
                            .iter()
                            .any(|id| !members.contains(id) || Some(*id) == victory_actor)
                        || w.actors.contains(&members[0])
                        || members.len() - w.actors.len() < 2
                        || w.actors
                            .iter()
                            .any(|id| w.first_tick(*id).unwrap() >= limit)
                })
            {
                return Err("Invalid formation identity or members".into());
            }
            if let Some(id) = magic_policy {
                let p = crate::battle_magic::policy(id)?;
                if id != p.reference.id
                    || scene != p.scene
                    || p.actors.iter().any(|id| *id != 0 && !members.contains(id))
                {
                    return Err("Invalid formation magic policy".into());
                }
            }
            formations.push(Formation {
                reference: Reference {
                    id,
                    revision,
                    fingerprint: fingerprint(line.as_bytes())
                        ^ if second_phase.is_some() {
                            crate::shadow_battle::identity()
                        } else {
                            0
                        },
                },
                key: f[3].into(),
                area: area as u16,
                scene,
                trigger,
                limit_ticks: limit,
                room_transport,
                room_policy,
                optional_rank_seven,
                optional_fountain,
                optional_lightbringer,
                optional_rank_ten,
                optional_nations,
                victory_actor,
                reinforcements,
                magic_policy,
                second_phase,
                members,
            });
        }
        formations.sort_by_key(|f| (f.reference.id, f.reference.revision));
        if formations.is_empty()
            || formations.windows(2).any(|f| {
                f[0].reference.id == f[1].reference.id
                    && (f[0].reference.revision == f[1].reference.revision || f[0].key != f[1].key)
            })
        {
            return Err("Duplicate or reidentified formation".into());
        }
        Ok(Self { formations })
    }
    pub(crate) fn navigation_radius(&self, id: u32, scene: u64) -> f32 {
        if self.formations.iter().any(|f| {
            f.scene == scene
                && f.reinforcements
                    .as_ref()
                    .is_some_and(|w| w.actors.contains(&id))
        }) {
            48.
        } else if self
            .formations
            .iter()
            .any(|f| f.optional_fountain && f.scene == scene && f.members.contains(&id))
        {
            crate::nation_mission::finale::fountain::HOME_RANGE
        } else {
            crate::area_combat::HOME_RANGE
        }
    }
    pub fn current(&self, id: u32) -> Result<&Formation, String> {
        self.formations
            .iter()
            .rev()
            .find(|f| f.reference.id == id)
            .ok_or_else(|| "Unknown formation".into())
    }
    pub fn resolve(&self, r: Reference) -> Result<&Formation, String> {
        self.formations
            .iter()
            .find(|f| f.reference == r)
            .ok_or_else(|| "Unknown formation revision; preserve the save".into())
    }
    pub fn validate_area(&self, area: &Area) -> Result<(), String> {
        for f in self
            .formations
            .iter()
            .filter(|f| f.scene == area.binding().scene)
        {
            // N5 Full Moon Fountain already carried the aces before N6 added
            // Fenrir. Its published population remains valid without Moon Reading.
            if f.reference.id == 21
                && area.actor(0x010a_a001).is_none()
                && [0x010a_a004, 0x010a_a005, 0x010a_a006, 0x010a_a007]
                    .iter()
                    .all(|id| area.actor(*id).is_some_and(|a| a.role == Role::Hostile))
            {
                continue;
            }
            let optional = f.optional_rank_seven
                || f.optional_fountain
                || f.optional_lightbringer
                || f.optional_rank_ten
                || f.optional_nations;
            if optional
                && f.members.iter().all(|id| area.actor(*id).is_none())
                && (f.optional_rank_ten
                    || f.optional_nations
                    || f.room_transport
                    || area.actor(f.trigger).is_none())
            {
                continue;
            }
            // Royal missions extend a previously published Tomb population.
            // Its legacy population remains valid; a partial extension never does.
            if matches!(f.reference.id, 6 | 7)
                && area.actor(f.trigger).is_none()
                && f.members.iter().all(|id| area.actor(*id).is_none())
            {
                continue;
            }
            if f.area != area.binding().area_ordinal
                || (area
                    .actor(f.trigger)
                    .is_none_or(|a| a.role != Role::Interactable)
                    && !(f.optional_nations
                        && crate::nation_events::area_npcs(f.area)
                            .iter()
                            .any(|n| n.id == f.trigger)))
                || f.members
                    .iter()
                    .any(|id| area.actor(*id).is_none_or(|a| a.role != Role::Hostile))
            {
                return Err(format!(
                    "Formation {} is missing its trigger or enemies",
                    f.key
                ));
            }
            if f.room_policy != 0 {
                room::Room::load(f.room_policy, area)?;
            }
        }
        Ok(())
    }
}
pub fn builtin() -> Result<&'static Catalog, String> {
    static CATALOG: OnceLock<Result<Catalog, String>> = OnceLock::new();
    CATALOG
        .get_or_init(|| Catalog::parse(SOURCE))
        .as_ref()
        .map_err(Clone::clone)
}

/// Scripted bodies retain their formation admission even when their current
/// scene makes them visible. Include historical formation revisions as well;
/// ordinary ambient ownership must never bypass an authored encounter route.
pub fn scripted_actor(id: u32) -> Result<bool, String> {
    Ok(builtin()?
        .formations
        .iter()
        .any(|formation| formation.members.contains(&id)))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Group {
    pub controls: crate::control_magic::Field,
    used: bool,
    elapsed: u32,
    formation: Option<Reference>,
    reinforced: bool,
    phased: bool,
    phase_start: Option<u32>,
    phase_enemy: Option<Reference>,
    others: [Option<Round>; MAX_OTHERS],
    poisons: [crate::poison::Poison; MAX_OTHERS],
}

/// Tick a transient secondary view in its supplied order. The caller owns the
/// real rows and writes the returned enemy work back to those owners; this
/// function creates no second durable encounter store or player clock.
#[allow(clippy::too_many_arguments)]
pub(crate) fn incoming_rounds_resolved_with_slow(
    rounds: &mut [Option<Round>; MAX_OTHERS],
    controls: crate::control_magic::Field,
    reachable: [bool; MAX_OTHERS],
    hp: u16,
    braced: bool,
    recovery: [u16; MAX_OTHERS],
    incoming: (bool, u16),
    casting: &[u32],
    hits: [bool; MAX_OTHERS],
    slow_pause: [bool; MAX_OTHERS],
    outgoing: [u16; MAX_OTHERS],
    mut resolve: impl FnMut(u32, bool, u16) -> u16,
    mut redirected: impl FnMut(u32) -> bool,
    mut absorb: impl FnMut(u32, u16) -> u16,
) -> (
    u16,
    [Option<(Opponent, crate::practice::Strike)>; MAX_OTHERS],
) {
    let (hp, events) = incoming_slice_resolved_with_slow(
        rounds,
        &reachable,
        hp,
        braced,
        &recovery,
        incoming,
        casting,
        &hits,
        &slow_pause,
        &outgoing,
        |id, n| controls.outgoing(id, n),
        &mut resolve,
        &mut redirected,
        &mut absorb,
    )
    .expect("fixed predecessor secondary arrays have equal bounded extents");
    (hp, std::array::from_fn(|i| events[i]))
}

/// Complete checked secondary engine. All companion arrays describe exactly
/// the same supplied order; structural refusal occurs before any clock/RNG call.
/// Control is a callback so its checked composite can include overflow actors.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn incoming_slice_resolved_with_slow(
    rounds: &mut [Option<Round>],
    reachable: &[bool],
    mut hp: u16,
    braced: bool,
    recovery: &[u16],
    incoming: (bool, u16),
    casting: &[u32],
    hits: &[bool],
    slow_pause: &[bool],
    outgoing: &[u16],
    mut control_outgoing: impl FnMut(u32, u16) -> u16,
    mut resolve: impl FnMut(u32, bool, u16) -> u16,
    mut redirected: impl FnMut(u32) -> bool,
    mut absorb: impl FnMut(u32, u16) -> u16,
) -> Result<(u16, Vec<Option<(Opponent, crate::practice::Strike)>>), String> {
    let count = rounds.len();
    if count > crate::native_owners::MAX_NATIVE - 1
        || [
            reachable.len(),
            recovery.len(),
            hits.len(),
            slow_pause.len(),
            outgoing.len(),
        ]
        .into_iter()
        .any(|n| n != count)
    {
        return Err("Secondary native work exceeds127 or has mismatched recipient arrays".into());
    }
    if rounds.iter().enumerate().any(|(i, round)| {
        round.is_some_and(|round| {
            rounds[..i]
                .iter()
                .flatten()
                .any(|old| old.opponent.npc_id() == round.opponent.npc_id())
        })
    }) {
        return Err("Secondary native work duplicates an actual body".into());
    }
    let mut events = vec![None; count];
    for (i, r) in rounds
        .iter_mut()
        .enumerate()
        .filter_map(|(i, r)| r.as_mut().filter(|r| r.active()).map(|r| (i, r)))
    {
        r.player_hp = hp;
        if hp == 0 {
            r.finish(Outcome::Lost);
            continue;
        }
        let enemy = r.opponent.npc_id();
        let redirect = redirected(enemy);
        let events_for_body = r.tick_resolved_events(
            reachable[i],
            reachable[i],
            braced && !redirect,
            recovery[i],
            (incoming.0 && !redirect, incoming.1),
            casting.contains(&enemy),
            ([true; 2], hits[i]),
            100,
            control_outgoing(enemy, outgoing[i]),
            slow_pause[i],
            1,
            |out, n| resolve(enemy, out, n),
            |n| absorb(enemy, n),
        );
        if let Some(hit) = events_for_body[1] {
            events[i] = Some((r.opponent, hit));
        }
        hp = r.player_hp;
    }
    Ok((hp, events))
}

impl Group {
    /// Deterministic authored cadence; the saved attempt clock prevents replay
    /// on resume. Faster below30% reflects documented behavior, not exact AI.
    pub fn thousand_needles(self, primary: Option<Round>) -> bool {
        self.thousand_needles_with_sleep(primary, false)
    }
    /// Effective external sleep only gates the action, never the attempt clock.
    pub fn thousand_needles_with_sleep(
        self,
        primary: Option<Round>,
        external_asleep: bool,
    ) -> bool {
        if self.formation_id() != Some(crate::nation_mission::royal::ROSE_FORMATION) {
            return false;
        }
        let Some(r) = primary.filter(|r| r.active()) else {
            return false;
        };
        if external_asleep || self.controls.asleep(r.opponent.npc_id()) {
            return false;
        }
        let period = if u32::from(r.enemy_hp) * 10 <= u32::from(r.max_hp()) * 3 {
            900
        } else {
            1800
        };
        self.elapsed > 0 && self.elapsed.is_multiple_of(period)
    }
    pub fn phased(self) -> bool {
        self.phased
    }
    pub fn second_phase_active(self, primary: Option<Round>) -> bool {
        self.phased
            && self.active()
            && self.phase_start.is_some()
            && primary.is_some_and(|r| r.active())
    }
    pub fn barrier(self, primary: Option<Round>) -> crate::shadow_battle::Barrier {
        use crate::shadow_battle::Barrier;
        if !self.phased
            || !self.active()
            || self.phase_start.is_some()
            || primary.is_none_or(|r| !r.active())
        {
            Barrier::None
        } else if (self.elapsed / 1800).is_multiple_of(2) {
            Barrier::Magic
        } else {
            Barrier::Physical
        }
    }
    pub fn special_move(self, primary: Option<Round>) -> Option<crate::shadow_battle::Move> {
        use crate::shadow_battle::Move;
        if !self.phased || !self.active() || primary.is_none_or(|r| !r.active()) {
            return None;
        }
        if let Some(start) = self.phase_start {
            let age = self.elapsed.saturating_sub(start);
            (age > 0 && age.is_multiple_of(600)).then_some(Move::Implosion)
        } else {
            (self.elapsed > 0 && self.elapsed.is_multiple_of(1200)).then_some(
                if self.barrier(primary) == crate::shadow_battle::Barrier::Magic {
                    Move::DarkNova
                } else {
                    Move::GigaSlash
                },
            )
        }
    }
    pub fn advance_phase(&mut self, primary: &mut Round, career: Career) -> Result<bool, String> {
        let Some(f) = self.formation.and_then(|r| builtin().ok()?.resolve(r).ok()) else {
            return Ok(false);
        };
        let Some(id) = f.second_phase else {
            return Ok(false);
        };
        if self.phase_start.is_some()
            || primary.opponent.npc_id() != f.members[0]
            || primary.outcome != Outcome::Won
        {
            return Ok(false);
        }
        let old = *primary;
        let mut next = Round::for_bound_enemy(
            Opponent::Area(id),
            old.player_hp,
            career,
            self.phase_enemy.ok_or("Missing staged enemy definition")?,
        )?;
        next.carry_player_from(old);
        next.player_swing = None;
        *primary = next;
        self.phase_start = Some(self.elapsed);
        Ok(true)
    }
    pub fn magic_policy(self) -> Option<u32> {
        self.formation
            .and_then(|r| builtin().ok()?.resolve(r).ok()?.magic_policy)
    }
    pub fn reinforced(self) -> bool {
        self.reinforced
    }
    pub fn hidden_actors(self, primary: Option<Round>, scene: u64) -> Vec<u32> {
        let mut hidden = Vec::new();
        if let Ok(c) = builtin() {
            let active = self.formation.and_then(|r| c.resolve(r).ok());
            for f in c.formations.iter().filter(|f| {
                f.scene == scene
                    && c.current(f.reference.id)
                        .is_ok_and(|latest| latest.reference == f.reference)
                    && self.formation != Some(f.reference)
            }) {
                hidden.extend(
                    f.members
                        .iter()
                        .copied()
                        .filter(|id| active.is_none_or(|active| !active.members.contains(id))),
                );
            }
        }
        let f = match self.formation {
            Some(r) => builtin().ok().and_then(|c| c.resolve(r).ok()),
            None => builtin().ok().and_then(|c| {
                c.formations.iter().rev().find(|f| {
                    f.scene == scene && (f.reinforcements.is_some() || f.second_phase.is_some())
                })
            }),
        };
        if let Some(f) = f.filter(|f| f.scene == scene) {
            if let Some(second) = f.second_phase {
                hidden.push(if self.phase_start.is_some() {
                    f.members[0]
                } else {
                    second
                });
            }
            if let Some(w) = f.reinforcements.as_ref() {
                hidden.extend(w.actors.iter().copied().filter(|id| {
                    !self
                        .rounds(primary)
                        .iter()
                        .flatten()
                        .any(|r| r.opponent.npc_id() == *id)
                }));
            }
        }
        hidden.sort_unstable();
        hidden.dedup();
        hidden
    }
    pub fn reinforcement_entry(self, id: u32) -> Option<glam::Vec3> {
        let w = self
            .formation
            .and_then(|r| builtin().ok()?.resolve(r).ok()?.reinforcements.as_ref())?;
        w.actors.contains(&id).then_some(w.entry)
    }
    pub(crate) fn room_policy(self, id: u32, scene: u64) -> u32 {
        self.formation
            .and_then(|r| builtin().ok()?.resolve(r).ok())
            .filter(|f| f.scene == scene && f.members.contains(&id))
            .map_or(0, |f| f.room_policy)
    }
    /// Whether the open fight is in an arena and `id` is one of its
    /// monsters: the arena, not the monster's home, bounds that fight.
    fn fights_in_arena(self, id: u32, scene: u64) -> bool {
        self.formation
            .and_then(|r| builtin().ok()?.resolve(r).ok())
            .is_some_and(|f| f.room_transport && f.scene == scene && f.members.contains(&id))
    }
    pub(crate) fn contains_position(self, area: &Area, id: u32, position: glam::Vec3) -> bool {
        if self.fights_in_arena(id, area.binding().scene) {
            return area
                .actor(id)
                .is_some_and(|a| a.home.distance(position) <= crate::arenas::REACH);
        }
        let policy = self.room_policy(id, area.binding().scene);
        if policy != 0 {
            return room::Room::load(policy, area).is_ok_and(|r| r.contains(position));
        }
        use glam::Vec3Swizzles;
        area.actor(id).is_some_and(|a| {
            a.home.xz().distance_squared(position.xz())
                <= self.movement_radius(id, area.binding().scene).powi(2)
        })
    }
    /// re759: whether `id` is an ordinary field monster of `scene`: no
    /// battlefield room, no formation (member, second phase or
    /// reinforcement) of any revision in the scene, not in this battle
    /// group, and the plain field home range. Only these monsters roam, so
    /// only these take [`Group::leashes`]'s chase range.
    pub(crate) fn field_actor(self, id: u32, scene: u64) -> bool {
        self.room_policy(id, scene) == 0
            && !self.contains(id)
            && self.movement_radius(id, scene) == crate::area_combat::HOME_RANGE
            && builtin().is_ok_and(|c| {
                !c.formations.iter().any(|f| {
                    f.scene == scene
                        && (f.members.contains(&id)
                            || f.second_phase == Some(id)
                            || f.reinforcements
                                .as_ref()
                                .is_some_and(|w| w.actors.contains(&id)))
                })
            })
    }
    /// re759: the encounter leash of actor `id` standing at `at` with the
    /// player at `player`. The player stays inside the actor's home range
    /// ([`Group::contains_position`]), or, for an ordinary field monster
    /// ([`Group::field_actor`]), within `chase` ([`CHASE_RANGE`]) of where it stands
    /// now, however far from its home the fight has moved. A field monster
    /// that no longer senses its target gives up earlier
    /// ([`crate::aggro::DEAGGRO_TICKS`]).
    pub(crate) fn leashes(
        self,
        area: &Area,
        id: u32,
        at: glam::Vec3,
        player: glam::Vec3,
        chase: f32,
    ) -> bool {
        if self.contains_position(area, id, player) {
            return true;
        }
        use glam::Vec3Swizzles;
        self.field_actor(id, area.binding().scene)
            && at.xz().distance_squared(player.xz()) <= chase.powi(2)
    }
    pub(crate) fn contains_segment(
        self,
        area: &Area,
        id: u32,
        from: glam::Vec3,
        to: glam::Vec3,
    ) -> bool {
        let scene = area.binding().scene;
        let policy = self.room_policy(id, scene);
        if policy != 0 && !self.fights_in_arena(id, scene) {
            return room::Room::load(policy, area).is_ok_and(|r| r.contains_segment(from, to));
        }
        self.contains_position(area, id, to)
    }
    /// Whether `id` chases without a bound of its own: a field monster, or a
    /// monster of a fight in an arena (which has walls).
    pub(crate) fn chases_freely(self, id: u32, scene: u64) -> bool {
        self.field_actor(id, scene)
            || builtin().is_ok_and(|c| {
                c.formations
                    .iter()
                    .any(|f| f.scene == scene && f.room_transport && f.members.contains(&id))
            })
    }
    pub fn movement_radius(self, id: u32, scene: u64) -> f32 {
        let f = match self.formation {
            Some(r) => builtin().ok().and_then(|c| c.resolve(r).ok()),
            None => builtin().ok().and_then(|c| {
                c.formations
                    .iter()
                    .rev()
                    .find(|f| f.scene == scene && f.reinforcements.is_some())
            }),
        };
        if self.reinforced
            && f.and_then(|f| f.reinforcements.as_ref())
                .is_some_and(|w| w.actors.contains(&id))
        {
            48.
        } else if scene == crate::nation_mission::finale::world::QUICKSAND
            && crate::nation_mission::finale::SEA_MONKS.contains(&id)
        {
            crate::nation_mission::finale::fountain::HOME_RANGE
        } else {
            crate::limit_break::stars::world::home_range(scene, id)
        }
    }
    pub fn retire_reinforcements(&mut self) {
        let Some(w) = self
            .formation
            .and_then(|r| builtin().ok()?.resolve(r).ok()?.reinforcements.as_ref())
        else {
            return;
        };
        for (round, poison) in self.others.iter_mut().zip(self.poisons.iter_mut()) {
            if round.is_some_and(|r| {
                r.outcome == Outcome::Won && w.actors.contains(&r.opponent.npc_id())
            }) {
                *round = None;
                *poison = Default::default();
            }
        }
    }
    pub fn pending_reinforcements(
        self,
        primary: Option<Round>,
        population: &crate::area_combat::Population,
    ) -> Vec<u32> {
        if !primary.is_some_and(|r| r.active()) {
            return Vec::new();
        }
        let Some(w) = self
            .formation
            .and_then(|r| builtin().ok()?.resolve(r).ok()?.reinforcements.as_ref())
        else {
            return Vec::new();
        };
        let rounds = self.rounds(primary);
        w.actors
            .iter()
            .copied()
            .filter(|id| {
                w.due(*id, self.elapsed as u16)
                    && population.available(*id)
                    && !rounds.iter().flatten().any(|r| r.opponent.npc_id() == *id)
            })
            .collect()
    }
    pub fn add_reinforcement(
        &mut self,
        id: u32,
        primary: Round,
        career: Career,
    ) -> Result<(), String> {
        let Some(w) = self
            .formation
            .and_then(|r| builtin().ok()?.resolve(r).ok()?.reinforcements.as_ref())
        else {
            return Err("No reinforcement policy".into());
        };
        if !primary.active()
            || !w.due(id, self.elapsed as u16)
            || self
                .rounds(Some(primary))
                .iter()
                .flatten()
                .any(|r| r.opponent.npc_id() == id)
        {
            return Err("Reinforcement is not due or already present".into());
        }
        let slot = self
            .others
            .iter_mut()
            .find(|r| r.is_none())
            .ok_or("Reinforcement capacity exhausted")?;
        *slot = Some(Round::for_career(
            Opponent::Area(id),
            primary.player_hp,
            career,
        )?);
        Ok(())
    }
    pub fn formation_id(self) -> Option<u32> {
        self.formation.map(|r| r.id)
    }
    pub fn room_transport(self) -> bool {
        self.formation
            .is_some_and(|r| builtin().is_ok_and(|c| c.resolve(r).is_ok_and(|f| f.room_transport)))
    }
    pub fn used(self) -> bool {
        self.used
    }
    pub fn active(self) -> bool {
        self.formation.is_some()
    }
    /// The versioned save extension is needed only while actors occupy the
    /// three slots beyond the historical eight-combatant encounter bound.
    pub fn requires_extended_record(self) -> bool {
        self.others[LEGACY_MAX_OTHERS..].iter().any(Option::is_some)
    }
    pub fn contains(self, id: u32) -> bool {
        self.others
            .iter()
            .flatten()
            .any(|r| r.active() && r.opponent == Opponent::Area(id))
    }
    pub fn scene(self) -> Result<Option<u64>, String> {
        self.formation
            .map(|r| builtin()?.resolve(r).map(|f| f.scene))
            .transpose()
    }
    /// Exact formation membership, including phased/reinforcement bodies.
    /// This authenticates the logical root; ordinary outsiders never qualify.
    pub fn member(self, actor: u32) -> Result<bool, String> {
        self.formation
            .map(|r| builtin()?.resolve(r).map(|f| f.members.contains(&actor)))
            .transpose()
            .map(|v| v.unwrap_or(false))
    }
    pub fn secondary_body(self, slot: usize) -> Option<(Round, crate::poison::Poison)> {
        self.others
            .get(slot)
            .copied()
            .flatten()
            .map(|r| (r, self.poisons[slot]))
    }
    /// A checked writeback to the same real body; never fills an empty slot or
    /// rearms a terminal formation participant.
    pub fn store_secondary_body(
        &mut self,
        slot: usize,
        round: Round,
        poison: crate::poison::Poison,
    ) -> Result<(), String> {
        let (old, _) = self
            .secondary_body(slot)
            .ok_or("Missing formation secondary owner")?;
        if old.opponent != round.opponent
            || old.enemy_reference() != round.enemy_reference()
            || !old.active() && old.outcome != round.outcome
        {
            return Err("Formation writeback changes its native life".into());
        }
        round.validate_for_cap(crate::resources::MAX_RESOURCE)?;
        let mut parked = round;
        parked.park_player();
        if parked != round
            || poison
                .effect()
                .is_some_and(|e| !round.active() || e.target != round.opponent)
        {
            return Err("Invalid parked formation body or poison".into());
        }
        crate::poison::Poison::decode_with_area(&poison.encode(), true)?;
        self.others[slot] = Some(round);
        self.poisons[slot] = poison;
        Ok(())
    }
    /// re757: the group's other encounters, for the session's HP scale.
    pub(crate) fn others_mut(&mut self) -> impl Iterator<Item = &mut Round> {
        self.others.iter_mut().flatten()
    }
    pub fn rounds(self, primary: Option<Round>) -> [Option<Round>; MAX_OTHERS + 1] {
        let mut out = [None; MAX_OTHERS + 1];
        out[0] = primary;
        out[1..].copy_from_slice(&self.others);
        out
    }
    pub fn begin(f: &Formation, primary: Round, career: Career) -> Result<Self, String> {
        if !primary.active() || !f.members.contains(&primary.opponent.npc_id()) {
            return Err("Primary enemy is not in the formation".into());
        }
        let mut next = Self {
            used: true,
            formation: Some(f.reference),
            reinforced: f.reinforcements.is_some(),
            phased: f.second_phase.is_some(),
            phase_enemy: f
                .second_phase
                .map(|id| crate::enemies::builtin()?.actor(id).map(|d| d.reference))
                .transpose()?,
            ..Self::default()
        };
        for (slot, id) in next.others.iter_mut().zip(f.members.iter().filter(|id| {
            **id != primary.opponent.npc_id()
                && Some(**id) != f.second_phase
                && !f
                    .reinforcements
                    .as_ref()
                    .is_some_and(|w| w.actors.contains(id))
        })) {
            *slot = Some(Round::for_career(
                Opponent::Area(*id),
                primary.player_hp,
                career,
            )?);
        }
        Ok(next)
    }
    pub fn validate(
        self,
        primary: Option<Round>,
        career: Career,
        scene: u64,
        area_identity: u64,
        population: &crate::area_combat::Population,
    ) -> Result<(), String> {
        // Historically unused/retired groups never evaluate character caps.
        // Restore validates the career later; do not panic on that earlier path.
        if self.active() {
            career.validate(crate::job_content::rules_for(career)?)?;
        }
        // The rounds share the primary's HP, which the caller holds to the
        // character's own maximum (merits, gear and a meal raise it above
        // the career's).
        let hp_cap = crate::resources::MAX_RESOURCE;
        self.validate_for_cap(primary, career, scene, area_identity, population, hp_cap)
    }
    /// The caller authenticates the complete equipment/attribute resource cap.
    pub fn validate_for_cap(
        self,
        primary: Option<Round>,
        career: Career,
        scene: u64,
        area_identity: u64,
        population: &crate::area_combat::Population,
        hp_cap: u16,
    ) -> Result<(), String> {
        self.validate_for_cap_policy(
            primary,
            career,
            scene,
            area_identity,
            population,
            (hp_cap, false),
        )
    }
    /// Complete native ownership retains terminal bodies until population,
    /// rewards and motion settle before promotion. This contextual adapter does
    /// not broaden predecessor restore or change formation records. Every real
    /// terminal primary is validated, including its population outcome receipt.
    pub fn validate_owned_for_cap(
        self,
        primary: Option<Round>,
        career: Career,
        scene: u64,
        area_identity: u64,
        population: &crate::area_combat::Population,
        hp_cap: u16,
    ) -> Result<(), String> {
        self.validate_for_cap_policy(
            primary,
            career,
            scene,
            area_identity,
            population,
            (hp_cap, true),
        )
    }
    fn validate_for_cap_policy(
        mut self,
        primary: Option<Round>,
        career: Career,
        scene: u64,
        area_identity: u64,
        population: &crate::area_combat::Population,
        policy: (u16, bool),
    ) -> Result<(), String> {
        let (hp_cap, terminal_owners) = policy;
        // The appended control field has independent context validation.
        self.controls = Default::default();
        if !self.used {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Noncanonical disabled group".into())
            };
        }
        let Some(reference) = self.formation else {
            return if self.others == [None; MAX_OTHERS]
                && self.elapsed == 0
                && self.poisons == [Default::default(); MAX_OTHERS]
                && self.phase_start.is_none()
                && self.phase_enemy.is_none()
            {
                Ok(())
            } else {
                Err("Enemies without a formation".into())
            };
        };
        let f = builtin()?.resolve(reference)?;
        if self.reinforced != f.reinforcements.is_some() || self.phased != f.second_phase.is_some()
        {
            return Err("Reinforcement format/policy mismatch".into());
        }
        if self.elapsed >= f.limit_ticks
            && (!terminal_owners
                || self.elapsed != f.limit_ticks
                || primary.is_none_or(|r| r.outcome != Outcome::Stopped)
                || self.others.iter().flatten().any(|r| r.active()))
        {
            return Err("Expired active battlefield".into());
        }
        let primary = primary.ok_or("Linked encounter has no primary enemy")?;
        if f.scene != scene || !career.encounters_enabled() || !primary.active() && !terminal_owners
        {
            return Err("Linked encounter scene/career/primary mismatch".into());
        }
        if terminal_owners {
            career.validate(crate::job_content::rules_for(career)?)?;
            primary.validate_for_cap(hp_cap)?;
            primary.validate_career(career)?;
            population.validate(area_identity, Some(primary))?;
        }
        if self.phased {
            let bound = self.phase_enemy.ok_or("Missing second-form definition")?;
            let def = crate::enemies::builtin()?.resolve(bound)?;
            if def.reference.id
                != crate::enemies::builtin()?
                    .actor(f.second_phase.unwrap())?
                    .reference
                    .id
            {
                return Err("Staged enemy definition mismatch".into());
            }
            let expected = if self.phase_start.is_some() {
                f.second_phase.unwrap()
            } else {
                f.members[0]
            };
            if primary.opponent.npc_id() != expected
                || self.phase_start.is_some() && primary.enemy_reference() != Some(bound)
                || self.phase_start.is_some_and(|t| t > self.elapsed)
                || self.others != [None; MAX_OTHERS]
                || self.poisons != [Default::default(); MAX_OTHERS]
                || primary.barrier() != self.barrier(Some(primary))
            {
                return Err("Invalid staged boss phase/immunity".into());
            }
            return Ok(());
        }
        let mut ids = vec![primary.opponent.npc_id()];
        let mut empty = false;
        for slot in self.others {
            let Some(r) = slot else {
                empty = !self.reinforced;
                continue;
            };
            if empty
                || r.player_swing.is_some()
                || r.cooldown != 0
                || r.cycle_ticks != 60
                || r.hands() != 1
                || r.companion_cure_cast_elapsed().is_some()
            {
                return Err("Secondary enemy owns player action state".into());
            }
            r.validate_for_cap(hp_cap)?;
            r.validate_career(career)?;
            if r.active() && r.player_hp != primary.player_hp {
                return Err("Linked enemies disagree about shared player HP".into());
            }
            population.validate(area_identity, Some(r))?;
            ids.push(r.opponent.npc_id());
        }
        ids.sort();
        if ids.windows(2).any(|ids| ids[0] == ids[1])
            || ids.iter().any(|id| !f.members.contains(id))
            || if let Some(w) = &f.reinforcements {
                f.members
                    .iter()
                    .any(|id| !w.actors.contains(id) && !ids.contains(id))
                    || ids
                        .iter()
                        .any(|id| w.first_tick(*id).is_some_and(|first| self.elapsed < first))
            } else {
                ids != f.members
            }
        {
            return Err("Linked participant IDs differ from the formation".into());
        }
        Ok(())
    }
    pub fn switch(
        &mut self,
        primary: &mut Round,
        poison: &mut crate::poison::Poison,
        target: u32,
    ) -> bool {
        if !self.active() || !primary.active() || primary.player_swing.is_some() {
            return false;
        }
        let Some(index) = self
            .others
            .iter()
            .position(|r| r.is_some_and(|r| r.active() && r.opponent == Opponent::Area(target)))
        else {
            return false;
        };
        let slot = &mut self.others[index];
        std::mem::swap(poison, &mut self.poisons[index]);
        let mut next = slot.unwrap();
        next.carry_player_from(*primary);
        let mut parked = *primary;
        parked.park_player();
        *slot = Some(parked);
        *primary = next;
        true
    }
    pub fn synchronize(
        &mut self,
        primary: &mut Round,
        career: Career,
        hp: u16,
    ) -> Result<(), String> {
        if !self.active() {
            return Ok(());
        }
        if primary.active() {
            primary.sync_character(career, hp)?;
        }
        for (r, poison) in self
            .others
            .iter_mut()
            .zip(self.poisons.iter_mut())
            .filter_map(|(r, p)| r.as_mut().map(|r| (r, p)))
        {
            if r.active() {
                r.sync_character(career, hp)?;
                if matches!(primary.outcome, Outcome::Lost | Outcome::Stopped) {
                    r.finish(primary.outcome);
                }
            }
            poison.reconcile(Some(*r));
        }
        self.finish_objective(primary);
        Ok(())
    }
    fn finish_objective(&mut self, primary: &mut Round) {
        let boss = self
            .formation
            .and_then(|r| builtin().ok()?.resolve(r).ok()?.victory_actor);
        let Some(boss) = boss else {
            return;
        };
        if !self
            .rounds(Some(*primary))
            .iter()
            .flatten()
            .any(|r| r.opponent.npc_id() == boss && r.outcome == Outcome::Won)
        {
            return;
        }
        if primary.active() {
            primary.finish(Outcome::Stopped);
        }
        for r in self.others.iter_mut().flatten().filter(|r| r.active()) {
            r.finish(Outcome::Stopped);
        }
        for (poison, round) in self.poisons.iter_mut().zip(self.others) {
            poison.reconcile(round);
        }
    }
    pub fn incoming(
        &mut self,
        reachable: [bool; MAX_OTHERS],
        hp: u16,
        braced: bool,
        recovery: u16,
    ) -> (
        u16,
        [Option<(Opponent, crate::practice::Strike)>; MAX_OTHERS],
    ) {
        self.incoming_with_target(reachable, hp, braced, recovery, true)
    }
    pub(crate) fn incoming_with_target(
        &mut self,
        reachable: [bool; MAX_OTHERS],
        hp: u16,
        braced: bool,
        recovery: u16,
        to_player: bool,
    ) -> (
        u16,
        [Option<(Opponent, crate::practice::Strike)>; MAX_OTHERS],
    ) {
        self.incoming_with_casting(reachable, hp, braced, recovery, to_player, &[])
    }
    pub(crate) fn incoming_with_casting(
        &mut self,
        reachable: [bool; MAX_OTHERS],
        hp: u16,
        braced: bool,
        recovery: u16,
        to_player: bool,
        casting: &[u32],
    ) -> (
        u16,
        [Option<(Opponent, crate::practice::Strike)>; MAX_OTHERS],
    ) {
        self.incoming_with_armor(reachable, hp, braced, recovery, (to_player, 0), casting)
    }
    pub(crate) fn incoming_with_armor(
        &mut self,
        reachable: [bool; MAX_OTHERS],
        hp: u16,
        braced: bool,
        recovery: u16,
        incoming: (bool, u16),
        casting: &[u32],
    ) -> (
        u16,
        [Option<(Opponent, crate::practice::Strike)>; MAX_OTHERS],
    ) {
        self.incoming_with_accuracy(
            reachable,
            hp,
            braced,
            recovery,
            incoming,
            casting,
            [true; MAX_OTHERS],
        )
    }
    // Extend the immutable legacy tick contract with per-impact accuracy checks.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn incoming_with_accuracy(
        &mut self,
        reachable: [bool; MAX_OTHERS],
        hp: u16,
        braced: bool,
        recovery: u16,
        incoming: (bool, u16),
        casting: &[u32],
        hits: [bool; MAX_OTHERS],
    ) -> (
        u16,
        [Option<(Opponent, crate::practice::Strike)>; MAX_OTHERS],
    ) {
        self.incoming_controlled(reachable, hp, braced, recovery, incoming, casting, hits, 0)
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn incoming_controlled(
        &mut self,
        reachable: [bool; MAX_OTHERS],
        hp: u16,
        braced: bool,
        recovery: u16,
        incoming: (bool, u16),
        casting: &[u32],
        hits: [bool; MAX_OTHERS],
        tick: u64,
    ) -> (
        u16,
        [Option<(Opponent, crate::practice::Strike)>; MAX_OTHERS],
    ) {
        self.incoming_with_cycles(
            reachable,
            hp,
            braced,
            [recovery; MAX_OTHERS],
            incoming,
            casting,
            hits,
            tick,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn incoming_with_cycles(
        &mut self,
        reachable: [bool; MAX_OTHERS],
        hp: u16,
        braced: bool,
        recovery: [u16; MAX_OTHERS],
        incoming: (bool, u16),
        casting: &[u32],
        hits: [bool; MAX_OTHERS],
        tick: u64,
    ) -> (
        u16,
        [Option<(Opponent, crate::practice::Strike)>; MAX_OTHERS],
    ) {
        self.incoming_with_modifiers(
            reachable,
            hp,
            braced,
            recovery,
            incoming,
            casting,
            hits,
            tick,
            [100; MAX_OTHERS],
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn incoming_with_modifiers(
        &mut self,
        reachable: [bool; MAX_OTHERS],
        hp: u16,
        braced: bool,
        recovery: [u16; MAX_OTHERS],
        incoming: (bool, u16),
        casting: &[u32],
        hits: [bool; MAX_OTHERS],
        tick: u64,
        outgoing: [u16; MAX_OTHERS],
    ) -> (
        u16,
        [Option<(Opponent, crate::practice::Strike)>; MAX_OTHERS],
    ) {
        self.incoming_absorbing(
            reachable,
            hp,
            braced,
            recovery,
            incoming,
            casting,
            hits,
            tick,
            outgoing,
            |_, n| n,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn incoming_absorbing(
        &mut self,
        reachable: [bool; MAX_OTHERS],
        hp: u16,
        braced: bool,
        recovery: [u16; MAX_OTHERS],
        incoming: (bool, u16),
        casting: &[u32],
        hits: [bool; MAX_OTHERS],
        tick: u64,
        outgoing: [u16; MAX_OTHERS],
        absorb: impl FnMut(u32, u16) -> u16,
    ) -> (
        u16,
        [Option<(Opponent, crate::practice::Strike)>; MAX_OTHERS],
    ) {
        self.incoming_resolved(
            reachable,
            hp,
            braced,
            recovery,
            incoming,
            casting,
            hits,
            tick,
            outgoing,
            |_, _, n| n,
            |_| false,
            absorb,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn incoming_resolved(
        &mut self,
        reachable: [bool; MAX_OTHERS],
        hp: u16,
        braced: bool,
        recovery: [u16; MAX_OTHERS],
        incoming: (bool, u16),
        casting: &[u32],
        hits: [bool; MAX_OTHERS],
        tick: u64,
        outgoing: [u16; MAX_OTHERS],
        resolve: impl FnMut(u32, bool, u16) -> u16,
        redirected: impl FnMut(u32) -> bool,
        absorb: impl FnMut(u32, u16) -> u16,
    ) -> (
        u16,
        [Option<(Opponent, crate::practice::Strike)>; MAX_OTHERS],
    ) {
        let slow_pause = self
            .secondary_ids()
            .map(|id| id.is_some_and(|id| self.controls.slow_pause(id, tick)));
        self.incoming_resolved_with_slow(
            reachable, hp, braced, recovery, incoming, casting, hits, slow_pause, outgoing,
            resolve, redirected, absorb,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn incoming_resolved_with_slow(
        &mut self,
        reachable: [bool; MAX_OTHERS],
        hp: u16,
        braced: bool,
        recovery: [u16; MAX_OTHERS],
        incoming: (bool, u16),
        casting: &[u32],
        hits: [bool; MAX_OTHERS],
        slow_pause: [bool; MAX_OTHERS],
        outgoing: [u16; MAX_OTHERS],
        resolve: impl FnMut(u32, bool, u16) -> u16,
        redirected: impl FnMut(u32) -> bool,
        absorb: impl FnMut(u32, u16) -> u16,
    ) -> (
        u16,
        [Option<(Opponent, crate::practice::Strike)>; MAX_OTHERS],
    ) {
        incoming_rounds_resolved_with_slow(
            &mut self.others,
            self.controls,
            reachable,
            hp,
            braced,
            recovery,
            incoming,
            casting,
            hits,
            slow_pause,
            outgoing,
            resolve,
            redirected,
            absorb,
        )
    }
    pub fn validate_poison(self, study: crate::dagger_study::Study) -> Result<(), String> {
        for p in self.poisons {
            crate::control_magic::validate_poison(self.controls, p)?;
        }
        for (r, p) in self.others.iter().zip(self.poisons) {
            p.validate_context(study, *r)?;
        }
        Ok(())
    }
    pub fn poison_ticks(&mut self) -> [Option<(Opponent, u16, Option<Round>)>; MAX_OTHERS] {
        let mut events = [None; MAX_OTHERS];
        for (i, event) in events.iter_mut().enumerate() {
            self.poisons[i].reconcile(self.others[i]);
            if let Some((opponent, damage)) = self.poisons[i].tick() {
                if let Some(r) = self.others[i].as_mut() {
                    if let Some(amount) = r.poison(damage) {
                        *event =
                            Some((opponent, amount, (r.outcome == Outcome::Won).then_some(*r)));
                    }
                }
            }
            self.poisons[i].reconcile(self.others[i]);
        }
        events
    }
    /// [`Round::hold_level`] for every linked opponent.
    pub(crate) fn hold_level(&mut self, career: crate::jobs::Career, hp: u16) {
        for round in self.others.iter_mut().flatten() {
            round.hold_level(career, hp);
        }
    }
    pub fn update_enemy(&mut self, round: Round) {
        if let Some(slot) = self
            .others
            .iter_mut()
            .find(|r| r.is_some_and(|r| r.opponent == round.opponent))
        {
            *slot = Some(round);
        }
    }
    /// The open formation's time limit (ticks).
    pub fn limit_ticks(self) -> Option<u32> {
        self.formation
            .and_then(|r| builtin().ok()?.resolve(r).ok().map(|f| f.limit_ticks))
    }
    /// How long the open formation has been fought (ticks).
    pub fn elapsed_ticks(self) -> u32 {
        self.elapsed
    }
    pub fn remaining_ticks(self) -> Option<u32> {
        self.formation.and_then(|r| {
            builtin()
                .ok()?
                .resolve(r)
                .ok()
                .map(|f| f.limit_ticks.saturating_sub(self.elapsed))
        })
    }
    pub fn living(self, primary: Option<Round>) -> usize {
        self.rounds(primary)
            .iter()
            .flatten()
            .filter(|r| r.active())
            .count()
    }
    pub fn tick_deadline(&mut self) -> bool {
        let Some(reference) = self.formation else {
            return false;
        };
        self.elapsed = self.elapsed.saturating_add(1);
        self.elapsed
            >= builtin()
                .expect("validated formations")
                .resolve(reference)
                .expect("validated formation reference")
                .limit_ticks
    }
    pub fn enemy(self, id: u32) -> Option<Round> {
        self.others
            .into_iter()
            .flatten()
            .find(|r| r.opponent.npc_id() == id)
    }
    pub fn secondary_ids(self) -> [Option<u32>; MAX_OTHERS] {
        self.others
            .map(|r| r.filter(|r| r.active()).map(|r| r.opponent.npc_id()))
    }
    /// Called after population/motion have consumed every terminal outcome.
    pub fn advance_target(
        &mut self,
        primary: &mut Round,
        poison: &mut crate::poison::Poison,
    ) -> bool {
        if !self.active() {
            return false;
        }
        if primary.outcome == Outcome::Won {
            if let Some(index) = self
                .others
                .iter()
                .position(|r| r.is_some_and(|r| r.active()))
            {
                let slot = &mut self.others[index];
                std::mem::swap(poison, &mut self.poisons[index]);
                let mut next = slot.unwrap();
                next.carry_player_from(*primary);
                let mut parked = *primary;
                parked.park_player();
                *slot = Some(parked);
                *primary = next;
                return true;
            }
        }
        if !primary.active() {
            self.formation = None;
            self.elapsed = 0;
            self.phase_start = None;
            self.phase_enemy = None;
            self.others = [None; MAX_OTHERS];
            self.poisons = [Default::default(); MAX_OTHERS];
        }
        false
    }
    pub fn encode_prefix(mut self) -> [u8; LEGACY_RECORD_SIZE] {
        self.controls = Default::default();
        assert!(
            !self.requires_extended_record(),
            "Expanded encounter group requires save83"
        );
        let mut legacy = [0; LEGACY_RECORD_SIZE];
        legacy.copy_from_slice(&self.encode()[..LEGACY_RECORD_SIZE]);
        legacy
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        assert!(self.controls.is_empty(), "Control fields require save67");
        let mut b = [0; RECORD_SIZE];
        if !self.used {
            return b;
        }
        let wide = !self.phased
            && self.formation.is_some_and(|r| {
                builtin().is_ok_and(|c| c.resolve(r).is_ok_and(|f| f.limit_ticks > u16::MAX.into()))
            });
        b[..8].copy_from_slice(b"FFXIGRUP");
        b[8..12].copy_from_slice(
            &(if wide {
                5u32
            } else if self.phased {
                3u32
            } else if self.reinforced {
                2u32
            } else if self.formation.is_some_and(|r| {
                builtin().is_ok_and(|c| c.resolve(r).is_ok_and(|f| f.members.len() == 1))
            }) {
                4u32
            } else {
                1u32
            })
            .to_le_bytes(),
        );
        let count = self
            .others
            .iter()
            .rposition(|r| r.is_some())
            .map_or(0, |i| i + 1);
        b[12..14].copy_from_slice(
            &(if self.phased {
                (self.elapsed >> 16) as u16
            } else {
                count as u16
            })
            .to_le_bytes(),
        );
        // Explicit group record5 splits the former count field into count u8
        // and elapsed high byte; prior record layouts remain byte-for-byte.
        if wide {
            b[12] = count as u8;
            b[13] = (self.elapsed >> 16) as u8;
        }
        b[14..16].copy_from_slice(&(self.elapsed as u16).to_le_bytes());
        if let Some(r) = self.formation {
            b[16..32].copy_from_slice(&r.encode());
        }
        for ((r, poison), row) in self
            .others
            .iter()
            .zip(self.poisons)
            .zip(b[32..].as_chunks_mut::<80>().0)
        {
            row[..32].copy_from_slice(&Round::encode_saved(*r));
            if let Some(reference) = r.and_then(|r| r.enemy_reference()) {
                row[32..48].copy_from_slice(&reference.encode());
            }
            row[48..80].copy_from_slice(&poison.encode());
        }
        if self.phased {
            b[32..36].copy_from_slice(&self.phase_start.unwrap_or(u32::MAX).to_le_bytes());
            if let Some(r) = self.phase_enemy {
                b[36..52].copy_from_slice(&r.encode());
            }
        }
        b
    }
    pub fn decode(b: &[u8], career: Career) -> Result<Self, String> {
        // The old codec only needed caps while decoding an occupied secondary.
        // First preserve all structural/empty-record refusals without touching
        // a possibly invalid career, then validate it; the whole record's validation
        // holds the HP to the character's own maximum.
        let result = Self::decode_for_cap(b, crate::resources::MAX_RESOURCE)?;
        if result.others.iter().any(Option::is_some) {
            career.validate(crate::job_content::rules_for(career)?)?;
        }
        Ok(result)
    }
    /// New combined callers may decode structurally with MAX_RESOURCE, then
    /// authenticate the exact derived cap through their complete context.
    pub fn decode_for_cap(b: &[u8], hp_cap: u16) -> Result<Self, String> {
        if hp_cap == 0 || hp_cap > crate::resources::MAX_RESOURCE {
            return Err("Invalid formation decode resource cap".into());
        }
        if ![LEGACY_RECORD_SIZE, RECORD_SIZE].contains(&b.len()) {
            return Err("Invalid group record extent".into());
        }
        let legacy = b.len() == LEGACY_RECORD_SIZE;
        let mut expanded = [0; RECORD_SIZE];
        expanded[..b.len()].copy_from_slice(b);
        let b = &expanded;
        if *b == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        let phased = b[8..12] == 3u32.to_le_bytes();
        let wide = b[8..12] == 5u32.to_le_bytes();
        let count = if phased {
            0
        } else if wide {
            usize::from(b[12])
        } else {
            u16::from_le_bytes(b[12..14].try_into().unwrap()) as usize
        };
        if &b[..8] != b"FFXIGRUP"
            || ![
                1u32.to_le_bytes(),
                2u32.to_le_bytes(),
                3u32.to_le_bytes(),
                4u32.to_le_bytes(),
                5u32.to_le_bytes(),
            ]
            .contains(&b[8..12].try_into().unwrap())
            || count
                > if legacy {
                    LEGACY_MAX_OTHERS
                } else {
                    MAX_OTHERS
                }
            || b[if phased { 52 } else { 32 + count * 80 }..]
                .iter()
                .any(|v| *v != 0)
        {
            return Err("Unknown or corrupt group record".into());
        }
        let formation = if b[16..32] == [0; 16] {
            None
        } else {
            Some(Reference {
                id: u32::from_le_bytes(b[16..20].try_into().unwrap()),
                revision: u32::from_le_bytes(b[20..24].try_into().unwrap()),
                fingerprint: u64::from_le_bytes(b[24..32].try_into().unwrap()),
            })
        };
        let single = b[8..12] == 4u32.to_le_bytes();
        if single {
            if count != 0
                || !formation.is_some_and(|r| {
                    builtin().is_ok_and(|c| c.resolve(r).is_ok_and(|f| f.members.len() == 1))
                })
            {
                return Err("Single-enemy formation/participants mismatch".into());
            }
        } else if !phased && formation.is_some() != (count > 0) {
            return Err("Formation/participants mismatch".into());
        }
        if let Some(r) = formation {
            let f = builtin()?.resolve(r)?;
            if wide != (f.second_phase.is_none() && f.limit_ticks > u16::MAX.into()) {
                return Err(
                    "Group timer record does not match its immutable formation; preserve save"
                        .into(),
                );
            }
        } else if wide {
            return Err("Wide timer without a formation; preserve save".into());
        }
        let mut result = Self {
            used: true,
            elapsed: u32::from(u16::from_le_bytes(b[14..16].try_into().unwrap()))
                | if phased {
                    u32::from(u16::from_le_bytes(b[12..14].try_into().unwrap())) << 16
                } else if wide {
                    u32::from(b[13]) << 16
                } else {
                    0
                },
            formation,
            reinforced: b[8..12] == 2u32.to_le_bytes(),
            phased,
            phase_enemy: if phased {
                Reference::decode(&b[36..52])?
            } else {
                None
            },
            phase_start: if phased {
                let t = u32::from_le_bytes(b[32..36].try_into().unwrap());
                (t != u32::MAX).then_some(t)
            } else {
                None
            },
            ..Self::default()
        };
        for ((slot, poison), row) in result
            .others
            .iter_mut()
            .zip(result.poisons.iter_mut())
            .take(count)
            .zip(b[32..].as_chunks::<80>().0)
        {
            if *row == [0; 80] {
                if !result.reinforced {
                    return Err("Empty legacy group participant".into());
                }
                continue;
            }
            *poison = crate::poison::Poison::decode_with_area(&row[48..80], true)?;
            let reference =
                Reference::decode(&row[32..48])?.ok_or("Secondary enemy lacks a definition")?;
            *slot = Round::decode_saved_with_definition(
                &row[..32],
                hp_cap,
                true,
                false,
                true,
                Some(reference),
            )?;
            if slot.is_none() {
                return Err("Empty secondary enemy record".into());
            }
        }
        if if legacy {
            result.encode_prefix().as_slice() != &b[..LEGACY_RECORD_SIZE]
        } else {
            result.encode().as_slice() != b
        } {
            return Err("Noncanonical group slots".into());
        }
        Ok(result)
    }
}

#[cfg(test)]
mod secondary_engine_tests {
    use super::*;

    #[test]
    fn ambient_scripted_actor_includes_every_formation_revision_and_excludes_ordinary_native() {
        let catalog = builtin().unwrap();
        for formation in &catalog.formations {
            for id in &formation.members {
                assert!(scripted_actor(*id).unwrap());
            }
        }
        let ordinary = 0x01064007;
        crate::enemies::builtin().unwrap().actor(ordinary).unwrap();
        assert!(!scripted_actor(ordinary).unwrap());
    }

    #[test]
    fn ambient_extracted_engine_keeps_real_group_order_impacts_and_shared_hp_exact() {
        let career = Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let formation = builtin().unwrap().current(1).unwrap();
        let primary = Round::for_career(Opponent::Area(formation.members[0]), 100, career).unwrap();
        let mut group = Group::begin(formation, primary, career).unwrap();
        assert_eq!(group.secondary_ids().into_iter().flatten().count(), 2);
        assert!(group
            .controls
            .apply(formation.members[1], crate::spellbook::Spell::Slow, 1));
        let mut rows = group.others;
        let mut hp = primary.player_hp;
        let mut observed = Vec::new();
        for tick in 0..360 {
            let controls = group.controls;
            let slow = group
                .secondary_ids()
                .map(|id| id.is_some_and(|id| controls.slow_pause(id, tick)));
            let mut delegated = Vec::new();
            let mut extracted = Vec::new();
            let expected = group.incoming_resolved_with_slow(
                [true; MAX_OTHERS],
                hp,
                false,
                [60; MAX_OTHERS],
                (true, 0),
                &[],
                [true; MAX_OTHERS],
                slow,
                [100; MAX_OTHERS],
                |id, outgoing, amount| {
                    delegated.push((id, outgoing, amount));
                    amount
                },
                |id| id == formation.members[2],
                |_, amount| amount.saturating_sub(1),
            );
            let actual = incoming_rounds_resolved_with_slow(
                &mut rows,
                controls,
                [true; MAX_OTHERS],
                hp,
                false,
                [60; MAX_OTHERS],
                (true, 0),
                &[],
                [true; MAX_OTHERS],
                slow,
                [100; MAX_OTHERS],
                |id, outgoing, amount| {
                    extracted.push((id, outgoing, amount));
                    amount
                },
                |id| id == formation.members[2],
                |_, amount| amount.saturating_sub(1),
            );
            assert_eq!(actual, expected);
            assert_eq!(
                extracted, delegated,
                "native resolution/RNG handoff order at{tick}"
            );
            assert_eq!(rows, group.others);
            hp = actual.0;
            observed.extend(
                actual
                    .1
                    .into_iter()
                    .flatten()
                    .map(|(opponent, _)| opponent.npc_id()),
            );
        }
        assert!(observed.contains(&formation.members[1]));
        assert!(observed.contains(&formation.members[2]));
        assert!(hp < primary.player_hp);
        assert!(rows
            .into_iter()
            .flatten()
            .all(|round| round.player_swing.is_none() && round.cooldown == 0));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn six_member_timer_record_retains_30_minutes_across_u16_boundary() {
        let c = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let f = builtin()
            .unwrap()
            .current(crate::nation_mission::rank_seven::SECRET_FORMATION)
            .unwrap();
        let p = Round::for_career(Opponent::Area(f.members[0]), 100, c).unwrap();
        let mut g = Group::begin(f, p, c).unwrap();
        for elapsed in [0, 65535, 65536, 107999] {
            g.elapsed = elapsed;
            let b = g.encode();
            assert_eq!(b[8..12], 5u32.to_le_bytes());
            assert_eq!(b[12], 5);
            assert_eq!(Group::decode(&b, c).unwrap(), g);
        }
        let mut corrupt = g.encode();
        corrupt[12] = 8;
        assert!(Group::decode(&corrupt, c).is_err());
        let mut downgraded = g.encode();
        downgraded[8..12].copy_from_slice(&1u32.to_le_bytes());
        assert!(Group::decode(&downgraded, c).is_err());
        assert_eq!(g.remaining_ticks(), Some(1));
        assert!(g.tick_deadline());
    }
    #[test]
    fn rank_ten_opening_force_has_eleven_simultaneous_saved_combatants() {
        let career = Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let formation = builtin()
            .unwrap()
            .current(13)
            .expect("rank-ten opening formation");
        assert!(formation.optional_rank_ten);
        assert_eq!(formation.members, crate::nation_mission::finale::FIRST_ORCS);
        let primary = Round::for_career(Opponent::Area(formation.members[0]), 100, career).unwrap();
        let group = Group::begin(formation, primary, career).unwrap();
        assert!(group.requires_extended_record());
        assert_eq!(group.living(Some(primary)), 11);
        let saved = group.encode();
        assert_eq!(saved.len(), RECORD_SIZE);
        assert_eq!(u16::from_le_bytes(saved[12..14].try_into().unwrap()), 10);
        assert_eq!(Group::decode(&saved, career).unwrap(), group);
        assert!(std::panic::catch_unwind(|| group.encode_prefix()).is_err());

        let commanders = builtin()
            .unwrap()
            .current(14)
            .expect("rank-ten commanders formation");
        assert!(commanders.optional_rank_ten);
        assert_eq!(
            commanders.members,
            crate::nation_mission::finale::COMMANDERS
        );
        let birds = builtin()
            .unwrap()
            .current(15)
            .expect("rank-ten paired-bird formation");
        assert!(birds.optional_rank_ten);
        assert_eq!(birds.members, crate::nation_mission::finale::BIRDS);
    }
    #[test]
    fn secondary_nio_special_modifies_actual_strike_without_changing_timing() {
        use crate::nation_mission::finale::{lightbringer::combat::NIO_FORMATION, NIOS};
        let c = Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let r = Round::for_career(Opponent::Area(NIOS[0]), 100, c).unwrap();
        let mut ordinary =
            Group::begin(builtin().unwrap().current(NIO_FORMATION).unwrap(), r, c).unwrap();
        let mut special = ordinary;
        for tick in 0..600 {
            let (_, base) = ordinary.incoming_with_modifiers(
                [true; MAX_OTHERS],
                100,
                false,
                [180; MAX_OTHERS],
                (false, 0),
                &[],
                [true; MAX_OTHERS],
                tick,
                [100; MAX_OTHERS],
            );
            let (_, boosted) = special.incoming_with_modifiers(
                [true; MAX_OTHERS],
                100,
                false,
                [180; MAX_OTHERS],
                (false, 0),
                &[],
                [true; MAX_OTHERS],
                tick,
                [150; MAX_OTHERS],
            );
            assert_eq!(base[0].is_some(), boosted[0].is_some());
            if let (Some((id, a)), Some((other, b))) = (base[0], boosted[0]) {
                assert_eq!(id, Opponent::Area(NIOS[1]));
                assert_eq!(id, other);
                assert!(a.amount > 0);
                assert_eq!(b.amount, a.amount * 150 / 100);
                return;
            }
        }
        panic!("Secondary Nio never attacked");
    }
    #[test]
    fn temple_encounters_hide_all_unadmitted_groups_and_preserve_active_members() {
        use crate::nation_mission::finale::{lightbringer::TEMPLE, GUARDIAN, NIOS};
        let c = Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        assert_eq!(
            Group::default().hidden_actors(None, TEMPLE),
            vec![GUARDIAN, NIOS[0], NIOS[1]]
        );
        for (formation, hidden) in [(11, NIOS.to_vec()), (12, vec![GUARDIAN])] {
            let f = builtin().unwrap().current(formation).unwrap();
            assert!(f.optional_lightbringer);
            assert!(!f.room_transport);
            let primary = Round::for_career(Opponent::Area(f.members[0]), 100, c).unwrap();
            let group = Group::begin(f, primary, c).unwrap();
            assert_eq!(group.hidden_actors(Some(primary), TEMPLE), hidden);
            let restored = Group::decode(&group.encode(), c).unwrap();
            assert_eq!(restored, group);
            assert_eq!(restored.hidden_actors(Some(primary), TEMPLE), hidden);
        }
    }
    #[test]
    fn royal_single_boss_is_versioned_hidden_before_admission_and_roundtrips() {
        use super::*;
        let c = Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let f = builtin().unwrap().current(6).unwrap();
        let primary = Round::for_career(Opponent::Area(f.members[0]), 100, c).unwrap();
        // (Bastok 6-1's Sphinxes wait in the same area.)
        let sphinxes = &builtin().unwrap().current(22).unwrap().members;
        let hidden: Vec<u32> = f.members.iter().chain(sphinxes).copied().collect();
        assert_eq!(Group::default().hidden_actors(None, f.scene), hidden);
        let mut g = Group::begin(f, primary, c).unwrap();
        assert_eq!(&g.hidden_actors(Some(primary), f.scene), sphinxes);
        assert_eq!(g.secondary_ids(), [None; MAX_OTHERS]);
        assert_eq!(Group::decode(&g.encode(), c).unwrap(), g);
        for _ in 0..1799 {
            g.tick_deadline();
            assert!(!g.thousand_needles(Some(primary)));
        }
        g.tick_deadline();
        assert!(g.thousand_needles(Some(primary)));
        let bytes = g.encode();
        assert_eq!(
            g.thousand_needles_with_sleep(Some(primary), false),
            g.thousand_needles(Some(primary))
        );
        assert!(!g.thousand_needles_with_sleep(Some(primary), true));
        assert_eq!(
            g.encode(),
            bytes,
            "sleep query cannot retick or pause the attempt clock"
        );
        let mut resumed = Group::decode(&g.encode(), c).unwrap();
        resumed.tick_deadline();
        assert!(!resumed.thousand_needles(Some(primary)));
        let row = "formation 6 1 sandoria.royal.dreamrose 125 a9ba97063f31e164 0x0107d21c 54000 0x0107d1b5";
        assert!(Catalog::parse(&format!("FFXI_FORMATIONS 6\n{row}")).is_err());
        assert!(Catalog::parse(&format!("FFXI_FORMATIONS 7\n{row}")).is_ok());
        assert!(Catalog::parse(
            "FFXI_FORMATIONS 7\nformation 6 1 bad 125 a9ba97063f31e164 0x0107d21c 54000 room"
        )
        .is_err());
    }
    use super::*;
    #[test]
    fn staggered_waves_reuse_dead_slots_and_resume_sparse_participants_exactly() {
        let career = Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let f = builtin()
            .unwrap()
            .current(crate::nation_mission::feiyin::FORMATION)
            .unwrap();
        let primary = Round::for_career(Opponent::Area(f.members[0]), 100, career).unwrap();
        let mut g = Group::begin(f, primary, career).unwrap();
        assert_eq!(g.living(Some(primary)), 3);
        let pop = crate::area_combat::Population::new(
            &crate::area::Definition::new_with_spawn(
                crate::area::Binding {
                    scene: f.scene,
                    area_ordinal: f.area,
                    entity_slot: 6926,
                    entity_source: 1,
                    area_source: 2,
                },
                f.members
                    .iter()
                    .enumerate()
                    .map(|(i, id)| crate::area::Actor {
                        id: *id,
                        source_row: i as u32 + 1,
                        name: "fixture".into(),
                        role: crate::area::Role::Hostile,
                        home: glam::Vec3::new(i as f32 * 2., 0., 0.),
                        radius: 0.3,
                        height: 1.8,
                    })
                    .collect(),
                glam::Vec3::new(0., 0., 10.),
            )
            .unwrap(),
        );
        assert!(g.pending_reinforcements(Some(primary), &pop).is_empty());
        g.elapsed = 899;
        let saved = g.encode();
        assert_eq!(&saved[8..12], &2u32.to_le_bytes());
        g = Group::decode(&saved, career).unwrap();
        assert_eq!(g.encode(), saved);
        g.tick_deadline();
        let first = 0x010ce004;
        let second = 0x010ce005;
        assert_eq!(g.pending_reinforcements(Some(primary), &pop), vec![first]);
        g.add_reinforcement(first, primary, career).unwrap();
        assert!(g.add_reinforcement(first, primary, career).is_err());
        assert_eq!(g.living(Some(primary)), 4);
        g.elapsed = 1019;
        assert!(!g
            .pending_reinforcements(Some(primary), &pop)
            .contains(&second));
        g.tick_deadline();
        assert!(g
            .pending_reinforcements(Some(primary), &pop)
            .contains(&second));
        g.add_reinforcement(second, primary, career).unwrap();
        let mut killed = g.enemy(first).unwrap();
        killed.finish(Outcome::Won);
        g.update_enemy(killed);
        g.retire_reinforcements();
        assert!(g.enemy(first).is_none());
        assert!(g.enemy(second).is_some());
        let sparse = g.encode();
        assert_eq!(Group::decode(&sparse, career).unwrap(), g);
        g.validate(Some(primary), career, f.scene, 1, &pop).unwrap();
        g.elapsed = 2699;
        g.tick_deadline();
        assert!(g
            .pending_reinforcements(Some(primary), &pop)
            .contains(&first));
        g.add_reinforcement(first, primary, career).unwrap();
        assert_eq!(g.enemy(first).unwrap().enemy_hp, 100);
        let mut bad = sparse;
        bad[8..12].copy_from_slice(&1u32.to_le_bytes());
        assert!(Group::decode(&bad, career).is_err());
    }
    #[test]
    fn legacy_archlich_battle_keeps_all_seven_members_and_its_byte_format() {
        let career = Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let c = builtin().unwrap();
        let f = c
            .formations
            .iter()
            .find(|f| f.reference.id == 4 && f.reference.revision == 1)
            .unwrap();
        let primary = Round::for_career(Opponent::Area(f.members[0]), 100, career).unwrap();
        let g = Group::begin(f, primary, career).unwrap();
        assert_eq!(g.living(Some(primary)), 7);
        let mut hidden = crate::nation_mission::finale::FIRST_ORCS.to_vec();
        hidden.extend(crate::nation_mission::finale::COMMANDERS);
        hidden.sort_unstable();
        assert_eq!(g.hidden_actors(Some(primary), f.scene), hidden);
        let bytes = g.encode();
        assert_eq!(&bytes[8..12], &1u32.to_le_bytes());
        assert_eq!(Group::decode(&bytes, career).unwrap(), g);
    }
    #[test]
    fn room_admission_is_revisioned_and_legacy_formation_rows_remain_exact() {
        let catalog = builtin().unwrap();
        for id in [2, 3] {
            let legacy = catalog
                .formations
                .iter()
                .find(|f| f.reference.id == id && f.reference.revision == 1)
                .unwrap();
            assert!(!legacy.room_transport);
            let current = catalog.current(id).unwrap();
            assert!(current.room_transport);
            assert_eq!(current.reference.revision, 2);
            assert_eq!(current.members, legacy.members);
            assert_eq!(current.limit_ticks, 54000);
            assert!(catalog.resolve(legacy.reference).is_ok());
        }
        assert!(!catalog.current(1).unwrap().room_transport);
        let row = "formation 2 2 sandoria.journey.dark 144 03e8c227488672ed 0x010902db 54000 room 0x01090001 0x01090002";
        assert!(Catalog::parse(&format!("FFXI_FORMATIONS 1\n{row}\n")).is_err());
        assert!(
            Catalog::parse(&format!("FFXI_FORMATIONS 2\n{row}\n"))
                .unwrap()
                .current(2)
                .unwrap()
                .room_transport
        );
    }
    #[test]
    fn boss_victory_stops_living_attendants_even_when_boss_is_not_selected() {
        let career = Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let f = builtin()
            .unwrap()
            .current(crate::nation_mission::feiyin::FORMATION)
            .unwrap();
        assert_eq!(
            f.victory_actor,
            Some(crate::nation_mission::feiyin::ARCHLICH)
        );
        for boss_selected in [true, false] {
            let mut primary = Round::for_career(
                Opponent::Area(f.members[0]),
                crate::resources::caps(career).hp,
                career,
            )
            .unwrap();
            let mut group = Group::begin(f, primary, career).unwrap();
            let mut poison = Default::default();
            if !boss_selected {
                assert!(group.switch(&mut primary, &mut poison, f.members[1]));
            }
            if boss_selected {
                primary.finish(Outcome::Won);
            } else {
                let mut boss = group.enemy(f.members[0]).unwrap();
                boss.finish(Outcome::Won);
                group.update_enemy(boss);
            }
            group
                .synchronize(&mut primary, career, crate::resources::caps(career).hp)
                .unwrap();
            let rounds = group.rounds(Some(primary));
            assert_eq!(
                rounds
                    .iter()
                    .flatten()
                    .filter(|r| r.outcome == Outcome::Won)
                    .count(),
                1
            );
            assert_eq!(group.living(Some(primary)), 0);
            group.advance_target(&mut primary, &mut poison);
            assert!(!group.active());
            assert!(!group.room_transport());
        }
    }
    #[test]
    fn objective_actor_must_be_a_member_and_old_formation_references_remain_exact() {
        let row = "formation 4 1 sandoria.feiyin.archlich 206 0a378f9139dca421 0x010ce252 54000 room boss=0x010ce001 0x010ce001 0x010ce002";
        assert!(Catalog::parse(&format!("FFXI_FORMATIONS 2\n{row}\n")).is_err());
        assert!(Catalog::parse(&format!(
            "FFXI_FORMATIONS 3\n{}\n",
            row.replace("boss=0x010ce001", "boss=0x010ce099")
        ))
        .is_err());
        let old = include_str!("../content/campaign/formations.txt")
            .lines()
            .filter(|line| {
                line.starts_with("formation 1 ")
                    || line.starts_with("formation 2 ")
                    || line.starts_with("formation 3 ")
            })
            .collect::<Vec<_>>()
            .join("\n");
        let old = Catalog::parse(&format!("FFXI_FORMATIONS 2\n{old}\n")).unwrap();
        for id in 1..=3 {
            assert!(builtin()
                .unwrap()
                .resolve(old.current(id).unwrap().reference)
                .is_ok());
        }
    }
    #[test]
    fn retarget_preserves_delay_and_off_target_poison_through_codec() {
        let career = Career::start_campaign_encounters(
            crate::jobs::Job::Thief,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let formation = builtin().unwrap().current(1).unwrap();
        let mut primary =
            Round::for_career(Opponent::Area(formation.members[0]), 100, career).unwrap();
        let mut group = Group::begin(formation, primary, career).unwrap();
        let mut poison = crate::poison::Poison::default();
        poison.apply(primary.opponent, 1000);
        primary.attack_with_timing(23, 228);
        assert!(!group.switch(&mut primary, &mut poison, formation.members[1]));
        for _ in 0..30 {
            primary.tick_events_with_enemy_recovery(
                false,
                false,
                crate::campaign_timing::enemy_recovery(career),
            );
        }
        assert_eq!(primary.cooldown, 198);
        assert!(group.switch(&mut primary, &mut poison, formation.members[1]));
        assert_eq!(primary.cooldown, 198);
        assert!(poison.effect().is_none());
        for _ in 0..119 {
            assert!(group.poison_ticks().iter().all(Option::is_none));
        }
        let bytes = group.encode();
        let mut copy = Group::decode(&bytes, career).unwrap();
        assert_eq!(copy, group);
        let events = copy.poison_ticks();
        assert!(events
            .iter()
            .flatten()
            .any(
                |(target, amount, won)| target.npc_id() == formation.members[0]
                    && *amount == 2
                    && won.is_none()
            ));
        assert_eq!(copy.enemy(formation.members[0]).unwrap().enemy_hp, 118);
        assert!(copy.switch(&mut primary, &mut poison, formation.members[0]));
        assert!(poison.effect().is_some());
        assert_eq!(primary.cooldown, 198);
        let mut bad = bytes;
        bad[24] ^= 1;
        assert!(Group::decode(&bad, career).is_err());
        copy.elapsed = 53999;
        assert!(copy.tick_deadline());
    }
}

#[cfg(test)]
mod absorption_tests {
    use super::*;
    #[test]
    fn absorption_secondary_attackers_share_one_finite_player_pool_before_defeat() {
        let c = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::WhiteMage,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let mut field = crate::absorption::Field::default();
        field.adopt(c, true).unwrap();
        field.apply(0, 350, 600);
        let mut group = Group::default();
        for (i, opponent) in [Opponent::Scout, Opponent::Rival].into_iter().enumerate() {
            let mut r = crate::practice::Round::for_opponent(opponent, 1);
            r.enemy_swing = Some(14);
            group.others[i] = Some(r);
        }
        let mut baseline = group;
        let (baseline_hp, _) = baseline.incoming_with_modifiers(
            [true; MAX_OTHERS],
            100,
            false,
            [60; MAX_OTHERS],
            (true, 0),
            &[],
            [true; MAX_OTHERS],
            0,
            [100; MAX_OTHERS],
        );
        let total = 100 - baseline_hp;
        let (hp, events) = group.incoming_absorbing(
            [true; MAX_OTHERS],
            1,
            false,
            [60; MAX_OTHERS],
            (true, 0),
            &[],
            [true; MAX_OTHERS],
            0,
            [100; MAX_OTHERS],
            |_, n| field.absorb(0, n),
        );
        assert_eq!(hp, 1);
        assert_eq!(events.into_iter().flatten().count(), 2);
        assert_eq!(field.at(0).capacity, 350 - total);
    }
}

#[cfg(test)]
mod physical_secondary_tests {
    use super::*;
    #[test]
    fn physical_secondary_damage_is_resolved_once_and_stops_after_player_defeat() {
        let mut r = Round::default();
        r.enemy_swing = Some(14);
        let mut g = Group::default();
        g.others[0] = Some(r);
        let mut r2 = r;
        r2.opponent = Opponent::Rival;
        g.others[1] = Some(r2);
        let mut calls = Vec::new();
        let (hp, events) = g.incoming_resolved(
            [true; MAX_OTHERS],
            5,
            true,
            [30; MAX_OTHERS],
            (true, 999),
            &[],
            [true; MAX_OTHERS],
            0,
            [999; MAX_OTHERS],
            |id, out, _| {
                assert!(!out);
                calls.push(id);
                30
            },
            |_| false,
            |_, n| n,
        );
        assert_eq!(hp, 0);
        assert_eq!(calls, vec![Opponent::Scout.npc_id()]);
        assert_eq!(events[0].unwrap().1.amount, 5);
        assert!(events[1].is_none());
    }
    #[test]
    fn physical_secondary_redirect_preserves_player_hp_and_does_not_use_player_absorption() {
        let mut r = Round::default();
        r.enemy_swing = Some(14);
        let mut g = Group::default();
        g.others[0] = Some(r);
        let (hp, events) = g.incoming_resolved(
            [true; MAX_OTHERS],
            100,
            true,
            [30; MAX_OTHERS],
            (true, 999),
            &[],
            [true; MAX_OTHERS],
            0,
            [999; MAX_OTHERS],
            |_, _, _| 30,
            |id| id == Opponent::Scout.npc_id(),
            |_, _| panic!("Trion redirected attack used player shield"),
        );
        assert_eq!(hp, 100);
        assert_eq!(events[0].unwrap().1.amount, 30);
    }
}

#[cfg(test)]
mod defense_secondary_tests {
    use super::*;
    #[test]
    fn defenses_secondary_actual_parry_cancels_before_brace_and_absorption() {
        use crate::{
            melee_skills::{self, Skill},
            physical::{DefenseProfile, Fighter},
        };
        let c = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let mut rng = melee_skills::State::default();
        rng.adopt(c, [0; 4]).unwrap();
        rng.adopt_extension(c, true).unwrap();
        rng.adopt_defense(c, true).unwrap();
        let p = DefenseProfile {
            recipient: 0,
            skills: [200; 3],
            eligible: [false, false, true],
            shield: None,
            parry_bonus: 0,
            shield_bonus: 0,
            block_bonus: 0,
        };
        let f = Fighter {
            level: 1,
            stats: crate::attributes::Values([30; 7]),
            damage: 98,
            rank: 10,
            attack: 100,
            defense: 100,
            accuracy: 100,
            evasion: 100,
            staff: false,
            critical: false,
            critical_bonus: 0,
            critical_evasion: 0,
            critical_damage: 0,
            critical_defense: 0,
            damage_limit: 0,
            immune: false,
        };
        let mut expected = None;
        for _ in 0..256 {
            let mut probe = rng;
            if probe.roll(crate::defensive_skills::chance(200, 100, None)) {
                expected = Some(probe);
                break;
            }
            rng.roll(100);
        }
        let expected = expected.unwrap();
        let mut r = Round::default();
        r.enemy_swing = Some(14);
        let mut g = Group::default();
        g.others[0] = Some(r);
        let mut procs = Vec::new();
        let (hp, events) = g.incoming_resolved(
            [true; MAX_OTHERS],
            100,
            true,
            [30; MAX_OTHERS],
            (true, 999),
            &[],
            [true; MAX_OTHERS],
            0,
            [999; MAX_OTHERS],
            |_, _, _| {
                let o = crate::physical::resolve_defended(f, f, p, &mut rng);
                procs.push(o.defense);
                o.damage
            },
            |_| false,
            |_, n| {
                assert_eq!(n, 0);
                n
            },
        );
        assert_eq!(hp, 100);
        assert_eq!(events[0].unwrap().1.amount, 0);
        assert_eq!(procs, vec![Some(Skill::Parry)]);
        assert_eq!(rng, expected);
        for mode in 0..3 {
            let mut r = Round::default();
            r.enemy_swing = Some(14);
            let mut g = Group::default();
            g.others[0] = Some(r);
            let before = rng;
            let casting = [Opponent::Scout.npc_id()];
            g.incoming_resolved(
                [mode != 0; MAX_OTHERS],
                100,
                false,
                [30; MAX_OTHERS],
                (true, 0),
                if mode == 2 { &casting } else { &[] },
                [mode != 1; MAX_OTHERS],
                0,
                [100; MAX_OTHERS],
                |_, _, _| panic!("cancelled opportunity reached defense"),
                |_| false,
                |_, n| n,
            );
            assert_eq!(rng, before);
        }
    }
}
