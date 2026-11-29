//! Bounded plain-version-0x1b spatial index, derived from owned source records.
//! This is placement membership, not extra geometry or a visibility program.
use std::collections::{BTreeMap, BTreeSet};

use super::{decode_body, u24_at, MzbVariant, MZB_HEADER_SIZE, NODE_SIZES};
use crate::{
    error::{FormatError, FormatResult},
    io,
};

const NODE_BYTES: usize = 128;

#[derive(Debug, Clone, PartialEq)]
pub struct MzbSpatialNode {
    /// All offsets are relative to the decoded MZB payload.
    pub offset: u32,
    /// Eight source corners, with their original ordering and float bits.
    pub corners: [[f32; 3]; 8],
    pub placement_list_offset: u32,
    /// Indices into the existing MZB object array; these are not new objects.
    pub placement_indices: Vec<u32>,
    /// Six retained child slots. Only the first four are used in the calibrated
    /// population; no meaning is assigned to the two observed zero slots.
    pub children: [u32; 6],
}

impl MzbSpatialNode {
    pub fn bounds(&self) -> [[f32; 3]; 2] {
        let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        for corner in self.corners {
            for (axis, value) in corner.into_iter().enumerate() {
                bounds[0][axis] = bounds[0][axis].min(value);
                bounds[1][axis] = bounds[1][axis].max(value);
            }
        }
        bounds
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MzbPlacementList {
    /// Offset of the list's count word, relative to the decoded MZB payload.
    pub offset: u32,
    pub placement_indices: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MzbSpatialTree {
    /// Counted index lists between the object array and the tree. Their source
    /// selection/visibility semantics are unassigned; repetitions are retained.
    pub pre_tree_lists_offset: u32,
    pub pre_tree_lists: Vec<MzbPlacementList>,
    pub pre_tree_padding_bytes: usize,
    pub root_offset: u32,
    pub end_offset: u32,
    pub object_count: u32,
    /// Sorted by source offset, independent of traversal order.
    pub nodes: Vec<MzbSpatialNode>,
}

impl MzbSpatialTree {
    /// Exhaustive leaf-box membership. Some source children protrude
    /// beyond parent boxes, so this deliberately does not prune at a parent.
    /// A candidate still requires a real triangle hit to establish support.
    pub fn candidates_at_xz(&self, x: f32, z: f32) -> impl Iterator<Item = u32> + '_ {
        self.nodes
            .iter()
            .filter(move |node| {
                let [lo, hi] = node.bounds();
                x.is_finite()
                    && z.is_finite()
                    && lo[0] <= x
                    && x <= hi[0]
                    && lo[2] <= z
                    && z <= hi[2]
            })
            .flat_map(|node| node.placement_indices.iter().copied())
    }
}

fn invalid(at: usize, value: usize) -> FormatError {
    FormatError::BadChunkRegion {
        offset: at,
        declared: value.min(u32::MAX as usize) as u32,
    }
}

/// Parse only the calibrated plain 0x1b layout. Tagged versions 8/9 use a
/// different header and are rejected rather than treating their zero tree
/// pointer and float header word as an empty spatial tree.
pub fn parse_spatial_tree(bytes: &[u8]) -> FormatResult<MzbSpatialTree> {
    let (work, variant, _) = decode_body(bytes)?;
    if variant != MzbVariant::Plain || work[3] != 0x1b {
        return Err(FormatError::UnsupportedVersion(u32::from(work[3])));
    }
    read_decoded(&work)
}

fn read_decoded(work: &[u8]) -> FormatResult<MzbSpatialTree> {
    let count = u24_at(work, 4)? as usize;
    if count == 0 {
        return Err(invalid(4, count));
    }
    let root = io::u32_at(work, 16)? as usize;
    let objects_end = io::u32_at(work, 20)? as usize;
    let end = io::u32_at(work, 24)? as usize;
    let object_bytes = objects_end
        .checked_sub(MZB_HEADER_SIZE)
        .ok_or(invalid(20, objects_end))?;
    if !object_bytes.is_multiple_of(count) || !NODE_SIZES.contains(&(object_bytes / count)) {
        return Err(invalid(20, objects_end));
    }
    if !root.is_multiple_of(4)
        || !end.is_multiple_of(4)
        || root < objects_end
        || root.checked_add(NODE_BYTES).is_none_or(|n| n > end)
        || end > work.len()
    {
        return Err(invalid(16, root));
    }

    let prefix_count = io::u32_at(work, objects_end)? as usize;
    let mut cursor = objects_end
        .checked_add(4)
        .filter(|n| *n <= root)
        .ok_or(invalid(20, objects_end))?;
    if prefix_count > (root - cursor) / 4 {
        return Err(invalid(objects_end, prefix_count));
    }
    let mut pre_tree_lists = Vec::with_capacity(prefix_count);
    for _ in 0..prefix_count {
        let at = cursor;
        if cursor.checked_add(4).is_none_or(|n| n > root) {
            return Err(invalid(cursor, 4));
        }
        let n = io::u32_at(work, cursor)? as usize;
        cursor += 4;
        let list_end = n
            .checked_mul(4)
            .and_then(|n| cursor.checked_add(n))
            .filter(|n| *n <= root)
            .ok_or(invalid(at, n))?;
        let mut indices = Vec::with_capacity(n);
        while cursor < list_end {
            let index = io::u32_at(work, cursor)?;
            if index as usize >= count {
                return Err(invalid(cursor, index as usize));
            }
            indices.push(index);
            cursor += 4;
        }
        pre_tree_lists.push(MzbPlacementList {
            offset: at as u32,
            placement_indices: indices,
        });
    }
    let pre_tree_padding_bytes = root - cursor;
    if pre_tree_padding_bytes > 15 || work[cursor..root].iter().any(|b| *b != 0) {
        return Err(invalid(cursor, pre_tree_padding_bytes));
    }

    let max_nodes = (end - root) / NODE_BYTES;
    let mut pending = vec![root];
    let mut nodes = BTreeMap::new();
    let mut extents = Vec::new();
    let mut placements = BTreeSet::new();
    while let Some(at) = pending.pop() {
        if !at.is_multiple_of(4)
            || at < root
            || at.checked_add(NODE_BYTES).is_none_or(|n| n > end)
            || nodes.contains_key(&at)
            || nodes.len() >= max_nodes
        {
            return Err(invalid(at, at));
        }
        let mut corners = [[0.; 3]; 8];
        for (i, corner) in corners.iter_mut().enumerate() {
            for (axis, value) in corner.iter_mut().enumerate() {
                *value = io::f32_at(work, at + (i * 3 + axis) * 4)?;
                if !value.is_finite() {
                    return Err(invalid(at, i));
                }
            }
        }
        let list = io::u32_at(work, at + 96)? as usize;
        let list_count = io::u32_at(work, at + 100)? as usize;
        let mut children = [0; 6];
        for (i, child) in children.iter_mut().enumerate() {
            *child = io::u32_at(work, at + 104 + i * 4)?;
        }
        let branch = children.iter().any(|c| *c != 0);
        if children[4..] != [0, 0]
            || (branch && (list != 0 || list_count != 0))
            || (!branch && list_count == 0)
        {
            return Err(invalid(at + 96, list_count));
        }
        let mut indices = Vec::new();
        if list_count != 0 {
            let list_end = list_count
                .checked_mul(4)
                .and_then(|n| list.checked_add(n))
                .filter(|n| *n <= end)
                .ok_or(invalid(at + 100, list_count))?;
            if !list.is_multiple_of(4) || list < root || list_count > count {
                return Err(invalid(at + 96, list));
            }
            indices.reserve(list_count);
            for i in 0..list_count {
                let index = io::u32_at(work, list + i * 4)?;
                if index as usize >= count || !placements.insert(index) {
                    return Err(invalid(list + i * 4, index as usize));
                }
                indices.push(index);
            }
            extents.push((list, list_end));
        }
        let node = MzbSpatialNode {
            offset: at as u32,
            corners,
            placement_list_offset: list as u32,
            placement_indices: indices,
            children,
        };
        let [lo, hi] = node.bounds();
        let expected = [
            [lo[0], lo[1], hi[2]],
            [hi[0], lo[1], hi[2]],
            [hi[0], lo[1], lo[2]],
            [lo[0], lo[1], lo[2]],
            [lo[0], hi[1], hi[2]],
            [hi[0], hi[1], hi[2]],
            [hi[0], hi[1], lo[2]],
            [lo[0], hi[1], lo[2]],
        ];
        if corners != expected {
            return Err(invalid(at, at));
        }
        for child in children.into_iter().filter(|c| *c != 0) {
            if pending.len() >= max_nodes {
                return Err(invalid(at + 104, child as usize));
            }
            pending.push(child as usize);
        }
        extents.push((at, at + NODE_BYTES));
        nodes.insert(at, node);
    }
    if placements.len() != count {
        return Err(invalid(4, placements.len()));
    }
    // Reachable node records and lists must tile the complete declared region.
    // This catches overlaps, unreachable data, holes, and truncated list tails.
    extents.sort_unstable();
    let mut cursor = root;
    for (lo, hi) in extents {
        if lo != cursor {
            return Err(invalid(lo, cursor));
        }
        cursor = hi;
    }
    if cursor != end {
        return Err(invalid(24, cursor));
    }
    Ok(MzbSpatialTree {
        pre_tree_lists_offset: objects_end as u32,
        pre_tree_lists,
        pre_tree_padding_bytes,
        root_offset: root as u32,
        end_offset: end as u32,
        object_count: count as u32,
        nodes: nodes.into_values().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: usize = 248;
    const LIST: usize = ROOT + 3 * NODE_BYTES;
    fn word(b: &mut [u8], at: usize, v: u32) {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn fixture() -> Vec<u8> {
        let mut b = vec![0; LIST + 8];
        let size = b.len() as u32;
        b[..3].copy_from_slice(&size.to_le_bytes()[..3]);
        b[3] = 0x1b;
        b[4] = 2;
        word(&mut b, 16, ROOT as u32);
        word(&mut b, 20, 232);
        word(&mut b, 24, size);
        for i in 0..2 {
            for (j, v) in b"object          ".iter().enumerate() {
                b[32 + i * 100 + j] = v ^ 0x55;
            }
        }
        for node in 0..3 {
            let x = if node == 2 { 4. } else { 0. };
            let hi = if node == 0 { 8. } else { x + 4. };
            let corners = [
                [x, -2., 4.],
                [hi, -2., 4.],
                [hi, -2., 0.],
                [x, -2., 0.],
                [x, 2., 4.],
                [hi, 2., 4.],
                [hi, 2., 0.],
                [x, 2., 0.],
            ];
            for (i, v) in corners.into_iter().flatten().enumerate() {
                word(&mut b, ROOT + node * NODE_BYTES + i * 4, f32::to_bits(v));
            }
        }
        word(&mut b, ROOT + 104, (ROOT + NODE_BYTES) as u32);
        word(&mut b, ROOT + 108, (ROOT + 2 * NODE_BYTES) as u32);
        for i in 0..2 {
            word(
                &mut b,
                ROOT + (i + 1) * NODE_BYTES + 96,
                (LIST + i * 4) as u32,
            );
            word(&mut b, ROOT + (i + 1) * NODE_BYTES + 100, 1);
            word(&mut b, LIST + i * 4, i as u32);
        }
        b
    }

    #[test]
    fn retained_fields_queries_and_parent_protrusion() {
        let mut b = fixture();
        // Source parents are not guaranteed to enclose every child. Query all
        // leaf boxes so a valid candidate beyond the root still survives.
        for corner in [1, 2, 5, 6] {
            word(&mut b, ROOT + corner * 12, 7f32.to_bits());
        }
        let tree = read_decoded(&b).unwrap();
        assert_eq!(tree.nodes.len(), 3);
        assert_eq!(tree.candidates_at_xz(2., 2.).collect::<Vec<_>>(), [0]);
        assert_eq!(tree.candidates_at_xz(7.5, 2.).collect::<Vec<_>>(), [1]);
        assert_eq!(tree.candidates_at_xz(4., 2.).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(tree.candidates_at_xz(9., 2.).count(), 0);
        assert_eq!(tree.candidates_at_xz(f32::NAN, 2.).count(), 0);
        assert_eq!(tree.nodes[1].placement_list_offset, LIST as u32);
        let n = b.len();
        super::super::deobfuscate(&mut b, 39, n);
        assert_eq!(parse_spatial_tree(&b).unwrap(), tree);
        for n in 0..b.len() {
            assert!(parse_spatial_tree(&b[..n]).is_err(), "truncation {n}");
        }
    }

    #[test]
    fn rejects_graph_spans_lists_and_unknown_forms() {
        let bad = [
            (16, ROOT as u32 + 1),
            (16, 32),
            (24, u32::MAX),
            (ROOT + 104, ROOT as u32),                // cycle
            (ROOT + 108, (ROOT + NODE_BYTES) as u32), // shared child
            (ROOT + 104, LIST as u32),
            (ROOT + 120, ROOT as u32), // unknown slot
            (ROOT + 96, LIST as u32),
            (ROOT + 100, 1), // internal list
            (ROOT + NODE_BYTES + 96, LIST as u32 + 1),
            (ROOT + NODE_BYTES + 96, ROOT as u32), // node/list overlap
            (ROOT + NODE_BYTES + 100, u32::MAX),
            (ROOT + NODE_BYTES + 100, 0),
            (LIST, 2),
            (LIST + 4, 0),
            (ROOT, f32::NAN.to_bits()),
            (ROOT + 4, 1f32.to_bits()),
            (4, 0),
            (20, ROOT as u32 - 1),
            (232, u32::MAX),
            (236, 1),
        ];
        for (at, v) in bad {
            let mut b = fixture();
            word(&mut b, at, v);
            assert!(read_decoded(&b).is_err(), "accepted {at:#x}={v:#x}");
        }
        let mut b = fixture();
        b.extend_from_slice(&[0; 4]);
        let n = b.len() as u32;
        word(&mut b, 24, n);
        assert!(read_decoded(&b).is_err());
        let mut b = fixture();
        b[..3].copy_from_slice(b"MZB");
        b[3] = 8;
        assert!(matches!(
            parse_spatial_tree(&b),
            Err(FormatError::UnsupportedVersion(8))
        ));
    }

    #[test]
    fn pre_tree_lists_retain_repetition_and_reject_bad_spans() {
        let mut b = fixture();
        word(&mut b, 232, 1);
        word(&mut b, 236, 2);
        word(&mut b, 240, 1);
        word(&mut b, 244, 1);
        let tree = read_decoded(&b).unwrap();
        assert_eq!(tree.pre_tree_lists_offset, 232);
        assert_eq!(tree.pre_tree_lists[0].offset, 236);
        assert_eq!(tree.pre_tree_lists[0].placement_indices, [1, 1]);
        assert_eq!(tree.pre_tree_padding_bytes, 0);
        for (at, v) in [(236, 3), (244, 2), (232, 4)] {
            let mut bad = b.clone();
            word(&mut bad, at, v);
            assert!(read_decoded(&bad).is_err());
        }
    }

    #[test]
    fn owned_pashhow_and_rolanberry_membership() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        for (file, expected) in [(125, 1912), (126, 2103)] {
            let b = std::fs::read(std::path::Path::new(&root).join(format!("ROM/0/{file}.DAT")))
                .unwrap();
            let records = crate::rom::walk_chunks(&b).unwrap();
            let r = records.iter().find(|r| r.declared & 0x7f == 28).unwrap();
            let tree = parse_spatial_tree(&b[r.payload_at()..r.offset + r.region()]).unwrap();
            assert_eq!(tree.nodes.len(), expected);
            assert_eq!(
                tree.nodes
                    .iter()
                    .map(|n| n.placement_indices.len())
                    .sum::<usize>(),
                tree.object_count as usize
            );
            if file == 125 {
                assert_eq!(tree.candidates_at_xz(400., 216.).count(), 0);
                assert_eq!(tree.candidates_at_xz(548., 616.).count(), 0);
                assert_eq!(
                    tree.candidates_at_xz(548., 600.).collect::<Vec<_>>(),
                    [208, 5968]
                );
            }
        }
        for (file, version) in [(103, 8), (118, 9)] {
            let b = std::fs::read(std::path::Path::new(&root).join(format!("ROM/0/{file}.DAT")))
                .unwrap();
            let records = crate::rom::walk_chunks(&b).unwrap();
            let r = records.iter().find(|r| r.declared & 0x7f == 28).unwrap();
            assert!(
                matches!(parse_spatial_tree(&b[r.payload_at()..r.offset+r.region()]),
                Err(FormatError::UnsupportedVersion(v)) if v==version)
            );
        }
    }
}
