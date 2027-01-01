//! The Tutorial window, the quest tracker and the way to the next step
//! (ENGINE-AUTHORED: the original client has none of them).
//!
//! What the next step is comes from the host's snapshot
//! (`world_core::quest_guide`); this module only shows it, finds the walk
//! there over the walking graph, and keeps which quest the player follows.
//! That choice is a presentation preference: it lives beside the settings
//! (`character-<id>.tracker`), never in the save.
use super::*;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use ui::game::{Hit, JournalKind, Modal, ServiceChoice};
use world_core::objectives;
use world_core::quest_guide::{self, Hint, Topic};
use world_core::tutorial;
use world_core::warp_network::zone_label;

/// The walking graph by area: each way out with where it stands.
#[derive(Default)]
pub struct Roads(HashMap<u16, Vec<(u16, Vec3)>>);
impl Roads {
    pub fn new(graph: &world_host::connections::Graph) -> Self {
        let mut roads: HashMap<u16, Vec<(u16, Vec3)>> = HashMap::new();
        let mut add = |source: u64, destination: u64, at: Vec3| {
            use world_core::shadowreign::zone_of_scene;
            if let (Some(a), Some(b)) = (zone_of_scene(source), zone_of_scene(destination)) {
                if a != b && at.is_finite() {
                    roads.entry(a).or_default().push((b, at));
                }
            }
        };
        let authored = graph.edges().iter().filter(|e| !graph.owned(**e));
        for e in authored.filter(|e| e.walked()) {
            add(e.source(), e.destination(), e.map_hint().0);
        }
        for (e, line) in graph.zone_lines() {
            add(e.source(), e.destination(), line.centre);
        }
        Self(roads)
    }
    /// The first area to walk into from `from` toward `to`, and how many
    /// areas the walk enters; `open` refuses a step into a closed area.
    fn walk(&self, from: u16, to: u16, open: impl Fn(u16, u16) -> bool) -> Option<(u16, usize)> {
        let mut seen = HashSet::from([from]);
        let mut pending = VecDeque::from([(from, None, 0)]);
        while let Some((at, first, steps)) = pending.pop_front() {
            if at == to {
                return first.map(|f| (f, steps));
            }
            for &(next, _) in self.0.get(&at).into_iter().flatten() {
                if open(at, next) && seen.insert(next) {
                    pending.push_back((next, first.or(Some(next)), steps + 1));
                }
            }
        }
        None
    }
    /// The way out of `from` into `to` nearest to `position`.
    fn exit(&self, from: u16, to: u16, position: Vec3) -> Option<Vec3> {
        self.0
            .get(&from)?
            .iter()
            .filter(|(z, _)| *z == to)
            .map(|(_, at)| *at)
            .min_by(|a, b| {
                a.distance_squared(position)
                    .total_cmp(&b.distance_squared(position))
            })
    }
}

/// What the tracker follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Follow {
    /// The likeliest of what is open.
    #[default]
    Auto,
    Off,
    /// This one, while it is open; then as `Auto`.
    Only(Topic),
    /// Step `n` of the guided tutorial (`tutorial::STEPS`).
    Lesson(u8),
}
impl Follow {
    fn code(self) -> String {
        match self {
            Self::Auto => "auto".into(),
            Self::Off => "off".into(),
            Self::Only(t) => t.code(),
            Self::Lesson(n) => format!("lesson.{n}"),
        }
    }
    fn from_code(code: &str) -> Option<Self> {
        match code {
            "auto" => Some(Self::Auto),
            "off" => Some(Self::Off),
            _ => match code.strip_prefix("lesson.") {
                Some(n) => n
                    .parse()
                    .ok()
                    .filter(|n| usize::from(*n) < tutorial::STEPS.len())
                    .map(Self::Lesson),
                None => Topic::from_code(code).map(Self::Only),
            },
        }
    }
}

/// The open window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Window {
    /// The topics (the selected row).
    Topics(u8),
    /// One topic's page.
    Page(u8),
    /// What can be followed (the selected row).
    Tracker(u8),
    /// Records of Eminence: the lists (the selected row).
    Lists(u8),
    /// One list's objectives, or those under way ([`UNDER_WAY`]).
    Objectives(u8, u8),
}
/// The objectives under way, among the lists.
const UNDER_WAY: u8 = 0;
/// The topics window's rows before the topics.
const LESSON_ROW: u8 = 0;
const TRACKER_ROW: u8 = 1;
const EMINENCE_ROW: u8 = 2;
/// The title of the journal's Records of Eminence page.
pub(super) const EMINENCE_PAGE: &str = "Records of Eminence";
const TOPIC_ROW: u8 = 3;

/// How things stood when the shown step of the guided tutorial began.
#[derive(Clone, Copy, Debug)]
struct Began {
    at: Vec3,
    yaw: f32,
    slots: (u32, u32),
    saves: u32,
}

/// Where the step is, worked out now and then (`REFRESH`).
#[derive(Clone, Debug, Default)]
struct Shown {
    tracker: Option<ui::tracker::Tracker>,
    npc: Option<u32>,
    exit: Option<Vec3>,
}
/// World ticks between two looks at the next step.
const REFRESH: u64 = 30;

#[derive(Default)]
pub struct QuestGuide {
    follow: Follow,
    store: Option<PathBuf>,
    loaded: bool,
    window: Option<Window>,
    roads: std::sync::Arc<Roads>,
    shown: Shown,
    /// The tick and scene of the last look.
    looked: Option<(u64, u64)>,
    began: Option<Began>,
    /// Saves begun by the player.
    pub(super) saves: u32,
    /// A character without a tracker file: the guided tutorial is offered
    /// once.
    offer: bool,
    /// What Enter just did to the selected objective.
    said: Option<String>,
}
const HEADER: &str =
    "# Tears of Altana Offline quest tracker: presentation preference, never part of a save.\n";

impl QuestGuide {
    fn set_store(&mut self, store: Option<PathBuf>) {
        if self.loaded && self.store == store {
            return;
        }
        self.loaded = true;
        self.looked = None;
        self.began = None;
        self.offer = store.as_ref().is_some_and(|p| !p.exists());
        self.follow = store
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|text| {
                text.lines()
                    .find_map(|l| l.strip_prefix("follow = "))
                    .and_then(|code| Follow::from_code(code.trim()))
            })
            .unwrap_or_default();
        self.store = store;
    }
    fn set_follow(&mut self, follow: Follow) {
        self.follow = follow;
        self.looked = None;
        self.began = None;
        self.offer = false;
        let Some(path) = &self.store else {
            return;
        };
        let temp = path.with_extension("tracker.tmp");
        if let Err(e) = std::fs::write(&temp, format!("{HEADER}follow = {}\n", follow.code()))
            .and_then(|()| std::fs::rename(&temp, path))
        {
            log::warn!("quest tracker not saved to {}: {e}", path.display());
        }
    }
}

fn metres(from: Vec3, to: Vec3) -> String {
    use glam::Vec3Swizzles;
    let d = to - from;
    format!("{:.0}m {}", d.xz().length(), compass(d))
}

impl PlayState {
    /// The walking graph of this launch (`Roads::new`).
    pub fn set_roads(&mut self, roads: std::sync::Arc<Roads>) {
        self.guide.roads = roads;
    }
    /// This character's tracker file (`None`: this launch saves no
    /// settings).
    pub fn set_tracker_store(&mut self, store: Option<PathBuf>) {
        self.guide.set_store(store);
    }
    /// The hint followed now.
    fn followed(&self) -> Option<Hint> {
        let open = match self.guide.follow {
            Follow::Off | Follow::Lesson(_) => return None,
            _ => quest_guide::open(self),
        };
        let chosen = match self.guide.follow {
            Follow::Only(topic) => open.iter().position(|h| h.topic == topic),
            _ => None,
        };
        open.into_iter().nth(chosen.unwrap_or(0))
    }
    /// The way to `hint`'s next step: what to say, and the person or the
    /// exit to mark on the map.
    fn way(&self, hint: &Hint) -> (Option<String>, Option<u32>, Option<Vec3>) {
        let at = self.player.position;
        let Some(here) = quest_guide::here(self) else {
            return (None, None, None);
        };
        if hint.zones.contains(&here) {
            return match quest_guide::nearest(self, hint) {
                Some(npc) => (
                    Some(format!("{}: {}", npc.name, metres(at, npc.position))),
                    Some(npc.id),
                    None,
                ),
                None => (Some("It is in this area.".into()), None, None),
            };
        }
        let Some(&first) = hint.zones.first() else {
            return (None, None, None);
        };
        let open = |from: u16, to: u16| {
            world_core::zone_access::past_blocker(Some(from), to, &self.key_items).is_none()
        };
        // The nearest of them, the first named where two are as near.
        let walk = hint
            .zones
            .iter()
            .filter_map(|z| self.guide.roads.walk(here, *z, open))
            .min_by_key(|(_, steps)| *steps);
        if let Some((next, steps)) = walk {
            let exit = self.guide.roads.exit(here, next, at);
            let mut way = format!("Go to {}", zone_label(next));
            if let Some(exit) = exit {
                way.push_str(&format!(": {}", metres(at, exit)));
            }
            if steps > 1 {
                way.push_str(&format!(" ({steps} areas away)"));
            }
            return (Some(way), None, exit);
        }
        (
            Some(format!(
                "{} cannot be walked to from here: warp, or take a ship or airship.",
                zone_label(first)
            )),
            None,
            None,
        )
    }
    /// The step after `n` of the guided tutorial, or its end.
    fn next_lesson(&mut self, n: u8) {
        if usize::from(n) + 1 < tutorial::STEPS.len() {
            self.guide.set_follow(Follow::Lesson(n + 1));
        } else {
            self.guide.set_follow(Follow::Auto);
            self.set_notice(Some(
                "That was the guided tutorial. Esc, Tutorial has a page on everything else.".into(),
            ));
        }
    }
    /// Whether the shown step of the guided tutorial has been done.
    fn lesson_done(&mut self, step: tutorial::Step) -> bool {
        use tutorial::Step;
        let now = Began {
            at: self.player.position,
            yaw: self.yaw,
            slots: self.hotbar.changes,
            saves: self.guide.saves,
        };
        let from = *self.guide.began.get_or_insert(now);
        match step {
            Step::Walk => from.at.distance(now.at) > 3.,
            Step::Look => (from.yaw - now.yaw).abs() > 0.3,
            Step::Target => self.selected_target.is_some(),
            Step::Talk => self.conversation.is_open(),
            Step::Map => self.area_map_open,
            // Classic without its hotbar has nothing to fill.
            Step::Place => !self.hotbar.enabled || now.slots.0 != from.slots.0,
            Step::Clear => !self.hotbar.enabled || now.slots.1 != from.slots.1,
            Step::Journal => self.journal_page.is_some(),
            Step::Save => now.saves != from.saves,
            Step::Fight => self.auto_attack.is_some(),
            Step::Rest => self.health.resting.is_some(),
        }
    }
    /// Moves the guided tutorial on, and offers it once to a new character.
    fn follow_lesson(&mut self) {
        if let Follow::Lesson(n) = self.guide.follow {
            if self.lesson_done(tutorial::STEPS[usize::from(n)].0) {
                self.hud_nav
                    .sounds
                    .push(asset_cache::ui_sounds::UiSound::Confirm);
                self.next_lesson(n);
            }
        } else if self.guide.offer && self.online() && self.hud_context() == HudContext::World {
            // Writes the file, so it is offered once.
            self.guide.set_follow(self.guide.follow);
            if world_core::melee_skills::career_level(self.career) == 1 {
                self.set_notice(Some(
                    "New here? Type /tutorial, or Esc and Tutorial, and start the guided tutorial."
                        .into(),
                ));
            }
        }
    }
    /// Looks at the next step again when it is due (every frame's call).
    pub fn refresh_quest_guide(&mut self) {
        self.follow_lesson();
        let (tick, scene) = (
            self.clock.ticks(),
            self.area.as_ref().map_or(0, |a| a.binding().scene),
        );
        if self
            .guide
            .looked
            .is_some_and(|(t, s)| s == scene && tick >= t && tick - t < REFRESH)
        {
            return;
        }
        self.guide.looked = Some((tick, scene));
        // Whom the Wide Scan follows is lost with its fall or the area.
        self.scanned = self
            .scanned
            .filter(|id| self.npcs.iter().any(|n| n.id == *id) && self.npc_visible(*id));
        if let Follow::Lesson(n) = self.guide.follow {
            let (_, title, text) = tutorial::STEPS[usize::from(n)];
            self.guide.shown = Shown {
                tracker: Some(ui::tracker::Tracker {
                    title: title.into(),
                    text: text.into(),
                    way: Some(format!(
                        "Step {} of {}. Skip it: Esc, Tutorial",
                        n + 1,
                        tutorial::STEPS.len()
                    )),
                }),
                ..Shown::default()
            };
            return;
        }
        self.guide.shown = match self.followed() {
            Some(hint) => {
                let (way, npc, exit) = self.way(&hint);
                Shown {
                    tracker: Some(ui::tracker::Tracker {
                        title: hint.title,
                        text: hint.text,
                        way,
                    }),
                    npc,
                    exit,
                }
            }
            None => Shown::default(),
        };
    }
    /// The tracker as last looked at.
    pub fn tracker(&self) -> Option<ui::tracker::Tracker> {
        self.guide.shown.tracker.clone()
    }
    /// Whether the maps mark this person or monster in gold: the followed
    /// step is there, or it was picked from the Wide Scan list.
    pub fn guide_marks(&self, id: u32) -> bool {
        self.guide.shown.npc == Some(id) || self.scanned == Some(id)
    }
    /// Whether the way to the followed step leaves by the exit at `at`.
    pub fn guide_exit(&self, at: Vec3) -> bool {
        self.guide.shown.exit == Some(at)
    }

    /// Opens the Tutorial window (the game menu, `/tutorial`).
    pub(super) fn open_tutorial(&mut self) {
        self.hud_nav.menu = None;
        self.guide.window = Some(Window::Topics(LESSON_ROW));
    }
    /// Opens the list of what the tracker can follow (`/tracker`).
    pub(super) fn open_tracker_list(&mut self) {
        self.hud_nav.menu = None;
        self.guide.window = Some(Window::Tracker(0));
    }
    /// Opens Records of Eminence (`/roe`).
    pub(super) fn open_objectives(&mut self) {
        self.hud_nav.menu = None;
        self.guide.window = Some(Window::Lists(0));
    }
    /// The objectives of a list's window.
    fn objective_rows(&self, list: u8) -> Vec<&'static objectives::Objective> {
        match usize::from(list).checked_sub(1) {
            None => self.roe.ledger.active().map(|(o, _)| o).collect(),
            Some(i) => {
                let name = objectives::lists().get(i);
                let of = |o: &&objectives::Objective| Some(&o.list) == name;
                objectives::all().iter().filter(of).collect()
            }
        }
    }
    /// Where an objective stands and what Enter does to it.
    fn objective_state(&self, o: &objectives::Objective) -> String {
        let l = &self.roe.ledger;
        let day = world_core::roe::day(self.clock.ticks());
        match (l.count(o.id), l.blocker(o, day)) {
            (Some(n), _) if n >= o.goal => {
                "Complete: make room in your bag for its bonus items.".into()
            }
            (Some(_), _) if o.basic() => {
                "Under way from the start: there is nothing to take on. Esc goes back.".into()
            }
            (Some(n), _) => format!(
                "Under way, {n} of {}. Enter gives it up. Esc goes back.",
                o.goal
            ),
            (None, Some(why)) => format!("Cannot be taken on: {why}. Esc goes back."),
            (None, None) => "Enter takes it on. Esc goes back.".into(),
        }
    }
    /// Enter on an objective: takes it on or gives it up, and says so.
    fn choose_objective(&mut self, id: u16) {
        let Some(o) = objectives::get(id) else {
            return;
        };
        let was = self.roe.ledger.count(id).is_some();
        self.guide.said = Some(
            if self.command(world_core::authority::Command::Objective(id)) {
                match was {
                    true => format!("Given up: {}.", o.name),
                    false => format!("Taken on: {}. Enter again gives it up.", o.name),
                }
            } else if was && o.basic() {
                format!(
                    "{} is already under way: do what it asks and it completes by itself.",
                    o.name
                )
            } else {
                self.objective_state(o)
            },
        );
    }
    pub(super) fn quest_guide_open(&self) -> bool {
        self.guide.window.is_some()
    }
    /// The tracker list's rows: what each follows, and its label.
    fn tracker_rows(&self) -> Vec<(Follow, String)> {
        let mut rows = vec![
            (Follow::Auto, "Automatic".to_owned()),
            (Follow::Off, "Off".to_owned()),
        ];
        rows.extend(quest_guide::open(self).into_iter().map(|h| {
            let label = if h.active {
                h.title
            } else {
                format!("{} (not begun)", h.title)
            };
            (Follow::Only(h.topic), label)
        }));
        rows.truncate(usize::from(u8::MAX));
        rows
    }
    pub(super) fn quest_guide_modal(&self) -> Option<Modal> {
        let choice = |id: usize, label: String| ServiceChoice {
            item: None,
            id: id as u8,
            label,
            blocker: None,
        };
        Some(match self.guide.window? {
            Window::Topics(selected) => {
                let topics = tutorial::topics().iter().map(|t| t.title.to_owned());
                let lesson = match self.guide.follow {
                    Follow::Lesson(_) => "Guided tutorial: skip this step",
                    _ => "Start the guided tutorial",
                };
                Modal::Warp {
                    title: "Tutorial".into(),
                    lines: vec!["Enter opens a page. Esc closes.".into()],
                    rows: [
                        lesson.to_owned(),
                        "Quest tracker...".to_owned(),
                        "Records of Eminence...".to_owned(),
                    ]
                    .into_iter()
                    .chain(topics)
                    .enumerate()
                    .map(|(i, label)| choice(i, label))
                    .collect(),
                    selected: selected.into(),
                }
            }
            Window::Page(page) => {
                let topics = tutorial::topics();
                let page = usize::from(page).min(topics.len() - 1);
                let topic = &topics[page];
                let mut body = topic.body.clone();
                // What this character has to do next for it.
                if topic.id == "party" {
                    if let Some(h) = quest_guide::open(self)
                        .into_iter()
                        .find(|h| h.topic == Topic::Trust)
                    {
                        body.push_str(&format!("\n\nYou, now: {}", h.text));
                    }
                }
                Modal::Journal {
                    kind: JournalKind::Tutorial,
                    page,
                    pages: topics.len(),
                    title: topic.title.into(),
                    body,
                }
            }
            Window::Lists(selected) => {
                let l = &self.roe.ledger;
                let mut lines = self.eminence_lines().to_vec();
                lines.push("Enter opens a list. Esc closes.".into());
                let row = |(i, list): (usize, &&str)| {
                    let of = || objectives::all().iter().filter(|o| o.list == *list);
                    let done = of().filter(|o| l.completed(o.id)).count();
                    choice(i + 1, format!("{list} ({done}/{})", of().count()))
                };
                Modal::Warp {
                    title: "Records of Eminence".into(),
                    lines,
                    rows: std::iter::once(choice(
                        0,
                        format!("Under way ({} of {})", l.taken(), objectives::MAX_ACTIVE),
                    ))
                    .chain(objectives::lists().iter().enumerate().map(row))
                    .collect(),
                    selected: selected.into(),
                }
            }
            Window::Objectives(list, selected) => {
                let rows = self.objective_rows(list);
                let selected = usize::from(selected).min(rows.len().saturating_sub(1));
                let mut lines = Vec::new();
                if let Some(o) = rows.get(selected) {
                    let first = !self.roe.ledger.completed(o.id);
                    let how = match o.basic() {
                        true => objectives::advice(&o.counts),
                        false => o.again(),
                    };
                    let line = format!("{how} Reward: {}.", o.reward(first));
                    lines.push(line.trim_start().to_owned());
                }
                lines.push(match (rows.get(selected), &self.guide.said) {
                    (_, Some(said)) => said.clone(),
                    (Some(o), None) => self.objective_state(o),
                    (None, None) => {
                        "None is under way. Take one on from a list. Esc goes back.".into()
                    }
                });
                Modal::Warp {
                    title: match list {
                        UNDER_WAY => "Objectives under way".into(),
                        n => objectives::lists()[usize::from(n) - 1].into(),
                    },
                    lines,
                    rows: rows
                        .iter()
                        .enumerate()
                        .map(|(i, o)| {
                            let l = &self.roe.ledger;
                            let day = world_core::roe::day(self.clock.ticks());
                            let state = match l.count(o.id) {
                                Some(n) if list == UNDER_WAY => format!(": {n}/{}", o.goal),
                                Some(n) => format!(": under way, {n}/{}", o.goal),
                                None if l.completed(o.id) => ": completed before".into(),
                                None => String::new(),
                            };
                            ServiceChoice {
                                item: None,
                                id: i as u8,
                                label: format!("{}{}{state}", o.name, o.often.label()),
                                blocker: l
                                    .blocker(o, day)
                                    .filter(|_| l.count(o.id).is_none())
                                    .map(Into::into),
                            }
                        })
                        .collect(),
                    selected: selected as u16,
                }
            }
            Window::Tracker(selected) => {
                let rows = self.tracker_rows();
                let selected = usize::from(selected).min(rows.len() - 1);
                Modal::Warp {
                    title: "Quest tracker".into(),
                    lines: vec!["Enter follows it. Esc closes.".into()],
                    rows: rows
                        .into_iter()
                        .enumerate()
                        .map(|(i, (follow, label))| {
                            let mark = if follow == self.guide.follow {
                                "* "
                            } else {
                                ""
                            };
                            choice(i, format!("{mark}{label}"))
                        })
                        .collect(),
                    selected: selected as u16,
                }
            }
        })
    }
    pub(super) fn quest_guide_key(&mut self, key: KeyCode) -> KeyAction {
        let Some(window) = self.guide.window else {
            return KeyAction::Ignored;
        };
        let rows = match window {
            Window::Topics(_) => tutorial::topics().len() + usize::from(TOPIC_ROW),
            Window::Page(_) => tutorial::topics().len(),
            Window::Tracker(_) => self.tracker_rows().len(),
            Window::Lists(_) => objectives::lists().len() + 1,
            Window::Objectives(list, _) => self.objective_rows(list).len().max(1),
        };
        let last = (rows - 1) as u8;
        let page = ui::game::WARP_ROWS as u8;
        let step = |at: u8| match key {
            KeyCode::ArrowUp | KeyCode::KeyW => at.min(last).saturating_sub(1),
            KeyCode::ArrowDown | KeyCode::KeyS => at.saturating_add(1).min(last),
            KeyCode::PageUp => at.min(last).saturating_sub(page),
            KeyCode::PageDown => at.saturating_add(page).min(last),
            _ => at.min(last),
        };
        let confirm = matches!(
            key,
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space | KeyCode::KeyE
        );
        self.guide.said = None;
        self.guide.window = match window {
            Window::Topics(_) | Window::Tracker(_) | Window::Lists(_) if key == KeyCode::Escape => {
                None
            }
            Window::Topics(EMINENCE_ROW) if confirm => Some(Window::Lists(0)),
            Window::Lists(at) if confirm => Some(Window::Objectives(at.min(last), 0)),
            Window::Lists(at) => Some(Window::Lists(step(at))),
            Window::Objectives(list, _) if key == KeyCode::Escape => Some(Window::Lists(list)),
            Window::Objectives(list, at) if confirm => {
                let row = self.objective_rows(list).get(usize::from(at)).map(|o| o.id);
                if let Some(id) = row {
                    self.choose_objective(id);
                }
                Some(window)
            }
            Window::Objectives(list, at) => Some(Window::Objectives(list, step(at))),
            Window::Topics(LESSON_ROW) if confirm => {
                match self.guide.follow {
                    Follow::Lesson(n) => self.next_lesson(n),
                    _ => self.guide.set_follow(Follow::Lesson(0)),
                }
                None
            }
            Window::Topics(TRACKER_ROW) if confirm => Some(Window::Tracker(0)),
            Window::Topics(at) if confirm => Some(Window::Page(at.min(last) - TOPIC_ROW)),
            Window::Topics(at) => Some(Window::Topics(step(at))),
            Window::Page(at) => match key {
                KeyCode::Escape | KeyCode::F4 => Some(Window::Topics(at.min(last) + TOPIC_ROW)),
                KeyCode::ArrowLeft | KeyCode::PageUp => Some(Window::Page(at.saturating_sub(1))),
                KeyCode::ArrowRight | KeyCode::PageDown => Some(Window::Page((at + 1).min(last))),
                _ => Some(window),
            },
            Window::Tracker(at) if confirm => {
                let row = self.tracker_rows().get(usize::from(at)).map(|r| r.0);
                if let Some(follow) = row {
                    self.guide.set_follow(follow);
                }
                None
            }
            Window::Tracker(at) => Some(Window::Tracker(step(at))),
        };
        KeyAction::Handled
    }
    pub(super) fn quest_guide_hit(&mut self, shown: &Modal, hit: Hit) -> bool {
        let key = match (shown, hit) {
            (Modal::Warp { rows, .. }, Hit::PassageAction(id))
                if rows.iter().any(|r| r.id == id) =>
            {
                self.guide.window = match self.guide.window {
                    Some(Window::Topics(_)) => Some(Window::Topics(id)),
                    Some(Window::Tracker(_)) => Some(Window::Tracker(id)),
                    Some(Window::Lists(_)) => Some(Window::Lists(id)),
                    Some(Window::Objectives(list, _)) => Some(Window::Objectives(list, id)),
                    other => other,
                };
                KeyCode::Enter
            }
            (Modal::Warp { .. }, Hit::PassageClose)
            | (Modal::Journal { .. }, Hit::JournalClose) => KeyCode::Escape,
            (Modal::Journal { .. }, Hit::JournalPage(true)) => KeyCode::ArrowRight,
            (Modal::Journal { .. }, Hit::JournalPage(false)) => KeyCode::ArrowLeft,
            _ => return false,
        };
        self.quest_guide_key(key) == KeyAction::Handled
    }

    /// What the journal page of `topic` is to the tracker.
    pub(super) fn journal_kind(&self, topic: Option<Topic>) -> JournalKind {
        let open = |t| quest_guide::open(self).iter().any(|h| h.topic == t);
        match topic.filter(|t| open(*t)) {
            Some(topic) => JournalKind::Quest {
                tracked: self.followed().is_some_and(|h| h.topic == topic),
            },
            None => JournalKind::Plain,
        }
    }
    /// Follows the journal's shown page, or (followed already) stops.
    pub(super) fn track_journal_page(&mut self) {
        let Some(page) = self.journal_page else {
            return;
        };
        let Some(topic) = self.journal_pages().get(page).and_then(|p| p.0) else {
            return;
        };
        match self.journal_kind(Some(topic)) {
            JournalKind::Quest { tracked: false } => self.guide.set_follow(Follow::Only(topic)),
            JournalKind::Quest { tracked: true } => self.guide.set_follow(Follow::Off),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::field_hud::ListKind;
    use super::*;

    #[test]
    fn a_walk_takes_the_shortest_open_way() {
        let at = |x: f32| Vec3::new(x, 0., 0.);
        let roads = Roads(HashMap::from([
            (1, vec![(2, at(1.)), (2, at(9.)), (5, at(3.))]),
            (2, vec![(3, at(0.)), (1, at(0.))]),
            (5, vec![(6, at(0.))]),
            (6, vec![(3, at(0.))]),
        ]));
        assert_eq!(roads.walk(1, 3, |_, _| true), Some((2, 2)));
        assert_eq!(roads.walk(1, 3, |_, to| to != 2), Some((5, 3)));
        assert_eq!(roads.walk(3, 1, |_, _| true), None);
        assert_eq!(roads.exit(1, 2, at(8.)), Some(at(9.)));
        assert_eq!(roads.exit(1, 3, at(8.)), None);
    }

    #[test]
    fn the_tutorial_opens_from_the_game_menu_and_turns_its_pages() {
        let mut play = super::super::tests::menu_play(world_core::jobs::Job::WhiteMage);
        play.open_pause_menu();
        let shown = play.game_modal().unwrap();
        let row = ui::game::pause_tutorial_row(false);
        assert_eq!(ui::game::pause_labels(false)[row], "Tutorial");
        assert!(play.modal_input(&shown, Hit::PauseChoice(row as u8)));
        assert!(!play.pause_menu_open() && !play.paused);
        let Some(Modal::Warp { rows, selected, .. }) = play.game_modal() else {
            panic!("the topics");
        };
        assert_eq!(rows.len(), tutorial::topics().len() + 3);
        // The guided tutorial is picked; the pages follow the tracker row.
        assert!(rows[usize::from(selected)].label.contains("guided"));
        assert!(rows[2].label.contains("Eminence"));
        assert!(rows[3].label.contains("party"));
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        let page = |play: &PlayState| match play.game_modal() {
            Some(Modal::Journal {
                kind: JournalKind::Tutorial,
                page,
                title,
                ..
            }) => Some((page, title)),
            _ => None,
        };
        assert_eq!(page(&play).unwrap().0, 0);
        play.key(KeyCode::ArrowRight, false);
        assert_eq!(page(&play).unwrap().0, 1);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::JournalPage(false)));
        assert_eq!(page(&play).unwrap().0, 0);
        play.key(KeyCode::Escape, false);
        assert!(matches!(play.game_modal(), Some(Modal::Warp { .. })));
        play.key(KeyCode::Escape, false);
        assert!(play.game_modal().is_none());
    }

    /// The Commands menu's Quests opens its own page of the journal, whose
    /// last pages are the key items, and Enter on the first page of Quests the objectives.
    #[test]
    fn the_journal_opens_at_quests_and_ends_with_the_key_items() {
        use super::super::field_hud::JournalAt;
        let mut play = super::super::tests::menu_play(world_core::jobs::Job::WhiteMage);
        let shown = |play: &PlayState| match play.game_modal() {
            Some(Modal::Journal { title, body, .. }) => (title, body),
            other => panic!("{other:?}"),
        };
        play.journal_page = Some(play.journal_pages().len() - 1);
        assert!(shown(&play).0.starts_with("Key Items"));
        let mut saved = play.snapshot(42);
        assert!(saved
            .data_mut()
            .key_items
            .grant(world_core::key_items::KeyItem::BlueAcidityTester));
        play.restore(saved, 42).unwrap();
        play.journal_page = Some(play.journal_pages().len() - 1);
        assert!(shown(&play).1.contains("Blue acidity tester"));
        play.open_journal(JournalAt::Quests);
        assert_eq!(shown(&play).0, EMINENCE_PAGE);
        play.journal_key(KeyCode::Enter);
        match play.game_modal() {
            Some(Modal::Warp { title, .. }) => assert_eq!(title, "Records of Eminence"),
            other => panic!("{other:?}"),
        }
        play.key(KeyCode::Escape, false);
        play.open_journal(JournalAt::Missions);
        assert!(shown(&play).0.contains("mission"), "{:?}", shown(&play));
    }

    /// Records of Eminence: a list, an objective taken on, and given up.
    #[test]
    fn an_objective_is_taken_on_and_given_up_from_its_list() {
        let mut play = super::super::tests::campaign_play(world_core::jobs::Job::WhiteMage, |_| {});
        play.open_objectives();
        let rows = |play: &PlayState| match play.game_modal() {
            Some(Modal::Warp { title, rows, .. }) => (title, rows),
            other => panic!("{other:?}"),
        };
        assert_eq!(rows(&play).1.len(), objectives::lists().len() + 1);
        // Under way from the start: the basics.
        play.key(KeyCode::Enter, false);
        assert!(rows(&play).1[0].label.starts_with("First Step Forward"));
        // They cannot be taken on again; the window says so and how to do
        // them, before and after Enter, and after a click.
        let lines = |play: &PlayState| match play.game_modal() {
            Some(Modal::Warp { lines, .. }) => lines,
            other => panic!("{other:?}"),
        };
        assert!(lines(&play)[0].starts_with("Speak with Rolandienne"));
        assert!(lines(&play)[1].starts_with("Under way from the start"));
        play.key(KeyCode::Enter, false);
        assert!(lines(&play)[1].contains("already under way"));
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::PassageAction(1)));
        assert!(lines(&play)[1].starts_with("Vanquish 1 Enemy is already"));
        play.key(KeyCode::ArrowDown, false);
        assert!(lines(&play)[1].starts_with("Under way from the start"));
        play.key(KeyCode::Escape, false);
        let spoils = objectives::lists()
            .iter()
            .position(|l| l.contains("Spoils 1"))
            .unwrap();
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::PassageAction(spoils as u8 + 1)));
        let label = rows(&play).1[0].label.clone();
        play.key(KeyCode::Enter, false);
        assert_eq!(play.roe.ledger.taken(), 1, "{label}");
        assert!(rows(&play).1[0].label.contains(": under way, 0/"));
        assert!(lines(&play)[1].starts_with("Taken on: "));
        play.key(KeyCode::ArrowUp, false);
        assert!(lines(&play)[1].contains("Enter gives it up"));
        play.key(KeyCode::Enter, false);
        assert_eq!(play.roe.ledger.taken(), 0);
        assert!(lines(&play)[1].starts_with("Given up: "));
        play.key(KeyCode::ArrowUp, false);
        assert!(lines(&play)[1].starts_with("Enter takes it on"));
    }

    /// The guided tutorial is started from the Tutorial window, moves on
    /// when its step is done or skipped, and ends in the quest tracker.
    #[test]
    fn the_guided_tutorial_moves_on_by_doing() {
        let mut play = super::super::tests::campaign_play(world_core::jobs::Job::WhiteMage, |_| {});
        play.set_modern_ui(true, None);
        let start = |play: &mut PlayState| {
            play.open_tutorial();
            play.key(KeyCode::Enter, false);
            assert!(!play.quest_guide_open());
            play.refresh_quest_guide();
        };
        let title = |play: &PlayState| play.tracker().unwrap().title;
        start(&mut play);
        assert_eq!(title(&play), "Walking");
        play.refresh_quest_guide();
        assert_eq!(title(&play), "Walking", "nothing done yet");
        play.yaw += 1.;
        play.refresh_quest_guide();
        assert_eq!(title(&play), "Walking", "another step's");
        // Skipped to the hotbar's steps.
        while title(&play) != "Filling the hotbar" {
            start(&mut play);
        }
        play.open_field_list(ListKind::Emotes, ui::field::MenuKind::Main, 0);
        let id = play.field_action_list().unwrap().rows[0].id;
        assert!(play.hotbar_add_row(id));
        play.refresh_quest_guide();
        assert_eq!(title(&play), "Clearing a hotbar slot");
        play.refresh_quest_guide();
        assert!(play.hotbar_clear_slot(0));
        play.refresh_quest_guide();
        assert_eq!(title(&play), "The journal");
        play.key(KeyCode::F4, false);
        play.refresh_quest_guide();
        assert_eq!(title(&play), "Saving");
        play.key(KeyCode::Escape, false);
        for _ in 0..3 {
            start(&mut play);
        }
        assert_eq!(play.guide.follow, Follow::Auto);
        for (n, _) in tutorial::STEPS.iter().enumerate() {
            let f = Follow::Lesson(n as u8);
            assert_eq!(Follow::from_code(&f.code()), Some(f));
        }
        assert_eq!(Follow::from_code("lesson.99"), None);
    }

    #[test]
    fn an_empty_party_window_points_to_the_tutorial() {
        let mut play = super::super::tests::campaign_play(world_core::jobs::Job::WhiteMage, |_| {});
        play.key(KeyCode::KeyN, false);
        assert!(matches!(
            play.game_modal(),
            Some(Modal::Party { toggle_blocker: Some(why), .. }) if why.contains("Tutorial")
        ));
    }

    /// The tracker follows what is open, keeps the player's choice beside
    /// the settings and is turned off from its list.
    #[test]
    fn the_tracker_follows_and_keeps_the_choice() {
        let dir = std::env::temp_dir().join(format!("ffxi-tracker-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("character.tracker");
        let mut play = super::super::tests::campaign_play(world_core::jobs::Job::WhiteMage, |_| {});
        play.set_tracker_store(Some(file.clone()));
        play.refresh_quest_guide();
        let first = play.tracker().expect("a nation character has a next step");
        assert!(!first.text.is_empty());
        play.open_tracker_list();
        let Some(Modal::Warp { rows, .. }) = play.game_modal() else {
            panic!("the list");
        };
        assert!(
            rows[0].label.contains("* Automatic") && rows.len() > 2,
            "{rows:?}"
        );
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::PassageAction(1)));
        play.refresh_quest_guide();
        assert!(play.tracker().is_none() && play.game_modal().is_none());
        // Another launch reads the choice back; the journal turns it on.
        let mut again =
            super::super::tests::campaign_play(world_core::jobs::Job::WhiteMage, |_| {});
        again.set_tracker_store(Some(file.clone()));
        again.refresh_quest_guide();
        assert!(again.tracker().is_none());
        again.key(KeyCode::F4, false);
        let shown = again.game_modal().unwrap();
        assert!(matches!(
            shown,
            Modal::Journal {
                kind: JournalKind::Quest { tracked: false },
                ..
            }
        ));
        assert!(again.modal_input(&shown, Hit::JournalTrack));
        assert!(matches!(
            again.game_modal(),
            Some(Modal::Journal {
                kind: JournalKind::Quest { tracked: true },
                ..
            })
        ));
        again.refresh_quest_guide();
        assert!(again.tracker().is_some());
        assert!(std::fs::read_to_string(&file)
            .unwrap()
            .contains("follow = nation"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
