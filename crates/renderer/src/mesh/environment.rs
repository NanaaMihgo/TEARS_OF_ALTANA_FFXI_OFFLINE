//! An environment (reflection) map over a textured mesh: a second texture
//! stage whose coordinates are the fragment's camera-space normal (x
//! right, y up, z into the screen) through a texture matrix, the map's
//! colour times a tint added to the surface colour scaled by the surface's
//! alpha (the alpha is unchanged), before fog. It is the stage the owned
//! client draws over some effect meshes (the particle environment layer);
//! the caller says how the map turns. The map is one of the surface's own
//! images, sampled at its full-size level.
use glam::{Mat3, Mat4, Vec3};

/// The map of one mesh draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvironmentMap {
    /// The surface image the map is.
    pub image: usize,
    /// The turn of the camera-space normal (column vectors).
    pub turn: Mat3,
    /// When set, the turned vector is read as a direction of a world whose
    /// axes this matrix takes to the engine's and goes through the camera
    /// once more.
    pub world: Option<Mat3>,
    /// The map colour's factor (red, green, blue).
    pub colour: [f32; 3],
    /// Clamp the coordinates to the image instead of repeating it.
    pub clamp: bool,
}
impl EnvironmentMap {
    /// The matrix from a world normal to the map coordinates (its x and y)
    /// under a camera whose axes are the rows of `camera`.
    pub fn texture_matrix(&self, camera: Mat3) -> Mat3 {
        let turned = self.turn * camera;
        match self.world {
            Some(world) => camera * world * turned,
            None => turned,
        }
    }
    fn valid(&self) -> bool {
        self.turn.is_finite()
            && self.world.is_none_or(|w| w.is_finite())
            && self.colour.iter().all(|c| c.is_finite() && *c >= 0.)
    }
}

/// The camera's axes (right, up, into the screen) in world space as the
/// rows of a matrix, from a perspective view-projection: its first two rows
/// are the view's first two scaled, its last the view's depth row negated
/// (the depth of a right-handed view grows away from the screen). An axis
/// that cannot be read (an orthographic projection's) is left out (zero).
pub fn camera_axes(view_proj: Mat4) -> Mat3 {
    let axis = |row: glam::Vec4| row.truncate().try_normalize().unwrap_or(Vec3::ZERO);
    Mat3::from_cols(
        axis(view_proj.row(0)),
        axis(view_proj.row(1)),
        axis(view_proj.row(3)),
    )
    .transpose()
}

/// Write `map` into `globals` for a draw under `view_proj`; `layers` are the
/// bound surface's encoded image layers. Nothing (the stage off) without a
/// map, a bound surface or the named image.
pub(super) fn write(
    map: Option<&EnvironmentMap>,
    layers: Option<&[u32]>,
    view_proj: Mat4,
    globals: &mut super::Globals,
) {
    globals.environment = [0.; 4];
    let Some((map, encoded)) = map
        .filter(|m| m.valid())
        .and_then(|m| Some((m, *layers?.get(m.image)?)))
    else {
        return;
    };
    let t = map.texture_matrix(camera_axes(view_proj));
    if !t.is_finite() {
        return;
    }
    globals.environment = [
        1.,
        f32::from_bits(encoded),
        if map.clamp { 1. } else { 0. },
        0.,
    ];
    let [r, g, b] = map.colour;
    globals.environment_colour = [r, g, b, 0.];
    globals.environment_matrix = Mat4::from_mat3(t).to_cols_array_2d();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_axes_come_from_the_view() {
        let eye = Vec3::new(3., 2., 5.);
        let view = Mat4::look_at_rh(eye, Vec3::new(3., 2., 0.), Vec3::Y);
        let proj = Mat4::perspective_rh(1., 1.5, 0.1, 100.);
        let c = camera_axes(proj * view);
        // Looking down -z: right x, up y, into the screen -z.
        assert!(c.row(0).distance(Vec3::X) < 1e-5);
        assert!(c.row(1).distance(Vec3::Y) < 1e-5);
        assert!(c.row(2).distance(Vec3::NEG_Z) < 1e-5);
        // Turned a quarter about y: looking down -x.
        let view = Mat4::look_at_rh(eye, eye - Vec3::X, Vec3::Y);
        let c = camera_axes(proj * view);
        assert!(c.row(0).distance(Vec3::NEG_Z) < 1e-5);
        assert!(c.row(2).distance(Vec3::NEG_X) < 1e-5);
    }

    #[test]
    fn written_only_with_a_valid_map_and_image() {
        let view_proj = Mat4::perspective_rh(1., 1., 0.1, 10.);
        let map = EnvironmentMap {
            image: 1,
            turn: Mat3::IDENTITY,
            world: None,
            colour: [0.5, 1., 2.],
            clamp: true,
        };
        let mut g = super::super::Globals::for_view(view_proj, Vec3::ZERO, Mat4::IDENTITY);
        write(Some(&map), Some(&[7, 0x0001_0203]), view_proj, &mut g);
        assert_eq!(g.environment[0], 1.);
        assert_eq!(g.environment[1].to_bits(), 0x0001_0203);
        assert_eq!(g.environment[2], 1.);
        assert_eq!(g.environment_colour, [0.5, 1., 2., 0.]);
        // The identity turn: the camera axes themselves.
        let t = Mat3::from_cols_array_2d(&[
            [
                g.environment_matrix[0][0],
                g.environment_matrix[0][1],
                g.environment_matrix[0][2],
            ],
            [
                g.environment_matrix[1][0],
                g.environment_matrix[1][1],
                g.environment_matrix[1][2],
            ],
            [
                g.environment_matrix[2][0],
                g.environment_matrix[2][1],
                g.environment_matrix[2][2],
            ],
        ]);
        assert!((t * Vec3::Z).distance(Vec3::NEG_Z) < 1e-5);
        // No such image, no surface, or a bad colour: off.
        for (map, layers) in [
            (Some(map), Some(&[7][..])),
            (Some(map), None),
            (
                Some(EnvironmentMap {
                    colour: [f32::NAN; 3],
                    ..map
                }),
                Some(&[7, 8][..]),
            ),
            (None, Some(&[7, 8][..])),
        ] {
            write(map.as_ref(), layers, view_proj, &mut g);
            assert_eq!(g.environment, [0.; 4]);
        }
    }

    /// GPU: a black quad facing the eye gains the map's colour at the
    /// coordinates its normal gives, by the turn; without the map it stays
    /// black.
    #[test]
    fn map_adds_its_colour_at_the_turned_normal() {
        use crate::mesh::MeshRenderer;
        use engine::mesh::{MeshData, MeshVertex};
        use engine::surface::{AlphaMode, MeshSurface, RgbaImage, SurfaceVertex};
        let Some(gpu) = crate::Headless::new() else {
            return;
        };
        eprintln!("environment map adapter: {:?}", gpu.adapter_info);
        let mesh = MeshData {
            vertices: [[-1., -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.]]
                .map(|p| MeshVertex::new(p, [0., 0., 1.], [1.; 3]))
                .to_vec(),
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        let surface = MeshSurface {
            repeat: true,
            vertices: vec![
                SurfaceVertex {
                    uv: [0.5; 2],
                    layer: 0,
                    alpha_cutoff: 0.,
                    alpha_mode: AlphaMode::OPAQUE,
                    opacity: 1.,
                };
                4
            ],
            images: vec![
                RgbaImage {
                    width: 1,
                    height: 1,
                    pixels: vec![0, 0, 0, 255],
                },
                // Left texel red, right texel blue.
                RgbaImage {
                    width: 2,
                    height: 1,
                    pixels: vec![255, 0, 0, 255, 0, 0, 255, 255],
                },
            ],
        };
        let mut r =
            MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
        r.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        r.attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)
            .unwrap();
        r.set_unlit(true);
        r.set_fog_enabled(false);
        let eye = Vec3::new(0., 0., 3.);
        let vp =
            Mat4::perspective_rh(1.2, 1., 0.1, 10.) * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
        let mut centre = |map: Option<EnvironmentMap>| {
            r.set_environment(map);
            r.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 16, 16)
                .pixel(8, 8)
        };
        assert_eq!(centre(None), [0, 0, 0, 255]);
        // The normal faces the eye: camera-space (0, 0, -1). A turn of a
        // about y takes it to u = -sin a: 0.25 (red) or 0.75 (blue).
        let map = |u: f32, colour| EnvironmentMap {
            image: 1,
            turn: Mat3::from_rotation_y(-u.asin()),
            world: None,
            colour,
            clamp: false,
        };
        // Software adapters blend a little of the other texel in.
        let red = centre(Some(map(0.25, [1.; 3])));
        assert!(red[0] > 240 && red[1] < 20 && red[2] < 20, "{red:?}");
        let blue = centre(Some(map(0.75, [1.; 3])));
        assert!(blue[2] > 240 && blue[0] < 20 && blue[1] < 20, "{blue:?}");
        // The colour factor scales the map (linear 0.5: sRGB about 188).
        let half = centre(Some(map(0.25, [0.5; 3])));
        assert!(half[0].abs_diff(188) <= 3 && half[2] < 20, "{half:?}");
        // A map naming an image the surface lacks draws nothing.
        let none = centre(Some(EnvironmentMap {
            image: 2,
            ..map(0.25, [1.; 3])
        }));
        assert_eq!(none, [0, 0, 0, 255]);
    }
}
