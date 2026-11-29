//! The launcher's look: the logo's gold and crystal blue on a dark night
//! blue, Fira Sans Condensed (bundled with the engine's ui crate), rounded
//! translucent panels, and a few painted widgets.
use eframe::egui::{
    self, epaint, vec2, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily,
    FontId, Margin, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui,
};
use std::sync::Arc;

pub const GOLD: Color32 = Color32::from_rgb(226, 188, 110);
pub const GOLD_LIGHT: Color32 = Color32::from_rgb(248, 226, 160);
pub const CRYSTAL: Color32 = Color32::from_rgb(140, 196, 255);
pub const CRYSTAL_DEEP: Color32 = Color32::from_rgb(52, 104, 196);
pub const TEXT: Color32 = Color32::from_rgb(232, 236, 246);
pub const MUTED: Color32 = Color32::from_rgb(160, 172, 196);
pub const GOOD: Color32 = Color32::from_rgb(132, 214, 150);
pub const WARN: Color32 = Color32::from_rgb(255, 196, 120);
pub const BAD: Color32 = Color32::from_rgb(255, 128, 120);
pub const PANEL: Color32 = Color32::from_rgba_premultiplied(9, 13, 26, 214);
pub const PANEL_LINE: Color32 = Color32::from_rgba_premultiplied(70, 92, 140, 120);

const REGULAR: &[u8] = include_bytes!("../../ui/fonts/FiraSansCondensed-Regular.otf");
const SEMIBOLD: &[u8] = include_bytes!("../../ui/fonts/FiraSansCondensed-SemiBold.otf");

pub fn heading_family() -> FontFamily {
    FontFamily::Name("heading".into())
}

pub fn heading(size: f32) -> FontId {
    FontId::new(size, heading_family())
}

pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts
        .font_data
        .insert("fira".into(), Arc::new(FontData::from_static(REGULAR)));
    fonts.font_data.insert(
        "fira-semibold".into(),
        Arc::new(FontData::from_static(SEMIBOLD)),
    );
    // Fira first; egui's own fonts stay behind it for symbols Fira lacks.
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    fonts.families.insert(
        FontFamily::Proportional,
        [vec!["fira".into()], fallback.clone()].concat(),
    );
    fonts.families.insert(
        heading_family(),
        [vec!["fira-semibold".into()], fallback].concat(),
    );
    ctx.set_fonts(fonts);

    ctx.all_styles_mut(|style| {
        use egui::TextStyle;
        style.text_styles = [
            (TextStyle::Small, body(13.0)),
            (TextStyle::Body, body(16.0)),
            (TextStyle::Button, body(16.0)),
            (TextStyle::Heading, heading(26.0)),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();
        style.spacing.item_spacing = vec2(10.0, 8.0);
        style.spacing.button_padding = vec2(14.0, 7.0);
        style.spacing.interact_size.y = 30.0;
        // Solid, always-drawn scroll bars: a long page never ends silently
        // at the bottom of the window.
        style.spacing.scroll = egui::style::ScrollStyle::solid();
        style.spacing.scroll.bar_width = 10.0;
        let v = &mut style.visuals;
        v.dark_mode = true;
        v.override_text_color = Some(TEXT);
        v.panel_fill = Color32::TRANSPARENT;
        v.window_fill = Color32::from_rgb(14, 20, 36);
        v.window_stroke = Stroke::new(1.0, PANEL_LINE);
        v.window_corner_radius = CornerRadius::same(14);
        v.extreme_bg_color = Color32::from_rgba_premultiplied(4, 7, 15, 230);
        v.faint_bg_color = Color32::from_rgba_premultiplied(20, 28, 48, 160);
        v.hyperlink_color = CRYSTAL;
        v.selection.bg_fill = CRYSTAL_DEEP;
        v.selection.stroke = Stroke::new(1.0, CRYSTAL);
        let w = &mut v.widgets;
        for (state, fill, line) in [
            (
                &mut w.noninteractive,
                Color32::from_rgb(18, 26, 44),
                PANEL_LINE,
            ),
            (
                &mut w.inactive,
                Color32::from_rgb(26, 38, 64),
                Color32::from_rgb(58, 80, 122),
            ),
            (&mut w.hovered, Color32::from_rgb(36, 54, 92), CRYSTAL),
            (&mut w.active, Color32::from_rgb(46, 70, 120), GOLD),
            (&mut w.open, Color32::from_rgb(36, 54, 92), CRYSTAL),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0, line);
            state.corner_radius = CornerRadius::same(8);
            state.fg_stroke.color = TEXT;
        }
        w.noninteractive.fg_stroke.color = TEXT;
        w.inactive.expansion = 0.0;
        w.hovered.expansion = 1.0;
    });
}

/// A translucent rounded panel.
pub fn panel() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, PANEL_LINE))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(22))
        .shadow(epaint::Shadow {
            offset: [0, 8],
            blur: 28,
            spread: 0,
            color: Color32::from_black_alpha(110),
        })
}

/// A smaller inset card inside a panel.
pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgba_premultiplied(18, 26, 46, 200))
        .stroke(Stroke::new(
            1.0,
            Color32::from_rgba_premultiplied(60, 80, 124, 110),
        ))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
}

pub fn title(ui: &mut Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(heading(28.0))
            .color(GOLD_LIGHT),
    );
    let w = ui.available_width().min(520.0);
    let (r, _) = ui.allocate_exact_size(vec2(w, 2.0), Sense::hover());
    gradient_h(ui, r, GOLD, Color32::TRANSPARENT);
    ui.add_space(6.0);
}

pub fn subtitle(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(heading(19.0)).color(CRYSTAL));
}

pub fn muted(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.label(egui::RichText::new(text.into()).color(MUTED))
}

/// A horizontal gradient bar.
pub fn gradient_h(ui: &Ui, rect: Rect, left: Color32, right: Color32) {
    let mut mesh = epaint::Mesh::default();
    mesh.colored_vertex(rect.left_top(), left);
    mesh.colored_vertex(rect.right_top(), right);
    mesh.colored_vertex(rect.right_bottom(), right);
    mesh.colored_vertex(rect.left_bottom(), left);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(Shape::mesh(mesh));
}

/// A rectangle with a vertical gradient (top to bottom).
pub fn gradient_v(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = epaint::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonStyle {
    /// Gold: the main action.
    Primary,
    /// Crystal blue outline.
    Secondary,
    /// Red outline: cancel.
    Danger,
}

/// A large painted button with an optional second line.
pub fn big_button(
    ui: &mut Ui,
    label: &str,
    detail: Option<&str>,
    size: egui::Vec2,
    style: ButtonStyle,
    enabled: bool,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let hovered = enabled && response.hovered();
    let pressed = enabled && response.is_pointer_button_down_on();
    let t = ui.ctx().animate_bool(response.id, hovered);
    let rect = rect.shrink(if pressed { 1.0 } else { 0.0 });
    let radius = CornerRadius::same(12);
    let p = ui.painter();
    let (fg, fg2) = match style {
        ButtonStyle::Primary => {
            let top = lerp(Color32::from_rgb(236, 200, 120), GOLD_LIGHT, t);
            let bottom = lerp(
                Color32::from_rgb(168, 118, 46),
                Color32::from_rgb(196, 146, 64),
                t,
            );
            if enabled {
                // Soft glow while hovered.
                if t > 0.0 {
                    p.add(
                        epaint::Shadow {
                            offset: [0, 0],
                            blur: 22,
                            spread: 2,
                            color: Color32::from_rgba_unmultiplied(255, 210, 120, (70.0 * t) as u8),
                        }
                        .as_shape(rect, radius),
                    );
                }
                rounded_gradient(p, rect, radius, top, bottom);
                p.rect_stroke(
                    rect,
                    radius,
                    Stroke::new(1.5, Color32::from_rgb(92, 62, 22)),
                    StrokeKind::Inside,
                );
                (Color32::from_rgb(40, 24, 6), Color32::from_rgb(78, 52, 18))
            } else {
                p.rect_filled(rect, radius, Color32::from_rgb(58, 52, 42));
                (
                    Color32::from_rgb(130, 120, 100),
                    Color32::from_rgb(110, 100, 86),
                )
            }
        }
        ButtonStyle::Secondary | ButtonStyle::Danger => {
            let line = match (style, enabled) {
                (_, false) => Color32::from_rgb(70, 80, 100),
                (ButtonStyle::Danger, _) => BAD,
                _ => lerp(Color32::from_rgb(92, 140, 210), CRYSTAL, t),
            };
            let fill = lerp(
                Color32::from_rgba_premultiplied(16, 26, 48, 200),
                Color32::from_rgba_premultiplied(30, 48, 86, 230),
                t,
            );
            p.rect_filled(rect, radius, fill);
            p.rect_stroke(rect, radius, Stroke::new(1.5, line), StrokeKind::Inside);
            if enabled {
                (TEXT, MUTED)
            } else {
                (
                    Color32::from_rgb(110, 118, 136),
                    Color32::from_rgb(90, 98, 116),
                )
            }
        }
    };
    let font = heading(if size.y >= 60.0 { 24.0 } else { 17.0 });
    match detail {
        Some(d) => {
            p.text(
                Pos2::new(rect.center().x, rect.center().y - 9.0),
                Align2::CENTER_CENTER,
                label,
                font,
                fg,
            );
            p.text(
                Pos2::new(rect.center().x, rect.center().y + 15.0),
                Align2::CENTER_CENTER,
                d,
                body(13.5),
                fg2,
            );
        }
        None => {
            p.text(rect.center(), Align2::CENTER_CENTER, label, font, fg);
        }
    }
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// A small standard button in the launcher's style.
pub fn button(ui: &mut Ui, label: &str) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), body(15.0), TEXT);
    let size = vec2(galley.size().x + 28.0, 32.0);
    big_button(ui, label, None, size, ButtonStyle::Secondary, true)
}

pub fn button_enabled(ui: &mut Ui, label: &str, enabled: bool) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), body(15.0), TEXT);
    let size = vec2(galley.size().x + 28.0, 32.0);
    big_button(ui, label, None, size, ButtonStyle::Secondary, enabled)
}

fn rounded_gradient(
    p: &egui::Painter,
    rect: Rect,
    radius: CornerRadius,
    top: Color32,
    bottom: Color32,
) {
    // The rounded outline as a triangle fan, each vertex coloured by height.
    let r = f32::from(radius.nw)
        .min(rect.height() / 2.0)
        .min(rect.width() / 2.0);
    let corners = [
        (Pos2::new(rect.right() - r, rect.top() + r), -90.0f32),
        (Pos2::new(rect.right() - r, rect.bottom() - r), 0.0),
        (Pos2::new(rect.left() + r, rect.bottom() - r), 90.0),
        (Pos2::new(rect.left() + r, rect.top() + r), 180.0),
    ];
    let colour = |y: f32| {
        lerp(
            top,
            bottom,
            ((y - rect.top()) / rect.height()).clamp(0.0, 1.0),
        )
    };
    let mut mesh = epaint::Mesh::default();
    mesh.colored_vertex(rect.center(), colour(rect.center().y));
    for (c, start) in corners {
        for i in 0..=8 {
            let a = (start + 90.0 * i as f32 / 8.0).to_radians();
            let v = c + r * vec2(a.cos(), a.sin());
            mesh.colored_vertex(v, colour(v.y));
        }
    }
    let n = mesh.vertices.len() as u32 - 1;
    for i in 1..=n {
        mesh.add_triangle(0, i, if i == n { 1 } else { i + 1 });
    }
    p.add(Shape::mesh(mesh));
}

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        m(a.r(), b.r()),
        m(a.g(), b.g()),
        m(a.b(), b.b()),
        m(a.a(), b.a()),
    )
}

/// A left-navigation entry: highlighted when selected, a gold bar beside it.
pub fn nav_item(ui: &mut Ui, label: &str, hint: &str, selected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::click());
    let t = ui
        .ctx()
        .animate_bool(response.id, response.hovered() || selected);
    let p = ui.painter();
    if t > 0.0 {
        p.rect_filled(
            rect,
            CornerRadius::same(10),
            Color32::from_rgba_premultiplied(30, 48, 88, (150.0 * t) as u8),
        );
    }
    if selected {
        p.rect_filled(
            Rect::from_min_size(
                rect.left_top() + vec2(0.0, 10.0),
                vec2(4.0, rect.height() - 20.0),
            ),
            CornerRadius::same(2),
            GOLD,
        );
    }
    p.text(
        rect.left_top() + vec2(18.0, 8.0),
        Align2::LEFT_TOP,
        label,
        heading(18.0),
        if selected { GOLD_LIGHT } else { TEXT },
    );
    p.text(
        rect.left_top() + vec2(18.0, 30.0),
        Align2::LEFT_TOP,
        hint,
        body(12.5),
        MUTED,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A small rounded label (`current`, `partial`, ...).
pub fn pill(ui: &mut Ui, text: &str, color: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), body(12.5), color);
    let size = galley.size() + vec2(16.0, 6.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(9),
        color.gamma_multiply(0.16),
        Stroke::new(1.0, color.gamma_multiply(0.7)),
        StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
}

/// A progress bar in the palette (indeterminate when `fraction` is None).
pub fn progress(ui: &mut Ui, fraction: Option<f32>, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    let p = ui.painter();
    let radius = CornerRadius::same(13);
    p.rect_filled(
        rect,
        radius,
        Color32::from_rgba_premultiplied(4, 8, 18, 220),
    );
    p.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, PANEL_LINE),
        StrokeKind::Inside,
    );
    let inner = rect.shrink(3.0);
    match fraction {
        Some(f) => {
            let w = (inner.width() * f.clamp(0.0, 1.0)).max(inner.height());
            let fill = Rect::from_min_size(inner.min, vec2(w, inner.height()));
            p.rect_filled(fill, CornerRadius::same(10), CRYSTAL_DEEP);
            let shine = Rect::from_min_size(fill.min, vec2(fill.width(), fill.height() * 0.5));
            p.rect_filled(
                shine,
                CornerRadius {
                    nw: 10,
                    ne: 10,
                    sw: 0,
                    se: 0,
                },
                Color32::from_rgba_unmultiplied(160, 210, 255, 50),
            );
        }
        None => {
            let time = ui.input(|i| i.time) as f32;
            let w = inner.width() * 0.25;
            let x = inner.left() + (inner.width() - w) * (0.5 + 0.5 * (time * 2.2).sin());
            p.rect_filled(
                Rect::from_min_size(Pos2::new(x, inner.top()), vec2(w, inner.height())),
                CornerRadius::same(10),
                CRYSTAL_DEEP,
            );
            ui.ctx().request_repaint();
        }
    }
    p.text(rect.center(), Align2::CENTER_CENTER, text, body(14.0), TEXT);
}

/// A round mark: a tick (ok) or a cross, painted (no font needed).
pub fn status_icon(ui: &mut Ui, ok: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
    let c = rect.center();
    let color = if ok { GOOD } else { BAD };
    let p = ui.painter();
    p.circle(c, 9.0, color.gamma_multiply(0.18), Stroke::new(1.2, color));
    let stroke = Stroke::new(2.0, color);
    if ok {
        p.line_segment([c + vec2(-4.5, 0.5), c + vec2(-1.2, 3.8)], stroke);
        p.line_segment([c + vec2(-1.2, 3.8), c + vec2(4.8, -3.6)], stroke);
    } else {
        p.line_segment([c + vec2(-3.5, -3.5), c + vec2(3.5, 3.5)], stroke);
        p.line_segment([c + vec2(-3.5, 3.5), c + vec2(3.5, -3.5)], stroke);
    }
}

/// A radial glow: `color` at the centre fading to nothing at `radius`.
pub fn glow(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
    let mut mesh = epaint::Mesh::default();
    mesh.colored_vertex(center, color);
    let n = 64;
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(
            center + radius * vec2(a.cos(), a.sin()),
            Color32::TRANSPARENT,
        );
    }
    for i in 1..=n as u32 {
        mesh.add_triangle(0, i, i + 1);
    }
    painter.add(Shape::mesh(mesh));
}
