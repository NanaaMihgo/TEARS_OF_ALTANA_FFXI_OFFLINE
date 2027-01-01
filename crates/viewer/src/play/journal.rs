//! The journal window (F4, the menus' Missions and Quests, `/missions`,
//! `/quests` and `/titles`): three tabs, each with its groups, a group's
//! entries under way and completed, and the chosen entry's text.
//!
//! What is listed comes from `world_core::authority::journal`; this is the
//! player's way through it. Nothing here changes the character: Enter on a
//! text only chooses what the quest tracker follows.
use super::field_hud::JournalAt;
use super::*;
use ui::game::{Hit, JournalKind, Modal};
use ui::journal_view::{self as view, Pane, View};
use world_core::authority::journal as record;
use world_core::quest_guide::Topic;

const TABS: [JournalAt; 3] = [JournalAt::Missions, JournalAt::Quests, JournalAt::Titles];
/// Rows PageUp and PageDown move in a list.
const PAGE: usize = 10;

/// Where the player is in the journal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Place {
    tab: JournalAt,
    group: usize,
    entry: usize,
    pane: Pane,
}
impl Place {
    fn new(tab: JournalAt) -> Self {
        Self {
            tab,
            group: 0,
            entry: 0,
            pane: Pane::Groups,
        }
    }
}

/// A line of the entry list.
struct Line {
    title: String,
    body: String,
    topic: Option<Topic>,
    section: &'static str,
    /// Enter opens the Records of Eminence window.
    eminence: bool,
}
impl Line {
    fn plain(title: impl Into<String>, body: impl Into<String>, section: &'static str) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            topic: None,
            section,
            eminence: false,
        }
    }
}
struct Group {
    label: String,
    under_way: usize,
    lines: Vec<Line>,
}
impl From<record::Group> for Group {
    fn from(g: record::Group) -> Self {
        Self {
            under_way: g.under_way(),
            label: g.name,
            lines: g
                .entries
                .into_iter()
                .map(|e| Line {
                    title: e.title,
                    body: e.body,
                    topic: e.topic,
                    section: e.standing.heading(),
                    eminence: false,
                })
                .collect(),
        }
    }
}

impl PlayState {
    fn journal_groups(&self, tab: JournalAt) -> Vec<Group> {
        match tab {
            JournalAt::Missions => record::missions(self)
                .into_iter()
                .map(Group::from)
                .collect(),
            JournalAt::Quests => {
                let mut groups: Vec<Group> =
                    record::quests(self).into_iter().map(Group::from).collect();
                let mut lines = Vec::from(self.eminence_lines());
                lines.push(
                    "Objectives and their rewards, Trust and the timed objective among them. \
                     Enter (or Open) shows the lists."
                        .into(),
                );
                groups.push(Group {
                    label: quest_guide::EMINENCE_PAGE.into(),
                    under_way: 0,
                    lines: vec![Line {
                        eminence: true,
                        ..Line::plain(quest_guide::EMINENCE_PAGE, lines.join("\n\n"), "")
                    }],
                });
                if let Some(fame) = record::fame(self) {
                    groups.push(Group {
                        label: "Fame".into(),
                        under_way: 0,
                        lines: vec![Line::plain("Fame", fame, "")],
                    });
                }
                groups
            }
            JournalAt::Titles => self.title_groups(),
        }
    }

    /// The titles earned, by what they are earned for; the one the
    /// character bears comes first.
    fn title_groups(&self) -> Vec<Group> {
        use world_core::titles::{awards, Source};
        let shown = self.shown_titles();
        let current = shown.current();
        const KINDS: [&str; 4] = [
            "Nation missions",
            "Expansion missions",
            "Quests",
            "Other deeds",
        ];
        let mut all: Vec<Line> = Vec::new();
        let mut kinds: [Vec<Line>; 4] = Default::default();
        let order = current
            .into_iter()
            .chain(shown.earned().filter(|id| Some(*id) != current));
        for id in order {
            let award = awards().iter().find(|a| a.title == id);
            let bears = Some(id) == current;
            let section = if bears { "Current title" } else { "Earned" };
            let mut body = String::from(if bears {
                "This is the title you bear."
            } else {
                "You have earned this title."
            });
            if let Some(a) = award {
                body.push_str(&format!("\n\nEarned for: {}", a.content));
            }
            body.push_str(
                "\n\nPeople who change titles in the towns let you bear another title you have earned.",
            );
            let kind = match award.map(|a| a.source) {
                Some(Source::Nation(_) | Source::OtherNation(..) | Source::RoyalHeir) => 0,
                Some(
                    Source::Wotg(_)
                    | Source::Soa(_)
                    | Source::Zilart(_)
                    | Source::Promathia(_)
                    | Source::AhtUrhgan(_),
                ) => 1,
                Some(
                    Source::CrystalWar(_)
                    | Source::Flavors
                    | Source::LimitBreak(_)
                    | Source::JobQuest(_),
                ) => 2,
                None => 3,
            };
            let name = crate::title_names::name(id);
            all.push(Line::plain(name.clone(), body.clone(), section));
            kinds[kind].push(Line::plain(name, body, section));
        }
        if all.is_empty() {
            return Vec::new();
        }
        let group = |label: &str, lines: Vec<Line>| Group {
            label: format!("{label} ({})", lines.len()),
            under_way: 0,
            lines,
        };
        std::iter::once(group("All titles", all))
            .chain(
                KINDS
                    .iter()
                    .zip(kinds)
                    .filter(|(_, lines)| !lines.is_empty())
                    .map(|(label, lines)| group(label, lines)),
            )
            .collect()
    }

    /// Opens the journal at one of its tabs, at the first group with
    /// something under way.
    pub(super) fn open_journal(&mut self, at: JournalAt) {
        if !self.gameplay_presentation() {
            return;
        }
        self.inventory_open = false;
        self.journal = Some(self.journal_start(at));
    }
    fn journal_start(&self, tab: JournalAt) -> Place {
        let groups = self.journal_groups(tab);
        Place {
            group: groups.iter().position(|g| g.under_way > 0).unwrap_or(0),
            ..Place::new(tab)
        }
    }
    /// Another character was loaded: the journal, if open, starts over.
    pub(super) fn reset_journal(&mut self) {
        self.journal = self.journal.map(|p| Place::new(p.tab));
    }
    pub(super) fn journal_open(&self) -> bool {
        self.journal.is_some()
    }
    pub(super) fn close_journal(&mut self) {
        self.journal = None;
    }

    pub(super) fn journal_modal(&self) -> Option<Modal> {
        let place = self.journal?;
        let mut groups = self.journal_groups(place.tab);
        let group = place.group.min(groups.len().saturating_sub(1));
        let labels = groups
            .iter()
            .map(|g| view::Group {
                label: g.label.clone(),
                under_way: u16::try_from(g.under_way).unwrap_or(u16::MAX),
            })
            .collect();
        let lines = if groups.is_empty() {
            Vec::new()
        } else {
            std::mem::take(&mut groups[group].lines)
        };
        let entry = place.entry.min(lines.len().saturating_sub(1));
        let followed = self.followed().map(|h| h.topic);
        let entries = lines
            .iter()
            .map(|l| view::Entry {
                label: l.title.clone(),
                section: l.section,
                tracked: l.topic.is_some() && l.topic == followed,
            })
            .collect();
        let (kind, title, body) = match lines.into_iter().nth(entry) {
            Some(l) if l.eminence => (JournalKind::Eminence, l.title, l.body),
            Some(l) => (self.journal_kind(l.topic), l.title, l.body),
            None => (JournalKind::Plain, String::new(), empty(place.tab).into()),
        };
        Some(Modal::QuestLog(View {
            tab: TABS.iter().position(|t| *t == place.tab).unwrap_or(0) as u8,
            groups: labels,
            group,
            entries,
            entry,
            pane: place.pane,
            kind,
            title,
            body,
        }))
    }

    fn journal_view(&self) -> Option<View> {
        match self.journal_modal() {
            Some(Modal::QuestLog(v)) => Some(v),
            _ => None,
        }
    }

    pub(super) fn journal_key(&mut self, key: KeyCode) -> KeyAction {
        let (Some(mut place), Some(v)) = (self.journal, self.journal_view()) else {
            return KeyAction::Ignored;
        };
        place.group = v.group;
        place.entry = v.entry;
        let (groups, entries) = (v.groups.len(), v.entries.len());
        // Nothing to go into: the tab's own line stands there.
        let empty = groups == 0;
        match (key, place.pane) {
            (KeyCode::F4, _) | (KeyCode::Escape | KeyCode::Backspace, Pane::Groups) => {
                self.journal = None;
                return KeyAction::Handled;
            }
            (KeyCode::Escape | KeyCode::Backspace, Pane::Entries) => place.pane = Pane::Groups,
            (KeyCode::Escape | KeyCode::Backspace, Pane::Text) => place.pane = Pane::Entries,
            (KeyCode::Enter | KeyCode::NumpadEnter, _) if v.kind == JournalKind::Eminence => {
                self.journal = None;
                self.open_objectives();
                return KeyAction::Handled;
            }
            (KeyCode::Enter | KeyCode::NumpadEnter, Pane::Groups) if !empty => {
                place.pane = Pane::Entries;
            }
            (KeyCode::Enter | KeyCode::NumpadEnter, Pane::Entries) => place.pane = Pane::Text,
            (KeyCode::Enter | KeyCode::NumpadEnter, Pane::Text) => self.track_journal_entry(),
            (KeyCode::ArrowLeft | KeyCode::ArrowRight, Pane::Groups | Pane::Entries) => {
                let at = TABS.iter().position(|t| *t == place.tab).unwrap_or(0);
                let step = if key == KeyCode::ArrowRight { 1 } else { 2 };
                place = self.journal_start(TABS[(at + step) % TABS.len()]);
            }
            // In the text they turn to the entry before or after.
            (KeyCode::ArrowLeft, Pane::Text) => place.entry = place.entry.saturating_sub(1),
            (KeyCode::ArrowRight, Pane::Text) => {
                place.entry = (place.entry + 1).min(entries.saturating_sub(1));
            }
            (KeyCode::ArrowUp | KeyCode::PageUp, Pane::Text) => self.journal_turn = Some(false),
            (KeyCode::ArrowDown | KeyCode::PageDown, Pane::Text) => self.journal_turn = Some(true),
            (_, Pane::Groups) => {
                let to = moved(key, place.group, groups);
                if to != place.group {
                    place.group = to;
                    place.entry = 0;
                }
            }
            (_, Pane::Entries) => place.entry = moved(key, place.entry, entries),
            _ => {}
        }
        self.journal = Some(place);
        KeyAction::Handled
    }

    pub(super) fn journal_hit(&mut self, shown: &Modal, hit: Hit) -> bool {
        // A pointer action must still match the journal as it was painted.
        if self.journal_modal().as_ref() != Some(shown) {
            return false;
        }
        let Some(place) = &mut self.journal else {
            return false;
        };
        let key = match hit {
            Hit::JournalClose => KeyCode::F4,
            Hit::JournalBack if place.pane != Pane::Groups => KeyCode::Escape,
            // Whatever list the keys are in, the button is the chosen
            // entry's.
            Hit::JournalTrack => {
                if matches!(shown, Modal::QuestLog(v) if v.kind == JournalKind::Eminence) {
                    KeyCode::Enter
                } else {
                    self.track_journal_entry();
                    return true;
                }
            }
            Hit::JournalTab(i) => {
                let Some(tab) = TABS.get(usize::from(i)) else {
                    return false;
                };
                self.journal = Some(self.journal_start(*tab));
                return true;
            }
            Hit::JournalGroup(i) => {
                if place.group != usize::from(i) {
                    place.entry = 0;
                }
                place.group = usize::from(i);
                place.pane = Pane::Entries;
                return true;
            }
            Hit::JournalEntry(i) => {
                place.entry = usize::from(i);
                place.pane = Pane::Text;
                return true;
            }
            Hit::JournalPane(pane) => {
                place.pane = pane;
                return true;
            }
            Hit::JournalScroll(pane, down) => {
                place.pane = pane;
                if down {
                    KeyCode::PageDown
                } else {
                    KeyCode::PageUp
                }
            }
            _ => return false,
        };
        self.key(key, false) == KeyAction::Handled
    }

    /// The wheel over the journal, or over one of the list windows (Key
    /// Items, the Tutorial, Records of Eminence): each notch is one arrow
    /// key. True when such a window is open (the camera does not zoom then).
    pub fn window_wheel(&mut self, amount: f32) -> bool {
        if !(self.journal_open() || self.books_open() || self.quest_guide_open()) {
            self.journal_wheel = 0.;
            return false;
        }
        if amount.is_finite() {
            self.journal_wheel = (self.journal_wheel + amount).clamp(-20., 20.);
        }
        while self.journal_wheel.abs() >= 1. {
            let key = if self.journal_wheel > 0. {
                KeyCode::ArrowUp
            } else {
                KeyCode::ArrowDown
            };
            self.journal_wheel -= self.journal_wheel.signum();
            if self.books_open() {
                self.books_key(Some(key), false, None);
            } else if self.quest_guide_open() {
                self.quest_guide_key(key);
            } else {
                self.journal_key(key);
            }
        }
        true
    }
    /// The pointer is over this part of the journal: the wheel turns it.
    pub fn journal_hover(&mut self, hit: Hit) {
        let Some(place) = &mut self.journal else {
            return;
        };
        place.pane = match hit {
            Hit::JournalGroup(_) => Pane::Groups,
            Hit::JournalEntry(_) => Pane::Entries,
            Hit::JournalPane(pane) | Hit::JournalScroll(pane, _) => pane,
            Hit::DialoguePage(_) => Pane::Text,
            _ => return,
        };
    }
    /// The journal's text asks for its next (true) or last page: the HUD
    /// that wrapped it knows the pages.
    pub fn take_journal_turn(&mut self) -> Option<bool> {
        self.journal_turn.take()
    }

    /// Follows the journal's chosen entry, or (followed already) stops.
    fn track_journal_entry(&mut self) {
        let Some(place) = self.journal else {
            return;
        };
        let topic = self
            .journal_groups(place.tab)
            .get(place.group)
            .and_then(|g| g.lines.get(place.entry))
            .and_then(|l| l.topic);
        self.track_topic(topic);
    }
}

/// The row `key` moves to from `at` in a list of `len`: the ends meet for
/// single steps.
fn moved(key: KeyCode, at: usize, len: usize) -> usize {
    let last = len.saturating_sub(1);
    match key {
        KeyCode::ArrowUp if at == 0 => last,
        KeyCode::ArrowUp => at - 1,
        KeyCode::ArrowDown if at >= last => 0,
        KeyCode::ArrowDown => at + 1,
        KeyCode::PageUp => at.saturating_sub(PAGE),
        KeyCode::PageDown => (at + PAGE).min(last),
        KeyCode::Home => 0,
        KeyCode::End => last,
        _ => at,
    }
}

/// What a tab with nothing in it says (ENGINE wording).
fn empty(tab: JournalAt) -> &'static str {
    match tab {
        JournalAt::Missions => "No missions yet.",
        JournalAt::Quests => "No quests yet.",
        JournalAt::Titles => {
            "No titles earned yet. Missions and some quests give a title when they are completed."
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::tests::{campaign_play, menu_play};
    use super::*;
    use world_core::jobs::Job;

    pub(in crate::play) fn shown(play: &PlayState) -> View {
        match play.game_modal() {
            Some(Modal::QuestLog(v)) => v,
            other => panic!("not the journal: {other:?}"),
        }
    }
    fn press(play: &mut PlayState, key: KeyCode) {
        assert_eq!(play.key(key, false), KeyAction::Handled);
    }

    /// The menus' rows, F4 and the commands each open their own tab; Left
    /// and Right go round the three.
    #[test]
    fn every_way_in_opens_its_own_tab() {
        let mut play = menu_play(Job::WhiteMage);
        for (at, tab) in TABS.into_iter().zip(0u8..) {
            play.open_journal(at);
            assert_eq!(shown(&play).tab, tab);
            assert_eq!(shown(&play).pane, Pane::Groups);
            assert_eq!(play.hud_context(), HudContext::Journal);
            press(&mut play, KeyCode::ArrowRight);
            assert_eq!(shown(&play).tab, (tab + 1) % 3);
            press(&mut play, KeyCode::ArrowLeft);
            assert_eq!(shown(&play).tab, tab);
            press(&mut play, KeyCode::Escape);
            assert!(play.game_modal().is_none() && !play.editing());
        }
        press(&mut play, KeyCode::F4);
        assert_eq!(shown(&play).tab, 0);
        press(&mut play, KeyCode::F4);
        assert!(play.game_modal().is_none());
        for (line, tab) in [("/missions", 0), ("/quests", 1), ("/titles", 2)] {
            let Some(Ok(act)) = crate::macros::parse_chat(line) else {
                panic!("{line}");
            };
            play.run_macro_act(act);
            assert_eq!(shown(&play).tab, tab, "{line}");
            press(&mut play, KeyCode::F4);
        }
    }

    /// Enter goes in, from the groups to the entries to the text, and
    /// there follows the entry; Esc comes back the same way.
    #[test]
    fn enter_goes_in_and_escape_comes_back() {
        let mut play = campaign_play(Job::WhiteMage, |_| {});
        press(&mut play, KeyCode::F4);
        press(&mut play, KeyCode::Enter);
        assert_eq!(shown(&play).pane, Pane::Entries);
        press(&mut play, KeyCode::Enter);
        let v = shown(&play);
        assert_eq!(v.pane, Pane::Text);
        assert_eq!(v.kind, JournalKind::Quest { tracked: false });
        assert!(!v.entries[v.entry].tracked && !v.body.is_empty());
        press(&mut play, KeyCode::Enter);
        let v = shown(&play);
        assert_eq!(v.kind, JournalKind::Quest { tracked: true });
        assert!(v.entries[v.entry].tracked, "the list marks it");
        press(&mut play, KeyCode::Enter);
        assert!(!shown(&play).entries[0].tracked);
        // In the text Up and Down ask for its pages.
        press(&mut play, KeyCode::ArrowDown);
        assert_eq!(play.take_journal_turn(), Some(true));
        press(&mut play, KeyCode::PageUp);
        assert_eq!(play.take_journal_turn(), Some(false));
        assert_eq!(play.take_journal_turn(), None);
        press(&mut play, KeyCode::Escape);
        assert_eq!(shown(&play).pane, Pane::Entries);
        press(&mut play, KeyCode::Escape);
        assert_eq!(shown(&play).pane, Pane::Groups);
        press(&mut play, KeyCode::Escape);
        assert!(!play.editing());
    }

    /// Records of Eminence and the fame stand below the regions; Enter and
    /// the button open the objectives.
    #[test]
    fn the_quests_tab_keeps_eminence_and_fame() {
        let mut play = campaign_play(Job::WhiteMage, |_| {});
        let at = |v: &View, name: &str| {
            let at = v.groups.iter().position(|g| g.label == name);
            at.unwrap_or_else(|| panic!("no {name} in {:?}", v.groups)) as u16
        };
        for by_key in [true, false] {
            play.open_journal(JournalAt::Quests);
            let view = play.game_modal().unwrap();
            let i = at(&shown(&play), quest_guide::EMINENCE_PAGE);
            assert!(play.modal_input(&view, Hit::JournalGroup(i)));
            let view = play.game_modal().unwrap();
            assert_eq!(shown(&play).kind, JournalKind::Eminence);
            if by_key {
                press(&mut play, KeyCode::Enter);
            } else {
                assert!(play.modal_input(&view, Hit::JournalTrack));
            }
            match play.game_modal() {
                Some(Modal::Warp { title, .. }) => assert_eq!(title, "Records of Eminence"),
                other => panic!("{other:?}"),
            }
            press(&mut play, KeyCode::Escape);
        }
        let mut play = campaign_play(Job::WhiteMage, |c| {
            assert!(c.quest_log.give_key(world_core::rov::RHAPSODY_IN_WHITE));
        });
        play.open_journal(JournalAt::Quests);
        at(&shown(&play), "Fame");
    }

    /// Titles: the one borne first, each with what earned it, by kind.
    #[test]
    fn the_titles_have_a_tab_of_their_own() {
        use world_core::titles::{awards, Source};
        let mut play = menu_play(Job::WhiteMage);
        play.open_journal(JournalAt::Titles);
        let v = shown(&play);
        assert!(v.groups.is_empty() && v.body.contains("No titles"));
        // Nothing to go into.
        press(&mut play, KeyCode::Enter);
        assert_eq!(shown(&play).pane, Pane::Groups);
        press(&mut play, KeyCode::ArrowDown);
        let nation = awards()
            .iter()
            .find(|a| matches!(a.source, Source::Nation(_)));
        let quest = awards()
            .iter()
            .find(|a| matches!(a.source, Source::CrystalWar(_)));
        let (nation, quest) = (nation.unwrap(), quest.unwrap());
        let mut saved = play.snapshot(42);
        for id in [nation.title, quest.title] {
            saved.data_mut().titles.earn(id);
        }
        play.restore(saved, 42).unwrap();
        let v = shown(&play);
        assert_eq!(v.tab, 2, "a load keeps the tab");
        let names: Vec<&str> = v.groups.iter().map(|g| g.label.as_str()).collect();
        assert_eq!(
            names,
            ["All titles (2)", "Nation missions (1)", "Quests (1)"]
        );
        assert_eq!(v.entries[0].section, "Current title");
        assert_eq!(v.entries[0].label, crate::title_names::name(quest.title));
        assert!(v.body.contains(quest.content));
        assert_eq!(v.entries[1].section, "Earned");
    }

    /// The keys, held or not, and the wheel run through a long list; the
    /// ends meet.
    #[test]
    fn keys_and_the_wheel_move_the_choice() {
        assert_eq!(moved(KeyCode::ArrowUp, 0, 30), 29);
        assert_eq!(moved(KeyCode::ArrowDown, 29, 30), 0);
        assert_eq!(moved(KeyCode::PageDown, 25, 30), 29);
        assert_eq!(moved(KeyCode::PageUp, 25, 30), 15);
        assert_eq!(moved(KeyCode::Home, 25, 30), 0);
        assert_eq!(moved(KeyCode::End, 0, 30), 29);
        for key in [KeyCode::ArrowDown, KeyCode::End, KeyCode::PageUp] {
            assert_eq!(moved(key, 0, 0), 0);
        }
        let mut play = campaign_play(Job::WhiteMage, |_| {});
        assert!(!play.window_wheel(-1.), "no window: the camera's");
        play.open_journal(JournalAt::Quests);
        let first = shown(&play).group;
        assert!(play.window_wheel(-0.5));
        assert_eq!(shown(&play).group, first);
        play.window_wheel(-0.5);
        assert_eq!(shown(&play).group, first + 1);
        play.window_wheel(1.);
        assert_eq!(shown(&play).group, first);
        assert_eq!(play.key(KeyCode::ArrowDown, true), KeyAction::Handled);
        assert_eq!(shown(&play).group, first + 1);
        // Held Enter does not follow and unfollow.
        assert_eq!(play.key(KeyCode::Enter, true), KeyAction::Ignored);
        press(&mut play, KeyCode::F4);
        // The Key Items window takes the wheel too.
        play.open_book(crate::macros::Book::KeyItems);
        assert!(play.window_wheel(-1.));
    }

    /// A click answers only on the journal as it was painted.
    #[test]
    fn a_stale_click_does_nothing() {
        let mut play = campaign_play(Job::WhiteMage, |_| {});
        play.open_journal(JournalAt::Missions);
        let old = play.game_modal().unwrap();
        assert!(play.modal_input(&old, Hit::JournalGroup(0)));
        for hit in [Hit::JournalTrack, Hit::JournalClose, Hit::JournalTab(2)] {
            assert!(!play.modal_input(&old, hit), "{hit:?}");
        }
        let now = play.game_modal().unwrap();
        assert!(play.modal_input(&now, Hit::JournalBack));
        assert_eq!(shown(&play).pane, Pane::Groups);
        let now = play.game_modal().unwrap();
        assert!(!play.modal_input(&now, Hit::JournalBack), "nothing before");
        assert!(play.modal_input(&now, Hit::JournalClose));
        assert!(!play.editing());
    }
}
