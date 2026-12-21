//! re896: the field map's zoom. The Modern round map and the Classic
//! terrain map share one range (Settings > Interface > Map range, saved in
//! `interface.toml` as `minimap_range`): the mouse wheel over either map,
//! or Ctrl+Page Up (in) / Ctrl+Page Down (out) anywhere in the free field,
//! steps it through 32, 64, 96, 128, 192 and 256 m across and the whole
//! area. Page Up/Down alone keep their window paging.
use super::*;

/// The keys: Ctrl+Page Up zooms in, Ctrl+Page Down out (`None`: not a
/// zoom key).
pub(crate) fn zoom_key(key: KeyCode, ctrl: bool) -> Option<bool> {
    match (key, ctrl) {
        (KeyCode::PageUp, true) => Some(false),
        (KeyCode::PageDown, true) => Some(true),
        _ => None,
    }
}

impl App {
    /// Step the map range `steps` times (positive: in, as the wheel's
    /// up), applying and saving it as the Settings row does.
    pub(crate) fn zoom_map(&mut self, steps: i32) {
        if steps == 0 {
            return;
        }
        let modern = self.settings.gameplay.interface == viewer::settings::InterfaceStyle::Modern;
        let mut settings = self.settings.clone();
        for _ in 0..steps.unsigned_abs().min(8) {
            settings.gameplay.minimap_range =
                settings.gameplay.minimap_range.zoomed(modern, steps < 0);
        }
        if settings.gameplay.minimap_range.resolve(modern)
            == self.settings.gameplay.minimap_range.resolve(modern)
        {
            // At a limit: nothing to save.
            return;
        }
        log::info!("map range: {}", settings.gameplay.minimap_range.label());
        let _ = self.apply_settings(settings);
    }
    /// The wheel over the Modern round map (its clock, ring and name):
    /// `Some` whole steps (consumed), `None` elsewhere.
    pub(crate) fn modern_map_wheel(&mut self, amount: f32) -> Option<i32> {
        if !self.over_modern_map(self.pointer?) {
            return None;
        }
        self.map_wheel = (self.map_wheel + amount.clamp(-4., 4.)).clamp(-4., 4.);
        let steps = self.map_wheel.trunc();
        self.map_wheel -= steps;
        Some(steps as i32)
    }
    /// Whether `point` is on the Modern round map as last drawn.
    pub(crate) fn over_modern_map(&self, point: (f32, f32)) -> bool {
        let Some(Mode::Play { hud, .. }) = &self.mode else {
            return false;
        };
        hud.layout_rects().iter().any(|r| {
            r.element == ui::placement::Element::ModernMinimap
                && point.0 >= r.rect.0
                && point.1 >= r.rect.1
                && point.0 < r.rect.0 + r.rect.2
                && point.1 < r.rect.1 + r.rect.3
        })
    }
    /// Ctrl+Page Up/Down in the free field: `true` when taken.
    pub(crate) fn map_zoom_key(&mut self, key: KeyCode, repeat: bool) -> bool {
        let Some(out) = zoom_key(key, self.target_modifiers.control_key()) else {
            return false;
        };
        let free = self.cutscene.is_none()
            && !self.world_menu_open()
            && matches!(&self.mode, Some(Mode::Play { state, session, .. })
                if session.playing
                    && !state.editing()
                    && !state.conversation.is_open()
                    && !state.pause_menu_open()
                    && state.hud_context() == play::HudContext::World);
        if !free {
            return false;
        }
        if !repeat {
            self.zoom_map(if out { -1 } else { 1 });
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ctrl_page_keys_zoom_and_plain_page_keys_do_not() {
        assert_eq!(zoom_key(KeyCode::PageUp, true), Some(false));
        assert_eq!(zoom_key(KeyCode::PageDown, true), Some(true));
        assert_eq!(zoom_key(KeyCode::PageUp, false), None);
        assert_eq!(zoom_key(KeyCode::PageDown, false), None);
        assert_eq!(zoom_key(KeyCode::Equal, true), None);
    }
}
