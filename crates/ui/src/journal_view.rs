//! What the journal window shows: one tab's groups, the chosen group's
//! entries and the chosen entry's text. The play state fills it, both
//! interfaces draw it, and neither knows what a mission is.
//!
//! The long lists scroll by the chosen row, as far as needed and no
//! further ([`Scroll`]); a long text turns by the HUD's own pages.

/// The window's tabs.
pub const TABS: [&str; 3] = ["Missions", "Quests", "Titles"];

/// A nation, an expansion, a region or a kind of title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub label: String,
    /// How many of its entries are under way.
    pub under_way: u16,
}
/// A mission, a quest or a title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub label: String,
    /// The section it stands in ("Under way", "Completed").
    pub section: &'static str,
    /// Whether the quest tracker follows it.
    pub tracked: bool,
}
/// What the keys move in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pane {
    #[default]
    Groups,
    Entries,
    Text,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    /// Index into [`TABS`].
    pub tab: u8,
    pub groups: Vec<Group>,
    pub group: usize,
    pub entries: Vec<Entry>,
    pub entry: usize,
    pub pane: Pane,
    /// The chosen entry's button ([`super::game::JournalKind`]).
    pub kind: super::game::JournalKind,
    /// The chosen entry, or why the tab is empty.
    pub title: String,
    pub body: String,
}

/// One line of the entry list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Section(&'static str),
    Entry(usize),
}

impl View {
    /// The entry list's lines: a heading before each section.
    pub fn rows(&self) -> Vec<Row> {
        let mut out = Vec::with_capacity(self.entries.len() + 3);
        let mut last = None;
        for (i, e) in self.entries.iter().enumerate() {
            if last != Some(e.section) {
                last = Some(e.section);
                if !e.section.is_empty() {
                    out.push(Row::Section(e.section));
                }
            }
            out.push(Row::Entry(i));
        }
        out
    }
    /// The chosen entry's line in [`Self::rows`].
    pub fn row(&self, rows: &[Row]) -> usize {
        rows.iter()
            .position(|r| *r == Row::Entry(self.entry))
            .unwrap_or(0)
    }
    /// "2 under way", or nothing.
    pub fn count_line(group: &Group) -> String {
        match group.under_way {
            0 => String::new(),
            n => format!("{n} under way"),
        }
    }
}

/// Where the two lists are scrolled to: kept by the HUD, so a click on a
/// row does not move the list under the pointer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scroll {
    /// The tab, and the tab and group, the tops belong to.
    groups: Option<(u8, usize)>,
    entries: Option<((u8, usize), usize)>,
}
impl Scroll {
    fn settle(top: usize, at: usize, len: usize, shown: usize) -> usize {
        let shown = shown.max(1);
        let top = if at < top {
            at
        } else if at >= top + shown {
            at + 1 - shown
        } else {
            top
        };
        top.min(len.saturating_sub(shown))
    }
    /// The first group shown, with `shown` lines of room.
    pub fn groups(&mut self, v: &View, shown: usize) -> usize {
        let top = match self.groups {
            Some((tab, top)) if tab == v.tab => top,
            _ => 0,
        };
        let top = Self::settle(top, v.group, v.groups.len(), shown);
        self.groups = Some((v.tab, top));
        top
    }
    /// The first line of `rows` shown, with `shown` lines of room. A
    /// section's first entry brings its heading with it.
    pub fn entries(&mut self, v: &View, rows: &[Row], shown: usize) -> usize {
        let key = (v.tab, v.group);
        let at = v.row(rows);
        let mut top = match self.entries {
            Some((k, top)) if k == key => top,
            _ => 0,
        };
        let head = at > 0 && matches!(rows[at - 1], Row::Section(_));
        if head && at <= top {
            top = at - 1;
        }
        let top = Self::settle(top, at, rows.len(), shown);
        self.entries = Some((key, top));
        top
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::game::JournalKind;

    /// A tab with many groups, a group with many entries and a long text:
    /// what the windows must hold.
    pub(crate) fn full() -> View {
        let groups = [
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
            "Records of Eminence",
            "Fame",
        ];
        View {
            tab: 1,
            groups: groups
                .iter()
                .enumerate()
                .map(|(i, g)| Group {
                    label: (*g).into(),
                    under_way: (i as u16 * 7) % 24,
                })
                .collect(),
            group: 4,
            entries: (0..70)
                .map(|i| Entry {
                    label: format!("A Quest with a Rather Long Name, Part {i}"),
                    section: if i < 22 { "Under way" } else { "Completed" },
                    tracked: i == 3,
                })
                .collect(),
            entry: 3,
            pane: Pane::Entries,
            kind: JournalKind::Quest { tracked: true },
            title: "A Quest with a Rather Long Name, Part 3".into(),
            body: (0..40)
                .map(|i| {
                    format!("Line {i}: speak with the traveller by the old mill and bring what she asks for.")
                })
                .collect::<Vec<_>>()
                .join("\n\n"),
        }
    }

    #[test]
    fn each_section_has_one_heading_and_every_entry_a_line() {
        let v = full();
        let rows = v.rows();
        let heads: Vec<usize> = (0..rows.len())
            .filter(|i| matches!(rows[*i], Row::Section(_)))
            .collect();
        assert_eq!(heads, [0, 23]);
        assert_eq!(rows.len(), v.entries.len() + 2);
        assert_eq!(rows[v.row(&rows)], Row::Entry(3));
        // A list without sections (the titles) has no heading.
        let mut plain = v.clone();
        for e in &mut plain.entries {
            e.section = "";
        }
        assert_eq!(plain.rows().len(), plain.entries.len());
    }

    #[test]
    fn the_lists_scroll_no_further_than_the_chosen_row_asks() {
        let mut v = full();
        let rows = v.rows();
        let mut s = Scroll::default();
        assert_eq!(s.entries(&v, &rows, 14), 0);
        for i in 0..v.entries.len() {
            v.entry = i;
            let top = s.entries(&v, &rows, 14);
            let at = v.row(&rows);
            assert!((top..top + 14).contains(&at), "{i}");
            assert!(top + 14 <= rows.len());
        }
        // Back up a little: the list stands still; to the top: the heading
        // shows again.
        let top = s.entries(&v, &rows, 14);
        v.entry -= 5;
        assert_eq!(s.entries(&v, &rows, 14), top);
        v.entry = 0;
        assert_eq!(s.entries(&v, &rows, 14), 0);
        // Another group begins at its own top.
        v.entry = 60;
        s.entries(&v, &rows, 14);
        v.group += 1;
        v.entry = 0;
        assert_eq!(s.entries(&v, &rows, 14), 0);
        v.group = v.groups.len() - 1;
        assert_eq!(s.groups(&v, 5), v.groups.len() - 5);
        v.group -= 1;
        assert_eq!(s.groups(&v, 5), v.groups.len() - 5);
        assert_eq!(s.groups(&v, 50), 0);
    }
}
