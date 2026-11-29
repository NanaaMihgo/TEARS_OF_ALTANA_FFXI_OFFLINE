//! Native-size texture-array planning and authored linear-light mip filtering.
use engine::surface::{MeshSurface, RgbaImage};
use std::collections::BTreeMap;
pub(crate) const GROUPS: usize = 16;

#[derive(Clone, Copy, Debug)]
pub struct SurfaceStats {
    pub images: usize,
    pub dimension_groups: usize,
    pub max_mip_levels: u32,
    /// RGBA texel payload, including mip levels; not driver allocation overhead.
    pub texel_bytes: u64,
    pub padded_fallback: bool,
}
pub(crate) struct Group {
    pub width: u32,
    pub height: u32,
    pub sources: Vec<usize>,
    pub mip_levels: u32,
}
pub(crate) struct Plan {
    pub groups: Vec<Group>,
    pub encoded: Vec<u32>,
    pub transforms: Vec<[f32; 4]>,
    pub stats: SurfaceStats,
}
fn mip_bytes(mut width: u32, mut height: u32, levels: u32) -> u64 {
    let mut bytes = 0;
    for _ in 0..levels {
        bytes += u64::from(width) * u64::from(height) * 4;
        width = (width / 2).max(1);
        height = (height / 2).max(1);
    }
    bytes
}
impl Plan {
    pub fn new(surface: &MeshSurface) -> Result<Self, String> {
        let mut dimensions = BTreeMap::<(u32, u32), Vec<usize>>::new();
        for (i, image) in surface.images.iter().enumerate() {
            dimensions
                .entry((image.width, image.height))
                .or_default()
                .push(i);
        }
        let fallback = dimensions.len() > GROUPS;
        let groups = if fallback {
            let border = u32::from(surface.repeat) * 2;
            let width = surface
                .images
                .iter()
                .map(|i| i.width)
                .max()
                .unwrap()
                .checked_add(border)
                .ok_or("image width overflow")?;
            let height = surface
                .images
                .iter()
                .map(|i| i.height)
                .max()
                .unwrap()
                .checked_add(border)
                .ok_or("image height overflow")?;
            vec![Group {
                width,
                height,
                sources: (0..surface.images.len()).collect(),
                mip_levels: 1,
            }]
        } else {
            dimensions
                .into_iter()
                .map(|((width, height), sources)| Group {
                    width,
                    height,
                    sources,
                    mip_levels: 32 - width.max(height).leading_zeros(),
                })
                .collect()
        };
        let mut encoded = vec![0; surface.images.len()];
        let mut transforms = vec![[1., 1., 0., 0.]; 256];
        let mut bytes = 0;
        for (group, g) in groups.iter().enumerate() {
            bytes += mip_bytes(g.width, g.height, g.mip_levels) * g.sources.len() as u64;
            for (layer, &source) in g.sources.iter().enumerate() {
                encoded[source] = ((source as u32) << 16) | ((group as u32) << 8) | layer as u32;
                if fallback {
                    let image = &surface.images[source];
                    let border = u32::from(surface.repeat) as f32;
                    transforms[source] = [
                        image.width as f32 / g.width as f32,
                        image.height as f32 / g.height as f32,
                        border / g.width as f32,
                        border / g.height as f32,
                    ];
                }
            }
        }
        bytes += (GROUPS - groups.len()) as u64 * 4;
        let stats = SurfaceStats {
            images: surface.images.len(),
            dimension_groups: groups.len(),
            max_mip_levels: groups.iter().map(|g| g.mip_levels).max().unwrap(),
            texel_bytes: bytes,
            padded_fallback: fallback,
        };
        Ok(Self {
            groups,
            encoded,
            transforms,
            stats,
        })
    }
}

// Standard sRGB transfer curve; see W3C CSS Color 4, #color-conversion-code.
fn linear(byte: u8) -> f32 {
    let c = f32::from(byte) / 255.;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
fn srgb(c: f32) -> u8 {
    let c = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1. / 2.4) - 0.055
    };
    (c * 255.).round().clamp(0., 255.) as u8
}
fn coverage(pixels: &[u8], cutoff: f32, scale: f32) -> f32 {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| (f32::from(p[3]) * scale).round().min(255.) / 255. >= cutoff)
        .count() as f32
        / (pixels.len() / 4) as f32
}
fn preserve_coverage(pixels: &mut [u8], cutoff: f32, target: f32) {
    let mut best = 1.;
    let mut error = (coverage(pixels, cutoff, best) - target).abs();
    let (mut lo, mut hi) = (0., 256.);
    for _ in 0..16 {
        let mid = (lo + hi) * 0.5;
        let found = coverage(pixels, cutoff, mid);
        let candidate = (found - target).abs();
        if candidate < error {
            best = mid;
            error = candidate;
        }
        if found < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    for p in pixels.as_chunks_mut::<4>().0 {
        p[3] = (f32::from(p[3]) * best).round().clamp(0., 255.) as u8;
    }
}

pub(crate) fn mip_chain(image: &RgbaImage, cutoff: Option<f32>) -> Vec<RgbaImage> {
    let lut: [f32; 256] = std::array::from_fn(|i| linear(i as u8));
    let target = cutoff.map(|c| coverage(&image.pixels, c, 1.));
    let mut levels = vec![image.clone()];
    while levels.last().unwrap().width > 1 || levels.last().unwrap().height > 1 {
        let source = levels.last().unwrap();
        let width = (source.width / 2).max(1);
        let height = (source.height / 2).max(1);
        let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height {
            for x in 0..width {
                let mut sum = [0.; 4];
                let mut count = 0.;
                for sy in y * source.height / height..(y + 1) * source.height / height {
                    for sx in x * source.width / width..(x + 1) * source.width / width {
                        let at = ((sy * source.width + sx) * 4) as usize;
                        let p = &source.pixels[at..at + 4];
                        for channel in 0..3 {
                            sum[channel] += lut[p[channel] as usize];
                        }
                        sum[3] += f32::from(p[3]);
                        count += 1.;
                    }
                }
                for c in &sum[..3] {
                    pixels.push(srgb(c / count));
                }
                pixels.push((sum[3] / count).round() as u8);
            }
        }
        if let (Some(cutoff), Some(target)) = (cutoff, target) {
            preserve_coverage(&mut pixels, cutoff, target);
        }
        levels.push(RgbaImage {
            width,
            height,
            pixels,
        });
    }
    levels
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mip_average_is_linear_light_and_covers_odd_edges() {
        let image = RgbaImage {
            width: 2,
            height: 2,
            pixels: [
                [0, 0, 0, 255],
                [255, 255, 255, 255],
                [0, 0, 0, 255],
                [255, 255, 255, 255],
            ]
            .concat(),
        };
        let levels = mip_chain(&image, None);
        assert_eq!(levels.len(), 2);
        assert_eq!(levels[0], image);
        assert_eq!(levels[1].pixels, vec![188, 188, 188, 255]);
        let odd = RgbaImage {
            width: 5,
            height: 1,
            pixels: [
                [0, 0, 0, 255],
                [0, 0, 0, 255],
                [0, 0, 0, 255],
                [0, 0, 0, 255],
                [255, 0, 0, 255],
            ]
            .concat(),
        };
        let levels = mip_chain(&odd, None);
        assert_eq!(
            levels
                .iter()
                .map(|i| (i.width, i.height))
                .collect::<Vec<_>>(),
            vec![(5, 1), (2, 1), (1, 1)]
        );
        assert!(levels[1].pixels[4] > 150);
        assert!(levels[2].pixels[0] > 100);
    }
    #[test]
    fn cutout_coverage_rescales_alpha_without_changing_rgb() {
        let mut pixels = [0u8, 16, 32, 48, 64, 80, 96, 128]
            .into_iter()
            .flat_map(|alpha| [20, 40, 60, alpha])
            .collect::<Vec<_>>();
        assert_eq!(coverage(&pixels, 0.5, 1.), 0.125);
        preserve_coverage(&mut pixels, 0.5, 0.5);
        assert_eq!(coverage(&pixels, 0.5, 1.), 0.5);
        assert!(pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[..3] == [20, 40, 60]));
    }
    #[test]
    fn grouped_payload_and_fallback_preserve_source_layer_identity() {
        let mut surface = MeshSurface {
            repeat: true,
            vertices: vec![],
            images: vec![],
        };
        for width in [1, 8, 8, 32] {
            surface.images.push(RgbaImage {
                width,
                height: 1,
                pixels: vec![255; width as usize * 4],
            });
        }
        let plan = Plan::new(&surface).unwrap();
        assert_eq!(plan.groups.len(), 3);
        assert!(!plan.stats.padded_fallback);
        assert!(plan.stats.texel_bytes < 32 * 4 * 4 + 52);
        for (i, layer) in plan.encoded.iter().enumerate() {
            assert_eq!(*layer >> 16, i as u32);
            let group = ((*layer >> 8) & 255) as usize;
            let local = (*layer & 255) as usize;
            assert_eq!(plan.groups[group].sources[local], i);
        }
        for width in 1..=17 {
            surface.images.push(RgbaImage {
                width,
                height: 2,
                pixels: vec![255; width as usize * 8],
            });
        }
        let fallback = Plan::new(&surface).unwrap();
        assert!(fallback.stats.padded_fallback);
        assert_eq!(fallback.groups.len(), 1);
        assert_eq!(fallback.groups[0].mip_levels, 1);
    }
}
