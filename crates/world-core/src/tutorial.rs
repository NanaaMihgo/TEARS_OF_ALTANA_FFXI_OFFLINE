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
