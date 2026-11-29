//! Stage S3u: the visual effects of the job and gathering emote routines
//! (SPEC-emotes-3 §2, §3.1, §4.2; SPEC-presentation-3 §0.2).
//!
//! An op 0x02 launch of a type-5 generator whose particle is a single mesh
//! (kind 0x0B) referencing a type-0x1F model is played as one prop: the
//! model, placed by the generator's own create offset, rotation (op 0x09)
//! and scale (op 0x0F), tinted by its colour (op 0x16, 0x80 = 1.0), shown
//! from the launch tick for the particle's life. Bound type-0x19 curves on
//! alpha (op 0x2D / update 0x1B) and scale x/y/z (ops 0x27-0x29 / updates
//! 0x15-0x17) are evaluated over the life (t = 1 − remaining/total, the
//! first point replaced by the property's initial value, mode low nibble 0
//! linear, else the per-segment quadratic ease). Any other generator (a
//! moving, spinning, emitting or sound particle, or an op this module does
//! not decode) is left out and reported. Ops 0x91/0x69 (a curve slot with a
//! zero argument), 0x24/0x12 and 0x25/0x13 (curves on what is LIKELY the
//! rotation x/y channels, next to SPEC-presentation-3's 0x26/0x14 on z) and
//! 0x72 (a depth-sort bias) are not played: a prop using them keeps its
//! initial value.
//!
//! The routine's op 0x29 colour/alpha drives on the actor (alpha 0x80 = 1.0)
//! are kept as timed values. Op 0xB4 (SPEC-emotes-3 §3.1, LIKELY a vertical
//! display offset) is not played: the Ninja's `jbd?` clip already raises the
//! body 1.70 (Hume male) onto the toad's back, and a further 1.5 would float
//! it above.
//!
//! Attachment (not in the specs; SPEC-emotes-3 §4.2 leaves it UNKNOWN) is
//! read from the generator header's first byte, an observation on the owned
//! data: its high nibble is a semantic point index (the tools 0xA9 and the
//! Dancer's two pom-poms 0xA9/0xB9 name points 10/11, the right and left
//! hands; the Dragoon's wings and the Samurai's banner 0x79 point 7 on the
//! upper back; the Ninja's toad 0x01 point 0, the root), its low nibble a
//! mode kept but not interpreted. A prop follows that point's frame in the
//! drawn pose (bone frame without the root scale, then the point's offset
//! and rotation).
use engine::world_effect::{EffectBlend, WorldEffectLayer};
use glam::{Mat4, Vec3};

/// Bounds on the cached effects.
pub const MAX_MODELS: usize = 32;
pub const MAX_PROPS: usize = 24;
pub const MAX_CURVE_POINTS: usize = 64;
pub const MAX_FADES: usize = 16;
pub const MAX_MODEL_TRIANGLES: usize = 4096;

/// Where a prop is drawn: a semantic point of the body's skeleton (its
/// index and the generator's mode nibble, then the point's bone, offset and
/// rotation from the body's own table).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    pub(crate) point: u8,
    pub(crate) mode: u8,
    pub(crate) bone: u16,
    pub(crate) offset: [f32; 3],
    pub(crate) rotation: [f32; 3],
}
impl Anchor {
    pub fn point(&self) -> u8 {
        self.point
    }
    pub fn mode(&self) -> u8 {
        self.mode
    }
    pub fn bone(&self) -> u16 {
        self.bone
    }
    /// The point's frame from its bone's source frame (Y down, root scale
    /// included): rigid bone frame, offset (scaled with the bone) and
    /// rotation.
    pub fn frame(&self, bone: Mat4) -> Mat4 {
        rigid(bone * Mat4::from_translation(Vec3::from(self.offset)))
            * placement([0.; 3], self.rotation, [1.; 3])
    }
    fn valid(&self, bones: usize) -> bool {
        self.point < 16
            && self.mode < 16
            && usize::from(self.bone) < bones
            && self
                .offset
                .iter()
                .chain(&self.rotation)
                .all(|v| v.is_finite() && v.abs() < 16.)
    }
}

/// The property a curve drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Alpha = 0,
    ScaleX = 1,
    ScaleY = 2,
    ScaleZ = 3,
}
impl Channel {
    pub(crate) fn decode(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Alpha),
            1 => Some(Self::ScaleX),
            2 => Some(Self::ScaleY),
            3 => Some(Self::ScaleZ),
            _ => None,
        }
    }
}

/// One bound type-0x19 curve: (t, value) points from t = 0 to t = 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    pub(crate) channel: Channel,
    pub(crate) eased: bool,
    pub(crate) points: Vec<[f32; 2]>,
}
impl Curve {
    /// The value at life fraction `u`, the first point taking `initial`.
    pub fn at(&self, initial: f32, u: f32) -> f32 {
        evaluate(&self.points, self.eased, initial, u)
    }
    fn valid(&self) -> bool {
        (2..=MAX_CURVE_POINTS).contains(&self.points.len())
            && self.points[0][0] == 0.
            && self.points.last().unwrap()[0] == 1.
            && self.points.windows(2).all(|w| w[0][0] <= w[1][0])
            && self
                .points
                .iter()
                .all(|p| p.iter().all(|v| v.is_finite()) && (0. ..=1.).contains(&p[0]))
    }
}

/// A type-0x19 curve's value at `u` (0…1): the first point takes
/// `initial`; between points linear, or with `eased` the per-segment
/// quadratic ease (SPEC-presentation-3 §0.2).
pub fn evaluate(points: &[[f32; 2]], eased: bool, initial: f32, u: f32) -> f32 {
    let u = u.clamp(0., 1.);
    let value = |i: usize| if i == 0 { initial } else { points[i][1] };
    let Some(last) = points.len().checked_sub(1) else {
        return initial;
    };
    let Some(i) = (0..last).find(|&i| u <= points[i + 1][0]) else {
        return value(last);
    };
    let (t0, t1) = (points[i][0], points[i + 1][0]);
    let (a, b) = (value(i), value(i + 1));
    if t1 <= t0 {
        return b;
    }
    let local = (u - t0) / (t1 - t0);
    if !eased {
        a + (b - a) * local
    } else if local < 0.5 {
        a + (b - a) * 2. * local * local
    } else {
        b - (b - a) * 2. * (1. - local) * (1. - local)
    }
}

/// One played generator.
#[derive(Clone, Debug, PartialEq)]
pub struct Prop {
    pub(crate) name: [u8; 4],
    pub(crate) model: u16,
    pub(crate) start: u16,
    pub(crate) life: u16,
    pub(crate) anchor: Anchor,
    pub(crate) translation: [f32; 3],
    pub(crate) rotation: [f32; 3],
    pub(crate) scale: [f32; 3],
    /// The op 0x16 colour bytes R, G, B, A.
    pub(crate) colour: [u8; 4],
    pub(crate) curves: Vec<Curve>,
}

/// A prop's pose at one routine tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropPose {
    pub model: usize,
    pub anchor: Anchor,
    /// Source-space placement (Y down) in its anchor's frame.
    pub local: Mat4,
    /// RGB (0x80 = 1.0) and alpha (byte 0x80 = 1.0, clamped).
    pub tint: [f32; 4],
}

/// An effect transform: per-axis scale, then the rotation about z, then y,
/// then x (R = Rx·Ry·Rz), then the offset. The order is chosen from the
/// owned data, not a spec: it is the one that stands the Samurai's banner
/// upright on the back (reading top to bottom) and spreads the Dragoon's
/// wings to both sides; the zone placement order (Rz·Ry·Rx) lays both flat.
pub fn placement(translation: [f32; 3], rotation: [f32; 3], scale: [f32; 3]) -> Mat4 {
    Mat4::from_translation(Vec3::from(translation))
        * Mat4::from_rotation_x(rotation[0])
        * Mat4::from_rotation_y(rotation[1])
        * Mat4::from_rotation_z(rotation[2])
        * Mat4::from_scale(Vec3::from(scale))
}

impl Prop {
    pub fn name(&self) -> [u8; 4] {
        self.name
    }
    pub fn model(&self) -> usize {
        usize::from(self.model)
    }
    pub fn start(&self) -> u16 {
        self.start
    }
    pub fn life(&self) -> u16 {
        self.life
    }
    pub fn anchor(&self) -> Anchor {
        self.anchor
    }
    pub fn curves(&self) -> &[Curve] {
        &self.curves
    }
    /// The pose at routine tick `ticks`; `None` before its launch or after
    /// its life.
    pub fn pose(&self, ticks: f32) -> Option<PropPose> {
        let start = f32::from(self.start);
        let life = f32::from(self.life);
        if !ticks.is_finite() || ticks < start || ticks >= start + life {
            return None;
        }
        let u = (ticks - start) / life;
        let mut scale = self.scale;
        let mut alpha = f32::from(self.colour[3]) / 255.;
        for curve in &self.curves {
            match curve.channel {
                Channel::Alpha => alpha = curve.at(alpha, u),
                Channel::ScaleX => scale[0] = curve.at(scale[0], u),
                Channel::ScaleY => scale[1] = curve.at(scale[1], u),
                Channel::ScaleZ => scale[2] = curve.at(scale[2], u),
            }
        }
        let rgb = |i: usize| f32::from(self.colour[i]) / 128.;
        Some(PropPose {
            model: self.model(),
            anchor: self.anchor,
            local: placement(self.translation, self.rotation, scale),
            tint: [rgb(0), rgb(1), rgb(2), (alpha * 255. / 128.).clamp(0., 1.)],
        })
    }
    pub(crate) fn valid(&self, models: usize, ticks: u16, bones: usize) -> bool {
        let mut channels: Vec<_> = self.curves.iter().map(|c| c.channel as u8).collect();
        channels.sort_unstable();
        let unique = channels.windows(2).all(|w| w[0] < w[1]);
        usize::from(self.model) < models
            && self.anchor.valid(bones)
            && self.start < ticks
            && self.life > 0
            && unique
            && self.curves.iter().all(Curve::valid)
            && self
                .translation
                .iter()
                .chain(&self.rotation)
                .chain(&self.scale)
                .all(|v| v.is_finite() && v.abs() < 1e4)
    }
}

/// An op 0x29 drive of the actor's colour to `colour` (0xAABBGGRR, 0x80 =
/// 1.0) over `ticks` from routine tick `at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fade {
    pub(crate) at: u16,
    pub(crate) ticks: u16,
    pub(crate) colour: u32,
}
impl Fade {
    pub fn at(&self) -> u16 {
        self.at
    }
    pub fn ticks(&self) -> u16 {
        self.ticks
    }
    pub fn colour(&self) -> u32 {
        self.colour
    }
    fn alpha(&self) -> f32 {
        ((self.colour >> 24) as f32 / 128.).min(1.)
    }
}

/// A routine's effects (empty before Stage S3u). Stage S3v (twelfth
/// armory format): the particle schedule replaces the props.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effects {
    pub(crate) props: Vec<Prop>,
    pub(crate) fades: Vec<Fade>,
    pub(crate) schedule: crate::original_emote_particle::Schedule,
}
impl Effects {
    pub fn is_empty(&self) -> bool {
        self.props.is_empty() && self.fades.is_empty() && self.schedule.is_empty()
    }
    /// Stage S3v: the generator launches and stops.
    pub fn schedule(&self) -> &crate::original_emote_particle::Schedule {
        &self.schedule
    }
    pub fn props(&self) -> &[Prop] {
        &self.props
    }
    pub fn fades(&self) -> &[Fade] {
        &self.fades
    }
    /// The actor's opacity at routine tick `ticks`: each drive moves the
    /// value from where it is at its start toward its target, linearly over
    /// its ticks (0 = at once), until the next drive starts.
    pub fn actor_alpha(&self, ticks: f32) -> f32 {
        let mut value = 1.;
        for (i, fade) in self.fades.iter().enumerate() {
            let at = f32::from(fade.at);
            if ticks < at {
                break;
            }
            let until = self
                .fades
                .get(i + 1)
                .map_or(ticks, |n| ticks.min(f32::from(n.at)));
            let progress = if fade.ticks == 0 {
                1.
            } else {
                ((until - at) / f32::from(fade.ticks)).clamp(0., 1.)
            };
            value += (fade.alpha() - value) * progress;
        }
        value
    }
    pub(crate) fn validate(&self, models: usize, ticks: u16, bones: usize) -> Result<(), String> {
        if self.props.len() > MAX_PROPS
            || self.fades.len() > MAX_FADES
            || self.props.windows(2).any(|w| w[0].start > w[1].start)
            || self.props.iter().any(|p| !p.valid(models, ticks, bones))
            || self.fades.windows(2).any(|w| w[0].at > w[1].at)
            || self.fades.iter().any(|f| f.at >= ticks)
        {
            return Err("Invalid original emote effects".into());
        }
        Ok(())
    }
}

/// One cached effect model: its chunk name and the owned geometry in
/// source coordinates (Y down) with its texture, as an alpha-blended,
/// unlit, fogged effect layer.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub(crate) name: [u8; 4],
    pub(crate) layer: WorldEffectLayer,
}
impl Model {
    pub fn name(&self) -> [u8; 4] {
        self.name
    }
    pub fn layer(&self) -> &WorldEffectLayer {
        &self.layer
    }
    pub(crate) fn validate(&self) -> Result<(), String> {
        let l = &self.layer;
        l.validate()?;
        if l.blend != EffectBlend::Alpha
            || !l.unlit
            || !l.fog
            || l.billboard.is_some()
            || !l.animation.is_static()
            || l.tint != [1.; 4]
            || l.surface.images.len() != 1
            || l.mesh.indices.len() > MAX_MODEL_TRIANGLES * 3
        {
            return Err("Invalid original emote effect model".into());
        }
        Ok(())
    }
}

/// The rigid part (rotation and translation) of a bone frame: the root
/// scale is left out so a prop keeps its own authored size.
pub fn rigid(frame: Mat4) -> Mat4 {
    let (_, rotation, translation) = frame.to_scale_rotation_translation();
    Mat4::from_rotation_translation(rotation.normalize(), translation)
}

/// The engine presentation of source coordinates: (x, y, z) → (z, −y, x).
pub fn presentation() -> Mat4 {
    Mat4::from_cols(
        Vec3::Z.extend(0.),
        Vec3::NEG_Y.extend(0.),
        Vec3::X.extend(0.),
        glam::Vec4::W,
    )
}

/// Why a launched generator is not played (bake report).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    pub name: [u8; 4],
    pub at: u16,
    pub reason: String,
}

// ---------------------------------------------------------------------------
// Bake helpers: curves and effect images (Stage S3v reads its generators
// in `original_emote_particle`).

/// Read a type-0x19 curve payload as points.
pub(crate) fn curve_points(payload: &[u8]) -> Result<Vec<[f32; 2]>, String> {
    let curve = formats::effect::parse_type25_curve(payload).map_err(|e| e.to_string())?;
    if curve.points.len() > MAX_CURVE_POINTS {
        return Err("Original emote effect curve too long".into());
    }
    Ok(curve
        .points
        .iter()
        .map(|p| [p.coordinate, p.value])
        .collect())
}

/// Decode a type-0x20 effect image (formats 0xA1/0x81 or 0xB1). Effect
/// texels store alpha with 0x80 as opaque (the owned effect images peak at
/// 0x88), so it is doubled (clamped) for the renderer's unit alpha.
pub(crate) fn image(payload: &[u8]) -> Result<engine::surface::RgbaImage, String> {
    let mut image = decode_image(payload)?;
    for texel in image.pixels.as_chunks_mut::<4>().0 {
        texel[3] = texel[3].saturating_mul(2);
    }
    Ok(image)
}
/// Stage S3w: a particle's image: a palette image keeps its doubled alpha
/// (authored with 0x80 = opaque); a block-compressed one keeps its
/// full-range texel alpha, which multiplies the particle alpha directly
/// (SPEC-effects-2 §5.1: opacity = alpha byte / 128 × texel alpha).
pub(crate) fn particle_image(payload: &[u8]) -> Result<engine::surface::RgbaImage, String> {
    match payload.first() {
        Some(0xb1) => image(payload),
        _ => decode_image(payload),
    }
}
fn decode_image(payload: &[u8]) -> Result<engine::surface::RgbaImage, String> {
    match payload.first() {
        Some(0xb1) => {
            let image = formats::texture::indexed::parse_b1(payload).map_err(|e| e.to_string())?;
            Ok(engine::surface::RgbaImage {
                width: image.width,
                height: image.height,
                pixels: image.decode_bgra_bottom_up(),
            })
        }
        Some(0xa1 | 0x81) => {
            let image = formats::texture::parse(payload).map_err(|e| e.to_string())?;
            Ok(engine::surface::RgbaImage {
                width: image.width,
                height: image.height,
                pixels: image.decode_rgba(),
            })
        }
        _ => Err("unsupported effect image".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prop(curves: Vec<Curve>) -> Prop {
        Prop {
            name: *b"f000",
            model: 0,
            start: 10,
            life: 100,
            anchor: Anchor {
                point: 7,
                mode: 9,
                bone: 3,
                offset: [0.05, -0.13, 0.],
                rotation: [0.; 3],
            },
            translation: [0., 0.25, 0.],
            rotation: [0.; 3],
            scale: [0.5, 0.5, 1.],
            colour: [0x80, 0x40, 0x80, 0x00],
            curves,
        }
    }

    #[test]
    fn s3u_props_show_over_their_life_with_bound_curves() {
        let alpha = Curve {
            channel: Channel::Alpha,
            eased: false,
            points: vec![[0., 0.], [0.5, 0.5], [1., 0.]],
        };
        let scale = Curve {
            channel: Channel::ScaleX,
            eased: true,
            points: vec![[0., 9.], [1., 1.5]],
        };
        let p = prop(vec![alpha, scale]);
        assert!(p.valid(1, 600, 4));
        assert!(!p.valid(0, 600, 4) && !p.valid(1, 10, 4) && !p.valid(1, 600, 3));
        assert_eq!(p.pose(9.99), None);
        assert_eq!(p.pose(110.), None);
        // The first point takes the initial alpha (byte 0 → 0) and scale.
        let at = |t: f32| p.pose(t).unwrap();
        assert_eq!(at(10.).tint, [1., 0.5, 1., 0.]);
        // Half life: alpha 0.5 → byte 127.5 → 1.0 (0x80 = 1).
        assert!((at(60.).tint[3] - 255. / 256.).abs() < 1e-6);
        // Eased scale: a quarter in, w = 2u² = 0.125 of 0.5 → 1.5.
        let x = at(35.).local.transform_vector3(Vec3::X).x;
        assert!((x - (0.5 + 1. * 0.125)).abs() < 1e-5, "{x}");
        assert_eq!(at(10.).local.transform_point3(Vec3::ZERO).y, 0.25);
        // Repeated channels and bad curves are refused.
        let mut bad = p.clone();
        bad.curves.push(bad.curves[0].clone());
        assert!(!bad.valid(1, 600, 4));
        let mut bad = p.clone();
        bad.curves[0].points[2][0] = 0.9;
        assert!(!bad.valid(1, 600, 4));
        // The anchor frame: rigid bone, scaled offset.
        let bone = Mat4::from_scale_rotation_translation(
            Vec3::splat(0.5),
            glam::Quat::from_rotation_z(0.3),
            Vec3::new(1., -1., 0.),
        );
        let f = p.anchor.frame(bone);
        let o = f.transform_point3(Vec3::ZERO);
        assert!(o.distance(bone.transform_point3(Vec3::new(0.05, -0.13, 0.))) < 1e-6);
        assert!((f.transform_vector3(Vec3::X).length() - 1.).abs() < 1e-5);
    }

    #[test]
    fn s3u_fades_drive_from_the_current_value() {
        let e = Effects {
            props: Vec::new(),
            fades: vec![
                Fade {
                    at: 0,
                    ticks: 0,
                    colour: 0x0080_8080,
                },
                Fade {
                    at: 30,
                    ticks: 6,
                    colour: 0x7f80_8080,
                },
                Fade {
                    at: 600,
                    ticks: 6,
                    colour: 0x0080_8080,
                },
            ],
            schedule: Default::default(),
        };
        assert!(e.validate(0, 650, 1).is_ok());
        assert_eq!(e.actor_alpha(0.), 0.);
        assert_eq!(e.actor_alpha(29.), 0.);
        assert!((e.actor_alpha(33.) - 0.5 * 127. / 128.).abs() < 1e-6);
        assert!((e.actor_alpha(100.) - 127. / 128.).abs() < 1e-6);
        assert!((e.actor_alpha(603.) - 0.5 * 127. / 128.).abs() < 1e-6);
        assert_eq!(e.actor_alpha(700.), 0.);
        assert_eq!(Effects::default().actor_alpha(5.), 1.);
        let mut bad = e;
        bad.fades.swap(0, 1);
        assert!(bad.validate(0, 650, 1).is_err());
    }

    #[test]
    fn s3u_placement_scales_then_rotates_z_y_x_then_offsets() {
        use std::f32::consts::FRAC_PI_2;
        let t = [1., 2., 3.];
        let r = [0.3, -0.7, 1.1];
        let s = [0.5, 2., -1.];
        let m = placement(t, r, s);
        // A point on x: scaled, turned about z first.
        let p = m.transform_point3(Vec3::X);
        let q = glam::Mat3::from_rotation_x(0.3)
            * glam::Mat3::from_rotation_y(-0.7)
            * (glam::Mat3::from_rotation_z(1.1) * Vec3::new(0.5, 0., 0.))
            + Vec3::new(1., 2., 3.);
        assert!(p.distance(q) < 1e-5, "{p} {q}");
        // The banner (pole on y, rotation -pi/2, 0.1047, pi/2) stands on x.
        let pole =
            placement([0.; 3], [-FRAC_PI_2, 0.1047, FRAC_PI_2], [1.; 3]).transform_vector3(Vec3::Y);
        assert!(pole.x.abs() > 0.99, "{pole}");
        let frame = Mat4::from_scale_rotation_translation(
            Vec3::splat(0.87),
            glam::Quat::from_rotation_y(0.4),
            Vec3::new(1., 2., 3.),
        );
        let r = rigid(frame);
        assert!((r.transform_vector3(Vec3::X).length() - 1.).abs() < 1e-5);
        assert!(
            r.transform_point3(Vec3::ZERO)
                .distance(Vec3::new(1., 2., 3.))
                < 1e-6
        );
        assert_eq!(
            presentation().transform_point3(Vec3::new(1., 2., 3.)),
            Vec3::new(3., -2., 1.)
        );
    }
}
