//! CPU-side mesh data shared between the format readers, the asset cache, and
//! the GPU renderer. Kept deliberately plain: positions, normals, a baked
//! vertex color, and a `u32` index list. Nothing here knows about FFXI.

use bytemuck::{Pod, Zeroable};

/// One vertex as uploaded to the GPU. `repr(C)` and `Pod` so the renderer can
/// cast a slice straight into a vertex buffer.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct MeshVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
}

impl MeshVertex {
    pub fn new(position: [f32; 3], normal: [f32; 3], color: [f32; 3]) -> Self {
        Self {
            position,
            normal,
            color,
        }
    }
}

/// Axis-aligned bounds of a mesh (or of a set of points).
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Bounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Bounds {
    /// Empty bounds that grow correctly under [`Bounds::extend`].
    pub fn empty() -> Self {
        Self {
            min: [f32::INFINITY; 3],
            max: [f32::NEG_INFINITY; 3],
        }
    }

    pub fn is_empty(&self) -> bool {
        self.min[0] > self.max[0]
    }

    pub fn extend(&mut self, point: [f32; 3]) {
        for (axis, value) in point.iter().enumerate() {
            self.min[axis] = self.min[axis].min(*value);
            self.max[axis] = self.max[axis].max(*value);
        }
    }

    pub fn center(&self) -> [f32; 3] {
        [
            0.5 * (self.min[0] + self.max[0]),
            0.5 * (self.min[1] + self.max[1]),
            0.5 * (self.min[2] + self.max[2]),
        ]
    }

    pub fn size(&self) -> [f32; 3] {
        [
            self.max[0] - self.min[0],
            self.max[1] - self.min[1],
            self.max[2] - self.min[2],
        ]
    }
}

/// A single triangle-list mesh: `indices.len()` is a multiple of three and
/// indexes into `vertices`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
    pub vertices: Vec<MeshVertex>,
    pub indices: Vec<u32>,
}

impl MeshData {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn bounds(&self) -> Option<Bounds> {
        let mut bounds = Bounds::empty();
        for vertex in &self.vertices {
            bounds.extend(vertex.position);
        }
        (!bounds.is_empty()).then_some(bounds)
    }

    /// Append one triangle with a shared normal and color.
    pub fn push_triangle(
        &mut self,
        a: [f32; 3],
        b: [f32; 3],
        c: [f32; 3],
        normal: [f32; 3],
        color: [f32; 3],
    ) {
        let base = self.vertices.len() as u32;
        self.vertices.push(MeshVertex::new(a, normal, color));
        self.vertices.push(MeshVertex::new(b, normal, color));
        self.vertices.push(MeshVertex::new(c, normal, color));
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    /// Concatenate another mesh, offsetting its indices.
    pub fn append(&mut self, other: &MeshData) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&other.vertices);
        self.indices
            .extend(other.indices.iter().map(|index| index + base));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_cover_all_vertices() {
        let mut mesh = MeshData::new();
        mesh.push_triangle(
            [-1.0, 0.0, 2.0],
            [3.0, 0.0, -1.0],
            [0.0, 5.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 1.0],
        );
        let bounds = mesh.bounds().unwrap();
        assert_eq!(bounds.min, [-1.0, 0.0, -1.0]);
        assert_eq!(bounds.max, [3.0, 5.0, 2.0]);
        assert_eq!(mesh.triangle_count(), 1);
    }

    #[test]
    fn append_offsets_indices() {
        let mut mesh = MeshData::new();
        mesh.push_triangle(
            [0.0; 3],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0; 3],
        );
        let mut copy = mesh.clone();
        mesh.append(&copy);
        assert_eq!(mesh.vertices.len(), 6);
        assert_eq!(mesh.indices, vec![0, 1, 2, 3, 4, 5]);
        copy.append(&mesh);
        assert_eq!(copy.indices.len(), 9);
    }
}
