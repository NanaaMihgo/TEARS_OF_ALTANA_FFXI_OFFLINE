//! Own-source conservative named endpoint census. This enumerates reachable
//! script instructions, not only the branch selected by one playthrough.
//! An incomplete traversal is reported explicitly and cannot certify absence.
use formats::event::{ops, PLAYER_ACTOR};
use std::collections::BTreeSet;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Scene {
    pub zone: u32,
    pub event: u16,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Requirement {
    pub scene: Scene,
    pub block: u32,
    pub offset: u32,
    pub opcode: u8,
    pub source: u32,
    pub target: u32,
    pub name: [u8; 4],
    pub file: Option<u32>,
    pub race: bool,
}
impl Requirement {
    pub fn actor_owned(&self) -> bool {
        !matches!(self.opcode, 0x2d | 0x51 | 0x54)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mapping {
    Pc,
    Creature { model: u16, identity: u64 },
    PlayerSelectionRequired,
    Unmapped,
}
#[derive(Clone, Debug, Default)]
pub struct Census {
    pub requirements: Vec<Requirement>,
    pub incomplete: Vec<String>,
    /// Areas the scene can be in: its zone plus every op 34/35 area. An area
    /// task (2D/51/54) looks its routine up in the current area's file
    /// (SPEC-event-area-task).
    pub areas: BTreeSet<u32>,
}
/// The client's area-file rule (SPEC-event-area-task): below 600 the area id
/// plus 100, otherwise plus 0x144F7 (`formats::event::area_file`). `area` is
/// a client area id: a zone from 256 is its area 444 higher (re828,
/// `formats::event::zone_area`).
pub fn area_file(area: u32) -> u32 {
    formats::event::area_file(area)
}
/// The engine's opening and served nation tables are the authoritative request
/// catalog. Explicit diagnostic scenes are appended by the caller.
pub fn supported_scenes(_events: &crate::events::Events, extra: &[Scene]) -> Vec<Scene> {
    let mut out = BTreeSet::new();
    for opening in world_core::opening::OPENINGS {
        out.insert(Scene {
            zone: u32::from(opening.zone),
            event: opening.event,
        });
    }
    for line in world_core::nation_events::LINES
        .iter()
        .filter(|line| world_core::nation_events::served(line))
    {
        for step in line
            .steps
            .iter()
            .chain(line.fork().map_or(&[][..], |f| f.steps))
        {
            if let world_core::nation_events::Trigger::Talk(talks) = step.trigger {
                for talk in talks {
                    out.insert(Scene {
                        zone: u32::from(talk.npc.zone),
                        event: talk.event,
                    });
                }
            }
            for talk in step.reminders {
                out.insert(Scene {
                    zone: u32::from(talk.npc.zone),
                    event: talk.event,
                });
            }
        }
    }
    // re777: the San d'Oria missions' owned events.
    for (zone, event, _) in world_core::sandoria_events::scenes() {
        out.insert(Scene {
            zone: u32::from(zone),
            event,
        });
    }
    // re789: the Rise of the Zilart line's owned events.
    for (zone, event, _) in world_core::zilart_events::scenes() {
        out.insert(Scene {
            zone: u32::from(zone),
            event,
        });
    }
    // The Chains of Promathia line's owned events.
    for (zone, event, _) in world_core::promathia_events::scenes()
        .into_iter()
        .chain(world_core::aht_urhgan_events::scenes())
        // A Crystalline Prophecy's scenes.
        .chain(world_core::acp::scenes())
        // A Shantotto Ascension's scenes.
        .chain(world_core::asa::scenes())
        // Rhapsodies of Vana'diel's scenes.
        .chain(world_core::rov::scenes())
    {
        out.insert(Scene {
            zone: u32::from(zone),
            event,
        });
    }
    // re797: the Cavernous Maws' owned events (WotG mission 1, the add and
    // warp events) of the maw pairs the catalog carries on both sides.
    // re803: and Abyssea's (its maws, Conflux Surveyors, Veridical
    // Confluxes and Joachim's quest events).
    for (zone, event, _) in world_core::shadowreign::scenes()
        .into_iter()
        .chain(world_core::abyssea::scenes())
    {
        out.insert(Scene {
            zone: u32::from(zone),
            event,
        });
    }
    // re802: the Windurst Crystal War quests' owned events.
    for (zone, event, _) in world_core::crystal_war::scenes() {
        out.insert(Scene {
            zone: u32::from(zone),
            event,
        });
    }
    out.extend(extra.iter().copied());
    // Keep missing zones visible to Plan::build. A partial cache must not
    // silently shrink the declared supported catalog to what it contains.
    out.into_iter().collect()
}
fn endpoint(raw: u32, owner: u32) -> u32 {
    match raw {
        PLAYER_ACTOR | 0x7fff_ffc0 | 0x7fff_fff9 => PLAYER_ACTOR,
        formats::event::OWNER_ACTOR => owner,
        v if v < 0x0100_0000 => owner,
        v => v,
    }
}
pub fn mapping(actor: u32, name: &str, rows: &[crate::monster_models::Row]) -> Mapping {
    if actor == PLAYER_ACTOR {
        return Mapping::PlayerSelectionRequired;
    }
    let key = format!("entity:{actor:08x}");
    if let Some(row) = crate::monster_models::lookup(rows, &key)
        .or_else(|| crate::monster_models::lookup(rows, name))
    {
        return row
            .model
            .map_or(Mapping::Unmapped, |model| Mapping::Creature {
                model,
                identity: row.identity,
            });
    }
    match world_core::npc_look::look(actor).map(|row| row.appearance) {
        Some(world_core::npc_look::Appearance::Body { .. }) => Mapping::Pc,
        _ => Mapping::Unmapped,
    }
}
impl Census {
    pub fn scene(data: &engine::event::ZoneData, event: u16) -> Self {
        let scene = Scene {
            zone: data.zone,
            event,
        };
        let mut result = Self::default();
        let mut seen = BTreeSet::new();
        let mut dynamic_area = Vec::new();
        let mut todo = data
            .script
            .joining(event)
            .flat_map(|(i, b)| {
                [
                    b.entries.first().map(|e| (i, usize::from(e.offset))),
                    b.entry_for(event)
                        .map(|entry| (i, usize::from(b.entries[entry].offset))),
                ]
                .into_iter()
                .flatten()
            })
            .collect::<Vec<_>>();
        if todo.is_empty() {
            result
                .incomplete
                .push(format!("{}/{event}: no joining entry", data.zone));
        }
        while let Some((block, ip)) = todo.pop() {
            if !seen.insert((block, ip)) {
                continue;
            }
            if seen.len() > 262144 {
                result
                    .incomplete
                    .push("scene traversal bound exceeded".into());
                break;
            }
            let b = &data.script.blocks[block];
            let ins = match ops::decode(&b.code, ip) {
                Ok(ins) => ins,
                Err(error) => {
                    result
                        .incomplete
                        .push(format!("{:08x}:{ip}: {error:?}", b.actor));
                    continue;
                }
            };
            let bytes = &b.code[ip..ip + ins.len];
            let word = |at| u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap());
            let actor = |at| {
                endpoint(
                    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()),
                    b.actor,
                )
            };
            let mut required = None;
            match (ins.op, ins.sub) {
                (0x34 | 0x35, _) => {
                    let operand = word(1);
                    match (operand & 0x8000 != 0)
                        .then(|| b.constant(operand))
                        .flatten()
                        .and_then(|a| u32::try_from(a).ok())
                    {
                        Some(area) => {
                            result.areas.insert(area);
                        }
                        None => {
                            dynamic_area.push(format!("{:08x}:{ip}: dynamic area operand", b.actor))
                        }
                    }
                }
                (0x2c | 0x2d | 0x50 | 0x51 | 0x53 | 0x54, _) => {
                    required = Some((
                        actor(1),
                        actor(5),
                        bytes[9..13].try_into().unwrap(),
                        None,
                        false,
                    ))
                }
                (0x5b | 0x66, _) | (0x5f, Some(3..=6)) => {
                    let at = if ins.op == 0x5f { 2 } else { 1 };
                    let operand = word(at);
                    let race =
                        ins.op == 0x66 || ins.op == 0x5f && ins.sub.is_some_and(|s| s % 2 == 0);
                    let id = (operand & 0x8000 != 0)
                        .then(|| b.constant(operand))
                        .flatten()
                        .and_then(|id| u32::try_from(id).ok());
                    let file = id.and_then(|id| {
                        if race {
                            formats::event::race_motion_file(id)
                        } else {
                            Some(formats::event::event_motion_file(id))
                        }
                    });
                    if file.is_none() {
                        result.incomplete.push(format!(
                            "{:08x}:{ip}: dynamic/unsupported motion-bank operand",
                            b.actor
                        ));
                    }
                    required = Some((
                        actor(at + 2),
                        actor(at + 6),
                        bytes[at + 10..at + 14].try_into().unwrap(),
                        file,
                        race,
                    ));
                }
                (0x27..=0x29, _) => {
                    let id = actor(2);
                    if let Some((next, tb)) = data
                        .script
                        .blocks
                        .iter()
                        .enumerate()
                        .find(|(_, tb)| tb.actor == id)
                    {
                        if let Some(entry) = tb.entries.get(usize::from(bytes[6])) {
                            todo.push((next, usize::from(entry.offset)));
                        } else {
                            result
                                .incomplete
                                .push(format!("{id:08x}: absent requested entry{}", bytes[6]));
                        }
                    } else {
                        result
                            .incomplete
                            .push(format!("{id:08x}: requested block absent"));
                    }
                }
                _ => (),
            }
            if let Some((source, target, name, file, race)) = required {
                result.requirements.push(Requirement {
                    scene,
                    block: b.actor,
                    offset: ip as u32,
                    opcode: ins.op,
                    source,
                    target,
                    name,
                    file,
                    race,
                });
            }
            match ins.flow {
                ops::Flow::Next => todo.push((block, ip + ins.len)),
                ops::Flow::Jump(to) => todo.push((block, usize::from(to))),
                ops::Flow::Branch(to) | ops::Flow::Call(to) => {
                    todo.push((block, ip + ins.len));
                    todo.push((block, usize::from(to)));
                }
                ops::Flow::SwitchCall { .. } => {
                    // A data-dependent jump table has no statically proven
                    // extent here. Do not silently certify only fallthrough.
                    result.incomplete.push(format!(
                        "{:08x}:{ip}: dynamic switch-call needs supplied branch proof",
                        b.actor
                    ));
                    todo.push((block, ip + ins.len));
                }
                _ => (),
            }
        }
        // Only an area task depends on the current area.
        if result.requirements.iter().any(|r| !r.actor_owned()) {
            result.incomplete.extend(dynamic_area);
        }
        result.areas.insert(formats::event::zone_area(data.zone));
        result.requirements.sort_by_key(|r| (r.block, r.offset));
        result.incomplete.sort();
        result.incomplete.dedup();
        result
    }
    pub fn report(&self, events: &crate::events::Events) -> Result<String, String> {
        let rows = crate::monster_models::table()?;
        let mut out = String::new();
        for r in &self.requirements {
            let name = events
                .zone(r.scene.zone)
                .and_then(|z| z.names.get(&r.source))
                .map_or("", String::as_str);
            out.push_str(&format!("scene={}/{} block={:08x} at={} op={:02x} source={:08x} target={:08x} name={:?} file={:?} mapping={:?}\n",r.scene.zone,r.scene.event,r.block,r.offset,r.opcode,r.source,r.target,r.name,r.file,mapping(r.source,name,&rows)));
        }
        for issue in &self.incomplete {
            out.push_str(&format!("INCOMPLETE {issue}\n"));
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub pc_actors: Vec<u32>,
    pub creature_actors: Vec<u32>,
    pub player_required: bool,
    pub census: Census,
    pub unavailable: Vec<String>,
    /// Areas of scenes that reach a participating area task.
    pub areas: BTreeSet<u32>,
}
impl Plan {
    pub fn build(events: &crate::events::Events, scenes: &[Scene]) -> Result<Self, String> {
        let rows = crate::monster_models::table()?;
        let mut plan = Self::default();
        let mut pc = BTreeSet::new();
        let mut creatures = BTreeSet::new();
        for scene in scenes {
            let Some(zone) = events.zone(scene.zone) else {
                plan.unavailable
                    .push(format!("{}/{}: zone absent", scene.zone, scene.event));
                continue;
            };
            let census = Census::scene(&zone.data, scene.event);
            plan.census.incomplete.extend(census.incomplete);
            let participants = zone.data.participants(scene.event);
            for request in &census.requirements {
                // Matches the real event interpreter: a reference which is
                // absent from its participating actors dispatches no work.
                if [request.source, request.target]
                    .into_iter()
                    .any(|id| id != PLAYER_ACTOR && !participants.contains(&id))
                {
                    continue;
                }
                if !request.actor_owned() {
                    plan.areas.extend(census.areas.iter().copied());
                    continue;
                }
                if let Some(file) = request.file {
                    if !events.motions.contains_key(&file) {
                        plan.unavailable.push(format!(
                            "{}/{} bank{file}: reached event resource absent from cache",
                            scene.zone, scene.event
                        ));
                    }
                }
                let name = zone.names.get(&request.source).map_or("", String::as_str);
                match mapping(request.source, name, &rows) {
                    Mapping::Pc => {
                        pc.insert(request.source);
                    }
                    Mapping::Creature { .. } => {
                        creatures.insert(request.source);
                    }
                    Mapping::PlayerSelectionRequired => plan.player_required = true,
                    Mapping::Unmapped => plan.unavailable.push(format!(
                        "{}/{} {:08x} {name:?}: no complete actual provider mapping",
                        scene.zone, scene.event, request.source
                    )),
                }
            }
            plan.census.requirements.extend(census.requirements);
        }
        plan.pc_actors = pc.into_iter().collect();
        plan.creature_actors = creatures.into_iter().collect();
        plan.unavailable.sort();
        plan.unavailable.dedup();
        Ok(plan)
    }
    /// Explicit complete scene plan only. A partial census never masquerades
    /// as a global cache; callers retain its report and resolve gaps first.
    pub fn bake(
        &self,
        root: &std::path::Path,
        events: &crate::events::Events,
        players: &[super::ActorKey],
    ) -> Result<super::ProviderCache, String> {
        if !self.unavailable.is_empty() || !self.census.incomplete.is_empty() {
            return Err(format!(
                "Catalog plan is incomplete: {} mappings, {} traversal obligations",
                self.unavailable.len(),
                self.census.incomplete.len()
            ));
        }
        if self.player_required && players.is_empty() {
            return Err("Catalog reaches own-player named work; actual selected player provider plans required".into());
        }
        let mut cache = super::ProviderCache::bake(root, events, &self.pc_actors)?;
        cache.add_creatures(root, events, &self.creature_actors)?;
        cache.add_areas(root, &self.areas.iter().copied().collect::<Vec<_>>())?;
        for player in players {
            cache.add_player(root, player)?;
        }
        Ok(cache)
    }
}
