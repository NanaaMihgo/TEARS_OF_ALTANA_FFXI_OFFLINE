//! Bounded, read-only census of skinned creature candidates in an owned FFXI
//! install. This reports decoded shapes/motions, not retail actor associations.
use std::{fs, path::Path};

fn main() -> Result<(), String> {
    let root = std::env::args()
        .nth(1)
        .ok_or("Usage: creature_discovery <owned-install> [relative creature directory]")?;
    let root = Path::new(&root)
        .canonicalize()
        .map_err(|e| format!("Canonicalize owned install: {e}"))?;
    let relative = std::env::args().nth(2).unwrap_or("ROM/4".into());
    let dir = root
        .join(&relative)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !dir.starts_with(&root) {
        return Err("Creature directory escaped owned install.".into());
    }
    let mut files = fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let stem = path.file_stem()?.to_str()?.parse::<u32>().ok()?;
            (path.extension()?.eq_ignore_ascii_case("dat")).then_some((stem, path))
        })
        .collect::<Vec<_>>();
    files.sort_by_key(|(slot, _)| *slot);
    println!(
        "{} candidate census; model/actor names and retail placements are not inferred",
        relative
    );
    println!("slot\tbytes\tbones\tparts\tvertices\tfaces\tbinding-kinds\tmotions\ttextures");
    for (slot, path) in files {
        let path = path.canonicalize().map_err(|e| e.to_string())?;
        if !path.starts_with(&root) {
            return Err("Creature asset escaped owned install.".into());
        }
        let size = fs::metadata(&path).map_err(|e| e.to_string())?.len();
        if !(64..=16 * 1024 * 1024).contains(&size) {
            continue;
        }
        let bytes = fs::read(&path).map_err(|e| e.to_string())?;
        let Ok(skeletons) = formats::skeleton::collect(&bytes) else {
            continue;
        };
        let Ok(parts) = formats::skinned::collect(&bytes) else {
            continue;
        };
        let Ok(motions) = formats::motion::collect(&bytes) else {
            continue;
        };
        if skeletons.len() != 1 || parts.is_empty() {
            continue;
        }
        let tags = motions
            .iter()
            .map(|m| {
                String::from_utf8_lossy(&m.tag)
                    .trim_end_matches('\0')
                    .to_owned()
            })
            .collect::<Vec<_>>();
        let mut binding_kinds = [0usize; 4];
        for part in &parts {
            for vertex in &part.vertices {
                for binding in vertex.bindings.iter().take(vertex.influence_count as usize) {
                    binding_kinds[usize::from(binding >> 14)] += 1;
                }
            }
        }
        let has = |tag: &str| {
            tags.iter()
                .filter(|candidate| candidate.as_str() == tag)
                .count()
        };
        if !["idl0", "run0", "at00", "ded0"]
            .into_iter()
            .all(|tag| has(tag) == 1)
        {
            continue;
        }
        println!(
            "{slot}\t{size}\t{}\t{}\t{}\t{}\t{:?}\t{}\t{}",
            skeletons[0].bones.len(),
            parts.len(),
            parts.iter().map(|part| part.vertices.len()).sum::<usize>(),
            parts.iter().map(|part| part.faces.len()).sum::<usize>(),
            binding_kinds,
            tags.join(","),
            formats::texture::textures(&bytes).map_or(0, |images| images.len()),
        );
    }
    Ok(())
}
