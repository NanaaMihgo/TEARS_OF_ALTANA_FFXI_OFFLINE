//! re843: the HUD layout editor in play (Ctrl+L, the Interface page, the
//! Config panel) and the Interface quick page's key (Ctrl+I). The editor's
//! state machine and the `hud-layout.toml` file are `viewer::hud_layout`;
//! this wires them to the window's keys, pointer, pad and HUD.
use super::*;
use ui::placement::{Element, LayoutRect, Style};
use viewer::hud_layout::{self, Editor, Outcome};

impl App {
    /// The interface style in use.
    pub(crate) fn layout_style(&self) -> Style {
        match self.settings.gameplay.interface {
            viewer::settings::InterfaceStyle::Classic => Style::Classic,
            viewer::settings::InterfaceStyle::Modern => Style::Modern,
        }
    }
    fn layout_screen(&self) -> (f32, f32) {
        self.ctx.as_ref().map_or((1280., 720.), |c| {
            (c.config.width as f32, c.config.height as f32)
        })
    }
    /// Where the shown HUD's movable elements were drawn last frame (the
    /// Classic terrain map from its own overlay).
    pub(crate) fn layout_rects(&self) -> Vec<LayoutRect> {
        let Some(Mode::Play { hud, local_map, .. }) = &self.mode else {
            return Vec::new();
        };
        let mut rects = hud.layout_rects();
        if self.layout_style() == Style::Classic && !hud.modern_drawn() {
            if let Some((rect, unit)) = local_map.rect() {
                rects.retain(|r| r.element != Element::ClassicMap);
                rects.push(LayoutRect {
                    element: Element::ClassicMap,
                    rect,
                    unit,
                });
            }
        }
        rects
    }
    /// The layout the HUD draws this frame and, while editing, its overlay.
    pub(crate) fn shown_layout(
        &self,
    ) -> (ui::placement::Layout, Option<ui::placement::EditOverlay>) {
        if let Some(drag) = &self.layout_drag {
            return (drag.layout.clone(), None);
        }
        match &self.layout_edit {
            Some(editor) => {
                let extra = self
                    .layout_rects()
                    .into_iter()
                    .filter(|r| r.element == Element::ClassicMap)
                    .map(|r| {
                        let (x, y, w, h) = r.rect;
                        (r.element, (x as i32, y as i32, w as i32, h as i32))
                    })
                    .collect();
                (editor.layout.clone(), Some(editor.overlay(extra)))
            }
            None => (self.hud_layout.clone(), None),
        }
    }
    /// Whether the field is free for the editor: re844: an open window
    /// (the game menu, items, a shop, a conversation...) stays open to be
    /// placed; an event, chat typing, a pending save or the travel menu
    /// refuse it.
    fn field_free(&self) -> bool {
        self.cutscene.is_none()
            && !self.world_menu_open()
            && matches!(&self.mode, Some(Mode::Play { state, session, .. })
                if session.playing && !state.chat_open() && !state.storage_pending()
                    && state.gameplay_presentation())
    }
    /// Enter the layout editor (refused during an event or chat typing).
    pub(crate) fn open_layout_editor(&mut self) -> bool {
        if self.layout_edit.is_some() || self.layout_drag.is_some() || !self.field_free() {
            return false;
        }
        let mut editor = Editor::new(self.layout_style(), self.hud_layout.clone());
        editor.selected = self.layout_style().elements().first().copied();
        self.layout_edit = Some(editor);
        clear_held_input(&mut self.keys, &mut self.autorun);
        self.orbit_drag = false;
        self.play_ui(Some(frontend::UiSound::MenuOpen));
        true
    }
    /// Leave the editor, keeping (and saving) its layout or undoing it.
    pub(crate) fn close_layout_editor(&mut self, keep: bool) {
        let Some(editor) = self.layout_edit.take() else {
            return;
        };
        let message = if keep {
            if &editor.layout == editor.original() {
                "HUD layout unchanged.".to_owned()
            } else {
                self.hud_layout = editor.layout;
                format!("HUD layout kept. {}", self.save_layout())
            }
        } else {
            "HUD layout changes undone.".to_owned()
        };
        self.play_ui(Some(if keep {
            frontend::UiSound::Confirm
        } else {
            frontend::UiSound::Cancel
        }));
        if let Some(Mode::Play { state, .. }) = &mut self.mode {
            state.show_notice(message);
        }
    }
    /// Save the layout beside the settings (interactive launches only).
    fn save_layout(&mut self) -> String {
        if !self.settings_enabled() {
            return "Applied for this session; this launch does not save settings.".into();
        }
        match hud_layout::save(&self.save_root(), &self.hud_layout) {
            Ok(path) => {
                log::info!("HUD layout saved to {}", path.display());
                "Saved.".into()
            }
            Err(error) => {
                log::warn!("HUD layout not saved: {error}");
                format!("Not saved: {error}")
            }
        }
    }
    /// Read `hud-layout.toml` with the settings.
    pub(crate) fn load_layout(&mut self) {
        let (layout, notice) = hud_layout::load(&self.save_root());
        if let Some(notice) = notice {
            log::warn!("HUD layout: {notice}; using the original places");
        } else if !layout.is_empty() {
            log::info!("HUD layout: {} loaded", hud_layout::FILE_NAME);
        }
        self.hud_layout = layout;
    }
    /// The Interface page's and Config's requests.
    pub(crate) fn apply_layout_requests(&mut self) {
        let requests = match &mut self.mode {
            Some(Mode::Play { state, .. }) => state.take_layout_requests(),
            _ => return,
        };
        for request in requests {
            match request {
                play::LayoutRequest::Edit => {
                    if !self.open_layout_editor() {
                        if let Some(Mode::Play { state, .. }) = &mut self.mode {
                            state.show_notice(
                                "Close the open window first to edit the HUD layout.".into(),
                            );
                        }
                    }
                }
                play::LayoutRequest::Reset => {
                    let style = self.layout_style();
                    let message = if self.hud_layout.reset_style(style) {
                        format!("HUD layout reset. {}", self.save_layout())
                    } else {
                        "The HUD layout is already the original.".into()
                    };
                    if let Some(Mode::Play { state, .. }) = &mut self.mode {
                        state.set_settings_status(Some(message));
                    }
                }
            }
        }
        // An event or a closed field ends editing (the changes are kept).
        if self.layout_edit.is_some()
            && (self.cutscene.is_some()
                || !matches!(&self.mode, Some(Mode::Play { session, .. }) if session.playing))
        {
            self.close_layout_editor(true);
        }
    }
    /// Ctrl+I (the Interface quick page) and Ctrl+L (the editor) in the
    /// field; `true` when the key was one of them.
    pub(crate) fn interface_shortcut(&mut self, key: KeyCode, repeat: bool) -> bool {
        if !self.target_modifiers.control_key() || !matches!(key, KeyCode::KeyI | KeyCode::KeyL) {
            return false;
        }
        if repeat {
            return true;
        }
        if key == KeyCode::KeyL {
            if !self.open_layout_editor() {
                self.play_ui(Some(frontend::UiSound::Error));
            }
            return true;
        }
        let free = self.cutscene.is_none() && !self.world_menu_open();
        let opened = match &mut self.mode {
            Some(Mode::Play { state, session, .. }) if free && session.playing => {
                state.open_interface_quick()
            }
            _ => false,
        };
        self.play_ui(Some(if opened {
            frontend::UiSound::MenuOpen
        } else {
            frontend::UiSound::Error
        }));
        if opened {
            clear_held_input(&mut self.keys, &mut self.autorun);
            self.orbit_drag = false;
        }
        true
    }
    /// A key while editing (every key belongs to the editor).
    pub(crate) fn layout_edit_key(&mut self, key: KeyCode, _repeat: bool) {
        // Ctrl+1..4 shows another hotbar set to place.
        if self.target_modifiers.control_key() {
            let set = [
                KeyCode::Digit1,
                KeyCode::Digit2,
                KeyCode::Digit3,
                KeyCode::Digit4,
            ]
            .iter()
            .position(|k| *k == key);
            if let (Some(set), Some(Mode::Play { state, .. })) = (set, &mut self.mode) {
                state.hotbar_select_set(set);
                return;
            }
            if key == KeyCode::KeyL {
                self.close_layout_editor(true);
                return;
            }
        }
        let Some(input) = hud_layout::key_input(key, self.target_modifiers.shift_key()) else {
            return;
        };
        let rects = self.layout_rects();
        let screen = self.layout_screen();
        let outcome = self
            .layout_edit
            .as_mut()
            .map_or(Outcome::None, |e| e.input(input, &rects, screen));
        match outcome {
            Outcome::Save => self.close_layout_editor(true),
            Outcome::Discard => self.close_layout_editor(false),
            Outcome::Changed => {
                if matches!(input, hud_layout::Input::Select(_)) {
                    self.play_ui(Some(frontend::UiSound::Cursor));
                }
            }
            Outcome::None => {}
        }
    }
    pub(crate) fn layout_edit_press(&mut self) {
        let (Some(point), true) = (self.pointer, self.focused && self.drawable) else {
            return;
        };
        let rects = self.layout_rects();
        if let Some(editor) = &mut self.layout_edit {
            if editor.press(point, &rects) {
                self.play_ui(Some(frontend::UiSound::Cursor));
            }
        }
    }
    /// The pointer moved: a dragged element follows. `true` while dragging.
    pub(crate) fn layout_edit_move(&mut self, point: (f32, f32)) -> bool {
        let editing = self.layout_edit.as_ref().is_some_and(Editor::dragging);
        if !editing && self.layout_drag.is_none() {
            return false;
        }
        let rects = self.layout_rects();
        let screen = self.layout_screen();
        let free = self.target_modifiers.shift_key();
        if let Some(editor) = self.layout_drag.as_mut().or(self.layout_edit.as_mut()) {
            editor.drag_to(point, &rects, screen, free);
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        true
    }
    pub(crate) fn layout_edit_release(&mut self) {
        if let Some(editor) = &mut self.layout_edit {
            editor.release();
        }
        // re844: an Alt+drag ends: the new place is kept and saved.
        if let Some(drag) = self.layout_drag.take() {
            if &drag.layout == drag.original() {
                return;
            }
            let label = drag.selected.map_or("Window", |e| e.label());
            self.hud_layout = drag.layout;
            let message = format!("{label} moved. {}", self.save_layout());
            self.play_ui(Some(frontend::UiSound::Confirm));
            if let Some(Mode::Play { state, .. }) = &mut self.mode {
                state.show_notice(message);
            }
        }
    }
    /// re844: Alt+press during play: start moving the HUD element or open
    /// window under the pointer (an event's window too). `true` when one
    /// was grabbed; a press elsewhere is an ordinary click.
    pub(crate) fn layout_drag_press(&mut self) -> bool {
        if self.layout_edit.is_some() || self.layout_drag.is_some() || self.front.is_some() {
            return false;
        }
        let playing = matches!(&self.mode, Some(Mode::Play { session, state, .. })
            if session.playing && !state.storage_pending());
        let (Some(point), true, true) = (self.pointer, playing, self.focused && self.drawable)
        else {
            return false;
        };
        let rects = self.layout_rects();
        let mut drag = Editor::new(self.layout_style(), self.hud_layout.clone());
        if !drag.press(point, &rects) {
            return false;
        }
        self.layout_drag = Some(drag);
        self.orbit_drag = false;
        self.play_ui(Some(frontend::UiSound::Cursor));
        true
    }
}
