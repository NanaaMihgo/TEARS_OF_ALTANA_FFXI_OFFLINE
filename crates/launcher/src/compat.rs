//! A build's gap report in plain words: `.build/compat.tsv`, which the
//! builder writes (columns `feature key status detail`; status `ok`,
//! `resolved`, `degraded` or `off`), summarised by feature. Nothing is sent
//! anywhere; "Copy report" puts the file's text on the clipboard.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub feature: String,
    pub key: String,
    pub status: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub path: PathBuf,
    /// The file as written, for "Copy report".
    pub text: String,
    pub rows: Vec<Row>,
}

pub const FILE: &str = ".build/compat.tsv";

impl Report {
    /// The build's report; `None` when the build has none (made before the
    /// builder wrote one).
    pub fn read(build: &Path) -> Option<Self> {
        let path = build.join(FILE);
        let text = std::fs::read_to_string(&path).ok()?;
        Some(Self::parse(path, text))
    }

    pub fn parse(path: PathBuf, text: String) -> Self {
        let rows = text
            .lines()
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                let [feature, key, status, detail] = f.as_slice() else {
                    return None;
                };
                // The header; a row may be of the kind "feature" too.
                ((*feature, *key) != ("feature", "key")).then(|| Row {
                    feature: feature.to_string(),
                    key: key.to_string(),
                    status: status.to_string(),
                    detail: detail.to_string(),
                })
            })
            .collect();
        Self { path, text, rows }
    }

    /// The rows that lost something (degraded or off).
    pub fn gaps(&self) -> Vec<&Row> {
        self.rows
            .iter()
            .filter(|r| r.status == "degraded" || r.status == "off")
            .collect()
    }

    /// One sentence per feature and status that differs from the install the
    /// engine was made against, most important first.
    pub fn summary(&self) -> Vec<String> {
        let mut groups: BTreeMap<(String, String), Vec<&Row>> = BTreeMap::new();
        for r in &self.rows {
            if r.status != "ok" {
                groups
                    .entry((r.feature.clone(), r.status.clone()))
                    .or_default()
                    .push(r);
            }
        }
        let mut lines: Vec<(u8, String)> = groups
            .iter()
            .map(|((feature, status), rows)| sentence(feature, status, rows))
            .collect();
        // Gaps first; within each, by feature (the map's order).
        lines.sort_by_key(|(order, _)| *order);
        let mut out: Vec<String> = lines.into_iter().map(|(_, s)| s).collect();
        if self.gaps().is_empty() {
            out.insert(
                0,
                "Everything the game needs was found in your install.".into(),
            );
        }
        out
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// An order (gaps before notes) and the sentence for one group.
fn sentence(feature: &str, status: &str, rows: &[&Row]) -> (u8, String) {
    let n = rows.len();
    let gap = status == "degraded" || status == "off";
    let order = if gap { 0 } else { 1 };
    let text = match (feature, status) {
        ("install", "resolved") => {
            "Your client is newer than the oldest one the engine supports; its additions are handled."
                .to_string()
        }
        ("zone", "degraded") => format!(
            "{} the engine was made against; their areas are kept only where their own checks pass.",
            plural(n, "zone file differs from the one", "zone files differ from the ones")
        ),
        ("zone", "off") => format!(
            "{} missing from your install.",
            plural(n, "zone file is", "zone files are")
        ),
        ("rig", "off") => format!("{} skipped.", plural(n, "creature model was", "creature models were")),
        ("rig", "degraded") => format!(
            "{} only in part.",
            plural(n, "creature model was made", "creature models were made")
        ),
        ("actor", "off") => {
            let areas: BTreeSet<&str> = rows
                .iter()
                .filter_map(|r| r.key.split_whitespace().next())
                .collect();
            format!(
                "{} in {} found in your install and {} left out.",
                plural(n, "NPC or creature", "NPCs or creatures"),
                plural(areas.len(), "area wasn't", "areas weren't"),
                if n == 1 { "was" } else { "were" }
            )
        }
        // The builder names a feature in plain words (features.tsv).
        ("feature", "off") => format!("Left out of this build: {}.", listed(rows)),
        ("feature", "degraded") => format!(
            "Kept as it was in your earlier build, because a newer version could not be made: {}.",
            listed(rows)
        ),
        ("registry", "off") => format!(
            "{} left out of the game's lists.",
            plural(n, "baked file was", "baked files were")
        ),
        (feature, status) => format!("{} {status}.", plural(n, &format!("{feature} row"), &format!("{feature} rows"))),
    };
    (order, text)
}

/// The rows' keys one after another (a key may hold commas).
fn listed(rows: &[&Row]) -> String {
    let keys: Vec<&str> = rows.iter().map(|r| r.key.as_str()).collect();
    keys.join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const TSV: &str = "feature\tkey\tstatus\tdetail\n\
        install\tROM\tresolved\t109401 slots (2 owned); minimum 102961\n\
        install\tarea-names\tresolved\t300 rows; minimum 298\n\
        zone\t100\tok\tROM/0/100.DAT\n\
        zone\t101\tdegraded\tROM/0/101.DAT: identity 1\n\
        rig\t00000000000000b1\toff\tdoes not convert\n\
        actor\t234 0x01000001\toff\tid not in this install\n\
        actor\t234 0x01000002\toff\tid not in this install\n\
        actor\t235 0x01000003\toff\trig skipped\n\
        future\tx\tdegraded\tsomething new\n";

    #[test]
    fn a_missing_feature_is_named() {
        let text = |rows: &str| {
            let tsv = format!("feature\tkey\tstatus\tdetail\n{rows}");
            Report::parse("c.tsv".into(), tsv).summary()
        };
        let off = text(
            "feature\tfootsteps\toff\tx\nfeature\tpets\toff\tx\n\
             feature\tcutscene music\tdegraded\tx\n",
        );
        assert!(
            off.contains(&"Left out of this build: footsteps; pets.".to_string()),
            "{off:?}"
        );
        assert!(
            off.iter()
                .any(|l| l.ends_with("could not be made: cutscene music.")),
            "{off:?}"
        );
    }

    #[test]
    fn summarises_by_feature_in_plain_words() {
        let r = Report::parse("c.tsv".into(), TSV.into());
        assert_eq!(r.rows.len(), 9);
        assert_eq!(r.gaps().len(), 6);
        assert_eq!(
            r.summary(),
            [
                "3 NPCs or creatures in 2 areas weren't found in your install and were left out.",
                "1 future row degraded.",
                "1 creature model was skipped.",
                "1 zone file differs from the one the engine was made against; their areas are kept only where their own checks pass.",
                "Your client is newer than the oldest one the engine supports; its additions are handled.",
            ]
        );
        assert_eq!(r.text, TSV);
    }

    #[test]
    fn a_clean_report_says_so() {
        let r = Report::parse(
            "c.tsv".into(),
            "feature\tkey\tstatus\tdetail\nzone\t100\tok\tx\n".into(),
        );
        assert_eq!(
            r.summary(),
            ["Everything the game needs was found in your install."]
        );
        let one = Report::parse(
            "c.tsv".into(),
            "actor\t234 0x1\toff\tx\nzone\t5\toff\tgone\n".into(),
        );
        assert_eq!(
            one.summary(),
            [
                "1 NPC or creature in 1 area wasn't found in your install and was left out.",
                "1 zone file is missing from your install."
            ]
        );
    }

    #[test]
    fn reads_from_a_build() {
        let dir = crate::testdir::TestDir::new("compat");
        assert_eq!(Report::read(dir.path()), None);
        std::fs::create_dir_all(dir.path().join(".build")).unwrap();
        std::fs::write(dir.path().join(FILE), TSV).unwrap();
        assert_eq!(Report::read(dir.path()).unwrap().rows.len(), 9);
    }
}
