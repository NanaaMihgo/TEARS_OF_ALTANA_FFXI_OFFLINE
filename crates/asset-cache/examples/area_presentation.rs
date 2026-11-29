//! Explicit authored actor/visual bindings; no retail model association inferred.
use asset_cache::{
    area,
    area_presentation::{self, Binding, Definition, Kind},
    bundle::ExplorationBundle,
};
use std::{io::Read, path::Path};
fn id(s: &str) -> Result<u32, String> {
    if let Some(s) = s.strip_prefix("0x") {
        u32::from_str_radix(s, 16)
    } else {
        s.parse()
    }
    .map_err(|e| e.to_string())
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !matches!(args.first().map(String::as_str), Some("bake" | "check"))
        || (args[0] == "bake" && !matches!(args.len(), 5..=6))
        || (args[0] == "check" && !matches!(args.len(), 4..=5))
    {
        return Err("area_presentation bake <bundle> <area> <plan> <exclusive-private-output> [<creature-registry>] | check <bundle> <area> <presentation> [<creature-registry>]; plan rows: id bat|creature|creature:HEX_FINGERPRINT|npc-creature:HEX_FINGERPRINT|authored-book|landscape|hume|hume-alternate|hume-hostile scale yaw-radians".into());
    }
    let registry = args
        .get(if args[0] == "bake" { 5 } else { 4 })
        .map(|p| asset_cache::creature_registry::Registry::read(Path::new(p)))
        .transpose()?
        .unwrap_or_default();
    let bundle = ExplorationBundle::read(Path::new(&args[1]))?;
    let area = area::read(Path::new(&args[2]))?;
    let world = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    area.validate_scene(bundle.zone, &world)?;
    let def = if args[0] == "bake" {
        let mut b = Vec::new();
        std::fs::File::open(&args[3])
            .map_err(|e| e.to_string())?
            .take(16 * 1024 + 1)
            .read_to_end(&mut b)
            .map_err(|e| e.to_string())?;
        if b.len() > 16 * 1024 {
            return Err("Presentation plan exceeds 16 KiB.".into());
        }
        let text = std::str::from_utf8(&b).map_err(|_| "Presentation plan must be UTF-8.")?;
        let mut bindings = Vec::new();
        for line in text
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.starts_with('#'))
        {
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.len() != 4 || bindings.len() >= world_core::area::MAX_ACTORS {
                return Err("Invalid bounded presentation plan row.".into());
            }
            bindings.push(Binding {
                id: id(fields[0])?,
                kind: match fields[1] {
                    "bat" => Kind::BundledBat,
                    "creature" => Kind::BundledCreature,
                    "authored-book" => Kind::AuthoredBook,
                    "landscape" => Kind::LandscapeAnchor,
                    "hume" => Kind::BundledHume,
                    "hume-alternate" => Kind::BundledHumeAlternate,
                    "hume-hostile" => Kind::BundledHumeHostile,
                    s if s.starts_with("creature:") => Kind::RegisteredCreature,
                    s if s.starts_with("npc-creature:") => Kind::RegisteredCreatureNpc,
                    _ => return Err("Unknown explicit presentation choice.".into()),
                },
                model: match fields[1]
                    .strip_prefix("creature:")
                    .or_else(|| fields[1].strip_prefix("npc-creature:"))
                {
                    Some(hash) if hash.len() == 16 => u64::from_str_radix(hash, 16)
                        .map_err(|_| "Invalid registered creature fingerprint.")?,
                    Some(_) => {
                        return Err("Registered creature fingerprint needs 16 hex digits.".into())
                    }
                    None => 0,
                },
                scale: fields[2]
                    .parse()
                    .map_err(|_| "Invalid presentation scale.")?,
                yaw: fields[3].parse().map_err(|_| "Invalid presentation yaw.")?,
            });
        }
        let bat = if bindings
            .iter()
            .any(|b| matches!(b.kind, Kind::BundledBat | Kind::BundledCreature))
        {
            bundle
                .creature
                .as_ref()
                .ok_or("Bundle has no selected creature rig.")?
                .identity()?
        } else {
            0
        };
        let hume = if bindings.iter().any(|b| {
            matches!(
                b.kind,
                Kind::BundledHume | Kind::BundledHumeAlternate | Kind::BundledHumeHostile
            )
        }) {
            bundle.character.identity()?
        } else {
            0
        };
        Definition::new_with_hume(&area, bat, hume, bindings)?
    } else {
        area_presentation::read(Path::new(&args[3]), &area)?
    };
    def.validate_registry(
        &area,
        bundle.creature.as_ref(),
        Some(&bundle.character),
        &registry,
    )?;
    if args[0] == "bake" {
        let output = Path::new(&args[4]);
        let parent = output
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if parent.starts_with(repo)
            || parent
                .ancestors()
                .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
            || std::env::var_os("FFXI_DATA_DIR")
                .and_then(|p| std::fs::canonicalize(p).ok())
                .is_some_and(|p| parent.starts_with(p))
        {
            return Err(
                "Presentation output must be outside the repository and owned installation.".into(),
            );
        }
        area_presentation::write(output, &def)?;
    }
    println!("PASS presentation={:016x} creature={:016x} actors={} bytes={} source_reads=false; authored mapping, authored book prop, retail actor/model associations unverified",def.identity(),def.bat(),def.bindings().len(),def.encode().len());
    Ok(())
}
