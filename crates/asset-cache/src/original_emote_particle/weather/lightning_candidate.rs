//! Isolated one-tick replay-on-clone experiment. No live weather admission.
use super::*;
use lightning::{Camera as FlashCamera, Coverage, PreparedPoint, Query53, QueryRequest};

/// Bounds quadratic replay work and pending GPU requests per candidate tick.
pub const MAX_QUERIES: usize = 16;

#[derive(Clone, Copy, Debug)]
pub struct Input {
    /// Exactly one local simulation tick after the last committed tick.
    pub tick: u32,
    pub scene_epoch: u64,
    pub owner: u64,
    pub owner_generation: u64,
    pub source_identity: u64,
    /// Unique rendered-frame identity, even for repeated host ticks.
    pub frame: u64,
    pub viewport: [u32; 2],
    /// Exact caller-supplied projection used by the eventual GPU query.
    pub projection: [f32; 16],
    pub camera: Camera,
    /// Explicit native-like focal scalar, never inferred from NDC or viewport.
    pub focal: f32,
    pub light: Option<[f32; 3]>,
    pub day_phase: f32,
    pub base_rgba: [u8; 4],
}
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub scene_epoch: u64,
    pub owner: u64,
    pub owner_generation: u64,
    pub source_identity: u64,
    pub frame: u64,
    pub tick: u32,
    pub nonce: u64,
    pub ordinal: usize,
    pub particle: u32,
    pub generator: usize,
    pub instruction: usize,
    pub viewport: [u32; 2],
    pub projection: [f32; 16],
    pub view_matrix: [f32; 16],
    pub focal: f32,
    pub view: [f32; 3],
    pub world: [f32; 3],
    pub query: QueryRequest,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub request: Request,
    /// Explicit prepared native-like K; never inferred from particle sort bias.
    pub sort: f32,
    pub coverage: Coverage,
}
#[derive(Clone, Debug, PartialEq)]
// Keep the fixed-size request inline: a replay query is short-lived and boxing
// it would allocate for every candidate visibility request.
#[allow(clippy::large_enum_variant)]
pub enum Progress {
    Need(Request),
    Committed { tick: u32, rgba: [u8; 4] },
}
/// Narrow staged-draw gate for the owned wez4 probe. All generators sharing a
/// visual must be certified; an unsupported sibling rejects the whole frame.
#[cfg(feature = "lightning-owned-probe")]
fn owned_1wez_model(model: &Visual) -> bool {
    model.name == *b"1wez"
        && model.kind == VisualKind::MmbTextured
        && !model.layer.fog
        && model.layer.mesh.vertices.len() == 600
        && model.layer.mesh.indices.len() == 600
        && model.mmb_sections.len() == 1
        && model.mmb_sections[0].material == 0
        && model.mmb_sections[0].texture == *b"wez4    wez4tdr1"
        && model.mmb_sections[0].start == 0
        && model.mmb_sections[0].end == 600
        && model.layer.surface.images.len() == 1
        && model.layer.surface.repeat
        && model
            .layer
            .mesh
            .vertices
            .iter()
            .all(|v| v.color == [178. / 255.; 3])
        && model.layer.opacity.iter().all(|a| *a == 128. / 255.)
}
/// Restrict the area-26 ALWAYS material to the inspected 2wez siblings.
/// This structural check is a probe guard, not authenticated source identity.
#[cfg(feature = "lightning-owned-probe")]
pub fn supports_owned_2wez_alpha(source: &Particles, draw: &Draw) -> bool {
    let Some(model) = source.visuals.get(draw.visual) else {
        return false;
    };
    if model.name != *b"2wez"
        || model.kind != VisualKind::MmbTextured
        || model.layer.fog
        || model.layer.mesh.vertices.len() != 600
        || model.layer.mesh.indices.len() != 600
        || model.mmb_sections.len() != 1
        || model.mmb_sections[0].material != 0
        || model.mmb_sections[0].texture != *b"wez4    wez4tdr2"
        || model.mmb_sections[0].start != 0
        || model.mmb_sections[0].end != 600
        || model.layer.surface.images.len() != 1
        || !model.layer.surface.repeat
        || !model
            .layer
            .mesh
            .vertices
            .iter()
            .all(|v| v.color == [178. / 255.; 3])
        || !model.layer.opacity.iter().all(|a| *a == 128. / 255.)
        || draw.mmb_bit28
        || draw.depth_write
        || draw.blend != Blend::Alpha
    {
        return false;
    }
    let siblings: Vec<_> = source
        .generators
        .iter()
        .filter(|g| g.visual == Some(draw.visual as u16))
        .collect();
    if siblings.len() != 2
        || !siblings.iter().any(|g| g.name == *b"wez2")
        || !siblings.iter().any(|g| g.name == *b"wez3")
    {
        return false;
    }
    siblings.iter().all(|g| {
        let (y, scale, bias, color, update): (u32, [f32; 3], f32, u32, &[u8]) = match &g.name {
            b"wez2" => (
                0xc29a_48b0,
                [16., 10., 16.],
                10.,
                0x3c80_8080,
                &[0x0e, 0x3f, 0x2e, 0x50, 0x27, 0x28, 0x3c, 0x3d, 0x3e],
            ),
            b"wez3" => (
                0xc290_48b0,
                [7., 7., 7.],
                6.,
                0x640a_0a0a,
                &[0x0e, 0x3f, 0x2e, 0x50, 0x27, 0x28],
            ),
            _ => return false,
        };
        let has = |code, args: &[u32]| g.ops[1].iter().any(|o| o.code == code && o.args == args);
        g.anchor == 0
            && g.flags == 0x4000_1000
            && g.create.flags == 0x0244_0000
            && g.create.position.map(f32::to_bits) == [0xbf83_cac0, y, 0xbf2c_d0ab]
            && super::mmb::certify(&g.create, g.anchor, g.flags, &g.ops).is_ok()
            && g.ops[2].iter().map(|o| o.code).eq(update.iter().copied())
            && has(0x30, &[bias.to_bits()])
            && has(0x09, &[0, 0, 0])
            && has(0x0f, &scale.map(f32::to_bits))
            && has(0x1e, &[68])
            && has(0x16, &[color])
            && g.ops[2]
                .iter()
                .any(|o| o.code == 0x2e && o.args == [250_f32.to_bits(), 250_f32.to_bits(), 0])
            && g.ops[2]
                .iter()
                .any(|o| o.code == 0x27 && o.args == [0x38e6_af54])
            && g.ops[2]
                .iter()
                .any(|o| o.code == 0x28 && o.args == [0x38a7_c577])
    }) && siblings.iter().any(|g| {
        usize::from(g.visual.unwrap()) == draw.visual
            && g.name
                == source
                    .generators
                    .get(draw.generator)
                    .map(|v| v.name)
                    .unwrap_or([0; 4])
    })
}
#[cfg(feature = "lightning-owned-probe")]
pub fn supports_owned_staged_draw(source: &Particles, draw: &Draw) -> bool {
    let Some(visual) = source.visuals.get(draw.visual) else {
        return false;
    };
    if visual.kind != VisualKind::MmbTextured
        || !matches!(&visual.name, b"ligh" | b"1wez" | b"2wez")
    {
        return false;
    }
    let generators: Vec<_> = source
        .generators
        .iter()
        .filter(|g| g.visual == Some(draw.visual as u16))
        .collect();
    !generators.is_empty()
        && generators.iter().all(|g| {
            let bit28 = g.create.flags & (1 << 28) != 0;
            let depth = g.create.flags & FLAG_DEPTH_WRITE != 0;
            if draw.mmb_bit28 != bit28 || draw.depth_write != depth {
                return false;
            }
            match &visual.name {
                b"ligh" => {
                    !bit28
                        && super::mmb::owned_vm_test_supported(
                            g.name,
                            visual.name,
                            &g.create,
                            g.anchor,
                            g.flags,
                            g.interval,
                            &g.ops,
                            true,
                        )
                }
                b"1wez" => {
                    bit28
                        && draw.blend == Blend::Alpha
                        && owned_1wez_model(visual)
                        && super::mmb::owned_vm_test_supported(
                            g.name,
                            visual.name,
                            &g.create,
                            g.anchor,
                            g.flags,
                            g.interval,
                            &g.ops,
                            true,
                        )
                }
                b"2wez" => supports_owned_2wez_alpha(source, draw),
                _ => false,
            }
        })
}
#[derive(Clone, Debug)]
pub(crate) struct Pending {
    pub(crate) input: Input,
    pub(crate) nonce: u64,
    pub(crate) answers: Vec<Answer>,
    pub(crate) requested: Option<Request>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Binding {
    scene_epoch: u64,
    owner: u64,
    owner_generation: u64,
    /// Caller-provided source token; its provenance must be verified by the
    /// future cache/owner bridge, not inferred from this value.
    source_identity: u64,
}
impl From<Input> for Binding {
    fn from(input: Input) -> Self {
        Self {
            scene_epoch: input.scene_epoch,
            owner: input.owner,
            owner_generation: input.owner_generation,
            source_identity: input.source_identity,
        }
    }
}

/// Candidate-only state installed into a cloned Simulation for one replay.
/// It is never serialized or used by the ordinary live simulation.
#[derive(Clone, Debug)]
pub(crate) struct Replay {
    input: Input,
    nonce: u64,
    answers: Vec<Answer>,
    pub(crate) cursor: usize,
    pub(crate) missing: Option<Request>,
    pub(crate) error: Option<String>,
    pub(crate) rgba: [u8; 4],
}
impl Replay {
    pub(crate) fn new(p: &Pending) -> Self {
        Self {
            input: p.input,
            nonce: p.nonce,
            answers: p.answers.clone(),
            cursor: 0,
            missing: None,
            error: None,
            rgba: p.input.base_rgba,
        }
    }
    pub(in crate::original_emote_particle) fn stopped(&self) -> bool {
        self.missing.is_some() || self.error.is_some()
    }
    pub(in crate::original_emote_particle) fn query(
        &mut self,
        particle: u32,
        generator: usize,
        instruction: usize,
        point: PreparedPoint,
        parameters: Query53,
    ) -> Result<Option<(PreparedPoint, f32)>, String> {
        if self.cursor >= MAX_QUERIES {
            return Err("candidate lightning query cap reached".into());
        }
        let query = parameters.request(point)?;
        if query.boolean {
            return Err("candidate boolean 53 is unsupported".into());
        }
        let request = Request {
            scene_epoch: self.input.scene_epoch,
            owner: self.input.owner,
            owner_generation: self.input.owner_generation,
            source_identity: self.input.source_identity,
            frame: self.input.frame,
            tick: self.input.tick,
            nonce: self.nonce,
            ordinal: self.cursor,
            particle,
            generator,
            instruction,
            viewport: self.input.viewport,
            projection: self.input.projection,
            view_matrix: self.input.camera.view.to_cols_array(),
            focal: self.input.focal,
            view: point.view,
            world: point.world,
            query,
        };
        let Some(answer) = self.answers.get(self.cursor) else {
            self.missing = Some(request);
            return Ok(None);
        };
        if answer.request != request || !answer.sort.is_finite() {
            return Err("candidate answer does not match exact request".into());
        }
        self.cursor += 1;
        let prepared = PreparedPoint {
            sort: answer.sort,
            ..point
        };
        Ok(Some((
            prepared,
            parameters.coverage_factor(answer.coverage),
        )))
    }
    pub(in crate::original_emote_particle) fn flash(
        &mut self,
        parameters: lightning::Flash60,
        state: lightning::ParticleState,
    ) -> Result<(), String> {
        let camera = FlashCamera {
            eye: self.input.camera.eye().to_array(),
            focal: self.input.focal,
        };
        let rgb = parameters.contribution(state, camera)?;
        for (to, from) in self.rgba[..3].iter_mut().zip(rgb) {
            *to = to.saturating_add(from);
        }
        Ok(())
    }
}

/// This wrapper is deliberately separate from `Owners` and persistent weather.
/// It advances one actual WeatherSimulation tick on a clone, replaying from the
/// unchanged committed state on each exact supplied answer. Its source may not
/// be installed into ordinary caches and no live admission is implied.
pub struct Candidate {
    committed: WeatherSimulation,
    pending: Option<Pending>,
    nonce: u64,
    binding: Option<Binding>,
    committed_input: Option<Input>,
    source_identity: Option<u64>,
}
impl Candidate {
    pub fn new(source: Arc<Particles>, direct: &[u16], seed: u64) -> Result<Self, String> {
        Ok(Self {
            committed: WeatherSimulation::new_inner(source, direct, seed, true, false)?,
            pending: None,
            nonce: 0,
            binding: None,
            committed_input: None,
            source_identity: None,
        })
    }
    /// Only the owned-graph test may run this unrendered, uncertified thdr VM.
    #[cfg(any(test, feature = "lightning-owned-probe"))]
    fn new_owned_vm_test(
        source: Arc<Particles>,
        direct: &[u16],
        seed: u64,
    ) -> Result<Self, String> {
        Ok(Self {
            committed: WeatherSimulation::new_inner(source, direct, seed, true, true)?,
            pending: None,
            nonce: 0,
            binding: None,
            committed_input: None,
            source_identity: None,
        })
    }
    /// Explicit, non-default owned-data probe only. This decodes the five
    /// direct wez4 roots into a private candidate; it never writes a cache or
    /// changes Owners. Identity checks are structural, not authentication.
    #[cfg(feature = "lightning-owned-probe")]
    pub fn probe_owned_wez4(root: &std::path::Path, seed: u64) -> Result<Self, String> {
        let (source, direct, identity) = Self::probe_owned_source(root)?;
        let mut candidate = Self::new_owned_vm_test(Arc::new(source), &direct, seed)?;
        candidate.source_identity = Some(identity);
        Ok(candidate)
    }
    #[cfg(feature = "lightning-owned-probe")]
    fn probe_owned_source(root: &std::path::Path) -> Result<(Particles, Vec<u16>, u64), String> {
        let (source, direct, identity) =
            crate::original_emote::weather::candidate_owned_full_wez4(root)?;
        let mut names = direct
            .iter()
            .map(|i| source.generators[usize::from(*i)].name)
            .collect::<Vec<_>>();
        names.sort_unstable();
        if names != [*b"frsh", *b"se02", *b"wez1", *b"wez2", *b"wez3"] {
            return Err("owned lightning probe root identities changed".into());
        }
        let child = source
            .generators
            .iter()
            .find(|g| g.name == *b"thdr")
            .ok_or("owned thdr missing")?;
        let visual = child
            .visual
            .and_then(|i| source.visuals.get(usize::from(i)))
            .ok_or("owned ligh missing")?;
        if visual.name != *b"ligh"
            || visual.kind != VisualKind::MmbTextured
            || visual.layer.mesh.vertices.len() != 90
            || visual.layer.mesh.indices.len() != 90
            || visual.mmb_sections.len() != 1
            || visual.mmb_sections[0].material != 0x8000
            || visual.mmb_sections[0].texture != *b"wez4    lighrud "
            || visual.mmb_sections[0].start != 0
            || visual.mmb_sections[0].end != 90
            || visual.layer.surface.images.len() != 1
            || (
                visual.layer.surface.images[0].width,
                visual.layer.surface.images[0].height,
            ) != (128, 128)
        {
            return Err("owned lightning probe model identity changed".into());
        }
        let sibling = source
            .generators
            .iter()
            .find(|g| g.name == *b"wez1")
            .ok_or("owned wez1 missing")?;
        let model = sibling
            .visual
            .and_then(|i| source.visuals.get(usize::from(i)))
            .ok_or("owned 1wez missing")?;
        if !owned_1wez_model(model) {
            return Err("owned bit28 model/material identity changed".into());
        }
        Ok((source, direct, identity))
    }
    #[cfg(feature = "lightning-owned-probe")]
    pub(crate) fn probe_owned_owner(
        root: &std::path::Path,
        start: u64,
    ) -> Result<(Self, u64), String> {
        let (source, direct, identity) = Self::probe_owned_source(root)?;
        let selection = crate::weather::runtime::Selection {
            area: 26,
            tag: *b"thdr",
            source: identity,
        };
        let mut candidate =
            Self::new_owned_vm_test(Arc::new(source), &direct, selection.identity() ^ start)?;
        candidate.source_identity = Some(identity);
        Ok((candidate, identity))
    }
    /// Probe consistency fingerprint, never source authentication.
    pub fn source_identity(&self) -> Option<u64> {
        self.source_identity
    }
    pub fn tick(&self) -> u32 {
        self.committed.tick()
    }
    #[cfg(feature = "lightning-owned-probe")]
    pub(crate) fn into_probe_simulation(self) -> WeatherSimulation {
        self.committed
    }
    /// Synthetic multiplicity over the owned graph, only for testing replay
    /// across multiple requests; this does not claim owned frsh batches two.
    #[cfg(all(test, feature = "lightning-owned-probe"))]
    pub(crate) fn probe_owned_two_queries(
        root: &std::path::Path,
        seed: u64,
    ) -> Result<Self, String> {
        let (mut source, direct, _) =
            crate::original_emote::weather::candidate_owned_full_wez4(root)?;
        let frsh = source
            .generators
            .iter_mut()
            .find(|g| g.name == *b"frsh")
            .ok_or("owned frsh missing")?;
        frsh.flags = (frsh.flags & !0x1ff) | 1;
        Self::new_owned_vm_test(Arc::new(source), &direct, seed)
    }
    pub fn live_particles(&self) -> usize {
        self.committed.live_particles()
    }
    /// Prepare the actual runtime callback groups from one committed candidate
    /// tick. The camera is the exact input for that tick, never a newer view.
    /// The source token is caller supplied, not an authenticated fingerprint.
    pub fn frame(
        &self,
        tick: u32,
        frame: u64,
        opacity: f32,
    ) -> Result<crate::weather::runtime::Frame, String> {
        if self.pending.is_some() {
            return Err("candidate frame unavailable while a tick is pending".into());
        }
        let input = self
            .committed_input
            .ok_or("candidate has no committed frame")?;
        if input.tick != tick || input.frame != frame {
            return Err("candidate frame identity is stale".into());
        }
        let (draws, groups) = self.committed.draws_grouped(input.camera, opacity)?;
        let frame = crate::weather::runtime::Frame {
            resource: input.source_identity,
            selection: None,
            particles: self.committed.source.clone(),
            draws,
            groups,
        };
        frame.validate_groups()?;
        Ok(frame)
    }
    pub fn drain_sounds(&mut self) -> Result<Vec<u32>, String> {
        if self.pending.is_some() {
            return Err("candidate audio is unavailable while a tick is pending".into());
        }
        Ok(self.committed.simulation.drain_sounds())
    }
    pub fn begin(&mut self, input: Input) -> Result<Progress, String> {
        if self.pending.is_some() {
            return Err("candidate tick already pending".into());
        }
        if self
            .source_identity
            .is_some_and(|expected| expected != input.source_identity)
        {
            return Err("candidate source consistency fingerprint changed".into());
        }
        if self
            .binding
            .is_some_and(|binding| binding != Binding::from(input))
        {
            return Err("candidate owner/source/scene binding changed".into());
        }
        if input.tick
            != self
                .tick()
                .checked_add(1)
                .ok_or("candidate tick exhausted")?
            || input.scene_epoch == 0
            || input.owner == 0
            || input.owner_generation == 0
            || input.source_identity == 0
            || input.frame == 0
            || input.viewport[0] == 0
            || input.viewport[1] == 0
            || input.viewport[0] > 16384
            || input.viewport[1] > 16384
            || input.projection.iter().any(|v| !v.is_finite())
            || !Mat4::from_cols_array(&input.projection)
                .determinant()
                .is_finite()
            || Mat4::from_cols_array(&input.projection).determinant().abs() < 1e-8
            || !input.camera.valid()
            || !input.camera.view.determinant().is_finite()
            || !input.focal.is_finite()
            || input.focal <= 0.
            || !input.day_phase.is_finite()
            || !(0. ..=1.).contains(&input.day_phase)
            || input
                .light
                .is_some_and(|v| v.iter().any(|x| !x.is_finite()))
        {
            return Err("invalid candidate tick/frame inputs".into());
        }
        let nonce = self
            .nonce
            .checked_add(1)
            .ok_or("candidate nonce exhausted")?;
        let pending = Pending {
            input,
            nonce,
            answers: Vec::new(),
            requested: None,
        };
        let (next, progress) = self.replay(&pending)?;
        self.nonce = nonce;
        self.binding = Some(Binding::from(input));
        match next {
            Some(next) => {
                self.committed = next;
                self.committed_input = Some(input);
            }
            None => {
                let mut pending = pending;
                pending.requested = match &progress {
                    Progress::Need(q) => Some(q.clone()),
                    _ => None,
                };
                self.pending = Some(pending)
            }
        }
        Ok(progress)
    }
    pub fn answer(&mut self, answer: Answer) -> Result<Progress, String> {
        let mut pending = self
            .pending
            .clone()
            .ok_or("candidate has no pending query")?;
        if pending.requested.as_ref() != Some(&answer.request) || !answer.sort.is_finite() {
            return Err("stale or invalid candidate answer".into());
        }
        if pending.answers.len() >= MAX_QUERIES {
            return Err("candidate lightning query cap reached".into());
        }
        pending.answers.push(answer);
        let (next, progress) = self.replay(&pending)?;
        match next {
            Some(next) => {
                self.committed = next;
                self.committed_input = Some(pending.input);
                self.pending = None;
            }
            None => {
                pending.requested = match &progress {
                    Progress::Need(q) => Some(q.clone()),
                    _ => None,
                };
                self.pending = Some(pending)
            }
        }
        Ok(progress)
    }
    fn replay(&self, pending: &Pending) -> Result<(Option<WeatherSimulation>, Progress), String> {
        let mut next = self.committed.clone();
        next.simulation.weather_lightning = Some(Replay::new(pending));
        next.advance_to_at(
            pending.input.tick,
            pending.input.camera,
            pending.input.light,
            pending.input.day_phase,
        )?;
        let replay = next
            .simulation
            .weather_lightning
            .take()
            .ok_or("candidate replay state missing")?;
        if let Some(error) = replay.error {
            return Err(error);
        }
        if let Some(request) = replay.missing {
            return Ok((None, Progress::Need(request)));
        }
        if replay.cursor != pending.answers.len() {
            return Err("unused candidate answers".into());
        }
        Ok((
            Some(next),
            Progress::Committed {
                tick: pending.input.tick,
                rgba: replay.rgba,
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lightning::Coverage;
    #[test]
    fn probe_source_consistency_fingerprint_frames_all_effective_inputs() {
        let fingerprint = crate::original_emote::weather::probe_source_fingerprint;
        let a = fingerprint(b"area", b"literal", b"encoded", Some(b"system"));
        assert_ne!(a, 0);
        assert_eq!(
            a,
            fingerprint(b"area", b"literal", b"encoded", Some(b"system"))
        );
        for changed in [
            fingerprint(b"area!", b"literal", b"encoded", Some(b"system")),
            fingerprint(b"area", b"literal!", b"encoded", Some(b"system")),
            fingerprint(b"area", b"literal", b"encoded!", Some(b"system")),
            fingerprint(b"area", b"literal", b"encoded", Some(b"system!")),
            fingerprint(b"area", b"literal", b"encoded", None),
        ] {
            assert_ne!(a, changed);
        }
        assert_ne!(
            fingerprint(b"ab", b"c", b"", None),
            fingerprint(b"a", b"bc", b"", None)
        );
        assert_ne!(
            fingerprint(b"", b"", b"", None),
            fingerprint(b"", b"", b"", Some(b""))
        );
    }
    #[cfg(feature = "lightning-owned-probe")]
    #[test]
    fn owned_1wez_staged_admission_rejects_changed_program_model_and_draw_state() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let mut candidate = Candidate::probe_owned_wez4(std::path::Path::new(&root), 123).unwrap();
        let mut context = input(1, 30001);
        context.source_identity = candidate.source_identity().unwrap();
        context.camera.view = Mat4::from_translation(Vec3::new(0., 75., -100.));
        let progress = candidate.begin(context).unwrap();
        accept_all(&mut candidate, progress);
        context.tick = 2;
        context.frame += 1;
        let progress = candidate.begin(context).unwrap();
        accept_all(&mut candidate, progress);
        let source = &candidate.committed.source;
        let draw = candidate
            .committed
            .draws(context.camera, 1.)
            .unwrap()
            .into_iter()
            .find(|draw| source.visuals[draw.visual].name == *b"1wez")
            .expect("owned 1wez draw");
        assert!(supports_owned_staged_draw(source, &draw));
        for change in 0..3 {
            let mut wrong = draw;
            match change {
                0 => wrong.mmb_bit28 = false,
                1 => wrong.depth_write = false,
                _ => wrong.blend = Blend::Additive,
            }
            assert!(!supports_owned_staged_draw(source, &wrong));
        }
        let mut wrong = (**source).clone();
        wrong
            .generators
            .iter_mut()
            .find(|g| g.name == *b"wez1")
            .unwrap()
            .ops[2][3]
            .args[0] ^= 1;
        assert!(
            !supports_owned_staged_draw(&wrong, &draw),
            "modified U-scroll operand must reject"
        );
        let mut wrong = (**source).clone();
        wrong.visuals[draw.visual].layer.mesh.vertices[0].color[0] = 0.;
        assert!(
            !supports_owned_staged_draw(&wrong, &draw),
            "modified vertex diffuse must reject"
        );
        let mut wrong = (**source).clone();
        wrong.visuals[draw.visual].mmb_sections[0].texture[0] ^= 1;
        assert!(
            !supports_owned_staged_draw(&wrong, &draw),
            "wrong scoped texture name must reject"
        );
        let sibling = candidate
            .committed
            .draws(context.camera, 1.)
            .unwrap()
            .into_iter()
            .find(|d| source.visuals[d.visual].name == *b"2wez")
            .expect("owned 2wez draw");
        assert!(supports_owned_2wez_alpha(source, &sibling));
        for change in 0..5 {
            let mut wrong = (**source).clone();
            match change {
                0 => wrong.visuals[sibling.visual].mmb_sections[0].texture[0] ^= 1,
                1 => wrong.visuals[sibling.visual].layer.mesh.vertices[0].color[0] = 0.,
                2 => {
                    wrong
                        .generators
                        .iter_mut()
                        .find(|g| g.name == *b"wez2")
                        .unwrap()
                        .create
                        .position[1] += 1.
                }
                3 => {
                    wrong
                        .generators
                        .iter_mut()
                        .find(|g| g.name == *b"wez3")
                        .unwrap()
                        .ops[2]
                        .iter_mut()
                        .find(|o| o.code == 0x27)
                        .unwrap()
                        .args[0] ^= 1
                }
                _ => {
                    wrong
                        .generators
                        .iter_mut()
                        .find(|g| g.name == *b"wez2")
                        .unwrap()
                        .name = *b"fake"
                }
            }
            assert!(
                !supports_owned_2wez_alpha(&wrong, &sibling),
                "changed sibling/model signature {change}"
            );
            assert!(
                !supports_owned_staged_draw(&wrong, &sibling),
                "unsupported sibling rejects staged frame"
            );
        }
        for change in 0..3 {
            let mut wrong = sibling;
            match change {
                0 => wrong.mmb_bit28 = true,
                1 => wrong.depth_write = true,
                _ => wrong.blend = Blend::Additive,
            }
            assert!(!supports_owned_2wez_alpha(source, &wrong));
        }
    }
    #[cfg(feature = "lightning-owned-probe")]
    #[test]
    fn owned_full_owner_retains_certified_siblings_through_finite_lightning_retirement() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let mut candidate = Candidate::probe_owned_wez4(std::path::Path::new(&root), 123).unwrap();
        let mut context = input(1, 31001);
        context.source_identity = candidate.source_identity().unwrap();
        context.camera.view = Mat4::from_translation(Vec3::new(0., 75., -100.));
        let mut births = 0;
        let mut siblings = None;
        let child = candidate
            .committed
            .source
            .generators
            .iter()
            .position(|g| g.name == *b"thdr")
            .unwrap();
        let mut saw_child = false;
        let mut saw_ligh_draw = false;
        let mut retired = None;
        for tick in 1..=400 {
            context.tick = tick;
            context.frame = 31000 + u64::from(tick);
            let progress = candidate.begin(context).unwrap();
            accept_all(&mut candidate, progress);
            births += candidate.drain_sounds().unwrap().len();
            let frame = candidate.frame(tick, context.frame, 1.).unwrap();
            assert!(
                frame
                    .draws
                    .iter()
                    .all(|draw| supports_owned_staged_draw(&frame.particles, draw)),
                "unsupported draw at tick {tick}"
            );
            let groups = frame
                .groups
                .iter()
                .map(|g| {
                    (
                        frame.particles.visuals()[frame.draws[g.range.start].visual].name(),
                        g.particle,
                    )
                })
                .collect::<Vec<_>>();
            saw_ligh_draw |= groups.iter().any(|(name, _)| *name == *b"ligh");
            let live_child = candidate
                .committed
                .simulation
                .particles
                .iter()
                .any(|p| p.generator == child);
            saw_child |= live_child;
            if saw_child && !live_child && retired.is_none() {
                retired = Some(tick);
            }
            if tick >= 2 {
                let mut retained = groups
                    .iter()
                    .filter(|(name, _)| *name == *b"1wez" || *name == *b"2wez")
                    .copied()
                    .collect::<Vec<_>>();
                retained.sort();
                assert_eq!(
                    retained.len(),
                    3,
                    "all persistent sibling callbacks at tick {tick}"
                );
                if let Some(expected) = &siblings {
                    assert_eq!(
                        &retained, expected,
                        "persistent parent identities must survive lightning retirement"
                    );
                } else {
                    siblings = Some(retained);
                }
                let cloud = frame
                    .draws
                    .iter()
                    .find(|draw| frame.particles.visuals()[draw.visual].name() == *b"1wez")
                    .unwrap();
                assert_eq!(cloud.tint[..3], [20. / 255., 19. / 255., 30. / 255.]);
                assert!(
                    (cloud.uv[0] - tick as f32 * f32::from_bits(961656597)).abs() < 1e-5
                        && cloud.uv[1] == 0.
                );
            }
        }
        assert!(
            saw_child && saw_ligh_draw && retired.is_some(),
            "finite ligh child must draw and retire in bounded simulation"
        );
        assert_eq!(
            births, 2,
            "probe sound requests occur once, with no external audio claim"
        );
        eprintln!("owned full-owner lifecycle PASS: ligh retired at {retired:?}, three persistent sibling callbacks and day0/U preserved through tick400; engine RNG and simulated audio only");
    }
    fn source() -> Arc<Particles> {
        let mut source = (*super::super::tests::rain()).clone();
        let generator = &mut source.generators[0];
        generator.name = *b"frsh";
        generator.flags = (1 << 12) | 1; // two ordinary parents per batch
        generator.interval = [19, 0];
        generator.create.flags = FLAG_BILLBOARD | (1 << 22);
        generator.create.position = [0., 0., -100.];
        generator.create.life = 25;
        generator.create.life_random = 10;
        generator.ops = [
            vec![],
            vec![Op {
                code: 0x16,
                reg: 0,
                args: vec![0x0080_8080],
            }],
            vec![
                Op {
                    code: 0x2e,
                    reg: 0,
                    args: vec![130f32.to_bits(), 150f32.to_bits(), 0],
                },
                Op {
                    code: 0x53,
                    reg: 0,
                    args: vec![8f32.to_bits(), 1f32.to_bits()],
                },
                Op {
                    code: 0x60,
                    reg: 0,
                    args: vec![
                        50f32.to_bits(),
                        150f32.to_bits(),
                        4096f32.to_bits(),
                        65536f32.to_bits(),
                        0,
                        1,
                    ],
                },
                Op {
                    code: 0x50,
                    reg: 0,
                    args: vec![],
                },
            ],
            vec![],
        ];
        let mut sound = generator.clone();
        sound.name = *b"se01";
        sound.flags = 1 << 12;
        sound.create.kind = KIND_SOUND;
        sound.create.flags = 0;
        sound.visual = None;
        sound.wave = Some(777);
        sound.ops = Default::default();
        source.generators.push(sound);
        Arc::new(source)
    }
    fn input(tick: u32, frame: u64) -> Input {
        Input {
            tick,
            scene_epoch: 10,
            owner: 11,
            owner_generation: 12,
            source_identity: 13,
            frame,
            viewport: [640, 480],
            projection: Mat4::IDENTITY.to_cols_array(),
            camera: Camera {
                view: Mat4::IDENTITY,
                distance: 150.,
            },
            focal: 1.,
            light: None,
            day_phase: 0.,
            base_rgba: [0, 0, 0, 128],
        }
    }
    fn accept_all(candidate: &mut Candidate, mut progress: Progress) -> ([u8; 4], Vec<Request>) {
        let mut queries = Vec::new();
        loop {
            match progress {
                Progress::Need(q) => {
                    queries.push(q.clone());
                    progress = candidate
                        .answer(Answer {
                            request: q,
                            sort: 0.,
                            coverage: Coverage::from_samples(64).unwrap(),
                        })
                        .unwrap();
                }
                Progress::Committed { rgba, .. } => return (rgba, queries),
            }
        }
    }
    #[test]
    fn candidate_replays_actual_weather_tick_atomically_with_birth_rng_and_audio() {
        let data = source();
        // re738: 53/60 run live in ordinary weather too.
        assert!(
            WeatherSimulation::new(data.clone(), &[0, 1], 42).is_ok(),
            "live admission (re738)"
        );
        let mut a = Candidate::new(data.clone(), &[0, 1], 42).unwrap();
        let mut b = Candidate::new(data, &[0, 1], 42).unwrap();
        let before = format!("{:?}", a.committed);
        let first = a.begin(input(1, 100)).unwrap();
        let q = match &first {
            Progress::Need(q) => q.clone(),
            _ => panic!("actual 53 must request supplied result"),
        };
        assert_eq!(a.tick(), 0);
        assert_eq!(a.live_particles(), 0);
        assert_eq!(
            format!("{:?}", a.committed),
            before,
            "births, RNG and sounds cannot escape pending clone"
        );
        assert!(a.drain_sounds().is_err());
        let mut stale = q.clone();
        stale.frame += 1;
        assert!(a
            .answer(Answer {
                request: stale,
                sort: 0.,
                coverage: Coverage::from_samples(64).unwrap()
            })
            .is_err());
        assert_eq!(format!("{:?}", a.committed), before);
        let (rgba, queries) = accept_all(&mut a, first);
        assert_eq!(queries.len(), 2);
        assert_ne!(queries[0].particle, queries[1].particle);
        assert_eq!(
            rgba,
            [0, 0, 0, 128],
            "first 2E sees zero cached view even though 53 is queried"
        );
        assert_eq!(a.tick(), 1);
        assert_eq!(a.live_particles(), 2);
        assert_eq!(
            a.drain_sounds().unwrap(),
            [777],
            "candidate audio publishes once only after commit"
        );
        let p = b.begin(input(1, 100)).unwrap();
        let (same, q2) = accept_all(&mut b, p);
        assert_eq!(queries, q2);
        assert_eq!(rgba, same);
        assert_eq!(b.drain_sounds().unwrap(), [777]);
        assert_eq!(
            format!("{:?}", a.committed),
            format!("{:?}", b.committed),
            "replays preserve PRNG, instances and births exactly"
        );
        let p = a.begin(input(2, 101)).unwrap();
        let (rgba, next) = accept_all(&mut a, p);
        assert_eq!(next.len(), 2);
        assert_eq!(
            rgba,
            [128, 128, 128, 128],
            "two retained particles each contribute at distance100"
        );
        assert_eq!(a.drain_sounds().unwrap(), Vec::<u32>::new());
    }

    #[test]
    fn candidate_rejects_finite_matrices_with_nonfinite_determinants() {
        let mut candidate = Candidate::new(source(), &[0, 1], 42).unwrap();
        let mut bad = input(1, 100);
        bad.projection = Mat4::from_diagonal(glam::Vec4::splat(1e30)).to_cols_array();
        assert!(bad.projection.iter().all(|v| v.is_finite()));
        assert!(candidate.begin(bad).is_err());
        bad.projection = [1e30; 16];
        assert!(!Mat4::from_cols_array(&bad.projection)
            .determinant()
            .is_finite());
        assert!(candidate.begin(bad).is_err());
        bad = input(1, 100);
        bad.camera.view = Mat4::from_diagonal(glam::Vec4::splat(1e30));
        assert!(candidate.begin(bad).is_err());
        assert_eq!(candidate.tick(), 0);
    }
    #[test]
    fn candidate_rejects_malformed_context_stale_reply_and_unsupported_graphs() {
        let data = source();
        let mut a = Candidate::new(data.clone(), &[0, 1], 42).unwrap();
        let mut bad = input(2, 100);
        assert!(a.begin(bad).is_err());
        bad.tick = 1;
        bad.viewport[0] = 0;
        assert!(a.begin(bad).is_err());
        bad = input(1, 100);
        bad.focal = f32::NAN;
        assert!(a.begin(bad).is_err());
        let p = a.begin(input(1, 100)).unwrap();
        let q = match p {
            Progress::Need(q) => q,
            _ => panic!(),
        };
        assert!(a.begin(input(1, 100)).is_err());
        assert!(a
            .answer(Answer {
                request: q.clone(),
                sort: f32::NAN,
                coverage: Coverage::from_samples(1).unwrap()
            })
            .is_err());
        let next = a
            .answer(Answer {
                request: q.clone(),
                sort: 0.,
                coverage: Coverage::from_samples(1).unwrap(),
            })
            .unwrap();
        assert!(
            a.answer(Answer {
                request: q,
                sort: 0.,
                coverage: Coverage::from_samples(1).unwrap()
            })
            .is_err(),
            "duplicate cannot advance a later query"
        );
        accept_all(&mut a, next);
        assert_eq!(a.tick(), 1);
        for mutate in [0, 1, 2, 3] {
            let mut changed = input(2, 101);
            match mutate {
                0 => changed.scene_epoch += 1,
                1 => changed.owner += 1,
                2 => changed.owner_generation += 1,
                _ => changed.source_identity += 1,
            }
            assert!(
                a.begin(changed).is_err(),
                "binding {mutate} must not change"
            );
        }
        assert_eq!(a.tick(), 1);
        let mut wrong = (*data).clone();
        wrong.generators[0].ops[2].swap(1, 2);
        assert!(Candidate::new(Arc::new(wrong), &[0, 1], 42).is_err());
    }

    #[test]
    fn candidate_owned_frsh_full_graph_replays_without_early_side_effects() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let (source, root) =
            crate::original_emote::weather::candidate_owned_frsh(std::path::Path::new(&root))
                .expect("convert exact owned frsh graph for this test only");
        let names: Vec<_> = source.generators.iter().map(|g| g.name).collect();
        for g in &source.generators {
            eprintln!(
                "owned candidate generator {:?} anchor={:#x} flags={:#x} create={:?} interval={:?} wave={:?} ops={:?}",
                g.name,
                g.anchor,
                g.flags,
                g.create,
                g.interval,
                g.wave,
                g.ops.iter().map(|section| section.iter().map(|op| (op.code, op.reg, op.args.clone())).collect::<Vec<_>>()).collect::<Vec<_>>()
            );
        }
        assert!(names.contains(b"frsh") && names.contains(b"thdr") && names.contains(b"se01"));
        assert!(source
            .generators
            .iter()
            .any(|g| g.name == *b"se01" && g.wave.is_some()));
        assert_ne!(source.generators[usize::from(root)].flags & (1 << 12), 0);
        let source = Arc::new(source);
        // re738: live weather runs 53/60 too.
        assert!(WeatherSimulation::new(source.clone(), &[root], 123).is_ok());
        // re731: the finite thdr bolt mesh meets the weather MMB contract, so
        // the ordinary candidate builds.
        assert!(
            Candidate::new(source.clone(), &[root], 123).is_ok(),
            "the thdr bolt mesh is admitted by the re731 MMB contract"
        );
        let mut candidate = Candidate::new_owned_vm_test(source, &[root], 123).unwrap();
        let mut context = input(1, 8001);
        context.camera.view = Mat4::from_translation(Vec3::new(0., 75., -100.));
        let before = format!("{:?}", candidate.committed);
        let initial = candidate.begin(context).unwrap();
        let first = match &initial {
            Progress::Need(q) => q,
            _ => panic!("owned frsh must issue its 53 query"),
        };
        assert_eq!(first.view, [0., 0., -100.]);
        assert_eq!(first.world, [0., -75., 0.]);
        assert_eq!(format!("{:?}", candidate.committed), before);
        assert!(
            candidate.drain_sounds().is_err(),
            "no audio escapes a pending tick"
        );
        let (rgba, queries) = accept_all(&mut candidate, initial);
        assert!(!queries.is_empty());
        assert_eq!(rgba, context.base_rgba, "prior cached zero 2E precedes 53");
        let sounds = candidate.drain_sounds().unwrap();
        assert!(
            !sounds.is_empty(),
            "the actual child sound starts only at commit"
        );
        context.tick = 2;
        context.frame += 1;
        let second = candidate.begin(context).unwrap();
        let (rgba, queries) = accept_all(&mut candidate, second);
        assert!(!queries.is_empty());
        assert!(
            rgba[..3].iter().any(|v| *v > 0),
            "positive owned flash after prepared view is retained"
        );
        assert_eq!(rgba[3], context.base_rgba[3]);
        assert!(
            candidate.drain_sounds().unwrap().is_empty(),
            "replay cannot duplicate sound"
        );
        eprintln!("owned frsh candidate PASS: {names:?}, first committed sounds={}, second tick queries={}, rgba={rgba:?}; supplied full coverage and K=0, not live GPU/native-depth proof", sounds.len(), queries.len());
    }

    #[test]
    fn candidate_owned_frsh_direct_graph_isolation_census() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let census = crate::original_emote::weather::candidate_owned_isolation_census(
            std::path::Path::new(&root),
        )
        .unwrap();
        assert!(census.contains("frsh@"));
        eprintln!("owned-only isolation census (not native shared-PRNG proof): {census}");
    }

    #[test]
    fn candidate_owned_full_wez4_owner_keeps_siblings_rng_and_audio_transactional() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let (source, direct, _) =
            crate::original_emote::weather::candidate_owned_full_wez4(std::path::Path::new(&root))
                .expect("all five actual owned direct roots must convert");
        let mut root_names: Vec<_> = direct
            .iter()
            .map(|i| source.generators[usize::from(*i)].name)
            .collect();
        root_names.sort();
        assert_eq!(
            root_names,
            [*b"frsh", *b"se02", *b"wez1", *b"wez2", *b"wez3"]
        );
        let source = Arc::new(source);
        assert!(
            Candidate::new(source.clone(), &direct, 123).is_ok(),
            "re731: the finite thdr draw meets the weather MMB contract"
        );
        let mut a = Candidate::new_owned_vm_test(source.clone(), &direct, 123).unwrap();
        let mut b = Candidate::new_owned_vm_test(source, &direct, 123).unwrap();
        let mut context = input(1, 9001);
        context.camera.view = Mat4::from_translation(Vec3::new(0., 75., -100.));
        let before = format!("{:?}", a.committed);
        let p = a.begin(context).unwrap();
        assert!(
            matches!(p, Progress::Need(_)),
            "the real frsh issues a query"
        );
        assert_eq!(
            format!("{:?}", a.committed),
            before,
            "no sibling births, RNG or audio publish before the owner transaction commits"
        );
        assert!(a.drain_sounds().is_err());
        let (rgba, q) = accept_all(&mut a, p);
        assert!(!q.is_empty());
        assert_eq!(rgba, context.base_rgba);
        let sounds = a.drain_sounds().unwrap();
        assert!(
            !sounds.is_empty(),
            "owned sounds publish only after the full tick commits"
        );
        let p2 = b.begin(context).unwrap();
        let (rgba2, q2) = accept_all(&mut b, p2);
        assert_eq!((rgba, &q), (rgba2, &q2));
        assert_eq!(b.drain_sounds().unwrap(), sounds);
        assert_eq!(
            format!("{:?}", a.committed),
            format!("{:?}", b.committed),
            "replay preserves the shared owner RNG, instances, births and sound queues"
        );
        let mut sibling_count = 0;
        for tick in 2..=5 {
            context.tick = tick;
            context.frame += 1;
            let p = a.begin(context).unwrap();
            let _ = accept_all(&mut a, p);
            sibling_count = a
                .committed
                .simulation
                .particles
                .iter()
                .filter(|p| {
                    matches!(
                        a.committed.source.generators[p.generator].name,
                        [b'w', b'e', b'z', b'1'..=b'3']
                    )
                })
                .count();
            if sibling_count > 0 {
                break;
            }
        }
        assert!(
            sibling_count > 0,
            "the real non-lightning sibling effects must remain present"
        );
        eprintln!("owned full wez4 candidate PASS: roots={root_names:?}, first-tick queries={}, committed sounds={}, live non-lightning sibling parents={sibling_count}; test-local VM only, no native RNG or live MMB equivalence", q.len(), sounds.len());
    }

    #[test]
    fn owned_probe_checkpoint_requires_observed_audio_completion() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let (source, direct, _) =
            crate::original_emote::weather::candidate_owned_full_wez4(std::path::Path::new(&root))
                .unwrap();
        let mut candidate = Candidate::new_owned_vm_test(Arc::new(source), &direct, 123).unwrap();
        let mut context = input(1, 9001);
        context.camera.view = Mat4::from_translation(Vec3::new(0., 75., -100.));
        let progress = candidate.begin(context).unwrap();
        accept_all(&mut candidate, progress);
        let mut writer = crate::weather::checkpoint::Writer::default();
        assert!(
            candidate.committed.encode_state(&mut writer).is_err(),
            "undelivered audio must prevent checkpointing"
        );
        // This test simulates delivery and explicit backend completion; it
        // does not claim a live audio system or exactly-once cold resume.
        let events = candidate.committed.simulation.drain_sound_events();
        let particles: Vec<_> = events
            .iter()
            .filter_map(|event| match event {
                SoundEvent::Start { particle, .. } => Some(*particle),
                SoundEvent::Stop { .. } => None,
            })
            .collect();
        assert_eq!(particles.len(), 2);
        assert_eq!(candidate.committed.simulation.live_sound_particles(), 2);
        let mut writer = crate::weather::checkpoint::Writer::default();
        assert!(
            candidate.committed.encode_state(&mut writer).is_err(),
            "delivered but still playing audio must prevent checkpointing"
        );
        for particle in particles {
            assert!(candidate
                .committed
                .simulation
                .finish_sound_particle(particle));
        }
        assert_eq!(candidate.committed.simulation.live_sound_particles(), 0);
        let mut writer = crate::weather::checkpoint::Writer::default();
        candidate
            .committed
            .encode_state(&mut writer)
            .expect("quiescent actual simulation state must pass existing state validation");
        assert!(!writer.0.is_empty());
        let exact_source = candidate.committed.source.clone();
        let mut ordinary = crate::weather::checkpoint::Reader::new(&writer.0);
        // re738: the production decoder admits the live 53/60 graph.
        assert!(
            WeatherSimulation::decode_state(&mut ordinary, exact_source.clone(), &direct).is_ok(),
            "production decoder admits live 53/60 (re738)"
        );
        let mut changed = (*exact_source).clone();
        changed
            .generators
            .iter_mut()
            .find(|g| g.name == *b"thdr")
            .unwrap()
            .flags |= GEN_SINGLE_FILE;
        let mut wrong = crate::weather::checkpoint::Reader::new(&writer.0);
        assert!(
            WeatherSimulation::decode_probe_state(&mut wrong, Arc::new(changed), &direct).is_err(),
            "changed child signature must not use this probe decoder"
        );
        let mut reader = crate::weather::checkpoint::Reader::new(&writer.0);
        let cold =
            WeatherSimulation::decode_probe_state(&mut reader, exact_source, &direct).unwrap();
        assert!(reader.done());
        let mut canonical = crate::weather::checkpoint::Writer::default();
        cold.encode_state(&mut canonical).unwrap();
        assert_eq!(canonical.0, writer.0);
        let mut resumed = Candidate {
            committed: cold,
            pending: None,
            nonce: 0,
            binding: None,
            committed_input: None,
            source_identity: None,
        };
        for tick in 2..=20 {
            context.tick = tick;
            context.frame += 1;
            let a = candidate.begin(context).unwrap();
            let b = resumed.begin(context).unwrap();
            let (a_rgba, _) = accept_all(&mut candidate, a);
            let (b_rgba, _) = accept_all(&mut resumed, b);
            assert_eq!(a_rgba, b_rgba);
            assert_eq!(
                candidate.committed.draws(context.camera, 1.).unwrap(),
                resumed.committed.draws(context.camera, 1.).unwrap()
            );
            assert_eq!(
                format!("{:?}", candidate.committed),
                format!("{:?}", resumed.committed),
                "cold RNG, particles, instances and queues differ at tick {tick}"
            );
        }
        eprintln!("owned quiescent internal codec round-trip PASS after simulated backend delivery/completion, same source/direct/seed, supplied visibility and camera; no production checkpoint, live audio or authenticated source claim");
    }
    #[test]
    fn candidate_owned_thdr_finite_burst_outlives_frsh_without_duplicate_audio() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let (source, root) =
            crate::original_emote::weather::candidate_owned_frsh(std::path::Path::new(&root))
                .unwrap();
        let thdr = source
            .generators
            .iter()
            .position(|g| g.name == *b"thdr")
            .unwrap();
        let frsh = source
            .generators
            .iter()
            .position(|g| g.name == *b"frsh")
            .unwrap();
        let visual = source.generators[thdr].visual.unwrap();
        let mut candidate = Candidate::new_owned_vm_test(Arc::new(source), &[root], 123).unwrap();
        let mut context = input(1, 10001);
        context.camera.view = Mat4::from_translation(Vec3::new(0., 75., -100.));
        let p = candidate.begin(context).unwrap();
        accept_all(&mut candidate, p);
        assert_eq!(candidate.drain_sounds().unwrap(), [2277]);
        let child = candidate
            .committed
            .simulation
            .particles
            .iter()
            .find(|p| p.generator == thdr)
            .expect("owned burst child born with frsh");
        let remaining = child.life;
        assert!((59. ..=359.).contains(&remaining));
        let mut saw_after_parent = false;
        let mut saw_draw = false;
        let mut retired_at = None;
        for tick in 2..=362 {
            context.tick = tick;
            context.frame += 1;
            let p = candidate.begin(context).unwrap();
            accept_all(&mut candidate, p);
            assert!(
                candidate.drain_sounds().unwrap().is_empty(),
                "replaying 53 cannot emit se01 again"
            );
            let child_alive = candidate
                .committed
                .simulation
                .particles
                .iter()
                .any(|p| p.generator == thdr);
            let parent_alive = candidate
                .committed
                .simulation
                .particles
                .iter()
                .any(|p| p.generator == frsh);
            saw_after_parent |= child_alive && !parent_alive;
            let draws = candidate.committed.draws(context.camera, 1.).unwrap();
            saw_draw |= draws
                .iter()
                .any(|draw| draw.visual == usize::from(visual) && draw.matrix.is_finite());
            if !child_alive {
                retired_at = Some(tick);
                break;
            }
        }
        assert!(
            saw_after_parent,
            "the independent owned burst must outlive its frsh parent"
        );
        assert!(
            saw_draw,
            "the unrendered VM must retain an actual owned ligh draw descriptor"
        );
        assert_eq!(
            retired_at,
            Some(remaining as u32 + 1),
            "finite child retires at its actual randomized life boundary"
        );
        eprintln!("owned thdr VM lifecycle PASS: remaining={remaining}, retired={retired_at:?}, se01 once, ligh draw descriptor observed; no GPU material or native RNG claim");
    }

    #[test]
    fn candidate_owned_ligh_model_material_inventory_stays_outside_live_admission() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let (source, root) =
            crate::original_emote::weather::candidate_owned_frsh(std::path::Path::new(&root))
                .unwrap();
        let g = source
            .generators
            .iter()
            .find(|g| g.name == *b"thdr")
            .unwrap();
        let visual = &source.visuals[usize::from(g.visual.unwrap())];
        assert_eq!(visual.name, *b"ligh");
        visual.layer.validate().unwrap();
        assert_eq!(visual.kind, VisualKind::MmbTextured);
        assert_eq!(visual.layer.mesh.vertices.len(), 90);
        assert_eq!(visual.layer.mesh.indices.len(), 90);
        assert_eq!(visual.mmb_sections.len(), 1);
        let section = &visual.mmb_sections[0];
        assert_eq!(
            (
                section.piece,
                section.model,
                section.start,
                section.end,
                section.material
            ),
            (0, 0, 0, 90, 0x8000)
        );
        assert_eq!(&section.texture, b"wez4    lighrud ");
        assert_eq!(visual.layer.surface.images.len(), 1);
        assert_eq!(
            (
                visual.layer.surface.images[0].width,
                visual.layer.surface.images[0].height
            ),
            (128, 128)
        );
        assert!(visual.layer.surface.repeat);
        let mut raw = g.ops.clone();
        // MMB conversion swaps the source packed red/blue channels after the
        // test-local admission check; restore the input to exercise that gate.
        raw[1][7].args[0] = 0x7880_626c;
        assert!(super::super::mmb::owned_vm_test_supported(
            g.name,
            visual.name,
            &g.create,
            g.anchor,
            g.flags,
            g.interval,
            &raw,
            false
        ));
        assert!(super::super::mmb::owned_vm_test_supported(
            g.name,
            visual.name,
            &g.create,
            g.anchor,
            g.flags,
            g.interval,
            &g.ops,
            true
        ));
        let mut changed = raw;
        changed[1][4].args[0] ^= 1;
        assert!(
            !super::super::mmb::owned_vm_test_supported(
                g.name,
                visual.name,
                &g.create,
                g.anchor,
                g.flags,
                g.interval,
                &changed,
                false
            ),
            "owned VM test adapter must reject modified operands"
        );
        assert!(
            Candidate::new(Arc::new(source.clone()), &[root], 123).is_ok(),
            "re731: finite bolt MMBs meet the weather MMB contract"
        );
        eprintln!("owned ligh inventory: kind={:?} sections={:?} vertices={} indices={} bounds={:?} opacity={:?} blend={:?} fog={} images={:?} repeat={}", visual.kind, visual.mmb_sections, visual.layer.mesh.vertices.len(), visual.layer.mesh.indices.len(), visual.layer.mesh.bounds(), visual.layer.opacity.iter().copied().fold((1f32, 0f32), |(lo, hi), a| (lo.min(a), hi.max(a))), visual.layer.blend, visual.layer.fog, visual.layer.surface.images.iter().map(|i| (i.width, i.height)).collect::<Vec<_>>(), visual.layer.surface.repeat);
    }

    #[test]
    fn candidate_owned_ligh_child_draw_rasterizes_with_weather_mmb_material() {
        use renderer::mesh::{MeshRenderer, MmbCombiner, SurfaceBlend};
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let (source, root) =
            crate::original_emote::weather::candidate_owned_frsh(std::path::Path::new(&root))
                .unwrap();
        let index = usize::from(
            source
                .generators
                .iter()
                .find(|g| g.name == *b"thdr")
                .unwrap()
                .visual
                .unwrap(),
        );
        let source = Arc::new(source);
        let mut candidate = Candidate::new_owned_vm_test(source.clone(), &[root], 123).unwrap();
        let mut context = input(1, 10001);
        context.camera.view = Mat4::from_translation(Vec3::new(0., 75., -100.));
        let mut selected = None;
        for tick in 1..=100 {
            context.tick = tick;
            context.frame = 10000 + u64::from(tick);
            let progress = candidate.begin(context).unwrap();
            accept_all(&mut candidate, progress);
            for draw in candidate.committed.draws(context.camera, 1.).unwrap() {
                if draw.visual == index
                    && selected
                        .as_ref()
                        .is_none_or(|old: &Draw| draw.tint[3] > old.tint[3])
                {
                    selected = Some(draw);
                }
            }
        }
        let draw = selected.expect("actual finite child must produce a draw");
        assert!(draw.tint[3] > 0.);
        let visual = &source.visuals[index];
        assert_eq!(visual.kind, VisualKind::MmbTextured);
        let mut mesh = visual.layer.mesh.clone();
        let transform = Mat4::from_scale(Vec3::new(1., -1., 1.)) * draw.matrix;
        for vertex in &mut mesh.vertices {
            vertex.position = transform
                .transform_point3(Vec3::from(vertex.position))
                .to_array();
            vertex.normal = transform
                .transform_vector3(Vec3::from(vertex.normal))
                .try_normalize()
                .unwrap_or(Vec3::Y)
                .to_array();
        }
        let mut surface = visual.layer.surface.clone();
        for v in &mut surface.vertices {
            v.uv[0] += draw.uv[0];
            v.uv[1] += draw.uv[1];
            v.alpha_cutoff = 96. / 255.;
        }
        let bounds = mesh.bounds().unwrap();
        let center = (Vec3::from(bounds.min) + Vec3::from(bounds.max)) * 0.5;
        let radius = (Vec3::from(bounds.max) - Vec3::from(bounds.min)).length() * 0.5;
        assert!(radius.is_finite() && radius > 0.001);
        let normal = mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .find_map(|tri| {
                let a = Vec3::from(mesh.vertices[tri[0] as usize].position);
                let b = Vec3::from(mesh.vertices[tri[1] as usize].position);
                let c = Vec3::from(mesh.vertices[tri[2] as usize].position);
                (b - a).cross(c - a).try_normalize()
            })
            .expect("owned ligh has a nondegenerate face");
        let up = if normal.dot(Vec3::Y).abs() > 0.9 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let eye = center + normal * radius * 3.;
        let vp = Mat4::orthographic_rh(-radius, radius, -radius, radius, radius * 0.1, radius * 8.)
            * Mat4::look_at_rh(eye, center, up);
        let gpu = renderer::Headless::new().expect("owned ligh GPU proof requires an adapter");
        if let Ok(name) = std::env::var("FFXI_PROBE_GPU_NAME") {
            assert!(gpu.adapter_info.name.contains(&name));
        }
        let mut effect =
            MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
        effect.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        effect
            .attach_particle_surface(
                &gpu.device,
                &gpu.queue,
                &mesh,
                &surface,
                &visual.layer.opacity,
                draw.depth_write,
            )
            .unwrap();
        effect.set_surface_blend(match draw.blend {
            Blend::Alpha | Blend::Darken => SurfaceBlend::Alpha,
            Blend::Additive => SurfaceBlend::Additive,
            Blend::Subtractive => SurfaceBlend::Subtractive,
        });
        effect.set_unlit(true);
        effect.set_fog_enabled(visual.layer.fog);
        effect.set_mmb_combiner(Some(MmbCombiner::Textured));
        effect.set_particle_group_order(Some(0));
        effect.set_surface_parameters(draw.tint, [0.; 2]).unwrap();
        let visible = effect.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 128, 128);
        effect
            .set_surface_parameters([draw.tint[0], draw.tint[1], draw.tint[2], 0.], [0.; 2])
            .unwrap();
        let hidden = effect.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 128, 128);
        let changed = (0..128)
            .flat_map(|y| (0..128).map(move |x| (x, y)))
            .filter(|&(x, y)| visible.pixel(x, y) != hidden.pixel(x, y))
            .count();
        assert!(
            changed > 0,
            "owned ligh draw must affect pixels against zero particle alpha: {draw:?}"
        );
        eprintln!("owned ligh GPU draw PASS: adapter={:?}, changed={changed}, tint={:?}, blend={:?}, depth_write={}, fog={}; authored camera, not native pixel-equivalence proof", gpu.adapter_info, draw.tint, draw.blend, draw.depth_write, visual.layer.fog);
    }
}
