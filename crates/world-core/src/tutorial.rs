//! The Tutorial window's topics (ENGINE-AUTHORED help text,
//! `content/tutorial.txt`). The text only explains; no rule reads it.
use std::sync::OnceLock;

const SOURCE: &str = include_str!("../content/tutorial.txt");
/// The longest title, in letters.
pub const TITLE_MAX: usize = 40;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Topic {
    pub id: &'static str,
    pub title: &'static str,
    /// Paragraphs, one a line.
    pub body: String,
}

fn parse(source: &'static str) -> Result<Vec<Topic>, String> {
    let mut out: Vec<Topic> = Vec::new();
    for (n, line) in source.lines().enumerate() {
        let at = |what: &str| format!("tutorial.txt line {}: {what}", n + 1);
        let line = line.trim_end();
        if line.starts_with('#') {
            continue;
        }
        if let Some(head) = line.strip_prefix("== ") {
            let (id, title) = head
                .split_once(" | ")
                .ok_or_else(|| at("a topic is \"== id | Title\""))?;
            if id.is_empty() || title.is_empty() || title.chars().count() > TITLE_MAX {
                return Err(at("id or title"));
            }
            if out.iter().any(|t| t.id == id) {
                return Err(at("the same id twice"));
            }
            out.push(Topic {
                id,
                title,
                body: String::new(),
            });
        } else if let Some(topic) = out.last_mut() {
            topic.body.push_str(line);
            topic.body.push('\n');
        } else if !line.is_empty() {
            return Err(at("text before the first topic"));
        }
    }
    for t in &mut out {
        t.body = t.body.trim().to_owned();
        if t.body.is_empty() {
            return Err(format!("tutorial.txt: {} has no text", t.id));
        }
    }
    if out.is_empty() {
        return Err("tutorial.txt: no topics".into());
    }
    Ok(out)
}

pub fn topics() -> &'static [Topic] {
    static TOPICS: OnceLock<Vec<Topic>> = OnceLock::new();
    TOPICS.get_or_init(|| parse(SOURCE).expect("content/tutorial.txt"))
}

/// A step of the guided tutorial: done by doing it (the viewer watches).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Walk,
    Look,
    Target,
    Talk,
    Map,
    Place,
    Clear,
    Journal,
    Save,
    Fight,
    Rest,
}
/// The steps in order, with what the tracker says (ENGINE-AUTHORED).
pub const STEPS: [(Step, &str, &str); 11] = [
    (Step::Walk, "Walking", "W, A, S and D walk. Q runs on by itself; press it again to stop."),
    (Step::Look, "Looking around", "Hold the right mouse button and drag to turn the camera. The wheel zooms."),
    (Step::Target, "Choosing a target", "Click a person or a monster. Tab steps through the targets on the screen."),
    (Step::Talk, "Talking", "Stand by a person and press E. Enter turns the page, Esc leaves."),
    (Step::Map, "The map", "F2 opens and closes the map. The gold mark is where to go next."),
    (Step::Place, "Filling the hotbar", "Press O for your items, highlight one and press 1. Lists of spells and abilities work the same."),
    (Step::Clear, "Clearing a hotbar slot", "Close the list, then right-click the slot on the hotbar. It is empty again."),
    (Step::Journal, "The journal", "F4 opens your missions, quests and titles. Left and Right change the tab, Up and Down choose, Enter opens, Esc goes back."),
    (Step::Save, "Saving", "F5 saves your game. So does Save in the game menu (Esc)."),
    (Step::Fight, "Fighting", "Leave the city, target a weak monster and press C. Stay close and face it to keep swinging."),
    (Step::Rest, "Resting", "After the fight press H to rest and win back HP and MP. Move to stand up."),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_topic_fits_one_page() {
        for t in topics() {
            // The window's 80 letters a row, and 16 rows.
            let rows: usize = t
                .body
                .lines()
                .map(|l| l.chars().count().div_ceil(80).max(1))
                .sum();
            assert!(rows <= 15, "{}: {rows} rows", t.id);
        }
        assert_eq!(topics()[0].id, "party");
    }

    /// The people and places the party topic names are the rules' own.
    #[test]
    fn the_party_topic_names_the_trust_givers() {
        let body = &topics()[0].body;
        for q in &crate::trust::QUESTS {
            let giver = format!(
                "{} in {}",
                q.giver,
                crate::warp_network::zone_label(q.giver_zone)
            );
            assert!(body.contains(&giver), "{giver}");
        }
    }

    /// The tracker shows four rows of some 35 letters.
    #[test]
    fn every_step_fits_the_tracker() {
        for (_, title, text) in STEPS {
            assert!(title.len() <= 26 && text.len() <= 115, "{title}");
        }
    }

    #[test]
    fn a_damaged_table_is_refused() {
        for bad in [
            "",
            "text\n== a | A\nb",
            "== a\nb",
            "== a | A",
            "== a | A\nb\n== a | B\nc",
        ] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }
}
