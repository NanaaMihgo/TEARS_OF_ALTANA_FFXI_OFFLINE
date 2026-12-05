//! Reading progress from the builder's output and the engine's checks.
//!
//! scripts/build-game.py prints `  start  STEP`, `  done   STEP (RESULT)` and
//! `  FAILED STEP: WHY`; with `--progress-json` it also prints
//! `@progress {"event": ...}` lines, which are preferred when present.
//! The checks print one `PASS`, `GAP` or `FAIL` line per verdict.
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The steps to run and, with `--hold-catalog`, those held back.
    Plan {
        steps: Vec<String>,
        held: Vec<String>,
    },
    Start {
        step: String,
    },
    Done {
        step: String,
        result: String,
    },
    Failed {
        step: String,
        error: String,
    },
    Check {
        check: String,
    },
    Checked {
        check: String,
        counts: Counts,
    },
    Finished {
        ok: bool,
    },
}

pub const JSON_PREFIX: &str = "@progress ";

/// The event one output line carries, and whether it came from a JSON line.
pub fn parse_line(line: &str) -> Option<(Event, bool)> {
    if let Some(json) = line.strip_prefix(JSON_PREFIX) {
        return parse_json(json).map(|e| (e, true));
    }
    let text = line.trim_start();
    let word = |prefix: &str| text.strip_prefix(prefix).map(str::trim);
    if let Some(rest) = word("start ") {
        return Some((Event::Start { step: rest.into() }, false));
    }
    if let Some(rest) = word("done ") {
        let (step, result) = match rest.rsplit_once(" (") {
            Some((s, r)) if r.ends_with(')') => (s, &r[..r.len() - 1]),
            _ => (rest, ""),
        };
        return Some((
            Event::Done {
                step: step.into(),
                result: result.into(),
            },
            false,
        ));
    }
    if let Some(rest) = word("FAILED ") {
        let (step, error) = rest.split_once(": ").unwrap_or((rest, ""));
        return Some((
            Event::Failed {
                step: step.into(),
                error: error.into(),
            },
            false,
        ));
    }
    None
}

fn parse_json(text: &str) -> Option<Event> {
    let v: Value = serde_json::from_str(text).ok()?;
    let s = |k: &str| v.get(k).and_then(Value::as_str).map(String::from);
    let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0) as usize;
    let list = |k: &str| {
        v.get(k).and_then(Value::as_array).map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(String::from))
                .collect::<Vec<_>>()
        })
    };
    Some(match v.get("event")?.as_str()? {
        "plan" => Event::Plan {
            steps: list("steps")?,
            held: list("held").unwrap_or_default(),
        },
        "start" => Event::Start { step: s("step")? },
        "done" => Event::Done {
            step: s("step")?,
            result: s("result").unwrap_or_default(),
        },
        "failed" => Event::Failed {
            step: s("step")?,
            error: s("error").unwrap_or_default(),
        },
        "check" => Event::Check { check: s("check")? },
        "checked" => Event::Checked {
            check: s("check")?,
            counts: Counts {
                pass: n("passed"),
                gap: n("gaps"),
                fail: n("failures"),
            },
        },
        "finished" => Event::Finished {
            ok: v.get("ok")?.as_bool()?,
        },
        _ => return None,
    })
}

/// A build's progress, from its events.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuildProgress {
    pub total: Option<usize>,
    pub finished_steps: usize,
    pub up_to_date: usize,
    pub running: Vec<String>,
    pub failed: Vec<(String, String)>,
    pub checking: Option<String>,
    pub checks: Vec<(String, Counts)>,
    pub finished: Option<bool>,
    /// The steps a `--hold-catalog` run leaves for a later run.
    pub held: Vec<String>,
    /// The area rows (`world:<file>.area` steps) the plan holds, and how
    /// many of them have finished (up to date counts).
    pub areas_total: Option<usize>,
    pub areas_done: usize,
    /// JSON events were seen; the text lines are then ignored.
    json: bool,
}

impl BuildProgress {
    pub fn line(&mut self, line: &str) {
        let Some((event, json)) = parse_line(line) else {
            return;
        };
        if json {
            self.json = true;
        } else if self.json {
            return;
        }
        match event {
            Event::Plan { steps, held } => {
                self.total = Some(steps.len());
                self.areas_total = Some(steps.iter().filter(|s| is_area_step(s)).count());
                self.held = held;
            }
            Event::Start { step } => self.running.push(step),
            Event::Done { step, result } => {
                self.running.retain(|s| *s != step);
                if is_area_step(&step) {
                    self.areas_done += 1;
                }
                self.finished_steps += 1;
                if result == "up to date" {
                    self.up_to_date += 1;
                }
            }
            Event::Failed { step, error } => {
                self.running.retain(|s| *s != step);
                self.finished_steps += 1;
                self.failed.push((step, error));
            }
            Event::Check { check } => self.checking = Some(check),
            Event::Checked { check, counts } => {
                self.checking = None;
                self.checks.push((check, counts));
            }
            Event::Finished { ok } => self.finished = Some(ok),
        }
    }

    /// 0..1 when the number of steps is known.
    pub fn fraction(&self) -> Option<f32> {
        let total = self.total?;
        Some(if total == 0 {
            1.0
        } else {
            self.finished_steps as f32 / total as f32
        })
    }
}

/// A catalog row's step: `world:<file>.area` (scripts/game-recipe/world.py).
pub fn is_area_step(step: &str) -> bool {
    step.starts_with("world:") && step.ends_with(".area")
}

/// PASS / GAP / FAIL verdicts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub pass: usize,
    pub gap: usize,
    pub fail: usize,
}

impl Counts {
    pub fn line(&mut self, line: &str) {
        if line.starts_with("PASS") {
            self.pass += 1;
        } else if line.starts_with("GAP") {
            self.gap += 1;
        } else if line.starts_with("FAIL") {
            self.fail += 1;
        }
    }

    pub fn of(text: &str) -> Self {
        let mut c = Self::default();
        text.lines().for_each(|l| c.line(l));
        c
    }

    pub fn total(&self) -> usize {
        self.pass + self.gap + self.fail
    }

    pub fn add(&mut self, other: Counts) {
        self.pass += other.pass;
        self.gap += other.gap;
        self.fail += other.fail;
    }

    pub fn summary(&self) -> String {
        format!(
            "{} passed, {} known gap{}, {} failure{}",
            thousands(self.pass),
            thousands(self.gap),
            if self.gap == 1 { "" } else { "s" },
            thousands(self.fail),
            if self.fail == 1 { "" } else { "s" }
        )
    }
}

pub fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_lines() {
        assert_eq!(
            parse_line("  start  world:ronfaure.bin"),
            Some((
                Event::Start {
                    step: "world:ronfaure.bin".into()
                },
                false
            ))
        );
        assert_eq!(
            parse_line("  done   frontend:ui/hud.ui (12 s)"),
            Some((
                Event::Done {
                    step: "frontend:ui/hud.ui".into(),
                    result: "12 s".into()
                },
                false
            ))
        );
        assert_eq!(
            parse_line("  FAILED rules: pack_marker exited 1; see x.log"),
            Some((
                Event::Failed {
                    step: "rules".into(),
                    error: "pack_marker exited 1; see x.log".into()
                },
                false
            ))
        );
        assert_eq!(
            parse_line("building 3 tools (cargo build --release)..."),
            None
        );
        assert_eq!(parse_line("   Compiling foo v1"), None);
    }

    #[test]
    fn json_lines_win_over_text() {
        let lines = [
            r#"@progress {"event": "plan", "out": "/x", "steps": ["a", "b", "c"]}"#,
            "  start  a",
            r#"@progress {"event": "start", "step": "a"}"#,
            "  done   a (up to date)",
            r#"@progress {"event": "done", "result": "up to date", "step": "a"}"#,
            r#"@progress {"event": "start", "step": "b"}"#,
            r#"@progress {"event": "failed", "step": "b", "error": "boom"}"#,
            r#"@progress {"event": "failed", "step": "c", "error": "skipped: a step it needs failed"}"#,
            r#"@progress {"event": "check", "check": "content"}"#,
            r#"@progress {"event": "checked", "check": "content", "exit": 0, "passed": 3098, "gaps": 14, "failures": 0, "report": "r"}"#,
            r#"@progress {"event": "finished", "ok": false}"#,
            r#"@progress {"event": "unknown"}"#,
            "@progress not json",
        ];
        let mut p = BuildProgress::default();
        for l in lines {
            p.line(l);
        }
        assert_eq!(p.total, Some(3));
        assert_eq!(p.finished_steps, 3);
        assert_eq!(p.up_to_date, 1);
        assert!(p.running.is_empty());
        assert_eq!(p.failed.len(), 2);
        assert_eq!(p.fraction(), Some(1.0));
        assert_eq!(
            p.checks,
            [(
                "content".to_string(),
                Counts {
                    pass: 3098,
                    gap: 14,
                    fail: 0
                }
            )]
        );
        assert_eq!(p.finished, Some(false));
    }

    #[test]
    fn area_rows_and_held_steps() {
        let mut p = BuildProgress::default();
        for l in [
            r#"@progress {"event": "plan", "steps": ["world:a.bin", "world:a.area", "world:b.area", "world:rigs"], "held": ["world:areas", "world:catalog"]}"#,
            r#"@progress {"event": "done", "step": "world:a.area", "result": "up to date"}"#,
            r#"@progress {"event": "done", "step": "world:a.bin", "result": "3 s"}"#,
            r#"@progress {"event": "finished", "ok": true, "partial": true, "held": ["world:areas", "world:catalog"]}"#,
        ] {
            p.line(l);
        }
        assert_eq!((p.areas_done, p.areas_total), (1, Some(2)));
        assert_eq!(p.held, ["world:areas", "world:catalog"]);
        assert_eq!(p.finished, Some(true));
        assert!(!is_area_step("world:areas") && is_area_step("world:west-ronfaure.area"));
        // A plan without held steps holds none.
        let mut p = BuildProgress::default();
        p.line(r#"@progress {"event": "plan", "steps": []}"#);
        assert!(p.held.is_empty());
        assert_eq!(p.areas_total, Some(0));
    }

    #[test]
    fn text_only_progress() {
        let mut p = BuildProgress::default();
        for l in ["  start  a", "  start  b", "  done   a (3 s)"] {
            p.line(l);
        }
        assert_eq!(p.running, ["b"]);
        assert_eq!(p.finished_steps, 1);
        assert_eq!(p.fraction(), None);
    }

    #[test]
    fn counts_and_summary() {
        let c = Counts::of("INFO x\nPASS a\nPASS b\nGAP c\nFAIL d\nPASSING\n");
        assert_eq!(
            c,
            Counts {
                pass: 3,
                gap: 1,
                fail: 1
            }
        );
        assert_eq!(
            Counts {
                pass: 3098,
                gap: 14,
                fail: 0
            }
            .summary(),
            "3,098 passed, 14 known gaps, 0 failures"
        );
        assert_eq!(thousands(1_234_567), "1,234,567");
        assert_eq!(thousands(12), "12");
    }
}
