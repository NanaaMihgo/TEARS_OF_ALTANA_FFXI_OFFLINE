//! re896: the loading screens in the Modern style: zone changes and
//! travel (`Modal::AreaLoading`, painted by [`crate::modern::ModernHud`])
//! and entering the world from the title (`Screen::Busy`, painted by
//! [`crate::title::TitleHud`]) share this layout and drawing, so every
//! Modern transition looks the same: an opaque dark backdrop with a soft
//! warm band, the Modern emblem, a small "now loading" line, the
//! destination in large gold type over a gold rule, a rounded progress
//! bar split into the load's stages, the stage message and the key hints.
//! Engine-authored shapes only (`draw`); no other game's art. The text is
//! drawn by each HUD in the player's chosen text font.
use super::draw::{self, R};
use crate::hud::Canvas;

/// Where the Modern loading screen puts everything (physical pixels).
#[derive(Clone, Debug, PartialEq)]
pub struct LoadingLayout {
    /// Pixels per design unit (1.0 at 1280x720).
    pub s: f32,
    /// The horizontal centre.
    pub cx: f32,
    /// The emblem's centre.
    pub emblem: (f32, f32),
    /// The "now loading" line's baseline.
    pub kicker_y: f32,
    /// The destination's baseline and widest width.
    pub name_y: f32,
    pub name_w: f32,
    /// The gold rule under the destination (x, y, width).
    pub rule: (f32, f32, f32),
    /// The progress bar.
    pub bar: R,
    /// The message's first baseline and widest width.
    pub message_y: f32,
    pub message_w: f32,
    /// The Cancel / Back button.
    pub button: R,
    /// The key-hint bar along the bottom.
    pub hints: R,
}

/// The layout for `screen` at `s` px per unit: one centred column a little
/// above the middle, the hints near the bottom.
pub fn loading_layout(screen: (u32, u32), s: f32) -> LoadingLayout {
    let (w, h) = (screen.0.max(1) as f32, screen.1.max(1) as f32);
    let s = if s.is_finite() { s.clamp(0.3, 4.) } else { 1. };
    let cx = w / 2.;
    let mid = h * 0.47;
    let bar_w = (520. * s).min(w - 48. * s);
    LoadingLayout {
        s,
        cx,
        emblem: (cx, mid - 118. * s),
        kicker_y: mid - 68. * s,
        name_y: mid - 20. * s,
        name_w: (900. * s).min(w - 40. * s),
        rule: (cx - bar_w * 0.6, mid - 2. * s, bar_w * 1.2),
        bar: R::new(cx - bar_w / 2., mid + 22. * s, bar_w, 10. * s),
        message_y: mid + 74. * s,
        message_w: (640. * s).min(w - 48. * s),
        button: R::new(cx - 70. * s, mid + 132. * s, 140. * s, 36. * s),
        hints: R::new(
            cx - (300. * s).min(w / 2. - 8.),
            h - 54. * s,
            (600. * s).min(w - 16.),
            30. * s,
        ),
    }
}

/// What one loading screen shows.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadingView<'a> {
    /// The small line over the name ("Now loading").
    pub kicker: &'a str,
    pub destination: &'a str,
    pub message: &'a str,
    /// Stage of stages (`None`: an indeterminate bar).
    pub progress: Option<(u8, u8)>,
    pub failed: bool,
    /// The button's label (Cancel, Back), if it has one.
    pub button: Option<&'a str>,
    /// The key hints ("Esc cancel | Please wait").
    pub hint: &'a str,
}

/// How a HUD draws the loading screen's text (its own font and painter).
pub trait Ink {
    fn canvas(&mut self) -> &mut Canvas;
    /// One line at a baseline, `size` px.
    fn text(&mut self, text: &str, x: f32, baseline: f32, size: f32, rgb: [u8; 3]);
    fn width(&self, text: &str, size: f32) -> f32;
}

/// The longest prefix of `text` (with an ellipsis) that fits `max` px.
fn fit(ink: &impl Ink, text: &str, size: f32, max: f32) -> String {
    crate::title::select::elide(text, max, "...", |t| ink.width(t, size))
}

/// `text` as lines of at most `max` px (words kept whole).
fn wrap(ink: &impl Ink, text: &str, size: f32, max: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let next = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if ink.width(&next, size) > max && !line.is_empty() {
            lines.push(std::mem::take(&mut line));
            line = word.to_string();
        } else {
            line = next;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

fn centred(ink: &mut impl Ink, text: &str, cx: f32, y: f32, size: f32, rgb: [u8; 3]) {
    let w = ink.width(text, size);
    ink.text(text, cx - w / 2., y, size, rgb);
}

fn shadowed(ink: &mut impl Ink, text: &str, cx: f32, y: f32, size: f32, rgb: [u8; 3], s: f32) {
    let w = ink.width(text, size);
    let o = (1.5 * s).max(1.).round();
    ink.text(text, cx - w / 2. + o, y + o, size, [0, 0, 0]);
    ink.text(text, cx - w / 2., y, size, rgb);
}

/// The opaque backdrop: a dark vertical gradient with a soft warm band
/// behind the title and thin gold hairlines framing it.
pub fn backdrop(c: &mut Canvas, screen: (u32, u32), l: &LoadingLayout) {
    let (w, h) = (screen.0 as f32, screen.1 as f32);
    let s = l.s;
    draw::fill_round(
        c,
        R::new(0., 0., w, h),
        0.,
        [22, 20, 26, 255],
        [5, 5, 8, 255],
    );
    let top = l.kicker_y - 70. * s;
    let bottom = l.message_y + 26. * s;
    let mid = (top + bottom) / 2.;
    draw::fill_round(
        c,
        R::new(0., top, w, mid - top),
        0.,
        [40, 33, 24, 0],
        [40, 33, 24, 120],
    );
    draw::fill_round(
        c,
        R::new(0., mid, w, bottom - mid),
        0.,
        [40, 33, 24, 120],
        [40, 33, 24, 0],
    );
    for y in [top, bottom] {
        draw::rule(c, w * 0.18, y, w * 0.64, s);
    }
}

/// The Modern emblem (the windows' gold swirl) at `size` units.
pub fn emblem(c: &mut Canvas, (cx, cy): (f32, f32), s: f32) {
    let k = 2.6 * s;
    draw::ring(c, cx, cy, 7. * k, 1.4 * k, draw::GOLD);
    draw::ring(c, cx + 1.5 * k, cy - k, 3.6 * k, 1.2 * k, draw::GOLD);
    draw::disc(c, cx + 2. * k, cy - k, 1.2 * k, draw::GOLD, draw::GOLD);
}

/// The progress bar: a dark rounded track, a gold fill to the stage and a
/// notch between stages; without stages, a dim fill (still working); a
/// failed load is a muted red track.
pub fn progress_bar(c: &mut Canvas, bar: R, progress: Option<(u8, u8)>, failed: bool, s: f32) {
    let radius = bar.h / 2.;
    draw::fill_round(c, bar, radius, [34, 29, 22, 235], [16, 14, 11, 235]);
    if failed {
        draw::fill_round(c, bar, radius, [150, 60, 48, 200], [96, 34, 28, 200]);
        draw::stroke_round(c, bar, radius, s.max(1.), [200, 110, 90, 220]);
        return;
    }
    let (fraction, dim) = match progress {
        Some((step, steps)) if steps > 0 => (f32::from(step.min(steps)) / f32::from(steps), false),
        _ => (0.35, true),
    };
    let fw = bar.w * fraction;
    if fw > 0.5 {
        let (top, bottom) = if dim {
            ([150, 126, 80, 160], [96, 76, 44, 160])
        } else {
            ([246, 216, 140, 255], [184, 140, 64, 255])
        };
        draw::fill_round(c, R::new(bar.x, bar.y, fw, bar.h), radius, top, bottom);
        // A soft highlight along the fill's top.
        draw::fill_round(
            c,
            R::new(
                bar.x + radius,
                bar.y + bar.h * 0.15,
                (fw - 2. * radius).max(0.),
                bar.h * 0.25,
            ),
            bar.h * 0.12,
            [255, 246, 220, 90],
            [255, 246, 220, 0],
        );
    }
    if let Some((_, steps)) = progress.filter(|_| !dim) {
        for i in 1..steps {
            let x = bar.x + bar.w * f32::from(i) / f32::from(steps);
            draw::fill_round(
                c,
                R::new(x - 0.75 * s, bar.y, (1.5 * s).max(1.), bar.h),
                0.,
                [8, 7, 6, 200],
                [8, 7, 6, 200],
            );
        }
    }
    draw::stroke_round(c, bar, radius, s.max(1.), draw::GOLD);
}

/// The key hints: key caps and actions centred in a thin bar (as the
/// Modern character select).
fn hints(ink: &mut impl Ink, hint: &str, bar: R, s: f32) {
    let segments = crate::title::select::hint_segments(hint);
    if segments.is_empty() {
        return;
    }
    let (key_size, act_size) = (14. * s, 15. * s);
    let cap_pad = 7. * s;
    let gap = 22. * s;
    let widths: Vec<(f32, f32)> = segments
        .iter()
        .map(|(k, a)| {
            (
                ink.width(k, key_size) + 2. * cap_pad,
                ink.width(a, act_size),
            )
        })
        .collect();
    let total: f32 =
        widths.iter().map(|(k, a)| k + 6. * s + a).sum::<f32>() + gap * (segments.len() - 1) as f32;
    draw::fill_round(
        ink.canvas(),
        bar,
        bar.h / 2.,
        [8, 7, 6, 150],
        [8, 7, 6, 150],
    );
    let mut x = bar.x + ((bar.w - total) / 2.).max(8. * s);
    let cap_h = bar.h - 10. * s;
    let cap_y = bar.y + 5. * s;
    for ((key, action), (kw, aw)) in segments.iter().zip(widths) {
        let cap = R::new(x, cap_y, kw, cap_h);
        draw::fill_round(
            ink.canvas(),
            cap,
            4. * s,
            [60, 48, 26, 220],
            [34, 27, 15, 220],
        );
        draw::stroke_round(ink.canvas(), cap, 4. * s, s.max(1.), draw::GOLD);
        let base = cap_y + cap_h * 0.72;
        ink.text(key, x + cap_pad, base, key_size, draw::TEXT_GOLD);
        x += kw + 6. * s;
        ink.text(action, x, base, act_size, draw::TEXT);
        x += aw + gap;
    }
}

/// Paint the whole Modern loading screen; the layout is returned for the
/// caller's hit (the button).
pub fn paint(ink: &mut impl Ink, screen: (u32, u32), s: f32, v: &LoadingView<'_>) -> LoadingLayout {
    let l = loading_layout(screen, s);
    let s = l.s;
    backdrop(ink.canvas(), screen, &l);
    emblem(ink.canvas(), l.emblem, s);
    let kicker = v.kicker.to_uppercase();
    centred(ink, &kicker, l.cx, l.kicker_y, 14. * s, draw::TEXT_DIM);
    // The destination: large, shrunk to fit, then elided.
    let mut size = 38. * s;
    while size > 24. * s && ink.width(v.destination, size) > l.name_w {
        size -= 2. * s;
    }
    let name = fit(ink, v.destination, size, l.name_w);
    let colour = if v.failed {
        [236, 150, 128]
    } else {
        draw::TEXT_GOLD
    };
    shadowed(ink, &name, l.cx, l.name_y, size, colour, s);
    draw::rule(ink.canvas(), l.rule.0, l.rule.1, l.rule.2, s);
    progress_bar(ink.canvas(), l.bar, v.progress, v.failed, s);
    if let Some((step, steps)) = v.progress.filter(|_| !v.failed) {
        let label = format!("{step} / {steps}");
        let w = ink.width(&label, 12. * s);
        ink.text(
            &label,
            l.bar.x + l.bar.w - w,
            l.bar.y + l.bar.h + 17. * s,
            12. * s,
            draw::TEXT_DIM,
        );
    }
    for (i, line) in wrap(ink, v.message, 16. * s, l.message_w)
        .iter()
        .take(3)
        .enumerate()
    {
        centred(
            ink,
            line,
            l.cx,
            l.message_y + i as f32 * 22. * s,
            16. * s,
            draw::TEXT,
        );
    }
    if let Some(label) = v.button {
        let b = l.button;
        draw::fill_round(
            ink.canvas(),
            b,
            4. * s,
            [48, 42, 33, 235],
            [22, 19, 15, 235],
        );
        draw::stroke_round(ink.canvas(), b, 4. * s, s.max(1.), draw::GOLD);
        centred(
            ink,
            label,
            b.x + b.w / 2.,
            b.y + b.h * 0.66,
            16. * s,
            draw::TEXT,
        );
    }
    hints(ink, v.hint, l.hints, s);
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The column fits inside the screen at every size and nothing
    /// overlaps: emblem, kicker, name, rule, bar, message, button, hints.
    #[test]
    fn loading_layout_fits_every_size_in_order() {
        for screen in [
            (800, 600),
            (1280, 720),
            (1920, 1080),
            (2560, 1440),
            (3440, 1440),
            (1024, 768),
        ] {
            let s = (screen.0 as f32 / 1280.).min(screen.1 as f32 / 720.);
            let l = loading_layout(screen, s);
            let (w, h) = (screen.0 as f32, screen.1 as f32);
            assert!(l.emblem.1 - 20. * l.s > 0., "{screen:?}");
            assert!(
                l.emblem.1 + 20. * l.s < l.kicker_y - 12. * l.s,
                "{screen:?}"
            );
            assert!(l.kicker_y < l.name_y - 30. * l.s, "{screen:?}");
            assert!(l.name_y < l.rule.1 && l.rule.1 < l.bar.y, "{screen:?}");
            assert!(l.bar.y + l.bar.h + 20. * l.s < l.message_y, "{screen:?}");
            assert!(
                l.message_y + 3. * 22. * l.s < l.button.y + 20. * l.s,
                "{screen:?}"
            );
            assert!(l.button.y + l.button.h < l.hints.y, "{screen:?}");
            assert!(l.hints.y + l.hints.h <= h, "{screen:?}");
            for r in [l.bar, l.button, l.hints] {
                assert!(r.x >= 0. && r.x + r.w <= w, "{screen:?} {r:?}");
            }
            assert!(l.rule.0 >= 0. && l.rule.0 + l.rule.2 <= w);
        }
    }

    /// The bar fills to the stage, notches between stages, and stays dim
    /// without stages.
    #[test]
    fn progress_bar_fills_to_the_stage() {
        let mut c = Canvas {
            width: 220,
            height: 20,
            pixels: vec![0; 220 * 20 * 4],
        };
        let bar = R::new(10., 5., 200., 10.);
        let at =
            |c: &Canvas, x: usize| c.pixels[(10 * 220 + x) * 4..(10 * 220 + x) * 4 + 4].to_vec();
        progress_bar(&mut c, bar, Some((2, 3)), false, 1.);
        // Two thirds gold, the rest the dark track.
        assert!(at(&c, 60)[0] > 180, "{:?}", at(&c, 60));
        assert!(at(&c, 190)[0] < 60, "{:?}", at(&c, 190));
        c.pixels.fill(0);
        progress_bar(&mut c, bar, None, false, 1.);
        let dim = at(&c, 40);
        assert!(dim[0] > 60 && dim[0] < 180, "{dim:?}");
        c.pixels.fill(0);
        progress_bar(&mut c, bar, Some((1, 3)), true, 1.);
        let red = at(&c, 150);
        assert!(red[0] > red[1] + 30, "{red:?}");
    }
}
