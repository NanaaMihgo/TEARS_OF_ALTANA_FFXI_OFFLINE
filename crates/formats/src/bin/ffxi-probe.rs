//! `ffxi-probe`: research CLI (developer tool, not shipped engine code).
//!
//! Subcommands (read-only, operate on the user's own install):
//!   ffxi-probe zone-materials <literal.DAT> <calibration.DAT> <zone.DAT> [--ray x y z dx dy dz]
//!     placed flags + image alpha census, or ray hits in engine coordinates
//!   ffxi-probe textures <path.DAT> [dir]  list A1 textures / export RGBA PAM
//!   ffxi-probe general-item <FFXIDIR> <item ID0..4095>  checked localized general-item text
//!   ffxi-probe weapon <English table> <Japanese table> <item ID>  cross-check owned weapon
//!   ffxi-probe weapon-jobs <FFXIDIR> <item ID>  infer masks using checked owned job names
//!   ffxi-probe hand-to-hand <English table> <Japanese table> <item ID>  cross-check additive stats
//!   ffxi-probe hand-to-hand-jobs <FFXIDIR> <item ID>  additive stats + inferred job masks
//!   ffxi-probe spell-catalog <FFXIDIR> <row>  join observed numeric/name/description resources
//!   ffxi-probe weapon-skill-catalog <FFXIDIR> <row>  owned text/rotation hypotheses
//!   ffxi-probe spell-records <path.DAT> <row>  inspect numeric rotation hypotheses
//!   ffxi-probe messages <path.DAT> [row]  bounded message envelope / raw row
//!   ffxi-probe entity-names <FFXIDIR> <slot> [name]  raw IDs/names + inferred area
//!   ffxi-probe entity-id <FFXIDIR> <slot> <id>  retain all ID/name candidates
//!   ffxi-probe catalog <FFXIDIR>            validate file.txt against disk
//!   ffxi-probe chunks  <path.DAT> [n]       dump 4-aligned 4CC-like records
//!   ffxi-probe walk    <path.DAT> [n]       follow the observed chunk regions
//!   ffxi-probe zone    <path.DAT> [n]       list top-level zone sections
//!   ffxi-probe coll    <path.DAT>           dump the coll collision mesh
//!   ffxi-probe zone-obj <path.DAT>          export zone triangle meshes as Wavefront OBJ
//!   ffxi-probe model   <path.DAT> [n]       list d_da RID placements + SeSe events
//!   ffxi-probe families <FFXIDIR> [n]       asset-family census (largest n)
//!   ffxi-probe part    <path.DAT>           index a body-part file + attachments
//!   ffxi-probe skeleton <path.DAT>         inspect typed bone tables
//!   ffxi-probe motion <path.DAT>           inspect typed motion tracks
//!   ffxi-probe character <path.DAT>        inspect typed skinned meshes
//!   ffxi-probe gear-materials <path.DAT>...  census of skinned-mesh material blocks
//!   ffxi-probe decode-geometry <literal-reference.DAT> <zone.DAT>  calibrated meshes + placements
//!   ffxi-probe geometry <path.DAT> [n]      dump nested MMB vertex/triangle counts
//!   ffxi-probe mzb     <path.DAT> [n]       decode MZB landscape object placements
//!   ffxi-probe world-obj <path.DAT> [max]   export placed world geometry as Wavefront OBJ
//!   ffxi-probe terrain-obj <path.DAT>       export MZB terrain meshes as Wavefront OBJ
//!   ffxi-probe world-stats <path.DAT>       model/placement match statistics

use std::collections::BTreeMap;
use std::path::Path;

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("usable-item") => {
            let root = args
                .next()
                .expect("usable-item <FFXIDIR> <item ID4096..8191>");
            let id = args
                .next()
                .expect("item ID")
                .parse()
                .expect("numeric item ID");
            assert!(args.next().is_none(), "unexpected usable-item argument");
            let r = formats::usable_item::UsableItemRecord::read_owned(Path::new(&root), id)
                .expect("bounded localized usable-item record");
            println!(
                "item={} name={} singular={} plural={}",
                r.item_id,
                r.name_bytes.escape_ascii(),
                r.singular_bytes.escape_ascii(),
                r.plural_bytes.escape_ascii()
            );
            println!(
                "description={} JP_name={} JP_description={}",
                r.description_bytes.escape_ascii(),
                r.japanese_name_bytes.escape_ascii(),
                r.japanese_description_bytes.escape_ascii()
            );
            println!(
                "metadata_raw={:02x?} grammar_raw={}; gameplay/stack/prices remain unverified",
                r.metadata, r.grammar_raw
            );
        }
        Some("general-item") => {
            let root = args
                .next()
                .expect("general-item <FFXIDIR> <item ID0..4095>");
            let item = args
                .next()
                .expect("item ID")
                .parse()
                .expect("numeric item ID");
            assert!(args.next().is_none(), "unexpected general-item argument");
            let r = formats::general_item::GeneralItemRecord::read_owned(Path::new(&root), item)
                .expect("bounded localized general-item record");
            println!(
                "item={} name={} singular={} plural={}",
                r.item_id,
                r.name_bytes.escape_ascii(),
                r.singular_bytes.escape_ascii(),
                r.plural_bytes.escape_ascii()
            );
            println!("description={}", r.description_bytes.escape_ascii());
            println!(
                "JP name={} description={}",
                r.japanese_name_bytes.escape_ascii(),
                r.japanese_description_bytes.escape_ascii()
            );
            println!("metadata_raw={:02x?} grammar_raw={}; flags/prices/stack/icon/drop rules remain unverified", r.metadata, r.grammar_raw);
        }
        Some(command @ ("entity-names" | "entity-id")) => {
            use formats::entity_names::{
                AreaNames, EntityNames, AREA_MAX_BYTES, AREA_NAME_SLOT, MAX_BYTES,
            };
            use std::io::Read;
            let root = args
                .next()
                .expect("entity-names|entity-id <FFXIDIR> <slot> [name|id]");
            let root = Path::new(&root);
            let slot: usize = args
                .next()
                .expect("entity-name logical slot")
                .parse()
                .expect("numeric slot");
            let selector = args.next();
            assert!(args.next().is_none(), "unexpected entity-name argument");
            let tables = formats::ftable::FileTables::open(root).expect("owned file tables");
            let read = |slot, bound: usize| {
                let path = formats::ftable::FileTables::path_for(
                    root,
                    &tables.resolve(slot).expect("owned resource slot"),
                );
                let mut bytes = Vec::new();
                std::fs::File::open(&path)
                    .expect("open owned name resource")
                    .take((bound + 1) as u64)
                    .read_to_end(&mut bytes)
                    .expect("read bounded name resource");
                assert!(
                    bytes.len() <= bound,
                    "name resource exceeds calibrated bound"
                );
                (path, bytes)
            };
            let (area_path, area_bytes) = read(AREA_NAME_SLOT, AREA_MAX_BYTES);
            let areas = AreaNames::decode(&area_bytes).expect("checked area-name rows/order");
            let (entity_path, entity_bytes) = read(slot, MAX_BYTES);
            let names = EntityNames::decode(&entity_bytes).expect("bounded entity-name rows");
            println!("area-name resource: {}", area_path.display());
            println!(
                "entity-name resource: {} (slot {slot}; {} rows including sentinel)",
                entity_path.display(),
                names.rows().len()
            );
            if let Some(area) = names.inferred_area(&areas) {
                println!(
                    "inferred area row {}: {} (group/row association, not a geometry DAT)",
                    area.ordinal,
                    String::from_utf8_lossy(area.name_bytes)
                );
            } else {
                println!(
                    "inferred area: unresolved; nonzero groups={:x?}",
                    names.nonzero_groups()
                );
            }
            let selected: Vec<_> = if command == "entity-id" {
                let value = selector.expect("entity-id requires a numeric ID");
                let id = if let Some(hex) = value.strip_prefix("0x") {
                    u32::from_str_radix(hex, 16).expect("hex entity ID")
                } else {
                    value.parse().expect("decimal entity ID")
                };
                names.candidates(id).collect()
            } else {
                names
                    .rows()
                    .iter()
                    .filter(|r| {
                        r.row != 0
                            && selector
                                .as_ref()
                                .is_none_or(|name| r.name_bytes == name.as_bytes())
                    })
                    .collect()
            };
            println!(
                "{} matching rows; first 32 below; duplicate and ID-zero rows retained",
                selected.len()
            );
            for row in selected.iter().take(32) {
                println!(
                    "row {} id={:#010x} name={:?}",
                    row.row,
                    row.id,
                    String::from_utf8_lossy(row.name_bytes)
                );
            }
            println!("Entity types, placements, models, stats, spawn rules and behavior remain undecoded.");
        }
        Some(command @ ("weapon" | "weapon-jobs" | "hand-to-hand" | "hand-to-hand-jobs")) => {
            use std::io::{Read, Seek, SeekFrom};
            let first = args
                .next()
                .expect("weapon|hand-to-hand <English table> <Japanese table> <item ID> | weapon-jobs|hand-to-hand-jobs <FFXIDIR> <item ID>");
            let (en, jp, jobs) = if command.ends_with("-jobs") {
                let root = Path::new(&first);
                let tables = formats::ftable::FileTables::open(root).expect("owned slot tables");
                let path = |slot| {
                    formats::ftable::FileTables::path_for(
                        root,
                        &tables.resolve(slot).expect("owned resource slot"),
                    )
                };
                let job_path = path(55467);
                let mut bytes = Vec::new();
                std::fs::File::open(&job_path)
                    .expect("open owned job-name resource")
                    .take(4097)
                    .read_to_end(&mut bytes)
                    .expect("read bounded job-name resource");
                let jobs = formats::job_names::JobNames::decode(&bytes)
                    .expect("check independent owned job-name rows/order");
                println!("job-name resource: {}", job_path.display());
                (path(75), path(6), Some(jobs))
            } else {
                (
                    first.into(),
                    args.next().expect("Japanese table").into(),
                    None,
                )
            };
            let item: u32 = args
                .next()
                .expect("item ID")
                .parse()
                .expect("numeric item ID");
            assert!(
                (16384..23040).contains(&item),
                "observed weapon record range"
            );
            assert!(args.next().is_none(), "unexpected weapon argument");
            let read = |path| {
                let mut f = std::fs::File::open(path).expect("open owned weapon table");
                assert_eq!(
                    f.metadata().unwrap().len(),
                    6656 * formats::weapon::RECORD_SIZE as u64,
                    "observed weapon table extent"
                );
                f.seek(SeekFrom::Start(
                    u64::from(item - 16384) * formats::weapon::RECORD_SIZE as u64,
                ))
                .expect("seek weapon record");
                let mut b = vec![0; formats::weapon::RECORD_SIZE];
                f.read_exact(&mut b).expect("read bounded weapon record");
                b
            };
            let english = read(en);
            let japanese = read(jp);
            let (level, slots, races, jobs_raw, family) = if command.starts_with("hand-to-hand") {
                let record =
                    formats::weapon::HandToHandRecord::decode_pair(&english, &japanese, item)
                        .expect("cross-check owned localized hand-to-hand additions");
                println!(
                    "item={} name={} damage_bonus={} delay_bonus={} raw_damage={} raw_delay={}",
                    record.item_id,
                    String::from_utf8_lossy(&record.name_bytes),
                    record.damage_bonus,
                    record.delay_bonus,
                    record.damage_raw,
                    record.delay_raw
                );
                println!(
                    "Storage offsets3/240 are not unarmed combat formulas or attack-cycle proof."
                );
                (
                    record.level_raw,
                    record.slots_raw,
                    record.races_raw,
                    record.jobs_raw,
                    record.family_raw,
                )
            } else {
                let record = formats::weapon::WeaponRecord::decode_pair(&english, &japanese, item)
                    .expect("cross-check owned localized weapon metadata/stats");
                println!(
                    "item={} name={} damage={} client_delay={}",
                    record.item_id,
                    String::from_utf8_lossy(&record.name_bytes),
                    record.damage,
                    record.delay
                );
                (
                    record.level_raw,
                    record.slots_raw,
                    record.races_raw,
                    record.jobs_raw,
                    record.family_raw,
                )
            };
            println!("raw level={level} slots={slots:#x} races={races:#x} jobs={jobs_raw:#x} family={family} (equip semantics unverified)");
            if let Some(jobs) = jobs {
                let inferred = jobs
                    .infer_weapon_jobs(jobs_raw)
                    .expect("mask contains only observed job bits1..22");
                println!(
                    "Inferred job bits from owned name ordinals; not current-server equip proof:"
                );
                for job in inferred {
                    println!(
                        "bit{} {}{}",
                        job.ordinal,
                        String::from_utf8_lossy(job.name_bytes),
                        if job.ordinal <= 6 {
                            " (initial job)"
                        } else {
                            ""
                        }
                    );
                }
            }
        }
        Some("spell-catalog") => {
            let root = args.next().expect("spell-catalog <FFXIDIR> <row>");
            let index: usize = args.next().expect("row").parse().expect("numeric row");
            assert!(args.next().is_none(), "unexpected catalog argument");
            let root = Path::new(&root);
            let tables = formats::ftable::FileTables::open(root).expect("read owned slot tables");
            let load = |slot| {
                use std::io::Read;
                let path = formats::ftable::FileTables::path_for(
                    root,
                    &tables.resolve(slot).expect("owned slot"),
                );
                let mut bytes = Vec::new();
                std::fs::File::open(path)
                    .expect("open resource")
                    .take(1024 * 1024 + 1)
                    .read_to_end(&mut bytes)
                    .expect("read bounded resource");
                assert!(
                    bytes.len() <= 1024 * 1024,
                    "resource exceeds observed catalog bound"
                );
                bytes
            };
            let catalog = formats::spell_catalog::decode(&load(11), &load(55702), &load(55734))
                .expect("join observed spell resources");
            let entry = catalog.get(index).expect("row in numeric catalog range");
            println!("{} joined resources; row {}", catalog.len(), entry.id);
            println!("name bytes: {}", entry.name_bytes.escape_ascii());
            println!(
                "description bytes: {}",
                entry.description_bytes.escape_ascii()
            );
            println!("normalized prefix: {:02x?}", entry.numeric.prefix);
            if matches!(entry.id, 1 | 159) {
                use std::io::{Read, Seek, SeekFrom};
                let item = if entry.id == 1 { 4609u32 } else { 4767 };
                let path = formats::ftable::FileTables::path_for(
                    root,
                    &tables.resolve(5).expect("owned item slot"),
                );
                let mut file = std::fs::File::open(path).expect("open scroll table");
                assert!(
                    file.metadata().expect("item size").len() <= 16 * 1024 * 1024,
                    "item table exceeds observed bound"
                );
                file.seek(SeekFrom::Start(
                    u64::from(item - 4096) * formats::scroll::RECORD_SIZE as u64,
                ))
                .expect("seek scroll record");
                let mut bytes = vec![0; formats::scroll::RECORD_SIZE];
                file.read_exact(&mut bytes)
                    .expect("read bounded scroll record");
                let scroll = formats::scroll::ScrollRecord::decode(&bytes, item)
                    .expect("decode starter scroll");
                let levels = formats::scroll::starter_initial_levels(entry, &scroll)
                    .expect("cross-check scroll and spell eligibility");
                println!(
                    "owned scroll item {} -> spell {}",
                    scroll.item_id, scroll.spell_id
                );
                println!("verified initial-job levels (WAR/MNK/WHM/BLM/RDM/THF): {levels:?}");
            }
            if let Some(timing) = formats::spell_timing::client_elemental(entry) {
                println!("owned client timing (not current server rules): {timing:?}");
                if let Some(revised) = formats::spell_timing::july_2013_tier_one(entry.id) {
                    println!("documented July2013 tier-I revision: {revised:?}");
                    println!("source: {}", formats::spell_timing::JULY_2013_SOURCE);
                }
            }
        }
        Some("weapon-skill-catalog") => {
            let root = args.next().expect("weapon-skill-catalog <FFXIDIR> <row>");
            let index: usize = args.next().expect("row").parse().expect("numeric row");
            assert!(args.next().is_none(), "unexpected weapon skill argument");
            let root = Path::new(&root);
            let tables = formats::ftable::FileTables::open(root).expect("read owned slot tables");
            let load = |slot| {
                use std::io::Read;
                let path = formats::ftable::FileTables::path_for(
                    root,
                    &tables.resolve(slot).expect("owned resource slot"),
                );
                let mut bytes = Vec::new();
                std::fs::File::open(path)
                    .expect("read resource")
                    .take(2 * 1024 * 1024 + 1)
                    .read_to_end(&mut bytes)
                    .expect("bounded resource read");
                bytes
            };
            use formats::weapon_skill_catalog as catalog;
            let rows = catalog::decode(
                &load(catalog::NUMERIC_SLOT),
                &load(catalog::NAME_SLOT),
                &load(catalog::DESCRIPTION_SLOT),
            )
            .expect("decode observed weapon skill resources");
            let row = rows.get(index).expect("weapon skill row0..255");
            println!(
                "resource ordinal {}: {}",
                row.id,
                row.name_bytes.escape_ascii()
            );
            println!(
                "description bytes: {}",
                row.description_bytes.escape_ascii()
            );
            println!(
                "{} leading-ID rotation hypotheses; no numeric gameplay meanings inferred",
                row.numeric_candidates.len()
            );
            for candidate in &row.numeric_candidates {
                println!(
                    "rotate-right {}: {:02x?}",
                    candidate.rotate_right, candidate.prefix
                );
            }
        }
        Some("spell-records") => {
            let path = args.next().expect("spell-records <DAT> <row>");
            let index: usize = args.next().expect("row").parse().expect("numeric row");
            assert!(args.next().is_none(), "unexpected numeric-record argument");
            let bytes = std::fs::read(path).expect("read numeric records");
            let records = formats::spell_records::SpellRecords::inspect(&bytes)
                .expect("inspect numeric record shape");
            let candidates = records.candidates(index).expect("row in range");
            println!(
                "{} records, row {index}, {} rotation hypotheses",
                records.len(),
                candidates.len()
            );
            for candidate in candidates {
                println!(
                    "rotate-right {}: {:02x?}",
                    candidate.rotate_right, candidate.prefix
                );
            }
        }
        Some("messages") => {
            let path = args.next().expect("messages <DAT> [row]");
            let bytes = std::fs::read(path).expect("read message table");
            let table =
                formats::message::MessageTable::decode(&bytes).expect("decode message envelope");
            println!(
                "{} rows, inverted={}, fixed={:?}",
                table.len(),
                table.inverted,
                table.fixed_row_size
            );
            if let Some(index) = args.next() {
                let row = table
                    .row(index.parse().expect("numeric row"))
                    .expect("row in range");
                println!("raw row: {row:02x?}");
                if let Some(text) = table.single_string_bytes(index.parse().unwrap()) {
                    println!("single string bytes: {}", text.escape_ascii());
                }
            }
            assert!(args.next().is_none(), "unexpected message argument");
        }
        Some("zone-materials") => {
            let literal = args
                .next()
                .expect("zone-materials <literal.DAT> <calibration.DAT> <zone.DAT>");
            let calibration = args.next().expect("calibration path");
            let selected = args.next().expect("selected zone path");
            let ray = args.next().map(|option| {
                assert_eq!(
                    option, "--ray",
                    "expected --ray x y z dx dy dz in engine coordinates"
                );
                let values: [f32; 6] = std::array::from_fn(|_| {
                    args.next()
                        .expect("ray needs six values")
                        .parse()
                        .expect("numeric ray value")
                });
                assert!(
                    values.iter().all(|v| v.is_finite())
                        && values[3..].iter().map(|v| v * v).sum::<f32>() > 1e-12,
                    "ray must be finite and nonzero"
                );
                (
                    [values[0], values[1], values[2]],
                    [values[3], values[4], values[5]],
                )
            });
            assert!(args.next().is_none(), "unexpected material census argument");
            zone_materials(&literal, &calibration, &selected, ray);
        }
        Some("decode-geometry") => {
            let reference = std::fs::read(
                args.next()
                    .expect("decode-geometry <literal-reference.DAT> <zone.DAT>"),
            )
            .expect("read reference");
            let bytes = std::fs::read(args.next().expect("zone path")).expect("read zone");
            let decoder = formats::mmb_encoded::Decoder::from_containers(&reference, &bytes)
                .expect("learn owned cycle");
            let records = formats::rom::walk_chunks(&bytes).expect("walk zone");
            let models = decoder.collect(&bytes, &records).expect("decode geometry");
            println!("{} decoded meshes", models.len());
            for (offset, tag, m) in &models {
                println!(
                    "@ {offset:#x} {:?} {:?}: {} pieces",
                    String::from_utf8_lossy(tag),
                    String::from_utf8_lossy(&m.model_name),
                    m.pieces.len()
                );
            }
            let world = formats::landscape::assemble_with_models(
                &bytes,
                &records,
                models.into_iter().map(|(_, _, m)| m).collect(),
            )
            .expect("assemble placements");
            println!(
                "{} placements, {} unmatched, {} placed triangles",
                world.placements.len(),
                world.unmatched,
                world.triangle_count()
            );
        }
        Some("character") => {
            let file = args.next().expect("usage: character <path.DAT>");
            let bytes = std::fs::read(file).expect("read character asset");
            let meshes = formats::skinned::collect(&bytes).expect("decode character meshes");
            println!("{} character mesh records", meshes.len());
            for m in meshes {
                let textures: std::collections::BTreeSet<_> =
                    m.faces.iter().filter_map(|f| f.texture).collect();
                println!(
                    "{} @ {:#x}: {} vertices, {} triangles, palette {:?}, {} trailing bytes",
                    String::from_utf8_lossy(&m.tag),
                    m.record_offset,
                    m.vertices.len(),
                    m.faces.len(),
                    m.bone_palette,
                    m.trailing_bytes
                );
                for texture in textures {
                    println!("  texture {:?}", String::from_utf8_lossy(&texture));
                }
            }
        }
        Some("gear-materials") => {
            // re829: one line per distinct 0x8010 material block per mesh:
            // the colour word, display byte (+13), environment word (+14),
            // light scale (+16), strength (+36) and reflection value (+40).
            for file in args.by_ref() {
                let bytes = std::fs::read(&file).expect("read character asset");
                let meshes = match formats::skinned::collect(&bytes) {
                    Ok(meshes) => meshes,
                    Err(e) => {
                        eprintln!("{file}\t{e}");
                        continue;
                    }
                };
                for m in meshes {
                    let mut seen = std::collections::BTreeMap::new();
                    for f in &m.faces {
                        if let Some(mat) = f.material {
                            *seen.entry(mat).or_insert(0usize) += 1;
                        }
                    }
                    for (mat, faces) in seen {
                        let f = |o: usize| f32::from_le_bytes(mat[o..o + 4].try_into().unwrap());
                        println!(
                            "{file}\t{}\tfaces={faces}\tcolour={:08x}\tdisplay={}\tenv={}\tlight={}\tstrength={}\treflect={}\traw={}",
                            String::from_utf8_lossy(&m.tag),
                            u32::from_le_bytes(mat[0..4].try_into().unwrap()),
                            mat[13],
                            u16::from_le_bytes(mat[14..16].try_into().unwrap()),
                            f(16),
                            f(36),
                            f(40),
                            mat.iter().map(|b| format!("{b:02x}")).collect::<String>()
                        );
                    }
                }
            }
        }
        Some("motion") => {
            let file = args.next().expect("usage: motion <path.DAT>");
            let bytes = std::fs::read(file).expect("read motion asset");
            let motions = formats::motion::collect(&bytes).expect("decode motion");
            println!("{} motion records", motions.len());
            for m in motions {
                let samples: usize = m
                    .bones
                    .iter()
                    .flat_map(|b| b.rotation.iter().chain(&b.translation).chain(&b.scale))
                    .map(|t| t.samples.len())
                    .sum();
                println!(
                    "{} @ {:#x}: {} bones, {} frames, timing {}, {} samples",
                    String::from_utf8_lossy(&m.tag),
                    m.record_offset,
                    m.bones.len(),
                    m.frame_count,
                    m.timing,
                    samples
                );
            }
        }
        Some("skeleton") => {
            let file = args.next().expect("usage: skeleton <path.DAT>");
            let bytes = std::fs::read(file).expect("read skeleton asset");
            let skeletons = formats::skeleton::collect(&bytes).expect("decode skeleton");
            println!("{} skeleton records", skeletons.len());
            for s in skeletons {
                println!(
                    "{} @ {:#x}: {} bones, header {}, {} opaque tail bytes",
                    String::from_utf8_lossy(&s.tag),
                    s.record_offset,
                    s.bones.len(),
                    s.header_word,
                    s.opaque_tail_len
                );
                for (i, b) in s.bones.iter().enumerate() {
                    println!(
                        "{i:3} parent={:3} flags={:#04x} rotation={:?} translation={:?}",
                        b.parent, b.flags, b.rotation, b.translation
                    );
                }
            }
        }
        Some("geometry-records") => {
            let file = args.next().expect("usage: geometry-records <path.DAT>");
            geometry_records(&file);
        }
        Some("textures") => {
            let file = args
                .next()
                .expect("usage: textures <path.DAT> [output-dir]");
            textures(&file, args.next().as_deref());
        }
        Some("catalog") => catalog(args.next().expect("usage: catalog <FFXIDIR>")),
        Some("slots") => {
            let dir = args
                .next()
                .expect("usage: slots <FFXIDIR> <class | range a b>");
            let mode = args.next().unwrap_or_else(|| "class".into());
            slots(dir, mode, args.next(), args.next())
        }
        Some("chunks") => {
            let file = args.next().expect("usage: chunks <path.DAT> [n]");
            let n = args.next().and_then(|s| s.parse().ok()).unwrap_or(24usize);
            chunks(&file, n);
        }
        Some("walk") => {
            let file = args.next().expect("usage: walk <path.DAT> [n]");
            let n = args
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(usize::MAX);
            walk(&file, n);
        }
        Some("zone") => {
            let file = args.next().expect("usage: zone <path.DAT> [n]");
            let n = args.next().and_then(|s| s.parse().ok()).unwrap_or(32usize);
            zone(&file, n);
        }
        Some("model") => {
            let file = args.next().expect("usage: model <path.DAT> [n]");
            let n = args.next().and_then(|s| s.parse().ok()).unwrap_or(16usize);
            model(&file, n);
        }
        Some("coll") => coll(&args.next().expect("usage: coll <path.DAT>")),
        Some("zone-obj") => zone_obj(&args.next().expect("usage: zone-obj <path.DAT>")),
        Some("geometry") => {
            let file = args.next().expect("usage: geometry <path.DAT> [n]");
            let n = args.next().and_then(|s| s.parse().ok()).unwrap_or(12usize);
            geometry(&file, n);
        }
        Some("mzb") => {
            let file = args.next().expect("usage: mzb <path.DAT> [n]");
            let n = args.next().and_then(|s| s.parse().ok()).unwrap_or(12usize);
            mzb(&file, n);
        }
        Some("world-obj") => {
            let file = args.next().expect("usage: world-obj <path.DAT> [max]");
            let n = args
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(usize::MAX);
            world_obj(&file, n);
        }
        Some("terrain-obj") => terrain_obj(&args.next().expect("usage: terrain-obj <path.DAT>")),
        Some("world-stats") => world_stats(&args.next().expect("usage: world-stats <path.DAT>")),
        Some("part") => part(&args.next().expect("usage: part <path.DAT>")),
        Some("families") => {
            let dir = args.next().expect("usage: families <FFXIDIR> [n]");
            let n = args.next().and_then(|s| s.parse().ok()).unwrap_or(40usize);
            families(&dir, n);
        }
        other => {
            eprintln!(
                "unknown subcommand {other:?}\nusage: ffxi-probe <catalog|slots|general-item|entity-names|entity-id|chunks|walk|zone|coll|zone-obj|model|part|families|geometry|mzb|world-obj|terrain-obj|world-stats|zone-materials|textures|geometry-records|decode-geometry|skeleton|motion|character> ...\n\
                 slots modes: range <a> <b> | class"
            );
            std::process::exit(2);
        }
    }
}

/// Read-only placed-material census; this reports observed values, not retail flags.
fn zone_materials(
    literal: &str,
    calibration: &str,
    selected: &str,
    ray: Option<([f32; 3], [f32; 3])>,
) {
    let bytes = std::fs::read(selected).expect("read selected zone");
    let records = formats::rom::walk_chunks(&bytes).expect("walk selected zone");
    let models = if formats::mmb::encoded_records(&bytes, &records)
        .expect("index geometry")
        .is_empty()
    {
        formats::mmb::collect_from_container(&bytes, &records).expect("literal geometry")
    } else {
        formats::mmb_encoded::Decoder::from_containers(
            &std::fs::read(literal).expect("read literal calibration"),
            &std::fs::read(calibration).expect("read encoded calibration"),
        )
        .expect("learn calibration")
        .collect(&bytes, &records)
        .expect("decode selected geometry")
    };
    let world = formats::landscape::assemble_with_models(
        &bytes,
        &records,
        models.into_iter().map(|(_, _, m)| m).collect(),
    )
    .expect("assemble selected placements");
    let mut counts = BTreeMap::<([u8; 16], u16), usize>::new();
    for placement in &world.placements {
        for model in world.models[placement.model]
            .pieces
            .iter()
            .flat_map(|p| &p.models)
        {
            *counts.entry((model.texture_name, model.blend)).or_default() +=
                model.triangles().len();
        }
    }
    let textures = formats::texture::textures(&bytes).expect("read exact texture ids");
    if let Some((origin, direction)) = ray {
        let mut hits = Vec::new();
        for (placement_index, placement) in world.placements.iter().enumerate() {
            let geometry = &world.models[placement.model];
            for model in geometry.pieces.iter().flat_map(|p| &p.models) {
                for tri in model.triangles() {
                    let vertices = tri.map(|i| &model.vertices[i as usize]);
                    let points = vertices.map(|v| {
                        let p = placement.object.transform_point(v.position);
                        [p[0], -p[1], p[2]]
                    });
                    if let Some((distance, u, v)) = ray_triangle(origin, direction, points) {
                        let uv: [f32; 2] = std::array::from_fn(|axis| {
                            vertices[0].uv[axis] * (1. - u - v)
                                + vertices[1].uv[axis] * u
                                + vertices[2].uv[axis] * v
                        });
                        hits.push((
                            distance,
                            placement_index,
                            geometry.model_name,
                            model.texture_name,
                            model.blend,
                            uv,
                        ));
                    }
                }
            }
        }
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (t, placement, model, image, blend, uv) in hits.into_iter().take(12) {
            let sample = textures
                .iter()
                .find(|texture| texture.name == image)
                .map(|texture| {
                    let x = (uv[0].rem_euclid(1.) * texture.width as f32) as usize;
                    let y = (uv[1].rem_euclid(1.) * texture.height as f32) as usize;
                    let pixels = texture.decode_rgba();
                    pixels[(y.min(texture.height as usize - 1) * texture.width as usize
                        + x.min(texture.width as usize - 1))
                        * 4..][..4]
                        .to_vec()
                });
            println!("ray_hit parameter={t:.6} placement={placement} model={:?} image={:?} blend={blend:#06x} uv={uv:?} top_level_nearest_rgba={sample:?}",String::from_utf8_lossy(&model),String::from_utf8_lossy(&image));
        }
        return;
    }
    println!(
        "placed_triangles={} unmatched={}",
        world.triangle_count(),
        world.unmatched
    );
    for ((name, blend), triangles) in counts {
        let alpha = textures
            .iter()
            .find(|t| t.name == name)
            .map(|t| {
                let pixels = t.decode_rgba();
                let mut histogram = BTreeMap::<u8, usize>::new();
                for p in pixels.as_chunks::<4>().0 {
                    *histogram.entry(p[3]).or_default() += 1;
                }
                format!(
                    "{}x{} {:?} alpha={histogram:?}",
                    t.width, t.height, t.compression
                )
            })
            .unwrap_or_else(|| "missing image".into());
        println!(
            "{:?} blend={blend:#06x} triangles={triangles} {alpha}",
            String::from_utf8_lossy(&name)
        );
    }
}
fn ray_triangle(
    origin: [f32; 3],
    direction: [f32; 3],
    points: [[f32; 3]; 3],
) -> Option<(f32, f32, f32)> {
    let sub = |a: [f32; 3], b: [f32; 3]| std::array::from_fn::<_, 3, _>(|i| a[i] - b[i]);
    let dot = |a: [f32; 3], b: [f32; 3]| a.into_iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let edge1 = sub(points[1], points[0]);
    let edge2 = sub(points[2], points[0]);
    let p = cross(direction, edge2);
    let determinant = dot(edge1, p);
    if determinant.abs() < 1e-8 {
        return None;
    }
    let relative = sub(origin, points[0]);
    let u = dot(relative, p) / determinant;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross(relative, edge1);
    let v = dot(direction, q) / determinant;
    if v < 0. || u + v > 1. {
        return None;
    }
    let distance = dot(edge2, q) / determinant;
    (distance >= 0.).then_some((distance, u, v))
}

fn bounds_of<'a>(points: impl Iterator<Item = &'a [f32; 3]>) -> [[f32; 3]; 2] {
    points.fold(
        [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]],
        |mut acc, p| {
            for (axis, value) in p.iter().enumerate() {
                acc[0][axis] = acc[0][axis].min(*value);
                acc[1][axis] = acc[1][axis].max(*value);
            }
            acc
        },
    )
}

fn catalog(dir: String) {
    let root = Path::new(&dir);
    let text = std::fs::read_to_string(root.join("file.txt"))
        .expect("could not read file.txt — point at the 'FINAL FANTASY XI' folder");
    let entries = formats::filetxt::parse(&text).expect("file.txt parse failed");

    let mut per_dir: BTreeMap<String, (u64, u64)> = BTreeMap::new(); // (count, bytes)
    let mut missing = 0u64;
    let mut mismatch = 0u64;
    let mut total = 0u64;
    for e in &entries {
        let key = e.path.split('/').next().unwrap_or("").to_string();
        let v = per_dir.entry(key).or_insert((0, 0));
        v.0 += 1;
        v.1 += e.size;
        total += e.size;
        match std::fs::metadata(root.join(e.path)) {
            Ok(md) if md.len() == e.size => {}
            Ok(_) => mismatch += 1,
            Err(_) => missing += 1,
        }
    }
    println!(
        "entries: {}   declared bytes: {:.2} GiB",
        entries.len(),
        total as f64 / (1u64 << 30) as f64
    );
    println!("missing-on-disk: {missing}   size-mismatch: {mismatch}");
    println!("by top dir (count / GiB), largest first:");
    let mut rows: Vec<_> = per_dir.iter().collect();
    rows.sort_by_key(|(_, (_, b))| *b);
    for (d, (c, b)) in rows.iter().rev().take(16) {
        println!("  {d:<12} {c:>6}  {:>8.2}", *b as f64 / (1u64 << 30) as f64);
    }
}

fn slots(dir: String, mode: String, a: Option<String>, b: Option<String>) {
    use formats::ftable::FileTables;
    let root = std::path::Path::new(&dir);
    let ft = FileTables::open(root).expect("open file tables");
    let inv = ft.inventory();
    match mode.as_str() {
        "range" => {
            let lo: usize = a.expect("range low").parse().unwrap();
            let hi: usize = b.expect("range high").parse().unwrap();
            for (slot, r) in inv.iter().filter(|(s, _)| *s >= lo && *s < hi) {
                let path = FileTables::path_for(root, r);
                let tag = std::fs::read(&path)
                    .ok()
                    .and_then(|bytes| {
                        bytes.get(0..4).map(|t| {
                            if t.iter().all(|c| c.is_ascii_graphic()) {
                                String::from_utf8_lossy(t).into_owned()
                            } else {
                                format!("{t:02X?}")
                            }
                        })
                    })
                    .unwrap_or_else(|| "?".into());
                println!("slot {slot:6} -> {} [{tag}]", r.relative_path());
            }
        }
        "class" => {
            let mut hist: std::collections::BTreeMap<String, usize> = Default::default();
            for (_, r) in &inv {
                let path = FileTables::path_for(root, r);
                let tag = std::fs::File::open(&path)
                    .ok()
                    .and_then(|mut f| {
                        use std::io::Read;
                        let mut t = [0u8; 4];
                        f.read_exact(&mut t).ok().map(|_| t)
                    })
                    .map(|t| {
                        if t.iter().all(|c| c.is_ascii_graphic()) {
                            String::from_utf8_lossy(&t).into_owned()
                        } else {
                            "(nonascii)".into()
                        }
                    })
                    .unwrap_or_else(|| "(unreadable)".into());
                *hist.entry(tag).or_default() += 1;
            }
            let mut rows: Vec<_> = hist.into_iter().collect();
            rows.sort_by_key(|(_, n)| *n);
            for (tag, n) in rows.iter().rev() {
                println!("{n:>6}  {tag}");
            }
        }
        m => panic!("unknown slots mode {m:?} (use range|class)"),
    }
}

fn chunks(path: &str, max: usize) {
    let bytes = std::fs::read(path).expect("read");
    println!("{path} — {} bytes", bytes.len());
    let u32_at = |o: usize| {
        bytes
            .get(o..o + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .unwrap_or(0)
    };
    let mut shown = 0;
    let mut off = 0usize;
    while off + 8 <= bytes.len() && shown < max {
        if let Some(tag) = tag_at(&bytes, off) {
            println!(
                "  {off:#08x} [{tag}] +4={:#010x} +8={:#010x} +c={:#010x} +10={:#010x} +18={:#010x} +1c={:#010x}",
                u32_at(off + 4), u32_at(off + 8), u32_at(off + 0xc),
                u32_at(off + 0x10), u32_at(off + 0x18), u32_at(off + 0x1c),
            );
            shown += 1;
        }
        off += 4;
    }
}

fn walk(path: &str, max: usize) {
    let bytes = std::fs::read(path).expect("read");
    println!("{path} — {} bytes", bytes.len());
    match formats::rom::walk_chunks(&bytes) {
        Ok(chunks) => {
            println!("{} records; exact EOF", chunks.len());
            for c in chunks.iter().take(max) {
                println!(
                    "  {:#08x} [{}] declared={:#010x} region={:#x} payload={:#x}",
                    c.offset,
                    c.tag_str(),
                    c.declared,
                    c.region(),
                    c.payload_at(),
                );
            }
        }
        Err(e) => {
            eprintln!("chunk walk failed: {e}");
            std::process::exit(1);
        }
    }
}

fn zone(path: &str, max: usize) {
    let bytes = std::fs::read(path).expect("read");
    match formats::zone::parse_zone_member(&bytes) {
        Ok(zone) => {
            println!("{path} — {} zone sections", zone.sections.len());
            for section in zone.sections.iter().take(max) {
                println!(
                    "  {:#08x} [{}] payload={:#08x} size={:#x}",
                    section.record_offset,
                    section.tag_str(),
                    section.payload_offset,
                    section.payload_size,
                );
            }
            if zone.sections.len() > max {
                println!("  ... {} more sections", zone.sections.len() - max);
            }
        }
        Err(e) => {
            eprintln!("zone parse failed: {e}");
            std::process::exit(1);
        }
    }
}

fn model(path: &str, max: usize) {
    let bytes = std::fs::read(path).expect("read");
    match formats::model::parse_model_member(&bytes) {
        Ok(model) => {
            println!(
                "{path} — RID v{}; {} mesh placements; {} sound events",
                model.rid_version,
                model.mesh_placements.len(),
                model.sound_events.len()
            );
            for (i, placement) in model.mesh_placements.iter().take(max).enumerate() {
                let texture_a = String::from_utf8_lossy(&placement.texture_a)
                    .trim_end_matches('\0')
                    .to_string();
                let texture_b = String::from_utf8_lossy(&placement.texture_b)
                    .trim_end_matches('\0')
                    .to_string();
                println!(
                    "  mesh {i:>3}: pos={:?} rot_y={} textures=[{}, {}] flags={:#x}",
                    placement.position, placement.rotation_y, texture_a, texture_b, placement.flags,
                );
            }
            for ev in model.sound_events.iter().take(max) {
                println!(
                    "  soun [{}] mesh={} material={} variant={} id={:#x} refs={} body={:#x}",
                    String::from_utf8_lossy(&ev.carrier).trim_end_matches('\0'),
                    ev.mesh as char,
                    ev.material as char,
                    ev.variant as char,
                    ev.id,
                    ev.ref_count,
                    ev.body_len,
                );
            }
            if model.mesh_placements.len() > max || model.sound_events.len() > max {
                println!("  ... output capped at {max} per section");
            }
        }
        Err(e) => {
            eprintln!("model parse failed: {e}");
            std::process::exit(1);
        }
    }
}

fn coll(path: &str) {
    let bytes = std::fs::read(path).expect("read");
    let zone = match formats::zone::parse_zone_member(&bytes) {
        Ok(z) => z,
        Err(e) => {
            eprintln!("zone parse failed: {e}");
            std::process::exit(1);
        }
    };
    let Some(section) = zone.section(b"coll") else {
        eprintln!("no coll section in {path}");
        std::process::exit(1);
    };
    match formats::zone::parse_zone_triangle_mesh(&bytes, section) {
        Ok(mesh) => {
            let bounds = bounds_of(mesh.vertices.iter().map(|vertex| &vertex.position));
            println!(
                "{path} — coll triangle mesh: {} triangles, {} vertices (payload {})",
                mesh.triangle_count(),
                mesh.vertices.len(),
                section.payload_size
            );
            println!(
                "header: kind={} flags={:#x} aux={:#x} rows={} cols={} names={:?}",
                mesh.header.kind,
                mesh.header.flags,
                mesh.header.aux,
                mesh.header.rows,
                mesh.header.cols,
                mesh.header.names()
            );
            println!(
                "bounds: min={:?} max={:?}, trailer {} bytes",
                bounds[0],
                bounds[1],
                mesh.trailer.len()
            );
            for (index, triangle) in mesh.triangles().enumerate() {
                let [a, b, c] = triangle.map(|v| v.position);
                println!("  tri {index:>2}: {a:?} {b:?} {c:?}");
            }
        }
        Err(e) => {
            eprintln!("coll parse failed: {e}");
            std::process::exit(1);
        }
    }
}

/// Export every geometry-shaped zone section to a Wavefront OBJ on stdout.
fn zone_obj(path: &str) {
    let bytes = std::fs::read(path).expect("read");
    let zone = match formats::zone::parse_zone_member(&bytes) {
        Ok(z) => z,
        Err(e) => {
            eprintln!("zone parse failed: {e}");
            std::process::exit(1);
        }
    };
    let mut vertex_base = 1usize;
    let mut meshes = 0usize;
    for section in &zone.sections {
        let payload = &bytes[section.payload_offset..section.payload_offset + section.payload_size];
        let Ok(header) = formats::zone::GridHeader::parse(payload) else {
            continue;
        };
        if header.kind != 6 || header.reserved != 0 || header.rows == 0 {
            continue;
        }
        if header.flags != 0x1 && header.flags != 0x100 {
            continue;
        }
        let Ok(mesh) = formats::zone::parse_zone_triangle_mesh(&bytes, section) else {
            continue;
        };
        let name = match header.names() {
            Some((a, b)) => format!("{}_{}", a, b),
            None => section.tag_str(),
        };
        println!("g {} {}", section.tag_str(), name.replace(' ', "_"));
        for vertex in &mesh.vertices {
            println!(
                "v {} {} {}",
                vertex.position[0], vertex.position[1], vertex.position[2]
            );
            println!(
                "vn {} {} {}",
                vertex.normal[0], vertex.normal[1], vertex.normal[2]
            );
        }
        for (index, _) in mesh.triangles().enumerate() {
            let base = vertex_base + index * 3;
            println!(
                "f {base}//{base} {}//{} {}//{}",
                base + 1,
                base + 1,
                base + 2,
                base + 2
            );
        }
        vertex_base += mesh.vertices.len();
        meshes += 1;
    }
    eprintln!("exported {meshes} zone meshes");
}

fn geometry(path: &str, max: usize) {
    let bytes = std::fs::read(path).expect("read");
    let records = match formats::rom::walk_chunks(&bytes) {
        Ok(records) => records,
        Err(e) => {
            eprintln!("container walk failed: {e}");
            std::process::exit(1);
        }
    };
    match formats::mmb::collect_from_container(&bytes, &records) {
        Ok(meshes) => {
            let models: usize = meshes
                .iter()
                .flat_map(|(_, _, mesh)| &mesh.pieces)
                .map(|piece| piece.models.len())
                .sum();
            let vertices: usize = meshes
                .iter()
                .flat_map(|(_, _, mesh)| &mesh.pieces)
                .flat_map(|piece| &piece.models)
                .map(|model| model.vertices.len())
                .sum();
            let triangles: usize = meshes
                .iter()
                .flat_map(|(_, _, mesh)| &mesh.pieces)
                .flat_map(|piece| &piece.models)
                .map(|model| model.triangles().len())
                .sum();
            println!(
                "{path} — {} MMB blocks, {models} models, {vertices} vertices, {triangles} triangles",
                meshes.len()
            );
            for (parent_offset, parent_tag, mesh) in meshes.iter().take(max) {
                println!(
                    "  parent [{}] @ {parent_offset:#x}: {} pieces, vertex format {}, name={:?}",
                    String::from_utf8_lossy(parent_tag),
                    mesh.pieces.len(),
                    mesh.vertex_format,
                    String::from_utf8_lossy(&mesh.model_name).trim_end_matches([' ', '\0'])
                );
                for (piece_index, piece) in mesh.pieces.iter().enumerate() {
                    for (model_index, model) in piece.models.iter().enumerate() {
                        let triangles = model.triangles();
                        println!(
                            "    piece {piece_index} model {model_index}: texture={:?}, {} vertices, {} indices, {} triangles, declared faces={}",
                            String::from_utf8_lossy(&model.texture_name)
                                .trim_end_matches([' ', '\0']),
                            model.vertices.len(),
                            model.indices.len(),
                            triangles.len(),
                            piece.declared_faces,
                        );
                        if let Some(vertex) = model.vertices.first() {
                            println!(
                                "      v0 pos={:?} normal={:?} uv={:?} color={:#010x}",
                                vertex.position, vertex.normal, vertex.uv, vertex.color
                            );
                        }
                        if let Some(triangle) = triangles.first() {
                            println!("      tri0={triangle:?}");
                        }
                    }
                }
            }
            if meshes.len() > max {
                println!("  ... {} more MMB blocks", meshes.len() - max);
            }
        }
        Err(e) => {
            eprintln!("MMB decode failed: {e}");
            std::process::exit(1);
        }
    }
}

fn mzb(path: &str, max: usize) {
    let bytes = std::fs::read(path).expect("read");
    let records = match formats::rom::walk_chunks(&bytes) {
        Ok(records) => records,
        Err(e) => {
            eprintln!("container walk failed: {e}");
            std::process::exit(1);
        }
    };
    match formats::mzb::collect_from_container(&bytes, &records) {
        Ok(blocks) => {
            let objects: usize = blocks.iter().map(|(_, _, mzb)| mzb.objects.len()).sum();
            println!(
                "{path} — {} MZB blocks, {objects} object placements",
                blocks.len()
            );
            for (offset, tag, mzb) in &blocks {
                println!(
                    "  [{}] @ {offset:#x}: {:?} variant, {} objects, {}-byte records, seed {:?}, declared {:#x}",
                    String::from_utf8_lossy(tag).trim_end_matches('\0'),
                    mzb.variant,
                    mzb.object_count,
                    mzb.object_size,
                    mzb.seed,
                    mzb.declared_size,
                );
                println!(
                    "    offsets: header2={:#x} looseTree={:#x} endRecord={:#x} endLooseTree={:#x}",
                    mzb.offset_header2,
                    mzb.offset_loose_tree,
                    mzb.offset_end_record,
                    mzb.offset_end_loose_tree,
                );
                let bounds = bounds_of(mzb.objects.iter().map(|object| &object.translation));
                println!("    world bounds: min={:?} max={:?}", bounds[0], bounds[1]);
                for object in mzb.objects.iter().take(max) {
                    println!(
                        "    {:<16} pos={:?} rot={:?} scale={:?}",
                        object.id_str(),
                        object.translation,
                        object.rotation,
                        object.scale,
                    );
                }
                if mzb.objects.len() > max {
                    println!("    ... {} more objects", mzb.objects.len() - max);
                }
            }
        }
        Err(e) => {
            eprintln!("MZB decode failed: {e}");
            std::process::exit(1);
        }
    }
}

fn world_obj(path: &str, max: usize) {
    let bytes = std::fs::read(path).expect("read");
    match formats::landscape::assemble_member(&bytes) {
        Ok(world) => {
            eprintln!(
                "{} models, {} placements ({} unmatched), {} triangles before transform",
                world.models.len(),
                world.placements.len(),
                world.unmatched,
                world.triangle_count(),
            );
            let mut vertex_base = 1usize;
            for (index, placed) in world.placements.iter().take(max).enumerate() {
                let geometry = &world.models[placed.model];
                println!("g {}_{}", index, placed.object.id_str().replace(' ', "_"));
                let mut models = Vec::new();
                for piece in &geometry.pieces {
                    for model in &piece.models {
                        let base = vertex_base;
                        models.push((base, model));
                        for vertex in &model.vertices {
                            let p = placed.object.transform_point(vertex.position);
                            println!("v {} {} {}", p[0], p[1], p[2]);
                        }
                        vertex_base += model.vertices.len();
                    }
                }
                for (base, model) in models {
                    for triangle in model.triangles() {
                        println!(
                            "f {} {} {}",
                            base + triangle[0] as usize,
                            base + triangle[1] as usize,
                            base + triangle[2] as usize
                        );
                    }
                }
            }
        }
        Err(e) => {
            eprintln!("world assembly failed: {e}");
            std::process::exit(1);
        }
    }
}

/// Export the terrain meshes embedded in a zone's MZB as Wavefront OBJ.
fn terrain_obj(path: &str) {
    let bytes = std::fs::read(path).expect("read");
    let records = match formats::rom::walk_chunks(&bytes) {
        Ok(records) => records,
        Err(e) => {
            eprintln!("container walk failed: {e}");
            std::process::exit(1);
        }
    };
    let mut vertex_base = 1usize;
    let mut blocks = 0usize;
    let mut triangles = 0usize;
    for record in &records {
        let payload_at = record.payload_at();
        let payload_len = record.region().saturating_sub(0x10);
        let Some(payload) = bytes.get(payload_at..payload_at + payload_len) else {
            continue;
        };
        if !formats::mzb::looks_like_mzb(payload) {
            continue;
        }
        let terrain = match formats::mzb::parse_terrain(payload) {
            Ok(terrain) => terrain,
            Err(e) => {
                eprintln!("terrain decode failed for {}: {e}", record.tag_str());
                continue;
            }
        };
        println!("g terrain_{}", record.tag_str());
        for block in &terrain.blocks {
            for vertex in &block.vertices {
                println!("v {} {} {}", vertex[0], vertex[1], vertex[2]);
            }
            for triangle in &block.triangles {
                println!(
                    "f {} {} {}",
                    vertex_base + triangle[0] as usize,
                    vertex_base + triangle[1] as usize,
                    vertex_base + triangle[2] as usize
                );
            }
            vertex_base += block.vertices.len();
            blocks += 1;
            triangles += block.triangles.len();
        }
    }
    eprintln!("exported {blocks} terrain blocks, {triangles} triangles");
}

/// Print model/placement match statistics for a zone file without exporting.
fn world_stats(path: &str) {
    let bytes = std::fs::read(path).expect("read");
    match formats::landscape::assemble_member(&bytes) {
        Ok(world) => println!(
            "{path} — {} models, {} placements, {} unmatched, {} triangles",
            world.models.len(),
            world.placements.len(),
            world.unmatched,
            world.triangle_count(),
        ),
        Err(e) => {
            eprintln!("world assembly failed: {e}");
            std::process::exit(1);
        }
    }
}

fn part(path: &str) {
    let bytes = std::fs::read(path).expect("read");
    match formats::part::parse_body_part(&bytes) {
        Ok(part) => {
            println!(
                "{path} — family {} with {} records",
                String::from_utf8_lossy(&part.family),
                part.record_count()
            );
            for (class, count) in part.class_counts() {
                println!("  {class:?}: {count}");
            }
            println!("attachment names ({}):", part.attachment_names.len());
            for entry in part.names() {
                println!(
                    "  [{}] +{:#06x} {}",
                    entry.tag_str(),
                    entry.offset,
                    entry.name_str()
                );
            }
        }
        Err(e) => {
            eprintln!("body-part parse failed: {e}");
            std::process::exit(1);
        }
    }
}

fn families(dir: &str, top: usize) {
    use formats::families::classify_install;
    let root = Path::new(dir);
    let result = classify_install(root).expect("classify install");
    let index = &result.index;
    println!(
        "{} asset families over {} assets ({} unreadable, {} degenerate headers)",
        index.family_count(),
        index.asset_count(),
        result.unreadable,
        result.unclassified
    );
    println!("largest {top} families:");
    for (prefix, size) in index.by_size().into_iter().take(top) {
        println!("  {size:>6}  {prefix}");
    }
    let singles = index.by_size().iter().filter(|(_, n)| *n == 1).count();
    println!("single-asset families: {singles}");
}

/// 4CC tag: alphanumeric/underscore, optionally NUL-padded at the tail
/// (`RID\0` was observed), at least one alphabetic byte.
fn tag_at(bytes: &[u8], off: usize) -> Option<String> {
    let b = bytes.get(off..off + 4)?;
    if !b
        .iter()
        .all(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == 0)
    {
        return None;
    }
    // NULs only allowed as a trailing pad (RID\0, or 2-pad).
    let first_nul = b.iter().position(|c| *c == 0);
    if let Some(i) = first_nul {
        if b[i..].iter().any(|c| *c != 0) {
            return None;
        }
    }
    if !b.iter().any(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    Some(
        String::from_utf8_lossy(b)
            .trim_end_matches('\0')
            .to_string(),
    )
}

/// Optional exports are PAM (RGBA8), numbered so embedded names cannot become paths.
fn textures(file: &str, output: Option<&str>) {
    use std::io::Write;
    let bytes = std::fs::read(file).expect("read DAT");
    let textures = formats::texture::textures(&bytes).expect("parse textures");
    if let Some(dir) = output {
        std::fs::create_dir_all(dir).expect("create output directory");
    }
    println!("{} BC textures (A1/81)", textures.len());
    for (index, texture) in textures.iter().enumerate() {
        println!(
            "{index:>3}: {:?} {}x{} {:?} {} compressed bytes",
            String::from_utf8_lossy(&texture.name),
            texture.width,
            texture.height,
            texture.compression,
            texture.compressed_data().len()
        );
        if let Some(dir) = output {
            let path = Path::new(dir).join(format!("texture_{index:03}.pam"));
            let mut out = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .expect("create PAM (refuses overwrite)");
            write!(
                out,
                "P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n",
                texture.width, texture.height
            )
            .expect("write PAM header");
            out.write_all(&texture.decode_rgba())
                .expect("write PAM pixels");
        }
    }
}

fn geometry_records(file: &str) {
    let bytes = std::fs::read(file).expect("read DAT");
    let records = formats::rom::walk_chunks(&bytes).expect("walk records");
    let plain =
        formats::mmb::collect_from_container(&bytes, &records).expect("decode plain geometry");
    let encoded =
        formats::mmb::encoded_records(&bytes, &records).expect("inventory encoded geometry");
    println!(
        "{} decoded MMB, {} version-5 geometry candidates (calibration needed)",
        plain.len(),
        encoded.len()
    );
    for r in &encoded {
        println!(
            "  @ {:#x} {:?}: declared={} layout_selector={} seed={:#x}",
            r.offset,
            String::from_utf8_lossy(&r.tag),
            r.declared_bytes,
            r.layout_selector,
            r.seed
        );
    }
}

#[cfg(test)]
mod material_ray_tests {
    use super::ray_triangle;
    #[test]
    fn ray_reports_parameter_barycentrics_on_both_windings_and_rejects_misses() {
        let triangle = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]];
        let hit = ray_triangle([0.25, 0.5, 2.], [0., 0., -2.], triangle).unwrap();
        assert_eq!(hit, (1., 0.25, 0.5));
        assert_eq!(
            ray_triangle(
                [0.25, 0.5, 2.],
                [0., 0., -2.],
                [triangle[0], triangle[2], triangle[1]]
            ),
            Some((1., 0.5, 0.25))
        );
        assert!(ray_triangle([1., 1., 2.], [0., 0., -1.], triangle).is_none());
        assert!(ray_triangle([0.25, 0.5, 2.], [0., 0., 1.], triangle).is_none());
        assert!(ray_triangle([0.25, 0.5, 2.], [1., 0., 0.], triangle).is_none());
        assert!(ray_triangle([0.25, 0.5, 2.], [0., 0., -1.], [[0.; 3]; 3]).is_none());
    }
}
