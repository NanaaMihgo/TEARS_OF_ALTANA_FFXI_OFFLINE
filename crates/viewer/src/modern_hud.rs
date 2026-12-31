//! re820: the per-frame [`ui::modern::ModernState`] for the Modern
//! interface, from the same play state the Classic HUD reads.
//!
//! **Minimap source.** The engine has no decoded owned map images (the
//! Classic local map is authored the same way), so the round map is a
//! top-down sample of the area's collision ground around the player: ground
//! the player could stand on is light parchment, its height relative to the
//! player shading it, steep height changes (walls, ledges) drawn as dark
//! ink, and places with no ground left blank. North is up. Characters use
//! the local map's own colours (`local_map::npc_marker`): red foes, green
//! residents, a gold diamond for the current objective; the party's
//! members are light blue (an ENGINE-AUTHORED colour).
use crate::play::PlayState;
use glam::{Vec2, Vec3};
use std::sync::Arc;
use viewer::settings::{MinimapRange, MinimapRotation};

/// Raster cells across the round map (re896: at every range; one per
/// metre at the Modern default of 96 m).
const CELLS: usize = 96;
/// The cached sample is twice the shown span, so it is resampled only when
/// the player walks half a span from its centre.
const CACHE: usize = CELLS * 2;

/// The raster last cut from the cache and the player cell (and, re896,
/// the floor band) it is centred on.
type Shown = ((i32, i32, i32), Arc<Vec<u8>>);

/// re896: what the round map shows: metres across around the player, or
/// the whole area around its own centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum View {
    /// Metres across, centred on the player.
    Around(f32),
    /// The whole area: its centre (x, z) and the circle's diameter.
    Area(Vec2, f32),
}
impl View {
    pub(crate) fn of(range: MinimapRange, bounds: Option<(Vec2, Vec2)>) -> Self {
        match (range.resolve(true), bounds) {
            (MinimapRange::Area, Some((lo, hi))) => {
                // The circle round the ground's rectangle (5 % margin).
                let (c, _) = crate::local_map::area_square(lo, hi);
                let d = (((hi - lo).length() * 1.05).max(32.) / 8.).ceil() * 8.;
                // The centre on the raster's cell grid, so marks and the
                // ground line up exactly.
                let cell = d / CELLS as f32;
                Self::Area((c / cell).round() * cell, d)
            }
            (MinimapRange::Metres(m), _) => Self::Around(f32::from(m)),
            // No walkable ground: the widest range.
            _ => Self::Around(256.),
        }
    }
    pub(crate) fn span(self) -> f32 {
        match self {
            Self::Around(s) | Self::Area(_, s) => s,
        }
    }
    /// Metres per raster cell.
    fn cell(self) -> f32 {
        self.span() / CELLS as f32
    }
    /// The range plate's text.
    pub(crate) fn label(self) -> String {
        match self {
            Self::Around(s) => format!("{} m", s as u32),
            Self::Area(_, s) => format!("Area {} m", s as u32),
        }
    }
}

/// The monsters' levels as a map shows them: "Lv 1-10", or "Lv 5" when they
/// are all one level.
pub(crate) fn levels_label((lo, hi): (u8, u8)) -> String {
    if lo == hi {
        format!("Lv {lo}")
    } else {
        format!("Lv {lo}-{hi}")
    }
}

impl View {
    /// re896: a world point on the round map, -1..1 from its centre
    /// (north up; `player` is the centre in the metres views).
    pub(crate) fn project(self, player: Vec3, p: Vec3) -> (f32, f32) {
        let (centre, half) = match self {
            Self::Around(s) => (player.xz(), s / 2.),
            Self::Area(c, s) => (c, s / 2.),
        };
        let d = crate::geography::map_offset(Vec3::new(p.x - centre.x, 0., p.z - centre.y)) / half;
        (d.x, d.y)
    }
}
use glam::Vec3Swizzles;

/// The original map's squares where the player stands (`world_core::map_grid`).
pub(crate) fn squares_here(state: &PlayState) -> Option<world_core::map_grid::Grid> {
    world_core::map_grid::grid(world_core::quest_guide::here(state)?, state.player.position)
}
/// The map the player is on, in a zone of several: the maps show its floors
/// and what stands on them only.
pub(crate) fn section_here(state: &PlayState) -> Option<Section> {
    let zone = world_core::quest_guide::here(state)?;
    (world_core::map_grid::maps(zone).len() > 1)
        .then(|| world_core::map_grid::map_at(zone, state.player.position))
        .flatten()
        .map(|map| Section {
            zone,
            map: map.section,
        })
}
/// One map of a zone of several.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Section {
    pub zone: u16,
    pub map: u8,
}
impl Section {
    pub(crate) fn holds(self, at: Vec3) -> bool {
        world_core::map_grid::map_at(self.zone, at).is_some_and(|m| m.section == self.map)
    }
}
/// The ground a map draws at `xz`: the highest under `probe`, on `section`
/// where the zone has several maps.
pub(crate) fn drawn_ground(
    world: &world_core::collision::CollisionWorld,
    section: Option<Section>,
    xz: Vec2,
    probe: f32,
) -> Option<f32> {
    match section {
        Some(s) => world_core::map_grid::floor_on(world, s.zone, s.map, xz, probe),
        None => world.ground(xz, probe).map(|hit| hit.height),
    }
}
/// The extent of the walkable ground of one map of a zone.
fn section_bounds(
    world: &world_core::collision::CollisionWorld,
    section: Section,
) -> Option<(Vec2, Vec2)> {
    const ACROSS: usize = 128;
    let map = world_core::map_grid::maps(section.zone)
        .iter()
        .find(|m| m.section == section.map)?;
    let (centre, span) = map.grid.frame();
    let cell = span / ACROSS as f32;
    let mut found: Option<(Vec2, Vec2)> = None;
    for i in 0..ACROSS * ACROSS {
        let at = Vec2::new((i % ACROSS) as f32 + 0.5, (i / ACROSS) as f32 + 0.5) * cell;
        let at = centre - Vec2::splat(span / 2.) + at;
        if drawn_ground(world, Some(section), at, f32::INFINITY).is_some() {
            let (lo, hi) = found.unwrap_or((at, at));
            found = Some((lo.min(at), hi.max(at)));
        }
    }
    found.map(|(lo, hi)| (lo - cell / 2., hi + cell / 2.))
}
/// The map's lines on a round map showing `view` around `player`.
fn grid(view: View, player: Vec3, map: world_core::map_grid::Grid) -> ui::modern::MapGrid {
    let (centre, span) = map.frame();
    let squares = world_core::map_grid::SQUARES as u32;
    ui::modern::MapGrid {
        middle: view.project(player, Vec3::new(centre.x, player.y, centre.y)),
        step: span / squares as f32 / (view.span() / 2.),
        squares,
    }
}

/// A mark at `(x, y)`: dropped beyond the rim unless `pin` (the objective,
/// an exit), which is then held on the rim in its direction.
pub(crate) fn rim(x: f32, y: f32, pin: bool) -> Option<(f32, f32)> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let length = (x * x + y * y).sqrt();
    if length > 0.97 && !pin {
        return None;
    }
    let scale = if length > 0.97 { 0.97 / length } else { 1. };
    Some((x * scale, y * scale))
}

/// ENGINE-AUTHORED: the colour of a party member's mark (a light blue,
/// apart from the foes' red and the residents' green).
pub(crate) const PARTY_MARK: [u8; 3] = [110, 178, 255];

/// The marks of the party's members standing at `places`: on the map only
/// (a member beyond the rim is not pinned to it).
pub(crate) fn party_marks(
    places: impl IntoIterator<Item = Vec3>,
    player: Vec3,
    view: View,
    turn: f32,
) -> Vec<ui::modern::MapMark> {
    places
        .into_iter()
        .filter(|at| at.is_finite())
        .filter_map(|at| {
            let (x, y) = ui::modern::turned(turn, view.project(player, at));
            let (x, y) = rim(x, y, false)?;
            Some(ui::modern::MapMark {
                x,
                y,
                color: PARTY_MARK,
                target: false,
                exit: false,
            })
        })
        .collect()
}

/// An area as the level cache knows it: its ordinal and actor count.
type LevelsKey = (u16, usize);
/// A world as the extent cache knows it: its triangle count and the map.
type BoundsKey = (usize, Option<Section>);

#[derive(Default)]
pub struct MinimapCache {
    /// The cached sample's centre cell, floor height and (re896) the view
    /// it was sampled for.
    centre: Option<(i32, i32, i32)>,
    view: Option<View>,
    /// Per cell: the ground height, or `None`.
    heights: Vec<Option<f32>>,
    shown: Option<Shown>,
    /// The map of the zone it was sampled for.
    section: Option<Section>,
    /// re896: the walkable ground's extent, found once per world (for the
    /// triangle count and the map it was found for).
    bounds_of: Option<(BoundsKey, Option<(Vec2, Vec2)>)>,
    /// The monsters' level range of the area shown, found once per area
    /// (its ordinal and actor count).
    levels_of: Option<(LevelsKey, Option<(u8, u8)>)>,
    pub samples: u64,
}

impl MinimapCache {
    /// The level range of the ordinary monsters of the area the player is
    /// in ([`world_core::enemies::area_levels`]).
    pub fn levels(&mut self, state: &PlayState) -> Option<(u8, u8)> {
        let area = state.area.as_ref()?;
        let key = (area.binding().area_ordinal, area.actors().len());
        match self.levels_of {
            Some((k, levels)) if k == key => levels,
            _ => {
                let levels = world_core::enemies::area_levels(area);
                self.levels_of = Some((key, levels));
                levels
            }
        }
    }
    fn sample(
        &mut self,
        world: &world_core::collision::CollisionWorld,
        centre: (i32, i32, i32),
        view: View,
        section: Option<Section>,
    ) {
        let cell = view.cell();
        let (n, probe) = match view {
            View::Around(_) => (CACHE, centre.2 as f32 + 12.),
            // The whole area at once: every floor's top surface.
            View::Area(..) => (CELLS, f32::INFINITY),
        };
        let half = n as i32 / 2;
        self.heights = (0..n * n)
            .map(|i| {
                let x = ((centre.0 - half + (i % n) as i32) as f32 + 0.5) * cell;
                // Row 0 is north (+z).
                let z = ((centre.1 + half - (i / n) as i32) as f32 - 0.5) * cell;
                drawn_ground(world, section, Vec2::new(x, z), probe)
            })
            .collect();
        self.centre = Some(centre);
        self.view = Some(view);
        self.section = section;
        self.shown = None;
        self.samples += 1;
    }

    /// The shown raster around `at` (a cell), from the cache.
    fn raster(&mut self, at: (i32, i32), floor: f32) -> Arc<Vec<u8>> {
        let (cx, cz, _) = self.centre.unwrap_or_default();
        let view = self.view.unwrap_or(View::Around(96.));
        // re896: the whole-area raster is shaded against the player's
        // floor band, so it is cut again only when that band changes.
        let band = (floor / 4.).floor() as i32;
        let key = (at.0, at.1, band);
        if let Some((shown, raster)) = &self.shown {
            if *shown == key {
                return raster.clone();
            }
        }
        let n = match view {
            View::Around(_) => CACHE,
            View::Area(..) => CELLS,
        } as i32;
        let half = n / 2;
        let shown_half = CELLS as i32 / 2;
        let height = |gx: i32, gz: i32| -> Option<f32> {
            // gx east, gz north, in cells.
            let col = gx - (cx - half);
            let row = (cz + half) - gz - 1;
            if col < 0 || row < 0 || col >= n || row >= n {
                return None;
            }
            self.heights[row as usize * n as usize + col as usize]
        };
        // A wall or ledge: a height step too tall to walk between
        // neighbouring cells (scaled with the cell at the wider ranges).
        let steep_step = 1.6 * view.cell().max(1.);
        let mut rgba = Vec::with_capacity(CELLS * CELLS * 4);
        for row in 0..CELLS as i32 {
            for col in 0..CELLS as i32 {
                let gx = at.0 - shown_half + col;
                let gz = at.1 + shown_half - row - 1;
                let Some(h) = height(gx, gz) else {
                    rgba.extend([0, 0, 0, 0]);
                    continue;
                };
                let steep = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .into_iter()
                    .any(|(dx, dz)| {
                        height(gx + dx, gz + dz).is_none_or(|n| (n - h).abs() > steep_step)
                    });
                if steep {
                    rgba.extend([40, 30, 20, 230]);
                    continue;
                }
                let v = (150. + (h - floor).clamp(-12., 12.) * 7.) as u8;
                rgba.extend([v, v, v, 255]);
            }
        }
        let raster = Arc::new(rgba);
        self.shown = Some((key, raster.clone()));
        raster
    }

    /// re896: the view for `range` in this world.
    pub(crate) fn view(&mut self, state: &PlayState, range: MinimapRange) -> View {
        View::of(range, self.bounds(state))
    }
    fn bounds(&mut self, state: &PlayState) -> Option<(Vec2, Vec2)> {
        let world = &state.collision;
        let key = (world.triangle_count(), section_here(state));
        if self.bounds_of.is_none_or(|(of, _)| of != key) {
            let bounds = key
                .1
                .and_then(|section| section_bounds(world, section))
                .or_else(|| world.walkable_bounds());
            self.bounds_of = Some((key, bounds));
        }
        self.bounds_of.and_then(|(_, b)| b)
    }
    /// The original map's square the player stands in ("H-8"; "Map 5 H-8"
    /// in a zone of several maps).
    pub fn square(&self, state: &PlayState) -> Option<String> {
        let zone = world_core::quest_guide::here(state)?;
        let map = world_core::map_grid::map_at(zone, state.player.position)?;
        let square = map.grid.square(state.player.position);
        if world_core::map_grid::maps(zone).len() < 2 {
            return square;
        }
        let number = map.number;
        Some(square.map_or_else(
            || format!("Map {number}"),
            |square| format!("Map {number} {square}"),
        ))
    }

    /// The round map for this frame at `range` (re896), with the area's
    /// exits. `selected` is the Classic map's chosen exit: it is the one
    /// held on the rim when off the map, and the others are drawn dimmer.
    /// Without one (Modern) the nearest exit is held on the rim.
    pub fn minimap(
        &mut self,
        state: &PlayState,
        (range, rotation): (MinimapRange, MinimapRotation),
        exits: &[crate::local_map::Exit],
        selected: Option<usize>,
    ) -> ui::modern::Minimap {
        let p = state.player.position;
        let view = self.view(state, range);
        // The whole-area view is a map of the area, kept north up like a
        // world map: only the round map around the player turns.
        let turn = match view {
            View::Around(_) => bearing(state, rotation),
            View::Area(..) => 0.,
        };
        let cell = view.cell();
        let section = section_here(state);
        let (rgba, player) = match view {
            View::Around(_) => {
                let want = ((p.x / cell).floor() as i32, (p.z / cell).floor() as i32);
                let resample = self.view != Some(view)
                    || self.section != section
                    || self.centre.is_none_or(|(x, z, y)| {
                        (want.0 - x).abs() > CELLS as i32 / 2
                            || (want.1 - z).abs() > CELLS as i32 / 2
                            || (p.y - y as f32).abs() > 12.
                    });
                if resample {
                    let centre = (want.0, want.1, p.y.floor() as i32);
                    self.sample(&state.collision, centre, view, section);
                }
                (self.raster(want, p.y), None)
            }
            View::Area(c, _) => {
                let at = ((c.x / cell).round() as i32, (c.y / cell).round() as i32);
                if self.view != Some(view) || self.section != section {
                    self.sample(&state.collision, (at.0, at.1, 0), view, section);
                }
                let (x, y) = ui::modern::turned(turn, view.project(p, p));
                (
                    self.raster(at, p.y),
                    Some((x.clamp(-1., 1.), y.clamp(-1., 1.))),
                )
            }
        };
        let mut marks = Vec::new();
        // Exits on the map; of those beyond it only the nearest, pinned to
        // the rim in its direction (the Classic map's selected exit).
        let nearest = exits
            .iter()
            .filter(|e| e.position.is_finite())
            .min_by(|a, b| {
                a.position
                    .xz()
                    .distance_squared(p.xz())
                    .total_cmp(&b.position.xz().distance_squared(p.xz()))
            })
            .map(|e| e.position);
        for (index, exit) in exits.iter().enumerate() {
            let (x, y) = ui::modern::turned(turn, view.project(p, exit.position));
            // The way out the quest tracker names is the gold mark, held on
            // the rim as an objective is.
            let way = state.guide_exit(exit.position);
            let pin = way
                || match selected {
                    Some(chosen) => chosen == index,
                    None => Some(exit.position) == nearest,
                };
            if let Some((x, y)) = rim(x, y, pin) {
                marks.push(ui::modern::MapMark {
                    x,
                    y,
                    color: if selected.is_some_and(|chosen| chosen != index) {
                        [153, 105, 190]
                    } else {
                        [204, 145, 255]
                    },
                    target: way,
                    exit: !way,
                });
            }
        }
        for npc in &state.npcs {
            if !state.npc_visible(npc.id) || !npc.position.is_finite() {
                continue;
            }
            let (x, y) = ui::modern::turned(turn, view.project(p, npc.position));
            let (colour, target) = crate::local_map::npc_marker(state, npc.id);
            let target = target || state.guide_marks(npc.id);
            // Those on another map of the zone are not on this one.
            if !target && section.is_some_and(|s| !s.holds(npc.position)) {
                continue;
            }
            // An objective beyond the edge stays pinned to the rim.
            let Some((x, y)) = rim(x, y, target) else {
                continue;
            };
            marks.push(ui::modern::MapMark {
                x,
                y,
                color: [colour[0], colour[1], colour[2]],
                target,
                exit: false,
            });
        }
        // The party's members where they stand, as the original's map
        // shows its party (its server sends their places while the map is
        // open; here the host's party state already holds them).
        if state.party_battle.used() {
            let party = state.career.party();
            let places = world_core::party::Member::ALL
                .into_iter()
                .filter(|m| party.is_active(*m))
                .map(|m| state.party_battle.actor(m))
                .filter(|a| a.placed)
                .map(|a| a.position);
            marks.extend(party_marks(places, p, view, turn));
        }
        let square = self.square(state);
        let grid = squares_here(state).map(|map| grid(view, p, map));
        let range = match self.levels(state) {
            Some(levels) => format!("{} · {}", view.label(), levels_label(levels)),
            None => view.label(),
        };
        ui::modern::Minimap {
            size: CELLS as u32,
            rgba,
            heading: state.player.heading - turn,
            marks,
            player,
            // The square, the range, and the levels of what roams here.
            range: match square {
                Some(square) => format!("{square} · {range}"),
                None => range,
            },
            grid,
            rotation: turn,
            cone: (rotation == MinimapRotation::Camera).then(|| bearing(state, rotation) - turn),
        }
    }
}

/// The bearing a turned map puts at the top, radians clockwise from north:
/// 0 (north up), where the camera looks (the eye stands at `yaw` from the
/// player, so it looks the other way) or where the character faces.
pub(crate) fn bearing(state: &PlayState, rotation: MinimapRotation) -> f32 {
    let bearing = match rotation {
        MinimapRotation::North => 0.,
        MinimapRotation::Camera => state.yaw + std::f32::consts::PI,
        MinimapRotation::Facing => state.player.heading,
    };
    if bearing.is_finite() {
        // Whole half degrees, so a map redrawn on change (the Classic one)
        // is not redrawn for a turn too small to see.
        let step = std::f32::consts::PI / 360.;
        ((bearing / step).round() * step).rem_euclid(std::f32::consts::TAU)
    } else {
        0.
    }
}

/// The Modern state for this frame.
pub struct Inputs<'a> {
    pub scale: f32,
    pub area: &'a str,
    pub weather: Option<&'a str>,
    /// re834: the window target under the pointer (last frame's hits).
    pub hover: Option<ui::game::Hit>,
    /// re843: the player's HUD layout and the editor's overlay.
    pub layout: ui::placement::Layout,
    pub edit: Option<ui::placement::EditOverlay>,
    /// re844: the Modern log's most rows and the rows open now.
    pub log_rows: Option<(usize, usize)>,
    /// re896: the map range and the area's exits; the map's rotation.
    pub map_range: MinimapRange,
    pub map_rotation: MinimapRotation,
    pub exits: &'a [crate::local_map::Exit],
}
pub fn state(
    play: &PlayState,
    map: &mut MinimapCache,
    inputs: Inputs<'_>,
) -> ui::modern::ModernState {
    let (hotbar, hotbar_hint) = play.modern_hotbar();
    ui::modern::ModernState {
        scale: inputs.scale,
        clock: Some(viewer::modern_ui::clock(play.clock, inputs.weather)),
        area: inputs.area.to_string(),
        minimap: Some(map.minimap(
            play,
            (inputs.map_range, inputs.map_rotation),
            inputs.exits,
            None,
        )),
        hotbar,
        hotbar_hint,
        hotbar_set: play.hotbar_set(),
        hotbar_sets: crate::play::HOTBAR_SETS,
        hotbar_locked: play.hotbar_locked(),
        list_recasts: play.modern_list_recasts(),
        status_lines: play.modern_status_lines(),
        hover: inputs.hover,
        layout: inputs.layout,
        edit: inputs.edit,
        log_rows: inputs.log_rows,
        chat: play.chat_box(),
        macros: None,
        countdown: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// re896: the round map's world-to-map transform at every range: a
    /// point a quarter span east lands half way to the rim, north is up,
    /// plain marks past the rim are dropped and pinned ones (the objective,
    /// exits) are held on it in their direction.
    #[test]
    fn round_map_transform_matches_every_range() {
        let bounds = Some((Vec2::new(-300., -120.), Vec2::new(500., 260.)));
        let player = Vec3::new(10., 3., -20.);
        for range in MinimapRange::STEPS {
            let view = View::of(range, bounds);
            let span = view.span();
            let centre = match view {
                View::Around(s) => {
                    assert_eq!(Some(s), range.metres(true));
                    assert_eq!(view.label(), format!("{} m", s as u32));
                    player
                }
                View::Area(c, _) => {
                    assert_eq!(range, MinimapRange::Area);
                    assert!(view.label().starts_with("Area "));
                    Vec3::new(c.x, 0., c.y)
                }
            };
            let east = view.project(player, centre + Vec3::X * span / 4.);
            assert!(
                (east.0 - 0.5).abs() < 1e-5 && east.1.abs() < 1e-5,
                "{range:?} {east:?}"
            );
            let north = view.project(player, centre + Vec3::Z * span / 4.);
            assert!((north.1 + 0.5).abs() < 1e-5, "{range:?}: north is up");
            let far = view.project(player, centre - Vec3::Z * span * 3.);
            assert_eq!(rim(far.0, far.1, false), None);
            let (x, y) = rim(far.0, far.1, true).unwrap();
            assert!(
                x.abs() < 1e-5 && (y - 0.97).abs() < 1e-5,
                "{range:?}: pinned south"
            );
            assert_eq!(rim(0.2, -0.3, false), Some((0.2, -0.3)));
        }
        // The whole area: every corner of its ground fits in the circle.
        let view = View::of(MinimapRange::Area, bounds);
        for corner in [(-300., -120.), (500., -120.), (-300., 260.), (500., 260.)] {
            let (x, y) = view.project(player, Vec3::new(corner.0, 0., corner.1));
            assert!((x * x + y * y).sqrt() < 0.97, "{corner:?}");
        }
        // No walkable ground: the widest range instead of the area.
        assert_eq!(View::of(MinimapRange::Area, None), View::Around(256.));
        assert_eq!(View::of(MinimapRange::Default, None), View::Around(96.));
        assert_eq!(rim(f32::NAN, 0., true), None);
    }

    /// The party's members show on the map where they stand, in their own
    /// colour; one beyond the rim or with no place is left off.
    #[test]
    fn party_members_are_marked_on_the_map() {
        let player = Vec3::new(10., 0., -20.);
        let view = View::Around(96.);
        let near = player + Vec3::X * 24.;
        let far = player + Vec3::Z * 500.;
        let marks = party_marks([near, far, Vec3::NAN], player, view, 0.);
        assert_eq!(marks.len(), 1);
        let m = &marks[0];
        assert!((m.x - 0.5).abs() < 1e-5 && m.y.abs() < 1e-5, "{m:?}");
        assert_eq!(m.color, PARTY_MARK);
        assert!(!m.target && !m.exit);
        // A turned map turns the members' marks with it.
        let turned = party_marks([near], player, view, std::f32::consts::FRAC_PI_2);
        let expect = ui::modern::turned(std::f32::consts::FRAC_PI_2, (0.5, 0.));
        assert!((turned[0].x - expect.0).abs() < 1e-5 && (turned[0].y - expect.1).abs() < 1e-5);
    }

    /// re896: each range samples the ground once at its own cell size and
    /// keeps the raster's size; the whole area is one sample.
    #[test]
    fn every_range_samples_once_at_its_cell_size() {
        let world = world_core::collision::CollisionWorld::new([
            [[-100., 0., -100.], [-100., 0., 100.], [100., 0., -100.]],
            [[100., 0., -100.], [-100., 0., 100.], [100., 0., 100.]],
        ]);
        assert_eq!(
            world.walkable_bounds(),
            Some((Vec2::splat(-100.), Vec2::splat(100.)))
        );
        let mut cache = MinimapCache::default();
        for (i, range) in MinimapRange::STEPS.into_iter().enumerate() {
            let view = View::of(range, world.walkable_bounds());
            let centre = match view {
                View::Around(_) => (0, 0, 0),
                View::Area(c, _) => (
                    (c.x / view.cell()).round() as i32,
                    (c.y / view.cell()).round() as i32,
                    0,
                ),
            };
            cache.sample(&world, centre, view, None);
            assert_eq!(cache.samples, i as u64 + 1);
            let raster = cache.raster((centre.0, centre.1), 0.);
            assert_eq!(raster.len(), CELLS * CELLS * 4);
            // The middle of the floor is ground (opaque) at every range.
            let mid = (CELLS / 2 * CELLS + CELLS / 2) * 4;
            assert_eq!(raster[mid + 3], 255, "{range:?}");
        }
    }

    /// The round map's lines are the original map's squares: 40 metres in
    /// Bastok Markets, and the crossing of their middle lies where they do.
    #[test]
    fn the_round_maps_grid_is_the_original_maps() {
        let cleades = Vec3::new(-361.9, 0., -169.1);
        let map = world_core::map_grid::grid(235, cleades).unwrap();
        assert_eq!(map.square(cleades).as_deref(), Some("D-11"));
        let (centre, span) = map.frame();
        let player = Vec3::new(centre.x, 5., centre.y);
        let around = grid(View::Around(64.), player, map);
        assert_eq!(around.middle, (0., 0.));
        assert_eq!(around.step, 40. / 32.);
        let whole = grid(View::Area(centre, span), Vec3::ZERO, map);
        assert_eq!((whole.middle, whole.step), ((0., 0.), 2. / 16.));
    }
}
