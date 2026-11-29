//! Bounded read-only owned Kazham passage identities. No spawn/rule inference.
use formats::{
    entity_names::{AreaNames, EntityNames},
    ftable::FileTables,
};
use std::{
    io::{Read, Seek, SeekFrom},
    path::Path,
};
fn main() -> Result<(), String> {
    let root = std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?;
    let root = Path::new(&root).canonicalize().map_err(|e| e.to_string())?;
    let tables = FileTables::open(&root).map_err(|e| e.to_string())?;
    let load = |slot, bound| -> Result<Vec<u8>, String> {
        let r = tables.resolve(slot).ok_or("Owned slot missing")?;
        let p = FileTables::path_for(&root, &r)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !p.starts_with(&root) {
            return Err("Owned source escaped root".into());
        }
        let mut b = Vec::new();
        std::fs::File::open(p)
            .map_err(|e| e.to_string())?
            .take(bound as u64 + 1)
            .read_to_end(&mut b)
            .map_err(|e| e.to_string())?;
        if b.len() > bound {
            return Err("Owned source exceeds bound".into());
        }
        Ok(b)
    };
    let names = AreaNames::decode(&load(
        formats::entity_names::AREA_NAME_SLOT,
        formats::entity_names::AREA_MAX_BYTES,
    )?)
    .map_err(|e| e.to_string())?;
    for ordinal in [123, 124, 141, 143, 145, 246, 250] {
        let b = load(6720 + ordinal as usize, formats::entity_names::MAX_BYTES)?;
        let entities = EntityNames::decode(&b).map_err(|e| e.to_string())?;
        if entities
            .inferred_area(&names)
            .is_none_or(|a| a.ordinal != ordinal)
        {
            return Err("Owned area/source join differs".into());
        }
        println!(
            "AREA {} {} slot{} fingerprint{:016x}",
            ordinal,
            String::from_utf8_lossy(names.get(ordinal).ok_or("Area name missing")?),
            6720 + ordinal,
            world_core::area::fingerprint(&b)
        );
        for r in entities.rows() {
            let n = String::from_utf8_lossy(r.name_bytes);
            if ordinal >= 246
                || [
                    "Yuhtunga Mandragora",
                    "Yhoator Mandragora",
                    "Goblin Smithy",
                    "Goblin Furrier",
                    "Goblin Gambler",
                    "Goblin Shaman",
                    "Goblin Poacher",
                    "Young Opo-opo",
                    "Orcish Fighter",
                    "Orcish Serjeant",
                    "Orcish Cursemaker",
                    "Old Quadav",
                    "Brass Quadav",
                    "Copper Quadav",
                    "Yagudo Priest",
                    "Yagudo Votary",
                    "Yagudo Theologist",
                ]
                .contains(&n.as_ref())
            {
                println!(
                    "OWNED area{} row{} actor{:#010x} {}",
                    ordinal, r.row, r.id, n
                );
            }
        }
    }
    let mut en = std::fs::File::open(FileTables::path_for(
        &root,
        &tables.resolve(73).ok_or("Owned English items missing")?,
    ))
    .map_err(|e| e.to_string())?;
    let mut jp = std::fs::File::open(FileTables::path_for(
        &root,
        &tables.resolve(4).ok_or("Owned Japanese items missing")?,
    ))
    .map_err(|e| e.to_string())?;
    let mut found = 0;
    for id in 0..formats::general_item::ROWS as u32 {
        let at = u64::from(id) * formats::general_item::RECORD_SIZE as u64;
        en.seek(SeekFrom::Start(at)).map_err(|e| e.to_string())?;
        jp.seek(SeekFrom::Start(at)).map_err(|e| e.to_string())?;
        let mut eb = [0; formats::general_item::RECORD_SIZE];
        let mut jb = eb;
        en.read_exact(&mut eb).map_err(|e| e.to_string())?;
        jp.read_exact(&mut jb).map_err(|e| e.to_string())?;
        let Ok(r) = formats::general_item::GeneralItemRecord::decode_pair(&eb, &jb, id) else {
            continue;
        };
        let name = String::from_utf8_lossy(&r.name_bytes);
        let singular = String::from_utf8_lossy(&r.singular_bytes);
        let lower = singular.to_ascii_lowercase();
        if lower.contains("chest key")
            && ["ghelsba", "giddeus", "palborough"]
                .iter()
                .any(|s| lower.contains(s))
        {
            println!(
                "KEY {} short={} singular={} JP-present={} metadata={:02x?}",
                id,
                name,
                singular,
                !r.japanese_name_bytes.is_empty(),
                r.metadata
            );
            found += 1;
        }
    }
    if found != 3 {
        return Err(format!(
            "Expected three unique owned key identities, found{found}"
        ));
    }
    Ok(())
}
