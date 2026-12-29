//! ENGINE-AUTHORED: thin lines drawn in the world. An arc from every monster
//! in a fight to the one it is after (red), and, when chosen, one from the
//! player to the target (blue); and a row of soft floating dots across each
//! exit of the area near the player. The original draws neither. The shapes,
//! colours and distances are this engine's own.
//!
//! Whom a monster is after is the host's answer
//! (`State::monster_target`), read each frame; nothing here decides it.
use crate::play::PlayState;
use engine::{
    glam::{Vec2, Vec3},
    mesh::{MeshData, MeshVertex},
    surface::{AlphaMode, MeshSurface, RgbaImage, SurfaceVertex},
};
use renderer::mesh::{MeshRenderer, SurfaceBlend};
use viewer::settings::TargetLines;
use world_core::{collision::CollisionWorld, pets::Recipient};

/// Arcs at once, and the pieces of one.
const ARCS: usize = 16;
const PIECES: usize = 20;
/// Dots at once, and the metres between two.
const DOTS: usize = 192;
const APART: f32 = 0.8;
const QUADS: usize = ARCS * PIECES + DOTS;
/// Farther monsters show no arc.
const ARC_RANGE: f32 = 60.;
/// The dots fade out from the first to the second distance.
const DOT_FADE: [f32; 2] = [22., 45.];
/// The place beyond is named this near to its line.
const NAMED: f32 = 18.;
/// The soft spot both are drawn with.
const SPOT: u32 = 16;

const RED: [f32; 3] = [1., 0.07, 0.04];
const BLUE: [f32; 3] = [0.15, 0.5, 1.];
const EXIT: [f32; 3] = [0.5, 0.8, 1.];

/// Where an area is left: a strip of ground.
#[derive(Clone, Debug, PartialEq)]
pub struct Exit {
    pub middle: Vec3,
    /// Along the line, and from the middle to each end.
    pub along: Vec2,
    pub half: f32,
    /// From the middle to the strip's edges, across the line.
    pub depth: f32,
    /// The heights the way out is taken at.
    pub heights: [f32; 2],
    pub destination: String,
}
impl Exit {
    /// The owned trigger box of a zone line.
    pub fn of_box(centre: Vec3, yaw: f32, scale: Vec3, destination: String) -> Self {
        let (s, c) = yaw.sin_cos();
        let (x, z) = (Vec2::new(c, -s), Vec2::new(s, c));
        let (along, half, depth) = if scale.x >= scale.z {
            (x, scale.x, scale.z)
        } else {
            (z, scale.z, scale.x)
        };
        Self {
            middle: centre,
            along,
            half: half * 0.5,
            depth: depth * 0.5,
            heights: [centre.y - scale.y * 0.5, centre.y + scale.y * 0.5],
            destination,
        }
    }
    /// An authored passage's plane between two ends.
    pub fn of_plane(ends: [Vec3; 2], heights: [f32; 2], destination: String) -> Self {
        let [a, b] = ends;
        let d = Vec2::new(b.x - a.x, b.z - a.z);
        Self {
            middle: (a + b) * 0.5,
            along: d.normalize_or(Vec2::X),
            half: d.length() * 0.5,
            depth: 0.,
            heights,
            destination,
        }
    }
    fn across(&self) -> Vec2 {
        Vec2::new(-self.along.y, self.along.x)
    }
    fn side(&self, from: Vec3) -> f32 {
        let d = Vec2::new(from.x - self.middle.x, from.z - self.middle.z);
        if d.dot(self.across()) < 0. {
            -1.
        } else {
            1.
        }
    }
    /// How far `from` is from the strip on the ground plane.
    fn distance(&self, from: Vec3) -> f32 {
        let d = Vec2::new(from.x - self.middle.x, from.z - self.middle.z);
        let over = |v: f32, half: f32| (v.abs() - half).max(0.);
        Vec2::new(
            over(d.dot(self.along), self.half),
            over(d.dot(self.across()), self.depth),
        )
        .length()
    }
    /// The dots on the ground across the exit, on the edge at `side`; on its
    /// middle or far edge where nobody can stand on that one.
    fn dots(&self, collision: &CollisionWorld, side: f32) -> Vec<Vec3> {
        let count = (self.half * 2. / APART).floor().clamp(0., 256.) as i32;
        let row = |out: f32| -> Vec<Vec3> {
            (0..=count)
                .filter_map(|i| {
                    let along = (i as f32 - count as f32 * 0.5) * APART;
                    let at = Vec2::new(self.middle.x, self.middle.z)
                        + self.along * along
                        + self.across() * out;
                    let ground = collision.ground(at, self.heights[1])?.height;
                    let feet = Vec3::new(at.x, ground, at.y);
                    (ground >= self.heights[0] - 1. && collision.can_stand(feet, 0.3))
                        .then_some(feet)
                })
                .collect()
        };
        [side * self.depth, 0., -side * self.depth]
            .into_iter()
            .map(row)
            .find(|r| !r.is_empty())
            .unwrap_or_default()
    }
}

/// One corner of a quad: place, colour, opacity, place on the soft spot.
type Corner = (Vec3, [f32; 3], f32, [f32; 2]);

/// The quads of an arc from `from` to `to` as seen from `eye`. `flow` (0 to 1)
/// is where the brighter stretch that runs towards the target is.
fn arc(from: Vec3, to: Vec3, eye: Vec3, colour: [f32; 3], flow: f32, out: &mut Vec<[Corner; 4]>) {
    let length = from.distance(to);
    if !length.is_finite() || length < 0.1 {
        return;
    }
    let top = (from + to) * 0.5 + Vec3::Y * (length * 0.5).clamp(0.8, 5.);
    let point = |t: f32| {
        let u = 1. - t;
        from * (u * u) + top * (2. * u * t) + to * (t * t)
    };
    let edge = |t: f32| {
        let p = point(t);
        let ahead = point((t + 0.02).min(1.)) - point((t - 0.02).max(0.));
        let across = ahead.cross(eye - p).normalize_or_zero();
        // About two pixels wide however far it is.
        let half = (eye.distance(p) * 0.0022).clamp(0.012, 0.12);
        let near = (1. - ((t - flow).abs() * 5.)).max(0.);
        // It fades in at the monster, so its body stays free.
        let alpha = (t * 6.).min(1.) * (0.55 + 0.45 * near);
        (p - across * half, p + across * half, alpha)
    };
    let mut last = edge(0.);
    for i in 1..=PIECES {
        let next = edge(i as f32 / PIECES as f32);
        out.push([
            (last.0, colour, last.2, [0.5, 0.]),
            (last.1, colour, last.2, [0.5, 1.]),
            (next.1, colour, next.2, [0.5, 1.]),
            (next.0, colour, next.2, [0.5, 0.]),
        ]);
        last = next;
    }
}

/// A soft dot facing `eye`.
fn dot(at: Vec3, eye: Vec3, size: f32, alpha: f32) -> [Corner; 4] {
    let to = (eye - at).normalize_or(Vec3::Z);
    let right = Vec3::Y.cross(to).normalize_or(Vec3::X) * size;
    let up = to.cross(right.normalize_or(Vec3::X)) * size;
    [
        (at - right - up, EXIT, alpha, [0., 0.]),
        (at + right - up, EXIT, alpha, [1., 0.]),
        (at + right + up, EXIT, alpha, [1., 1.]),
        (at - right + up, EXIT, alpha, [0., 1.]),
    ]
}

/// The arcs to draw: from, to, colour.
fn arcs(
    state: &PlayState,
    lines: TargetLines,
    body: &dyn Fn(u32) -> f32,
) -> Vec<(Vec3, Vec3, [f32; 3])> {
    let mut out = Vec::new();
    if lines == TargetLines::Off {
        return out;
    }
    let me = state.drawn_position();
    let chest = Vec3::Y * state.model_height() * 0.65;
    for npc in &state.npcs {
        let Some(recipient) = state.monster_target(npc.id) else {
            continue;
        };
        let from = state.npc_drawn_position(npc);
        if !state.npc_visible(npc.id) || from.distance(me) > ARC_RANGE {
            continue;
        }
        let to = match recipient {
            Recipient::Player => me + chest,
            Recipient::Companion(m) => state.companion_drawn_position(m) + Vec3::Y * 1.1,
            Recipient::PlayerPet { .. } => {
                state.pet_drawn_position(0, state.pets.player().position()) + Vec3::Y * 0.7
            }
            Recipient::HostilePet { .. } => continue,
        };
        out.push((from + Vec3::Y * body(npc.id) * 0.75, to, RED));
    }
    // The nearest first, where there are more than are drawn.
    out.sort_by(|a, b| a.0.distance(me).total_cmp(&b.0.distance(me)));
    if lines == TargetLines::Both {
        let target = state
            .selected_target
            .and_then(|id| state.npcs.iter().find(|n| n.id == id))
            .filter(|n| state.npc_visible(n.id));
        if let Some(npc) = target {
            out.truncate(ARCS - 1);
            let to = state.npc_drawn_position(npc) + Vec3::Y * body(npc.id) * 0.6;
            out.push((me + chest, to, BLUE));
        }
    }
    out.truncate(ARCS);
    out
}

/// What is shown this frame.
pub struct View<'a> {
    pub eye: Vec3,
    pub lines: TargetLines,
    /// The area's exits, when they are shown.
    pub exits: Option<&'a [Exit]>,
    pub zone: u64,
    pub body: &'a dyn Fn(u32) -> f32,
}

/// The dots of an exit already placed: the area, the exit and the side.
type Placed = ((u64, usize, bool), Vec<Vec3>);

#[derive(Default)]
pub struct WorldLines {
    renderer: Option<MeshRenderer>,
    placed: Vec<Placed>,
    labels: Vec<(Vec3, String)>,
    quads: Vec<[Corner; 4]>,
}
impl WorldLines {
    /// The places beyond the exits near the player, by where they are named.
    pub fn labels(&self) -> &[(Vec3, String)] {
        &self.labels
    }
    /// Work out this frame's lines and labels.
    pub fn prepare(&mut self, state: &PlayState, view: &View) {
        self.labels.clear();
        let clock = state.view_clock();
        let mut out = std::mem::take(&mut self.quads);
        out.clear();
        for (from, to, colour) in arcs(state, view.lines, view.body) {
            let flow = ((clock * 0.8).fract() * 1.4 - 0.2) as f32;
            arc(from, to, view.eye, colour, flow, &mut out);
        }
        let full = out.len() + DOTS;
        let me = state.drawn_position();
        self.placed.retain(|(key, _)| key.0 == view.zone);
        for (i, exit) in view.exits.unwrap_or_default().iter().enumerate() {
            if exit.distance(me) > DOT_FADE[1] {
                continue;
            }
            let side = exit.side(me);
            let key = (view.zone, i, side > 0.);
            let at = self.placed.iter().position(|p| p.0 == key);
            let at = at.unwrap_or_else(|| {
                self.placed.push((key, exit.dots(&state.collision, side)));
                self.placed.len() - 1
            });
            let dots = &self.placed[at].1;
            for (n, p) in dots.iter().enumerate() {
                let far = p.distance(me);
                if far > DOT_FADE[1] || out.len() >= full {
                    continue;
                }
                let fade = 1. - (far - DOT_FADE[0]).max(0.) / (DOT_FADE[1] - DOT_FADE[0]);
                let wave = (clock * 1.8 + n as f64 * 0.45).sin() as f32;
                let at = *p + Vec3::Y * (0.4 + 0.06 * wave);
                out.push(dot(at, view.eye, 0.15, fade * (0.7 + 0.2 * wave)));
            }
            let near = dots
                .iter()
                .min_by(|a, b| a.distance(me).total_cmp(&b.distance(me)))
                .filter(|p| p.distance(me) <= NAMED);
            if let Some(p) = near {
                self.labels.push((*p, exit.destination.clone()));
            }
        }
        self.quads = out;
    }
    /// The prepared lines' renderer, or `None` when there are none.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Result<Option<&mut MeshRenderer>, String> {
        let Some(last) = self.quads.last().map(|q| q[3].0) else {
            return Ok(None);
        };
        let (mesh, attributes, opacity) = buffers(&self.quads, last);
        if let Some(renderer) = &mut self.renderer {
            renderer.update_dynamic(queue, &mesh)?;
            renderer.update_surface_attributes(queue, &attributes, &opacity)?;
        } else {
            let mut renderer = MeshRenderer::new_with_cull(device, format, None);
            renderer.upload_dynamic(device, queue, &mesh);
            let surface = MeshSurface {
                repeat: false,
                vertices: attributes,
                images: vec![spot()],
            };
            renderer.attach_particle_surface(device, queue, &mesh, &surface, &opacity, false)?;
            renderer.set_surface_blend(SurfaceBlend::Alpha);
            renderer.set_unlit(true);
            renderer.set_fog_enabled(false);
            self.renderer = Some(renderer);
        }
        Ok(self.renderer.as_mut())
    }
    /// Nothing is shown.
    pub fn hide(&mut self) {
        self.labels.clear();
        self.quads.clear();
    }
}

/// The fixed buffers: the unused quads close on `last`, so nothing of them
/// shows and the drawn bounds stay.
fn buffers(quads: &[[Corner; 4]], last: Vec3) -> (MeshData, Vec<SurfaceVertex>, Vec<f32>) {
    let mut vertices = Vec::with_capacity(QUADS * 4);
    let mut attributes = Vec::with_capacity(QUADS * 4);
    let mut opacity = Vec::with_capacity(QUADS * 4);
    let mut indices = Vec::with_capacity(QUADS * 6);
    let none = [(last, [0.; 3], 0., [0.; 2]); 4];
    for n in 0..QUADS {
        let first = n as u32 * 4;
        indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
        for (point, colour, alpha, uv) in quads.get(n).copied().unwrap_or(none) {
            vertices.push(MeshVertex::new(
                point.to_array(),
                Vec3::Y.to_array(),
                colour,
            ));
            attributes.push(SurfaceVertex {
                uv,
                layer: 0,
                alpha_cutoff: 0.,
                alpha_mode: AlphaMode::BLEND,
                opacity: 1.,
            });
            opacity.push(alpha.clamp(0., 1.));
        }
    }
    (MeshData { vertices, indices }, attributes, opacity)
}

/// A white spot, solid in its middle and soft at its rim.
fn spot() -> RgbaImage {
    let mut pixels = Vec::with_capacity((SPOT * SPOT * 4) as usize);
    let middle = SPOT as f32 * 0.5;
    for y in 0..SPOT {
        for x in 0..SPOT {
            let d = Vec2::new(x as f32 + 0.5 - middle, y as f32 + 0.5 - middle).length() / middle;
            let a = (1.15 - d).clamp(0., 1.).powf(1.5).min(1.);
            let rim = d >= 1.;
            pixels.extend([255, 255, 255, if rim { 0 } else { (a * 255.) as u8 }]);
        }
    }
    RgbaImage {
        width: SPOT,
        height: SPOT,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floor() -> CollisionWorld {
        CollisionWorld::new([
            [[-30., 2., -30.], [30., 2., 30.], [30., 2., -30.]],
            [[-30., 2., -30.], [-30., 2., 30.], [30., 2., 30.]],
        ])
    }

    #[test]
    fn dots_lie_on_the_ground_along_the_near_edge_of_an_exit() {
        // Ten metres wide along z, four deep along x.
        let exit = Exit::of_box(
            Vec3::new(5., 3., 0.),
            0.,
            Vec3::new(4., 6., 10.),
            "Beyond".into(),
        );
        assert_eq!(
            exit.side(Vec3::new(-20., 2., 0.)),
            -exit.side(Vec3::X * 20.)
        );
        let side = exit.side(Vec3::new(-20., 2., 0.));
        let dots = exit.dots(&floor(), side);
        assert!(dots.len() >= 11, "{}", dots.len());
        assert!(dots
            .iter()
            .all(|p| (p.x - 3.).abs() < 1e-3 && (p.y - 2.).abs() < 1e-3 && p.z.abs() <= 5.));
        assert!((exit.distance(Vec3::new(0., 2., 0.)) - 3.).abs() < 1e-3);
        // Off the floor there is nothing to draw.
        let away = Exit::of_box(Vec3::X * 90., 0.3, Vec3::splat(4.), "Beyond".into());
        assert!(away.dots(&floor(), 1.).is_empty());
        // An authored plane has no depth.
        let plane = Exit::of_plane(
            [Vec3::new(-4., 2., 9.), Vec3::new(4., 2., 9.)],
            [0., 5.],
            "Beyond".into(),
        );
        let dots = plane.dots(&floor(), 1.);
        assert!(dots.len() == 11 && dots.iter().all(|p| (p.z - 9.).abs() < 1e-3));
    }

    #[test]
    fn an_arc_joins_both_ends_and_fills_fixed_buffers() {
        let (from, to) = (Vec3::new(0., 1., 0.), Vec3::new(10., 1., 0.));
        let mut quads = Vec::new();
        arc(from, to, Vec3::new(5., 3., 20.), RED, 0.5, &mut quads);
        assert_eq!(quads.len(), PIECES);
        assert!(quads[0][0].0.distance(from) < 0.2);
        assert!(quads[PIECES - 1][2].0.distance(to) < 0.2);
        let top = quads.iter().map(|q| q[0].0.y).fold(0., f32::max);
        assert!(top > 2. && top < 7., "{top}");
        let (mesh, attributes, opacity) = buffers(&quads, to);
        assert_eq!(mesh.vertices.len(), QUADS * 4);
        assert_eq!((attributes.len(), opacity.len()), (QUADS * 4, QUADS * 4));
        assert!(opacity[PIECES * 4..].iter().all(|a| *a == 0.));
        let spot = spot();
        assert_eq!(spot.pixels[3], 0);
        let middle = ((SPOT / 2 * SPOT + SPOT / 2) * 4 + 3) as usize;
        assert_eq!(spot.pixels[middle], 255);
    }
}
