//! re843: the player's HUD layout: the `hud-layout.toml` sidecar beside
//! `settings.toml` and `interface.toml`, and the in-game layout editor.
//!
//! The file is presentation only and never part of a save. Builds before
//! re843 do not know it and never read it; `settings.toml` and
//! `interface.toml` are untouched by it. An element without an entry is
//! drawn where its interface style puts it (an untouched layout is today's
//! HUD). Each entry is relative to a screen edge (see `ui::placement`), so
//! it survives resolution and HUD-scale changes.
//!
//! ```toml
//! version = 1
//!
//! [classic.party]
//! anchor = "bottom-right"   # top-left | top | top-right | left | centre | right | bottom-left | bottom | bottom-right
//! x = 12                    # from the anchor's edge (or the centre), UI units
//! y = 20
//!
//! [modern.hotbar1]
//! anchor = "bottom"
//! x = 0
//! y = 106
//! scale = 120               # Modern only, 50..200 percent
//! opacity = 80              # re844: Modern windows and the Classic log, 20..100 percent
//!
//! [classic.log]
//! anchor = "bottom-left"
//! x = 0
//! y = 0
//! width = 520               # re844: the Classic log's width (units, 160..)
//! lines = 10                # re844: and its lines (2..16)
//!
//! [modern.equipment]        # re844: the windows too (see `Window`)
//! anchor = "left"
//! x = 40
//! y = 0
//! ```
//!
//! re844: a section may hold only `width`/`lines`/`opacity` (a window
//! kept in its place but resized or faded); re843 builds skip those keys
//! and such sections (they need `anchor`, `x` and `y`).
use std::path::{Path, PathBuf};
use ui::placement::{
    anchor_name, parse_anchor, snap, EditOverlay, Element, Extra, Layout, LayoutRect, Placement,
    Style, LIMIT, LOG_LINES, LOG_WIDTH, OPACITY, SCALE_RANGE,
};
use winit::keyboard::KeyCode;

pub const FILE_NAME: &str = "hud-layout.toml";
pub const VERSION: u32 = 1;
/// Files larger than this are refused.
const MAX_BYTES: usize = 64 * 1024;

pub fn path_in(root: &Path) -> PathBuf {
    root.join(FILE_NAME)
}

/// The file's text for `layout` (Classic entries first, then Modern).
pub fn serialize(layout: &Layout) -> String {
    let mut out = String::from(
        "# Tears of Altana Offline HUD layout: where the HUD's windows were moved.\n# Presentation only, never part of a save; delete the file (or Reset HUD layout) for the original places.\nversion = 1\n",
    );
    for element in layout.elements() {
        out.push_str(&format!("\n[{}.{}]\n", element.style().id(), element.id()));
        if let Some(p) = layout.get(element) {
            out.push_str(&format!(
                "anchor = \"{}\"\nx = {}\ny = {}\n",
                anchor_name(p.h, p.v),
                p.x,
                p.y
            ));
            if element.scalable() && p.scale != 100 {
                out.push_str(&format!("scale = {}\n", p.scale));
            }
        }
        let extra = layout.extra(element);
        if let Some(w) = extra.width {
            out.push_str(&format!("width = {w}\n"));
        }
        if let Some(l) = extra.lines {
            out.push_str(&format!("lines = {l}\n"));
        }
        if let Some(o) = extra.opacity {
            out.push_str(&format!("opacity = {o}\n"));
        }
    }
    out
}

#[derive(Default)]
struct Entry {
    anchor: Option<(ui::placement::Edge, ui::placement::Edge)>,
    x: Option<i32>,
    y: Option<i32>,
    scale: Option<u16>,
    width: Option<i32>,
    lines: Option<u8>,
    opacity: Option<u8>,
    bad: bool,
}

/// Read the file's text. Unknown sections and keys are skipped (a later
/// build's additions); an entry with a bad or missing value is left out
/// (that element keeps its own place). A newer version is refused whole.
pub fn parse(text: &str) -> Result<Layout, String> {
    let mut version = None;
    let mut entries: Vec<(Element, Entry)> = Vec::new();
    let mut section: Option<Option<usize>> = None;
    for (n, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            let element = name.trim().split_once('.').and_then(|(style, id)| {
                let style = match style {
                    "classic" => Style::Classic,
                    "modern" => Style::Modern,
                    _ => return None,
                };
                Element::from_id(style, id)
            });
            section = Some(element.map(|e| {
                entries.retain(|(x, _)| *x != e);
                entries.push((e, Entry::default()));
                entries.len() - 1
            }));
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("line {} is not `key = value`", n + 1));
        };
        let (key, value) = (key.trim(), value.trim());
        let Some(section) = section else {
            if key == "version" {
                version = Some(
                    value
                        .parse::<u32>()
                        .map_err(|_| format!("line {}: bad version", n + 1))?,
                );
            }
            continue;
        };
        let Some(i) = section else {
            continue;
        };
        let entry = &mut entries[i].1;
        let int = |v: &str| v.parse::<i32>().ok().filter(|v| v.abs() <= LIMIT);
        match key {
            "anchor" => {
                entry.anchor = value
                    .strip_prefix('"')
                    .and_then(|v| v.strip_suffix('"'))
                    .and_then(parse_anchor);
                entry.bad |= entry.anchor.is_none();
            }
            "x" => {
                entry.x = int(value);
                entry.bad |= entry.x.is_none();
            }
            "y" => {
                entry.y = int(value);
                entry.bad |= entry.y.is_none();
            }
            "width" => {
                entry.width = value
                    .parse::<i32>()
                    .ok()
                    .filter(|w| (LOG_WIDTH.0..=LOG_WIDTH.1).contains(w));
                entry.bad |= entry.width.is_none();
            }
            "lines" => {
                entry.lines = value
                    .parse::<u8>()
                    .ok()
                    .filter(|l| (LOG_LINES.0..=LOG_LINES.1).contains(l));
                entry.bad |= entry.lines.is_none();
            }
            "opacity" => {
                entry.opacity = value
                    .parse::<u8>()
                    .ok()
                    .filter(|o| (OPACITY.0..=OPACITY.1).contains(o));
                entry.bad |= entry.opacity.is_none();
            }
            "scale" => {
                entry.scale = value
                    .parse::<u16>()
                    .ok()
                    .filter(|s| (SCALE_RANGE.0..=SCALE_RANGE.1).contains(s));
                entry.bad |= entry.scale.is_none();
            }
            _ => {}
        }
    }
    match version {
        Some(VERSION) => {}
        Some(v) if v > VERSION => return Err(format!("is version {v}, newer than this engine")),
        Some(v) => return Err(format!("has an unknown version {v}")),
        None => return Err("has no version".into()),
    }
    let mut layout = Layout::default();
    for (element, e) in entries {
        if e.bad {
            continue;
        }
        if let (Some((h, v)), Some(x), Some(y)) = (e.anchor, e.x, e.y) {
            let scale = if element.scalable() {
                e.scale.unwrap_or(100)
            } else {
                100
            };
            layout.set(element, Placement { h, v, x, y, scale });
        } else if e.anchor.is_some() || e.x.is_some() || e.y.is_some() {
            // A partial place is no place (the element keeps its own).
            continue;
        }
        layout.set_extra(
            element,
            Extra {
                width: e.width,
                lines: e.lines,
                opacity: e.opacity,
            },
        );
    }
    Ok(layout)
}

/// Read `root/hud-layout.toml`: none is the empty layout, silently; a bad
/// file is the empty layout with a notice (the file is left as it is).
pub fn load(root: &Path) -> (Layout, Option<String>) {
    match std::fs::read(path_in(root)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Layout::default(), None),
        Err(e) => (
            Layout::default(),
            Some(format!("{FILE_NAME} could not be read ({e})")),
        ),
        Ok(bytes) if bytes.len() > MAX_BYTES => (
            Layout::default(),
            Some(format!("{FILE_NAME} is larger than 64 KiB")),
        ),
        Ok(bytes) => match String::from_utf8(bytes).map_err(|_| "is not UTF-8 text".to_owned()) {
            Ok(text) => match parse(&text) {
                Ok(layout) => (layout, None),
                Err(reason) => (Layout::default(), Some(format!("{FILE_NAME} {reason}"))),
            },
            Err(reason) => (Layout::default(), Some(format!("{FILE_NAME} {reason}"))),
        },
    }
}

/// Write `root/hud-layout.toml` atomically; an empty layout removes it.
pub fn save(root: &Path, layout: &Layout) -> Result<PathBuf, String> {
    let path = path_in(root);
    if layout.is_empty() {
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Remove {}: {e}", path.display())),
        }
        return Ok(path);
    }
    std::fs::create_dir_all(root).map_err(|e| format!("Create {}: {e}", root.display()))?;
    let temp = root.join(format!("{FILE_NAME}.tmp"));
    std::fs::write(&temp, serialize(layout))
        .map_err(|e| format!("Write {}: {e}", temp.display()))?;
    std::fs::rename(&temp, &path).map_err(|e| format!("Replace {}: {e}", path.display()))?;
    Ok(path)
}

/// One editor input, from keys, pad buttons or the pointer's wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// Select the next (true) or previous element.
    Select(bool),
    /// Move the selected element by whole units.
    Nudge(i32, i32),
    /// Put the selected element back in its own place.
    Reset,
    /// Every element of the style back (asks a second press).
    ResetAll,
    /// Grow (true) or shrink the selected element (Modern; the Classic
    /// log: a line more or less).
    Scale(bool),
    /// re844: the Classic log's width by whole units.
    Widen(i32),
    /// re844: more (true) or less opaque (Modern elements, Classic log).
    Opacity(bool),
    /// Keep the changes and leave.
    Save,
    /// Undo every change since entering and leave.
    Discard,
}

/// The editor's keys: arrows (Shift: 10 units), Tab / Shift+Tab and Page
/// Up/Down, Backspace/Delete, Home, +/-, Enter and Esc. The pad presses
/// the same keys (`gamepad::layout_edit_key`).
pub fn key_input(key: KeyCode, shift: bool) -> Option<Input> {
    let step = if shift { 10 } else { 1 };
    Some(match key {
        KeyCode::ArrowLeft => Input::Nudge(-step, 0),
        KeyCode::ArrowRight => Input::Nudge(step, 0),
        KeyCode::ArrowUp => Input::Nudge(0, -step),
        KeyCode::ArrowDown => Input::Nudge(0, step),
        KeyCode::Tab => Input::Select(!shift),
        KeyCode::PageDown => Input::Select(true),
        KeyCode::PageUp => Input::Select(false),
        KeyCode::Backspace | KeyCode::Delete => Input::Reset,
        KeyCode::Home => Input::ResetAll,
        KeyCode::Equal | KeyCode::NumpadAdd => Input::Scale(true),
        KeyCode::Minus | KeyCode::NumpadSubtract => Input::Scale(false),
        KeyCode::Comma => Input::Widen(-8 * step),
        KeyCode::Period => Input::Widen(8 * step),
        KeyCode::BracketLeft => Input::Opacity(false),
        KeyCode::BracketRight => Input::Opacity(true),
        KeyCode::Enter | KeyCode::NumpadEnter => Input::Save,
        KeyCode::Escape => Input::Discard,
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    None,
    /// The selection, the layout or the status changed.
    Changed,
    /// Leave, keeping the editor's layout.
    Save,
    /// Leave, back to the layout it started from.
    Discard,
}

pub const HELP: &str = "Drag, or arrows / D-pad to move (Shift: x10). Tab or LB/RB: next window. Backspace or X: reset it; Home or Select twice: reset all. +/- or LT/RT: size and text size (Modern; Classic log: lines), , and . or its right edge: width (log), [ ] opacity. Enter or A: keep. Esc or B: undo and leave.";

/// re844: what a pointer drag does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grab {
    Move,
    /// The Classic log's right edge (its width): the press's x and the
    /// width then (units).
    Width(f32, i32),
    /// The Classic log's top edge (its lines): the press's y and the
    /// lines then.
    Lines(f32, u8),
}

/// The layout editor's state (the HUD draws its overlay).
#[derive(Clone, Debug, PartialEq)]
pub struct Editor {
    pub style: Style,
    pub layout: Layout,
    original: Layout,
    pub selected: Option<Element>,
    drag: Option<(Element, (f32, f32), Grab)>,
    confirm_reset_all: bool,
    status: Option<String>,
}

impl Editor {
    pub fn new(style: Style, layout: Layout) -> Self {
        Self {
            style,
            original: layout.clone(),
            layout,
            selected: None,
            drag: None,
            confirm_reset_all: false,
            status: None,
        }
    }
    /// The layout the editor started from.
    pub fn original(&self) -> &Layout {
        &self.original
    }
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    pub fn overlay(&self, extra: Vec<(Element, (i32, i32, i32, i32))>) -> EditOverlay {
        EditOverlay {
            selected: self.selected,
            help: HELP.into(),
            status: self.status.clone(),
            extra,
        }
    }
    fn shown<'a>(&self, rects: &'a [LayoutRect]) -> Vec<&'a LayoutRect> {
        rects
            .iter()
            .filter(|r| r.element.style() == self.style)
            .collect()
    }
    /// Set `element`'s placement so it sits at `pos` (screen pixels).
    fn place(&mut self, r: &LayoutRect, pos: (f32, f32), screen: (f32, f32)) {
        let u = r.unit.max(0.01);
        let scale = self.layout.get(r.element).map_or(100, |p| p.scale);
        let p = Placement::from_rect(
            (pos.0 / u, pos.1 / u),
            (r.rect.2 / u, r.rect.3 / u),
            (screen.0 / u, screen.1 / u),
            scale,
        );
        self.layout.set(r.element, p);
    }
    /// One input with this frame's drawn `rects` on a `screen` (pixels).
    pub fn input(&mut self, input: Input, rects: &[LayoutRect], screen: (f32, f32)) -> Outcome {
        if input != Input::ResetAll {
            self.confirm_reset_all = false;
        }
        let shown = self.shown(rects);
        let current = self
            .selected
            .and_then(|e| shown.iter().find(|r| r.element == e).copied());
        match input {
            Input::Save => return Outcome::Save,
            Input::Discard => {
                self.layout = self.original.clone();
                return Outcome::Discard;
            }
            Input::Select(forward) => {
                if shown.is_empty() {
                    return Outcome::None;
                }
                let n = shown.len();
                let at = current.and_then(|c| shown.iter().position(|r| r.element == c.element));
                let next = match (at, forward) {
                    (None, true) => 0,
                    (None, false) => n - 1,
                    (Some(i), true) => (i + 1) % n,
                    (Some(i), false) => (i + n - 1) % n,
                };
                self.selected = Some(shown[next].element);
                self.status = None;
            }
            Input::Nudge(dx, dy) => {
                let Some(r) = current.copied().or_else(|| shown.first().copied().copied()) else {
                    return Outcome::None;
                };
                self.selected = Some(r.element);
                let pos = (r.rect.0 + dx as f32 * r.unit, r.rect.1 + dy as f32 * r.unit);
                self.place(&r, pos, screen);
                self.status = None;
            }
            Input::Reset => {
                let Some(e) = self.selected else {
                    return Outcome::None;
                };
                self.layout.reset(e);
                self.status = Some(format!("{} is back in its own place.", e.label()));
            }
            Input::ResetAll => {
                if self.confirm_reset_all {
                    self.layout.reset_style(self.style);
                    self.confirm_reset_all = false;
                    self.status = Some("Every window is back in its own place.".into());
                } else {
                    self.confirm_reset_all = true;
                    self.status = Some(
                        "Press Home (or Select) again to put every window back in its own place."
                            .into(),
                    );
                }
            }
            Input::Scale(up) if current.is_some_and(|r| r.element.resizable()) => {
                let r = *current.unwrap();
                let lines = self.log_lines(r.element);
                self.resize(
                    r.element,
                    None,
                    Some(if up { lines + 1 } else { lines - 1 }),
                );
            }
            Input::Widen(by) => {
                let Some(r) = current.copied() else {
                    return Outcome::None;
                };
                if !r.element.widens() {
                    self.status = Some("Only the log changes its width here.".into());
                    return Outcome::Changed;
                }
                let width = (r.rect.2 / r.unit.max(0.01)).round() as i32 + by;
                self.resize(r.element, Some(width), None);
            }
            Input::Opacity(up) => {
                let Some(r) = current.copied() else {
                    return Outcome::None;
                };
                if !r.element.fades() {
                    self.status = Some("Classic windows keep the client's look.".into());
                    return Outcome::Changed;
                }
                let mut extra = self.layout.extra(r.element);
                let now = extra.opacity.unwrap_or(100);
                let (lo, hi, by) = OPACITY;
                extra.opacity = Some(if up {
                    now.saturating_add(by).min(hi)
                } else {
                    now.saturating_sub(by).max(lo)
                });
                self.layout.set_extra(r.element, extra);
                self.status = Some(format!(
                    "{}: opacity {}%",
                    r.element.label(),
                    extra.opacity.unwrap_or(100)
                ));
            }
            Input::Scale(up) => {
                let Some(r) = current.copied() else {
                    return Outcome::None;
                };
                if !r.element.scalable() {
                    self.status = Some("Classic windows keep the client's size.".into());
                    return Outcome::Changed;
                }
                if self.layout.get(r.element).is_none() {
                    self.place(&r, (r.rect.0, r.rect.1), screen);
                }
                let mut p = *self.layout.get(r.element).unwrap();
                let (lo, hi, by) = SCALE_RANGE;
                p.scale = if up {
                    p.scale.saturating_add(by).min(hi)
                } else {
                    p.scale.saturating_sub(by).max(lo)
                };
                self.layout.set(r.element, p);
                self.status = Some(format!("{}: {}%", r.element.label(), p.scale));
            }
        }
        Outcome::Changed
    }
    /// re844: the Classic log's lines now (its own 8 when not resized).
    fn log_lines(&self, element: Element) -> u8 {
        self.layout
            .extra(element)
            .lines
            .unwrap_or(ui::field::LOG_LINES as u8)
    }
    /// re844: the Classic log's width (units) and lines, within bounds.
    fn resize(&mut self, element: Element, width: Option<i32>, lines: Option<u8>) {
        let mut extra = self.layout.extra(element);
        if let Some(w) = width {
            extra.width = Some(w.clamp(LOG_WIDTH.0, LOG_WIDTH.1));
        }
        if let Some(l) = lines {
            extra.lines = Some(l.clamp(LOG_LINES.0, LOG_LINES.1));
        }
        self.layout.set_extra(element, extra);
        let extra = self.layout.extra(element);
        self.status = Some(if element.resizable() {
            format!(
                "{}: {} lines{}",
                element.label(),
                extra.lines.unwrap_or(ui::field::LOG_LINES as u8),
                extra.width.map_or(String::new(), |w| format!(", {w} wide"))
            )
        } else {
            format!(
                "{}: {} wide (+ and - change its text size)",
                element.label(),
                extra.width.map_or("its own".to_string(), |w| w.to_string())
            )
        });
    }
    /// A pointer press: select the element under it and start dragging
    /// (re844: the Classic log's right or top edge resizes it).
    pub fn press(&mut self, point: (f32, f32), rects: &[LayoutRect]) -> bool {
        let hit = self.shown(rects).into_iter().rev().find(|r| {
            let (x, y, w, h) = r.rect;
            point.0 >= x && point.1 >= y && point.0 < x + w && point.1 < y + h
        });
        match hit {
            Some(r) => {
                self.selected = Some(r.element);
                let edge = 6. * r.unit.max(0.01);
                let grab = if !r.element.widens() {
                    Grab::Move
                } else if point.0 >= r.rect.0 + r.rect.2 - edge {
                    Grab::Width(point.0, (r.rect.2 / r.unit.max(0.01)).round() as i32)
                } else if r.element.resizable() && point.1 < r.rect.1 + edge {
                    Grab::Lines(point.1, self.log_lines(r.element))
                } else {
                    Grab::Move
                };
                self.drag = Some((r.element, (point.0 - r.rect.0, point.1 - r.rect.1), grab));
                self.confirm_reset_all = false;
                self.status = None;
                true
            }
            None => false,
        }
    }
    /// The pointer moved while dragging: the element follows, snapping to
    /// the screen's edges and centre lines and to the other elements
    /// (unless `free`).
    pub fn drag_to(
        &mut self,
        point: (f32, f32),
        rects: &[LayoutRect],
        screen: (f32, f32),
        free: bool,
    ) -> bool {
        let Some((element, grab, kind)) = self.drag else {
            return false;
        };
        let shown = self.shown(rects);
        let Some(r) = shown
            .iter()
            .find(|r| r.element == element)
            .copied()
            .copied()
        else {
            return false;
        };
        let u = r.unit.max(0.01);
        match kind {
            Grab::Move => {}
            Grab::Width(x, width) => {
                let width = width + ((point.0 - x) / u).round() as i32;
                self.resize(element, Some(width), None);
                return true;
            }
            Grab::Lines(y, lines) => {
                // A row's height as drawn (the log's text size): the frame
                // is 6 units taller than its rows.
                let shown = f32::from(self.log_lines(element).max(1));
                let row = ((r.rect.3 / u - 6.) / shown).clamp(12., 32.);
                let rows = ((y - point.1) / (row * u)).round() as i32;
                let lines = (i32::from(lines) + rows).clamp(1, 99) as u8;
                self.resize(element, None, Some(lines));
                return true;
            }
        }
        let mut pos = (point.0 - grab.0, point.1 - grab.1);
        if !free {
            let others: Vec<_> = shown
                .iter()
                .filter(|o| o.element != element)
                .map(|o| o.rect)
                .collect();
            pos = snap(pos, (r.rect.2, r.rect.3), &others, screen, 8. * r.unit);
        }
        self.place(&r, pos, screen);
        true
    }
    pub fn release(&mut self) -> bool {
        self.drag.take().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::placement::Edge;

    fn rect(element: Element, rect: (f32, f32, f32, f32), unit: f32) -> LayoutRect {
        LayoutRect {
            element,
            rect,
            unit,
        }
    }

    #[test]
    fn layout_file_round_trips_and_skips_what_it_does_not_know() {
        let mut l = Layout::default();
        l.set(
            Element::ClassicParty,
            Placement {
                h: Edge::End,
                v: Edge::End,
                x: 12,
                y: -20,
                scale: 100,
            },
        );
        l.set(
            Element::ModernHotbar(2),
            Placement {
                h: Edge::Centre,
                v: Edge::Start,
                x: 0,
                y: 40,
                scale: 130,
            },
        );
        let text = serialize(&l);
        assert!(text.contains("[classic.party]\nanchor = \"bottom-right\"\nx = 12\ny = -20\n"));
        assert!(text.contains("[modern.hotbar3]\nanchor = \"top\"\nx = 0\ny = 40\nscale = 130\n"));
        assert_eq!(parse(&text), Ok(l.clone()));
        // A later build's sections and keys are skipped; a bad value
        // drops only its element; a Classic scale is ignored.
        let later = format!(
            "{text}\n[classic.compass]\nanchor = \"top\"\nx = 1\ny = 2\n[modern.party]\nanchor = \"left\"\nx = 3\ny = 4\nopacity = 80\n[classic.log]\nanchor = \"nowhere\"\nx = 1\ny = 1\n[classic.target]\nanchor = \"top\"\nx = 1\ny = 99999\n[classic.cast]\nanchor = \"top\"\nx = 5\ny = 6\nscale = 150\n[modern.log]\nanchor = \"left\"\nx = 1\ny = 1\nscale = 500\n"
        );
        let read = parse(&later).unwrap();
        assert_eq!(
            read.get(Element::ClassicParty),
            l.get(Element::ClassicParty)
        );
        assert_eq!(
            read.get(Element::ModernParty).map(|p| (p.x, p.y)),
            Some((3, 4))
        );
        assert!(read.get(Element::ClassicLog).is_none());
        assert!(read.get(Element::ClassicTarget).is_none());
        assert_eq!(read.get(Element::ClassicCast).map(|p| p.scale), Some(100));
        assert!(read.get(Element::ModernLog).is_none());
        // Versions: missing, newer and older are refused whole.
        assert!(parse("[classic.party]\nanchor = \"top\"\nx = 1\ny = 1\n").is_err());
        assert!(parse("version = 2\n").unwrap_err().contains("newer"));
        assert!(parse("version = 0\n").is_err());
        assert!(parse("version = 1\nnonsense\n").is_err());
        assert_eq!(parse("version = 1\n"), Ok(Layout::default()));
        assert_eq!(parse(&serialize(&Layout::default())), Ok(Layout::default()));
    }

    #[test]
    fn layout_file_saves_atomically_beside_the_settings_and_empty_removes_it() {
        let root = std::env::temp_dir().join(format!("ffxi-hud-layout-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(load(&root), (Layout::default(), None));
        let mut l = Layout::default();
        l.set(
            Element::ClassicLog,
            Placement {
                h: Edge::Start,
                v: Edge::End,
                x: 30,
                y: 4,
                scale: 100,
            },
        );
        let path = save(&root, &l).unwrap();
        assert_eq!(path, root.join("hud-layout.toml"));
        assert!(!root.join("hud-layout.toml.tmp").exists());
        assert_eq!(load(&root), (l, None));
        // Nothing of it reaches settings.toml or interface.toml.
        assert!(!root.join("settings.toml").exists() && !root.join("interface.toml").exists());
        std::fs::write(root.join(FILE_NAME), "version = 7\n").unwrap();
        let (bad, notice) = load(&root);
        assert!(bad.is_empty() && notice.unwrap().contains("newer"));
        save(&root, &Layout::default()).unwrap();
        assert!(!path.exists());
        save(&root, &Layout::default()).unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn editor_selects_nudges_drags_snaps_scales_resets_and_discards() {
        let screen = (1280., 720.);
        // Classic at 2 px per unit (2560x1440 would be 2560 px wide; here
        // a 1280x720 screen of 640x360 units).
        let rects = [
            rect(Element::ClassicParty, (1000., 560., 200., 120.), 2.),
            rect(Element::ClassicLog, (16., 600., 900., 100.), 2.),
            rect(Element::ModernParty, (0., 0., 10., 10.), 1.),
        ];
        let mut e = Editor::new(Style::Classic, Layout::default());
        assert_eq!(
            e.input(Input::Select(true), &rects, screen),
            Outcome::Changed
        );
        assert_eq!(e.selected, Some(Element::ClassicParty));
        e.input(Input::Select(true), &rects, screen);
        assert_eq!(
            e.selected,
            Some(Element::ClassicLog),
            "other styles skipped"
        );
        e.input(Input::Select(true), &rects, screen);
        assert_eq!(e.selected, Some(Element::ClassicParty));
        // Nudge: one unit is 2 px; measured from the bottom-right.
        e.input(Input::Nudge(-10, 0), &rects, screen);
        let p = *e.layout.get(Element::ClassicParty).unwrap();
        assert_eq!((p.h, p.v, p.x, p.y), (Edge::End, Edge::End, 50, 20));
        // Classic windows do not scale.
        e.input(Input::Scale(true), &rects, screen);
        assert_eq!(e.layout.get(Element::ClassicParty).unwrap().scale, 100);
        // Drag the party list near the log's right edge: it snaps there.
        assert!(e.press((1100., 600.), &rects));
        assert!(e.dragging());
        e.drag_to((1015., 300.), &rects, screen, false);
        let p = *e.layout.get(Element::ClassicParty).unwrap();
        // grab (100, 40): pos (915, 260) snaps to the log's right (916).
        let at = p.resolve((100., 60.), (640., 360.));
        assert_eq!(at, (458., 130.));
        // Free (Shift): no snapping.
        e.drag_to((1015., 300.), &rects, screen, true);
        let at = e
            .layout
            .get(Element::ClassicParty)
            .unwrap()
            .resolve((100., 60.), (640., 360.));
        assert_eq!(at, (457., 130.));
        assert!(e.release() && !e.release());
        assert!(!e.press((5., 5.), &rects), "a Modern rect is not Classic's");
        // Reset one; reset all asks twice.
        e.input(Input::Reset, &rects, screen);
        assert!(e.layout.is_empty());
        e.input(Input::Nudge(0, -5), &rects, screen);
        e.input(Input::Select(true), &rects, screen);
        e.input(Input::Nudge(0, -5), &rects, screen);
        assert!(e.layout.get(Element::ClassicLog).is_some());
        e.input(Input::ResetAll, &rects, screen);
        assert!(!e.layout.is_empty());
        e.input(Input::ResetAll, &rects, screen);
        assert!(e.layout.is_empty());
        // Discard returns to what it started with.
        e.input(Input::Nudge(3, 3), &rects, screen);
        assert_eq!(e.input(Input::Discard, &rects, screen), Outcome::Discard);
        assert_eq!(&e.layout, e.original());
        // Modern elements scale in steps, within 50..200 %.
        let mut m = Editor::new(Style::Modern, Layout::default());
        m.input(Input::Select(true), &rects, screen);
        for _ in 0..20 {
            m.input(Input::Scale(true), &rects, screen);
        }
        assert_eq!(m.layout.get(Element::ModernParty).unwrap().scale, 200);
        for _ in 0..20 {
            m.input(Input::Scale(false), &rects, screen);
        }
        assert_eq!(m.layout.get(Element::ModernParty).unwrap().scale, 50);
        assert_eq!(m.input(Input::Save, &rects, screen), Outcome::Save);
        assert_eq!(
            key_input(KeyCode::ArrowLeft, true),
            Some(Input::Nudge(-10, 0))
        );
        assert_eq!(key_input(KeyCode::Tab, true), Some(Input::Select(false)));
        assert_eq!(key_input(KeyCode::KeyW, false), None);
    }

    /// The sections and `anchor`/`x`/`y` a re843 build reads from a file
    /// (its 19 element ids; a section needs all three keys; unknown keys
    /// and sections are skipped), as (section, anchor, x, y).
    fn re843_reads(text: &str) -> Vec<(String, String, i32, i32)> {
        const IDS: [&str; 19] = [
            "classic.party",
            "classic.log",
            "classic.target",
            "classic.status",
            "classic.cast",
            "classic.map",
            "classic.menus",
            "modern.hotbar1",
            "modern.hotbar2",
            "modern.hotbar3",
            "modern.hotbar4",
            "modern.party",
            "modern.target",
            "modern.log",
            "modern.minimap",
            "modern.gauges",
            "modern.trust",
            "modern.buffs",
            "modern.quick",
        ];
        let mut out = Vec::new();
        let mut section: Option<String> = None;
        let mut entry: (Option<String>, Option<i32>, Option<i32>) = (None, None, None);
        let mut flush =
            |section: &Option<String>, entry: &mut (Option<String>, Option<i32>, Option<i32>)| {
                if let (Some(s), (Some(a), Some(x), Some(y))) = (section, entry.clone()) {
                    if IDS.contains(&s.as_str()) {
                        out.push((s.clone(), a, x, y));
                    }
                }
                *entry = (None, None, None);
            };
        for line in text.lines() {
            let line = line.split('#').next().unwrap().trim();
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                flush(&section, &mut entry);
                section = Some(name.to_string());
                continue;
            }
            match line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
                Some(("anchor", v)) => entry.0 = Some(v.trim_matches('"').to_string()),
                Some(("x", v)) => entry.1 = v.parse().ok(),
                Some(("y", v)) => entry.2 = v.parse().ok(),
                _ => {}
            }
        }
        flush(&section, &mut entry);
        out
    }

    /// re844: sizes, opacities and windows round-trip; an extras-only
    /// section is read; a re843 build reads the same places it knows and
    /// none of the new sections.
    #[test]
    fn re844_extras_and_windows_round_trip_and_re843_reads_only_its_own() {
        use ui::placement::Window;
        let mut l = Layout::default();
        let p = Placement {
            h: Edge::Start,
            v: Edge::End,
            x: 4,
            y: 6,
            scale: 100,
        };
        l.set(Element::ClassicLog, p);
        l.set_extra(
            Element::ClassicLog,
            Extra {
                width: Some(520),
                lines: Some(10),
                opacity: Some(70),
            },
        );
        l.set(Element::ClassicWindow(Window::Equipment), p);
        l.set(
            Element::ModernWindow(Window::Status),
            Placement { scale: 120, ..p },
        );
        l.set_extra(
            Element::ModernWindow(Window::Shop),
            Extra {
                opacity: Some(60),
                ..Extra::default()
            },
        );
        l.set(Element::ModernParty, p);
        let text = serialize(&l);
        assert!(text.contains("[classic.log]\nanchor = \"bottom-left\"\nx = 4\ny = 6\nwidth = 520\nlines = 10\nopacity = 70\n"), "{text}");
        assert!(text.contains("[modern.shop]\nopacity = 60\n"), "{text}");
        assert!(text.contains("[classic.equipment]\n"));
        assert!(text.contains("[modern.status_window]\n"));
        assert_eq!(parse(&text), Ok(l.clone()));
        // Every window id is distinct within its style and reads back.
        for style in [Style::Classic, Style::Modern] {
            let mut ids: Vec<_> = style.elements().iter().map(|e| e.id()).collect();
            let n = ids.len();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), n, "{style:?}");
        }
        // A re843 build: the log and the Modern party list at the same
        // places, no window section.
        let old = re843_reads(&text);
        assert_eq!(
            old,
            vec![
                ("classic.log".into(), "bottom-left".into(), 4, 6),
                ("modern.party".into(), "bottom-left".into(), 4, 6),
            ]
        );
        // Bad sizes drop the element; a partial place is no place.
        let bad = "version = 1\n[classic.log]\nwidth = 9\n[modern.log]\nopacity = 5\n[modern.party]\nanchor = \"top\"\nopacity = 50\n";
        let read = parse(bad).unwrap();
        assert!(read.is_empty(), "{read:?}");
        // Opacity on a Classic window other than the log is ignored;
        // 100 % is the default (not stored).
        let mut o = Layout::default();
        o.set_extra(
            Element::ClassicParty,
            Extra {
                opacity: Some(50),
                ..Extra::default()
            },
        );
        o.set_extra(
            Element::ModernLog,
            Extra {
                opacity: Some(100),
                ..Extra::default()
            },
        );
        assert!(o.is_empty());
        // Reset forgets the size and the opacity too.
        assert!(l.reset(Element::ClassicLog));
        assert_eq!(l.extra(Element::ClassicLog), Extra::default());
        assert!(l.reset(Element::ModernWindow(Window::Shop)));
        assert!(l.reset_style(Style::Modern) && l.reset_style(Style::Classic));
        assert!(l.is_empty());
    }

    /// re844: the editor resizes the Classic log (keys and edge drags),
    /// fades Modern elements and the Classic log, and refuses both for
    /// other Classic windows.
    #[test]
    fn editor_resizes_the_classic_log_and_sets_opacity() {
        use ui::placement::Window;
        let screen = (1280., 720.);
        // A 2 px per unit screen: the log 600 units (1200 px) wide.
        let rects = [
            rect(Element::ClassicLog, (32., 452., 1200., 268.), 2.),
            rect(
                Element::ClassicWindow(Window::Shop),
                (100., 100., 300., 200.),
                2.,
            ),
            rect(
                Element::ModernWindow(Window::Items),
                (0., 0., 100., 100.),
                1.,
            ),
        ];
        let mut e = Editor::new(Style::Classic, Layout::default());
        e.input(Input::Select(true), &rects, screen);
        assert_eq!(e.selected, Some(Element::ClassicLog));
        e.input(Input::Scale(true), &rects, screen);
        e.input(Input::Scale(true), &rects, screen);
        assert_eq!(e.layout.extra(Element::ClassicLog).lines, Some(10));
        for _ in 0..20 {
            e.input(Input::Scale(true), &rects, screen);
        }
        assert_eq!(e.layout.extra(Element::ClassicLog).lines, Some(16));
        e.input(Input::Widen(-80), &rects, screen);
        assert_eq!(e.layout.extra(Element::ClassicLog).width, Some(520));
        e.input(Input::Widen(-9000), &rects, screen);
        assert_eq!(e.layout.extra(Element::ClassicLog).width, Some(160));
        e.input(Input::Opacity(false), &rects, screen);
        assert_eq!(e.layout.extra(Element::ClassicLog).opacity, Some(90));
        // The right edge drags the width, the top edge the lines.
        let mut d = Editor::new(Style::Classic, Layout::default());
        assert!(d.press((1230., 600.), &rects));
        d.drag_to((1030., 600.), &rects, screen, false);
        assert_eq!(d.layout.extra(Element::ClassicLog).width, Some(500));
        assert!(d.layout.get(Element::ClassicLog).is_none(), "not moved");
        d.release();
        assert!(d.press((400., 454.), &rects));
        d.drag_to((400., 454. - 64.), &rects, screen, false);
        assert_eq!(d.layout.extra(Element::ClassicLog).lines, Some(10));
        d.release();
        // Inside: a move.
        assert!(d.press((400., 600.), &rects));
        d.drag_to((420., 600.), &rects, screen, true);
        assert!(d.layout.get(Element::ClassicLog).is_some());
        d.release();
        // Classic windows keep their size and look.
        let mut w = Editor::new(Style::Classic, Layout::default());
        assert!(w.press((150., 150.), &rects));
        w.release();
        assert_eq!(w.selected, Some(Element::ClassicWindow(Window::Shop)));
        w.input(Input::Opacity(false), &rects, screen);
        w.input(Input::Widen(8), &rects, screen);
        w.input(Input::Scale(true), &rects, screen);
        assert!(w.layout.is_empty());
        // The Modern log's width is set too (its size stays its scale).
        let mut ml = Editor::new(Style::Modern, Layout::default());
        ml.selected = Some(Element::ModernLog);
        let log = [LayoutRect {
            element: Element::ModernLog,
            rect: (12., 500., 330., 142.),
            unit: 1.,
        }];
        ml.input(Input::Widen(80), &log, screen);
        assert_eq!(ml.layout.extra(Element::ModernLog).width, Some(410));
        assert_eq!(ml.layout.extra(Element::ModernLog).lines, None);
        ml.input(Input::Scale(true), &log, screen);
        assert_eq!(ml.layout.get(Element::ModernLog).unwrap().scale, 110);
        // A Modern window fades and scales.
        let mut m = Editor::new(Style::Modern, Layout::default());
        m.input(Input::Select(true), &rects, screen);
        for _ in 0..12 {
            m.input(Input::Opacity(false), &rects, screen);
        }
        let items = Element::ModernWindow(Window::Items);
        assert_eq!(m.layout.extra(items).opacity, Some(20));
        m.input(Input::Opacity(true), &rects, screen);
        assert_eq!(m.layout.opacity(items), Some(0.3));
        m.input(Input::Scale(true), &rects, screen);
        assert_eq!(m.layout.get(items).unwrap().scale, 110);
        assert_eq!(
            key_input(KeyCode::BracketLeft, false),
            Some(Input::Opacity(false))
        );
        assert_eq!(key_input(KeyCode::Period, true), Some(Input::Widen(80)));
    }
}
