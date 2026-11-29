//! Lossless static-mesh preparation and conservative WebGPU frustum culling.
//! First-use ordering preserves hard edges and colors. Triangle order and
//! winding are retained, including depth ties.
use engine::mesh::{Bounds, MeshData, MeshVertex};
use glam::{Mat4, Vec3, Vec4};
use std::ops::Range;

const TRIANGLES_PER_BATCH: usize = 2048;

#[derive(Clone, Copy, Debug, Default)]
pub struct UploadStats {
    pub source_vertices: usize,
    pub uploaded_vertices: usize,
    pub vertex_bytes: usize,
    pub index_bytes: usize,
    pub batches: usize,
}

pub(crate) struct Batch {
    pub indices: Range<u32>,
    pub bounds: Bounds,
}

pub(crate) struct PreparedMesh {
    pub vertices: Vec<MeshVertex>,
    pub indices: Vec<u32>,
    pub batches: Vec<Batch>,
}

impl PreparedMesh {
    pub fn new(mesh: &MeshData) -> Self {
        assert_eq!(
            mesh.indices.len() % 3,
            0,
            "mesh must contain complete triangles"
        );
        assert!(
            mesh.indices.len() <= u32::MAX as usize,
            "too many mesh indices"
        );
        let mut vertices = Vec::new();
        let mut indices = Vec::with_capacity(mesh.indices.len());

        // Assign vertices in first-use order; repeated source indices share
        // their original vertex, while hard edges and colors remain distinct.
        let mut remap = vec![u32::MAX; mesh.vertices.len()];
        for &source in &mesh.indices {
            let mapped = &mut remap[source as usize];
            if *mapped == u32::MAX {
                let vertex = mesh.vertices[source as usize];
                assert!(
                    vertex.position.iter().all(|p| p.is_finite()),
                    "non-finite mesh position"
                );
                *mapped = u32::try_from(vertices.len()).expect("too many vertices");
                vertices.push(vertex);
            }
            indices.push(*mapped);
        }
        let mut batches = Vec::new();
        for (i, chunk) in indices.chunks(TRIANGLES_PER_BATCH * 3).enumerate() {
            let start = i * TRIANGLES_PER_BATCH * 3;
            let mut bounds = Bounds::empty();
            for &index in chunk {
                bounds.extend(vertices[index as usize].position);
            }
            batches.push(Batch {
                indices: start as u32..(start + chunk.len()) as u32,
                bounds,
            });
        }
        Self {
            vertices,
            indices,
            batches,
        }
    }
}

/// re917: the source vertex behind each prepared vertex, in the first-use
/// order [`PreparedMesh::new`] assigns (a deforming mesh of fixed topology
/// keeps it, so each frame's vertices can be gathered without preparing
/// the mesh again).
pub(crate) fn first_use_order(mesh: &MeshData) -> Vec<u32> {
    let mut seen = vec![false; mesh.vertices.len()];
    let mut order = Vec::new();
    for &source in &mesh.indices {
        let seen = &mut seen[source as usize];
        if !*seen {
            *seen = true;
            order.push(source);
        }
    }
    order
}

/// re917: recompute `batches`' bounds (made by [`PreparedMesh::new`] for a
/// mesh of the same topology) from `mesh`'s positions. A prepared index at
/// position `k` names the vertex of source index `mesh.indices[k]`, so each
/// batch covers the same source index positions.
pub(crate) fn refresh_bounds(batches: &mut [Batch], mesh: &MeshData) {
    for batch in batches {
        let mut bounds = Bounds::empty();
        for &source in &mesh.indices[batch.indices.start as usize..batch.indices.end as usize] {
            bounds.extend(mesh.vertices[source as usize].position);
        }
        batch.bounds = bounds;
    }
}

pub(crate) struct Frustum([Vec4; 6]);

impl Frustum {
    pub fn new(vp: Mat4) -> Self {
        let m = vp.transpose();
        // WebGPU's near plane is z=0 (not OpenGL's z=-w).
        Self([
            m.w_axis + m.x_axis,
            m.w_axis - m.x_axis,
            m.w_axis + m.y_axis,
            m.w_axis - m.y_axis,
            m.z_axis,
            m.w_axis - m.z_axis,
        ])
    }

    pub fn intersects(&self, bounds: &Bounds) -> bool {
        self.0.iter().all(|plane| {
            let positive = Vec3::new(
                if plane.x >= 0.0 {
                    bounds.max[0]
                } else {
                    bounds.min[0]
                },
                if plane.y >= 0.0 {
                    bounds.max[1]
                } else {
                    bounds.min[1]
                },
                if plane.z >= 0.0 {
                    bounds.max[2]
                } else {
                    bounds.min[2]
                },
            );
            let distance = plane.truncate().dot(positive) + plane.w;
            // Conservative tolerance at the plane, including large world
            // coordinates. Invalid cameras keep geometry rather than hide it.
            !distance.is_finite() || distance >= -1e-4 * plane.truncate().length()
        })
    }
}

pub(crate) fn visible_ranges(batches: &[Batch], vp: Mat4, cull: bool, out: &mut Vec<Range<u32>>) {
    out.clear();
    let frustum = Frustum::new(vp);
    for batch in batches {
        if !cull || frustum.intersects(&batch.bounds) {
            if let Some(last) = out
                .last_mut()
                .filter(|last| last.end == batch.indices.start)
            {
                last.end = batch.indices.end;
            } else {
                out.push(batch.indices.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preparation_preserves_attributes_order_and_winding() {
        let v = MeshVertex::new([1.0, 2.0, 3.0], [0.0, 1.0, 0.0], [0.4, 0.7, 0.3]);
        let mut edge = v;
        edge.normal = [1.0, 0.0, 0.0];
        let mesh = MeshData {
            vertices: vec![v, v, edge, MeshVertex::default()],
            indices: vec![0, 1, 2, 2, 0, 1],
        };
        let prepared = PreparedMesh::new(&mesh);
        assert_eq!(prepared.vertices.len(), 3);
        let reconstructed: Vec<_> = prepared
            .indices
            .iter()
            .map(|i| prepared.vertices[*i as usize])
            .collect();
        let original: Vec<_> = mesh
            .indices
            .iter()
            .map(|i| mesh.vertices[*i as usize])
            .collect();
        assert_eq!(reconstructed, original);
    }

    /// re917: gathering by the first-use order and refreshing the bounds
    /// equals preparing the deformed mesh again.
    #[test]
    fn fixed_topology_updates_match_a_fresh_preparation() {
        let mut seed = 17u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed
        };
        let count = 7000u32;
        let vertices: Vec<MeshVertex> = (0..count)
            .map(|i| MeshVertex::new([i as f32, 0., 1.], [0., 1., 0.], [0.5; 3]))
            .collect();
        // More than one batch, some vertices unused, repeats and a
        // non-sequential first use.
        let indices: Vec<u32> = (0..3 * 2048 * 2 + 30)
            .map(|_| next() % (count - 5))
            .collect();
        let mut mesh = MeshData { vertices, indices };
        let first = PreparedMesh::new(&mesh);
        let order = first_use_order(&mesh);
        let mut batches = first.batches;
        assert!(batches.len() > 2);
        // Deform every vertex.
        for (i, v) in mesh.vertices.iter_mut().enumerate() {
            v.position = [(i as f32 * 0.37).sin() * 50., i as f32 * 0.01, -(i as f32)];
            v.normal = [0., 0., 1.];
        }
        let again = PreparedMesh::new(&mesh);
        let gathered: Vec<MeshVertex> = order.iter().map(|s| mesh.vertices[*s as usize]).collect();
        assert_eq!(gathered, again.vertices);
        refresh_bounds(&mut batches, &mesh);
        assert_eq!(batches.len(), again.batches.len());
        for (a, b) in batches.iter().zip(&again.batches) {
            assert_eq!(a.indices, b.indices);
            assert_eq!(a.bounds.min, b.bounds.min);
            assert_eq!(a.bounds.max, b.bounds.max);
        }
    }

    #[test]
    fn frustum_handles_near_far_edges_and_camera_inside() {
        let f = Frustum::new(Mat4::IDENTITY);
        let box_at = |x, y, z| Bounds {
            min: [x, y, z],
            max: [x + 0.1, y + 0.1, z + 0.1],
        };
        assert!(f.intersects(&box_at(0.0, 0.0, 0.0)));
        assert!(!f.intersects(&box_at(2.0, 0.0, 0.0)));
        assert!(!f.intersects(&box_at(0.0, 0.0, -0.2)));
        assert!(!f.intersects(&box_at(0.0, 0.0, 1.1)));
        assert!(f.intersects(&box_at(1.0, 0.0, 0.0)));
        assert!(f.intersects(&Bounds {
            min: [-2.0; 3],
            max: [2.0; 3]
        }));
    }

    #[test]
    fn ranges_coalesce_without_bridging_hidden_batches() {
        let visible = Bounds {
            min: [0.0; 3],
            max: [0.1; 3],
        };
        let hidden = Bounds {
            min: [2.0; 3],
            max: [3.0; 3],
        };
        let batches = [visible, visible, hidden, visible]
            .into_iter()
            .enumerate()
            .map(|(i, bounds)| Batch {
                indices: i as u32 * 3..i as u32 * 3 + 3,
                bounds,
            })
            .collect::<Vec<_>>();
        let mut ranges = Vec::new();
        visible_ranges(&batches, Mat4::IDENTITY, true, &mut ranges);
        assert_eq!(ranges, vec![0..6, 9..12]);
        visible_ranges(&batches, Mat4::IDENTITY, false, &mut ranges);
        assert_eq!(ranges, vec![0..12]);
    }
}
