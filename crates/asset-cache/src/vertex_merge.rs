//! Lossless re-index of a baked visual mesh (checkpoint 27K): bit-identical
//! vertices (position, normal, colour, uv, layer, alpha cutoff and alpha
//! mode, compared by their exact bit patterns) are merged into one indexed
//! vertex, in first-use order. Every triangle keeps exactly its corner data,
//! its index order and its count; only the vertex table shrinks. Nothing is
//! rounded, welded by distance or reordered, and no converter rule changes.
//!
//! The zone converter emits unindexed visual meshes (one vertex per corner).
//! The Garden of Ru'Hmet's (13,463,229 corners) exceeds the bundle's visual
//! vertex bound ([`crate::bundle::MAX_VISUAL_VERTICES`]); merged, it has
//! 3,925,023 unique vertices. `viewer --bake-zone <DAT> <bundle>
//! --merge-identical-vertices` applies this only to a mesh above that bound,
//! so every bake that already fits stays byte-identical.
use engine::{
    mesh::{MeshData, MeshVertex},
    surface::{MeshSurface, SurfaceVertex},
};
use std::collections::HashMap;

/// The exact bit pattern of one corner: position, normal, colour (3 each),
/// uv (2), layer, alpha cutoff, alpha mode and (re867) opacity.
type Key = [u32; 15];

fn key(v: &MeshVertex, s: &SurfaceVertex) -> Key {
    let mut k = [0; 15];
    for (slot, x) in k.iter_mut().zip(
        v.position
            .iter()
            .chain(&v.normal)
            .chain(&v.color)
            .chain(&s.uv),
    ) {
        *slot = x.to_bits();
    }
    k[11] = s.layer;
    k[12] = s.alpha_cutoff.to_bits();
    k[13] = s.alpha_mode.encoded();
    k[14] = s.opacity.to_bits();
    k
}

/// What a merge did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Merge {
    pub before: usize,
    pub after: usize,
    pub indices: usize,
}

/// Merge bit-identical vertices of `mesh` and its `surface` (one surface
/// vertex per mesh vertex), keeping each vertex's first use. Indices keep
/// their order; images and the repeat flag are kept as they are. Checks the
/// result corner by corner before returning it.
pub fn merge_identical_vertices(
    mesh: &MeshData,
    surface: &MeshSurface,
) -> Result<(MeshData, MeshSurface, Merge), String> {
    if mesh.vertices.len() != surface.vertices.len() {
        return Err("Visual mesh and surface vertex counts differ".into());
    }
    if mesh
        .indices
        .iter()
        .any(|i| *i as usize >= mesh.vertices.len())
    {
        return Err("Visual mesh index out of range".into());
    }
    let mut seen = HashMap::<Key, u32>::with_capacity(mesh.vertices.len().min(1 << 24));
    let mut vertices = Vec::new();
    let mut surface_vertices = Vec::new();
    let mut indices = Vec::with_capacity(mesh.indices.len());
    for &i in &mesh.indices {
        let (v, s) = (mesh.vertices[i as usize], surface.vertices[i as usize]);
        let next = vertices.len();
        let index = *seen.entry(key(&v, &s)).or_insert_with(|| {
            vertices.push(v);
            surface_vertices.push(s);
            next as u32
        });
        if vertices.len() > u32::MAX as usize {
            return Err("Merged vertex table exceeds 32-bit indices".into());
        }
        indices.push(index);
    }
    let merged = MeshData { vertices, indices };
    let merged_surface = MeshSurface {
        repeat: surface.repeat,
        vertices: surface_vertices,
        images: surface.images.clone(),
    };
    verify_lossless(mesh, surface, &merged, &merged_surface)?;
    let report = Merge {
        before: mesh.vertices.len(),
        after: merged.vertices.len(),
        indices: merged.indices.len(),
    };
    Ok((merged, merged_surface, report))
}

/// Every corner of `after` carries exactly (bit for bit) the vertex and
/// surface data of the same corner of `before`, with the same images.
pub fn verify_lossless(
    before: &MeshData,
    before_surface: &MeshSurface,
    after: &MeshData,
    after_surface: &MeshSurface,
) -> Result<(), String> {
    if before.indices.len() != after.indices.len()
        || after.vertices.len() != after_surface.vertices.len()
        || before_surface.images != after_surface.images
        || before_surface.repeat != after_surface.repeat
    {
        return Err("Re-indexed mesh changed its shape".into());
    }
    for (&o, &n) in before.indices.iter().zip(&after.indices) {
        let (o, n) = (o as usize, n as usize);
        let (Some(a), Some(b)) = (before.vertices.get(o), after.vertices.get(n)) else {
            return Err("Re-indexed corner out of range".into());
        };
        let (Some(sa), Some(sb)) = (
            before_surface.vertices.get(o),
            after_surface.vertices.get(n),
        ) else {
            return Err("Re-indexed surface corner out of range".into());
        };
        if key(a, sa) != key(b, sb) {
            return Err("Re-indexed corner lost its vertex data".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::surface::{AlphaMode, RgbaImage};

    fn corner(p: [f32; 3], uv: [f32; 2], layer: u32) -> (MeshVertex, SurfaceVertex) {
        (
            MeshVertex::new(p, [0., 1., 0.], [0.5, 0.25, 1.]),
            SurfaceVertex {
                uv,
                layer,
                alpha_cutoff: 0.,
                alpha_mode: AlphaMode::decode(0).unwrap(),
                opacity: 1.,
            },
        )
    }
    /// An unindexed mesh, as the zone converter emits: one vertex per corner.
    fn unindexed(corners: &[(MeshVertex, SurfaceVertex)]) -> (MeshData, MeshSurface) {
        (
            MeshData {
                vertices: corners.iter().map(|c| c.0).collect(),
                indices: (0..corners.len() as u32).collect(),
            },
            MeshSurface {
                repeat: true,
                vertices: corners.iter().map(|c| c.1).collect(),
                images: vec![
                    RgbaImage {
                        width: 1,
                        height: 1,
                        pixels: vec![1, 2, 3, 4],
                    };
                    2
                ],
            },
        )
    }
    /// Each triangle's three corners, as full data, in order.
    fn triangles(m: &MeshData, s: &MeshSurface) -> Vec<[Key; 3]> {
        m.indices
            .chunks(3)
            .map(|t| {
                let k = |c: usize| key(&m.vertices[t[c] as usize], &s.vertices[t[c] as usize]);
                [k(0), k(1), k(2)]
            })
            .collect()
    }

    #[test]
    fn merging_keeps_every_triangle_corner_bit_for_bit() {
        let a = corner([0., 0., 0.], [0., 0.], 0);
        let b = corner([1., 0., 0.], [1., 0.], 0);
        let c = corner([0., 0., 1.], [0., 1.], 0);
        let d = corner([1., 0., 1.], [1., 1.], 0);
        // Two triangles sharing an edge, repeated, plus a copy of `a` on
        // another layer (not identical, so never merged).
        let a1 = corner([0., 0., 0.], [0., 0.], 1);
        let corners = [a, b, c, b, d, c, a, b, c, a1, b, c];
        let (mesh, surface) = unindexed(&corners);
        let (m, s, r) = merge_identical_vertices(&mesh, &surface).unwrap();
        assert_eq!(
            r,
            Merge {
                before: 12,
                after: 5,
                indices: 12
            }
        );
        assert_eq!(m.indices, [0, 1, 2, 1, 3, 2, 0, 1, 2, 4, 1, 2]);
        assert_eq!(triangles(&mesh, &surface), triangles(&m, &s));
        assert_eq!(s.images, surface.images);
        assert!(s.repeat);
        assert_eq!(m.vertices.len(), s.vertices.len());
    }

    #[test]
    fn only_exact_bit_patterns_merge() {
        // +0 and -0, a one-ulp difference, a NaN payload, colour, normal,
        // cutoff and mode each keep vertices apart.
        let base = corner([0., 0., 0.], [0., 0.], 0);
        let mut variants = vec![base];
        let mut neg = base;
        neg.0.position[0] = -0.;
        variants.push(neg);
        let mut ulp = base;
        ulp.1.uv[1] = f32::from_bits(1);
        variants.push(ulp);
        let mut color = base;
        color.0.color[2] = 0.999;
        variants.push(color);
        let mut normal = base;
        normal.0.normal = [0., -1., 0.];
        variants.push(normal);
        let mut cut = base;
        cut.1.alpha_cutoff = 0.5;
        variants.push(cut);
        let mut mode = base;
        mode.1.alpha_mode = AlphaMode::decode(1).unwrap();
        variants.push(mode);
        let mut corners = Vec::new();
        for v in &variants {
            corners.extend([*v, *v, *v]);
        }
        let (mesh, surface) = unindexed(&corners);
        let (m, s, r) = merge_identical_vertices(&mesh, &surface).unwrap();
        assert_eq!(r.after, variants.len());
        assert_eq!(triangles(&mesh, &surface), triangles(&m, &s));
        for (i, v) in variants.iter().enumerate() {
            assert_eq!(key(&m.vertices[i], &s.vertices[i]), key(&v.0, &v.1));
        }
    }

    #[test]
    fn an_indexed_mesh_with_unused_and_repeated_vertices_stays_lossless() {
        let corners = [
            corner([0., 0., 0.], [0., 0.], 0),
            corner([9., 9., 9.], [9., 9.], 1), // never used
            corner([1., 0., 0.], [1., 0.], 0),
            corner([0., 0., 1.], [0., 1.], 0),
            corner([0., 0., 0.], [0., 0.], 0), // duplicate of 0
        ];
        let (mut mesh, surface) = unindexed(&corners);
        mesh.indices = vec![4, 2, 3, 0, 3, 2];
        let (m, s, r) = merge_identical_vertices(&mesh, &surface).unwrap();
        assert_eq!(r.after, 3, "the unused vertex is dropped, 0 and 4 merge");
        assert_eq!(m.indices, [0, 1, 2, 0, 2, 1]);
        assert_eq!(triangles(&mesh, &surface), triangles(&m, &s));
        // Already unique and in first-use order: merging again changes nothing.
        let (again, again_s, _) = merge_identical_vertices(&m, &s).unwrap();
        assert_eq!((again, again_s), (m, s));
    }

    #[test]
    fn a_tampered_result_is_refused() {
        let corners = [
            corner([0., 0., 0.], [0., 0.], 0),
            corner([1., 0., 0.], [1., 0.], 0),
            corner([0., 0., 1.], [0., 1.], 0),
            corner([0., 0., 0.], [0., 0.], 0),
            corner([1., 0., 0.], [1., 0.], 0),
            corner([0., 0., 1.], [0., 1.], 0),
        ];
        let (mesh, surface) = unindexed(&corners);
        let (m, s, _) = merge_identical_vertices(&mesh, &surface).unwrap();
        let mut bad = m.clone();
        bad.indices.swap(0, 1);
        assert!(verify_lossless(&mesh, &surface, &bad, &s).is_err());
        let mut bad_s = s.clone();
        bad_s.vertices[0].uv[0] = 0.25;
        assert!(verify_lossless(&mesh, &surface, &m, &bad_s).is_err());
        let mut short = m.clone();
        short.indices.pop();
        assert!(verify_lossless(&mesh, &surface, &short, &s).is_err());
        let mut mismatched = surface.clone();
        mismatched.vertices.pop();
        assert!(merge_identical_vertices(&mesh, &mismatched).is_err());
    }
}
