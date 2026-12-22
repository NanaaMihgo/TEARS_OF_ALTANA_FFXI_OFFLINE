//! Authored clickable action hints backed by shared host readiness predicates.
use crate::play::PlayState;
use renderer::overlay::OverlayRenderer;
use ui::hud::ExplorationHud;
use winit::keyboard::KeyCode;
use world_core::{authority::Action, inventory::Item};
type Bounds = ((f32, f32), (u32, u32));
pub struct View {
    pub screen: (u32, u32),
    pub dpi: f32,
    pub panels: (u32, u32),
    pub playing: bool,
}
struct Slot {
    hud: ExplorationHud,
    overlay: OverlayRenderer,
    origin: (f32, f32),
    size: (u32, u32),
}
pub struct ActionBar {
    slots: Vec<Slot>,
    actions: &'static [Action],
    visible: bool,
    screen: (u32, u32),
    dpi: u32,
}
pub fn key(action: Action) -> KeyCode {
    match action {
        Action::Engage | Action::Disengage => KeyCode::KeyC,
        Action::Strike => KeyCode::Space,
        Action::Salve => KeyCode::Digit1,
        Action::Restore | Action::Mend | Action::Cure => KeyCode::Digit2,
        Action::Rest => KeyCode::KeyH,
        Action::Brace | Action::Benediction | Action::Manafont => KeyCode::Digit3,
        Action::Spark | Action::Ember | Action::Stone => KeyCode::Digit4,
        Action::FastBlade
        | Action::HeavySwing
        | Action::WaspSting
        | Action::Combo
        | Action::WeaponSkill(_) => KeyCode::Digit5,
    }
}
fn layout(
    screen: (u32, u32),
    dpi: f32,
    top: u32,
    bottom: u32,
    count: usize,
    height: u32,
) -> Option<Vec<Bounds>> {
    layout_width(screen, dpi, top, bottom, count, height, 160.)
}
fn layout_width(
    screen: (u32, u32),
    dpi: f32,
    top: u32,
    bottom: u32,
    count: usize,
    height: u32,
    logical_width: f32,
) -> Option<Vec<Bounds>> {
    let margin = (12. * dpi).ceil() as u32;
    let gap = (4. * dpi).ceil() as u32;
    let width = (logical_width * dpi).ceil() as u32;
    let count = u32::try_from(count).ok().filter(|n| (1..=8).contains(n))?;
    let columns = [count, 4, 3, 2, 1]
        .into_iter()
        .find(|n| *n <= count && screen.0 >= n * width + (n - 1) * gap + 2 * margin)?;
    let rows = count.div_ceil(columns);
    let total_width = columns * width + (columns - 1) * gap;
    let total_height = rows * height + (rows - 1) * gap;
    let end = screen.1.checked_sub(bottom + margin)?;
    let y = end.checked_sub(total_height)?;
    if y < top + margin {
        return None;
    }
    let x = screen.0 - margin - total_width;
    Some(
        (0..count)
            .map(|i| {
                (
                    (
                        (x + i % columns * (width + gap)) as f32,
                        (y + i / columns * (height + gap)) as f32,
                    ),
                    (width, height),
                )
            })
            .collect(),
    )
}
/// The bar's two lines for `action`: the key and name, then its readiness
/// (`game` shortens the hint for the 112 px game-themed boxes). Gate S4g:
/// shared with the owned HUD's help line, which shows the same hints.
pub fn lines(state: &PlayState, action: Action, game: bool) -> Vec<String> {
    let title = match action {
        Action::Engage => "C Attack".into(),
        Action::Disengage => "C Disengage".into(),
        Action::Strike => "Space Strike".into(),
        Action::Salve => {
            format!("1 Salve x{}", state.inventory.count(Item::TrainingSalve))
        }
        Action::Restore => "2 Restore".into(),
        Action::Rest => "H Rest".into(),
        Action::Brace => "3 Brace".into(),
        Action::Spark => "4 Spark".into(),
        Action::Cure => "2 Cure".into(),
        Action::Stone => "4 Stone".into(),
        Action::FastBlade => "5 Fast Blade".into(),
        Action::HeavySwing => "5 Heavy Swing".into(),
        Action::WaspSting => "5 Wasp Sting".into(),
        Action::Combo => "5 Combo".into(),
        Action::WeaponSkill(id) => format!("5 {}", id.name()),
        Action::Mend => "2 Mend".into(),
        Action::Ember => "4 Ember".into(),
        Action::Benediction => "3 Benediction".into(),
        Action::Manafont => "3 Manafont".into(),
    };
    let hint = match state.action_blocker(action) {
        Some("Ability cooldown") => {
            let seconds = if action == Action::Manafont {
                state.career.manafont_cooldown()
            } else {
                state.career.benediction_cooldown()
            }
            .div_ceil(60);
            format!("Wait {}:{:02}", seconds / 60, seconds % 60)
        }
        Some("Cooldown") => format!(
            "Wait {:.1}s",
            f32::from(if action == Action::Strike {
                state.effective_melee_remaining()
            } else if action == Action::Brace {
                state.brace.cooldown
            } else if action == Action::Cure {
                state.effective_spell_recast(world_core::spellbook::Spell::Cure)
            } else if action == Action::Stone {
                state.effective_spell_recast(world_core::spellbook::Spell::Stone)
            } else {
                state.magic.cooldown
            }) / 60.
        ),
        Some(reason) => reason.into(),
        None if action == Action::Rest && state.health.resting.is_some() => "Stop resting".into(),
        None if matches!(action, Action::Engage | Action::Stone) => {
            format!(
                "{}: Ready",
                state
                    .attack_target()
                    .and_then(|id| state.npcs.iter().find(|npc| npc.id == id))
                    .map_or("Target", |npc| npc.name.as_str())
            )
        }
        None => "Ready".into(),
    };
    let hint = if game {
        if hint.contains("Select a combat target") {
            "Select target".into()
        } else if hint.contains("scroll") {
            "Learn scroll".into()
        } else if hint.contains("Warrior") || hint.contains("Mage") || hint.contains("job") {
            "Job/weapon".into()
        } else if hint.len() > 22 {
            "Unavailable".into()
        } else {
            hint
        }
    } else {
        hint
    };
    vec![title, hint]
}

/// The ticks before a fixed key's action is ready again (0: ready), for its
/// hotbar slot's timer. The melee swing's own delay is no recast.
pub fn recast(state: &PlayState, action: Action) -> u32 {
    use world_core::spellbook::Spell;
    match action {
        Action::Manafont => state.career.manafont_cooldown(),
        Action::Benediction => state.career.benediction_cooldown(),
        Action::Brace => state.brace.cooldown.into(),
        Action::Cure => state.effective_spell_recast(Spell::Cure).into(),
        Action::Stone => state.effective_spell_recast(Spell::Stone).into(),
        Action::Mend | Action::Ember => state.magic.cooldown.into(),
        _ => 0,
    }
}

impl ActionBar {
    pub fn set_ui_art(&mut self, art: Option<std::sync::Arc<ui::art::UiArt>>) {
        for slot in &mut self.slots {
            slot.hud.set_ui_art(art.clone());
        }
    }

    pub fn set_window_skin(&mut self, skin: Option<std::sync::Arc<ui::skin::WindowSkin>>) {
        for slot in &mut self.slots {
            slot.hud.set_window_skin(skin.clone());
        }
    }
    pub fn new(
        font: Vec<u8>,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> Result<Self, String> {
        let mut slots = Vec::new();
        for _ in 0..8 {
            slots.push(Slot {
                hud: ExplorationHud::new(font.clone())?,
                overlay: OverlayRenderer::new(device, format),
                origin: (0., 0.),
                size: (0, 0),
            });
        }
        Ok(Self {
            slots,
            actions: &Action::TRAINING,
            visible: false,
            screen: (0, 0),
            dpi: 0,
        })
    }
    pub fn top(&self) -> Option<u32> {
        self.visible
            .then(|| {
                self.slots
                    .iter()
                    .take(self.actions.len())
                    .map(|s| s.origin.1 as u32)
                    .min()
            })
            .flatten()
    }
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        state: &PlayState,
        view: View,
    ) -> Result<(), String> {
        let View {
            screen,
            dpi,
            panels,
            playing,
        } = view;
        self.visible = false;
        let dpi = if dpi.is_finite() {
            dpi.clamp(0.5, 4.)
        } else {
            1.
        };
        self.screen = screen;
        self.dpi = dpi.to_bits();
        if !playing || !state.online() || state.editing() || state.conversation.is_open() {
            return Ok(());
        }
        let game = state.gameplay_presentation();
        for slot in &mut self.slots {
            slot.hud.set_game_theme(game);
        }
        self.actions = state.bar_actions();
        let text: Vec<Vec<String>> = self
            .actions
            .iter()
            .map(|&action| lines(state, action, game))
            .collect();
        let logical_width = if game { 112. } else { 160. };
        let width = (logical_width * dpi).ceil() as u32;
        let height = self
            .slots
            .iter()
            .zip(&text)
            .map(|(slot, lines)| slot.hud.required_height(lines, width, dpi))
            .max()
            .unwrap_or(0)
            .max(((if game { 64. } else { 110. }) * dpi).ceil() as u32);
        // ExplorationHud limits text to 300 logical pixels. Never publish an
        // inaccessible page if a future hint exceeds that rendering budget.
        if height > (300. * dpi).ceil() as u32 {
            return Ok(());
        }
        let bounds = if game {
            layout_width(
                screen,
                dpi,
                panels.0,
                panels.1,
                self.actions.len(),
                height,
                logical_width,
            )
        } else {
            layout(screen, dpi, panels.0, panels.1, self.actions.len(), height)
        };
        let Some(bounds) = bounds else {
            return Ok(());
        };
        for ((slot, lines), (origin, size)) in self.slots.iter_mut().zip(text).zip(bounds) {
            if let Some(canvas) = slot.hud.update_lines(lines, size, dpi) {
                slot.overlay.upload(
                    device,
                    queue,
                    (canvas.width, canvas.height),
                    &canvas.pixels,
                )?;
                slot.size = (canvas.width, canvas.height);
            }
            slot.origin = origin;
            slot.overlay.set_origin(origin)?;
        }
        self.visible = true;
        Ok(())
    }
    pub fn overlays(&self) -> Vec<&OverlayRenderer> {
        if self.visible {
            self.slots
                .iter()
                .take(self.actions.len())
                .map(|s| &s.overlay)
                .collect()
        } else {
            Vec::new()
        }
    }
    pub fn pick(&self, point: (f32, f32), screen: (u32, u32), dpi: f32) -> Option<Action> {
        let dpi = if dpi.is_finite() {
            dpi.clamp(0.5, 4.)
        } else {
            1.
        };
        if !self.visible
            || screen != self.screen
            || dpi.to_bits() != self.dpi
            || !point.0.is_finite()
            || !point.1.is_finite()
        {
            return None;
        }
        self.slots
            .iter()
            .zip(self.actions.iter().copied())
            .find_map(|(slot, action)| {
                (point.0 >= slot.origin.0
                    && point.1 >= slot.origin.1
                    && point.0 < slot.origin.0 + slot.size.0 as f32
                    && point.1 < slot.origin.1 + slot.size.1 as f32)
                    .then_some(action)
            })
    }
    /// Read the rasterized slot, rather than merely its source readiness text.
    pub(crate) fn hint_is_visible(&self, action: Action, hint: &str) -> bool {
        self.visible
            && self
                .actions
                .iter()
                .position(|a| *a == action)
                .is_some_and(|i| {
                    let hud = &self.slots[i].hud;
                    hud.page_info() == (1, 1) && hud.visible_lines().join(" ").contains(hint)
                })
    }
    pub fn input_point(&self, action: Action) -> Option<(f32, f32)> {
        if !self.visible {
            return None;
        }
        let slot = &self.slots[self.actions.iter().position(|a| *a == action)?];
        Some((
            slot.origin.0 + slot.size.0 as f32 * 0.5,
            slot.origin.1 + slot.size.1 as f32 * 0.5,
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_blocking_hints_fit_one_page_at_fractional_and_high_dpi() {
        let mut hud = ExplorationHud::new(crate::load_font().unwrap()).unwrap();
        for dpi in [0.5_f32, 1., 1.25, 1.5, 2., 4.] {
            let width = (160. * dpi).ceil() as u32;
            for hint in [
                "Learn the scroll first",
                "Job/level cannot cast",
                "Adopt real cast rules near Guide",
                "Stop moving first",
                "Out of range/LOS",
                "Not enough MP",
                "Wait 60:00",
                "Select a combat target",
                "Finish the current encounter",
                "Attack target beyond 30m",
                "Target returning home",
                "Friendly target",
                "Staff or job not eligible",
                "Staff proficiency 5 required",
            ] {
                let text = vec!["3 Benediction".into(), hint.into()];
                let height = hud.required_height(&text, width, dpi);
                assert!(height <= (300. * dpi).ceil() as u32);
                hud.update_lines(text.clone(), (width, height), dpi)
                    .unwrap();
                assert_eq!(hud.page_info(), (1, 1), "{hint} at DPI {dpi}");
                assert_eq!(hud.visible_lines().join(" "), text.join(" "));
                assert!(hud.update_lines(text, (width, height), dpi).is_none());
            }
        }
    }

    #[test]
    fn caster_staff_blockers_keep_eight_slots_visible_at_normal_window_size() {
        let mut hud = ExplorationHud::new(crate::load_font().unwrap()).unwrap();
        for dpi in [1.0_f32, 1.25, 2.0] {
            let width = (160. * dpi).ceil() as u32;
            for hint in ["Staff or job not eligible", "Staff proficiency 5 required"] {
                let text = vec!["5 Heavy Swing".into(), hint.into()];
                let height = hud
                    .required_height(&text, width, dpi)
                    .max((110. * dpi).ceil() as u32);
                hud.update_lines(text, (width, height), dpi).unwrap();
                assert_eq!(hud.page_info(), (1, 1));
                assert!(hud.visible_lines().join(" ").contains(hint));
                let screen = ((1280. * dpi) as u32, (720. * dpi) as u32);
                assert!(
                    layout(
                        screen,
                        dpi,
                        (300. * dpi) as u32,
                        (84. * dpi) as u32,
                        8,
                        height
                    )
                    .is_some(),
                    "{hint} at DPI{dpi}"
                );
            }
        }
    }

    #[test]
    fn adaptive_slots_fit_between_status_and_chat_without_overlap() {
        for count in [5, 6, 7, 8] {
            for (screen, dpi, top, bottom) in [
                ((1280, 720), 1., 300, 58),
                ((800, 720), 1., 300, 58),
                ((400, 900), 1., 300, 58),
                ((2560, 1440), 2., 600, 116),
            ] {
                let slots = layout(screen, dpi, top, bottom, count, (110. * dpi) as u32).unwrap();
                assert_eq!(slots.len(), count);
                for (i, (o, s)) in slots.iter().enumerate() {
                    assert!(o.0 >= 0. && o.0 + s.0 as f32 <= screen.0 as f32);
                    assert!(o.1 >= top as f32 && o.1 + s.1 as f32 <= (screen.1 - bottom) as f32);
                    for (p, t) in &slots[..i] {
                        assert!(
                            o.0 >= p.0 + t.0 as f32
                                || p.0 >= o.0 + s.0 as f32
                                || o.1 >= p.1 + t.1 as f32
                                || p.1 >= o.1 + s.1 as f32
                        );
                    }
                }
            }
        }
        assert!(layout((32, 32), 1., 0, 0, 6, 110).is_none());
        assert!(layout((640, 480), 2., 300, 100, 6, 220).is_none());
    }
}
