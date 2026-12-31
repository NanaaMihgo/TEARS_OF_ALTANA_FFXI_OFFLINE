//! The large map: a square window with the whole area's walkable ground,
//! north up, under a lettered and numbered grid. Opened and closed with
//! `/map`, Shift+F2, a click on the round map or Modern's Map button; Esc or
//! its cross closes it. Both interface styles have it, each in its own
//! colours, and the player can keep walking while it is open.
//!
//! Its Wide Scan button (or `/widescan`) lists who is around beside it
//! (`world_core::wide_scan`): a click on a name marks them in gold on the
//! maps, and the same again stops it.
//!
//! ENGINE-AUTHORED: it is drawn from the area's own walkable ground, like
//! the round map ([`crate::modern_hud::MinimapCache`]), not from the
//! original's map pictures. Its frame and squares (A-P across, 1-16 down) are
//! the original map's (`world_core::map_grid`). A zone of several maps shows
//! one at a time, the player's own first; the arrows at its top turn to the
//! others. On none of the zone's maps it shows the walkable ground without
//! squares.
use crate::local_map::Exit;
use crate::modern_hud::{Section, View as MapView};
use crate::play::PlayState;
use glam::{Vec2, Vec3};
use renderer::overlay::OverlayRenderer;
use ui::font::Face;
use ui::hud::Canvas;
use ui::modern::draw::{
    self, disc, fill_round, mix, panel, put, ring, stroke_round, triangle, with_alpha, Rgba, R,
};
use world_core::map_grid::SQUARES;

/// Ground samples across the area.
const CELLS: usize = 256;
/// Rows of ground sampled each frame: the map fills in over eight frames,
/// so opening it does not hold up the game.
const ROWS_PER_FRAME: usize = 32;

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
    /// A marker the player placed, with its note.
    Note(String),
}

/// What one drawn picture shows; it is drawn again only when this changes.
#[derive(Clone, PartialEq)]
struct Shown {
    modern: bool,
    edge: u32,
    rows: usize,
    band: i32,
    /// The squares are the original map's; without them none are drawn.
    lettered: bool,
    title: String,
    /// The map shown of the zone's several: "Map 5 / 5".
    maps: Option<String>,
    marks: Vec<Mark>,
    /// `None` while another map than the player's is shown.
    player: Option<(f32, f32)>,
    heading: f32,
    scan: Option<Scan>,
}

/// One page of the Wide Scan list.
#[derive(Clone, PartialEq)]
struct Scan {
    range: u16,
    found: usize,
    page: usize,
    pages: usize,
    rows: Vec<ScanRow>,
}
#[derive(Clone, PartialEq)]
struct ScanRow {
    id: u32,
    name: String,
    /// Metres and bearing, such as `42 m NE`.
    way: String,
    /// The notorious monster whose placeholder it is.
    placeholder_of: Option<String>,
    colour: [u8; 3],
    followed: bool,
}

/// What a click on the large map means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    Close,
    /// The Wide Scan button.
    Scan,
    /// A name of the list.
    Follow(u32),
    /// The list's page arrows.
    Page(i32),
    /// The zone's next or last map.
    Map(i32),
}

/// How often the open list looks around again.
const SCAN_AGAIN: std::time::Duration = std::time::Duration::from_secs(2);

pub struct Inputs<'a> {
    pub screen: (u32, u32),
    pub dpi: f32,
    pub show: bool,
    pub modern: bool,
    pub zone: u16,
    pub name: &'a str,
    pub exits: &'a [Exit],
    /// Whether the Wide Scan list names placeholders.
    pub mark_placeholders: bool,
}

/// The ground's centre and side.
type Ground = (Vec2, f32);

pub struct AreaMap {
    overlay: OverlayRenderer,
    face: Face,
    /// The world sampled: its zone and triangle count, and its ground.
    world: Option<((u16, usize), Option<Ground>)>,
    /// The squares' frame, when the ground shown is the original map's.
    grid: Option<world_core::map_grid::Grid>,
    /// The map shown of a zone of several, and the one the player was on
    /// when it was chosen (walking onto another turns to that).
    section: Option<Section>,
    stood: Option<Section>,
    heights: Vec<Option<f32>>,
    shown: Option<Shown>,
    bounds: Option<(f32, f32, f32, f32)>,
    /// The buttons and rows on the screen.
    buttons: Vec<((f32, f32, f32, f32), Click)>,
    /// The people found when the list last looked, and when that was.
    found: Option<(std::time::Instant, Vec<world_core::wide_scan::Found>)>,
    page: usize,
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
            grid: None,
            section: None,
            stood: None,
            heights: Vec::new(),
            shown: None,
            bounds: None,
            buttons: Vec::new(),
            found: None,
            page: 0,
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
        self.buttons.clear();
        if !view.show || view.screen.0 < 200 || view.screen.1 < 200 {
            self.found = None;
            return Ok(());
        }
        let world = (view.zone, state.collision.triangle_count());
        let here = crate::modern_hud::section_here(state);
        let turned = here.is_some() && self.stood != here
            || self.section.is_some_and(|s| s.zone != view.zone);
        let section = if turned || self.section.is_none() {
            self.stood = here;
            here
        } else {
            self.section
        };
        let grid = match section {
            Some(s) => shown_map(s).map(|m| m.grid),
            None => crate::modern_hud::squares_here(state),
        };
        if self.world.map(|w| w.0) != Some(world) || self.grid != grid || self.section != section {
            self.grid = grid;
            self.section = section;
            let square = grid.map(|g| g.frame()).or_else(|| {
                state
                    .collision
                    .walkable_bounds()
                    .map(|(lo, hi)| crate::local_map::area_square(lo, hi))
            });
            self.world = Some((world, square));
            self.heights.clear();
            self.shown = None;
            self.found = None;
        }
        let Some((_, Some((centre, span)))) = self.world else {
            return Ok(());
        };
        self.sample(&state.collision, centre, span);
        let scan = state.wide_scan_open.then(|| self.scan(state, &view));
        let shown = self.describe(state, &view, centre, span, scan);
        let (w, h) = window(shown.edge, shown.scan.is_some());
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
        self.buttons = self
            .shown
            .iter()
            .flat_map(buttons)
            .map(|(b, click)| ((origin.0 + b.x, origin.1 + b.y, b.w, b.h), click))
            .collect();
        Ok(())
    }

    /// The list's page: who was around when it last looked, where they are
    /// now.
    fn scan(&mut self, state: &PlayState, view: &Inputs<'_>) -> Scan {
        let due = self
            .found
            .as_ref()
            .is_none_or(|(at, _)| at.elapsed() >= SCAN_AGAIN);
        if due {
            if self.found.is_none() {
                self.page = 0;
            }
            self.found = Some((std::time::Instant::now(), state.wide_scan()));
        }
        let found = self.found.as_ref().map_or(&[][..], |(_, f)| f);
        let per_page = scan_rows(edge(view.screen, view.dpi, true));
        let pages = found.len().div_ceil(per_page).max(1);
        self.page = self.page.min(pages - 1);
        let rows = found
            .iter()
            .skip(self.page * per_page)
            .take(per_page)
            .filter_map(|f| {
                let npc = state.npcs.iter().find(|n| n.id == f.id)?;
                let (colour, _) = crate::local_map::npc_marker(state, f.id);
                Some(ScanRow {
                    id: f.id,
                    name: npc.name.clone(),
                    way: way(npc.position - state.player.position),
                    placeholder_of: view
                        .mark_placeholders
                        .then(|| state.placeholder_of(f.id))
                        .flatten(),
                    colour: [colour[0], colour[1], colour[2]],
                    followed: state.scanned == Some(f.id),
                })
            })
            .collect();
        Scan {
            range: world_core::wide_scan::range(state.career),
            found: found.len(),
            page: self.page,
            pages,
            rows,
        }
    }

    /// The next rows of ground.
    fn sample(&mut self, world: &world_core::collision::CollisionWorld, centre: Vec2, span: f32) {
        let done = self.heights.len() / CELLS;
        for row in done..(done + ROWS_PER_FRAME).min(CELLS) {
            for col in 0..CELLS {
                let (x, y) = (cell_centre(col), cell_centre(row));
                // East is right and north up, as `geography::map_offset`.
                let p = centre + Vec2::new(x, -y) * span / 2.;
                self.heights.push(crate::modern_hud::drawn_ground(
                    world,
                    self.section,
                    p,
                    f32::INFINITY,
                ));
            }
        }
    }

    fn describe(
        &self,
        state: &PlayState,
        view: &Inputs<'_>,
        centre: Vec2,
        span: f32,
        scan: Option<Scan>,
    ) -> Shown {
        let p = state.player.position;
        let map = MapView::Area(centre, span);
        // Tenths of a pixel do not redraw it: whole thousandths of the map.
        let place = |at: Vec3| {
            let (x, y) = map.project(p, at);
            let snap = |v: f32| (v * 1000.).round() / 1000.;
            (at.is_finite()
                && x.abs() <= 1.
                && y.abs() <= 1.
                && self.section.is_none_or(|s| s.holds(at)))
            .then(|| (snap(x), snap(y)))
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
        for marker in state.markers_here() {
            if let Some(at) = place(marker.at) {
                marks.push(Mark {
                    at,
                    colour: NOTE,
                    kind: MarkKind::Note(marker.note.clone()),
                });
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
        let own = self.section.is_none() || self.section == self.stood;
        let player = own.then(|| {
            let (x, y) = map.project(p, p);
            let snap = |v: f32| (v.clamp(-1., 1.) * 1000.).round() / 1000.;
            (snap(x), snap(y))
        });
        Shown {
            modern: view.modern,
            edge: edge(view.screen, view.dpi, scan.is_some()),
            rows: self.heights.len() / CELLS,
            band: (p.y / 4.).floor() as i32,
            lettered: self.grid.is_some(),
            title: match self.grid.filter(|_| own).and_then(|g| g.square(p)) {
                Some(at) => format!("{} ({at})", view.name),
                None => view.name.to_owned(),
            },
            maps: self.section.and_then(|s| {
                let count = world_core::map_grid::maps(s.zone).len();
                Some(format!("Map {} / {count}", shown_map(s)?.number))
            }),
            marks,
            player,
            heading: (state.player.heading * 30.).round() / 30.,
            scan,
        }
    }

    pub fn covers(&self, point: (f32, f32)) -> bool {
        inside(self.bounds, point)
    }
    pub fn click(&self, point: (f32, f32)) -> Option<Click> {
        self.buttons
            .iter()
            .find(|(b, _)| inside(Some(*b), point))
            .map(|(_, click)| *click)
    }
    /// The list `by` pages on.
    pub fn turn_page(&mut self, by: i32) {
        self.page = self.page.saturating_add_signed(by as isize);
    }
    /// The zone's map `by` on from the one shown, round again at the end.
    pub fn turn_map(&mut self, by: i32) {
        let Some(shown) = self.section else {
            return;
        };
        let mut maps: Vec<_> = world_core::map_grid::maps(shown.zone).iter().collect();
        maps.sort_by_key(|m| m.number);
        let at = maps.iter().position(|m| m.section == shown.map);
        let next = (at.unwrap_or(0) as i32 + by).rem_euclid(maps.len().max(1) as i32);
        if let Some(map) = maps.get(next as usize) {
            self.section = Some(Section {
                map: map.section,
                ..shown
            });
            // Sampled again at the next frame.
            self.world = None;
        }
    }
    /// Whether the Wide Scan list is at `point` (its wheel turns the page).
    pub fn over_scan(&self, point: (f32, f32)) -> bool {
        let list = self.shown.as_ref().filter(|s| s.scan.is_some());
        list.zip(self.bounds).is_some_and(|(s, b)| {
            inside(self.bounds, point) && point.0 >= b.0 + window(s.edge, false).0 as f32
        })
    }
    pub fn overlay(&self) -> Option<&OverlayRenderer> {
        self.bounds.map(|_| &self.overlay)
    }
}

fn shown_map(section: Section) -> Option<&'static world_core::map_grid::Map> {
    world_core::map_grid::maps(section.zone)
        .iter()
        .find(|m| m.section == section.map)
}

fn inside(rect: Option<(f32, f32, f32, f32)>, point: (f32, f32)) -> bool {
    rect.is_some_and(|(x, y, w, h)| {
        point.0 >= x && point.1 >= y && point.0 < x + w && point.1 < y + h
    })
}

const GOAL: [u8; 3] = [255, 211, 65];
/// A marker the player placed.
const NOTE: [u8; 3] = [120, 226, 236];

/// A sample's centre, -1..1 across the map.
fn cell_centre(i: usize) -> f32 {
    (i as f32 + 0.5) / CELLS as f32 * 2. - 1.
}
/// The map square's side in pixels: most of the screen's height, less where
/// the list beside it needs the width.
fn edge(screen: (u32, u32), dpi: f32, scan: bool) -> u32 {
    let across = if scan { 0.9 / 1.42 } else { 0.9 };
    let room = (screen.1 as f32 * 0.82).min(screen.0 as f32 * across);
    let most = 900. * dpi.clamp(0.5, 4.);
    (room.min(most) * 0.92).max(150.) as u32
}
/// The scale of the window's trimmings, from the map's side.
fn trim(edge: u32) -> f32 {
    (edge as f32 / 560.).clamp(0.5, 3.)
}
/// The window's size: the map, the letters above and numbers beside it,
/// the title over it and the key under it, and the Wide Scan list at its
/// right.
fn window(edge: u32, scan: bool) -> (u32, u32) {
    let s = trim(edge);
    let list = if scan { LIST_WIDTH * s } else { 0. };
    (
        edge + (34. * s + list).ceil() as u32,
        edge + (66. * s).ceil() as u32,
    )
}
fn map_origin(edge: u32) -> (f32, f32) {
    let s = trim(edge);
    ((22. * s).round(), (42. * s).round())
}
fn close_box(width: u32, s: f32) -> R {
    R::new(width as f32 - 26. * s, 6. * s, 18. * s, 18. * s)
}
/// The Wide Scan button, left of the cross.
fn scan_box(width: u32, s: f32) -> R {
    let close = close_box(width, s);
    R::new(close.x - 88. * s, close.y, 80. * s, close.h)
}
/// The arrows to the zone's other maps, left of the Wide Scan button with
/// the map's number between them.
fn map_box(width: u32, s: f32, next: bool) -> R {
    let scan = scan_box(width, s);
    let x = scan.x - if next { 24. } else { 116. } * s;
    R::new(x, scan.y, 18. * s, scan.h)
}
/// The list's width, row height and first row, in trimmings.
const LIST_WIDTH: f32 = 226.;
const LIST_ROW: f32 = 16.;
const LIST_TOP: f32 = 62.;
/// The names on a page.
fn scan_rows(edge: u32) -> usize {
    let room = edge as f32 / trim(edge) + 42. - LIST_TOP;
    (room / LIST_ROW).floor().max(1.) as usize
}
/// Where the list's `i`th row lies.
fn row_box(edge: u32, i: usize) -> R {
    let s = trim(edge);
    let x = window(edge, false).0 as f32;
    let y = (LIST_TOP + LIST_ROW * i as f32) * s;
    R::new(x, y, (LIST_WIDTH - 10.) * s, LIST_ROW * s)
}
/// The page arrows, under the list.
fn page_box(edge: u32, next: bool) -> R {
    let s = trim(edge);
    let x = window(edge, false).0 as f32 + if next { 190. } else { 0. } * s;
    R::new(x, edge as f32 + 46. * s, 24. * s, 16. * s)
}
/// What can be clicked, in the window's own pixels.
fn buttons(shown: &Shown) -> Vec<(R, Click)> {
    let s = trim(shown.edge);
    let width = window(shown.edge, shown.scan.is_some()).0;
    let mut out = vec![
        (close_box(width, s), Click::Close),
        (scan_box(width, s), Click::Scan),
    ];
    if shown.maps.is_some() {
        out.push((map_box(width, s, false), Click::Map(-1)));
        out.push((map_box(width, s, true), Click::Map(1)));
    }
    if let Some(scan) = &shown.scan {
        out.extend(
            scan.rows
                .iter()
                .enumerate()
                .map(|(i, row)| (row_box(shown.edge, i), Click::Follow(row.id))),
        );
        if scan.pages > 1 {
            out.push((page_box(shown.edge, false), Click::Page(-1)));
            out.push((page_box(shown.edge, true), Click::Page(1)));
        }
    }
    out
}
/// Metres and bearing of `d` (north is +z, east +x).
fn way(d: Vec3) -> String {
    let metres = d.length().round() as u32;
    if d.x.hypot(d.z) < 1. {
        return format!("{metres} m");
    }
    let eighth = (d.x.atan2(d.z) / std::f32::consts::FRAC_PI_4).round() as i32;
    let names = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    format!("{metres} m {}", names[eighth.rem_euclid(8) as usize])
}
/// `line` cut to `room` pixels.
fn fitted(face: &Face, line: &str, size: f32, room: f32) -> String {
    let scaled = face.scaled(size);
    if scaled.width(line) <= room {
        return line.to_owned();
    }
    let mut cut = line.to_owned();
    while cut.pop().is_some() {
        let shown = format!("{}...", cut.trim_end());
        if scaled.width(&shown) <= room {
            return shown;
        }
    }
    String::new()
}

/// A list line's name, and whose placeholder it is: the notorious monster's
/// name is the one kept whole when both do not fit.
fn scan_name(face: &Face, name: &str, of: Option<&str>, size: f32, room: f32) -> String {
    let Some(of) = of else {
        return fitted(face, name, size, room);
    };
    let tail = format!(" > {of}");
    let left = room - face.scaled(size).width(&tail);
    let head = fitted(face, name, size, left.max(0.));
    fitted(face, &format!("{head}{tail}"), size, room)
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
    let (width, height) = window(shown.edge, shown.scan.is_some());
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
    for i in (0..=SQUARES).filter(|_| shown.lettered) {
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
            MarkKind::Exit(to) | MarkKind::Note(to) => {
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
    if let Some((px, py)) = shown.player.map(at) {
        let (sin, cos) = shown.heading.sin_cos();
        let turn =
            |(x, y): (f32, f32)| (px + (x * cos - y * sin) * s, py + (x * sin + y * cos) * s);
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
    }
    // Title, Wide Scan button, close cross and key.
    let b = scan_box(width, s);
    let room = match &shown.maps {
        Some(maps) => {
            let (back, next) = (map_box(width, s, false), map_box(width, s, true));
            for (b, sign) in [(back, "<"), (next, ">")] {
                stroke_round(c, b, 2. * s, s.max(1.), with_alpha(label, 220));
                let w = face.scaled(size).width(sign);
                let at = (b.x + (b.w - w) / 2., b.y + b.h / 2. + size * 0.36);
                text(c, face, sign, at, size, label);
            }
            let w = face.scaled(size).width(maps);
            let x = (back.x + back.w + next.x - w) / 2.;
            let y = back.y + back.h / 2. + size * 0.36;
            text(c, face, maps, (x, y), size, label);
            back.x
        }
        None => b.x,
    };
    let title = fitted(face, &shown.title, 16. * s, room - 20. * s);
    text(c, face, &title, (12. * s, 20. * s), 16. * s, label);
    if shown.scan.is_some() {
        let lit = with_alpha(label, 70);
        fill_round(c, b, 2. * s, lit, lit);
    }
    stroke_round(c, b, 2. * s, s.max(1.), with_alpha(label, 220));
    let w = face.scaled(size).width("Wide Scan");
    let at = (b.x + (b.w - w) / 2., b.y + b.h / 2. + size * 0.36);
    text(c, face, "Wide Scan", at, size, label);
    let b = close_box(width, s);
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
    if let Some(scan) = &shown.scan {
        draw_scan(c, face, shown.edge, scan, label);
    }
    canvas
}

/// The Wide Scan list at the map's right.
fn draw_scan(c: &mut Canvas, face: &Face, edge: u32, scan: &Scan, label: [u8; 3]) {
    let s = trim(edge);
    let size = 11. * s;
    let head = match scan.found {
        0 => format!("Nobody within {} m", scan.range),
        n => format!("{n} within {} m", scan.range),
    };
    let left = window(edge, false).0 as f32 + 4. * s;
    text(c, face, &head, (left, 50. * s), size, label);
    for (i, row) in scan.rows.iter().enumerate() {
        let b = row_box(edge, i);
        let colour = if row.followed { GOAL } else { row.colour };
        if row.followed {
            let lit = with_alpha(GOAL, 60);
            fill_round(c, b, 2. * s, lit, lit);
        }
        let base = b.y + b.h / 2. + size * 0.36;
        let w = face.scaled(size).width(&row.way);
        text(
            c,
            face,
            &row.way,
            (b.x + b.w - w - 4. * s, base),
            size,
            label,
        );
        let room = b.w - w - 16. * s;
        let name = scan_name(face, &row.name, row.placeholder_of.as_deref(), size, room);
        text(c, face, &name, (b.x + 4. * s, base), size, colour);
    }
    if scan.pages > 1 {
        for (next, sign) in [(false, "<"), (true, ">")] {
            let b = page_box(edge, next);
            stroke_round(c, b, 2. * s, s.max(1.), with_alpha(label, 220));
            let w = face.scaled(size).width(sign);
            let at = (b.x + (b.w - w) / 2., b.y + b.h / 2. + size * 0.36);
            text(c, face, sign, at, size, label);
        }
        let line = format!("{} / {}", scan.page + 1, scan.pages);
        let w = face.scaled(size).width(&line);
        let (a, b) = (page_box(edge, false), page_box(edge, true));
        let x = (a.x + b.x + b.w - w) / 2.;
        text(
            c,
            face,
            &line,
            (x, a.y + a.h / 2. + size * 0.36),
            size,
            label,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ways_name_the_distance_and_the_bearing() {
        assert_eq!(way(Vec3::new(0., 0., 12.)), "12 m N");
        assert_eq!(way(Vec3::new(30., 0., 30.)), "42 m NE");
        assert_eq!(way(Vec3::new(-8., 0., -0.1)), "8 m W");
        assert_eq!(way(Vec3::new(0.1, 6., 0.1)), "6 m");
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
    fn a_placeholder_line_keeps_the_notorious_monsters_name() {
        let face = Face::from_bytes(crate::load_font().unwrap()).unwrap();
        let name = |of, room| scan_name(&face, "Goblin Leecher", of, 11., room);
        assert_eq!(name(None, 400.), "Goblin Leecher");
        assert_eq!(
            name(Some("Bedrock Barry"), 400.),
            "Goblin Leecher > Bedrock Barry"
        );
        let cut = name(Some("Bedrock Barry"), 110.);
        assert!(
            cut.starts_with("Gob") && cut.ends_with("... > Bedrock Barry"),
            "{cut}"
        );
        assert!(face.scaled(11.).width(&cut) <= 110.);
    }

    #[test]
    fn both_styles_draw_the_window_at_every_size() {
        let face = Face::from_bytes(crate::load_font().unwrap()).unwrap();
        let heights = vec![Some(0.); CELLS * CELLS];
        for (screen, dpi) in [((800, 600), 1.), ((1920, 1080), 1.), ((3840, 2160), 2.)] {
            for (modern, scan) in [(true, false), (false, false), (true, true), (false, true)] {
                let edge = edge(screen, dpi, scan);
                let rows = (0..scan_rows(edge) as u32)
                    .map(|id| ScanRow {
                        id,
                        name: "A Monster With Quite A Long Name".into(),
                        way: "150 m NW".into(),
                        placeholder_of: (id % 2 == 1).then(|| "A Notorious Monster".into()),
                        colour: [238, 77, 67],
                        followed: id == 2,
                    })
                    .collect();
                let shown = Shown {
                    scan: scan.then_some(Scan {
                        range: 150,
                        found: 80,
                        page: 0,
                        pages: 3,
                        rows,
                    }),
                    modern,
                    edge,
                    rows: CELLS,
                    band: 0,
                    lettered: true,
                    title: "Fixture (H-8)".into(),
                    maps: modern.then(|| "Map 12 / 18".into()),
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
                    player: scan.then_some((0.2, 0.2)),
                    heading: 1.,
                };
                let (w, h) = window(shown.edge, scan);
                assert!(w <= screen.0 && h <= screen.1, "{screen:?}");
                let all = buttons(&shown);
                for (i, (b, click)) in all.iter().enumerate() {
                    assert!(b.x >= 0. && b.y >= 0., "{click:?}");
                    assert!(b.x + b.w <= w as f32, "{click:?}");
                    assert!(b.y + b.h <= h as f32 + 0.5, "{click:?}");
                    // None hides another.
                    let mid = (b.x + b.w / 2., b.y + b.h / 2.);
                    let hit = all
                        .iter()
                        .position(|(o, _)| inside(Some((o.x, o.y, o.w, o.h)), mid));
                    assert_eq!(hit, Some(i), "{click:?}");
                }
                let canvas = draw(&face, &heights, &shown, 400.);
                let centre = (h / 2 * w + shown.edge / 2) as usize * 4;
                assert_eq!(canvas.pixels[centre + 3], 255);
            }
        }
    }
}
