//! Texture coordinates and owned RGBA images, independent of source formats.
use bytemuck::{Pod, Zeroable};

/// Own material mode. Cutout thresholds remain independent of source flags.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
pub struct AlphaMode(u32);
impl AlphaMode {
    pub const OPAQUE: Self = Self(0);
    pub const BLEND: Self = Self(1);
    pub const fn encoded(self) -> u32 {
        self.0
    }
    pub const fn decode(value: u32) -> Option<Self> {
        match value {
            0 | 1 => Some(Self(value)),
            _ => None,
        }
    }
    pub const fn valid(self) -> bool {
        self.0 <= 1
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct SurfaceVertex {
    pub uv: [f32; 2],
    pub layer: u32,
    /// Zero for opaque; otherwise discard samples below this alpha.
    pub alpha_cutoff: f32,
    pub alpha_mode: AlphaMode,
    /// re867: per-vertex coverage factor, interpolated across the triangle
    /// and multiplied into the drawn alpha (inside the zone gain's clamp,
    /// [`ZONE_VERTEX_ALPHA_NEUTRAL`]). One everywhere but blended zone
    /// overlays, where it is the vertex colour's A over 0x80 (0..=255/128).
    pub opacity: f32,
}

/// re867: the client's neutral zone vertex alpha (0x80): a zone vertex's
/// [`SurfaceVertex::opacity`] is its A byte over this value.
pub const ZONE_VERTEX_ALPHA_NEUTRAL: f32 = 128.;

/// re867: the opacity of a zone vertex whose D3DCOLOR alpha byte is `a`.
pub fn zone_vertex_opacity(a: u8) -> f32 {
    f32::from(a) / ZONE_VERTEX_ALPHA_NEUTRAL
}

/// re867: the alpha byte an opacity stands for, when it is one
/// ([`zone_vertex_opacity`] of some byte; one is 0x80).
pub fn opacity_byte(opacity: f32) -> Option<u8> {
    let scaled = opacity * ZONE_VERTEX_ALPHA_NEUTRAL;
    (scaled.is_finite() && (0.0..=255.0).contains(&scaled) && scaled.fract() == 0.)
        .then_some(scaled as u8)
}

#[derive(Debug, Clone, PartialEq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeshSurface {
    /// Repeat native UVs before mapping into padded image layers.
    pub repeat: bool,
    /// One entry per source mesh vertex. UVs address each image's original size.
    pub vertices: Vec<SurfaceVertex>,
    pub images: Vec<RgbaImage>,
}

#[cfg(test)]
mod opacity_tests {
    use super::*;

    /// re867: a zone vertex alpha byte is its opacity over 0x80, exactly.
    #[test]
    fn zone_vertex_opacity_is_the_byte_over_0x80_and_round_trips() {
        assert_eq!(zone_vertex_opacity(0x80), 1.);
        assert_eq!(zone_vertex_opacity(0), 0.);
        assert_eq!(zone_vertex_opacity(0x7e), 126. / 128.);
        for a in 0..=255u8 {
            assert_eq!(opacity_byte(zone_vertex_opacity(a)), Some(a));
        }
        for bad in [0.3, -1. / 128., 256. / 128., f32::NAN, f32::INFINITY] {
            assert_eq!(opacity_byte(bad), None, "{bad}");
        }
    }
}
