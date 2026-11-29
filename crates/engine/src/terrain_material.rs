//! Source-local, per-vertex terrain lighting. These types contain no game IDs
//! or renderer handles. The caller owns placement/light identity and lifetime.
use crate::{mesh::MeshData, surface::MeshSurface};
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureStages {
    /// Bound base image: RGB 2*T*lit diffuse, alpha 4*Ta*vertex alpha.
    Textured,
    /// Explicit null-stage bypass policy: lit diffuse RGBA without gains.
    NullBypass,
    /// Base image plus an independently prepared tangent-space normal image.
    Bump { layer: u32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub stages: TextureStages,
    /// Original packed diffuse alpha /255, in mesh vertex order.
    pub alpha: Vec<f32>,
    /// Original corner tangents, never smoothed or normalized. Present only
    /// for the bump branch and in the same vertex order as the mesh.
    pub tangents: Vec<[f32; 3]>,
}
impl Material {
    pub fn validate(&self, mesh: &MeshData, surface: &MeshSurface) -> Result<(), String> {
        if self.alpha.len() != mesh.vertices.len()
            || surface.vertices.len() != mesh.vertices.len()
            || self
                .alpha
                .iter()
                .any(|a| !a.is_finite() || !(0. ..=1.).contains(a))
            || mesh.vertices.iter().any(|v| {
                v.position
                    .iter()
                    .chain(&v.normal)
                    .chain(&v.color)
                    .any(|x| !x.is_finite())
                    || v.color.iter().any(|x| !(0. ..=1.).contains(x))
            })
        {
            return Err("invalid terrain material vertex stream".into());
        }
        match self.stages {
            TextureStages::Bump { layer } => {
                if layer as usize >= surface.images.len()
                    || self.tangents.len() != mesh.vertices.len()
                    || self.tangents.iter().flatten().any(|v| !v.is_finite())
                    || surface.vertices.iter().any(|v| v.layer == layer)
                {
                    return Err("invalid terrain bump binding".into());
                }
            }
            _ if !self.tangents.is_empty() => return Err("unexpected terrain tangents".into()),
            _ => (),
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Environment {
    /// Model-local vector toward the directional light, with caller-provided
    /// magnitude. No hidden normalization is applied by the material.
    pub direction: [f32; 3],
    pub directional: [f32; 3],
    pub ambient: [f32; 3],
}
impl Environment {
    pub fn validate(self) -> Result<(), String> {
        if self
            .direction
            .iter()
            .chain(&self.directional)
            .chain(&self.ambient)
            .any(|v| !v.is_finite())
            || self
                .directional
                .iter()
                .chain(&self.ambient)
                .any(|v| *v < 0.)
        {
            return Err("invalid terrain environment".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointLight {
    /// Position and range in the placed model's original local frame.
    pub position: [f32; 3],
    pub range: f32,
    pub rgb: [f32; 3],
    pub strength: f32,
}
impl PointLight {
    pub fn validate(self) -> Result<(), String> {
        if self
            .position
            .iter()
            .chain(&self.rgb)
            .chain([&self.range, &self.strength])
            .any(|v| !v.is_finite())
            || self.rgb.iter().any(|v| *v < 0.)
            || self.range < 0.
            || self.strength < 0.
            || !(self.range * self.range).is_finite()
        {
            return Err("invalid terrain point light".into());
        }
        Ok(())
    }
    /// CPU admission/reference for the vertex shader. Exact coincidence has
    /// explicit zero contribution; no division by zero or invented direction.
    /// Nonfinite intermediate values refuse the update before publication.
    pub fn contribution(self, position: [f32; 3], normal: [f32; 3]) -> Result<[f32; 3], String> {
        self.validate()?;
        if position.iter().chain(&normal).any(|v| !v.is_finite()) {
            return Err("nonfinite terrain point vertex".into());
        }
        let d = Vec3::from(self.position) - Vec3::from(position);
        let d2 = d.length_squared();
        let facing = Vec3::from(normal).dot(d).max(0.);
        if !d.is_finite() || !d2.is_finite() || !facing.is_finite() {
            return Err("terrain point displacement overflow".into());
        }
        if d2 == 0. || d2 > self.range * self.range || facing == 0. || self.strength == 0. {
            return Ok([0.; 3]);
        }
        let attenuation = self.strength / d2;
        let cosine = facing / d2.sqrt();
        let out = Vec3::from(self.rgb) * cosine * attenuation;
        if !attenuation.is_finite() || !cosine.is_finite() || !out.is_finite() {
            return Err("terrain point contribution overflow".into());
        }
        Ok(out.to_array())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vertex_point_range_cosine_and_source_normal_magnitude() {
        let light = PointLight {
            position: [0., 0., 2.],
            range: 3.,
            rgb: [0.25, 0.5, 1.],
            strength: 4.,
        };
        assert_eq!(
            light.contribution([0.; 3], [0., 0., 1.]).unwrap(),
            light.rgb
        );
        assert_eq!(
            light.contribution([0.; 3], [0., 0., 0.5]).unwrap(),
            [0.125, 0.25, 0.5]
        );
        assert_eq!(light.contribution([0.; 3], [0., 0., -1.]).unwrap(), [0.; 3]);
        assert_eq!(
            light.contribution([0., 0., 2.], [0., 0., 1.]).unwrap(),
            [0.; 3]
        );
        let edge = light.contribution([0., 0., -1.], [0., 0., 1.]).unwrap();
        for (a, b) in edge.into_iter().zip([1. / 9., 2. / 9., 4. / 9.]) {
            assert!((a - b).abs() < 1e-7);
        }
        assert_eq!(
            light.contribution([0., 0., -1.001], [0., 0., 1.]).unwrap(),
            [0.; 3]
        );
        assert!(PointLight {
            strength: f32::INFINITY,
            ..light
        }
        .validate()
        .is_err());
    }
}
