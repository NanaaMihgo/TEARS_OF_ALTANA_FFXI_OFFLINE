//! Supplied-result lightning arithmetic from the clean weather screen spec.
//! This is an opt-in CPU diagnostic consumer, not live occlusion admission.
//! Native cross-backend pixel ties, scene-depth freshness and fullscreen pass
//! placement/color space remain uncalibrated. No retained engine schema changes.
use glam::Vec3;

pub const MAX_STEPS: usize = 128;
pub const MAX_UPDATES: usize = 4096;
const MAX_ROW_PITCH: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coverage(u8);
impl Coverage {
    pub fn from_samples(samples: u8) -> Result<Self, String> {
        if samples > 64 {
            return Err("lightning coverage exceeds 64 samples".into());
        }
        Ok(Self(samples))
    }
    /// Native count is4*N, not N. This excludes forged fractional counts.
    pub fn from_native_count(count: u16) -> Result<Self, String> {
        if count > 256 || count & 3 != 0 {
            return Err("lightning count is not a valid 4*N mask count".into());
        }
        Self::from_samples((count / 4) as u8)
    }
    pub fn native_count(self) -> u16 {
        u16::from(self.0) * 4
    }
    pub fn factor(self) -> f32 {
        f32::from(self.0) / 64.
    }
}

/// The actual fractional call passes false and has no suppression latch.
/// True selects an unused indexed/latching path whose producer is not certified.
/// None means failed lock/readback; ignored native draw/copy failures cannot be
/// assumed to supply a fresh zero and are outside this supplied-result contract.
pub fn decode_mask(
    readback: Option<(&[u8], usize)>,
    use_latched_result: bool,
) -> Result<Coverage, String> {
    if use_latched_result {
        return Err("lightning true-argument indexed readback/latch is not certified".into());
    }
    let Some((bytes, pitch)) = readback else {
        return Coverage::from_samples(0);
    };
    if !(64..=MAX_ROW_PITCH).contains(&pitch) || pitch & 3 != 0 || bytes.len() != pitch * 16 {
        return Err("lightning mask requires bounded 16x16 pitched 32-bit pixels".into());
    }
    let mut samples = 0;
    for y in (0..16).step_by(2) {
        for x in (0..16).step_by(2) {
            samples += u8::from(bytes[y * pitch + x * 4] & 128 != 0);
        }
    }
    Coverage::from_samples(samples)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreparedPoint {
    pub view: [f32; 3],
    pub sort: f32,
    /// Result of the actual particle point/frame getter, not a player proxy.
    pub world: [f32; 3],
}
impl PreparedPoint {
    fn validate(self) -> Result<(), String> {
        if !Vec3::from(self.view).is_finite()
            || !self.sort.is_finite()
            || !Vec3::from(self.world).is_finite()
        {
            return Err("nonfinite lightning prepared point".into());
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub eye: [f32; 3],
    /// Native shared focal scalar; an aspect-scaled NDC substitute is invalid.
    pub focal: f32,
}
impl Camera {
    fn validate(self) -> Result<(), String> {
        if !Vec3::from(self.eye).is_finite() || !self.focal.is_finite() || self.focal <= 0. {
            return Err("invalid supplied lightning camera/focal scalar".into());
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Query53 {
    radius: f32,
    multiplier: f32,
}
impl Query53 {
    pub(crate) fn radius(self) -> f32 {
        self.radius
    }
    pub(crate) fn is_boolean(self) -> bool {
        self.multiplier == 0.
    }
    pub(crate) fn coverage_factor(self, coverage: Coverage) -> f32 {
        coverage.factor() * self.multiplier
    }
    pub fn from_words(words: &[u32]) -> Result<Self, String> {
        let [radius, multiplier] = words else {
            return Err("lightning53 requires exactly two operands".into());
        };
        let out = Self {
            radius: f32::from_bits(*radius),
            multiplier: f32::from_bits(*multiplier),
        };
        // Certify the owned positive-radius, nonnegative unit multiplier
        // subset; negative/overrange native variants stay explicit.
        if !out.radius.is_finite()
            || out.radius <= 0.
            || !out.multiplier.is_finite()
            || !(0. ..=1.).contains(&out.multiplier)
        {
            return Err("unsupported lightning53 radius/multiplier".into());
        }
        Ok(out)
    }
    pub fn request(self, prepared: PreparedPoint) -> Result<QueryRequest, String> {
        prepared.validate()?;
        let center = Vec3::from(prepared.view);
        let corners = std::array::from_fn(|i| {
            (center
                + Vec3::new(
                    if i & 1 == 0 {
                        -self.radius
                    } else {
                        self.radius
                    },
                    if i & 2 == 0 {
                        -self.radius
                    } else {
                        self.radius
                    },
                    if i & 4 == 0 {
                        -self.radius
                    } else {
                        self.radius
                    },
                ))
            .to_array()
        });
        if corners.iter().any(|c| !Vec3::from(*c).is_finite()) {
            return Err("nonfinite lightning53 cube".into());
        }
        Ok(QueryRequest {
            view_corners: corners,
            boolean: self.multiplier == 0.,
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct QueryRequest {
    /// View-axis cube corners, before projection; never screen-pixel radii.
    pub view_corners: [[f32; 3]; 8],
    pub boolean: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuppliedResult {
    /// Only this ordinary-mode coverage branch is evidenced for owned frsh.
    Coverage(Coverage),
    /// The result operation is supported; native Boolean retained state is not.
    Boolean(bool),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flash60 {
    distance: [f32; 2],
    screen_squared: [f32; 2],
}
impl Flash60 {
    pub fn from_words(words: &[u32]) -> Result<Self, String> {
        let [near, far, screen_near, screen_far, strength, flags] = words else {
            return Err("lightning60 requires exactly six operands".into());
        };
        if f32::from_bits(*strength) != 0. || *flags != 1 {
            return Err("lightning60 endpoint variant is not certified".into());
        }
        let out = Self {
            distance: [f32::from_bits(*near), f32::from_bits(*far)],
            screen_squared: [f32::from_bits(*screen_near), f32::from_bits(*screen_far)],
        };
        for [a, b] in [out.distance, out.screen_squared] {
            if !a.is_finite() || !b.is_finite() || a < 0. || a >= b {
                return Err("lightning60 requires ordered finite nonnegative ramp bounds".into());
            }
        }
        Ok(out)
    }
    pub(crate) fn contribution(
        self,
        state: ParticleState,
        camera: Camera,
    ) -> Result<[u8; 3], String> {
        let q = Vec3::from(state.prepared.view);
        if state.prepared.sort < 0.
            || state.prepared.sort > self.distance[1]
            || state.factor == 0.
            || q.z > 0.
        {
            return Ok([0; 3]);
        }
        let divisor = (-q.z).max(1.);
        let x = camera.focal * q.x / divisor;
        let y = camera.focal * -q.y / divisor;
        let s = x * x + y * y;
        let d = (Vec3::from(state.prepared.world) - Vec3::from(camera.eye)).length();
        if !s.is_finite() || !d.is_finite() {
            return Err("nonfinite lightning60 projection/distance".into());
        }
        let strength = ramp(s, self.screen_squared) * ramp(d, self.distance);
        // Endpoint flags1/strength0 yields E1. Alpha and positive factor
        // magnitude intentionally do not participate in RGB strength.
        Ok(std::array::from_fn(|i| {
            (f32::from(state.colour[i]) * strength).max(0.).trunc() as u8
        }))
    }
}
fn ramp(value: f32, [near, far]: [f32; 2]) -> f32 {
    if value <= near {
        1.
    } else if value >= far {
        0.
    } else {
        1. - (value - near) / (far - near)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleState {
    /// Previous preparation at update start, replaced at53 and after the list.
    pub prepared: PreparedPoint,
    pub colour: [u8; 4],
    /// Update-local visibility accumulator. Each execution resets it to1.
    pub factor: f32,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// The evidenced flags0 subset. It reads prior Q at this exact position.
    Distance2E {
        near: f32,
        far: f32,
    },
    Visibility53 {
        parameters: Query53,
        prepared: PreparedPoint,
        supplied: SuppliedResult,
    },
    Flash60(Flash60),
    Owner50(f32),
    /// Ordered result of an existing RGB VM write; not a substitute curve VM.
    StoreRgb([u8; 3]),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trace {
    pub requests: Vec<QueryRequest>,
    pub contributions: Vec<[u8; 3]>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    rgba: [u8; 4],
    updates: usize,
}
impl Frame {
    pub fn new(base: [u8; 4]) -> Self {
        Self {
            rgba: base,
            updates: 0,
        }
    }
    /// Rebuild from the host base at each presentation boundary, including
    /// paused repaint. Reusing last frame's accumulated RGB is incorrect.
    pub fn reset(&mut self, base: [u8; 4]) {
        *self = Self::new(base);
    }
    pub fn rgba(&self) -> [u8; 4] {
        self.rgba
    }
    /// Native local draw contract only: source-alpha/ONE, no depth read/write.
    /// The global pass position and framebuffer color space remain unverified.
    pub fn draw_colour(&self) -> Option<[u8; 4]> {
        self.rgba[..3].iter().any(|c| *c != 0).then(|| {
            let mut out = self.rgba;
            out[3] = out[3].saturating_mul(2);
            out
        })
    }
    /// Transactional supplied-result execution: invalid input/caps leave both
    /// state and frame unchanged. It deliberately does not admit live weather,
    /// serialize a new checkpoint or guess a visibility backend.
    pub fn execute(
        &mut self,
        state: &mut ParticleState,
        camera: Camera,
        steps: &[Step],
        post_program: PreparedPoint,
    ) -> Result<Trace, String> {
        if steps.len() > MAX_STEPS || self.updates >= MAX_UPDATES {
            return Err("lightning diagnostic execution cap exceeded".into());
        }
        camera.validate()?;
        if !state.factor.is_finite() || !(0. ..=1.).contains(&state.factor) {
            return Err("invalid supplied lightning prior factor".into());
        }
        state.prepared.validate()?;
        post_program.validate()?;
        let mut next = *state;
        next.factor = 1.;
        let mut rgba = self.rgba;
        let mut trace = Trace::default();
        for step in steps {
            match *step {
                Step::Distance2E { near, far } => {
                    if !near.is_finite() || !far.is_finite() || near < 0. || near >= far {
                        return Err("invalid supplied lightning2E bounds".into());
                    }
                    let q = Vec3::from(next.prepared.view);
                    let distance = if q.z > 0. { 0. } else { q.length() };
                    if !distance.is_finite() {
                        return Err("nonfinite supplied lightning2E distance".into());
                    }
                    next.factor *= if distance == 0. {
                        0.
                    } else {
                        ramp(distance, [near, far])
                    };
                }
                Step::Visibility53 {
                    parameters,
                    prepared,
                    supplied,
                } => {
                    let request = parameters.request(prepared)?;
                    next.prepared = prepared;
                    match (request.boolean, supplied) {
                        (true, SuppliedResult::Boolean(visible)) => {
                            if !visible {
                                next.factor = 0.;
                            }
                        }
                        (false, SuppliedResult::Coverage(coverage)) => {
                            next.factor = next.factor * coverage.factor() * parameters.multiplier;
                        }
                        _ => return Err("supplied lightning53 result mode mismatch".into()),
                    }
                    trace.requests.push(request);
                }
                Step::Flash60(parameters) => {
                    let rgb = parameters.contribution(next, camera)?;
                    for (target, source) in rgba[..3].iter_mut().zip(rgb) {
                        *target = target.saturating_add(source);
                    }
                    trace.contributions.push(rgb);
                }
                Step::Owner50(factor) => {
                    if !factor.is_finite() || !(0. ..=1.).contains(&factor) {
                        return Err("invalid supplied lightning owner factor".into());
                    }
                    next.factor *= factor;
                }
                Step::StoreRgb(rgb) => next.colour[..3].copy_from_slice(&rgb),
            }
        }
        next.prepared = post_program;
        *state = next;
        self.rgba = rgba;
        self.updates += 1;
        Ok(trace)
    }
}

/// re738: 53 and 60 run live in weather (the host decides visibility from
/// the scene depth, [`super::ScreenFlash`]); only their operand shapes are
/// checked.
pub(crate) fn check_live(op: &super::Op) -> Result<(), String> {
    match op.code {
        0x53 => Query53::from_words(&op.args).map(drop),
        // Any other 60 runs as the general screen flash (`ops_j::flash`).
        _ => Ok(()),
    }
}
impl Flash60 {
    /// re738: the live 60: the sort, behind-view and update-factor gates
    /// and the world-distance ramp; the screen ramp and visibility are the
    /// host's (`None`: no contribution).
    pub(crate) fn live(
        self,
        prepared: PreparedPoint,
        colour: [u8; 3],
        factor: f32,
        eye: Vec3,
        query: Query53,
    ) -> Option<super::ScreenFlash> {
        let q = Vec3::from(prepared.view);
        if prepared.sort < 0.
            || prepared.sort > self.distance[1]
            || factor == 0.
            || q.z > 0.
            || !q.is_finite()
        {
            return None;
        }
        let d = (Vec3::from(prepared.world) - eye).length();
        let distance = ramp(d, self.distance);
        (distance > 0. && colour.iter().any(|c| *c != 0)).then_some(super::ScreenFlash {
            colour,
            distance,
            view: prepared.view,
            radius: query.radius,
            boolean: query.is_boolean(),
            screen: self.screen_squared,
            probe: true,
        })
    }
}

#[cfg(test)]
mod tests;
