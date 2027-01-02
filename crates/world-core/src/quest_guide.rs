//! Where to go next: the one open mission or quest the tracker follows,
//! with the areas and people its next step names.
//!
//! ENGINE-AUTHORED: the original client has no quest tracker. Nothing here
//! invents a step: every hint is read from the same tables and journal text
//! the rules use (`nation_events`, `quest_log`, `trust`, the expansion
//! lines). Where a line keeps its next step only as journal text, the areas
//! are the ones that text names.
use crate::authority::State;
use crate::interaction::Npc;
use crate::quest_log::{self, Status};
use crate::warp_network::zone_label;
use std::sync::OnceLock;

/// What can be followed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    /// The character's own nation missions.
    Nation,
    /// The first alter ego (Trust) quest of a nation.
    Trust,
    /// A quest of the quest log (log, id).
    Quest(u8, u16),
    /// A city delivery (`quests`).
    City(u32),
    Acp,
    Amk,
    Asa,
    Rov,
    /// The next of the first Records of Eminence objectives.
    Eminence,
}
impl Topic {
    /// The name the settings file keeps.
    pub fn code(self) -> String {
        match self {
            Self::Nation => "nation".into(),
            Self::Trust => "trust".into(),
            Self::Quest(log, id) => format!("quest.{log}.{id}"),
            Self::City(id) => format!("city.{id}"),
            Self::Acp => "acp".into(),
            Self::Amk => "amk".into(),
            Self::Asa => "asa".into(),
            Self::Rov => "rov".into(),
            Self::Eminence => "eminence".into(),
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        Some(match code {
            "nation" => Self::Nation,
            "trust" => Self::Trust,
            "acp" => Self::Acp,
            "amk" => Self::Amk,
            "asa" => Self::Asa,
            "rov" => Self::Rov,
            "eminence" => Self::Eminence,
            _ => {
                if let Some(id) = code.strip_prefix("city.") {
                    Self::City(id.parse().ok()?)
                } else {
                    let (log, id) = code.strip_prefix("quest.")?.split_once('.')?;
                    Self::Quest(log.parse().ok()?, id.parse().ok()?)
                }
            }
        })
    }
}

/// The next step of a topic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    pub topic: Topic,
    pub title: String,
    pub text: String,
    /// Whether it is under way (not just on offer).
    pub active: bool,
    /// The areas the step names, the one to head for first.
    pub zones: Vec<u16>,
    /// Who or what the step is done at or against.
    pub who: Who,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Who {
    /// This entity.
    Id(u32),
    /// The nearest of this name.
    Named(String),
    /// Any whose name holds this (an empty name: nobody in particular).
    Holding(String),
    /// Whoever of the area the step's text names.
    InText,
}

/// Every area name, longest first, so a longer name wins over one it holds.
fn area_names() -> &'static [(u16, String)] {
    static NAMES: OnceLock<Vec<(u16, String)>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut out: Vec<(u16, String)> = (1..=300)
            .filter_map(|z| {
                crate::warp_network::area_name(z)
                    .or_else(|| crate::campaign::town_name(z))
                    .map(|n| (z, n.to_owned()))
            })
            .collect();
        out.sort_by_key(|(z, n)| (std::cmp::Reverse(n.len()), *z));
        out
    })
}

/// Whether `text` holds `name` as whole words at byte `at`.
fn whole(text: &str, at: usize, name: &str) -> bool {
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    edge(text[..at].chars().next_back()) && edge(text[at + name.len()..].chars().next())
}
fn find_whole(text: &str, name: &str) -> Option<usize> {
    text.match_indices(name)
        .map(|(at, _)| at)
        .find(|at| whole(text, *at, name))
}

/// The sentence of `text` that says what is still to be done "before
/// reporting" (`nation_mission`'s hand-in rules), if it has one.
fn missing(text: &str) -> Option<&str> {
    text.split(". ").find(|s| s.contains("before reporting"))
}

/// The areas `text` names, in the order it names them.
pub fn zones_in(text: &str) -> Vec<u16> {
    let mut found: Vec<(usize, usize, u16)> = Vec::new();
    for (zone, name) in area_names() {
        for (at, _) in text.match_indices(name.as_str()) {
            let end = at + name.len();
            if whole(text, at, name) && !found.iter().any(|(a, e, _)| at < *e && *a < end) {
                found.push((at, end, *zone));
            }
        }
    }
    found.sort_unstable();
    let mut out = Vec::new();
    for (_, _, zone) in found {
        if !out.contains(&zone) {
            out.push(zone);
        }
    }
    out
}

/// The mission's own of the tomb's two Tombstones: the one in the open for Bat
/// Hunt, the one behind the Heavy Stone Door for the king's book.
fn tombstone(text: &str) -> Option<Who> {
    use crate::nation_mission::{royal, TOMBSTONE};
    if text.contains("the inner Tombstone") {
        return Some(Who::Id(royal::TOMB));
    }
    missing(text)
        .is_some_and(|t| t.contains("Tombstone"))
        .then_some(Who::Id(TOMBSTONE))
}

/// People and places the San d'Oria mission text names without their area
/// (the areas are where `nation_mission`'s own steps check them).
const LANDMARKS: [(&str, u16); 24] = [
    ("Endracion", 230),
    ("mission guard", 230),
    ("Halver", 233),
    ("Great Hall", 233),
    ("Prince Trion", 233),
    ("Prince Royal's Rm", 233),
    ("Chalvatot", 233),
    ("royal garden", 233),
    ("Papal Chambers", 231),
    ("Heavy Stone Door", 190),
    ("inner Tombstone", 190),
    ("Corrupted Yorgos", 190),
    ("Dreamrose", 125),
    ("Sabotender Enamorado", 125),
    ("Marauder Dvogzog", 100),
    ("Fountain of Kings", 208),
    ("Hut Door", 140),
    ("Zantaviat", 149),
    ("La Theine", 102),
    ("canyon knights", 102),
    ("Throne Room door", 165),
    ("Audience Chamber", 243),
    ("Savae E Paleade", 237),
    ("Mourices", 241),
];

/// The areas a step's text sends the character to, the first one first:
/// not those it only passes ("through", "from", a list of the way) nor an
/// aside in brackets; by a landmark where the text names no area.
pub fn destinations(text: &str) -> Vec<u16> {
    let mut plain = String::with_capacity(text.len());
    let mut depth = 0usize;
    for c in text.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => plain.push(c),
            _ => {}
        }
    }
    // What is done already is no way to go: "Your report on King Ranperre's
    // Tomb has been recorded. Speak with Endracion for ...".
    let plain: String = plain
        .split_inclusive(". ")
        .filter(|s| !s.trim_end().ends_with("recorded."))
        .collect();
    let first = plain.split_inclusive(". ").next().unwrap_or_default();
    let lead = first.trim_start().to_lowercase();
    if ["walk ", "travel ", "go through "]
        .iter()
        .any(|w| lead.starts_with(w))
    {
        if let Some(end) = zones_in(first).last() {
            return vec![*end];
        }
    }
    let mut out = zones_in(&plain);
    out.retain(|z| {
        let name = zone_label(*z);
        plain.match_indices(&name).any(|(at, _)| {
            let before = plain[..at].trim_end_matches("the ");
            !before.ends_with("through ") && !before.ends_with("from ")
        })
    });
    // "Speak with Endracion for Bat Hunt, an investigation of King Ranperre's
    // Tomb": the person first, the place the mission is about after.
    let area = zones_in(&plain)
        .iter()
        .filter_map(|z| find_whole(&plain, &zone_label(*z)))
        .min()
        .unwrap_or(usize::MAX);
    let person = LANDMARKS.iter().find(|(name, _)| {
        plain.match_indices(name).any(|(at, _)| {
            let before = plain[..at].to_lowercase();
            at < area
                && ["speak with ", "return to ", "report to "]
                    .iter()
                    .any(|w| before.ends_with(w))
        })
    });
    if let Some((_, zone)) = person {
        out.retain(|z| z != zone);
        out.insert(0, *zone);
    }
    if out.is_empty() {
        out.extend(
            LANDMARKS
                .iter()
                .filter_map(|(name, zone)| Some((plain.find(name)?, *zone)))
                .min()
                .map(|(_, zone)| zone),
        );
    }
    out
}

/// The area the character is in.
pub fn here(state: &State) -> Option<u16> {
    state.area.as_ref().map(|a| a.binding().area_ordinal)
}

/// How many of `item` the character holds for a quest, wherever the engine
/// keeps that kind of item.
pub fn held(state: &State, item: u16) -> u16 {
    // A fish is kept in the creel, not in the bag.
    if crate::fishing::creel_item(item) {
        return state.fishing.creel.count(item);
    }
    let satchel = state.crafts.satchel_for(item).count(item);
    crate::crafting::bag_item(item).map_or(satchel, |i| {
        state.inventory.count(i).saturating_add(satchel)
    })
}

fn from_text(topic: Topic, title: String, text: String, active: bool) -> Hint {
    Hint {
        topic,
        zones: destinations(&text),
        who: Who::InText,
        title,
        text,
        active,
    }
}

/// Where a Bastok or Windurst mission's step is done, and with whom.
fn nation_target(
    state: &State,
    line: &crate::nation_events::Line,
    step: &crate::nation_events::Step,
) -> (Vec<u16>, Who) {
    use crate::nation_events::Trigger;
    match step.trigger {
        Trigger::Talk(talks) => {
            let mut zones = Vec::new();
            for t in talks {
                if !zones.contains(&t.npc.zone) {
                    zones.push(t.npc.zone);
                }
            }
            let at = here(state);
            let npc = talks
                .iter()
                .find(|t| Some(t.npc.zone) == at)
                .or(talks.first());
            (zones, npc.map_or(Who::InText, |t| Who::Id(t.npc.id)))
        }
        Trigger::Arrive(zone) | Trigger::Geyser(zone) => (vec![zone], Who::Holding(String::new())),
        Trigger::Examine(marks) => (vec![marks[0].zone], Who::Named(marks[0].name.into())),
        Trigger::Scene(talks) => (
            talks.iter().map(|t| t.npc.zone).collect(),
            Who::Holding(String::new()),
        ),
        Trigger::Defeat { zone, name } => {
            // Opponents a mark calls: the mark.
            let p = state.other_nations.progress(line.nation);
            let called = crate::nation_events::encounter(
                line.nation,
                line.rank,
                p.active(),
                p.stage(),
                zone,
            );
            (
                vec![zone],
                called.map_or(Who::Holding(name.into()), |e| Who::Id(e.entrance.id)),
            )
        }
        Trigger::Collect { zones, name, items } => (
            zones.to_vec(),
            // What a ??? calls for a trade: the ???, until it is about.
            if let Some(lure) = (crate::nation_events::LURES.iter())
                .find(|l| items == [l.prize] && !state.field_pops.up(l.monster))
            {
                Who::Id(lure.mark.id)
            } else if crate::nation_events::TELEPOINTS[0].name == name {
                Who::Named(name.into())
            } else {
                Who::Holding(name.into())
            },
        ),
        Trigger::Battlefield { entrance, .. } | Trigger::Fight { entrance, .. } => {
            (vec![entrance.zone], Who::Id(entrance.id))
        }
    }
}

fn nation(state: &State) -> Option<Hint> {
    let campaign = state.career.campaign()?;
    let Some(nation) = campaign.own_rank_chain() else {
        return san_doria(state);
    };
    let title = format!("{} missions", nation.label());
    let progress = state.other_nations.progress(nation);
    if let Some(line) = crate::nation_events::line(nation, progress.rank() + 1)
        .filter(|_| state.other_nations.nation() == Some(nation))
    {
        use crate::nation_events as ne;
        let (active, stage) = (progress.active(), progress.stage());
        let step = line.step(ne::next_step(line, active, stage)?)?;
        let at = here(state);
        // What may come next: the other order's first step where the line
        // forks, whatever is left of a set. The one of this area is shown.
        let mut zones = Vec::new();
        let mut shown = None;
        for step in ne::choices(line, active, stage).filter_map(|i| line.step(i)) {
            let (there, who) = nation_target(state, line, step);
            if shown.is_none() || at.is_some_and(|z| there.contains(&z)) {
                shown = Some(who);
            }
            for z in there {
                if !zones.contains(&z) {
                    zones.push(z);
                }
            }
        }
        let who = shown.unwrap_or(Who::InText);
        return Some(Hint {
            topic: Topic::Nation,
            title: format!("Mission {} {}", step.mission, step.title),
            text: ne::journal(line, active, stage)?,
            active,
            zones,
            who,
        });
    }
    let zone = |scene: u64| {
        crate::landscapes::VERIFIED
            .iter()
            .find(|l| l.scene == scene)
            .map(|l| l.area)
    };
    let (row, target, text) = if progress.active() {
        let row = crate::other_nations::mission(nation, progress.rank() + 1)?;
        if progress.stage() == 0 {
            (row, row.target, row.objective.to_owned())
        } else {
            (row, row.scene, "Report to the consul.".to_owned())
        }
    } else {
        let row = state.other_nations.available(nation)?;
        (row, row.scene, "Speak with the consul.".to_owned())
    };
    Some(Hint {
        topic: Topic::Nation,
        title: format!("{title}: rank {}", row.rank),
        text,
        active: progress.active(),
        zones: zone(target).into_iter().collect(),
        who: Who::InText,
    })
}

/// The entities San d'Oria's step is done at, where its text does not say so.
pub fn san_doria_spots(state: &State) -> Vec<u32> {
    crate::nation_mission::spots::spots(
        state.nation_mission,
        state.royal_mission,
        state.rank_seven,
        state.finale,
        state.inventory,
    )
}

fn san_doria(state: &State) -> Option<Hint> {
    let mut hint = san_doria_text(state)?;
    if let Some(who) = tombstone(&hint.text) {
        hint.who = who;
    }
    let spots = san_doria_spots(state);
    if let Some(&next) = (spots.iter())
        .find(|id| Some(crate::nation_mission::spots::area(**id)) == here(state))
        .or(spots.first())
    {
        hint.who = Who::Id(next);
        hint.zones.clear();
        for zone in spots.into_iter().map(crate::nation_mission::spots::area) {
            if !hint.zones.contains(&zone) {
                hint.zones.push(zone);
            }
        }
    }
    Some(hint)
}

fn san_doria_text(state: &State) -> Option<Hint> {
    let hint = |title: String, text: &str, active| {
        Some(from_text(Topic::Nation, title, text.to_owned(), active))
    };
    if let Some(m) = state.finale.active() {
        return hint(m.label().into(), state.finale.objective(), true);
    }
    if state.finale.ceremony_after().is_some() {
        return hint("San d'Oria missions".into(), state.finale.objective(), true);
    }
    if let Some(m) = state.rank_seven.active() {
        return hint(m.label().into(), state.rank_seven.objective(), true);
    }
    if let Some(m) = state.royal_mission.active() {
        return hint(m.label().into(), state.royal_mission.objective(), true);
    }
    let active = state.nation_mission.active();
    // The line that goes on from what is done.
    let between = if state
        .rank_seven
        .completed(crate::nation_mission::rank_seven::Mission::TheSecretWeapon)
    {
        Some(state.finale.objective())
    } else if state
        .royal_mission
        .completed(crate::nation_mission::royal::Mission::RanperresFinalRest)
    {
        Some(state.rank_seven.objective())
    } else if state
        .nation_mission
        .completed(crate::nation_mission::Id::ShadowLord)
    {
        Some(state.royal_mission.objective())
    } else {
        None
    };
    if let (None, Some(text)) = (active, between) {
        return hint("San d'Oria missions".into(), text, false);
    }
    let page = state
        .nation_mission
        .pages(state.inventory)
        .into_iter()
        .next()?
        // The pages are the mission guard's own words.
        .replace("Speak with me", "Speak with Endracion")
        .replace("bring me", "bring Endracion")
        .replace(
            "Press G to trade",
            "Speak to Endracion and press G to trade",
        )
        .replace("Speak again for", "Speak with Endracion for");
    Some(match active {
        Some(id) => {
            let title = id.label().to_owned();
            // "The Crystal Spring: bring...": the title has its own line.
            let text = page
                .split_once(": ")
                .filter(|(head, _)| title.contains(head))
                .map_or(page.clone(), |(_, rest)| capital(rest));
            from_text(Topic::Nation, title, text, true)
        }
        None => from_text(Topic::Nation, "San d'Oria missions".into(), page, false),
    })
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// The first alter ego quest: how party members are called at all.
fn trust(state: &State) -> Option<Hint> {
    let record = &state.trust;
    // Alter egos answer only a nation's adventurer.
    state.career.campaign()?;
    if record.permit() {
        return None;
    }
    let quests = &crate::trust::QUESTS;
    let begun = quests
        .iter()
        .position(|q| record.status(q.nation) == crate::trust::Status::Accepted);
    let i = begun.unwrap_or_else(|| {
        quests
            .iter()
            .position(|q| Some(q.nation) == state.career.campaign())
            .unwrap_or(0)
    });
    let q = &quests[i];
    let level = crate::melee_skills::career_level(state.career);
    let teacher = format!("{} in {}", q.teacher, zone_label(q.teacher_zone));
    let giver = format!("{} in {}", q.giver, zone_label(q.giver_zone));
    let name = crate::trust::get(q.first).map_or("the alter ego", |t| t.name);
    let (text, zones, who) = match (begun, record.first[i]) {
        (None, _) if level < 5 => (
            format!("Reach level 5, then speak to {giver} to call party members."),
            Vec::new(),
            Who::Holding(String::new()),
        ),
        (None, _) => (
            format!("Speak to {giver} and accept, to call party members."),
            vec![q.giver_zone],
            Who::Named(q.giver.into()),
        ),
        (Some(_), 0) => (
            format!("Speak to {teacher} to learn your first alter ego."),
            vec![q.teacher_zone],
            Who::Named(q.teacher.into()),
        ),
        (Some(_), 1) => (
            format!(
                "Call {name} in {} or {}: main menu, Magic, Trust.",
                zone_label(q.fields[0]),
                zone_label(q.fields[1])
            ),
            q.fields.to_vec(),
            Who::Holding(String::new()),
        ),
        _ => (
            format!("Return to {teacher} for your Trust permit."),
            vec![q.teacher_zone],
            Who::Named(q.teacher.into()),
        ),
    };
    Some(Hint {
        topic: Topic::Trust,
        title: "Trust: your first alter ego".into(),
        text,
        active: begun.is_some(),
        zones,
        who,
    })
}

fn quests(state: &State) -> Vec<Hint> {
    let ledger = &state.quest_log;
    // The letter's hint stands in for the quest it completes.
    let taken = letter(state).map(|h| h.topic);
    quest_log::pages(ledger, |item| held(state, item))
        .into_iter()
        .filter_map(|page| {
            let (log, id) = page.key?;
            if ledger.status(log, id) != Status::Accepted || taken == Some(Topic::Quest(log, id)) {
                return None;
            }
            let text = page
                .body
                .strip_prefix("Active\n\n")
                .unwrap_or(&page.body)
                .trim_start_matches("Next: ");
            let text = capital(text);
            let mut hint = from_text(Topic::Quest(log, id), page.title, text, true);
            if let Some(q) = quest_log::quest(log, id) {
                hint.zones = vec![q.end.0];
                hint.who = Who::Named(q.end.1.clone());
            } else if let Some(c) = quest_log::chain(log, id) {
                let step = c.steps.get(ledger.steps_done(c))?;
                let anywhere = step.kills > 0 || !step.rainbow.is_empty();
                let seen = ledger.count(c);
                let round: Vec<&quest_log::Visit> = step
                    .visits
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| seen >> i & 1 == 0)
                    .map(|(_, v)| v)
                    .collect();
                hint.zones = if !round.is_empty() {
                    round.iter().map(|v| v.zone).collect()
                } else if anywhere {
                    Vec::new()
                } else {
                    vec![step.zone]
                };
                hint.who = if let Some(v) = round
                    .iter()
                    .find(|v| Some(v.zone) == here(state))
                    .or(round.first())
                {
                    quest_log::points()
                        .iter()
                        .find(|p| p.zone == v.zone && p.name == v.name)
                        .map_or(Who::Named(v.name.clone()), |p| Who::Id(p.id))
                } else if step.arrive || anywhere {
                    Who::Holding(String::new())
                } else if step.fell {
                    Who::Holding(step.target.clone())
                } else if let Some(call) = &step.call {
                    // The object that calls them, or the first that stands.
                    let count = ledger.count(c);
                    let foe = (0..call.foes.len())
                        .find(|n| call.called(count) && !call.fell(count, *n))
                        .map(|n| call.foes[n]);
                    foe.map_or_else(
                        || {
                            quest_log::points()
                                .iter()
                                .find(|p| p.zone == step.zone && p.name == call.target)
                                .map_or(Who::Named(call.target.clone()), |p| Who::Id(p.id))
                        },
                        Who::Id,
                    )
                } else if let Some(id) = step.monster {
                    Who::Id(id)
                } else {
                    quest_log::points()
                        .iter()
                        .find(|p| p.zone == step.zone && p.name == step.target)
                        .map_or(Who::Named(step.target.clone()), |p| Who::Id(p.id))
                };
            }
            Some(hint)
        })
        .collect()
}

/// Gilgamesh's Introductory Letter while support jobs are locked: who
/// takes it.
fn letter(state: &State) -> Option<Hint> {
    use crate::support_job as sj;
    if state.career.support().unlocked()
        || !state
            .quest_log
            .has_key(crate::rov::GILGAMESHS_INTRODUCTORY_LETTER)
    {
        return None;
    }
    let begun = |(log, id): (u8, u16)| state.quest_log.status(log, id) == Status::Accepted;
    let (key, who) = if begun(sj::THE_OLD_LADY) && !begun(sj::ELDER_MEMORIES) {
        (sj::THE_OLD_LADY, "Vera in Mhaura")
    } else if begun(sj::ELDER_MEMORIES) {
        (sj::ELDER_MEMORIES, "Isacio in Selbina")
    } else {
        (sj::ELDER_MEMORIES, "Isacio in Selbina or Vera in Mhaura")
    };
    let ready = crate::melee_skills::career_level(state.career) >= sj::LEVEL;
    let text = if ready {
        format!("Speak with {who} until the letter unlocks support jobs.")
    } else {
        format!(
            "At main level {}, speak with {who} to unlock support jobs.",
            sj::LEVEL
        )
    };
    Some(from_text(
        Topic::Quest(key.0, key.1),
        "Gilgamesh's Introductory Letter".into(),
        text,
        // Something to do now only from the level on.
        ready,
    ))
}

fn cities(state: &State) -> Vec<Hint> {
    state
        .quests
        .recorded()
        .filter(|r| state.quests.accepted(r.id))
        .filter_map(|r| {
            let def = state.quests.definition(r.id).ok()?;
            let have = state.inventory.count(def.item);
            Some(Hint {
                topic: Topic::City(r.id),
                title: def.title.clone(),
                text: if have >= def.quantity {
                    format!(
                        "Return to the giver in {}: E talks, G trades.",
                        zone_label(def.area)
                    )
                } else {
                    format!("Gather {} {have} / {}.", def.item.label(), def.quantity)
                },
                active: true,
                zones: if have >= def.quantity {
                    vec![def.area]
                } else {
                    Vec::new()
                },
                who: Who::Id(def.giver),
            })
        })
        .collect()
}

/// The next task of an expansion line's journal page: its last line, after
/// the missions done (or, where the page names the mission first, the
/// paragraph after that). None where the line stops in this world.
fn expansion(topic: Topic, page: Option<(String, String)>) -> Option<Hint> {
    let (title, body) = page?;
    let task = if body.starts_with("Current mission: ") {
        body.split("\n\n").nth(1)?
    } else {
        body.lines().rfind(|l| !l.trim().is_empty())?
    }
    .trim();
    let stops = ["Completed", "the line stops here."]
        .iter()
        .any(|s| task.ends_with(s))
        || task.starts_with("Not yet served");
    (!stops).then(|| from_text(topic, title, task.into(), true))
}

/// Everything that can be followed now, the likeliest first: a Trust quest
/// begun, the nation's mission, the begun quests, then what is on offer,
/// and the expansion lines (some begin by themselves, far from the
/// character's level) last.
pub fn open(state: &State) -> Vec<Hint> {
    let mut out: Vec<Hint> = trust(state).into_iter().collect();
    out.extend(nation(state));
    out.extend(letter(state));
    out.extend(quests(state));
    out.extend(cities(state));
    let acp = (!state.acp.is_default()).then(|| state.acp.page());
    out.extend(expansion(Topic::Acp, acp));
    out.extend(expansion(
        Topic::Amk,
        crate::amk::journal(state.amk, &state.quest_log),
    ));
    out.extend(expansion(
        Topic::Asa,
        crate::asa::journal(state.asa, &state.quest_log),
    ));
    out.extend(expansion(Topic::Rov, crate::rov::journal(state.rov)));
    out.extend(eminence(state));
    out.sort_by_key(|h| match h.topic {
        Topic::Acp | Topic::Amk | Topic::Asa | Topic::Rov => 3,
        Topic::Eminence => 2,
        // The first alter ego, before its level: nothing to do yet.
        Topic::Trust if !h.active && h.zones.is_empty() => 4,
        Topic::Trust if !h.active => 1,
        _ if h.active => 0,
        _ => 2,
    });
    out
}

/// The next of the basic objectives (`objectives::BASICS`).
fn eminence(state: &State) -> Option<Hint> {
    use crate::objectives::{self, Counts};
    state.career.campaign()?;
    let ledger = &state.roe.ledger;
    let (o, _) = ledger
        .active()
        .find(|(o, n)| o.list == objectives::BASICS && *n < o.goal)?;
    let (text, zones, who) = match &o.counts {
        Counts::First => {
            let sellers = crate::roe::SELLERS;
            let near = sellers
                .iter()
                .find(|s| here(state) == Some(s.0))
                .or_else(|| {
                    let home = match state.career.campaign()? {
                        crate::campaign::Campaign::Bastok => 1,
                        crate::campaign::Campaign::Windurst => 2,
                        _ => 0,
                    };
                    sellers.get(home)
                })?;
            (
                format!("Speak with {} in {}.", near.1, zone_label(near.0)),
                sellers.iter().map(|s| s.0).collect(),
                Who::Named(near.1.into()),
            )
        }
        other => (
            objectives::advice(other).to_owned(),
            Vec::new(),
            Who::InText,
        ),
    };
    Some(Hint {
        topic: Topic::Eminence,
        title: format!("Objective: {}", o.name),
        text: format!("{text} Reward: {}.", o.reward(true)),
        active: false,
        zones,
        who,
    })
}

/// Who or what of this area the step is done at, when the step is here.
pub fn nearest<'a>(state: &'a State, hint: &Hint) -> Option<&'a Npc> {
    if !hint.zones.contains(&here(state)?) {
        return None;
    }
    // How well an entity answers the step (least first): the one a text
    // names first is the one to see.
    let rank = |n: &Npc| match &hint.who {
        Who::Id(id) => (n.id == *id).then_some(0),
        Who::Named(name) => n
            .name
            .eq_ignore_ascii_case(&name.replace('_', " "))
            .then_some(0),
        Who::Holding(name) => (!name.is_empty() && n.name.contains(name.as_str())).then_some(0),
        // What is still missing comes before how the mission was told.
        Who::InText if n.name.len() >= 4 => missing(&hint.text)
            .and_then(|t| find_whole(t, &n.name))
            .or_else(|| find_whole(&hint.text, &n.name).map(|at| at + 1000)),
        Who::InText => None,
    };
    state
        .npcs
        .iter()
        .filter(|n| n.position.is_finite() && state.npc_visible(n.id))
        .filter_map(|n| Some((rank(n)?, n)))
        .min_by(|(a, m), (b, n)| {
            let d = |n: &Npc| n.position.distance_squared(state.player.position);
            a.cmp(b).then(d(m).total_cmp(&d(n)))
        })
        .map(|(_, n)| n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topics_keep_their_code() {
        for t in [
            Topic::Nation,
            Topic::Trust,
            Topic::Quest(3, 128),
            Topic::City(7),
            Topic::Acp,
            Topic::Amk,
            Topic::Asa,
            Topic::Rov,
        ] {
            assert_eq!(Topic::from_code(&t.code()), Some(t));
        }
        for bad in ["", "quest", "quest.1", "quest.x.2", "city.", "other"] {
            assert_eq!(Topic::from_code(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_text_that_sends_to_a_person_leads_to_the_person_first() {
        assert_eq!(
            destinations(
                "Your service has been recorded. Speak with Endracion for Bat \
                 Hunt, an investigation of King Ranperre's Tomb."
            ),
            [230, 190]
        );
        // Nor does what the report before was about.
        assert_eq!(
            destinations(
                "Your report on King Ranperre's Tomb has been recorded. Speak with \
                 Endracion for Save the Children, then see Arnau in the Northern \
                 San d'Oria Cathedral."
            ),
            [230, 231]
        );
        // Where the person comes after the place, the place is first.
        assert_eq!(
            destinations("Hunt in West Ronfaure, then return to Endracion."),
            [100]
        );
    }
    #[test]
    fn what_is_missing_before_the_report_is_found_first() {
        let text = "Go through East Ronfaure to King Ranperre's Tomb. Hunt Ding Bats from \
                    18:00 to 06:00 and investigate the Tombstone. Examine the Tombstone \
                    before reporting";
        let missing = missing(text).unwrap();
        assert!(find_whole(missing, "Tombstone").is_some());
        assert!(find_whole(missing, "Ding Bats").is_none());
        assert!(super::missing("Hunt Ding Bats and investigate the Tombstone.").is_none());
        // The tomb has two Tombstones; each mission means its own.
        use crate::nation_mission::{royal, TOMBSTONE};
        assert_eq!(tombstone(text), Some(Who::Id(TOMBSTONE)));
        assert_eq!(
            tombstone("Examine the inner Tombstone to obtain the Ancient San d'Orian book."),
            Some(Who::Id(royal::TOMB))
        );
        assert_eq!(tombstone("Bring Orcish Mail Scales."), None);
    }
    #[test]
    fn a_text_names_its_areas_in_order_and_whole() {
        let names = |t: &str| zones_in(t).into_iter().map(zone_label).collect::<Vec<_>>();
        assert_eq!(
            names("Leave Port Jeuno for Qufim Island, then Port Jeuno again."),
            ["Port Jeuno", "Qufim Island"]
        );
        // The longer name wins over the one inside it, and parts of words
        // are nobody's area.
        assert_eq!(
            names("Meet them in Beaucedine Glacier [S]."),
            ["Beaucedine Glacier [S]"]
        );
        assert!(names("The Selbinas sing.").is_empty());
    }

    #[test]
    fn a_step_leads_to_where_it_is_done() {
        let to = |t: &str| {
            destinations(t)
                .into_iter()
                .map(zone_label)
                .collect::<Vec<_>>()
        };
        for (text, want) in [
            (
                "Walk through La Theine and Jugner Forest to Davoi. Speak with Zantaviat.",
                vec!["Davoi"],
            ),
            (
                "Go through East Ronfaure to King Ranperre's Tomb. Hunt Ding Bats.",
                vec!["King Ranperre's Tomb"],
            ),
            (
                "Enter Balga's Dais through Giddeus and challenge the dragon.",
                vec!["Balga's Dais"],
            ),
            (
                "Enter the Hall of the Gods from Ro'Maeve.",
                vec!["Hall of the Gods"],
            ),
            (
                "Leave for East Sarutabaruta (from Windurst Woods) or West Sarutabaruta.",
                vec!["East Sarutabaruta", "West Sarutabaruta"],
            ),
            (
                "Return Drops of Amnio to Halver.",
                vec!["Chateau d'Oraguille"],
            ),
            ("Defeat them all.", vec![]),
        ] {
            assert_eq!(to(text), want, "{text}");
        }
        for (name, zone) in LANDMARKS {
            assert!(!zone_label(zone).starts_with("Area "), "{name}");
        }
    }

    /// Every step of a served quest chain says where it happens.
    #[test]
    fn every_chain_step_names_a_known_area() {
        for c in quest_log::chains() {
            for s in &c.steps {
                if s.kills == 0 && s.rainbow.is_empty() {
                    assert!(
                        !zone_label(s.zone).starts_with("Area "),
                        "{} step in {}",
                        c.name,
                        s.zone
                    );
                }
            }
        }
    }
}
