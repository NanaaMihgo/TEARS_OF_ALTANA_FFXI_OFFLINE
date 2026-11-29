//! Read-only private spatial inventory. Source bounds/index lists are not
//! visibility execution, new geometry, or proof that an empty area is intended.
use formats::mzb::MzbSpatialTree;
use std::{fmt::Write, path::PathBuf};

fn retained(tree: &MzbSpatialTree) -> Vec<u8> {
    let start = tree.pre_tree_lists_offset as usize;
    let mut bytes = vec![0; tree.end_offset as usize - start];
    let mut word = |at: usize, value: u32| {
        bytes[at - start..at - start + 4].copy_from_slice(&value.to_le_bytes())
    };
    word(start, tree.pre_tree_lists.len() as u32);
    for list in &tree.pre_tree_lists {
        word(list.offset as usize, list.placement_indices.len() as u32);
        for (i, index) in list.placement_indices.iter().enumerate() {
            word(list.offset as usize + 4 + i * 4, *index);
        }
    }
    for node in &tree.nodes {
        let at = node.offset as usize;
        for (i, value) in node.corners.iter().flatten().enumerate() {
            word(at + i * 4, value.to_bits());
        }
        word(at + 96, node.placement_list_offset);
        word(at + 100, node.placement_indices.len() as u32);
        for (i, child) in node.children.iter().enumerate() {
            word(at + 104 + i * 4, *child);
        }
        for (i, index) in node.placement_indices.iter().enumerate() {
            word(node.placement_list_offset as usize + i * 4, *index);
        }
    }
    bytes
}

fn joined(values: impl IntoIterator<Item = u32>, hex: bool) -> String {
    let mut s = String::new();
    for (i, value) in values.into_iter().enumerate() {
        if i != 0 {
            s.push(':');
        }
        if hex {
            write!(s, "{value:08x}").unwrap();
        } else {
            write!(s, "{value}").unwrap();
        }
    }
    s
}

fn main() -> Result<(), String> {
    let root =
        PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("owned FFXI_DATA_DIR required")?)
            .canonicalize()
            .map_err(|e| e.to_string())?;
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    let query = if args.first().is_some_and(|s| s == "--at") {
        if args.len() < 4 {
            return Err("mzb_spatial [--at <x> <z>] <relative owned DAT>...".into());
        }
        let x = args[1].parse::<f32>().map_err(|e| e.to_string())?;
        let z = args[2].parse::<f32>().map_err(|e| e.to_string())?;
        if !x.is_finite() || !z.is_finite() {
            return Err("finite query required".into());
        }
        args.drain(..3);
        Some((x, z))
    } else {
        None
    };
    if args.is_empty() || args.len() > 128 {
        return Err("mzb_spatial [--at <x> <z>] <1..128 relative owned DATs>".into());
    }
    for source in args {
        if source.contains([',', '\n', '\r']) {
            return Err("source label contains CSV delimiters".into());
        }
        let path = root
            .join(&source)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !path.starts_with(&root) {
            return Err("source must be inside owned root".into());
        }
        if std::fs::metadata(&path).map_err(|e| e.to_string())?.len() > 32 * 1024 * 1024 {
            return Err("32 MiB source bound exceeded".into());
        }
        let b = std::fs::read(path).map_err(|e| e.to_string())?;
        let records = formats::rom::walk_chunks(&b).map_err(|e| e.to_string())?;
        for record in records.iter().filter(|r| r.declared & 0x7f == 28) {
            let p = &b[record.payload_at()..record.offset + record.region()];
            if p.len() < 32 {
                return Err("truncated MZB header".into());
            }
            // Keep unsupported source forms explicit; never reinterpret them
            // as empty trees or silently infer the missing variant's grammar.
            if p.get(..3) == Some(b"MZB") || p.get(3) != Some(&0x1b) {
                println!(
                    "UNSUPPORTED,{source},{},{}",
                    record.offset,
                    p.get(3).copied().unwrap_or(0)
                );
                continue;
            }
            let tree = formats::mzb::parse_spatial_tree(p).map_err(|e| e.to_string())?;
            let digest = retained(&tree).iter().fold(0xcbf29ce484222325u64, |h, b| {
                (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
            });
            println!(
                "TREE,{source},{},{},{},{},{},{},{},{},{digest:016x}",
                record.offset,
                tree.pre_tree_lists_offset,
                tree.root_offset,
                tree.end_offset,
                tree.object_count,
                tree.nodes.len(),
                tree.pre_tree_lists.len(),
                tree.pre_tree_padding_bytes
            );
            for list in &tree.pre_tree_lists {
                println!(
                    "LIST,{source},{},{},{}",
                    record.offset,
                    list.offset,
                    joined(list.placement_indices.iter().copied(), false)
                );
            }
            for node in &tree.nodes {
                println!(
                    "NODE,{source},{},{},{},{},{},{}",
                    record.offset,
                    node.offset,
                    node.placement_list_offset,
                    joined(node.corners.iter().flatten().map(|v| v.to_bits()), true),
                    joined(node.children, false),
                    joined(node.placement_indices.iter().copied(), false)
                );
            }
            if let Some((x, z)) = query {
                println!(
                    "QUERY,{source},{},{x},{z},{}",
                    record.offset,
                    joined(tree.candidates_at_xz(x, z), false)
                );
            }
        }
    }
    Ok(())
}
