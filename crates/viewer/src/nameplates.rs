//! Cached small world labels; camera motion changes GPU placement, not text pixels.
//!
//! In gameplay presentation the labels follow the original name pass: the
//! anchor sits 1.3 x body height above the feet (0.5 x while resting), the
//! glyphs keep full size to about 5.4 units and then shrink as
//! 0.05 + 5.12 / distance, the colour comes from the owned `menu ncol` sheet
//! by actor kind (`FFXI_UI_NAMECOL`, else the same values written below), and
//! the current target's name pulses between 50 % and 100 % alpha. The
//! owned target cursor and the optional damage numbers ([`marks`]) are drawn
//! over the labels.
use crate::play::PlayState;
use glam::{Mat4, Vec3};
use renderer::overlay::OverlayRenderer;
use std::sync::{Arc, OnceLock};

mod marks;

/// The label id of the player's own name.
const OWN: u32 = 0xffff_fffe;
/// The label ids of the area's exits, and how many are named at once.
const FIRST_EXIT: u32 = 0xffff_fe00;
const EXITS: usize = 8;
/// The original anchor: body height multiples above the feet.
pub const ANCHOR: f32 = 1.3;
pub const ANCHOR_RESTING: f32 = 0.5;
/// re760: labelled body heights: the area's actors plus the party
/// companions (ids from 0xfff00000) beside them. The bound was the area's
/// 128 actors alone, so an area at that bound (Aht Urhgan Whitegate with its
/// residents) failed to load once a companion was placed.
const LABEL_BOUND: usize = world_core::area::MAX_ACTORS + world_core::party::Member::ALL.len();

/// Whether a body height may be labelled: finite, 0.2 to 32, and either an
/// id already labelled or room under [`LABEL_BOUND`].
fn label_admits(labelled: usize, known: bool, height: f32) -> bool {
    height.is_finite() && (0.2..=32.).contains(&height) && (known || labelled < LABEL_BOUND)
}

fn note_height(heights: &mut std::collections::BTreeMap<u32, f32>, id: u32, height: f32) {
    if label_admits(heights.len(), heights.contains_key(&id), height) {
        heights.insert(id, height);
    } else {
        heights.remove(&id);
        log::debug!("actor {id:#010x} (height {height}): the ordinary label height");
    }
}

/// Name colour classes and their `menu ncol` indices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pc = 0,
    Party = 1,
    Npc = 4,
    Mob = 5,
    Claimed = 6,
    /// Claimed outside the party; offline play has no other claimers yet.
    #[allow(dead_code)]
    ClaimedOther = 7,
    Dead = 9,
}
impl Kind {
    /// `menu ncol` RGBA (0x80 = 1.0) when no cache is supplied.
    fn fallback(self) -> [u8; 4] {
        match self {
            Self::Pc => [0x7f, 0x7f, 0x7f, 0x7f],
            Self::Party => [0x60, 0x7f, 0x7f, 0x7f],
            Self::Npc => [0x60, 0x7f, 0x60, 0x7f],
            Self::Mob => [0x7f, 0x7f, 0x60, 0x7f],
            Self::Claimed => [0x7f, 0x40, 0x40, 0x7f],
            Self::ClaimedOther => [0x7f, 0x40, 0x7f, 0x7f],
            Self::Dead => [0x40, 0x40, 0x40, 0x7f],
        }
    }
    /// 8-bit RGBA from the owned sheet, or the fallback.
    pub fn rgba(self, colours: Option<&asset_cache::ui_combat::NameColours>) -> [u8; 4] {
        colours
            .and_then(|c| c.name_rgba(self as usize))
            .unwrap_or_else(|| self.fallback().map(asset_cache::ui_combat::full))
    }
}

static COLOURS: OnceLock<Option<Arc<asset_cache::ui_combat::NameColours>>> = OnceLock::new();
fn colours() -> Option<&'static asset_cache::ui_combat::NameColours> {
    COLOURS
        .get_or_init(|| {
            let path = std::env::var_os("FFXI_UI_NAMECOL")?;
            match asset_cache::ui_combat::read_colours(std::path::Path::new(&path)) {
                Ok(c) => {
                    log::info!("owned name colours loaded: {} entries", c.names.len());
                    Some(Arc::new(c))
                }
                Err(e) => {
                    log::error!("name colours: {e}; using the documented values");
                    None
                }
            }
        })
        .as_deref()
}

/// The owned `hpcol` colours as 8-bit RGB, when the cache is supplied.
pub fn hp_colours() -> Option<[[u8; 3]; 4]> {
    let c = colours()?;
    Some([0, 1, 2, 3].map(|i| {
        let v = c.hp[i].map(asset_cache::ui_combat::full);
        [v[0], v[1], v[2]]
    }))
}

/// The original size factor: full size up to about 5.4 units, then
/// 0.05 + 5.12 / distance.
pub fn size_factor(distance: f32) -> f32 {
    if !distance.is_finite() || distance <= 5.4 {
        1.
    } else {
        (0.05 + 5.12 / distance).clamp(0.05, 1.)
    }
}
/// Glyph height in physical pixels: an 8-texel line at screen width x
/// 0.002344 per texel, x the size factor, kept legible.
pub fn glyph_px(screen_width: u32, factor: f32) -> f32 {
    (0.75 * 8. * 0.002344 * screen_width as f32 * factor)
        .round()
        .clamp(8., 48.)
}
/// re910: the smallest name-plate line (physical pixels) on a screen
/// `screen_height` tall: 14 at 1080 rows (capitals 9 px, 11 with the
/// outline), in proportion above and below, never under 12. A far name
/// stops shrinking there (as FFXI's and FF14's plates stay readable) and
/// fades with distance instead ([`distance_fade`]); a near one is unchanged.
pub fn min_glyph_px(screen_height: u32) -> f32 {
    (14. * screen_height as f32 / 1080.).round().max(12.)
}
/// re910: the plate's line at `factor` on `screen`, at least
/// [`min_glyph_px`].
pub fn plate_px(screen: (u32, u32), factor: f32) -> f32 {
    glyph_px(screen.0, factor).max(min_glyph_px(screen.1))
}
/// re910: distance where far plates start to fade and where they are gone
/// (the labels' existing 80-unit reach).
const FADE_FROM: f32 = 50.;
const FADE_TO: f32 = 80.;
/// re910: a plate's opacity factor by its distance: whole to 50 units,
/// then fading to nothing at 80, where plates are no longer drawn.
pub fn distance_fade(distance: f32) -> f32 {
    if !distance.is_finite() {
        return 1.;
    }
    ((FADE_TO - distance) / (FADE_TO - FADE_FROM)).clamp(0., 1.)
}
/// ENGINE: the same for a monster that is neither the target nor in a fight
/// with the player (testers' reports: a room of giants and bats was hidden
/// behind its names). Whole to 10 units, half at about 23, gone at 45.
const IDLE_FADE: (f32, f32) = (10., 45.);
/// ENGINE: and its line goes on shrinking to this share of the smallest line
/// of the others ([`min_glyph_px`]): 10 pixels at 1080 rows.
const IDLE_LEAST: f32 = 0.7;
/// The opacity factor of an idle monster's plate by its distance.
pub fn idle_fade(distance: f32) -> f32 {
    if !distance.is_finite() {
        return 1.;
    }
    let (from, to) = IDLE_FADE;
    ((to - distance) / (to - from)).clamp(0., 1.).powf(1.5)
}
/// The line of an idle monster's plate at `factor` on `screen`.
pub fn idle_px(screen: (u32, u32), factor: f32) -> f32 {
    glyph_px(screen.0, factor).max((min_glyph_px(screen.1) * IDLE_LEAST).round())
}
/// The current-target pulse: alpha x (96 + 32 sin θ) / 128, θ = 16° per tick.
pub fn pulse(ticks: u64) -> f32 {
    let theta = ((ticks % 45) * 16) as f32;
    (96. + 32. * theta.to_radians().sin()) / 128.
}
struct Plate {
    id: u32,
    hud: ui::hud::ExplorationHud,
    overlay: OverlayRenderer,
    size: (u32, u32),
    visible: bool,
    origin: (f32, f32),
    /// re915: declutter priority (0 the target, 1 the own name, 2 the
    /// rest; then camera distance) and the transparent margin around the
    /// text in pixels.
    rank: (u8, f32),
    inset: f32,
}
impl Plate {
    fn centre(&self) -> (f32, f32) {
        (
            self.origin.0 + self.size.0 as f32 / 2.,
            self.origin.1 + self.size.1 as f32 / 2.,
        )
    }
}
#[derive(Clone, Copy)]
pub struct View {
    pub camera: (Mat4, Vec3),
    pub screen: (u32, u32),
    pub dpi: f32,
    pub playing: bool,
}
pub struct Nameplates {
    font: Vec<u8>,
    format: wgpu::TextureFormat,
    plates: Vec<Plate>,
    screen: (u32, u32),
    dpi: u32,
    rival_height: f32,
    actor_heights: std::collections::BTreeMap<u32, f32>,
    exits: Vec<world_core::interaction::Npc>,
    own_name: Option<String>,
    marks: marks::Marks,
    /// Actors whose overhead name the running event hid (op 0x92).
    event_hidden: std::collections::BTreeSet<u32>,
    /// re693 Settings: name plates drawn (they still pick when hidden).
    names_shown: bool,
    /// re895: the target cursor's glide between targets, on the play
    /// state's camera clock (the last reading kept here).
    glide: crate::play::target_view::Glide,
    glide_clock: f64,
}
/// Whether the running event hid this label (op 0x92,
/// SPEC-event-actor-flags): the event's player actor names the own label.
fn event_hidden(hidden: &std::collections::BTreeSet<u32>, id: u32) -> bool {
    hidden.contains(&id) || (id == OWN && hidden.contains(&formats::event::PLAYER_ACTOR))
}
impl Nameplates {
    pub fn new(font: Vec<u8>, format: wgpu::TextureFormat) -> Result<Self, String> {
        ui::hud::ExplorationHud::new(font.clone())?;
        Ok(Self {
            font,
            format,
            plates: Vec::new(),
            screen: (0, 0),
            dpi: 0,
            rival_height: 1.75,
            actor_heights: Default::default(),
            exits: Vec::new(),
            own_name: None,
            marks: marks::Marks::new(format),
            event_hidden: Default::default(),
            names_shown: true,
            glide: Default::default(),
            glide_clock: 0.,
        })
    }
    /// re693 Settings: whether name plates are drawn and whether damage
    /// numbers show (the default follows `FFXI_DAMAGE_NUMBERS`).
    pub fn set_presentation(&mut self, names: bool, numbers: viewer::settings::DamageNumbers) {
        self.names_shown = names;
        self.marks.set_numbers(numbers);
    }
    /// The character's own name, labelled in gameplay presentation.
    pub fn set_own_name(&mut self, name: Option<&str>) {
        if self.own_name.as_deref() != name {
            self.own_name = name.map(str::to_owned);
        }
    }
    /// The actors whose names the running event hides (empty without one).
    pub fn set_event_hidden(&mut self, ids: impl IntoIterator<Item = u32>) {
        self.event_hidden.clear();
        self.event_hidden.extend(ids);
    }
    pub fn set_creature_rival(&mut self) {
        self.rival_height = 2.95;
    }
    /// The label height of a drawn body. A body too flat, too tall or too
    /// many to measure (the Symphonic Curator's is a marker a few millimetres
    /// high) keeps the ordinary height: a name never stops an area loading.
    pub fn set_actor_height(&mut self, id: u32, height: f32) {
        note_height(&mut self.actor_heights, id, height);
    }
    /// re763: forget a body presentation let go (a streamed town
    /// resident): its height and its label.
    pub fn forget_actor(&mut self, id: u32) {
        self.actor_heights.remove(&id);
        self.plates.retain(|p| p.id != id);
    }
    /// The places beyond the area's exits, named over the lines across them.
    pub fn set_exits(&mut self, exits: &[(Vec3, String)]) {
        self.exits = exits
            .iter()
            .take(EXITS)
            .enumerate()
            .map(|(i, (position, name))| world_core::interaction::Npc {
                id: FIRST_EXIT + i as u32,
                name: name.clone(),
                position: *position,
                pages: vec![],
            })
            .collect();
    }
    /// Body height (feet to top of the model).
    pub fn height(&self, id: u32) -> f32 {
        body_height(&self.actor_heights, self.rival_height, id)
    }
    /// Where a label sits: the original anchor in gameplay presentation,
    /// otherwise just above the model.
    fn anchor(&self, state: &PlayState, id: u32, position: Vec3) -> Vec3 {
        let body = self.height(id);
        position
            + Vec3::Y
                * if state.gameplay_presentation() {
                    ANCHOR * body
                } else {
                    body + 0.2
                }
    }
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        state: &PlayState,
        view: View,
    ) -> Result<(), String> {
        for plate in &mut self.plates {
            plate.visible = false;
        }
        let mut cursor = None;
        let mut cursor_lift = 0.;
        if !view.playing || view.screen.0 == 0 || view.screen.1 == 0 {
            return self.marks.update(
                device,
                queue,
                state,
                None,
                view.camera.0,
                view.screen,
                1.,
                None,
                None,
                &|_| None,
            );
        }
        let dpi = if view.dpi.is_finite() {
            view.dpi.clamp(0.5, 4.)
        } else {
            1.
        };
        self.screen = view.screen;
        self.dpi = dpi.to_bits();
        let companions = state
            .career
            .party()
            .members()
            .filter(|m| state.party_battle.used() && state.party_battle.actor(*m).placed)
            .map(|m| world_core::interaction::Npc {
                id: 0xfff00000 + u32::from(m as u8),
                name: world_core::party_battle::label(m).into(),
                // re895: drawn between host ticks like the body (re891).
                position: state.companion_drawn_position(m),
                pages: vec![],
            })
            .collect::<Vec<_>>();
        let game = state.gameplay_presentation();
        let own =
            self.own_name
                .as_ref()
                .filter(|_| game)
                .map(|name| world_core::interaction::Npc {
                    id: OWN,
                    name: name.clone(),
                    position: state.drawn_position(),
                    pages: vec![],
                });
        // re735: a targeted field door shows its owned name.
        let door = state
            .selected_target
            .and_then(|id| state.field_doors.door(id))
            .filter(|d| !state.npcs.iter().any(|n| n.id == d.id))
            .map(|d| world_core::interaction::Npc {
                id: d.id,
                name: d.name.clone(),
                // The name stands over the doorway's sill like a body's.
                position: d.sill(),
                pages: vec![],
            });
        for npc in state
            .npcs
            .iter()
            // re763: the area's roster holds every town resident; only
            // those with a body are labelled.
            .filter(|n| !crate::play::resident_far(state, n.id))
            .take(world_core::area::MAX_ACTORS)
            .chain(companions.iter())
            .chain(own.iter())
            .chain(door.iter())
            .chain(self.exits.iter())
        {
            let is_door = door.as_ref().is_some_and(|d| d.id == npc.id);
            if npc.id < 0xfff00000 && !is_door && !state.npc_visible(npc.id)
                || event_hidden(&self.event_hidden, npc.id)
                || crate::play::resident_far(state, npc.id)
            {
                continue;
            }
            let distance = state.player.position.distance(state.target_spot(npc));
            // re895: a world actor's label (and the target cursor over it)
            // rides its drawn position (re891), not the host's tick.
            let position = if npc.id < 0xfff00000 && !is_door && npc.id != OWN {
                state.npc_drawn_position(npc)
            } else {
                npc.position
            };
            // A mission door's actor is named at the door it is.
            let leaf = state.field_doors.door(npc.id);
            let position = if leaf.is_some() && !is_door {
                state.target_spot(npc)
            } else {
                position
            };
            let head = if npc.id == OWN {
                let scale = if state.health.resting.is_some() {
                    ANCHOR_RESTING
                } else {
                    ANCHOR
                };
                position + Vec3::Y * scale * state.model_height()
            } else {
                self.anchor(state, npc.id, position)
            };
            // The wall test is the dear one: only a name near enough and on
            // the screen comes to it (an area holds hundreds of monsters).
            if distance > 80. {
                continue;
            }
            // A monster the player has nothing to do with yet.
            let idle =
                game && state.selected_target != Some(npc.id) && kind(state, npc.id) == Kind::Mob;
            if idle && distance >= IDLE_FADE.1 {
                continue;
            }
            // The original skips anchors closer than about one unit (clip w < 1),
            // which also hides the own name in a first-person view.
            if project(view.camera.0, head, (1, 1), view.screen).is_none()
                || (game && (view.camera.0 * head.extend(1.)).w < 1.)
            {
                continue;
            }
            // The leaf the name stands in is no wall before it.
            let hidden = match leaf {
                Some(d) => !d.in_sight(&state.collision, view.camera.1),
                None => state.collision.segment_hit(view.camera.1, head).is_some(),
            };
            if hidden {
                continue;
            }
            let index = if let Some(index) = self.plates.iter().position(|p| p.id == npc.id) {
                index
            } else {
                if self.plates.len()
                    == world_core::area::MAX_ACTORS + world_core::party::MAX_MEMBERS + 1 + EXITS
                {
                    continue;
                }
                self.plates.push(Plate {
                    id: npc.id,
                    hud: ui::hud::ExplorationHud::new(self.font.clone())?,
                    overlay: OverlayRenderer::new(device, self.format),
                    size: (1, 1),
                    visible: false,
                    origin: (0., 0.),
                    rank: (2, 0.),
                    inset: 0.,
                });
                self.plates.len() - 1
            };
            let plate = &mut self.plates[index];
            let selected = state.selected_target == Some(npc.id);
            if selected && game {
                cursor = Some((npc.id, head));
            }
            plate.hud.set_nameplate_style(game, selected);
            plate
                .hud
                .set_nameplate_emblem(game && state.notorious(npc.id));
            plate.rank = (
                if selected {
                    0
                } else if npc.id == OWN {
                    1
                } else {
                    2
                },
                view.camera.1.distance(head),
            );
            plate.inset = 0.;
            let mut alpha = 1.;
            // Gameplay labels put the text baseline on the anchor: the label
            // panel's bottom margin and descent (15 of its 14 px glyph units)
            // hang below it.
            let mut lift = 0.;
            if game {
                let rgba = kind(state, npc.id).rgba(colours());
                let factor = size_factor(view.camera.1.distance(head));
                let (px, fade) = if idle {
                    (idle_px(view.screen, factor), idle_fade(distance))
                } else {
                    (plate_px(view.screen, factor), distance_fade(distance))
                };
                lift = 6. + 15. * px / 14.;
                // The label panel's margin (8 of its 14 px glyph units).
                plate.inset = 8. * px / 14.;
                if selected {
                    // re915: the cursor stands on the name's top (its
                    // ascent over the baseline on the anchor) instead of
                    // covering the letters.
                    cursor_lift = CURSOR_GAP * px;
                }
                plate
                    .hud
                    .set_nameplate_look(Some([rgba[0], rgba[1], rgba[2]]), Some(px));
                alpha = f32::from(rgba[3]) / 255. * fade;
                if selected {
                    alpha *= pulse(state.clock.ticks());
                }
            } else {
                plate.hud.set_nameplate_look(None, None);
            }
            plate.overlay.set_alpha(alpha);
            let lines = if game {
                vec![state.shown_name(npc)]
            } else {
                let mut lines = vec![format!(
                    "{}{} | {:.0}m",
                    if state.selected_target == Some(npc.id) {
                        "[Target] "
                    } else {
                        ""
                    },
                    npc.name,
                    distance
                )];
                if let Some(difficulty) = state.enemy_difficulty(npc.id) {
                    lines.push(difficulty.into());
                }
                if let Some(round) = &state.practice {
                    if npc.id == round.opponent.npc_id()
                        && (round.active() || npc.id != world_core::rival::ID)
                    {
                        lines.push(format!(
                            "HP {}/{}",
                            state.shown_round_hp(round).1,
                            round.max_hp()
                        ));
                    }
                }
                if npc.id == world_core::rival::ID && state.combat_target() != Some(npc.id) {
                    lines.push("Hostile | Aggro 5m".into());
                }
                lines
            };
            let limit = if game {
                ((400. * dpi).ceil() as u32, (100. * dpi).ceil() as u32)
            } else {
                ((200. * dpi).ceil() as u32, (100. * dpi).ceil() as u32)
            };
            if let Some(canvas) = plate.hud.update_lines(
                lines,
                (limit.0.min(view.screen.0), limit.1.min(view.screen.1)),
                dpi,
            ) {
                plate.overlay.upload(
                    device,
                    queue,
                    (canvas.width, canvas.height),
                    &canvas.pixels,
                )?;
                plate.size = (canvas.width, canvas.height);
            }
            if let Some(mut origin) = project(view.camera.0, head, plate.size, view.screen) {
                origin.1 = (origin.1 + lift).min(view.screen.1.saturating_sub(plate.size.1) as f32);
                plate.overlay.set_origin(origin)?;
                plate.origin = origin;
                plate.visible = true;
            }
        }
        self.declutter()?;
        self.marks.set_cursor_lift(cursor_lift);
        // The original cursor and numbers are menu art: one menu unit is a
        // pixel at the HUD's scale (dpi, at most 640 x 480 units on screen).
        let ui_scale = dpi
            .min(view.screen.0 as f32 / 640.)
            .min(view.screen.1 as f32 / 480.);
        // Stage S3j: the sub-target cursor sits on the chosen candidate's
        // name anchor, tinted by the spell's range.
        let sub = state.sub_target_mark().filter(|_| game).map(|m| {
            let head = match m.candidate {
                crate::play::SubCandidate::Own => {
                    let scale = if state.health.resting.is_some() {
                        ANCHOR_RESTING
                    } else {
                        ANCHOR
                    };
                    m.position + Vec3::Y * scale * state.model_height()
                }
                crate::play::SubCandidate::Member(member) => {
                    self.anchor(state, 0xfff00000 + u32::from(member as u8), m.position)
                }
                crate::play::SubCandidate::Npc(id) => self.anchor(state, id, m.position),
            };
            (head, marks::sub_target_colour(m.distance, m.range))
        });
        // re895: the cursor glides from the old target to a new one.
        let clock = state.view_clock();
        let dt = (clock - self.glide_clock).clamp(0., 0.1) as f32;
        self.glide_clock = clock;
        let cursor = self.glide.step(cursor, dt);
        let (heights, rival) = (&self.actor_heights, self.rival_height);
        let own = state.model_height();
        let eye = view.camera.1;
        let anchor = |over: marks::Over| {
            match over {
                marks::Over::Player => Some(state.drawn_position() + Vec3::Y * NUMBER_HEIGHT * own),
                marks::Over::Actor(id) => state
                    .npcs
                    .iter()
                    .find(|n| n.id == id && state.npc_visible(id))
                    .map(|n| {
                        state.npc_drawn_position(n)
                            + Vec3::Y * NUMBER_HEIGHT * body_height(heights, rival, id)
                    }),
            }
            .map(|point| (point, size_factor(eye.distance(point))))
        };
        self.marks.update(
            device,
            queue,
            state,
            colours().filter(|_| state.gameplay_presentation()),
            view.camera.0,
            view.screen,
            ui_scale,
            cursor,
            sub,
            &anchor,
        )
    }
    /// re915: plates of different actors at nearly the same screen spot
    /// (a camp's monsters far off) drew over one another illegibly
    /// ("Gnarled GargouilleGnarled Gargouille"). In priority order (the
    /// target, the own name, then nearest first) each plate whose text
    /// overlaps one already placed is stacked just above it; one that
    /// still overlaps after [`STACK_TRIES`] moves, or would leave the
    /// screen's top, is hidden this frame.
    fn declutter(&mut self) -> Result<(), String> {
        let mut order: Vec<usize> = (0..self.plates.len())
            .filter(|&i| self.plates[i].visible)
            .collect();
        order.sort_by(|&a, &b| {
            let (a, b) = (self.plates[a].rank, self.plates[b].rank);
            a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
        });
        let boxes: Vec<TextBox> = order
            .iter()
            .map(|&i| {
                let p = &self.plates[i];
                text_box(p.origin, p.size, p.inset)
            })
            .collect();
        for (&i, shift) in order.iter().zip(stack(&boxes)) {
            let plate = &mut self.plates[i];
            match shift {
                None => plate.visible = false,
                Some(dy) if dy != 0. => {
                    plate.origin.1 += dy;
                    plate.overlay.set_origin(plate.origin)?;
                }
                Some(_) => {}
            }
        }
        Ok(())
    }
    #[cfg(test)]
    pub fn overlays(&self) -> Vec<&OverlayRenderer> {
        self.overlays_clear_of(&|_| false)
    }
    /// re828: [`Self::overlays`] less every name plate whose label centre
    /// lies under a HUD window or panel (`covered`, screen pixels): the
    /// client draws its menus over the world's names, and the translucent
    /// window bodies let a plate drawn under them show through.
    pub fn overlays_clear_of(&self, covered: &dyn Fn((f32, f32)) -> bool) -> Vec<&OverlayRenderer> {
        self.plates
            .iter()
            .filter(|p| p.visible && self.names_shown && !covered(p.centre()))
            .map(|p| &p.overlay)
            .chain(self.marks.overlays())
            .collect()
    }
    /// Reverse draw order gives overlapping labels the same selection priority
    /// as their visible pixels. Reproject and recheck occlusion against live state.
    pub fn pick(&self, state: &PlayState, view: View, point: (f32, f32)) -> Option<u32> {
        let dpi = if view.dpi.is_finite() {
            view.dpi.clamp(0.5, 4.)
        } else {
            1.
        };
        if !view.playing || view.screen != self.screen || dpi.to_bits() != self.dpi {
            return None;
        }
        self.plates
            .iter()
            .rev()
            .filter(|p| p.visible)
            .find_map(|plate| {
                let npc = state.npcs.iter().find(|n| n.id == plate.id)?;
                // re895: where the label was drawn (the drawn position).
                let head = self.anchor(state, npc.id, state.npc_drawn_position(npc));
                if !state.npc_visible(npc.id)
                    || crate::play::resident_far(state, npc.id)
                    || npc.position.distance(state.player.position) > 80.
                    || state.collision.segment_hit(view.camera.1, head).is_some()
                {
                    return None;
                }
                project(view.camera.0, head, plate.size, view.screen)?;
                // Select the pixels actually drawn, even if a command updated
                // the host snapshot before the next redraw.
                hit_panel(point, plate.origin, plate.size).then_some(npc.id)
            })
    }
    /// The actor whose body lies under `point`, or closest beside it within
    /// a few pixels, as drawn: the nearest to the eye of those it is on.
    pub fn pick_body(&self, state: &PlayState, view: View, point: (f32, f32)) -> Option<u32> {
        if !view.playing || view.screen != self.screen {
            return None;
        }
        let dpi = if view.dpi.is_finite() {
            view.dpi.clamp(0.5, 4.)
        } else {
            1.
        };
        let eye = view.camera.1;
        state
            .npcs
            .iter()
            .filter(|n| {
                state.npc_visible(n.id)
                    && !crate::play::resident_far(state, n.id)
                    && !event_hidden(&self.event_hidden, n.id)
                    && n.position.distance(state.player.position)
                        <= world_core::authority::TARGET_RANGE
            })
            .filter_map(|n| {
                let feet = state.npc_drawn_position(n);
                let height = self.height(n.id);
                let size = body_box(view, feet, height, dpi)?;
                let miss = size.miss(point)?;
                let middle = feet + Vec3::Y * height * 0.6;
                state
                    .collision
                    .segment_hit(eye, middle)
                    .is_none()
                    .then_some((miss, eye.distance(middle), n.id))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)))
            .map(|(_, _, id)| id)
    }
    /// Diagnostic coordinate inside a currently drawn label, for native input checks.
    pub fn input_point(&self, state: &PlayState, view: View, id: u32) -> Option<(f32, f32)> {
        let plate = self.plates.iter().find(|p| p.id == id && p.visible)?;
        let point = (
            plate.origin.0 + plate.size.0 as f32 * 0.75,
            plate.origin.1 + plate.size.1 as f32 * 0.5,
        );
        (self.pick(state, view, point) == Some(id)).then_some(point)
    }
}
/// Where a body stands on the screen, for a click on it.
#[derive(Clone, Copy, Debug)]
struct BodyBox {
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
    slack: f32,
}
/// ENGINE-AUTHORED: how far beside a body a click still takes it, and the
/// least a body measures for one, in pixels at 1x (a far or small monster is
/// a few pixels across).
const CLICK_SLACK: f32 = 14.;
const CLICK_LEAST: f32 = 22.;
/// How wide a body is taken to be against its height, each way from its
/// middle.
const CLICK_WIDTH: f32 = 0.38;

fn body_box(view: View, feet: Vec3, height: f32, dpi: f32) -> Option<BodyBox> {
    let spot = |p: Vec3| {
        let clip = view.camera.0 * p.extend(1.);
        (clip.is_finite() && clip.w >= 1.).then(|| {
            (
                (clip.x / clip.w + 1.) * 0.5 * view.screen.0 as f32,
                (1. - clip.y / clip.w) * 0.5 * view.screen.1 as f32,
            )
        })
    };
    let (low, high) = (spot(feet)?, spot(feet + Vec3::Y * height)?);
    let tall = (low.1 - high.1).abs();
    // A low, long body (a lizard, a crab) is wider than its height says.
    let half = (tall * CLICK_WIDTH.max(0.5 / height.max(0.2))).min(tall.max(120. * dpi));
    let half = half.max(CLICK_LEAST * dpi / 2.);
    let middle = ((low.0 + high.0) / 2., (low.1 + high.1) / 2.);
    let reach = (tall / 2.).max(CLICK_LEAST * dpi / 2.);
    Some(BodyBox {
        left: middle.0 - half,
        right: middle.0 + half,
        top: middle.1 - reach,
        bottom: middle.1 + reach,
        slack: CLICK_SLACK * dpi,
    })
}
impl BodyBox {
    /// How far `point` lies outside the body (0 on it), `None` past the
    /// slack.
    fn miss(self, point: (f32, f32)) -> Option<f32> {
        let out = |v: f32, low: f32, high: f32| (low - v).max(v - high).max(0.);
        let d = out(point.0, self.left, self.right).hypot(out(point.1, self.top, self.bottom));
        (d <= self.slack).then_some(d)
    }
}

/// Whether any part of an upright body of `height` at `feet` lies on the
/// screen this camera draws.
pub fn on_screen(view_projection: Mat4, feet: Vec3, height: f32) -> bool {
    [0.05, 0.5, 1.].iter().any(|part| {
        project_point(view_projection, feet + Vec3::Y * height * *part, (2, 2)).is_some()
    })
}

/// The nearest field door under `point`, as drawn: no wall stands before it.
pub fn pick_door(state: &PlayState, view: View, point: (f32, f32)) -> Option<u32> {
    if !view.playing || view.screen.0 == 0 || view.screen.1 == 0 {
        return None;
    }
    let (vp, eye) = view.camera;
    let ndc = Vec3::new(
        point.0 / view.screen.0 as f32 * 2. - 1.,
        1. - point.1 / view.screen.1 as f32 * 2.,
        0.5,
    );
    let way = (vp.inverse().project_point3(ndc) - eye).normalize_or_zero();
    if !way.is_finite() || way == Vec3::ZERO {
        return None;
    }
    let (far, id) = state
        .field_doors
        .doors()
        .iter()
        .filter(|d| d.centre.distance(state.player.position) <= 50.)
        .filter_map(|d| Some((d.ray(eye, way)?, d.id)))
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    // A door's own leaf may be part of the world's walls.
    state
        .collision
        .segment_hit(eye, eye + way * (far - 0.5).max(0.))
        .is_none()
        .then_some(id)
}
/// The floating numbers' anchor in body height multiples above the feet.
/// The original anchor joint is unknown (LIKELY the overhead point): the
/// original name anchor is used; the particles start below it.
const NUMBER_HEIGHT: f32 = ANCHOR;

fn body_height(heights: &std::collections::BTreeMap<u32, f32>, rival: f32, id: u32) -> f32 {
    heights
        .get(&id)
        .copied()
        .unwrap_or(if id == world_core::rival::ID {
            rival
        } else {
            1.75
        })
}

/// The screen pixel of a world point, or `None` behind the camera, closer
/// than one unit (clip w < 1) or off screen.
fn project_point(vp: Mat4, point: Vec3, screen: (u32, u32)) -> Option<(f32, f32)> {
    let clip = vp * point.extend(1.);
    if !clip.is_finite() || clip.w < 1. || screen.0 == 0 || screen.1 == 0 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    if !(-1. ..=1.).contains(&ndc.x)
        || !(-1. ..=1.).contains(&ndc.y)
        || !(0. ..=1.).contains(&ndc.z)
    {
        return None;
    }
    Some((
        (ndc.x + 1.) * 0.5 * screen.0 as f32,
        (1. - ndc.y) * 0.5 * screen.1 as f32,
    ))
}

/// The colour class of a labelled actor.
pub fn kind(state: &PlayState, id: u32) -> Kind {
    if id == OWN {
        return if state.health.hp == 0 {
            Kind::Dead
        } else {
            Kind::Pc
        };
    }
    if (FIRST_EXIT..FIRST_EXIT + EXITS as u32).contains(&id) {
        return Kind::Npc;
    }
    if id >= 0xfff00000 {
        return Kind::Party;
    }
    let hostile = id == world_core::rival::ID
        || state.area.as_ref().is_some_and(|a| {
            a.actor(id)
                .is_some_and(|a| a.role == world_core::area::Role::Hostile)
        });
    if !hostile {
        return Kind::Npc;
    }
    // Every fight here is the player's (or the party's): claimed shows red.
    match state.round_for_actor(id).map(|r| r.outcome) {
        Some(world_core::practice::Outcome::Active) => Kind::Claimed,
        Some(world_core::practice::Outcome::Won) => Kind::Dead,
        _ => Kind::Mob,
    }
}
fn hit_panel(point: (f32, f32), origin: (f32, f32), size: (u32, u32)) -> bool {
    point.0.is_finite()
        && point.1.is_finite()
        && point.0 >= origin.0
        && point.1 >= origin.1
        && point.0 < origin.0 + size.0 as f32
        && point.1 < origin.1 + size.1 as f32
}
fn project(vp: Mat4, head: Vec3, panel: (u32, u32), screen: (u32, u32)) -> Option<(f32, f32)> {
    if screen.0 == 0 || screen.1 == 0 || panel.0 > screen.0 || panel.1 > screen.1 {
        return None;
    }
    let clip = vp * head.extend(1.);
    if !clip.is_finite() || clip.w <= 0.001 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    if !(-1. ..=1.).contains(&ndc.x)
        || !(-1. ..=1.).contains(&ndc.y)
        || !(0. ..=1.).contains(&ndc.z)
    {
        return None;
    }
    let x = (ndc.x + 1.) * 0.5 * screen.0 as f32 - panel.0 as f32 * 0.5;
    let y = (1. - ndc.y) * 0.5 * screen.1 as f32 - panel.1 as f32 - 6.;
    Some((
        x.clamp(0., (screen.0 - panel.0) as f32),
        y.clamp(0., (screen.1 - panel.1) as f32),
    ))
}
/// re915: how far above the name's baseline (in glyph-size multiples) the
/// target cursor's bottom stands: the outline face's ascent and a pixel or
/// two of air.
const CURSOR_GAP: f32 = 1.;
/// re915: how many times a plate may be stacked above others.
const STACK_TRIES: usize = 3;
/// re915: pixels kept between stacked plates' text.
const STACK_GAP: f32 = 1.;
/// A plate's text extent on screen: left, top, right, bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
struct TextBox(f32, f32, f32, f32);
fn text_box(origin: (f32, f32), size: (u32, u32), inset: f32) -> TextBox {
    let inset = inset
        .max(0.)
        .min(size.0 as f32 / 2.)
        .min(size.1 as f32 / 2.);
    TextBox(
        origin.0 + inset,
        origin.1 + inset,
        origin.0 + size.0 as f32 - inset,
        origin.1 + size.1 as f32 - inset,
    )
}
fn overlaps(a: TextBox, b: TextBox) -> bool {
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}
/// re915: for boxes in priority order, each one's vertical shift (`None`:
/// hidden): a box overlapping a placed one moves up until its bottom is
/// [`STACK_GAP`] above the highest top it overlaps, at most
/// [`STACK_TRIES`] times, and never above the screen's top.
fn stack(boxes: &[TextBox]) -> Vec<Option<f32>> {
    let mut placed: Vec<TextBox> = Vec::with_capacity(boxes.len());
    boxes
        .iter()
        .map(|&b| {
            let mut dy = 0.;
            for _ in 0..=STACK_TRIES {
                let moved = TextBox(b.0, b.1 + dy, b.2, b.3 + dy);
                let Some(top) = placed
                    .iter()
                    .filter(|p| overlaps(moved, **p))
                    .map(|p| p.1)
                    .reduce(f32::min)
                else {
                    if moved.1 < 0. {
                        return None;
                    }
                    placed.push(moved);
                    return Some(dy);
                };
                dy -= moved.3 - top + STACK_GAP;
            }
            None
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlapping_plates_stack_above_nearer_ones_or_hide() {
        // Two far monsters' names at the same spot: the farther one
        // stands just above the nearer one.
        let near = TextBox(100., 100., 220., 114.);
        let far = TextBox(110., 102., 230., 116.);
        assert_eq!(stack(&[near, far]), vec![Some(0.), Some(-17.)]);
        // Clear plates do not move.
        let aside = TextBox(300., 100., 400., 114.);
        assert_eq!(stack(&[near, aside]), vec![Some(0.), Some(0.)]);
        // A pile deeper than the tries hides the rest.
        let pile = vec![near; 6];
        let shifts = stack(&pile);
        assert_eq!(
            &shifts[..4],
            &[Some(0.), Some(-15.), Some(-30.), Some(-45.)]
        );
        assert_eq!(&shifts[4..], &[None, None]);
        // Nothing is pushed off the top of the screen.
        let top = TextBox(0., 5., 50., 19.);
        assert_eq!(stack(&[top, top]), vec![Some(0.), None]);
        // The margins around the text do not count.
        assert_eq!(
            text_box((10., 20.), (100, 40), 8.),
            TextBox(18., 28., 102., 52.)
        );
    }
    #[test]
    fn a_full_area_and_its_companions_are_all_labelled() {
        // re760: 128 area actors and the six companions fit; one more does
        // not; heights stay bounded.
        let area = world_core::area::MAX_ACTORS;
        assert!(label_admits(area, false, 1.7));
        assert!(label_admits(area + 5, false, 1.7));
        assert!(!label_admits(area + 6, false, 1.7));
        assert!(label_admits(area + 6, true, 1.7));
        for bad in [0.1, 33., f32::NAN, f32::INFINITY] {
            assert!(!label_admits(0, false, bad));
        }
    }
    #[test]
    fn a_marker_body_keeps_the_ordinary_label_height() {
        let mut heights = Default::default();
        note_height(&mut heights, 1, 1.2);
        assert_eq!(body_height(&heights, 1.75, 1), 1.2);
        let ordinary = body_height(&heights, 1.75, 2);
        for odd in [0.003, 40., f32::NAN] {
            note_height(&mut heights, 2, odd);
            assert_eq!(body_height(&heights, 1.75, 2), ordinary);
        }
    }
    #[test]
    fn original_size_pulse_and_colours() {
        assert_eq!(size_factor(3.), 1.);
        assert_eq!(size_factor(5.4), 1.);
        assert!((size_factor(10.) - 0.562).abs() < 1e-3);
        assert!((size_factor(20.) - 0.306).abs() < 1e-3);
        assert!((size_factor(50.) - 0.152).abs() < 1e-3);
        assert_eq!(glyph_px(1280, 1.), 18.);
        assert_eq!(glyph_px(1280, 0.1), 8., "kept legible");
        // re910: far plates stop at a readable size and fade instead.
        assert_eq!(plate_px((1920, 1080), 1.), 27., "near plates unchanged");
        assert_eq!(plate_px((1920, 1080), size_factor(50.)), 14.);
        assert_eq!(plate_px((2560, 1440), size_factor(50.)), 19.);
        assert_eq!(plate_px((1280, 720), size_factor(50.)), 12.);
        assert_eq!(distance_fade(10.), 1.);
        assert_eq!(distance_fade(50.), 1.);
        assert!((distance_fade(65.) - 0.5).abs() < 1e-6);
        assert_eq!(distance_fade(80.), 0.);
        // A monster one has nothing to do with fades and shrinks sooner.
        let full = (1920, 1080);
        for d in [3., 10.] {
            assert_eq!(idle_fade(d), 1.);
            assert_eq!(
                idle_px(full, size_factor(d)),
                plate_px(full, size_factor(d))
            );
        }
        assert!((0.45..0.55).contains(&idle_fade(23.)));
        assert!(idle_fade(35.) < 0.2);
        assert_eq!(idle_fade(45.), 0.);
        assert_eq!(idle_px(full, size_factor(40.)), 10.);
        assert_eq!(pulse(0), 0.75);
        // θ = 90° at tick 5.625: the peak sits between ticks 5 and 6.
        assert!(pulse(6) > 0.99 && pulse(17) < 0.51);
        assert_eq!(pulse(45), pulse(0));
        assert_eq!(Kind::Mob.rgba(None), [254, 254, 192, 254]);
        assert_eq!(Kind::Claimed.rgba(None), [254, 128, 128, 254]);
        assert_eq!(Kind::Dead.rgba(None), [128, 128, 128, 254]);
    }
    /// re910: a monster's name plate at 5 to 70 units on 1920x1080 and
    /// 2560x1440 as the plates drew it in v133 (top of each pair: the
    /// original size factor down to 8 px) and now (bottom: at least
    /// [`min_glyph_px`], fading past 50 units), over a mid-grey ground.
    /// `FFXI_RE910_PLATES` names the exclusive output (PPM).
    #[test]
    #[ignore = "Requires the owned font cache and an exclusive output"]
    fn name_plate_distance_sheet() {
        let path = |v: &str| std::path::PathBuf::from(std::env::var_os(v).expect(v));
        let font = std::fs::read(path("FFXI_UI_GAME_FONT")).unwrap();
        let out = path("FFXI_RE910_PLATES");
        assert!(!out.exists());
        ui::font::Face::from_bytes(font.clone()).unwrap();
        // re913: `FFXI_UI_FONT_CHOICE` (game, engine) picks the Text font;
        // the outline font when unset.
        ui::font::use_text_mode(
            std::env::var("FFXI_UI_FONT_CHOICE")
                .ok()
                .map_or(ui::font::TextMode::Outline, |n| {
                    ui::font::text_mode_named(Some(&n))
                }),
        );
        let distances = [5f32, 10., 20., 35., 50., 60., 70.];
        let cell = (230usize, 44usize);
        let screens = [(1920u32, 1080u32), (2560, 1440)];
        let (w, h) = (cell.0 * distances.len(), cell.1 * 2 * screens.len());
        let mut sheet = vec![[92u8, 98, 88]; w * h];
        let rgba = Kind::Mob.rgba(None);
        for (si, &screen) in screens.iter().enumerate() {
            for (row, now) in [false, true].into_iter().enumerate() {
                for (col, &d) in distances.iter().enumerate() {
                    let factor = size_factor(d);
                    let (px, fade) = if now {
                        (plate_px(screen, factor), distance_fade(d))
                    } else {
                        (glyph_px(screen.0, factor), 1.)
                    };
                    let mut hud = ui::hud::ExplorationHud::new(font.clone()).unwrap();
                    hud.set_nameplate_style(true, false);
                    hud.set_nameplate_look(Some([rgba[0], rgba[1], rgba[2]]), Some(px));
                    let Some(c) = hud.update_lines(vec!["Forest Funguar".into()], (400, 100), 1.)
                    else {
                        continue;
                    };
                    let (x0, y0) = (col * cell.0, (si * 2 + row) * cell.1);
                    let alpha = f32::from(rgba[3]) / 255. * fade;
                    for y in 0..(c.height as usize).min(cell.1) {
                        for x in 0..(c.width as usize).min(cell.0) {
                            let p = &c.pixels[(y * c.width as usize + x) * 4..][..4];
                            let a = f32::from(p[3]) / 255. * alpha;
                            let s = &mut sheet[(y0 + y) * w + x0 + x];
                            for k in 0..3 {
                                s[k] = (f32::from(s[k]) * (1. - a) + f32::from(p[k]) * a).round()
                                    as u8;
                            }
                        }
                    }
                }
            }
        }
        ui::font::use_engine_font(false);
        let mut ppm = format!("P6 {w} {h} 255\n").into_bytes();
        for p in sheet {
            ppm.extend(p);
        }
        std::fs::write(out, ppm).unwrap();
    }

    #[test]
    fn event_hidden_names_cover_actors_and_the_own_label() {
        let mut hidden = std::collections::BTreeSet::new();
        assert!(!event_hidden(&hidden, 0x0107_a11a) && !event_hidden(&hidden, OWN));
        hidden.insert(0x0107_a11a);
        assert!(event_hidden(&hidden, 0x0107_a11a));
        assert!(!event_hidden(&hidden, 0x0107_a11b) && !event_hidden(&hidden, OWN));
        hidden.insert(formats::event::PLAYER_ACTOR);
        assert!(event_hidden(&hidden, OWN));
    }
    #[test]
    fn pointer_bounds_reject_edges_and_nonfinite_coordinates() {
        assert!(hit_panel((20., 30.), (10., 20.), (100, 40)));
        for point in [
            (110., 30.),
            (20., 60.),
            (9., 20.),
            (20., 19.),
            (f32::NAN, 30.),
            (20., f32::INFINITY),
        ] {
            assert!(!hit_panel(point, (10., 20.), (100, 40)));
        }
    }
    #[test]
    fn projection_handles_clip_edges_behind_camera_and_resize() {
        assert_eq!(
            project(
                Mat4::IDENTITY,
                Vec3::new(0., 0., 0.5),
                (100, 40),
                (800, 600)
            ),
            Some((350., 254.))
        );
        assert_eq!(
            project(
                Mat4::IDENTITY,
                Vec3::new(1., 1., 0.5),
                (100, 40),
                (800, 600)
            ),
            Some((700., 0.))
        );
        assert!(project(
            Mat4::IDENTITY,
            Vec3::new(0., 0., -0.1),
            (100, 40),
            (800, 600)
        )
        .is_none());
        assert!(project(
            Mat4::IDENTITY,
            Vec3::new(1.1, 0., 0.5),
            (100, 40),
            (800, 600)
        )
        .is_none());
        assert!(project(Mat4::IDENTITY, Vec3::ZERO, (100, 40), (0, 0)).is_none());
        assert!(project(Mat4::IDENTITY, Vec3::splat(f32::NAN), (100, 40), (800, 600)).is_none());
        let vp = renderer::perspective(1., 1., 0.1, 100.);
        assert!(project(vp, Vec3::Z, (100, 40), (800, 600)).is_none());
    }

    /// Tester report 0.142.0-rc17: a click beside a small or far monster
    /// takes it, one well off it does not.
    #[test]
    fn a_click_on_or_just_beside_a_body_takes_it() {
        let eye = Vec3::new(0., 2., 10.);
        let view = |screen| View {
            camera: (
                Mat4::perspective_rh(0.8, 16. / 9., 0.1, 500.)
                    * Mat4::look_at_rh(eye, Vec3::Y, Vec3::Y),
                eye,
            ),
            screen,
            dpi: 1.,
            playing: true,
        };
        let v = view((1280, 720));
        let near = body_box(v, Vec3::ZERO, 1.75, 1.).unwrap();
        let middle = ((near.left + near.right) / 2., (near.top + near.bottom) / 2.);
        assert_eq!(near.miss(middle), Some(0.));
        assert!(
            near.miss((near.right + CLICK_SLACK - 1., middle.1))
                .unwrap()
                > 0.
        );
        assert_eq!(near.miss((near.right + CLICK_SLACK + 1., middle.1)), None);
        // Far away it is a few pixels tall and still easy to hit.
        let far = body_box(v, Vec3::new(0., 0., -70.), 0.5, 1.).unwrap();
        assert!(far.right - far.left >= CLICK_LEAST && far.bottom - far.top >= CLICK_LEAST);
        // Behind the camera there is nothing to hit, and nothing for Tab.
        assert!(body_box(v, Vec3::new(0., 0., 20.), 1.75, 1.).is_none());
        assert!(on_screen(v.camera.0, Vec3::ZERO, 1.75));
        assert!(!on_screen(v.camera.0, Vec3::new(0., 0., 20.), 1.75));
        assert!(!on_screen(v.camera.0, Vec3::new(40., 0., 0.), 1.75));
    }
}
