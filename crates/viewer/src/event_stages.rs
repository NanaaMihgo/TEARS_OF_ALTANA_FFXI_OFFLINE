//! Event-only stage areas (re712): areas a cutscene switches to (op 0x34)
//! that are not part of the walkable world.
//!
//! An event's area switch draws the target area's landscape with the event
//! camera (`cutscene::SwitchedScene`). The target is normally found in the
//! area catalog, but some certified scenes stage a flashback in an area the
//! catalog does not list as a place to walk to (152/44 and 242/384 switch to
//! Toraimarai Canal, area 169; 241/588 to Inner Horutoto Ruins, area 192).
//! Adding such an area to the catalog would make it a walkable world, with
//! zone lines, gating and reachability rules, and would change the world
//! catalog (and so the save's world extent).
//!
//! `FFXI_EVENT_STAGES` names a separate list instead. Its rows are drawn
//! landscapes only: a name, a baked bundle and an empty population that
//! binds the bundle's scene to its area ordinal. The list never enters the
//! area catalog, the connection graph, the journal or the save: a stage can
//! only be shown by an event that switches to it, and the player never
//! stands in it outside that event.
//!
//! Format (UTF-8, `#` comments): the header `FFXI_EVENT_STAGES_V1`, then
//! one row per stage of three tab-separated fields, for example
//! `Toraimarai Canal`, `toraimarai.bin`, `toraimarai.area`. Relative paths resolve against the list's directory.
use std::io::Read;
use std::path::{Path, PathBuf};

pub const HEADER: &str = "FFXI_EVENT_STAGES_V1";
const MAX_BYTES: u64 = 64 * 1024;
const MAX_STAGES: usize = 64;

/// One event-only stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage {
    pub name: String,
    pub ordinal: u16,
    pub bundle: PathBuf,
    pub population: PathBuf,
}

/// Read and check a stage list: every population decodes, has no actors and
/// binds its bundle's scene; names, ordinals and bundles are unique.
pub fn read(path: &Path) -> Result<Vec<Stage>, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("Open event stage list {}: {e}", path.display()))?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Event stage list exceeds 64 KiB.".into());
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| format!("Event stage list directory: {e}"))?;
    let rows = parse(&bytes, &parent)?;
    let mut stages = Vec::with_capacity(rows.len());
    let mut ordinals = std::collections::BTreeSet::new();
    for (name, bundle, population) in rows {
        let area =
            asset_cache::area::read(&population).map_err(|e| format!("Event stage {name}: {e}"))?;
        if !area.actors().is_empty() {
            return Err(format!(
                "Event stage {name} has a population; a stage is a drawn landscape only"
            ));
        }
        let scene = asset_cache::bundle::ExplorationBundle::zone_hint(&bundle)
            .map_err(|e| format!("Event stage {name}: {e}"))?;
        if scene == 0 || area.binding().scene != scene {
            return Err(format!(
                "Event stage {name}: population scene does not match the bundle identity header"
            ));
        }
        let ordinal = area.binding().area_ordinal;
        if !ordinals.insert(ordinal) {
            return Err(format!("Event stage area {ordinal} is listed twice"));
        }
        stages.push(Stage {
            name,
            ordinal,
            bundle,
            population,
        });
    }
    Ok(stages)
}

fn parse(bytes: &[u8], parent: &Path) -> Result<Vec<(String, PathBuf, PathBuf)>, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "Event stage list must be UTF-8.")?;
    let mut lines = text.lines();
    if lines.next() != Some(HEADER) {
        return Err(format!("Expected {HEADER} event stage list header."));
    }
    let mut rows = Vec::new();
    let mut names = std::collections::HashSet::new();
    let mut bundles = std::collections::HashSet::new();
    for (index, line) in lines.enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if rows.len() == MAX_STAGES {
            return Err(format!(
                "Event stage list holds at most {MAX_STAGES} stages."
            ));
        }
        let fields: Vec<_> = line.split('\t').collect();
        let [name, bundle, population] = fields[..] else {
            return Err(format!(
                "Event stage row {} needs a name, a bundle and a population.",
                index + 2
            ));
        };
        if name.trim().is_empty()
            || name.len() > 32
            || name.chars().any(char::is_control)
            || !names.insert(name.to_owned())
        {
            return Err(
                "Event stage names must be unique, nonempty and at most 32 bytes without controls."
                    .into(),
            );
        }
        let resolve = |field: &str| -> Result<PathBuf, String> {
            if field.is_empty() || field.len() > 4096 || field.chars().any(char::is_control) {
                return Err(
                    "Event stage paths must be nonempty, bounded and without controls.".into(),
                );
            }
            let path = Path::new(field);
            Ok(if path.is_absolute() {
                path.to_path_buf()
            } else {
                parent.join(path)
            })
        };
        let bundle = resolve(bundle)?;
        if !bundles.insert(bundle.clone()) {
            return Err("Event stage bundles must be unique.".into());
        }
        rows.push((name.to_owned(), bundle, resolve(population)?));
    }
    if rows.is_empty() {
        return Err("Event stage list needs at least one stage.".into());
    }
    Ok(rows)
}

/// The process's stage list from `FFXI_EVENT_STAGES` (read once). Unset: no
/// stages. A list that fails to read is reported by every lookup.
pub fn environment() -> Result<&'static [Stage], String> {
    static STAGES: std::sync::OnceLock<Result<Vec<Stage>, String>> = std::sync::OnceLock::new();
    STAGES
        .get_or_init(|| match std::env::var_os("FFXI_EVENT_STAGES") {
            None => Ok(Vec::new()),
            Some(path) => read(Path::new(&path)),
        })
        .as_ref()
        .map(Vec::as_slice)
        .map_err(|e| format!("FFXI_EVENT_STAGES: {e}"))
}

/// The stage that draws `ordinal`, if the list has one.
pub fn find(stages: &[Stage], ordinal: u16) -> Option<&Stage> {
    stages.iter().find(|s| s.ordinal == ordinal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_resolves_rows_and_refuses_malformed_lists() {
        let dir = Path::new("/stages");
        let rows = parse(
            b"FFXI_EVENT_STAGES_V1\n# event-only\nToraimarai Canal\tt.bin\tt.area\nX\t/abs/x.bin\tx.area\n",
            dir,
        )
        .unwrap();
        assert_eq!(
            rows,
            vec![
                (
                    "Toraimarai Canal".to_owned(),
                    PathBuf::from("/stages/t.bin"),
                    PathBuf::from("/stages/t.area")
                ),
                (
                    "X".to_owned(),
                    PathBuf::from("/abs/x.bin"),
                    PathBuf::from("/stages/x.area")
                ),
            ]
        );
        for bad in [
            &b"FFXI_AREAS_V1\nA\ta.bin\ta.area\n"[..],
            b"FFXI_EVENT_STAGES_V1\n",
            b"FFXI_EVENT_STAGES_V1\nA\ta.bin\n",
            b"FFXI_EVENT_STAGES_V1\nA\ta.bin\ta.area\tp.presentation\n",
            b"FFXI_EVENT_STAGES_V1\nA\ta.bin\ta.area\nA\tb.bin\tb.area\n",
            b"FFXI_EVENT_STAGES_V1\nA\ta.bin\ta.area\nB\ta.bin\tb.area\n",
            b"FFXI_EVENT_STAGES_V1\n \ta.bin\ta.area\n",
            b"FFXI_EVENT_STAGES_V1\nA\t\ta.area\n",
        ] {
            assert!(parse(bad, dir).is_err(), "{}", String::from_utf8_lossy(bad));
        }
    }

    #[test]
    fn read_binds_stages_and_refuses_populations_and_scene_mismatches() {
        use world_core::area::{Actor, Binding, Definition, Role};
        let dir = std::env::temp_dir().join(format!("event-stages-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let binding = |scene, area_ordinal| Binding {
            scene,
            area_ordinal,
            entity_slot: 1,
            entity_source: 1,
            area_source: 2,
        };
        // A bundle's 20-byte identity header (magic, version, scene).
        let header = |scene: u64| {
            let mut h = b"FFXIBAKE".to_vec();
            h.extend(1u32.to_le_bytes());
            h.extend(scene.to_le_bytes());
            h
        };
        std::fs::write(dir.join("a.bin"), header(0x1234)).unwrap();
        std::fs::write(dir.join("b.bin"), header(0x5678)).unwrap();
        std::fs::write(dir.join("c.bin"), header(0x1234)).unwrap();
        let spawn = glam::Vec3::new(0., 1., 0.);
        let write = |name: &str, d: Definition| asset_cache::area::write(&dir.join(name), &d);
        write(
            "a.area",
            Definition::new_with_spawn(binding(0x1234, 169), vec![], spawn).unwrap(),
        )
        .unwrap();
        write(
            "b.area",
            Definition::new_with_spawn(binding(0x5678, 192), vec![], spawn).unwrap(),
        )
        .unwrap();
        let actor = Actor {
            id: 0x0100_0001,
            source_row: 1,
            name: "Someone".into(),
            home: spawn,
            radius: 0.4,
            height: 1.8,
            role: Role::Interactable,
        };
        write(
            "p.area",
            Definition::new(binding(0x5678, 192), vec![actor]).unwrap(),
        )
        .unwrap();
        let list = dir.join("stages.list");
        let check = |text: &str| {
            std::fs::write(&list, format!("{HEADER}\n{text}")).unwrap();
            read(&list)
        };
        let stages = check("Canal\ta.bin\ta.area\nRuins\tb.bin\tb.area\n").unwrap();
        assert_eq!(
            stages
                .iter()
                .map(|s| (s.name.as_str(), s.ordinal))
                .collect::<Vec<_>>(),
            [("Canal", 169), ("Ruins", 192)]
        );
        assert_eq!(stages[0].bundle, dir.canonicalize().unwrap().join("a.bin"));
        assert_eq!(find(&stages, 192).unwrap().name, "Ruins");
        assert!(find(&stages, 151).is_none());
        // The population must bind the bundle's own scene.
        let error = check("Canal\ta.bin\tb.area\n").unwrap_err();
        assert!(error.contains("scene"), "{error}");
        // A stage carries no population.
        let error = check("Ruins\tb.bin\tp.area\n").unwrap_err();
        assert!(error.contains("population"), "{error}");
        // One stage per area.
        let error = check("Canal\ta.bin\ta.area\nAgain\tc.bin\ta.area\n").unwrap_err();
        assert!(error.contains("twice"), "{error}");
        // Missing files are refused.
        assert!(check("Canal\tnone.bin\ta.area\n").is_err());
        assert!(check("Canal\ta.bin\tnone.area\n").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
