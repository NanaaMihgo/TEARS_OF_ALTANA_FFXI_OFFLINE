//! The large map: a square window with the whole area's walkable ground,
//! north up, under a lettered and numbered grid. Opened and closed with
//! `/map`, Shift+F2, a click on the round map or Modern's Map button; Esc or
//! its cross closes it. Both interface styles have it, each in its own
//! colours, and the player can keep walking while it is open.
//!
//! ENGINE-AUTHORED: it is drawn from the area's own walkable ground, like
//! the round map ([`crate::modern_hud::MinimapCache`]), not from the
//! original's map pictures. Its squares (A-P across, 1-16 down) divide the
//! ground shown here, so they are not the original map's squares.
use crate::local_map::Exit;
use crate::modern_hud::View as MapView;
use crate::play::PlayState;
use glam::{Vec2, Vec3};
use renderer::overlay::OverlayRenderer;
use ui::font::Face;
use ui::hud::Canvas;
use ui::modern::draw::{
    self, disc, fill_round, mix, panel, put, ring, stroke_round, triangle, with_alpha, Rgba, R,
};

/// Ground samples across the area.
const CELLS: usize = 256;
/// Rows of ground sampled each frame: the map fills in over eight frames,
/// so opening it does not hold up the game.
const ROWS_PER_FRAME: usize = 32;
/// Grid squares across and down.
pub(crate) const SQUARES: usize = 16;

/// The grid square of a map point (-1..1 from the centre, south down).
pub(crate) fn square((x, y): (f32, f32)) -> Option<String> {
    let index = |v: f32| {
        (v.is_finite() && (-1. ..=1.).contains(&v))
            .then(|| (((v + 1.) / 2. * SQUARES as f32) as usize).min(SQUARES - 1))
    };
    Some(format!(
        "{}-{}",
        char::from(b'A' + index(x)? as u8),
        index(y)? + 1
    ))
}

/// The ground's colour at a sample: lighter where higher, `None` off the
/// walkable ground; an edge or a step too tall to walk is a line.
fn ink(heights: &[Option<f32>], col: usize, row: usize, floor: f32, step: f32) -> Option<f32> {
    let at = |c: i32, r: i32| -> Option<f32> {
        let n = CELLS as i32;
        ((0..n).contains(&c) && (0..n).contains(&r))
            .then(|| heights.get((r * n + c) as usize).copied().flatten())
            .flatten()
    };
    let (c, r) = (col as i32, row as i32);
    let h = at(c, r)?;
    let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .any(|(dc, dr)| at(c + dc, r + dr).is_none_or(|n| (n - h).abs() > step));
    Some(if edge {
        0.
    } else {
        0.5 + ((h - floor) / 24.).clamp(-1., 1.) * 0.4
    })
}

/// A mark: where it stands (-1..1), its colour and what it is.
#[derive(Clone, Debug, PartialEq)]
struct Mark {
    at: (f32, f32),
    colour: [u8; 3],
    kind: MarkKind,
}
#[derive(Clone, Debug, PartialEq)]
enum MarkKind {
    /// Residents, foes and the party.
    Dot,
    /// The quest tracker's or the story's gold mark.
    Goal,
    /// A way out, with where it leads.
    Exit(String),
}

/// What one drawn picture shows; it is drawn again only when this changes.
#[derive(Clone, PartialEq)]
struct Shown {
    modern: bool,
    edge: u32,
    rows: usize,
    band: i32,
    title: String,
    marks: Vec<Mark>,
    player: (f32, f32),
    heading: f32,
}

pub struct Inputs<'a> {
    pub screen: (u32, u32),
    pub dpi: f32,
    pub show: bool,
    pub modern: bool,
    pub zone: u16,
    pub name: &'a str,
    pub exits: &'a [Exit],
}

/// The ground's centre and side.
type Ground = (Vec2, f32);

pub struct AreaMap {
    overlay: OverlayRenderer,
    face: Face,
    /// The world sampled: its zone and triangle count, and its ground.
    world: Option<((u16, usize), Option<Ground>)>,
    heights: Vec<Option<f32>>,
    shown: Option<Shown>,
    bounds: Option<(f32, f32, f32, f32)>,
    close: Option<(f32, f32, f32, f32)>,
}

impl AreaMap {
    pub fn new(
        font: Vec<u8>,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> Result<Self, String> {
        Ok(Self {
            overlay: OverlayRenderer::new(device, format),
            face: Face::from_bytes(font)?,
            world: None,
            heights: Vec::new(),
            shown: None,
            bounds: None,
            close: None,
        })
    }

    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        state: &PlayState,
        view: Inputs<'_>,
    ) -> Result<(), String> {
        self.bounds = None;
        self.close = None;
        if !view.show || view.screen.0 < 200 || view.screen.1 < 200 {
            return Ok(());
        }
        let world = (view.zone, state.collision.triangle_count());
        if self.world.map(|w| w.0) != Some(world) {
            let square = state
                .collision
                .walkable_bounds()
                .map(|(lo, hi)| crate::local_map::area_square(lo, hi));
            self.world = Some((world, square));
            self.heights.clear();
            self.shown = None;
        }
        let Some((_, Some((centre, span)))) = self.world else {
            return Ok(());
        };
        self.sample(&state.collision, centre, span);
        let shown = self.describe(state, &view, centre, span);
        let (w, h) = window(shown.edge);
        let origin = (
            ((view.screen.0 as f32 - w as f32) / 2.).floor().max(0.),
            ((view.screen.1 as f32 - h as f32) / 2.).floor().max(0.),
        );
        if self.shown.as_ref() != Some(&shown) {
            let canvas = draw(&self.face, &self.heights, &shown, span);
            self.overlay
                .upload(device, queue, (canvas.width, canvas.height), &canvas.pixels)?;
            self.shown = Some(shown);
        }
        self.overlay.set_origin(origin)?;
        self.bounds = Some((origin.0, origin.1, w as f32, h as f32));
        let c = close_box(w);
        self.close = Some((origin.0 + c.x, origin.1 + c.y, c.w, c.h));
        Ok(())
    }

    /// The next rows of ground.
    fn sample(&mut self, world: &world_core::collision::CollisionWorld, centre: Vec2, span: f32) {
        let done = self.heights.len() / CELLS;
        for row in done..(done + ROWS_PER_FRAME).min(CELLS) {
            for col in 0..CELLS {
                let (x, y) = (cell_centre(col), cell_centre(row));
                // East is right and north up, as `geography::map_offset`.
                let p = centre + Vec2::new(x, -y) * span / 2.;
                self.heights
                    .push(world.ground(p, f32::INFINITY).map(|hit| hit.height));
            }
        }
    }

    fn describe(&self, state: &PlayState, view: &Inputs<'_>, centre: Vec2, span: f32) -> Shown {
        let p = state.player.position;
        let map = MapView::Area(centre, span);
        // Tenths of a pixel do not redraw it: whole thousandths of the map.
        let place = |at: Vec3| {
            let (x, y) = map.project(p, at);
            let snap = |v: f32| (v * 1000.).round() / 1000.;
            (at.is_finite() && x.abs() <= 1. && y.abs() <= 1.).then(|| (snap(x), snap(y)))
        };
        let mut marks = Vec::new();
        for exit in view.exits {
            if let Some(at) = place(exit.position) {
                marks.push(Mark {
                    at,
                    colour: [204, 145, 255],
                    kind: MarkKind::Exit(exit.destination.clone()),
                });
                if state.guide_exit(exit.position) {
                    marks.push(Mark {
                        at,
                        colour: GOAL,
                        kind: MarkKind::Goal,
                    });
                }
            }
        }
        for npc in &state.npcs {
            if !state.npc_visible(npc.id) {
                continue;
            }
            let Some(at) = place(npc.position) else {
                continue;
            };
            let (colour, target) = crate::local_map::npc_marker(state, npc.id);
            let goal = target || state.guide_marks(npc.id);
            marks.push(Mark {
                at,
                colour: if goal {
                    GOAL
                } else {
                    [colour[0], colour[1], colour[2]]
                },
                kind: if goal { MarkKind::Goal } else { MarkKind::Dot },
            });
        }
        if state.party_battle.used() {
            let party = state.career.party();
            for member in world_core::party::Member::ALL {
                let actor = state.party_battle.actor(member);
                if !party.is_active(member) || !actor.placed {
                    continue;
                }
                if let Some(at) = place(actor.position) {
                    marks.push(Mark {
                        at,
                        colour: crate::modern_hud::PARTY_MARK,
                        kind: MarkKind::Dot,
                    });
                }
            }
        }
        // Goals last, over the others.
        marks.sort_by_key(|m| m.kind == MarkKind::Goal);
        let player = map.project(p, p);
        let player = (player.0.clamp(-1., 1.), player.1.clamp(-1., 1.));
        let snap = |v: f32| (v * 1000.).round() / 1000.;
        Shown {
            modern: view.modern,
            edge: edge(view.screen, view.dpi),
            rows: self.heights.len() / CELLS,
            band: (p.y / 4.).floor() as i32,
            title: match square(player) {
                Some(at) => format!("{} ({at})", view.name),
                None => view.name.to_owned(),
            },
            marks,
            player: (snap(player.0), snap(player.1)),
            heading: (state.player.heading * 30.).round() / 30.,
        }
    }

    pub fn covers(&self, point: (f32, f32)) -> bool {
        inside(self.bounds, point)
    }
    pub fn on_close(&self, point: (f32, f32)) -> bool {
        inside(self.close, point)
    }
    pub fn overlay(&self) -> Option<&OverlayRenderer> {
        self.bounds.map(|_| &self.overlay)
    }
}

fn inside(rect: Option<(f32, f32, f32, f32)>, point: (f32, f32)) -> bool {
    rect.is_some_and(|(x, y, w, h)| {
        point.0 >= x && point.1 >= y && point.0 < x + w && point.1 < y + h
    })
}

const GOAL: [u8; 3] = [255, 211, 65];

/// A sample's centre, -1..1 across the map.
fn cell_centre(i: usize) -> f32 {
    (i as f32 + 0.5) / CELLS as f32 * 2. - 1.
}
/// The map square's side in pixels: most of the screen's height.
fn edge(screen: (u32, u32), dpi: f32) -> u32 {
    let room = (screen.1 as f32 * 0.82).min(screen.0 as f32 * 0.9);
    let most = 900. * dpi.clamp(0.5, 4.);
    (room.min(most) * 0.92).max(150.) as u32
}
/// The scale of the window's trimmings, from the map's side.
fn trim(edge: u32) -> f32 {
    (edge as f32 / 560.).clamp(0.5, 3.)
}
/// The window's size: the map, the letters above and numbers beside it,
/// the title over it and the key under it.
fn window(edge: u32) -> (u32, u32) {
    let s = trim(edge);
    (
        edge + (34. * s).ceil() as u32,
        edge + (66. * s).ceil() as u32,
    )
}
fn map_origin(edge: u32) -> (f32, f32) {
    let s = trim(edge);
    ((22. * s).round(), (42. * s).round())
}
fn close_box(width: u32) -> R {
    let s = (width as f32 / 594.).clamp(0.5, 3.);
    R::new(width as f32 - 26. * s, 6. * s, 18. * s, 18. * s)
}

fn text(c: &mut Canvas, face: &Face, line: &str, (x, y): (f32, f32), size: f32, colour: [u8; 3]) {
    let scaled = face.scaled(size);
    for (shift, tint) in [(1., [10, 8, 6]), (0., colour)] {
        let mut pen = x + shift;
        let mut prev = None;
        for ch in line.chars() {
            pen += scaled.kern(prev, ch);
            scaled.draw(ch, pen, y + shift, |px, py, cover, ink| {
                put(c, px, py, with_alpha(ink.on(tint), 255), cover);
            });
            pen += scaled.advance(ch);
            prev = Some(ch);
        }
    }
}

fn draw(face: &Face, heights: &[Option<f32>], shown: &Shown, span: f32) -> Canvas {
    let edge = shown.edge as f32;
    let s = trim(shown.edge);
    let (width, height) = window(shown.edge);
    let mut canvas = Canvas {
        width,
        height,
        pixels: vec![0; width as usize * height as usize * 4],
    };
    let c = &mut canvas;
    let whole = R::new(0., 0., width as f32, height as f32);
    let (low, high, line, label): (Rgba, Rgba, Rgba, [u8; 3]) = if shown.modern {
        panel(c, whole, s);
        (
            [120, 92, 54, 255],
            [240, 222, 176, 255],
            [58, 38, 18, 255],
            [236, 214, 160],
        )
    } else {
        fill_round(c, whole, 4. * s, [30, 40, 84, 244], [10, 14, 40, 244]);
        stroke_round(c, whole, 4. * s, 1.6 * s, [214, 224, 244, 255]);
        (
            [34, 52, 98, 255],
            [146, 176, 224, 255],
            [222, 232, 248, 255],
            [226, 234, 250],
        )
    };
    let (x0, y0) = map_origin(shown.edge);
    let field = R::new(x0, y0, edge, edge);
    let back = if shown.modern {
        [70, 54, 34, 255]
    } else {
        [12, 18, 42, 255]
    };
    fill_round(c, field, 0., back, back);
    let floor = shown.band as f32 * 4. + 2.;
    let step = 1.6 * (span / CELLS as f32).max(1.);
    for y in 0..shown.edge {
        for x in 0..shown.edge {
            let cell = |v: u32| ((v as f32 + 0.5) / edge * CELLS as f32) as usize;
            if let Some(level) = ink(heights, cell(x), cell(y), floor, step) {
                let colour = if level <= 0. {
                    line
                } else {
                    mix(low, high, level)
                };
                put(
                    c,
                    (x0 as u32 + x) as i32,
                    (y0 as u32 + y) as i32,
                    colour,
                    0.94,
                );
            }
        }
    }
    // The grid, its letters and numbers.
    let side = edge / SQUARES as f32;
    let size = 11. * s;
    for i in 0..=SQUARES {
        let d = i as f32 * side;
        let rule = with_alpha(label, 70);
        let thick = (0.8 * s).max(1.);
        fill_round(c, R::new(x0 + d, y0, thick, edge), 0., rule, rule);
        fill_round(c, R::new(x0, y0 + d, edge, thick), 0., rule, rule);
        if i < SQUARES {
            let letter = char::from(b'A' + i as u8).to_string();
            let w = face.scaled(size).width(&letter);
            let at = (x0 + d + (side - w) / 2., y0 - 4. * s);
            text(c, face, &letter, at, size, label);
            let number = (i + 1).to_string();
            let w = face.scaled(size).width(&number);
            let at = (x0 - w - 4. * s, y0 + d + side / 2. + 4. * s);
            text(c, face, &number, at, size, label);
        }
    }
    let at = |(x, y): (f32, f32)| (x0 + (x + 1.) / 2. * edge, y0 + (y + 1.) / 2. * edge);
    let dark = [12, 10, 16, 235];
    for mark in &shown.marks {
        let (x, y) = at(mark.at);
        let colour = with_alpha(mark.colour, 255);
        match &mark.kind {
            MarkKind::Dot => {
                disc(c, x, y, 2.8 * s, colour, colour);
                ring(c, x, y, 2.8 * s, 0.8 * s, dark);
            }
            MarkKind::Goal => {
                let d = 6. * s;
                triangle(c, [(x - d, y), (x, y - d), (x + d, y)], colour, 1.);
                triangle(c, [(x - d, y), (x + d, y), (x, y + d)], colour, 1.);
                fill_round(
                    c,
                    R::new(x - 0.8 * d, y - 0.75, 1.6 * d, 1.5),
                    0.,
                    colour,
                    colour,
                );
            }
            MarkKind::Exit(to) => {
                let d = 4. * s;
                let b = R::new(x - d, y - d, 2. * d, 2. * d);
                fill_round(c, b, s, colour, colour);
                stroke_round(c, b, s, 0.9 * s, dark);
                // Where it leads, kept inside the map.
                let w = face.scaled(size).width(to);
                let tx = (x - w / 2.).clamp(x0 + 3. * s, (x0 + edge - w - 3. * s).max(x0));
                let ty = if y + 18. * s < y0 + edge {
                    y + 15. * s
                } else {
                    y - 8. * s
                };
                text(c, face, to, (tx, ty), size, [244, 230, 255]);
            }
        }
    }
    // The player's arrow.
    let (px, py) = at(shown.player);
    let (sin, cos) = shown.heading.sin_cos();
    let turn = |(x, y): (f32, f32)| (px + (x * cos - y * sin) * s, py + (x * sin + y * cos) * s);
    triangle(c, [(0., -13.), (9., 9.), (-9., 9.)].map(turn), dark, 1.);
    triangle(
        c,
        [(0., -10.), (6.5, 6.5), (0., 3.)].map(turn),
        [214, 244, 255, 255],
        1.,
    );
    triangle(
        c,
        [(0., -10.), (0., 3.), (-6.5, 6.5)].map(turn),
        [55, 205, 255, 255],
        1.,
    );
    // Title, close cross and key.
    text(c, face, &shown.title, (12. * s, 20. * s), 16. * s, label);
    let b = close_box(width);
    stroke_round(c, b, 2. * s, s.max(1.), with_alpha(label, 220));
    let cross = 13. * s;
    let w = face.scaled(cross).width("X");
    text(
        c,
        face,
        "X",
        (b.x + (b.w - w) / 2., b.y + b.h / 2. + cross * 0.36),
        cross,
        label,
    );
    let mut x = x0;
    let y = y0 + edge + 16. * s;
    for (colour, name) in [
        ([55, 205, 255], "You"),
        (crate::modern_hud::PARTY_MARK, "Party"),
        ([96, 236, 131], "People"),
        ([238, 77, 67], "Enemies"),
        ([204, 145, 255], "Exits"),
        (GOAL, "Goal"),
    ] {
        let dot = with_alpha(colour, 255);
        disc(c, x + 4. * s, y - 4. * s, 3.4 * s, dot, dot);
        text(c, face, name, (x + 11. * s, y), size, label);
        x += 24. * s + face.scaled(size).width(name);
    }
    let scale = format!("{} m", span as u32);
    let w = face.scaled(size).width(&scale);
    if x + w < x0 + edge {
        text(c, face, &scale, (x0 + edge - w, y), size, label);
    }
    draw::rule(c, 8. * s, 27. * s, width as f32 - 16. * s, s);
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squares_run_a_to_p_across_and_1_to_16_down() {
        assert_eq!(square((-1., -1.)).as_deref(), Some("A-1"));
        assert_eq!(square((1., 1.)).as_deref(), Some("P-16"));
        assert_eq!(square((0.01, -0.01)).as_deref(), Some("I-8"));
        assert_eq!(square((1.2, 0.)), None);
        assert_eq!(square((f32::NAN, 0.)), None);
    }

    #[test]
    fn ground_is_shaded_by_height_with_edges_as_lines() {
        let mut heights = vec![Some(0.); CELLS * CELLS];
        assert_eq!(ink(&heights, 0, 0, 0., 1.), Some(0.), "the map's edge");
        assert_eq!(ink(&heights, 50, 50, 0., 1.), Some(0.5));
        assert!(
            ink(&heights, 50, 50, -12., 1.) > Some(0.5),
            "higher is lighter"
        );
        heights[50 * CELLS + 51] = Some(9.);
        assert_eq!(ink(&heights, 50, 50, 0., 1.), Some(0.), "a ledge");
        heights[50 * CELLS + 50] = None;
        assert_eq!(ink(&heights, 50, 50, 0., 1.), None);
        assert_eq!(
            ink(&heights[..CELLS], 5, 9, 0., 1.),
            None,
            "not sampled yet"
        );
    }

    #[test]
    fn north_east_ground_lies_up_and_right_as_the_marks_do() {
        // One floor in the north-east quarter; the mark of a person there
        // must stand on the ground drawn.
        let world = world_core::collision::CollisionWorld::new([
            [[0., 0., 0.], [0., 0., 50.], [50., 0., 0.]],
            [[50., 0., 0.], [0., 0., 50.], [50., 0., 50.]],
        ]);
        let mut heights = Vec::new();
        for row in 0..CELLS {
            for col in 0..CELLS {
                let p = Vec2::new(cell_centre(col), -cell_centre(row)) * 50.;
                heights.push(world.ground(p, f32::INFINITY).map(|h| h.height));
            }
        }
        let (x, y) = MapView::Area(Vec2::ZERO, 100.).project(Vec3::ZERO, Vec3::new(25., 0., 25.));
        let cell = |v: f32| ((v + 1.) / 2. * CELLS as f32) as usize;
        assert!(heights[cell(y) * CELLS + cell(x)].is_some());
        assert!(x > 0. && y < 0.);
    }

    #[test]
    fn both_styles_draw_the_window_at_every_size() {
        let face = Face::from_bytes(crate::load_font().unwrap()).unwrap();
        let heights = vec![Some(0.); CELLS * CELLS];
        for (screen, dpi) in [((800, 600), 1.), ((1920, 1080), 1.), ((3840, 2160), 2.)] {
            for modern in [true, false] {
                let shown = Shown {
                    modern,
                    edge: edge(screen, dpi),
                    rows: CELLS,
                    band: 0,
                    title: "Fixture (H-8)".into(),
                    marks: vec![
                        Mark {
                            at: (0.98, 0.98),
                            colour: [204, 145, 255],
                            kind: MarkKind::Exit("A Very Long Neighbouring Area".into()),
                        },
                        Mark {
                            at: (0., 0.),
                            colour: GOAL,
                            kind: MarkKind::Goal,
                        },
                    ],
                    player: (0.2, 0.2),
                    heading: 1.,
                };
                let (w, h) = window(shown.edge);
                assert!(w <= screen.0 && h <= screen.1, "{screen:?}");
                let canvas = draw(&face, &heights, &shown, 400.);
                let centre = (h / 2 * w + w / 2) as usize * 4;
                assert_eq!(canvas.pixels[centre + 3], 255);
                assert!(close_box(w).x + close_box(w).w <= w as f32);
            }
        }
    }
}
