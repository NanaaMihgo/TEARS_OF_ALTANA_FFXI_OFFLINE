//! The Classic interface's field map: an authored north-up round map of the
//! ground around the player. It does not infer retail map data or routes.
//!
//! The ground, the marks and the ranges are the Modern round map's
//! ([`crate::modern_hud::MinimapCache`]: walkable ground shaded by height,
//! walls and ledges as lines, foes, residents, the party, the objective and the area's
//! exits). Only the trimmings differ. ENGINE-AUTHORED: a dark blue field in
//! a steel ring with a north pointer, after the Classic windows' colours,
//! and the key in a Classic window under it.
use crate::modern_hud::{MinimapCache, View as MapView};
use glam::{Vec2, Vec3};
use renderer::overlay::OverlayRenderer;
use ui::hud::ExplorationHud;
use viewer::settings::MinimapRange;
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
/// The player's arrow and the key's "Blue You".
const YOU: [u8; 4] = [55, 205, 255, 255];
/// The round map's radius in an `edge` pixel square at scale `s` (room is
/// left above the ring for the north pointer).
fn radius(edge: u32, s: f32) -> f32 {
    edge as f32 / 2. - 9. * s
}
/// The ground inside the ring: walkable ground in the Classic windows'
/// blue, lighter where it is higher, walls and ledges as pale lines.
fn ground(c: &mut ui::hud::Canvas, map: &ui::modern::Minimap, centre: f32, r: f32) {
    use ui::modern::draw::{mix, put};
    let size = map.size;
    if size == 0 || map.rgba.len() < (size * size * 4) as usize || r <= 0. {
        return;
    }
    let (lo, hi) = ((centre - r).floor() as i32, (centre + r).ceil() as i32);
    for y in lo.max(0)..hi.min(c.height as i32) {
        for x in lo.max(0)..hi.min(c.width as i32) {
            let (dx, dy) = (x as f32 + 0.5 - centre, y as f32 + 0.5 - centre);
            let cover = (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0., 1.);
            if cover <= 0. {
                continue;
            }
            // A turned map samples the north-up raster turned back.
            let (dx, dy) = ui::modern::unturned(map.rotation, (dx, dy));
            let cell = |d: f32| ((d / r + 1.) / 2. * size as f32).clamp(0., size as f32 - 1.);
            let i = ((cell(dy) as u32 * size + cell(dx) as u32) * 4) as usize;
            let p = &map.rgba[i..i + 4];
            if p[3] == 0 {
                continue;
            }
            // The raster's ground is a grey of its height; a wall is darker
            // than any ground.
            let light = f32::from(p[1]) / 255.;
            let colour = if light < 0.2 {
                [206, 218, 238, 255]
            } else {
                mix(
                    [30, 46, 88, 255],
                    [118, 150, 204, 255],
                    (light - 0.26) / 0.66,
                )
            };
            put(c, x, y, colour, cover * f32::from(p[3]) / 255. * 0.92);
        }
    }
}
/// The Classic round map as `edge` x `edge` straight-alpha pixels at
/// interface scale `s`.
fn round_map(map: &ui::modern::Minimap, edge: u32, s: f32) -> Vec<u8> {
    use ui::modern::draw::{disc, fill_round, ring, stroke_round, triangle, with_alpha, R};
    let mut canvas = ui::hud::Canvas {
        width: edge,
        height: edge,
        pixels: vec![0; edge as usize * edge as usize * 4],
    };
    let c = &mut canvas;
    let centre = edge as f32 / 2.;
    let r = radius(edge, s);
    let dark = [10, 14, 30, 230];
    disc(c, centre, centre, r, [24, 34, 68, 236], [8, 12, 30, 236]);
    ground(c, map, centre, r - 4. * s);
    for line in map.grid.iter().flat_map(|g| g.lines(map.rotation)) {
        let inner = r - 4.6 * s;
        let line = line.map(|(x, y)| (centre + x * inner, centre + y * inner));
        ui::modern::draw::hairline(c, line, [226, 234, 250, 104]);
    }
    let reach = r - 8. * s;
    if let Some(view) = map.cone {
        let at = map.player.map_or((centre, centre), |(x, y)| {
            (centre + x * reach, centre + y * reach)
        });
        let pale = [214, 236, 255, 96];
        ui::modern::draw::cone(
            c,
            at,
            view,
            ui::modern::VIEW_HALF,
            0.55 * (r - 4. * s),
            pale,
        );
    }
    for m in &map.marks {
        let (x, y) = (centre + m.x * reach, centre + m.y * reach);
        let colour = with_alpha(m.color, 255);
        if m.exit {
            let d = 3.6 * s;
            let b = R::new(x - d, y - d, 2. * d, 2. * d);
            fill_round(c, b, s, colour, colour);
            stroke_round(c, b, s, 0.9 * s, dark);
        } else if m.target {
            let d = 5. * s;
            let gold = [255, 211, 65, 255];
            triangle(c, [(x - d, y), (x, y - d), (x + d, y)], gold, 1.);
            triangle(c, [(x - d, y), (x + d, y), (x, y + d)], gold, 1.);
            // The two halves meet on a pixel row: close the seam.
            let seam = R::new(x - 0.8 * d, y - 0.75, 1.6 * d, 1.5);
            fill_round(c, seam, 0., gold, gold);
        } else {
            disc(c, x, y, 2.8 * s, colour, colour);
            ring(c, x, y, 2.8 * s, 0.8 * s, dark);
        }
    }
    // The player's arrow: at the centre, or where the player stands in the
    // whole-area view.
    let (ax, ay) = map.player.map_or((centre, centre), |(x, y)| {
        (centre + x * reach, centre + y * reach)
    });
    let (sin, cos) = map.heading.sin_cos();
    let at = |fx: f32, fy: f32| {
        (
            ax + (fx * cos - fy * sin) * s,
            ay + (fx * sin + fy * cos) * s,
        )
    };
    // A dark edge under the arrow keeps it clear of the blue ground.
    triangle(c, [at(0., -11.5), at(8., 8.), at(0., 4.)], dark, 1.);
    triangle(c, [at(0., -11.5), at(0., 4.), at(-8., 8.)], dark, 1.);
    let pale = [214, 244, 255, 255];
    triangle(c, [at(0., -9.), at(6., 6.), at(0., 2.5)], pale, 1.);
    triangle(c, [at(0., -9.), at(0., 2.5), at(-6., 6.)], YOU, 1.);
    // The steel ring: a bright outer edge, the band, a dark inner line,
    // and a stud at east, south and west (turned with the map, so they
    // stay compass points with the north pointer).
    ring(c, centre, centre, r, 4.6 * s, [124, 142, 180, 255]);
    ring(c, centre, centre, r, 1.3 * s, [228, 236, 248, 255]);
    ring(c, centre, centre, r - 4.6 * s, 1.2 * s, dark);
    let stud = r - 2.3 * s;
    for point in [(stud, 0.), (0., stud), (-stud, 0.)] {
        let (x, y) = ui::modern::turned(map.rotation, point);
        disc(
            c,
            centre + x,
            centre + y,
            3.2 * s,
            [240, 244, 252, 255],
            [120, 136, 170, 255],
        );
    }
    // North: a pointer over the ring's head, or where north lies on a
    // turned map.
    let top = centre - r;
    let turn = |(x, y): (f32, f32)| {
        let (x, y) = ui::modern::turned(map.rotation, (x - centre, y - centre));
        (centre + x, centre + y)
    };
    let tip = |grow: f32| {
        [
            turn((centre, top - (6. + grow) * s)),
            turn((centre + (5. + grow) * s, top + (4. + grow * 0.6) * s)),
            turn((centre - (5. + grow) * s, top + (4. + grow * 0.6) * s)),
        ]
    };
    triangle(c, tip(1.4), dark, 1.);
    triangle(c, tip(0.), [236, 242, 252, 255], 1.);
    canvas.pixels
}
#[derive(Clone, Debug)]
pub struct Exit {
    pub position: Vec3,
    pub destination: String,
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
/// The chosen exit, in two short lines: where it leads, then which way
/// and how far (and which of the area's exits it is, `[` and `]` cycling).
fn exit_lines(position: Vec3, exits: &[Exit], selection: &ExitSelection) -> Vec<String> {
    let Some(index) = selection.selected(position, exits) else {
        return Vec::new();
    };
    let exit = &exits[index];
    let delta = exit.position - position;
    let mut way = format!(
        "{} {}m",
        capitalised(crate::geography::compass(delta)),
        delta.xz().length().round() as u32
    );
    let valid = exits.iter().filter(|e| e.position.is_finite()).count();
    if valid > 1 {
        let number = exits[..=index]
            .iter()
            .filter(|e| e.position.is_finite())
            .count();
        way.push_str(&format!(", exit {number}/{valid}"));
    }
    vec![format!("To {}", exit.destination), way]
}
fn capitalised(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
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
    /// Which way the map turns (Settings > Interface > Map rotation).
    pub rotation: viewer::settings::MinimapRotation,
}
fn scale(dpi: f32) -> f32 {
    if dpi.is_finite() {
        dpi.clamp(0.5, 4.)
    } else {
        1.
    }
}
/// re896: the legend's range line ("Map 64m", or the whole area's), with
/// the levels of the foes that roam here.
fn span_label(span: f32, area: bool, levels: Option<(u8, u8)>) -> String {
    let span = if area {
        format!("Area map {}m", span as u32)
    } else {
        format!("Map {}m", span as u32)
    };
    match levels {
        Some(levels) => format!("{span}, foes {}", crate::modern_hud::levels_label(levels)),
        None => span,
    }
}
/// The map's short legend: the chosen exit and the range. The keys and the
/// marks' colours are in the Controls help (F1), not under the map.
fn legend_lines(
    position: Vec3,
    exits: &[Exit],
    span: f32,
    area: bool,
    selection: &ExitSelection,
    levels: Option<(u8, u8)>,
    square: Option<&str>,
) -> Vec<String> {
    let mut lines = exit_lines(position, exits, selection);
    let span = span_label(span, area, levels);
    lines.push(match square {
        Some(square) => format!("{square}  {span}"),
        None => span,
    });
    lines
}
pub struct LocalMap {
    terrain: OverlayRenderer,
    legend: OverlayRenderer,
    text: ExplorationHud,
    /// The ground and marks, shared with the Modern round map.
    cache: MinimapCache,
    /// re896: the view shown (Classic's default range is 64 m).
    view: MapView,
    wheel_input: Wheel,
    selection: ExitSelection,
    /// What the uploaded texture shows: the map and its pixel size.
    key: Option<(ui::modern::Minimap, u32)>,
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
            cache: MinimapCache::default(),
            view: MapView::Around(64.),
            wheel_input: Wheel::default(),
            selection: ExitSelection::default(),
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
            rotation,
        } = view;
        // Classic's own default range; the whole area needs walkable
        // ground (without it, the widest range).
        let range = range.resolve(false);
        self.view = self.cache.view(state, range);
        let area = matches!(self.view, MapView::Area(..));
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
        let lines = legend_lines(
            state.player.position,
            exits,
            self.view.span(),
            area,
            &self.selection,
            self.cache.levels(state),
            self.cache.square(state).as_deref(),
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
        let selected = self.selection.selected(state.player.position, exits);
        let map = self
            .cache
            .minimap(state, (range, rotation), exits, selected);
        // The ground is sampled again only for a new range or after half
        // a span's walk; the texture is drawn again only when it changes.
        self.samples = self.cache.samples;
        let key = (map, edge);
        if self.key.as_ref() != Some(&key) {
            let pixels = round_map(&key.0, edge, dpi);
            self.terrain.upload(device, queue, (edge, edge), &pixels)?;
            self.key = Some(key);
            self.uploads += 1;
        }
        self.bounds = Some((origin, (edge, edge + self.legend_height)));
        Ok(())
    }
    /// The metres across shown (the whole area's span in that view).
    pub fn span(&self) -> f32 {
        self.view.span()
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
            text.contains("To South field") && text.contains("South 1000m, exit 2/2"),
            "{text}"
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
            let lines = legend_lines(
                Vec3::ZERO,
                &exits,
                64.,
                false,
                &ExitSelection(Some(index)),
                Some((1, 10)),
                Some("H-8"),
            );
            let height = hud.required_height(&lines, 192, 1.);
            hud.update_lines(lines, (192, height), 1.);
            assert_eq!(hud.page_info().1, 1);
            assert!(hud
                .visible_lines()
                .join(" ")
                .contains(&exits[index].destination));
            // The key names the levels of what roams here.
            assert!(hud.visible_lines().join(" ").contains("foes Lv 1-10"));
        }
        assert_eq!(crate::modern_hud::levels_label((5, 5)), "Lv 5");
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
                    None,
                    Some("H-8"),
                );
                let width = (192. * dpi).ceil() as u32;
                let height = hud.required_height(&lines, width, dpi);
                hud.update_lines(lines, (width, height), dpi);
                assert_eq!(hud.page_info().1, 1);
                let shown = hud.visible_lines().join(" ");
                assert!(
                    shown.contains("South 900m") && shown.contains("Map 64m"),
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
        assert!(text.contains("To Pashhow Marshlands") && text.contains("South 900m"));
        assert!(exit_lines(Vec3::ZERO, &[], &ExitSelection::default()).is_empty());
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
    /// re896: the key's range line names the span shown at every range,
    /// the Classic default being 64 m.
    #[test]
    fn the_key_names_the_span_at_every_range() {
        let bounds = (Vec2::new(-300., -120.), Vec2::new(500., 260.));
        for range in MinimapRange::STEPS {
            let view = MapView::of(range.resolve(false), Some(bounds));
            let area = matches!(view, MapView::Area(..));
            assert_eq!(area, range == MinimapRange::Area);
            if let Some(metres) = range.metres(false) {
                assert_eq!(view.span(), metres);
            }
            let line = span_label(view.span(), area, None);
            assert!(
                line.contains(&format!("map {}m", view.span() as u32))
                    || line == format!("Map {}m", view.span() as u32),
                "{line}"
            );
        }
        assert_eq!(
            MapView::of(MinimapRange::Default.resolve(false), None),
            MapView::Around(64.)
        );
        // The whole area: centred on the ground, its larger side (+10 %).
        let (c, span) = area_square(bounds.0, bounds.1);
        assert_eq!(c, Vec2::new(100., 70.));
        assert_eq!(span, 880.);
    }
    fn map(heading: f32, marks: Vec<ui::modern::MapMark>) -> ui::modern::Minimap {
        // Four cells: ground west, a wall north-east, nothing south-east.
        let ground = [150, 150, 150, 255];
        let wall = [40, 30, 20, 230];
        let rgba = [ground, wall, ground, [0; 4]].concat();
        ui::modern::Minimap {
            size: 2,
            rgba: std::sync::Arc::new(rgba),
            heading,
            marks,
            player: None,
            range: String::new(),
            rotation: 0.,
            cone: None,
            grid: None,
        }
    }
    fn pixel(image: &[u8], edge: u32, x: f32, y: f32) -> [u8; 4] {
        let i = ((y as u32 * edge + x as u32) * 4) as usize;
        image[i..i + 4].try_into().unwrap()
    }
    /// The Classic map is round: clear corners, a steel ring with a north
    /// pointer over it, blue ground with pale walls inside, at every scale.
    #[test]
    fn the_classic_map_is_a_round_map_in_a_steel_ring() {
        for scale in [0.5_f32, 1., 1.25, 2., 4.] {
            let edge = (192. * scale).ceil() as u32;
            let image = round_map(&map(0., Vec::new()), edge, scale);
            assert_eq!(image.len(), (edge * edge * 4) as usize);
            let at = |x: f32, y: f32| pixel(&image, edge, x, y);
            let (c, r) = (edge as f32 / 2., radius(edge, scale));
            for corner in [(1., 1.), (edge as f32 - 2., 1.), (1., edge as f32 - 2.)] {
                assert_eq!(at(corner.0, corner.1)[3], 0, "{scale}: a clear corner");
            }
            // West of the centre: ground, opaque-ish and blue.
            let west = at(c - r / 2., c - r / 2.);
            assert!(west[3] > 200 && west[2] > west[0] + 30, "{scale}: {west:?}");
            // North-east: a wall, paler than any ground.
            let wall = at(c + r / 2., c - r / 2.);
            assert!(wall[0] > 150 && wall[0] > west[0] + 60, "{scale}: {wall:?}");
            // South-east: no ground, the dark field.
            let none = at(c + r / 2., c + r / 2.);
            assert!(none[0] < 40 && none[3] > 200, "{scale}: {none:?}");
            // The ring's band (east, clear of the stud's row).
            let band = at(c + (r - 2. * scale) * 0.8, c + (r - 2. * scale) * 0.6);
            assert!(band[0] > 120 && band[3] == 255, "{scale}: {band:?}");
            // The north pointer stands above the ring.
            let north = at(c, c - r - 2. * scale);
            assert!(north[0] > 200 && north[3] > 200, "{scale}: {north:?}");
            assert_eq!(at(c, c + r + 4. * scale)[3], 0, "{scale}: nothing south");
        }
    }
    /// The large map's squares are drawn on the round one, turned with it,
    /// and stop at the area's edge.
    #[test]
    fn the_round_map_carries_the_area_grid() {
        let (edge, c) = (192, 96.);
        let mut m = map(0., Vec::new());
        let plain = round_map(&m, edge, 1.);
        m.grid = Some(ui::modern::MapGrid {
            middle: (0.5, 0.),
            step: 0.4,
            squares: 2,
        });
        let lined = round_map(&m, edge, 1.);
        let inner = radius(edge, 1.) - 4.6;
        let changed = |img: &[u8], x: f32, y: f32| {
            let (x, y) = (c + x * inner, c + y * inner);
            (-1..=1).any(|d| {
                let d = d as f32;
                pixel(img, edge, x + d, y + d) != pixel(&plain, edge, x + d, y + d)
            })
        };
        assert!(changed(&lined, 0.5, 0.2), "the middle line");
        assert!(changed(&lined, 0.1, 0.2), "the west edge");
        assert!(!changed(&lined, 0.3, 0.2), "inside a square");
        assert!(!changed(&lined, -0.3, 0.), "beyond the area");
        assert!(!changed(&lined, 0.5, 0.6), "beyond the area");
        let lines = m.grid.unwrap().lines(std::f32::consts::FRAC_PI_2);
        assert_eq!(lines.len(), 6);
        // Facing east, the north-south middle line lies across the top.
        assert!(lines
            .iter()
            .any(|[a, b]| (a.1 + 0.5).abs() < 1e-5 && (b.1 + 0.5).abs() < 1e-5));
    }
    /// A map turned to face east keeps its compass true: the north pointer
    /// sits at the left, the east stud at the top, and a camera's view
    /// cone lightens the map ahead of the arrow only.
    #[test]
    fn a_turned_classic_map_keeps_its_compass_and_shows_the_view() {
        let (edge, scale) = (192, 1.);
        let (c, r) = (96., radius(edge, scale));
        let mut turned = map(0., Vec::new());
        turned.rotation = std::f32::consts::FRAC_PI_2;
        let image = round_map(&turned, edge, scale);
        let at = |x: f32, y: f32| pixel(&image, edge, x, y);
        let pale = |p: [u8; 4]| p[0] > 200 && p[3] > 200;
        assert!(
            pale(at(c - r - 2., c)),
            "north on the left: {:?}",
            at(c - r - 2., c)
        );
        assert_eq!(at(c, c - r - 4.)[3], 0, "no pointer at the top");
        assert!(pale(at(c, c - r + 2.3)), "the east stud at the top");
        let still = round_map(&map(0., Vec::new()), edge, scale);
        let mut viewing = map(0., Vec::new());
        viewing.cone = Some(0.75 * std::f32::consts::PI);
        let cone = round_map(&viewing, edge, scale);
        // The cone looks south-east, over the dark field (no ground): there
        // it lightens the map; behind the arrow nothing changes.
        let ahead = (c + 11., c + 11.);
        let behind = (c - 11., c - 11.);
        let light = |img: &[u8], (x, y): (f32, f32)| u32::from(pixel(img, edge, x, y)[0]);
        assert!(light(&cone, ahead) > light(&still, ahead) + 20);
        assert_eq!(
            pixel(&cone, edge, behind.0, behind.1),
            pixel(&still, edge, behind.0, behind.1)
        );
    }
    /// The arrow points where the player faces (north up, east right) and
    /// the marks keep the key's colours: purple exits, a gold objective,
    /// the dimmer colour of an exit that is not the chosen one.
    #[test]
    fn the_arrow_and_marks_follow_the_key() {
        let edge = 192;
        let c = 96.;
        let blue = |p: [u8; 4]| p[2] > 200 && p[0] < 230 && p[3] == 255;
        let north = round_map(&map(0., Vec::new()), edge, 1.);
        assert!(blue(pixel(&north, edge, c - 1., c - 5.)));
        assert!(!blue(pixel(&north, edge, c + 6., c)));
        let east = round_map(&map(std::f32::consts::FRAC_PI_2, Vec::new()), edge, 1.);
        assert!(blue(pixel(&east, edge, c + 2., c - 2.)));
        assert!(!blue(pixel(&east, edge, c - 1., c - 6.)));
        let mark = |x: f32, color: [u8; 3], target: bool, exit: bool| ui::modern::MapMark {
            x,
            y: 0.5,
            color,
            target,
            exit,
        };
        let image = round_map(
            &map(
                0.,
                vec![
                    mark(-0.5, [204, 145, 255], false, true),
                    mark(0., [153, 105, 190], false, true),
                    mark(0.5, [96, 236, 131], true, false),
                ],
            ),
            edge,
            1.,
        );
        let reach = radius(edge, 1.) - 8.;
        let at = |x: f32| pixel(&image, edge, c + x * reach, c + 0.5 * reach);
        assert_eq!(at(-0.5), [204, 145, 255, 255]);
        assert_eq!(at(0.), [153, 105, 190, 255]);
        assert_eq!(at(0.5), [255, 211, 65, 255]);
    }
}
