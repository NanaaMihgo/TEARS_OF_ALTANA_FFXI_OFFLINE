//! Read-only encounter timing from host snapshots, independent of HUD pagination.
use crate::play::PlayState;
use renderer::overlay::OverlayRenderer;
use ui::hud::ExplorationHud;
use world_core::{
    brace::Brace,
    practice::{Outcome, Round},
    roles::Role,
};

type Bars = [(u16, u16, [u8; 4]); 5];
type Bounds = ((f32, f32), (u32, u32));
pub struct View {
    pub screen: (u32, u32),
    pub dpi: f32,
    pub hud_height: u32,
    pub action_top: u32,
    pub playing: bool,
}
fn scale(dpi: f32) -> f32 {
    if dpi.is_finite() {
        dpi.clamp(0.5, 4.)
    } else {
        1.
    }
}
fn layout(view: &View) -> Option<Bounds> {
    let d = scale(view.dpi);
    let px = |n: f32| (n * d).ceil() as u32;
    let size = (px(400.), px(188.));
    let margin = px(12.);
    let origin = (margin, view.hud_height + margin);
    (origin.0 + size.0 + margin <= view.screen.0
        && origin.1 + size.1 + margin <= view.action_top.min(view.screen.1))
    .then_some(((origin.0 as f32, origin.1 as f32), size))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub lines: Vec<String>,
    // Five bars: player/enemy HP, incoming strike, player strike, Guard defense.
    bars: Bars,
}
#[cfg(test)]
fn model(
    round: Round,
    brace: Brace,
    role: Role,
    paused: bool,
    casting: bool,
    blocker: Option<&'static str>,
) -> Model {
    model_for_cap(round, brace, role, paused, casting, blocker, 100)
}
fn model_for_cap(
    round: Round,
    brace: Brace,
    role: Role,
    paused: bool,
    casting: bool,
    blocker: Option<&'static str>,
    hp_cap: u16,
) -> Model {
    let phase = |swing: Option<u16>| match swing {
        Some(n) if n < 15 => ("Wind-up", n, [255, 175, 45, 255]),
        Some(n) => ("Recovery", 30 - n, [120, 143, 165, 255]),
        None => ("Waiting", 0, [120, 143, 165, 255]),
    };
    let (enemy, enemy_fill, enemy_color) = if round.active() {
        phase(round.enemy_swing)
    } else {
        ("Stopped", 0, [120, 143, 165, 255])
    };
    let (strike, strike_fill, strike_color) = phase(round.player_swing);
    let recovery = format!(
        "Recovery {:.2}/{:.2}s",
        f32::from(round.cooldown) / 60.,
        f32::from(round.cycle_ticks) / 60.
    );
    let recovering = round.active()
        && brace.active == 0
        && !casting
        && round.player_swing.is_none()
        && round.cooldown > 0
        && blocker == Some("Cooldown");
    let (defense, defense_fill, defense_total, defense_color) = if !round.active() {
        ("Downed", 0, 1, [120, 143, 165, 255])
    } else if role != Role::Guard {
        ("Guard only", 0, 1, [120, 143, 165, 255])
    } else if brace.active > 0 {
        ("Active", brace.active, 45, [65, 195, 245, 255])
    } else if brace.cooldown > 0 {
        ("Cooldown", 180 - brace.cooldown, 180, [120, 143, 165, 255])
    } else {
        ("Ready (3)", 1, 1, [65, 195, 245, 255])
    };
    Model {
        lines: vec![
            if paused {
                "Paused encounter".into()
            } else if round.outcome == Outcome::Lost {
                "Downed | R return".into()
            } else {
                "Move to dodge".into()
            },
            format!("You HP {}/{}", round.player_hp, hp_cap),
            format!(
                "{} HP {}/{}",
                round.opponent.label(),
                round.enemy_hp,
                round.max_hp()
            ),
            format!("Enemy: {enemy}"),
            format!(
                "{}{}",
                if recovering { "" } else { "Strike: " },
                if !round.active() {
                    "Downed"
                } else if brace.active > 0 {
                    "Bracing"
                } else if casting {
                    "Casting"
                } else if round.player_swing.is_none() {
                    if round.cooldown > 0 && blocker == Some("Cooldown") {
                        &recovery
                    } else {
                        blocker.unwrap_or("Ready")
                    }
                } else {
                    strike
                }
            ),
            format!("Brace: {defense}"),
        ],
        bars: [
            (round.player_hp, hp_cap, [70, 200, 115, 255]),
            (round.enemy_hp, round.max_hp(), [235, 80, 80, 255]),
            (enemy_fill, 15, enemy_color),
            if !round.active() || brace.active > 0 || casting {
                (0, 1, [120, 143, 165, 255])
            } else if round.player_swing.is_some() {
                (strike_fill, 15, strike_color)
            } else if blocker.is_some_and(|reason| reason != "Cooldown") {
                (0, 1, [120, 143, 165, 255])
            } else {
                (
                    round.cycle_ticks - round.cooldown,
                    round.cycle_ticks,
                    [100, 165, 245, 255],
                )
            },
            (defense_fill, defense_total, defense_color),
        ],
    }
}
fn career_resources(
    mut model: Model,
    career: world_core::jobs::Career,
    mana: u16,
    cap: u16,
) -> Model {
    if !career.training_actions_allowed() {
        let remaining = career.manafont_remaining();
        if remaining > 0 {
            model.lines[5] = format!("Manafont {:.1}s", f32::from(remaining) / 60.);
            model.bars[4] = (
                remaining,
                world_core::job_content::MANAFONT_DURATION,
                [65, 195, 245, 255],
            );
        } else {
            model.lines[5] = format!("MP {mana}/{cap}");
            model.bars[4] = (mana, cap.max(1), [65, 145, 245, 255]);
        }
    }
    model
}
/// `round` with the HP the presentation shows (held results added back,
/// `crate::result_hold`).
fn shown_round(state: &PlayState, mut round: Round) -> Round {
    (round.player_hp, round.enemy_hp) = state.shown_round_hp(&round);
    round
}
fn model_for_state(round: Round, state: &world_core::authority::State) -> Model {
    // Adapt a presentation copy only. The authoritative Round keeps its exact
    // base-cycle/pending proof, while the HUD shows this retained payment.
    let mut timing = round;
    timing.cooldown = state.effective_melee_remaining();
    timing.cycle_ticks = state.effective_melee_paid();
    let mut model = career_resources(
        model_for_cap(
            timing,
            state.brace,
            state.role,
            state.paused,
            state.magic.casting.is_some(),
            state.action_blocker(world_core::authority::Action::Strike),
            state.resource_caps().hp,
        ),
        state.career,
        state.magic.mana,
        state.resource_caps().mp,
    );
    if let world_core::practice::Opponent::Area(id) = round.opponent {
        if let Some(npc) = state.npcs.iter().find(|n| n.id == id) {
            for line in &mut model.lines {
                *line = line.replace(round.opponent.label().as_ref(), &npc.name);
            }
        }
    }
    let remaining = state
        .weapon_skill_effects
        .remaining(round.opponent.npc_id());
    if remaining > 0 && round.active() && !state.paused {
        model.lines[0] = format!("Evasion -40 | {}s remaining", remaining.div_ceil(60));
    }
    model
}

fn raster(model: &Model, size: (u32, u32), dpi: f32) -> Vec<u8> {
    let d = scale(dpi);
    let mut pixels = vec![0; size.0 as usize * size.1 as usize * 4];
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.copy_from_slice(&[16, 23, 31, 220]);
    }
    for (row, (value, max, color)) in model.bars.iter().enumerate() {
        let x0 = (8. * d).ceil() as u32;
        let width = (160. * d).ceil() as u32;
        let filled = u32::from(*value).min(u32::from(*max)) * width / u32::from(*max).max(1);
        let y0 = ((48. + row as f32 * 26.) * d).ceil() as u32;
        for y in y0..(y0 + (10. * d).ceil() as u32).min(size.1) {
            for x in x0..(x0 + width).min(size.0) {
                let index = (y as usize * size.0 as usize + x as usize) * 4;
                pixels[index..index + 4].copy_from_slice(if x - x0 < filled {
                    color
                } else {
                    &[52, 62, 73, 255]
                });
            }
        }
    }
    pixels
}
pub struct Encounter {
    text: ExplorationHud,
    labels: OverlayRenderer,
    bars: OverlayRenderer,
    bounds: Option<Bounds>,
    screen: (u32, u32),
    dpi: u32,
    bar_key: Option<(Bars, (u32, u32), u32)>,
    pub uploads: u64,
    pub shown: Option<Model>,
}
impl Encounter {
    pub fn new(
        font: Vec<u8>,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> Result<Self, String> {
        Ok(Self {
            text: ExplorationHud::new(font)?,
            labels: OverlayRenderer::new(device, format),
            bars: OverlayRenderer::new(device, format),
            bounds: None,
            screen: (0, 0),
            dpi: 0,
            bar_key: None,
            uploads: 0,
            shown: None,
        })
    }
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        state: &PlayState,
        view: View,
    ) -> Result<(), String> {
        self.bounds = None;
        self.shown = None;
        if !view.playing || state.editing() || state.conversation.is_open() {
            return Ok(());
        }
        let Some(round) = state
            .practice
            .filter(|r| r.active() || r.outcome == Outcome::Lost)
        else {
            return Ok(());
        };
        let Some((origin, size)) = layout(&view) else {
            return Ok(());
        };
        let d = scale(view.dpi);
        let model = model_for_state(shown_round(state, round), state);
        let label_width = (216. * d).ceil() as u32;
        if let Some(canvas) = self
            .text
            .update_lines(model.lines.clone(), (label_width, size.1), d)
        {
            self.labels
                .upload(device, queue, (canvas.width, canvas.height), &canvas.pixels)?;
            self.uploads += 1;
        }
        let bar_size = (size.0 - label_width, size.1);
        let key = (model.bars, bar_size, d.to_bits());
        if self.bar_key.as_ref() != Some(&key) {
            self.bars
                .upload(device, queue, bar_size, &raster(&model, bar_size, d))?;
            self.bar_key = Some(key);
            self.uploads += 1;
        }
        self.labels.set_origin(origin)?;
        self.bars
            .set_origin((origin.0 + label_width as f32, origin.1))?;
        self.screen = view.screen;
        self.dpi = d.to_bits();
        self.bounds = Some((origin, size));
        self.shown = Some(model);
        Ok(())
    }
    pub fn overlays(&self) -> Vec<&OverlayRenderer> {
        if self.bounds.is_some() {
            vec![&self.labels, &self.bars]
        } else {
            Vec::new()
        }
    }
    pub fn covers(&self, point: (f32, f32), screen: (u32, u32), dpi: f32) -> bool {
        screen == self.screen
            && scale(dpi).to_bits() == self.dpi
            && point.0.is_finite()
            && point.1.is_finite()
            && self.bounds.is_some_and(|(o, s)| {
                point.0 >= o.0
                    && point.1 >= o.1
                    && point.0 < o.0 + s.0 as f32
                    && point.1 < o.1 + s.1 as f32
            })
    }
    pub fn matches(&self, state: &PlayState) -> bool {
        state.practice.is_some_and(|r| {
            self.shown.as_ref() == Some(&model_for_state(shown_round(state, r), state))
        })
    }
    pub fn input_point(&self) -> Option<(f32, f32)> {
        self.bounds
            .map(|(o, s)| (o.0 + s.0 as f32 / 2., o.1 + s.1 as f32 / 2.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weapon_recovery_bars_handle_intervals_longer_than_legacy_one_second() {
        for cycle in [193, 228, 288, 366] {
            let mut round = Round::default();
            assert!(round.attack_with_timing(20, cycle));
            for _ in 0..30 {
                round.tick_events(true, false);
            }
            let rendered = model(
                round,
                Brace::default(),
                Role::Medic,
                false,
                false,
                Some("Cooldown"),
            );
            assert_eq!((rendered.bars[3].0, rendered.bars[3].1), (30, cycle));
            assert!(rendered.lines[4].starts_with("Recovery "));
            assert!(rendered.lines[4].ends_with(&format!("/{:.2}s", f32::from(cycle) / 60.)));
        }
    }
    #[test]
    fn retained_tempo_payment_drives_recovery_ratio_after_live_haste_expires() {
        use world_core::{
            authority::Authority,
            bard_tempo::{Capture, Channel},
            collision::CollisionWorld,
            spellbook::Spell,
        };
        let authority = Authority::new(
            CollisionWorld::new([
                [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
                [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
            ]),
            glam::Vec2::ZERO,
        )
        .unwrap();
        let mut state = authority.state().clone();
        // Analytical captured-payment input verifies the read-only HUD model.
        // It does not claim Bard admission, an earned route or rendered acceptance.
        let mut round = Round::default();
        assert!(round.attack_with_timing(20, 228));
        state.real_magic.effects.apply(0, Spell::Haste);
        state.bard_tempo.adopt();
        state
            .bard_tempo
            .capture(
                Channel::PlayerMelee,
                228,
                0,
                Capture {
                    native: 15,
                    march: 20,
                },
                1,
            )
            .unwrap();
        for _ in 0..60 {
            round.tick_events(false, false);
        }
        assert!(round.player_swing.is_none());
        state.practice = Some(round);
        state
            .bard_tempo
            .observe(Channel::PlayerMelee, 0, u32::from(round.cooldown))
            .unwrap();
        let before_expiry = model_for_state(round, &state);
        state.real_magic.effects = Default::default();
        let retained = state.bard_tempo;
        let after_expiry = model_for_state(round, &state);
        assert_eq!(before_expiry, after_expiry);
        assert_ne!(state.effective_melee_cycle(), state.effective_melee_paid());
        assert_eq!(after_expiry.lines[4], "Recovery 2.23/3.23s");
        assert_eq!((after_expiry.bars[3].0, after_expiry.bars[3].1), (60, 194));
        assert_eq!(state.practice, Some(round));
        assert_eq!(
            state.bard_tempo, retained,
            "presentation never consumes receipts"
        );
        assert_eq!((round.cooldown, round.cycle_ticks), (168, 228));
        capture_tempo_panel_if_requested(&after_expiry);
    }
    /// Explicit cached-font panel raster evidence, separate from the ordinary
    /// model assertion and from GPU/event-loop or earned-gameplay acceptance.
    fn capture_tempo_panel_if_requested(model: &Model) {
        let package = std::env::var_os("FFXI_TEMPO_CAPTURE_PACKAGE");
        let output = std::env::var_os("FFXI_TEMPO_CAPTURE_OUTPUT");
        if package.is_none() && output.is_none() {
            return;
        }
        let package = std::path::PathBuf::from(package.expect("explicit cached package"));
        let output = std::path::PathBuf::from(output.expect("explicit fresh output"));
        let parent = output.parent().unwrap().canonicalize().unwrap();
        let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap();
        assert!(parent.starts_with(target) || parent.starts_with("/tmp"));
        assert!(
            !output.exists(),
            "never overwrite retained capture evidence"
        );
        let bundle =
            asset_cache::bundle::ExplorationBundle::read(&package.join("sandoria.bin")).unwrap();
        std::fs::create_dir(&output).unwrap();
        for dpi in [1u32, 2] {
            let mut text = ExplorationHud::new(bundle.font.clone()).unwrap();
            let (label_width, label_height, label_pixels) = {
                let label = text
                    .update_lines(model.lines.clone(), (216 * dpi, 188 * dpi), dpi as f32)
                    .unwrap();
                (label.width, label.height, label.pixels.clone())
            };
            let bars = raster(model, (184 * dpi, 188 * dpi), dpi as f32);
            let (width, height) = (400 * dpi, 188 * dpi);
            let mut pixels = vec![0; (width * height * 4) as usize];
            for y in 0..height {
                let dst = (y * width * 4) as usize;
                let right = (y * 184 * dpi * 4) as usize;
                pixels[dst + (216 * dpi * 4) as usize..dst + (width * 4) as usize]
                    .copy_from_slice(&bars[right..right + (184 * dpi * 4) as usize]);
                if y < label_height {
                    let left = (y * label_width * 4) as usize;
                    pixels[dst..dst + (label_width * 4) as usize]
                        .copy_from_slice(&label_pixels[left..left + (label_width * 4) as usize]);
                }
            }
            renderer::OffscreenFrame {
                width,
                height,
                bytes_per_row: width * 4,
                pixels,
            }
            .write_png(&output.join(format!("tempo-recovery-{dpi}x.png")))
            .unwrap();
            std::fs::write(
                output.join(format!("tempo-recovery-{dpi}x.txt")),
                text.visible_lines().join("\n"),
            )
            .unwrap();
            assert_eq!(
                text.page_info(),
                (1, 1),
                "the encounter panel has no paging input"
            );
            assert!(
                text.visible_lines()
                    .iter()
                    .any(|line| line.contains("2.23/3.23s")),
                "captured effective recovery must remain visible on the first panel page at{dpi}x"
            );
        }
    }
    #[test]
    fn career_panel_replaces_training_brace_with_job_mp_and_active_manafont() {
        use world_core::jobs::{Career, Job};
        let rules = world_core::job_content::prototype().unwrap();
        let base = model(
            Round::default(),
            Brace::default(),
            Role::Guard,
            false,
            false,
            None,
        );
        assert!(
            career_resources(base.clone(), Career::default(), 40, 40).lines[5]
                .starts_with("Brace:")
        );
        let warrior = career_resources(base.clone(), Career::start(Job::Warrior, rules), 0, 0);
        assert_eq!(warrior.lines[5], "MP 0/0");
        assert_eq!((warrior.bars[4].0, warrior.bars[4].1), (0, 1));
        let mut career = Career::start(Job::BlackMage, rules);
        assert!(career.begin_manafont());
        let active = career_resources(base.clone(), career, 4, 40);
        assert_eq!(active.lines[5], "Manafont 60.0s");
        assert_eq!((active.bars[4].0, active.bars[4].1), (3600, 3600));
        career.cancel_manafont();
        let cancelled = career_resources(base, career, 4, 40);
        assert_eq!(cancelled.lines[5], "MP 4/40");
        assert_eq!((cancelled.bars[4].0, cancelled.bars[4].1), (4, 40));
    }

    #[test]
    fn job_hp_caps_control_labels_and_bar_denominators() {
        let round = Round::for_opponent(world_core::practice::Opponent::Scout, 108);
        let display = model_for_cap(
            round,
            Brace::default(),
            Role::Medic,
            false,
            false,
            None,
            108,
        );
        assert!(display.lines.iter().any(|line| line == "You HP 108/108"));
        assert_eq!(display.bars[0].0, 108);
        assert_eq!(display.bars[0].1, 108);
    }

    #[test]
    fn timing_bars_follow_impact_boundary_and_terminal_health() {
        let mut brace = Brace::default();
        assert!(brace.begin());
        let guarded = model(Round::default(), brace, Role::Guard, false, false, None);
        assert_eq!(guarded.lines[4], "Strike: Bracing");
        assert_eq!(guarded.bars[3].0, 0);
        assert_eq!(
            model(
                Round::default(),
                Brace::default(),
                Role::Medic,
                false,
                true,
                None
            )
            .lines[4],
            "Strike: Casting"
        );
        let mut round = Round::default();
        for _ in 0..60 {
            round.tick(true);
        }
        assert_eq!(
            model(round, Brace::default(), Role::Medic, false, false, None).lines[3],
            "Enemy: Wind-up"
        );
        for _ in 0..14 {
            round.tick(true);
        }
        let windup = model(round, Brace::default(), Role::Medic, false, false, None);
        assert_eq!(windup.bars[2].0, 14);
        round.tick(true);
        let impact = model(round, Brace::default(), Role::Medic, false, false, None);
        assert_eq!(impact.lines[3], "Enemy: Recovery");
        assert_eq!(impact.bars[0].0, 88);
        while round.active() {
            round.tick(true);
        }
        let downed = model(round, Brace::default(), Role::Guard, false, false, None);
        assert_eq!(downed.bars[0].0, 0);
        assert_eq!(downed.lines[4], "Strike: Downed");
        assert_eq!(downed.lines[5], "Brace: Downed");
        let pixels = raster(&windup, (184, 188), 1.);
        assert_eq!(
            &pixels[(100 * 184 + 8) * 4..(100 * 184 + 8) * 4 + 4],
            &[255, 175, 45, 255]
        );
    }
    #[test]
    fn waiting_strike_uses_host_blocker_instead_of_claiming_ranged_melee_readiness() {
        let out = model(
            Round::default(),
            Brace::default(),
            Role::Medic,
            false,
            false,
            Some("Out of reach"),
        );
        assert_eq!(out.lines[4], "Strike: Out of reach");
        assert_eq!(out.bars[3].0, 0);
        let mut round = Round::default();
        round.cooldown = 30;
        let cooldown = model(
            round,
            Brace::default(),
            Role::Medic,
            false,
            false,
            Some("Cooldown"),
        );
        assert_eq!(cooldown.lines[4], "Recovery 0.50/1.00s");
        assert_eq!(cooldown.bars[3].0, 30);
    }
    #[test]
    fn panel_reserves_hud_map_actions_and_hides_without_room() {
        for (screen, dpi, hud, bottom) in [
            ((1280, 720), 1., 300, 566),
            ((1024, 720), 1., 300, 566),
            ((2560, 1440), 2., 600, 1132),
        ] {
            let view = View {
                screen,
                dpi,
                hud_height: hud,
                action_top: bottom,
                playing: true,
            };
            let (o, s) = layout(&view).unwrap();
            assert!(o.0 + s.0 as f32 <= screen.0 as f32 && o.1 + s.1 as f32 <= bottom as f32);
            assert!(o.0 >= 640. * dpi || o.1 >= hud as f32);
            assert!(o.0 + s.0 as f32 <= screen.0 as f32 - 212. * dpi);
        }
        assert!(layout(&View {
            screen: (400, 400),
            dpi: 1.,
            hud_height: 300,
            action_top: 310,
            playing: true
        })
        .is_none());
    }
}
