//! Authored north-up local terrain preview. It does not infer retail map data or routes.
use glam::{Vec2, Vec3};
use renderer::overlay::OverlayRenderer;
use ui::hud::ExplorationHud;
use viewer::settings::MinimapRange;
const GRID: usize = 64;
pub(crate) fn npc_marker(state: &world_core::authority::State, id: u32) -> ([u8; 4], bool) {
    let hostile = state
        .area
        .as_ref()
        .map_or(id == world_core::rival::ID, |area| {
            area.actor(id)
                .is_some_and(|actor| actor.role == world_core::area::Role::Hostile)
        });
    let target = state.area_objective_def.as_ref().map_or_else(
        || state.journey.target() == Some(id),
        |objective| {
            state.area_objective.phase() != world_core::area_objective::Phase::Claimed
                && objective.giver() == id
        },
    );
    (
        if hostile {
            [238, 77, 67, 255]
        } else {
            [96, 236, 131, 255]
        },
        target,
    )
}
/// re896: the wheel's fractional input (touchpads send parts of a notch)
/// until it adds up to whole zoom steps (positive: in).
#[derive(Clone, Copy, Default)]
struct Wheel(f32);
impl Wheel {
    fn feed(&mut self, amount: f32) -> i32 {
        if !amount.is_finite() || amount == 0. {
            return 0;
        }
        self.0 = (self.0 + amount.clamp(-4., 4.)).clamp(-4., 4.);
        let steps = self.0.trunc();
        self.0 -= steps;
        steps as i32
    }
}
/// re896: the whole area as a north-up square: its walkable ground's
/// centre and its larger side (a 5 % margin each side, whole 8 m), so
/// its farthest ground stays inside the map's two-cell rim.
pub(crate) fn area_square(lo: Vec2, hi: Vec2) -> (Vec2, f32) {
    let centre = (lo + hi) / 2.;
    let span = ((hi - lo).max_element() * 11. / 10.).max(32.);
    (centre, (span / 8.).ceil() * 8.)
}
/// What the terrain map shows: a north-up square `span` metres across
/// around `center`, its ground sampled below `ceiling`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tile {
    center: Vec3,
    span: f32,
    ceiling: f32,
}
impl Tile {
    /// A range in metres: the grid square (an eighth of the span) the
    /// player is in, so the terrain is sampled again only on crossing one.
    fn at(p: Vec3, span: f32) -> Self {
        let step = span / 8.;
        let center = Vec3::new(
            (p.x / step).floor() * step + step / 2.,
            (p.y / 4.).floor() * 4. + 2.,
            (p.z / step).floor() * step + step / 2.,
        );
        Self {
            center,
            span,
            ceiling: center.y + 8.,
        }
    }
    /// re896: the whole area (every floor's top surface; heights shaded
    /// against the player's own floor).
    fn area(p: Vec3, bounds: (Vec2, Vec2)) -> Self {
        let (c, span) = area_square(bounds.0, bounds.1);
        Self {
            center: Vec3::new(c.x, (p.y / 4.).floor() * 4. + 2., c.y),
            span,
            ceiling: f32::INFINITY,
        }
    }
    fn center(self) -> Vec3 {
        self.center
    }
}
fn project(center: Vec3, position: Vec3, span: f32) -> Vec2 {
    (crate::geography::map_offset(position - center) / span + Vec2::splat(0.5)) * GRID as f32
}
fn facing(heading: f32) -> (i32, i32) {
    let delta = crate::geography::map_offset(Vec3::new(heading.sin(), 0., heading.cos()));
    ((delta.x * 5.).round() as i32, (delta.y * 5.).round() as i32)
}
fn terrain(world: &world_core::collision::CollisionWorld, tile: Tile) -> Vec<[u8; 4]> {
    let center = tile.center();
    let span = tile.span;
    let cell = span / GRID as f32;
    (0..GRID * GRID)
        .map(|i| {
            let x = center.x - span / 2. + ((i % GRID) as f32 + 0.5) * cell;
            let z = center.z + span / 2. - ((i / GRID) as f32 + 0.5) * cell;
            let mut color =
                world
                    .ground(Vec2::new(x, z), tile.ceiling)
                    .map_or([19, 26, 34, 230], |hit| {
                        let h = ((hit.height - center.y).clamp(-8., 8.) * 3.) as i16;
                        [(57 + h) as u8, (87 + h) as u8, (65 - h / 2) as u8, 235]
                    });
            if (i % GRID).is_multiple_of(8) || (i / GRID).is_multiple_of(8) {
                for c in &mut color[..3] {
                    *c = c.saturating_add(12);
                }
            }
            color
        })
        .collect()
}
#[derive(Clone, PartialEq, Eq)]
struct Mark {
    x: i32,
    y: i32,
    color: [u8; 4],
    target: bool,
    exit: bool,
}
fn mark(center: Vec3, position: Vec3, span: f32, color: [u8; 4], target: bool) -> Option<Mark> {
    if !position.is_finite() {
        return None;
    }
    let point = project(center, position, span);
    if !target && (point.x < 2. || point.y < 2. || point.x >= 62. || point.y >= 62.) {
        return None;
    }
    let delta = point - Vec2::splat(32.);
    let extent = delta.abs().max_element();
    let point = if target && extent > 28. {
        Vec2::splat(32.) + delta * (28. / extent)
    } else {
        point
    };
    Some(Mark {
        x: point.x.round().clamp(3., 60.) as i32,
        y: point.y.round().clamp(3., 60.) as i32,
        color,
        target,
        exit: false,
    })
}
fn pixel(data: &mut [[u8; 4]], x: i32, y: i32, color: [u8; 4]) {
    if (0..GRID as i32).contains(&x) && (0..GRID as i32).contains(&y) {
        data[y as usize * GRID + x as usize] = color;
    }
}
fn raster(base: &[[u8; 4]], marks: &[Mark], direction: (i32, i32), size: u32) -> Vec<u8> {
    let mut data = base.to_vec();
    for m in marks {
        if m.exit {
            for n in -2..=2 {
                for (x, y) in [
                    (m.x + n, m.y - 2),
                    (m.x + n, m.y + 2),
                    (m.x - 2, m.y + n),
                    (m.x + 2, m.y + n),
                ] {
                    pixel(&mut data, x, y, m.color);
                }
            }
        }
        if m.target {
            for dy in -3_i32..=3 {
                for dx in -3_i32..=3 {
                    if dx.abs() + dy.abs() == 3 {
                        pixel(&mut data, m.x + dx, m.y + dy, [255, 211, 65, 255]);
                    }
                }
            }
        }
        for dy in -1..=1 {
            for dx in -1..=1 {
                pixel(&mut data, m.x + dx, m.y + dy, m.color);
            }
        }
    }
    if let Some(player) = marks.last() {
        for t in 1..=5 {
            pixel(
                &mut data,
                player.x + direction.0 * t / 5,
                player.y + direction.1 * t / 5,
                [55, 205, 255, 255],
            );
        }
    }
    (0..size * size)
        .flat_map(|i| {
            let x = (i % size) as usize * GRID / size as usize;
            let y = (i / size) as usize * GRID / size as usize;
            if x == 0 || y == 0 || x == GRID - 1 || y == GRID - 1 {
                [110, 130, 148, 255]
            } else {
                data[y * GRID + x]
            }
        })
        .collect()
}
#[derive(Clone, Debug)]
pub struct Exit {
    pub position: Vec3,
    pub destination: String,
}
const EXIT_COLOR: [u8; 4] = [204, 145, 255, 255];
fn exit_mark(center: Vec3, exit: &Exit, span: f32) -> Option<Mark> {
    let mut m = mark(center, exit.position, span, EXIT_COLOR, true)?;
    m.target = false;
    m.exit = true;
    Some(m)
}
#[derive(Default)]
struct ExitSelection(Option<usize>);
impl ExitSelection {
    fn selected(&self, position: Vec3, exits: &[Exit]) -> Option<usize> {
        self.0
            .filter(|i| exits.get(*i).is_some_and(|e| e.position.is_finite()))
            .or_else(|| {
                exits
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.position.is_finite())
                    .min_by(|(_, a), (_, b)| {
                        a.position
                            .xz()
                            .distance_squared(position.xz())
                            .total_cmp(&b.position.xz().distance_squared(position.xz()))
                    })
                    .map(|(i, _)| i)
            })
    }
    fn cycle(&mut self, position: Vec3, exits: &[Exit], forward: bool) {
        let Some(current) = self.selected(position, exits) else {
            self.0 = None;
            return;
        };
        for step in 1..=exits.len() {
            let index = if forward {
                (current + step) % exits.len()
            } else {
                (current + exits.len() - step) % exits.len()
            };
            if exits[index].position.is_finite() {
                self.0 = Some(index);
                return;
            }
        }
    }
}
fn exit_lines(position: Vec3, exits: &[Exit], selection: &ExitSelection) -> Vec<String> {
    let Some(index) = selection.selected(position, exits) else {
        return Vec::new();
    };
    let exit = &exits[index];
    let delta = exit.position - position;
    let mut lines = vec!["Purple Area exits".into()];
    let valid = exits.iter().filter(|e| e.position.is_finite()).count();
    if valid > 1 {
        let number = exits[..=index]
            .iter()
            .filter(|e| e.position.is_finite())
            .count();
        lines.push(format!("[ ] Exit {number}/{valid}"));
    }
    lines.extend([
        format!("To {}", exit.destination),
        format!(
            "{} | {}m bearing",
            crate::geography::compass(delta),
            delta.xz().length().round() as u32
        ),
    ]);
    lines
}
use glam::Vec3Swizzles;
pub struct View<'a> {
    pub screen: (u32, u32),
    pub dpi: f32,
    pub show: bool,
    pub chat_height: u32,
    pub exits: &'a [Exit],
    /// re843: where the player moved the map (units of its own scale).
    pub place: Option<ui::placement::Placement>,
    /// re896: the chosen range (Settings > Interface > Map range, the
    /// wheel over the map, Ctrl+Page Up/Down).
    pub range: MinimapRange,
}
fn scale(dpi: f32) -> f32 {
    if dpi.is_finite() {
        dpi.clamp(0.5, 4.)
    } else {
        1.
    }
}
/// re896: the legend's range line ("64m across", or the whole area's).
fn span_label(span: f32, area: bool) -> String {
    if area {
        format!("Area {}m across", span as u32)
    } else {
        format!("{}m across | Wheel", span as u32)
    }
}
fn legend_lines(
    position: Vec3,
    exits: &[Exit],
    span: f32,
    area: bool,
    selection: &ExitSelection,
) -> Vec<String> {
    let mut lines = vec!["F2 Map | N up".into(), span_label(span, area)];
    lines.extend(exit_lines(position, exits, selection));
    lines.extend(["Blue You; Gold Task".into(), "Green NPC; Red Foe".into()]);
    lines
}
pub struct LocalMap {
    terrain: OverlayRenderer,
    legend: OverlayRenderer,
    text: ExplorationHud,
    tile: Option<Tile>,
    /// re896: the range shown (resolved; Classic's default is 64 m).
    range: MinimapRange,
    /// re896: the walkable ground's extent (the whole-area view), found
    /// once per world: the triangle count it was found for.
    bounds_of: Option<(usize, Option<(Vec2, Vec2)>)>,
    wheel_input: Wheel,
    selection: ExitSelection,
    base: Vec<[u8; 4]>,
    key: Option<(Vec<Mark>, (i32, i32), u32)>,
    bounds: Option<((f32, f32), (u32, u32))>,
    screen: (u32, u32),
    dpi: u32,
    legend_height: u32,
    pub samples: u64,
    pub uploads: u64,
}
impl LocalMap {
    pub fn cycle_exit(&mut self, position: Vec3, exits: &[Exit], forward: bool) {
        self.selection.cycle(position, exits, forward);
    }
    pub fn set_ui_art(&mut self, art: Option<std::sync::Arc<ui::art::UiArt>>) {
        self.text.set_ui_art(art);
    }

    pub fn set_window_skin(&mut self, skin: Option<std::sync::Arc<ui::skin::WindowSkin>>) {
        self.text.set_window_skin(skin);
    }
    pub fn new(
        font: Vec<u8>,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> Result<Self, String> {
        Ok(Self {
            terrain: OverlayRenderer::new(device, format),
            legend: OverlayRenderer::new(device, format),
            text: ExplorationHud::new(font)?,
            tile: None,
            range: MinimapRange::Metres(64),
            bounds_of: None,
            wheel_input: Wheel::default(),
            selection: ExitSelection::default(),
            base: Vec::new(),
            key: None,
            bounds: None,
            screen: (0, 0),
            dpi: 0,
            legend_height: 0,
            samples: 0,
            uploads: 0,
        })
    }
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        state: &crate::play::PlayState,
        view: View<'_>,
    ) -> Result<(), String> {
        self.bounds = None;
        let View {
            screen,
            dpi,
            show,
            chat_height,
            exits,
            place,
            range,
        } = view;
        let range = range.resolve(false);
        let world = &state.collision;
        if self
            .bounds_of
            .is_none_or(|(count, _)| count != world.triangle_count())
        {
            self.bounds_of = Some((world.triangle_count(), world.walkable_bounds()));
        }
        let area_bounds = self.bounds_of.and_then(|(_, b)| b);
        // The whole area needs walkable ground; without it, the widest range.
        self.range = match range {
            MinimapRange::Area if area_bounds.is_none() => MinimapRange::Metres(256),
            other => other,
        };
        let dpi = scale(dpi);
        self.screen = screen;
        self.dpi = dpi.to_bits();
        let edge = (192. * dpi).ceil() as u32;
        let margin = (12. * dpi).ceil() as u32;
        // Leave room for the existing HUD, one action-bar row, and local chat.
        if !show
            || state.editing()
            || state.conversation.is_open()
            || screen.0 < (640. * dpi).ceil() as u32 + edge + margin * 2
            || screen.1 < (480. * dpi).ceil() as u32
        {
            return Ok(());
        }
        self.text.set_game_theme(state.gameplay_presentation());
        let tile = match (self.range, area_bounds) {
            (MinimapRange::Area, Some(bounds)) => Tile::area(state.player.position, bounds),
            _ => Tile::at(state.player.position, self.span_metres()),
        };
        let lines = legend_lines(
            state.player.position,
            exits,
            tile.span,
            self.range == MinimapRange::Area,
            &self.selection,
        );
        let available = screen
            .1
            .saturating_sub(margin * 3 + edge + chat_height + (84. * dpi).ceil() as u32);
        // This legend has no paging controls. Only show a complete map key.
        if self.text.required_height(&lines, edge, dpi) > available {
            return Ok(());
        }
        if let Some(canvas) = self.text.update_lines(lines, (edge, available), dpi) {
            self.legend_height = canvas.height;
            self.legend
                .upload(device, queue, (canvas.width, canvas.height), &canvas.pixels)?;
        }
        if screen.1
            < margin * 3 + edge + self.legend_height + chat_height + (84. * dpi).ceil() as u32
        {
            return Ok(());
        }
        let mut origin = ((screen.0 - edge - margin) as f32, margin as f32);
        if let Some(place) = place {
            // re843: the player's place for the map and its legend.
            let size = (edge as f32 / dpi, (edge + self.legend_height) as f32 / dpi);
            let at = place.resolve(size, (screen.0 as f32 / dpi, screen.1 as f32 / dpi));
            origin = ((at.0 * dpi).round(), (at.1 * dpi).round());
        }
        self.terrain.set_origin(origin)?;
        self.legend.set_origin((origin.0, origin.1 + edge as f32))?;
        if self.tile != Some(tile) {
            self.base = terrain(&state.collision, tile);
            self.tile = Some(tile);
            self.key = None;
            self.samples += 1;
        }
        let center = tile.center();
        let mut marks = Vec::new();
        let selected = self.selection.selected(state.player.position, exits);
        for (index, exit) in exits.iter().enumerate() {
            if let Some(mut m) = exit_mark(center, exit, tile.span) {
                if selected != Some(index) {
                    m.color = [153, 105, 190, 255];
                }
                marks.push(m);
            }
        }
        for npc in &state.npcs {
            if !state.npc_visible(npc.id) {
                continue;
            }
            let (color, target) = npc_marker(state, npc.id);
            if let Some(m) = mark(center, npc.position, tile.span, color, target) {
                marks.push(m);
            }
        }
        if let Some(player) = mark(
            center,
            state.player.position,
            tile.span,
            [55, 205, 255, 255],
            false,
        ) {
            marks.push(player);
        }
        let direction = facing(state.player.heading);
        let key = (marks, direction, edge);
        if self.key.as_ref() != Some(&key) {
            let pixels = raster(&self.base, &key.0, direction, edge);
            self.terrain.upload(device, queue, (edge, edge), &pixels)?;
            self.key = Some(key);
            self.uploads += 1;
        }
        self.bounds = Some((origin, (edge, edge + self.legend_height)));
        Ok(())
    }
    /// The metres across shown (the whole area's span in that view).
    pub fn span(&self) -> f32 {
        match (self.range, self.tile) {
            (MinimapRange::Area, Some(tile)) => tile.span,
            _ => self.span_metres(),
        }
    }
    fn span_metres(&self) -> f32 {
        self.range.metres(false).unwrap_or(256.)
    }
    pub fn span_is_visible(&self) -> bool {
        self.text
            .visible_lines()
            .iter()
            .any(|line| line.contains(&format!("{}m across", self.span() as u32)))
    }
    pub fn exit_is_visible(&self, destination: &str) -> bool {
        let text = self.text.visible_lines().join(" ");
        text.contains("Purple Area exits") && text.contains(destination) && text.contains("bearing")
    }
    pub fn legend_lines(&self) -> &[String] {
        self.text.visible_lines()
    }
    /// Consume wheel events only over the currently submitted map bounds:
    /// `Some` whole zoom steps (positive: in; re896: the caller steps the
    /// saved range), `None` when the pointer is not over the map. At
    /// either limit the event stays consumed, preventing accidental camera
    /// zoom.
    pub fn wheel(
        &mut self,
        point: (f32, f32),
        screen: (u32, u32),
        dpi: f32,
        amount: f32,
    ) -> Option<i32> {
        if !self.covers(point, screen, dpi) {
            return None;
        }
        Some(self.wheel_input.feed(amount))
    }
    pub fn covers(&self, point: (f32, f32), screen: (u32, u32), dpi: f32) -> bool {
        if screen != self.screen
            || scale(dpi).to_bits() != self.dpi
            || !point.0.is_finite()
            || !point.1.is_finite()
        {
            return false;
        }
        self.bounds.is_some_and(|((x, y), (w, h))| {
            point.0 >= x && point.1 >= y && point.0 < x + w as f32 && point.1 < y + h as f32
        })
    }
    /// re843: the drawn map and legend (screen pixels) and pixels per unit.
    pub fn rect(&self) -> Option<((f32, f32, f32, f32), f32)> {
        self.bounds
            .map(|((x, y), (w, h))| ((x, y, w as f32, h as f32), f32::from_bits(self.dpi)))
    }
    pub fn center(&self) -> Option<(f32, f32)> {
        self.bounds
            .map(|((x, y), (w, _))| (x + w as f32 / 2., y + w as f32 / 2.))
    }
    pub fn overlays(&self) -> Vec<&OverlayRenderer> {
        if self.bounds.is_some() {
            vec![&self.terrain, &self.legend]
        } else {
            Vec::new()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_exit_is_reachable_and_manual_choice_survives_movement() {
        let exits = vec![
            Exit {
                position: Vec3::new(0., 0., 900.),
                destination: "North field".into(),
            },
            Exit {
                position: Vec3::new(0., 0., -1000.),
                destination: "South field".into(),
            },
            Exit {
                position: Vec3::NAN,
                destination: "Invalid".into(),
            },
        ];
        let mut selection = ExitSelection::default();
        assert_eq!(selection.selected(Vec3::ZERO, &exits), Some(0));
        selection.cycle(Vec3::ZERO, &exits, true);
        assert_eq!(selection.selected(Vec3::new(0., 0., 800.), &exits), Some(1));
        let text = exit_lines(Vec3::ZERO, &exits, &selection).join(" ");
        assert!(
            text.contains("South field")
                && text.contains("[ ] Exit 2/2")
                && text.contains("south | 1000m bearing")
        );
        selection.cycle(Vec3::ZERO, &exits, true);
        assert_eq!(selection.selected(Vec3::ZERO, &exits), Some(0));
        selection.cycle(Vec3::ZERO, &exits, false);
        assert_eq!(selection.selected(Vec3::ZERO, &exits), Some(1));
        selection.cycle(Vec3::ZERO, &[], false);
        assert!(selection.selected(Vec3::ZERO, &[]).is_none());
        // Every selected label fits as a complete, reachable map key at the
        // existing owned-font width; never hide the map due to an area count.
        let mut hud = ExplorationHud::new(crate::load_font().unwrap()).unwrap();
        hud.set_game_theme(true);
        hud.set_ui_art(crate::load_ui_art().unwrap());
        for index in [0, 1] {
            let lines = legend_lines(Vec3::ZERO, &exits, 64., false, &ExitSelection(Some(index)));
            let height = hud.required_height(&lines, 192, 1.);
            hud.update_lines(lines, (192, height), 1.);
            assert_eq!(hud.page_info().1, 1);
            assert!(hud
                .visible_lines()
                .join(" ")
                .contains(&exits[index].destination));
        }
    }
    #[test]
    fn complete_exit_legend_fits_owned_font_without_unreachable_pages() {
        let mut hud = ExplorationHud::new(crate::load_font().unwrap()).unwrap();
        hud.set_game_theme(true);
        hud.set_ui_art(crate::load_ui_art().unwrap());
        for dpi in [0.5_f32, 1., 1.25, 2., 4.] {
            for name in ["Pashhow Marshlands", "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW"] {
                let lines = legend_lines(
                    Vec3::ZERO,
                    &[Exit {
                        position: Vec3::new(0., 0., -900.),
                        destination: name.into(),
                    }],
                    64.,
                    false,
                    &ExitSelection::default(),
                );
                let width = (192. * dpi).ceil() as u32;
                let height = hud.required_height(&lines, width, dpi);
                hud.update_lines(lines, (width, height), dpi);
                assert_eq!(hud.page_info().1, 1);
                let shown = hud.visible_lines().join(" ");
                assert!(
                    shown.contains("south | 900m bearing") && shown.contains("Green NPC; Red Foe"),
                    "{name} dpi{dpi}: {shown}"
                );
            }
        }
    }
    #[test]
    fn exit_bearings_select_nearest_and_off_map_gate_is_distinct_from_objectives() {
        let exits = vec![
            Exit {
                position: Vec3::new(0., 20., -900.),
                destination: "Pashhow Marshlands".into(),
            },
            Exit {
                position: Vec3::new(2000., 0., 0.),
                destination: "Far area".into(),
            },
        ];
        let text = exit_lines(Vec3::ZERO, &exits, &ExitSelection::default()).join(" ");
        assert!(text.contains("Pashhow Marshlands") && text.contains("south | 900m bearing"));
        let m = exit_mark(Vec3::ZERO, &exits[0], 64.).unwrap();
        assert_eq!((m.x, m.y), (32, 60));
        assert!(m.exit && !m.target);
        let player = mark(Vec3::ZERO, Vec3::ZERO, 64., [55, 205, 255, 255], false).unwrap();
        let pixels = raster(&vec![[0; 4]; GRID * GRID], &[m, player], (0, 0), 64);
        let p = ((60 * 64 + 32) * 4) as usize;
        assert_eq!(&pixels[p..p + 4], &EXIT_COLOR);
        assert!(exit_lines(Vec3::ZERO, &[], &ExitSelection::default()).is_empty());
        assert!(exit_mark(
            Vec3::ZERO,
            &Exit {
                position: Vec3::NAN,
                destination: "bad".into()
            },
            64.
        )
        .is_none());
    }
    #[test]
    fn wheel_accumulates_partial_notches_and_ignores_bad_input() {
        let mut wheel = Wheel::default();
        for amount in [0., f32::NAN, f32::INFINITY] {
            assert_eq!(wheel.feed(amount), 0);
        }
        for _ in 0..3 {
            assert_eq!(
                wheel.feed(0.25),
                0,
                "partial touchpad input must accumulate"
            );
        }
        assert_eq!(wheel.feed(0.25), 1);
        assert_eq!(wheel.feed(-1.), -1);
        assert_eq!(wheel.feed(10.), 4, "one event moves at most four steps");
        // The range itself stops at both ends (32 m and the whole area).
        let mut r = MinimapRange::Default;
        for _ in 0..10 {
            r = r.zoomed(false, false);
        }
        assert_eq!(r, MinimapRange::Metres(32));
        for _ in 0..10 {
            r = r.zoomed(false, true);
        }
        assert_eq!(r, MinimapRange::Area);
    }
    /// re896: at every range the world-to-map transform puts a point a
    /// quarter span north a quarter of the map up, drops plain marks past
    /// the edge and pins off-map objectives and exits to the rim.
    #[test]
    fn projection_and_edge_clamping_match_every_range() {
        let bounds = (Vec2::new(-300., -120.), Vec2::new(500., 260.));
        for range in MinimapRange::STEPS {
            let p = Vec3::new(-1., 0., -1.);
            let tile = match range {
                MinimapRange::Area => Tile::area(p, bounds),
                _ => Tile::at(p, range.metres(false).unwrap()),
            };
            let span = tile.span;
            if range != MinimapRange::Area {
                assert_eq!(span, range.metres(false).unwrap());
                assert_eq!(
                    Tile::at(p + Vec3::X * 0.1, span),
                    tile,
                    "{range:?}: the terrain is kept within its square"
                );
            }
            let center = tile.center();
            assert_eq!(
                project(center, center + Vec3::Z * span / 4., span),
                Vec2::new(32., 16.),
                "{range:?}"
            );
            assert_eq!(
                project(center, center + Vec3::X * span / 4., span),
                Vec2::new(48., 32.),
                "{range:?}"
            );
            let near = mark(center, center - Vec3::X * span / 4., span, [0; 4], false).unwrap();
            assert_eq!((near.x, near.y), (16, 32), "{range:?}");
            assert!(mark(center, center + Vec3::X * span * 4., span, [0; 4], false).is_none());
            assert_eq!(
                mark(center, center + Vec3::X * span * 4., span, [0; 4], true)
                    .unwrap()
                    .x,
                60
            );
            let exit = Exit {
                position: center - Vec3::Z * span * 3.,
                destination: "Far".into(),
            };
            let m = exit_mark(center, &exit, span).unwrap();
            assert_eq!((m.x, m.y, m.exit), (32, 60, true), "{range:?}");
            let line = span_label(span, range == MinimapRange::Area);
            assert!(line.contains(&format!("{}m across", span as u32)), "{line}");
        }
        // The whole area: centred on the ground, its larger side (+10 %).
        let (c, span) = area_square(bounds.0, bounds.1);
        assert_eq!(c, Vec2::new(100., 70.));
        assert_eq!(span, 880.);
        let tile = Tile::area(Vec3::new(0., 5., 0.), bounds);
        let corner = mark(
            tile.center(),
            Vec3::new(500., 0., -120.),
            span,
            [0; 4],
            false,
        )
        .unwrap();
        assert!(
            corner.x > 56 && corner.y > 40 && corner.y < 62,
            "{:?}",
            (corner.x, corner.y)
        );
        assert_ne!(
            Tile::at(Vec3::ZERO, 64.),
            Tile::at(Vec3::ZERO, 96.),
            "the range must be part of the terrain cache identity"
        );
    }
    #[test]
    fn north_projection_and_outside_objective_keep_bounded_markers() {
        let c = Vec3::ZERO;
        assert_eq!(project(c, Vec3::new(0., 0., 16.), 64.), Vec2::new(32., 16.));
        assert!(mark(c, Vec3::new(200., 0., 0.), 64., [0; 4], false).is_none());
        assert_eq!(
            mark(c, Vec3::new(200., 0., 0.), 64., [0; 4], true)
                .unwrap()
                .x,
            60
        );
        assert!(mark(c, Vec3::NAN, 64., [0; 4], true).is_none());
    }
    #[test]
    fn real_support_sampling_retains_holes_and_bounded_height_layer() {
        let world = world_core::collision::CollisionWorld::new([
            [[-10., 0., -10.], [-10., 0., 10.], [10., 0., -10.]],
            [[10., 0., -10.], [-10., 0., 10.], [10., 0., 10.]],
            [[-10., 20., -10.], [-10., 20., 10.], [10., 20., -10.]],
        ]);
        let data = terrain(&world, Tile::at(Vec3::ZERO, 64.));
        assert_eq!(data.len(), GRID * GRID);
        let inside = data[36 * GRID + 28];
        let outside = data[5 * GRID + 5];
        assert!(inside[1] > outside[1]);
        assert!(inside[1] < 100, "upper floor must not replace this layer");
        let image = raster(&data, &[], (0, 0), 192);
        assert_eq!(image.len(), 192 * 192 * 4);
    }
    #[test]
    fn terrain_landmarks_markers_and_live_walking_heading_share_north() {
        fn patch(z: f32, y: f32) -> [[[f32; 3]; 3]; 2] {
            [
                [[-4., y, z - 4.], [-4., y, z + 4.], [4., y, z - 4.]],
                [[4., y, z - 4.], [-4., y, z + 4.], [4., y, z + 4.]],
            ]
        }
        let world = world_core::collision::CollisionWorld::new(
            patch(16., 4.).into_iter().chain(patch(-16., -4.)),
        );
        let tile = Tile::at(Vec3::ZERO, 64.);
        let base = terrain(&world, tile);
        let north = mark(
            tile.center(),
            Vec3::new(0., 4., 16.),
            64.,
            [1, 2, 3, 255],
            false,
        )
        .unwrap();
        let south = mark(
            tile.center(),
            Vec3::new(0., -4., -16.),
            64.,
            [4, 5, 6, 255],
            false,
        )
        .unwrap();
        let index = |m: &Mark| m.y as usize * GRID + m.x as usize;
        assert!(north.y < south.y);
        assert_eq!(base[index(&north)], [63, 93, 62, 235]);
        assert_eq!(base[index(&south)], [39, 69, 74, 235]);
        assert_eq!(
            base[16 * GRID + 50],
            [31, 38, 46, 230],
            "east remains a terrain hole"
        );

        let walk_world = world_core::collision::CollisionWorld::new([
            [[-10., 0., -10.], [-10., 0., 10.], [10., 0., -10.]],
            [[10., 0., -10.], [-10., 0., 10.], [10., 0., 10.]],
        ]);
        let mut player = world_core::collision::Player::new(Vec3::ZERO);
        player.tick(&walk_world, Vec2::Y, std::f32::consts::PI, 1. / 60.);
        assert!(player.position.z > 0.);
        assert_eq!(crate::geography::compass(player.position), "north");
        assert_eq!(facing(player.heading), (0, -5));
        let you = mark(
            tile.center(),
            player.position,
            64.,
            [55, 205, 255, 255],
            false,
        )
        .unwrap();
        let image = raster(
            &base,
            &[north, south, you.clone()],
            facing(player.heading),
            64,
        );
        let at =
            |x: i32, y: i32| &image[((y * 64 + x) * 4) as usize..((y * 64 + x) * 4 + 4) as usize];
        assert_eq!(at(you.x, you.y - 5), [55, 205, 255, 255]);
        assert_ne!(at(you.x, you.y + 5), [55, 205, 255, 255]);
    }
}
