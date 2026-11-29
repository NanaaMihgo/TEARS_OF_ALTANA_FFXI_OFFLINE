//! Bounded authored Rhai compiler. Only immutable validated tables survive startup.
//! No engine, file/module/host APIs or script execution exists on the tick path.
use crate::{inventory::Item, journey::Journey};
use rhai::{Array, Engine, ImmutableString, Scope, INT};
use std::sync::OnceLock;
const SOURCE: &str = include_str!("../content/forest.rhai");
const STAGES: usize = 7;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Event {
    Talk = 0,
    Victory = 1,
    RepeatHunt = 2,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transition {
    pub next: Journey,
    pub reward: Option<(Item, u16)>,
}
struct Npc {
    id: u32,
    name: String,
    pages: Vec<Vec<String>>,
    events: Vec<[Transition; 3]>,
}
pub struct Content {
    npcs: Vec<Npc>,
    targets: Vec<Option<u32>>,
}
pub fn builtin() -> Result<&'static Content, String> {
    static TABLE: OnceLock<Result<Content, String>> = OnceLock::new();
    TABLE
        .get_or_init(|| Content::compile(SOURCE))
        .as_ref()
        .map_err(Clone::clone)
}
fn integer(value: rhai::Dynamic) -> Result<INT, String> {
    value
        .try_cast::<INT>()
        .ok_or("Content integer type mismatch.".into())
}
fn text(value: rhai::Dynamic, max: usize) -> Result<String, String> {
    let s = value
        .try_cast::<ImmutableString>()
        .ok_or("Content text type mismatch.")?
        .to_string();
    if s.trim().is_empty() || s.len() > max || s.chars().any(char::is_control) {
        return Err("Content text exceeds bounds or contains controls.".into());
    }
    Ok(s)
}
impl Content {
    pub fn compile(source: &str) -> Result<Self, String> {
        if source.len() > 32 * 1024 {
            return Err("Content source exceeds 32KiB.".into());
        }
        let mut engine = Engine::new();
        engine
            .set_allow_looping(false)
            .set_allow_anonymous_fn(false)
            .set_max_operations(2048)
            .set_max_call_levels(8)
            .set_max_expr_depths(24, 24)
            .set_max_string_size(512)
            .set_max_array_size(4)
            .set_max_variables(16)
            .set_max_functions(16);
        engine.disable_symbol("eval");
        engine.on_print(|_| {});
        engine.on_debug(|_, _, _| {});
        let ast = engine
            .compile(source)
            .map_err(|e| format!("Content syntax: {e}"))?;
        let count: INT = engine
            .call_fn(&mut Scope::new(), &ast, "stage_count", ())
            .map_err(|e| format!("Content stages: {e}"))?;
        if count != STAGES as INT {
            return Err("Content family1 requires seven stable save stages.".into());
        }
        let ids: Array = engine
            .call_fn(&mut Scope::new(), &ast, "npc_ids", ())
            .map_err(|e| format!("Content NPC ids: {e}"))?;
        let ids: Vec<INT> = ids.into_iter().map(integer).collect::<Result<_, _>>()?;
        if ids != [1, 2, 3] {
            return Err("Content family1 requires Guide/Scout/Rival ids 1/2/3 in order.".into());
        }
        let mut targets = Vec::new();
        for stage in 0..STAGES {
            let id: INT = engine
                .call_fn(&mut Scope::new(), &ast, "target", (stage as INT,))
                .map_err(|e| format!("Content target: {e}"))?;
            if id != 0 && !ids.contains(&id) {
                return Err("Content target references unknown NPC.".into());
            }
            targets.push((id != 0).then_some(id as u32));
        }
        let mut npcs = Vec::new();
        for id in ids {
            let name: ImmutableString = engine
                .call_fn(&mut Scope::new(), &ast, "npc_name", (id,))
                .map_err(|e| format!("Content NPC name: {e}"))?;
            let name = text(name.into(), 32)?;
            let mut pages = Vec::new();
            let mut events = Vec::new();
            for stage in 0..STAGES {
                let lines: Array = engine
                    .call_fn(&mut Scope::new(), &ast, "pages", (stage as INT, id))
                    .map_err(|e| format!("Content dialogue: {e}"))?;
                if (id == 3 && !lines.is_empty())
                    || (id != 3 && lines.is_empty())
                    || lines.len() > 4
                {
                    return Err("Content friendly/hostile dialogue capability mismatch.".into());
                }
                pages.push(
                    lines
                        .into_iter()
                        .map(|s| text(s, 512))
                        .collect::<Result<Vec<_>, _>>()?,
                );
                let mut pair = Vec::new();
                for kind in [Event::Talk, Event::Victory, Event::RepeatHunt] {
                    let result: Array = engine
                        .call_fn(
                            &mut Scope::new(),
                            &ast,
                            "event",
                            (stage as INT, id, kind as INT),
                        )
                        .map_err(|e| format!("Content event: {e}"))?;
                    if result.len() != 3 {
                        return Err("Content event needs [stage, item, count].".into());
                    }
                    let v: Vec<INT> = result.into_iter().map(integer).collect::<Result<_, _>>()?;
                    let next = u32::try_from(v[0])
                        .ok()
                        .and_then(Journey::decode)
                        .ok_or("Content event has unknown save stage.")?;
                    let reward = match (v[1], v[2]) {
                        (0, 0) => None,
                        (item, qty) if (1..=99).contains(&qty) => Some((
                            match item {
                                1 => Item::TrailToken,
                                2 => Item::TrainingSalve,
                                3 => Item::TrainingBlade,
                                _ => return Err("Content reward has unknown item.".into()),
                            },
                            qty as u16,
                        )),
                        _ => return Err("Content reward count/type exceeds bounds.".into()),
                    };
                    let restart = kind == Event::RepeatHunt
                        && stage == Journey::ForestCleared as usize
                        && id == crate::journey::GUIDE as INT
                        && next == Journey::HuntRival
                        && reward.is_none();
                    if ((next as usize) < stage && !restart)
                        || ((next as usize) == stage && reward.is_some())
                        || (kind != Event::Talk && reward.is_some())
                        || (kind == Event::RepeatHunt && next as usize != stage && !restart)
                    {
                        return Err("Content transitions must advance for rewards; victory rewards require dialogue claim.".into());
                    }
                    pair.push(Transition { next, reward });
                }
                events.push([pair[0], pair[1], pair[2]]);
            }
            npcs.push(Npc {
                id: id as u32,
                name,
                pages,
                events,
            });
        }
        Ok(Self { npcs, targets })
    }
    pub fn name(&self, id: u32) -> &str {
        self.npcs
            .iter()
            .find(|n| n.id == id)
            .map_or("Unknown", |n| n.name.as_str())
    }
    pub fn target(&self, stage: Journey) -> Option<u32> {
        self.targets[stage as usize]
    }
    pub fn pages(&self, stage: Journey, id: u32) -> Vec<String> {
        self.npcs
            .iter()
            .find(|n| n.id == id)
            .map_or_else(Vec::new, |n| n.pages[stage as usize].clone())
    }
    pub fn transition(&self, stage: Journey, id: u32, event: Event) -> Transition {
        self.npcs.iter().find(|n| n.id == id).map_or(
            Transition {
                next: stage,
                reward: None,
            },
            |n| n.events[stage as usize][event as usize],
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authored_script_tables_match_real_quest_rewards_and_targets() {
        let table = Content::compile(SOURCE).unwrap();
        assert_eq!(
            table.transition(Journey::ReturnToGuide, 1, Event::Talk),
            Transition {
                next: Journey::Complete,
                reward: Some((Item::TrailToken, 1))
            }
        );
        assert_eq!(
            table.transition(Journey::ReportRival, 1, Event::Talk),
            Transition {
                next: Journey::ForestCleared,
                reward: Some((Item::TrainingSalve, 2))
            }
        );
        assert_eq!(
            table.transition(Journey::HuntRival, 2, Event::Victory).next,
            Journey::HuntRival
        );
        assert_eq!(
            table.transition(Journey::HuntRival, 3, Event::Victory).next,
            Journey::ReportRival
        );
        assert_eq!(
            table.transition(Journey::ForestCleared, 1, Event::RepeatHunt),
            Transition {
                next: Journey::HuntRival,
                reward: None
            }
        );
        assert_eq!(
            table
                .transition(Journey::ForestCleared, 1, Event::Talk)
                .next,
            Journey::ForestCleared
        );
        assert_eq!(table.target(Journey::HuntRival), Some(3));
        assert!(table.pages(Journey::Complete, 3).is_empty());
    }
    #[test]
    fn malformed_outputs_and_unbounded_scripts_are_rejected_before_publish() {
        for source in [
            SOURCE.replace("return [4, 0, 0]", "return [4, 2, 2]"),
            SOURCE.replace("stage == 6 && npc == 1", "stage == 5 && npc == 1"),
            SOURCE.replace("return [4, 0, 0]", "return [3, 0, 0]"),
            SOURCE.replace("[1, 2, 3]", "[1, 1, 3]"),
            SOURCE.replace("51 => [6, 2, 2]", "51 => [6, 2, 100]"),
            SOURCE.replace("51 => [6, 2, 2]", "51 => [5, 2, 2]"),
            SOURCE.replace("51 => [6, 2, 2]", "51 => [9, 0, 0]"),
            SOURCE.replace(
                "fn stage_count() { 7 }",
                "fn stage_count() { stage_count() }",
            ),
            SOURCE.replace("fn stage_count() { 7 }", "fn stage_count() { loop {} }"),
        ] {
            assert!(Content::compile(&source).is_err());
        }
        assert!(Content::compile(&" ".repeat(32769)).is_err());
        assert!(Content::compile("import \"outside\" as file;").is_err());
    }
    #[test]
    fn authored_edits_change_tables_without_modifying_gameplay_rust() {
        let custom = Content::compile(
            &SOURCE
                .replace("3 => \"Rival\"", "3 => \"Forest Rival\"")
                .replace("51 => [6, 2, 2]", "51 => [6, 2, 3]"),
        )
        .unwrap();
        assert_eq!(custom.name(3), "Forest Rival");
        assert_eq!(
            custom
                .transition(Journey::ReportRival, 1, Event::Talk)
                .reward,
            Some((Item::TrainingSalve, 3))
        );
    }
}
