//! What the journal window lists: the missions by nation and expansion, the
//! quests by the region they are taken in.
//!
//! Only what the character has begun or completed is here (and, for the
//! nation's own line and the first alter ego, what comes next, so that a new
//! character has something to follow). Nothing here invents a step: the
//! texts are the ones the rules' own records write (`nation_mission`,
//! `nation_events`, `quest_log`, the expansion lines).
//!
//! The quest groups are the original client's own quest log groups, by the
//! quest log number (LandSandBoat's `xi.questLog`).
use super::*;
use crate::quest_guide::{self, Topic};
use crate::quest_log::{self, Status};
use crate::warp_network::zone_label;

/// How far an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Standing {
    UnderWay,
    /// Not begun: what comes next or is on offer.
    Next,
    Completed,
}
impl Standing {
    pub fn heading(self) -> &'static str {
        match self {
            Self::UnderWay => "Under way",
            Self::Next => "Next",
            Self::Completed => "Completed",
        }
    }
}

/// One mission or quest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub title: String,
    pub body: String,
    /// What the tracker follows of it.
    pub topic: Option<Topic>,
    pub standing: Standing,
}

/// A nation, an expansion or a region, with its entries: under way, next,
/// then completed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub name: String,
    pub entries: Vec<Entry>,
}
impl Group {
    fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            entries: Vec::new(),
        }
    }
    fn add(
        &mut self,
        title: impl Into<String>,
        body: impl Into<String>,
        topic: Option<Topic>,
        standing: Standing,
    ) {
        self.entries.push(Entry {
            title: title.into(),
            body: body.into(),
            topic,
            standing,
        });
    }
    /// How many entries are under way.
    pub fn under_way(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.standing == Standing::UnderWay)
            .count()
    }
    fn done(mut self) -> Option<Self> {
        // A stable sort: each section keeps the order of its story.
        self.entries.sort_by_key(|e| e.standing);
        (!self.entries.is_empty()).then_some(self)
    }
}

/// The quest log's groups by number, named by the places their quests are
/// taken in.
pub const REGIONS: [&str; quest_log::LOGS] = [
    "San d'Oria",
    "Bastok",
    "Windurst",
    "Jeuno",
    "Selbina, Mhaura, others",
    "Kazham, Norg, Rabao",
    "Aht Urhgan",
    "Crystal War",
    "Abyssea",
    "Adoulin",
    "Adoulin coalitions",
];
const JEUNO: usize = 3;
const OTHER: usize = 4;
const CRYSTAL_WAR: usize = 7;
const ABYSSEA: usize = 8;
const ADOULIN: usize = 9;

/// The missions: the three nations, then the expansions and add-ons in the
/// order they were released.
pub fn missions(s: &State) -> Vec<Group> {
    [
        san_doria(s),
        other_nation(s, crate::other_nations::Nation::Bastok),
        other_nation(s, crate::other_nations::Nation::Windurst),
        zilart(s),
        promathia(s),
        aht_urhgan(s),
        goddess(s),
        prophecy(s),
        told(
            "A Moogle Kupo d'Etat",
            Topic::Amk,
            &crate::amk::MISSIONS,
            s.amk.mission(),
            crate::amk::journal(s.amk, &s.quest_log),
        ),
        told(
            "A Shantotto Ascension",
            Topic::Asa,
            &crate::asa::MISSIONS,
            s.asa.mission(),
            crate::asa::journal(s.asa, &s.quest_log),
        ),
        adoulin(s),
        told(
            "Rhapsodies of Vana'diel",
            Topic::Rov,
            &crate::rov::MISSIONS,
            s.rov.mission(),
            crate::rov::journal(s.rov),
        ),
    ]
    .into_iter()
    .filter_map(Group::done)
    .collect()
}

fn times(n: u16) -> String {
    match n {
        0 | 1 => "Completed".into(),
        n => format!("Completed {n} times"),
    }
}

fn san_doria(s: &State) -> Group {
    use crate::nation_mission::{finale, rank_seven, royal, Id};
    let mut g = Group::new("San d'Oria");
    let m = s.nation_mission;
    let own = s
        .career
        .campaign()
        .and_then(crate::campaign::Campaign::own_rank_chain)
        .is_none();
    if own {
        let hint = quest_guide::open(s)
            .into_iter()
            .find(|h| h.topic == Topic::Nation);
        // Past the Shadow Lord the later missions' own step leads.
        let later =
            s.royal_mission.enabled() && m.active().is_none() && m.completed(Id::ShadowLord);
        let mut body = match &hint {
            Some(h) if later => h.text.clone(),
            _ => m
                .pages(s.inventory)
                .join("\n\n")
                .replace("Speak with me", "Speak with Endracion"),
        };
        if m.magicite_used() {
            for task in m.access_quest_objectives() {
                body.push_str("\n\n");
                body.push_str(task);
            }
        }
        if let Some(rank) = s.rank_line() {
            body.push_str("\n\n");
            body.push_str(&rank);
        }
        if s.finale.ceremony_done() {
            body.push_str("\n\nClaidie's coming-of-age ceremony: witnessed.");
        }
        let (title, standing) = match hint {
            Some(h) => (
                h.title,
                if h.active {
                    Standing::UnderWay
                } else {
                    Standing::Next
                },
            ),
            None => ("San d'Oria missions".into(), Standing::Next),
        };
        g.add(title, body, Some(Topic::Nation), standing);
    }
    for id in [
        Id::SmashTheOrcishScouts,
        Id::BatHunt,
        Id::SaveTheChildren,
        Id::RescueDrill,
        Id::DavoiReport,
        Id::JourneyAbroad,
        Id::InfiltrateDavoi,
        Id::CrystalSpring,
        Id::AppointmentToJeuno,
        Id::Magicite,
        Id::RuinsOfFeiYin,
        Id::ShadowLord,
    ] {
        if m.completed(id) {
            let n = match id {
                Id::DavoiReport => m.davoi_completions(),
                Id::CrystalSpring => m.crystal_completions(),
                Id::InfiltrateDavoi => m.infiltrate_completions(),
                _ => 1,
            };
            g.add(id.label(), times(n), None, Standing::Completed);
        }
    }
    for id in [
        royal::Mission::LeautesLastWishes,
        royal::Mission::RanperresFinalRest,
    ] {
        if s.royal_mission.completed(id) {
            g.add(id.label(), times(1), None, Standing::Completed);
        }
    }
    for id in [
        rank_seven::Mission::PrestigeOfThePapsque,
        rank_seven::Mission::TheSecretWeapon,
    ] {
        if s.rank_seven.completed(id) {
            g.add(id.label(), times(1), None, Standing::Completed);
        }
    }
    for id in finale::Mission::ALL {
        if s.finale.completed(id) {
            g.add(id.label(), times(1), None, Standing::Completed);
        }
    }
    g
}

/// Bastok or Windurst: the next step, then the missions done (the ones of
/// each rank passed, by the owned events' own mission numbers).
fn other_nation(s: &State, nation: crate::other_nations::Nation) -> Group {
    use crate::{nation_events as ne, other_nations as on};
    let mut g = Group::new(nation.label());
    let own = s
        .career
        .campaign()
        .and_then(crate::campaign::Campaign::own_rank_chain)
        == Some(nation);
    let progress = s.other_nations.progress(nation);
    if !own && !progress.active() && progress.rank() <= 1 {
        return g;
    }
    let scene_name = |scene: u64| {
        crate::shadowreign::zone_of_scene(scene)
            .and_then(crate::campaign::town_name)
            .unwrap_or("another zone")
    };
    let mut head = format!("Rank {} of {}", progress.rank(), on::MAX_RANK);
    if let Some(rank) = s.rank_line().filter(|_| own) {
        head.push('\n');
        head.push_str(&rank);
    }
    let line =
        ne::line(nation, progress.rank() + 1).filter(|_| s.other_nations.nation() == Some(nation));
    let next = line.and_then(|l| {
        let i = ne::next_step(l, progress.active(), progress.stage())?;
        Some((l, i, l.step(i)?))
    });
    let standing = if progress.active() {
        Standing::UnderWay
    } else {
        Standing::Next
    };
    let topic = own.then_some(Topic::Nation);
    if let Some((line, _, step)) = next {
        // A set of steps done in any order is named whole.
        let text = ne::journal(line, progress.active(), progress.stage())
            .unwrap_or_else(|| step.journal.to_owned());
        g.add(
            format!("Mission {} {}", step.mission, step.title),
            format!("{text}\n\n{head}"),
            topic,
            standing,
        );
    } else if let Some(row) = on::mission(nation, progress.rank() + 1).filter(|_| progress.active())
    {
        let task = if progress.stage() == 0 {
            format!("travel to {}", scene_name(row.target))
        } else {
            "met".into()
        };
        g.add(
            format!("{} missions: rank {}", nation.label(), row.rank),
            format!(
                "{}\nObjective: {task}. Report to the consul in {}.\n\n{head}",
                row.objective,
                scene_name(row.scene)
            ),
            topic,
            standing,
        );
    } else if let Some(row) = s.other_nations.available(nation) {
        g.add(
            format!("{} missions: rank {}", nation.label(), row.rank),
            format!(
                "Speak with the consul in {}.\n\n{head}",
                scene_name(row.scene)
            ),
            topic,
            standing,
        );
    } else if own {
        let mut body = head;
        if progress.titled() {
            body.push_str(&format!(
                "\n\nCitation recorded: the {} missions are complete.",
                nation.label()
            ));
        }
        g.add(
            format!("{} missions", nation.label()),
            body,
            topic,
            standing,
        );
    }
    let mut done: Vec<(&str, &str)> = Vec::new();
    for rank in 2..=progress.rank() {
        match ne::line(nation, rank) {
            Some(l) => done.extend(l.steps.iter().map(|s| (s.mission, s.title))),
            None => g.add(
                format!("{} missions: rank {rank}", nation.label()),
                times(1),
                None,
                Standing::Completed,
            ),
        }
    }
    // The missions of this rank's line that lie before the next step.
    if let Some((line, i, step)) = next {
        let before = line.steps.iter().take(i.min(line.steps.len()));
        done.extend(
            before
                .filter(|s| s.mission != step.mission)
                .map(|s| (s.mission, s.title)),
        );
    }
    done.dedup();
    for (number, title) in done {
        g.add(
            format!("Mission {number} {title}"),
            times(1),
            None,
            Standing::Completed,
        );
    }
    g
}

/// Who or what `actor` of `scene` is, as a step names it.
fn at(scene: u64, actor: u32) -> Option<String> {
    let area = zone_label(crate::shadowreign::zone_of_scene(scene)?);
    let name = crate::nation_events::npc_name(actor)
        .or_else(|| crate::lsb_npcs::row(actor).map(|r| r.name))
        .map(|n| n.replace('_', " "))
        .filter(|n| n.chars().next().is_some_and(char::is_alphabetic) && !n.starts_with("qm"));
    Some(match name {
        Some(name) => format!("{name} in {area}"),
        None => format!("go to {area}"),
    })
}

/// A line told by a count of steps: `names` in order, `done` of them
/// completed; `next` is the text of the one under way.
fn counted<'a>(
    name: &str,
    names: impl Iterator<Item = &'a str>,
    done: usize,
    begun: bool,
    next: impl FnOnce() -> String,
) -> Group {
    let mut g = Group::new(name);
    if !begun {
        return g;
    }
    let mut next = Some(next);
    for (i, title) in names.enumerate() {
        match i.cmp(&done) {
            std::cmp::Ordering::Less => g.add(title, times(1), None, Standing::Completed),
            std::cmp::Ordering::Equal => {
                let text = next.take().map_or_else(String::new, |f| f());
                g.add(title, text, None, Standing::UnderWay);
            }
            std::cmp::Ordering::Greater => break,
        }
    }
    g
}

/// The next step of a line whose steps have speakers and battlefields: where
/// it is done, or why the line waits (`status`).
fn step_text(
    status: &str,
    speaker: Option<(u64, u32)>,
    battlefields: &[crate::battlefield::Battlefield],
    step: u8,
) -> String {
    if let Some((_, note)) = status.split_once("(unavailable). ") {
        return note.into();
    }
    let mut lines = Vec::new();
    if let Some(place) = speaker.and_then(|(scene, actor)| at(scene, actor)) {
        lines.push(format!("Next: {place}."));
    }
    if let Some(b) = battlefields.iter().find(|b| b.step == step) {
        lines.push(format!("Battlefield: {}.", b.name));
    }
    if lines.is_empty() {
        lines.push("Under way.".into());
    }
    lines.join("\n\n")
}

fn zilart(s: &State) -> Group {
    let done = s.zilart.completed();
    counted(
        "Rise of the Zilart",
        crate::mission_line::ZILART.iter().map(|m| m.name),
        done.into(),
        s.zilart.used(),
        || {
            step_text(
                "",
                crate::zilart_missions::stage(done).map(|t| (t.scene, t.actor)),
                &crate::battlefield::ZILART,
                done,
            )
        },
    )
}

fn promathia(s: &State) -> Group {
    let done = s.cop.completed();
    counted(
        "Chains of Promathia",
        crate::mission_line::PROMATHIA.iter().map(|m| m.name),
        done.into(),
        s.cop.used(),
        || {
            step_text(
                &crate::cop_missions::status(s.cop, cop_actions::reach(s)),
                crate::cop_missions::stage(done).map(|t| (t.scene, t.actor)),
                &crate::battlefield::PROMATHIA,
                done,
            )
        },
    )
}

fn aht_urhgan(s: &State) -> Group {
    let done = s.aht.completed();
    counted(
        "Treasures of Aht Urhgan",
        crate::mission_line::AHT_URHGAN.iter().map(|m| m.name),
        done.into(),
        s.aht.used(),
        || {
            step_text(
                &crate::toau_missions::status(s.aht, toau_actions::shape(s)),
                crate::toau_missions::stage(done).map(|t| (t.scene, t.actor)),
                &crate::battlefield::AHT_URHGAN,
                done,
            )
        },
    )
}

fn goddess(s: &State) -> Group {
    let mission = s.wotg.mission(&s.key_items);
    counted(
        "Wings of the Goddess",
        (0..=u8::MAX).map_while(crate::wotg::mission_name),
        mission.into(),
        s.wotg.used() || mission > 0,
        || NO_DIRECTIONS.into(),
    )
}

fn adoulin(s: &State) -> Group {
    use crate::soa::{mission_name, MISSIONS};
    let done = MISSIONS
        .iter()
        .position(|m| *m == s.soa.mission())
        .unwrap_or(0);
    counted(
        "Seekers of Adoulin",
        MISSIONS.iter().map(|m| mission_name(*m).unwrap_or("?")),
        done,
        s.soa.used(),
        || NO_DIRECTIONS.into(),
    )
}

/// ENGINE: two lines keep their steps only as events; the journal says so.
const NO_DIRECTIONS: &str = "Under way. The journal holds no directions for this mission.";

/// A line whose record writes its own journal page: the missions done, one
/// to a line, then the task of the one under way.
fn told(
    name: &str,
    topic: Topic,
    missions: &[&str],
    at: u8,
    page: Option<(String, String)>,
) -> Group {
    let mut g = Group::new(name);
    let Some((_, body)) = page else {
        return g;
    };
    let task: Vec<&str> = body
        .lines()
        .filter(|l| !l.ends_with(" — Completed"))
        .collect();
    let task = task.join("\n").trim().to_owned();
    let at = usize::from(at);
    if !task.is_empty() {
        g.add(
            missions.get(at).copied().unwrap_or(name),
            task,
            Some(topic),
            Standing::UnderWay,
        );
    }
    for title in missions.iter().take(at) {
        g.add(*title, times(1), None, Standing::Completed);
    }
    g
}

fn prophecy(s: &State) -> Group {
    const NAME: &str = "A Crystalline Prophecy";
    if s.acp.is_default() {
        return Group::new(NAME);
    }
    // Its page names the mission first and lists the done ones after it.
    let (title, body) = s.acp.page();
    let task = body
        .split("\n\n")
        .filter(|p| !p.starts_with("Current mission: ") && !p.starts_with("Completed:"))
        .collect::<Vec<_>>()
        .join("\n\n");
    told(
        NAME,
        Topic::Acp,
        &crate::acp::MISSIONS,
        s.acp.mission(),
        Some((title, task)),
    )
}

/// The quests, by the region they are taken in.
pub fn quests(s: &State) -> Vec<Group> {
    let mut groups: Vec<Group> = REGIONS.iter().map(|n| Group::new(*n)).collect();
    first_alter_ego(s, &mut groups);
    for r in s.quests.recorded() {
        let Ok(def) = s.quests.definition(r.id) else {
            continue;
        };
        let active = s.quests.accepted(r.id);
        let count = s.quests.completions(r.id);
        let mut body = format!("{}\n\n{}", zone_label(def.area), def.request);
        if active {
            body.push_str(&format!(
                "\n\nBag: {} / {} {}. Reward: {} gil. Return to the giver, E talks and G trades.",
                s.inventory.count(def.item),
                def.quantity,
                def.item.label(),
                def.gil
            ));
        } else {
            body.push_str(&format!("\n\n{}", def.completion));
            if def.repeatable {
                body.push_str(" Speak again to accept another delivery.");
            }
        }
        if count > 0 {
            body.push_str(&format!(
                "\n\n{}",
                times(count.min(u32::from(u16::MAX)) as u16)
            ));
        }
        // San d'Oria's two streets; a later city's deliveries by its area.
        let group = match def.area {
            234..=237 => 1,
            238..=242 => 2,
            243..=246 => JEUNO,
            _ => 0,
        };
        groups[group].add(
            def.title.clone(),
            body,
            Some(Topic::City(r.id)),
            if active {
                Standing::UnderWay
            } else {
                Standing::Completed
            },
        );
    }
    for page in quest_log::pages(&s.quest_log, |item| quest_guide::held(s, item)) {
        // The Fame page has no quest: the window shows it by itself.
        let Some((log, id)) = page.key else { continue };
        groups[usize::from(log)].add(
            page.title,
            page.body,
            Some(Topic::Quest(log, id)),
            if s.quest_log.status(log, id) == Status::Completed {
                Standing::Completed
            } else {
                Standing::UnderWay
            },
        );
    }
    limits(s, &mut groups[JEUNO]);
    if s.career.support().used() {
        let level = crate::melee_skills::career_level(s.career);
        let text = s.career.support().pages(level, s.inventory).join("\n\n");
        let name = "Elder Memories";
        // The quest log may hold the same quest: one entry tells both.
        match groups[OTHER].entries.iter_mut().find(|e| e.title == name) {
            Some(e) => {
                e.body.push_str("\n\n");
                e.body.push_str(&text);
            }
            None => groups[OTHER].add(
                name,
                text,
                None,
                if s.career.support().ready() {
                    Standing::Completed
                } else {
                    Standing::UnderWay
                },
            ),
        }
    }
    let war = s.wotg.quests();
    for id in 0..=crate::crystal_war::MAX_ID {
        use crate::crystal_war::Status as War;
        let Some(name) = crate::crystal_war::quest_name(id) else {
            continue;
        };
        match war.status(id) {
            War::Available => {}
            War::Accepted => {
                groups[CRYSTAL_WAR].add(name, QUEST_NO_DIRECTIONS, None, Standing::UnderWay);
            }
            War::Completed => {
                groups[CRYSTAL_WAR].add(name, times(1), None, Standing::Completed);
            }
        }
    }
    let abyssea = ["A Journey Begins", "The Truth Beckons", "Dawn of Death"];
    for (name, (_, _, status)) in abyssea.into_iter().zip(s.abyssea.ledger_marks()) {
        match status {
            Status::Available => {}
            Status::Accepted => {
                groups[ABYSSEA].add(name, QUEST_NO_DIRECTIONS, None, Standing::UnderWay);
            }
            Status::Completed => {
                groups[ABYSSEA].add(name, times(1), None, Standing::Completed);
            }
        }
    }
    for (name, status) in [
        ("Dances with Luopans", s.soa.luopans()),
        ("Children of the Rune", s.soa.rune()),
        ("Flavors of Our Lives", s.soa.flavors().0),
    ] {
        match status {
            crate::soa::ACCEPTED => {
                groups[ADOULIN].add(name, QUEST_NO_DIRECTIONS, None, Standing::UnderWay);
            }
            crate::soa::COMPLETED => {
                groups[ADOULIN].add(name, times(1), None, Standing::Completed);
            }
            _ => {}
        }
    }
    groups.into_iter().filter_map(Group::done).collect()
}

/// ENGINE: a quest whose steps are kept only as events.
const QUEST_NO_DIRECTIONS: &str = "Under way. The journal holds no directions for this quest.";

/// How party members are called, until the first permit: under its nation.
fn first_alter_ego(s: &State, groups: &mut [Group]) {
    let Some(hint) = quest_guide::open(s)
        .into_iter()
        .find(|h| h.topic == Topic::Trust)
    else {
        return;
    };
    let quests = &crate::trust::QUESTS;
    let begun = quests
        .iter()
        .position(|q| s.trust.status(q.nation) == crate::trust::Status::Accepted);
    let own = quests
        .iter()
        .position(|q| Some(q.nation) == s.career.campaign());
    groups[begun.or(own).unwrap_or(0)].add(
        hint.title,
        format!(
            "{}\n\nThe Tutorial (Esc, or /tutorial) tells more about party members.",
            hint.text
        ),
        Some(Topic::Trust),
        if hint.active {
            Standing::UnderWay
        } else {
            Standing::Next
        },
    );
}

/// Jeuno's quests the engine keeps apart from the quest log: the Kazham
/// pass and the level limit.
fn limits(s: &State, g: &mut Group) {
    if s.kazham.enabled() {
        let keys = crate::kazham::KEYS.map(|k| {
            format!(
                "{}: carried {} / stored {} / pending {}",
                k.label(),
                s.inventory.count(k),
                s.storage.count(k),
                u8::from(s.kazham.pending(k))
            )
        });
        let (state, standing) = if s.kazham.has_pass() {
            ("Completed: permanent pass earned", Standing::Completed)
        } else if s.kazham.accepted() {
            (
                "Active: trade three keys or explicitly buy the pass",
                Standing::UnderWay,
            )
        } else {
            ("Available: speak with Guddal in Port Jeuno", Standing::Next)
        };
        g.add(
            "Airship pass for Kazham",
            format!("{state}\n\n{}\n\nEach voyage costs 200 gil and follows a saved departure wait and two-hour Vana'diel flight. The rank 5 city airship pass is separate.\n\nSelected key sources: Orcish Fighter in Fort Ghelsba, Copper Quadav in Palborough Mines, Yagudo Votary in Giddeus. 25% offline drop approximation.", keys.join("\n")),
            None,
            standing,
        );
    }
    let limit = s.limit_break;
    let stand = |accepted: bool, completed: bool| match (accepted, completed) {
        (_, true) => Standing::Completed,
        (true, _) => Standing::UnderWay,
        _ => Standing::Next,
    };
    if limit.used() {
        let first = if limit.completed() {
            limit
                .pages(s.career, s.inventory)
                .into_iter()
                .take(1)
                .collect()
        } else {
            limit.pages(s.career, s.inventory)
        };
        g.add(
            "In Defiant Challenge",
            first.join("\n\n"),
            None,
            stand(limit.accepted(), limit.completed()),
        );
    }
    if limit.completed() {
        let m = limit.mountains;
        g.add(
            "Atop the Highest Mountains",
            m.pages(s.career).join("\n\n"),
            None,
            stand(m.accepted(), m.completed()),
        );
    }
    if limit.mountains.completed() {
        let c = limit.crests;
        g.add(
            "Whence Blows the Wind",
            c.pages(s.clock).join("\n\n"),
            None,
            stand(c.accepted(), c.completed()),
        );
    }
    if limit.crests.completed() {
        let c = limit.clouds;
        g.add(
            "Riding on the Clouds",
            c.pages().join("\n\n"),
            None,
            stand(c.accepted(), c.completed()),
        );
    }
    if s.stars.enabled() && limit.clouds.completed() {
        g.add(
            "Shattering Stars",
            s.stars.pages(s.career, s.inventory).join("\n\n"),
            None,
            stand(s.stars.accepted(), s.stars.completed()),
        );
    }
    // re791: the Nomad Moogle's limit breaks past 75 (Ru'Lude Gardens).
    let cap = crate::job_content::rules_for(s.career).map_or(0, |r| r.level_cap());
    if cap >= 75 && crate::campaign::nation_play(s.career.campaign()) {
        let over = crate::limit_break::beyond::current(s.career).is_none()
            && s.key_items.has(crate::key_items::KeyItem::JobBreaker);
        g.add(
            "Beyond level 75",
            crate::limit_break::beyond::pages_merits(
                s.career,
                s.inventory,
                s.key_items,
                s.merits.retail,
            )
            .join("\n\n"),
            None,
            stand(false, over),
        );
    }
}

/// The fame levels, as the journal shows them (none before the first
/// quest or fame).
pub fn fame(s: &State) -> Option<String> {
    (!s.quest_log.is_default()).then(|| {
        quest_log::FAME_AREAS
            .iter()
            .map(|(a, name)| format!("{name}: level {}", s.quest_log.fame_level(*a)))
            .collect::<Vec<_>>()
            .join("\n")
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::campaign::Campaign;
    use crate::jobs::{Career, Job};

    /// A character of no story in an empty field.
    pub(crate) fn state() -> State {
        let floor = crate::collision::CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]);
        Authority::new(floor, glam::Vec2::ZERO)
            .unwrap()
            .state()
            .clone()
    }
    fn of(nation: Campaign) -> State {
        let mut s = state();
        s.career = Career::start_campaign(Job::ALL[0], nation).unwrap();
        if let Some(n) = nation.own_rank_chain() {
            s.other_nations.adopt(n).unwrap();
        }
        s
    }
    fn names(groups: &[Group]) -> Vec<&str> {
        groups.iter().map(|g| g.name.as_str()).collect()
    }
    fn group<'a>(groups: &'a [Group], name: &str) -> &'a Group {
        groups.iter().find(|g| g.name == name).unwrap()
    }
    fn titles(g: &Group, standing: Standing) -> Vec<&str> {
        g.entries
            .iter()
            .filter(|e| e.standing == standing)
            .map(|e| e.title.as_str())
            .collect()
    }

    #[test]
    fn a_new_character_finds_its_nation_and_the_first_alter_ego() {
        for (nation, name) in [
            (Campaign::SanDoria, "San d'Oria"),
            (Campaign::Bastok, "Bastok"),
            (Campaign::Windurst, "Windurst"),
        ] {
            let s = of(nation);
            let m = missions(&s);
            assert_eq!(names(&m), [name]);
            let [entry] = m[0].entries.as_slice() else {
                panic!("{:?}", m[0].entries);
            };
            assert_eq!(entry.topic, Some(Topic::Nation));
            assert_eq!(entry.standing, Standing::Next);
            assert!(!entry.body.is_empty());
            assert_eq!(m[0].under_way(), 0);
            let q = quests(&s);
            assert_eq!(names(&q), [name], "the nation's alter ego");
            assert_eq!(q[0].entries[0].topic, Some(Topic::Trust));
            assert!(fame(&s).is_none());
        }
    }

    #[test]
    fn missions_done_stand_apart_from_the_one_under_way() {
        // Windurst: every rank passed leaves its missions in the list.
        let mut s = of(Campaign::Windurst);
        let w = crate::other_nations::Nation::Windurst;
        let before = missions(&s)[0].entries.len();
        assert!(s.other_nations.accept(w));
        let g = missions(&s);
        assert_eq!(g[0].under_way(), 1);
        assert_eq!(g[0].entries.len(), before);
        assert_eq!(g[0].entries[0].standing, Standing::UnderWay);
        // San d'Oria: a repeated mission says how often.
        let mut s = of(Campaign::SanDoria);
        s.nation_mission =
            crate::nation_mission::Progress::at_stage(crate::nation_mission::Id::BatHunt, 0, 0);
        let g = missions(&s);
        assert_eq!(titles(&g[0], Standing::UnderWay).len(), 1);
        assert!(titles(&g[0], Standing::Completed).is_empty());
    }

    /// The lines in the order they came out, each with its mission under
    /// way first and the completed ones after it, and none before it began.
    #[test]
    fn the_expansions_stand_in_the_order_of_their_release() {
        use crate::mission_line as ml;
        let mut s = of(Campaign::SanDoria);
        let mut keys = crate::key_items::KeyItems::default();
        assert!(s.zilart.complete(&mut keys, &s.battlefields).unwrap());
        let at = |b: &mut [u8], n: u8| b[8] = n;
        let mut b = s.zilart.encode().unwrap();
        at(&mut b, 5);
        s.zilart = ml::Progress::decode(&b).unwrap();
        s.wotg = crate::wotg::Progress::wings_seed(13, 0).unwrap();
        s.soa = crate::soa::Record::adoulin_seed(crate::soa::BUDDING_PROSPECTS).unwrap();
        s.rov = crate::rov::Record::default();
        let g = missions(&s);
        assert_eq!(
            names(&g),
            [
                "San d'Oria",
                "Rise of the Zilart",
                "Wings of the Goddess",
                "Seekers of Adoulin"
            ]
        );
        let z = group(&g, "Rise of the Zilart");
        assert_eq!(titles(z, Standing::UnderWay), [ml::ZILART[5].name]);
        assert_eq!(
            titles(z, Standing::Completed),
            ml::ZILART[..5].iter().map(|m| m.name).collect::<Vec<_>>()
        );
        assert!(
            z.entries[0].body.contains("Chamber of Oracles"),
            "{:?}",
            z.entries[0]
        );
        let a = group(&g, "Seekers of Adoulin");
        assert_eq!(titles(a, Standing::UnderWay), ["Budding Prospects"]);
        assert!(!titles(a, Standing::Completed).is_empty());
        // Finished: nothing is under way any more.
        let mut b = s.zilart.encode().unwrap();
        at(&mut b, ml::ZILART.len() as u8);
        s.zilart = ml::Progress::decode(&b).unwrap();
        let g = missions(&s);
        let z = group(&g, "Rise of the Zilart");
        assert_eq!(z.under_way(), 0);
        assert_eq!(z.entries.len(), ml::ZILART.len());
    }

    /// Every step of the three lines without a page of their own has words.
    #[test]
    fn every_step_of_the_older_lines_says_something() {
        use crate::mission_line as ml;
        for (step, m) in ml::ZILART.iter().enumerate() {
            let step = step as u8;
            let text = step_text(
                "",
                crate::zilart_missions::stage(step).map(|t| (t.scene, t.actor)),
                &crate::battlefield::ZILART,
                step,
            );
            assert!(
                text.starts_with("Next: ") || text.starts_with("Battlefield"),
                "{}: {text}",
                m.name
            );
            assert!(!text.contains("Area "), "{text}");
        }
        for (step, speaker) in (0..ml::PROMATHIA.len() as u8)
            .map(|n| (n, crate::cop_missions::stage(n).map(|t| (t.scene, t.actor))))
        {
            let text = step_text("", speaker, &crate::battlefield::PROMATHIA, step);
            assert!(!text.is_empty() && !text.contains("Area "), "{text}");
        }
        for (step, speaker) in (0..ml::AHT_URHGAN.len() as u8).map(|n| {
            (
                n,
                crate::toau_missions::stage(n).map(|t| (t.scene, t.actor)),
            )
        }) {
            let text = step_text("", speaker, &crate::battlefield::AHT_URHGAN, step);
            assert!(!text.is_empty() && !text.contains("Area "), "{text}");
        }
    }

    /// Every quest the log can hold stands in the group of its number, under
    /// way and completed, and no mission is among them.
    #[test]
    fn every_quest_of_the_log_stands_in_its_region() {
        let mut s = of(Campaign::SanDoria);
        let all: Vec<(u8, u16)> = quest_log::table_keys();
        for (log, id) in &all {
            s.quest_log.mark(*log, *id, Status::Accepted);
        }
        let begun = quests(&s);
        let count = |g: &[Group], standing| {
            g.iter()
                .flat_map(|g| &g.entries)
                .filter(|e| matches!(e.topic, Some(Topic::Quest(..))) && e.standing == standing)
                .count()
        };
        assert_eq!(count(&begun, Standing::UnderWay), all.len());
        assert_eq!(count(&begun, Standing::Completed), 0);
        for g in &begun {
            for e in &g.entries {
                if let Some(Topic::Quest(log, _)) = e.topic {
                    assert_eq!(REGIONS[usize::from(log)], g.name, "{}", e.title);
                }
            }
            assert!(g.under_way() > 0, "{}", g.name);
        }
        for (log, id) in &all {
            s.quest_log.mark(*log, *id, Status::Completed);
        }
        let done = quests(&s);
        assert_eq!(count(&done, Standing::Completed), all.len());
        assert!(fame(&s).unwrap().starts_with("San d'Oria: level "));
        let lines: Vec<String> = missions(&s).into_iter().map(|g| g.name).collect();
        assert_eq!(lines, ["San d'Oria"]);
    }

    /// The level limit's quests stand one by one, the completed apart.
    #[test]
    fn the_limit_quests_are_jeunos() {
        let mut s = of(Campaign::SanDoria);
        s.limit_break = crate::limit_break::completed_fixture_progress();
        let g = quests(&s);
        let jeuno = group(&g, "Jeuno");
        assert_eq!(
            titles(jeuno, Standing::Completed)[..4],
            [
                "In Defiant Challenge",
                "Atop the Highest Mountains",
                "Whence Blows the Wind",
                "Riding on the Clouds"
            ]
        );
    }
}
