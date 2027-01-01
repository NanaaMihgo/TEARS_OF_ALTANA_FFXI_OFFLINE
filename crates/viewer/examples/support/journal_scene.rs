//! The journal window's three lists, for the two capture examples.
use ui::game::{JournalKind, Modal};
use ui::journal_view::{Entry, Group, Pane, View};

pub fn scenes() -> [(&'static str, Modal); 3] {
    [
        ("quest-log-groups", Pane::Groups),
        ("quest-log-entries", Pane::Entries),
        ("quest-log-text", Pane::Text),
    ]
    .map(|(name, pane)| (name, Modal::QuestLog(view(pane))))
}

fn view(pane: Pane) -> View {
    let groups = [
        ("San d'Oria", 4),
        ("Bastok", 0),
        ("Windurst", 1),
        ("Jeuno", 12),
        ("Selbina, Mhaura, others", 2),
        ("Kazham, Norg, Rabao", 0),
        ("Aht Urhgan", 1),
        ("Crystal War", 3),
        ("Abyssea", 0),
        ("Adoulin", 1),
        ("Records of Eminence", 0),
        ("Fame", 0),
    ];
    let open = [
        "Fear of the Dark",
        "A Sentry's Peril",
        "The Merchant's Bidding",
        "Waters of the Cheval, and a Longer Title than the Row",
    ];
    let done = [
        "Grave Concerns",
        "The Rumor",
        "Lure of the Wildcat (San d'Oria)",
        "Father and Son",
        "Sharpening the Sword",
        "A Boy's Dream",
        "Under Oath",
        "Peace for the Spirit",
        "Messenger from Beyond",
        "Introduction to Teamwork",
        "The Brugaire Consortium",
        "Unexpected Treasure",
        "The Trader in the Forest",
        "Gates to Paradise",
        "Tiger's Teeth",
        "Trouble at the Sluice",
        "Warding Vampires",
        "Starting a Flame",
    ];
    let entry = |label: &&str, section| Entry {
        label: (*label).into(),
        section,
        tracked: section == "Under way" && label.starts_with("A Sentry"),
    };
    View {
        tab: 1,
        groups: groups
            .map(|(label, under_way)| Group {
                label: label.into(),
                under_way,
            })
            .into(),
        group: 0,
        entries: open
            .iter()
            .map(|l| entry(l, "Under way"))
            .chain(done.iter().map(|l| entry(l, "Completed")))
            .collect(),
        entry: 1,
        pane,
        kind: JournalKind::Quest { tracked: true },
        title: "A Sentry's Peril".into(),
        body: [
            "Northern San d'Oria",
            "",
            "The watch has lost sight of a sentry who went out to the edge of the \
             forest. Find him, and bring him what the gate has put together for him.",
            "",
            "Step 2 of 4: give him the ointment.",
            "Needs: Ointment Case, 0 of 1.",
            "",
            "He stands where the road leaves the river, at the foot of the old watch \
             tower. If he has moved on, ask at the outpost: the guard there keeps the \
             list of who went out and when.",
            "",
            "Step 3: bring the empty case back.",
            "",
            "Reward: 800 gil, and fame in San d'Oria. The quest can be begun again \
             after a day has passed.",
            "",
            "Step 4: hear what came of it at the gate house, and decide whether the \
             watch is to send another man after him.",
        ]
        .join("\n"),
    }
}
