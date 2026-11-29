//! Character-creation preview ("dancer") assembly: the per-race file-ID
//! tables, track → skeleton binding, forward kinematics and CPU skinning.
//!
//! This lives in `formats` (not `asset-cache`) because it is a pure,
//! dependency-free function of the parsed data — exactly what the owned
//! proof numbers (skinned bounds, channel sums) validate — so the readers
//! and their end-to-end check stay in one crate and one test suite.
//! Consumers convert the results to engine space (×0.1, Y flipped) and to
//! their own math types.
//!
//! ## Binding
//! Bones are walked in index order; each takes `nT + nR + nS` consecutive
//! track channels in the order translation (3), rotation `(x, y, z, w)`
//! (4), scale (3). A channel value *replaces* the rest value. Bones with
//! no channels keep their rest transform. `local = T · R · S`,
//! `world = parent world · local`. The body root's translation channels
//! are the absolute world hip position; the head is a separate model
//! whose root channels carry its absolute world transform.
//!
//! ## Skinning
//! `skinned = Σ w · posedWorld[b] · inverse(restWorld[b]) · bind`; normals
//! use the linear 3×3 part only and are renormalised.

use std::path::{Path, PathBuf};

use crate::dmp::{Influence, Pack, Shape, Skeleton};
use crate::error::{FormatError, FormatResult};
use crate::ftable::FileTables;
use crate::sqle::{self, normalize_quat, PlaybackTrack};

/// Row-major 4×4 matrix acting on column vectors (`p' = M · p`); the
/// translation is in column 3.
pub type Mat4 = [[f32; 4]; 4];

pub const IDENTITY: Mat4 = [
    [1., 0., 0., 0.],
    [0., 1., 0., 0.],
    [0., 0., 1., 0.],
    [0., 0., 0., 1.],
];

pub fn mat_mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut m = [[0f32; 4]; 4];
    for (r, row) in m.iter_mut().enumerate() {
        for (c, v) in row.iter_mut().enumerate() {
            *v = (0..4).map(|k| a[r][k] * b[k][c]).sum();
        }
    }
    m
}

/// `translate(t) · rotate(q) · scale(s)` with `q = (x, y, z, w)`
/// normalised first.
pub fn trs(t: [f32; 3], q: [f32; 4], s: [f32; 3]) -> Mat4 {
    let [x, y, z, w] = normalize_quat(q);
    let r = [
        [
            1. - 2. * (y * y + z * z),
            2. * (x * y - z * w),
            2. * (x * z + y * w),
        ],
        [
            2. * (x * y + z * w),
            1. - 2. * (x * x + z * z),
            2. * (y * z - x * w),
        ],
        [
            2. * (x * z - y * w),
            2. * (y * z + x * w),
            1. - 2. * (x * x + y * y),
        ],
    ];
    let mut m = IDENTITY;
    for i in 0..3 {
        for j in 0..3 {
            m[i][j] = r[i][j] * s[j];
        }
        m[i][3] = t[i];
    }
    m
}

/// Inverse of an affine matrix (bottom row `0 0 0 1`); `None` when the
/// linear part is singular.
pub fn affine_inverse(m: &Mat4) -> Option<Mat4> {
    let a = |r: usize, c: usize| m[r][c];
    let det = a(0, 0) * (a(1, 1) * a(2, 2) - a(1, 2) * a(2, 1))
        - a(0, 1) * (a(1, 0) * a(2, 2) - a(1, 2) * a(2, 0))
        + a(0, 2) * (a(1, 0) * a(2, 1) - a(1, 1) * a(2, 0));
    if det.abs() < 1e-12 || !det.is_finite() {
        return None;
    }
    let inv_det = 1.0 / det;
    let mut r = IDENTITY;
    for (i, row) in r.iter_mut().take(3).enumerate() {
        for (j, v) in row.iter_mut().take(3).enumerate() {
            // Transposed cofactor (cyclic indices carry the sign).
            let (r0, r1) = ((j + 1) % 3, (j + 2) % 3);
            let (c0, c1) = ((i + 1) % 3, (i + 2) % 3);
            *v = (a(r0, c0) * a(r1, c1) - a(r0, c1) * a(r1, c0)) * inv_det;
        }
        row[3] = -(0..3).map(|k| row[k] * m[k][3]).sum::<f32>();
    }
    Some(r)
}

pub fn transform_point(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|r| m[r][0] * p[0] + m[r][1] * p[1] + m[r][2] * p[2] + m[r][3])
}

pub fn transform_vector(m: &Mat4, v: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|r| m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2])
}

/// Translation part of a matrix.
pub fn translation(m: &Mat4) -> [f32; 3] {
    [m[0][3], m[1][3], m[2][3]]
}

fn bad(msg: &'static str) -> FormatError {
    FormatError::InvalidDancer(msg)
}

/// A bone's local translation, `(x, y, z, w)` rotation and scale.
pub type LocalTrs = ([f32; 3], [f32; 4], [f32; 3]);

/// Per-bone local `(T, R, S)` after applying a track frame (or the rest
/// pose when `frame` is `None`). The frame must have exactly the
/// skeleton's channel count.
pub fn bone_locals(skel: &Skeleton, frame: Option<&[f32]>) -> FormatResult<Vec<LocalTrs>> {
    if let Some(f) = frame {
        if f.len() != skel.channel_count() {
            return Err(bad("track width differs from skeleton channel sum"));
        }
    }
    let mut ch = 0;
    let mut take = |n: u32, rest: &[f32]| -> Vec<f32> {
        match frame {
            Some(f) if n > 0 => {
                let v = f[ch..ch + n as usize].to_vec();
                ch += n as usize;
                v
            }
            _ => rest.to_vec(),
        }
    };
    Ok(skel
        .bones
        .iter()
        .map(|b| {
            let t = take(b.channels[0], &b.translation);
            let q = take(b.channels[1], &b.rotation);
            let s = take(b.channels[2], &b.scale);
            (
                [t[0], t[1], t[2]],
                [q[0], q[1], q[2], q[3]],
                [s[0], s[1], s[2]],
            )
        })
        .collect())
}

/// Bone world matrices for a track frame (`None` = rest pose).
pub fn world_matrices(skel: &Skeleton, frame: Option<&[f32]>) -> FormatResult<Vec<Mat4>> {
    let locals = bone_locals(skel, frame)?;
    let mut world: Vec<Mat4> = Vec::with_capacity(locals.len());
    for (b, (t, q, s)) in skel.bones.iter().zip(locals) {
        let local = trs(t, q, s);
        world.push(match b.parent {
            // Parents always precede children (validated by the parser).
            Some(p) => mat_mul(&world[p], &local),
            None => local,
        });
    }
    Ok(world)
}

/// Skinning matrices `posed[b] · inverse(rest[b])`.
pub fn skin_matrices(rest: &[Mat4], posed: &[Mat4]) -> FormatResult<Vec<Mat4>> {
    if rest.len() != posed.len() {
        return Err(bad("rest and posed bone counts differ"));
    }
    rest.iter()
        .zip(posed)
        .map(|(r, p)| {
            Ok(mat_mul(
                p,
                &affine_inverse(r).ok_or(bad("singular rest bone transform"))?,
            ))
        })
        .collect()
}

/// CPU-skinned vertex data of one shape.
#[derive(Debug, Clone, PartialEq)]
pub struct Skinned {
    pub positions: Vec<[f32; 3]>,
    pub normals: Option<Vec<[f32; 3]>>,
}

/// Skin a shape with its influences and skinning matrices.
pub fn skin_shape(
    shape: &Shape,
    influences: &[Vec<Influence>],
    skin: &[Mat4],
) -> FormatResult<Skinned> {
    if influences.len() != shape.vertex_count() {
        return Err(bad("influence count differs from vertex count"));
    }
    let blend = |v: usize, p: [f32; 3], point: bool| -> FormatResult<[f32; 3]> {
        let mut acc = [0f32; 3];
        for i in &influences[v] {
            let m = skin
                .get(i.bone as usize)
                .ok_or(bad("influence bone out of range"))?;
            let q = if point {
                transform_point(m, p)
            } else {
                transform_vector(m, p)
            };
            for k in 0..3 {
                acc[k] += i.weight * q[k];
            }
        }
        Ok(acc)
    };
    let positions = shape
        .positions
        .iter()
        .enumerate()
        .map(|(v, &p)| blend(v, p, true))
        .collect::<FormatResult<_>>()?;
    let normals = shape
        .normals
        .as_ref()
        .map(|ns| {
            ns.iter()
                .enumerate()
                .map(|(v, &n)| Ok(sqle::normalize3(blend(v, n, false)?)))
                .collect::<FormatResult<Vec<_>>>()
        })
        .transpose()?;
    Ok(Skinned { positions, normals })
}

/// Pose and skin every shape of a pack for one track frame.
pub fn skin_pack(pack: &Pack, frame: Option<&[f32]>) -> FormatResult<Vec<Skinned>> {
    let rest = world_matrices(&pack.skeleton, None)?;
    let posed = world_matrices(&pack.skeleton, frame)?;
    let skin = skin_matrices(&rest, &posed)?;
    pack.shapes
        .iter()
        .zip(&pack.influences)
        .map(|(s, i)| skin_shape(s, i, &skin))
        .collect()
}

/// Preview race order.
pub const RACES: [&str; 8] = [
    "Hume M", "Hume F", "Elvaan M", "Elvaan F", "Taru M", "Taru F", "Mithra", "Galka",
];
/// Model base file IDs per race (DMB at an ID, DMP at ID + 1).
pub const MODEL_BASE: [u32; 8] = [31184, 31164, 31124, 31104, 31244, 31224, 31204, 31144];
/// Track base file IDs per race.
pub const TRACK_BASE: [u32; 8] = [31496, 31438, 31322, 31264, 31670, 31612, 31554, 31380];
/// Sound-event timeline file ID = this + race.
pub const SOUND_TIMELINE_BASE: u32 = 31728;
/// Sound bank file ID = this + race.
pub const SOUND_BANK_BASE: u32 = 31736;
/// Faces per race.
pub const FACES: u32 = 8;

/// File IDs of one race's preview set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviewIds {
    pub race: usize,
}

impl PreviewIds {
    pub fn new(race: usize) -> Option<Self> {
        (race < 8).then_some(Self { race })
    }
    /// Body DMB (DMP = +1).
    pub fn body(&self) -> u32 {
        MODEL_BASE[self.race] + 2
    }
    /// Alternate-mode body DMB.
    pub fn alternate_body(&self) -> u32 {
        MODEL_BASE[self.race]
    }
    /// Head DMB for face `f` (0–7).
    pub fn head(&self, face: u32) -> u32 {
        MODEL_BASE[self.race] + 4 + 2 * face
    }
    /// Camera `cam` (0/1) vertical-FOV track.
    pub fn camera_fov(&self, cam: u32) -> u32 {
        TRACK_BASE[self.race] + 2 * cam
    }
    /// Camera `cam` (0/1) path track.
    pub fn camera_path(&self, cam: u32) -> u32 {
        TRACK_BASE[self.race] + 2 * cam + 1
    }
    pub fn body_performance(&self) -> u32 {
        TRACK_BASE[self.race] + 8
    }
    pub fn body_idle(&self) -> u32 {
        TRACK_BASE[self.race] + 9
    }
    pub fn face_performance(&self, face: u32) -> u32 {
        TRACK_BASE[self.race] + 14 + 6 * face
    }
    pub fn face_idle(&self, face: u32) -> u32 {
        TRACK_BASE[self.race] + 15 + 6 * face
    }
    pub fn sound_timeline(&self) -> u32 {
        SOUND_TIMELINE_BASE + self.race as u32
    }
    pub fn sound_bank(&self) -> u32 {
        SOUND_BANK_BASE + self.race as u32
    }
}

/// Reads preview files from an install through `FTABLE`.
pub struct Source {
    root: PathBuf,
    tables: FileTables,
}

impl Source {
    pub fn open(root: &Path) -> FormatResult<Self> {
        Ok(Self {
            root: root.to_owned(),
            tables: FileTables::open(root)?,
        })
    }

    pub fn path(&self, id: u32) -> FormatResult<PathBuf> {
        let r = self
            .tables
            .resolve(id as usize)
            .ok_or(bad("file ID not owned by any table"))?;
        Ok(FileTables::path_for(&self.root, &r))
    }

    pub fn read(&self, id: u32) -> FormatResult<Vec<u8>> {
        Ok(std::fs::read(self.path(id)?)?)
    }

    pub fn track(&self, id: u32) -> FormatResult<PlaybackTrack> {
        sqle::parse_playback(&self.read(id)?)
    }

    pub fn pack(&self, dmb_id: u32) -> FormatResult<Pack> {
        crate::dmp::parse_pack(&self.read(dmb_id + 1)?)
    }

    pub fn dmb(&self, dmb_id: u32) -> FormatResult<crate::dmb::Dmb> {
        crate::dmb::parse(&self.read(dmb_id)?)
    }

    pub fn timeline(&self, id: u32) -> FormatResult<crate::oc::Timeline> {
        crate::oc::parse(&self.read(id)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dmp;
    use crate::sqle::CameraPose;

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-4)
    }

    #[test]
    fn trs_and_inverse_roundtrip() {
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let m = trs([1., 2., 3.], [0., s, 0., s], [2., 2., 2.]);
        // 90° about Y maps +X to −Z, then scale 2, then translate.
        assert!(close(transform_point(&m, [1., 0., 0.]), [1., 2., 1.]));
        let i = affine_inverse(&m).unwrap();
        let id = mat_mul(&m, &i);
        for r in 0..4 {
            for c in 0..4 {
                assert!((id[r][c] - IDENTITY[r][c]).abs() < 1e-5);
            }
        }
        assert!(affine_inverse(&trs([0.; 3], [0., 0., 0., 1.], [0., 1., 1.])).is_none());
    }

    #[test]
    fn frame_values_replace_rest_and_chain_to_children() {
        let pack = dmp::parse_pack(&dmp::tests::pack_bytes()).unwrap();
        let sk = &pack.skeleton;
        let rest = world_matrices(sk, None).unwrap();
        assert!(close(translation(&rest[1]), [0., 2., 0.]));
        // Root moved to (5,0,0) and rotated 90° about Z; child rest offset
        // (0,1,0) then lands at (4,0,0).
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let frame = [5., 0., 0., 0., 0., s, s, 0., 0., 0., 1.];
        let posed = world_matrices(sk, Some(&frame)).unwrap();
        assert!(close(translation(&posed[0]), [5., 0., 0.]));
        assert!(close(translation(&posed[1]), [4., 0., 0.]));
        assert!(world_matrices(sk, Some(&frame[..10])).is_err());

        // Rest-pose skinning reproduces the bind positions.
        let same = skin_pack(&pack, None).unwrap();
        for (a, b) in same[0].positions.iter().zip(&pack.shapes[0].positions) {
            assert!(close(*a, *b));
        }
        // Posed: vertex 0 is fully on the root: bind (0,0,0) is 1 unit
        // below the rest root at (0,1,0); posed root at (5,0,0) rotated 90°
        // about Z maps (0,−1,0) to (1,0,0) → (6,0,0).
        let posed = skin_pack(&pack, Some(&frame)).unwrap();
        assert!(
            close(posed[0].positions[0], [6., 0., 0.]),
            "{:?}",
            posed[0].positions[0]
        );
        let n = posed[0].normals.as_ref().unwrap()[0];
        assert!(close(n, [0., 0., 1.]));
    }

    #[test]
    fn preview_ids_follow_the_tables() {
        let h = PreviewIds::new(0).unwrap();
        assert_eq!(h.body(), 31186);
        assert_eq!(h.head(0), 31188);
        assert_eq!(h.camera_path(0), 31497);
        assert_eq!(h.body_performance(), 31504);
        assert_eq!(h.face_idle(0), 31511);
        assert_eq!(PreviewIds::new(7).unwrap().sound_timeline(), 31735);
        assert!(PreviewIds::new(8).is_none());
    }

    fn owned() -> Option<Source> {
        let root = std::env::var_os("FFXI_DATA_DIR")?;
        Some(Source::open(Path::new(&root)).expect("FTABLE"))
    }

    fn rel(src: &Source, id: u32) -> String {
        let p = src.path(id).unwrap();
        let s = p.to_string_lossy();
        s[s.find("ROM").unwrap()..].to_owned()
    }

    /// Owned-data proof numbers; runs only with FFXI_DATA_DIR set.
    #[test]
    fn owned_hume_m_tracks_and_camera() {
        let Some(src) = owned() else {
            return;
        };
        let ids = PreviewIds::new(0).unwrap();
        assert_eq!(rel(&src, ids.camera_path(0)), "ROM/66/9.DAT");
        let bytes = src.read(ids.camera_path(0)).unwrap();
        assert_eq!(bytes.len(), 57_704);
        let cam = sqle::parse_playback(&bytes).unwrap();
        assert_eq!(cam.channel_count, 16);
        assert_eq!(cam.frame_count, 2387);
        assert!((cam.time_span - 79.5333).abs() < 1e-3);
        assert!(cam.header.comment.contains("frames=2387"));
        let fov = src.track(ids.camera_fov(0)).unwrap();
        assert_eq!(src.read(ids.camera_fov(0)).unwrap().len(), 137);
        assert_eq!(fov.channel_count, 1);
        assert!((10.0..60.0).contains(&fov.value(0, 0).unwrap()));

        let body = src.track(ids.body_performance()).unwrap();
        assert_eq!(body.channel_count, 299);
        let pose = CameraPose::from_sample(cam.frame(0)).unwrap();
        let root = [body.frame(0)[0], body.frame(0)[1], body.frame(0)[2]];
        assert!(
            close_tol(pose.eye, [9.6, 3.8, -87.5], 0.1),
            "{:?}",
            pose.eye
        );
        assert!(close_tol(root, [9.1, 10.0, -25.4], 0.1), "{root:?}");
        let v = sqle::sub3(root, pose.eye);
        let d = sqle::dot3(v, v).sqrt();
        assert!((d - 62.5).abs() < 0.2, "eye-root distance {d}");
        let cos = sqle::dot3(sqle::normalize3(v), pose.forward());
        assert!(cos > 0.99, "{cos}");
        // Every frame: distance stays plausible, axes near orthonormal.
        for f in 0..cam.frame_count {
            let p = CameraPose::from_sample(cam.frame(f)).unwrap();
            let r = &body.frame(f)[..3];
            let v = sqle::sub3([r[0], r[1], r[2]], p.eye);
            let d = sqle::dot3(v, v).sqrt();
            assert!((4.0..170.0).contains(&d), "frame {f} distance {d}");
            assert!(sqle::dot3(p.right, p.up).abs() < 0.1);
            let o = p.orthonormalized();
            assert!(sqle::dot3(o.right, o.up).abs() < 1e-5);
        }
        // Interpolated quaternions stay unit length.
        let s = body.sample(12.345);
        let q = &s[3..7];
        assert!((q.iter().map(|v| v * v).sum::<f32>().sqrt() - 1.0).abs() < 1e-5);
        // Idle loops close up to quantisation drift (the root height
        // channel ends ~0.002 preview units from its start).
        let idle = src.track(ids.body_idle()).unwrap();
        assert_eq!(idle.frame_count, 121);
        let last = idle.frame(idle.frame_count - 1);
        let gap = idle
            .frame(0)
            .iter()
            .zip(last)
            .enumerate()
            .map(|(c, (a, b))| ((a - b).abs(), c))
            .fold((0f32, 0), |m, x| if x.0 > m.0 { x } else { m });
        assert!(gap.0 < 5e-3, "idle loop gap {gap:?}");
        let widths: std::collections::BTreeSet<u8> =
            idle.encodings.iter().map(|e| e.bits).collect();
        assert_eq!(widths.into_iter().collect::<Vec<_>>(), [0, 2, 4, 8, 16]);
    }

    fn close_tol(a: [f32; 3], b: [f32; 3], t: f32) -> bool {
        a.iter().zip(&b).all(|(x, y)| (x - y).abs() < t)
    }

    #[test]
    fn owned_hume_m_body_model_and_skinning() {
        let Some(src) = owned() else {
            return;
        };
        let ids = PreviewIds::new(0).unwrap();
        assert_eq!(rel(&src, ids.body()), "ROM/63/82.DAT");
        let pack = src.pack(ids.body()).unwrap();
        assert_eq!(pack.name, "RThumBS");
        assert_eq!(pack.shapes.len(), 6);
        assert_eq!(pack.skeleton.bones.len(), 89);
        let s0 = &pack.shapes[0];
        assert_eq!(s0.vertex_count(), 208);
        assert_eq!(s0.stored_triangle_count(), 354);
        assert_eq!(s0.primitives.len(), 47);
        for s in &pack.shapes {
            assert_eq!(
                Some(s.stored_triangle_count()),
                s.header.comment_triangle_count()
            );
            assert!(!s.triangles().is_empty());
        }
        let (lo, hi) = crate::dmp::bounds(
            &pack
                .shapes
                .iter()
                .flat_map(|s| s.positions.clone())
                .collect::<Vec<_>>(),
        )
        .unwrap();
        assert!(
            lo[1].abs() < 0.2 && (hi[1] - 15.8).abs() < 0.2,
            "{lo:?} {hi:?}"
        );

        let body = src.track(ids.body_performance()).unwrap();
        let at = |f: usize| {
            let sk = skin_pack(&pack, Some(body.frame(f))).unwrap();
            let all: Vec<_> = sk.iter().flat_map(|s| s.positions.clone()).collect();
            crate::dmp::bounds(&all).unwrap()
        };
        let (lo, hi) = at(0);
        assert!(
            lo[1].abs() < 0.3 && (hi[1] - 15.6).abs() < 0.3,
            "{lo:?} {hi:?}"
        );
        assert!((lo[0] - 6.0).abs() < 0.3 && (hi[0] - 12.3).abs() < 0.3);
        assert!((lo[2] + 26.5).abs() < 0.3 && (hi[2] + 23.4).abs() < 0.3);
        let (_, hi) = at(900);
        assert!((hi[1] - 8.3).abs() < 0.3, "{hi:?}");

        let dmb = src.dmb(ids.body()).unwrap();
        assert_eq!(dmb.shader_indices, (0..6).collect::<Vec<_>>());
        assert_eq!(dmb.name_walk_delta, 0);
        let t0 = &dmb.textures[0];
        assert_eq!((t0.width, t0.height, t0.bpp), (512, 512, 4));
        assert_eq!(dmb.texture_rgba8(0, true).unwrap().len(), 512 * 512 * 4);
        assert!(dmb
            .files
            .iter()
            .any(|f| f.path == "RThumBSTex/RThumBS1A.rgb"));
        assert!(dmb.tags.iter().any(|t| t.name == "Jhip"));
        for s in &dmb.shader_indices {
            assert!(dmb.shader_name(*s).unwrap().contains("CHG1"));
        }
    }

    #[test]
    fn owned_hume_m_head_variants_and_face_binding() {
        let Some(src) = owned() else {
            return;
        };
        let ids = PreviewIds::new(0).unwrap();
        assert_eq!(rel(&src, ids.head(0)), "ROM/63/84.DAT");
        let dmb = src.dmb(ids.head(0)).unwrap();
        assert_eq!(dmb.shader_indices, [0, 2, 2, 4, 5, 7]);
        // The mouth is an 8-bit indexed image with a trailing RGBA palette.
        let mouth = dmb.shaders[dmb.shader_by_name("mouthMT").unwrap()]
            .base_texture
            .unwrap();
        let p = dmb.textures[mouth].palette().unwrap();
        assert_eq!(
            (&p[7 * 4..8 * 4], &p[182 * 4..183 * 4]),
            (&[25, 14, 10, 255][..], &[87, 54, 44, 255][..])
        );
        let rgba = dmb.texture_rgba8(mouth, false).unwrap();
        let src_px = dmb.texture_bytes(mouth).unwrap();
        assert_eq!(
            &rgba[..4],
            &p[src_px[0] as usize * 4..src_px[0] as usize * 4 + 4]
        );
        assert!(rgba.as_chunks::<4>().0.iter().any(|q| q[0] > q[2] + 20));
        let v1 = dmb.shader_indices_for_variant(1);
        let v2 = dmb.shader_indices_for_variant(2);
        assert_eq!(v1, dmb.shader_indices);
        assert_ne!(v1, v2);
        let face1 = dmb.shader_by_name("faceCHG1MT").unwrap();
        let face2 = dmb.shader_by_name("faceCHG2MT").unwrap();
        assert_eq!(dmb.shaders[face1].base_texture, Some(0));
        assert_eq!(dmb.shaders[face2].base_texture, Some(3));
        assert_eq!(v2[0], face2);

        let head = src.pack(ids.head(0)).unwrap();
        assert_eq!(head.skeleton.bones.len(), 97);
        let face = src.track(ids.face_performance(0)).unwrap();
        assert_eq!(face.channel_count, head.skeleton.channel_count());
        // The head root follows body bone 3.
        let body_pack = src.pack(ids.body()).unwrap();
        let body = src.track(ids.body_performance()).unwrap();
        for f in (0..body.frame_count).step_by(300) {
            let bw = world_matrices(&body_pack.skeleton, Some(body.frame(f))).unwrap();
            let hw = world_matrices(&head.skeleton, Some(face.frame(f))).unwrap();
            let d = sqle::sub3(translation(&bw[3]), translation(&hw[0]));
            assert!(sqle::dot3(d, d).sqrt() < 0.1, "frame {f}");
        }
    }

    /// The tail-string rule yields well-formed names on every model.
    fn check_names(d: &crate::dmb::Dmb) {
        assert_eq!(d.tags.len(), d.counts.tags);
        assert_eq!(d.files.len(), d.counts.files);
        for f in &d.files {
            assert!(f.path.contains('/'), "{f:?}");
            let leaf = f.path.rsplit('/').next().unwrap();
            assert!(leaf.contains('.') && !leaf.starts_with('.'), "{f:?}");
        }
        for t in &d.tags {
            assert!(!t.name.contains('/') && !t.name.is_empty(), "{t:?}");
        }
        for s in &d.shaders {
            if let Some(b) = s.base_texture {
                assert!(d.texture_bytes(b).is_some());
            }
        }
    }

    /// byteCount = ceil((frameCount − 1) · bits / 8) for every coded channel.
    fn check_byte_counts(t: &PlaybackTrack) {
        for e in &t.encodings {
            if e.bits != 0 {
                assert_eq!(
                    e.byte_count,
                    ((t.frame_count - 1) * e.bits as usize).div_ceil(8)
                );
            }
        }
    }

    #[test]
    fn owned_every_race_binds_tracks_and_parses_models() {
        let Some(src) = owned() else {
            return;
        };
        let want_body = [299, 299, 299, 299, 251, 251, 407, 389];
        let want_frames = [2387, 1808, 1237, 2301, 1624, 1315, 3001, 1726];
        for race in 0..8 {
            let ids = PreviewIds::new(race).unwrap();
            let body = src.pack(ids.body()).unwrap();
            let perf = src.track(ids.body_performance()).unwrap();
            let idle = src.track(ids.body_idle()).unwrap();
            assert_eq!(perf.channel_count, want_body[race], "race {race}");
            assert_eq!(perf.channel_count, body.skeleton.channel_count());
            assert_eq!(idle.channel_count, body.skeleton.channel_count());
            assert_eq!(perf.frame_count, want_frames[race], "race {race}");
            skin_pack(&body, Some(perf.frame(0))).unwrap();
            let dmb = src.dmb(ids.body()).unwrap();
            assert_eq!(dmb.shader_indices.len(), body.shapes.len());
            check_names(&dmb);
            for t in [&perf, &idle] {
                check_byte_counts(t);
            }
            if dmb.name_walk_delta != 0 {
                eprintln!("race {race} body: name walk delta {}", dmb.name_walk_delta);
            }
            for cam in 0..2 {
                let c = src.track(ids.camera_path(cam)).unwrap();
                assert_eq!(c.channel_count, 16);
                assert_eq!(src.track(ids.camera_fov(cam)).unwrap().channel_count, 1);
            }
            for face in 0..FACES {
                let head = src.pack(ids.head(face)).unwrap();
                let hd = src.dmb(ids.head(face)).unwrap();
                assert_eq!(hd.shader_indices.len(), head.shapes.len());
                check_names(&hd);
                for id in [ids.face_performance(face), ids.face_idle(face)] {
                    let t = src.track(id).unwrap();
                    check_byte_counts(&t);
                    assert_eq!(
                        t.channel_count,
                        head.skeleton.channel_count(),
                        "race {race} face {face}"
                    );
                }
            }
            let tl = src.timeline(ids.sound_timeline()).unwrap();
            assert_eq!(tl.tracks.len(), 6);
            assert!(tl.tracks[0].events.iter().all(|e| e.sound_name().is_some()));
            if race == 0 {
                assert_eq!(rel(&src, ids.sound_timeline()), "ROM/67/108.DAT");
                let t0 = &tl.tracks[0].events;
                assert_eq!(t0.len(), 122);
                assert_eq!(t0.first().unwrap().frame, 345);
                assert_eq!(t0.last().unwrap().frame, 1884);
            }
        }
        // FTABLE, not a linear offset, places Taru M's tracks.
        assert_eq!(rel(&src, 31678), "ROM/67/58.DAT");
    }
}
