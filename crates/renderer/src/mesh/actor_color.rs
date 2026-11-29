//! Ordinary Fire body color inputs from the independent behavior spec.
//! The renderer applies their RGB as final-lit-body modulation, an explicit
//! adaptation until the complete native ambient/diffuse pipeline is compared.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FireBodyColor([f32; 3]);

impl Default for FireBodyColor {
    fn default() -> Self {
        Self([1.; 3])
    }
}

impl FireBodyColor {
    /// Fire mode0 keeps A128 throughout. Other alpha values require the
    /// separate body-visibility preparation contract and are not admitted by
    /// this RGB-only adapter. Existing visibility/fade remains independent.
    pub fn from_packed(packed: u32) -> Result<Self, &'static str> {
        if packed >> 24 != 128 {
            return Err("Fire body RGB adapter requires ordinary A128");
        }
        Ok(Self(std::array::from_fn(|i| {
            ((packed >> (i * 8)) & 255) as f32 / 128.
        })))
    }

    pub fn rgb(self) -> [f32; 3] {
        self.0
    }

    pub(super) fn rgba(self) -> [f32; 4] {
        [self.0[0], self.0[1], self.0[2], 1.]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::MeshRenderer;
    use engine::mesh::MeshData;
    use glam::{Mat4, Vec3};

    #[test]
    fn fire_body_color_preserves_byte_order_gain_and_opacity_boundary() {
        assert_eq!(
            FireBodyColor::from_packed(0x80808080).unwrap().rgb(),
            [1.; 3]
        );
        assert_eq!(
            FireBodyColor::from_packed(0x804080bf).unwrap().rgb(),
            [191. / 128., 1., 0.5]
        );
        assert_eq!(
            FireBodyColor::from_packed(0x800080ff).unwrap().rgb(),
            [255. / 128., 1., 0.]
        );
        assert!(FireBodyColor::from_packed(0x40808080).is_err());
        assert!(FireBodyColor::from_packed(0xff808080).is_err());
    }

    fn srgb(linear: f32) -> u8 {
        let c = if linear <= 0.0031308 {
            12.92 * linear
        } else {
            1.055 * linear.powf(1. / 2.4) - 0.055
        };
        (c.clamp(0., 1.) * 255.).round() as u8
    }

    #[test]
    fn fire_body_color_gpu_is_draw_local_and_preserves_fade_and_surfaces() {
        let Some(gpu) = crate::Headless::new() else {
            eprintln!("SKIPPING Fire body color GPU: no adapter");
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut scene = MeshRenderer::new_with_cull(&gpu.device, format, None);
        scene.upload(&gpu.device, &gpu.queue, &MeshData::new());
        let part = |x: [f32; 2], textured| {
            let mut mesh = MeshData::new();
            mesh.push_triangle(
                [x[0], -1., 0.5],
                [x[1], -1., 0.5],
                [x[0], 1., 0.5],
                [0., 0., 1.],
                [0.25; 3],
            );
            mesh.push_triangle(
                [x[1], -1., 0.5],
                [x[1], 1., 0.5],
                [x[0], 1., 0.5],
                [0., 0., 1.],
                [0.25; 3],
            );
            let mut body = MeshRenderer::new_with_cull(&gpu.device, format, None);
            body.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
            body.set_unlit(true);
            if textured {
                let surface = engine::surface::MeshSurface {
                    repeat: true,
                    vertices: vec![
                        engine::surface::SurfaceVertex {
                            uv: [0.5; 2],
                            layer: 0,
                            alpha_cutoff: 0.,
                            alpha_mode: engine::surface::AlphaMode::OPAQUE,
                            opacity: 1.,
                        };
                        6
                    ],
                    images: vec![engine::surface::RgbaImage {
                        width: 1,
                        height: 1,
                        pixels: vec![255; 4],
                    }],
                };
                body.attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)
                    .unwrap();
            }
            body
        };
        for textured in [false, true] {
            let mut body = part([-1., 0.], textured);
            let mut other = part([0., 1.], textured);
            let mut render = |body: &mut MeshRenderer, other: &mut MeshRenderer| {
                scene.render_offscreen_with_actors(
                    &gpu.device,
                    &gpu.queue,
                    (Mat4::IDENTITY, Vec3::new(0., 0., 2.)),
                    (64, 64),
                    &mut [body, other],
                    None,
                )
            };
            let neutral = render(&mut body, &mut other);
            body.set_fire_body_color(Some(FireBodyColor::from_packed(0x80808080).unwrap()));
            assert_eq!(render(&mut body, &mut other).pixels, neutral.pixels);
            for packed in [0x804080bf, 0x800080ff] {
                let color = FireBodyColor::from_packed(packed).unwrap();
                body.set_fire_body_color(Some(color));
                let result = render(&mut body, &mut other);
                assert_eq!(
                    result.pixel(48, 32),
                    neutral.pixel(48, 32),
                    "unrelated actor changed"
                );
                let got = result.pixel(16, 32);
                for (channel, factor) in color.rgb().iter().enumerate() {
                    let expected = srgb(0.25 * factor);
                    assert!(
                        got[channel].abs_diff(expected) <= 2,
                        "textured={textured} packed={packed:x} pixel={got:?} expected={expected}"
                    );
                }
                assert_eq!(body.layer_opacity(), 1.);
            }
            body.set_layer_opacity(0.5);
            let colored_half = render(&mut body, &mut other);
            assert_ne!(colored_half.pixels, neutral.pixels);
            assert_eq!(body.layer_opacity(), 0.5);
            body.set_fire_body_color(None);
            assert_eq!(body.layer_opacity(), 0.5);
            body.set_layer_opacity(1.);
            assert_eq!(render(&mut body, &mut other).pixels, neutral.pixels);
        }
    }
}
