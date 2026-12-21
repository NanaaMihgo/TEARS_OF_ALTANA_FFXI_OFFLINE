//! The mouse cursor of both interface styles: an arrow drawn by the engine
//! (ENGINE-AUTHORED) and handed to the window system as the window's own
//! cursor, so it moves with the mouse whatever the frame rate is. Where the
//! window system refuses it, the desktop's cursor stays.
use viewer::settings::InterfaceStyle;
use winit::event_loop::ActiveEventLoop;
use winit::window::{CustomCursor, Window};

/// The arrow's outline in units of its side, the tip at the origin.
const ARROW: [(f32, f32); 7] = [
    (0., 0.),
    (0., 0.80),
    (0.19, 0.64),
    (0.32, 0.95),
    (0.45, 0.89),
    (0.325, 0.59),
    (0.56, 0.56),
];
/// The arrow's side at 100 % display scale, in pixels.
const SIDE: f32 = 26.;
/// The rim's width, in units of the side.
const RIM: f32 = 0.055;

/// The body's top and bottom colours and the rim's, by style.
fn colours(style: InterfaceStyle) -> [[f32; 3]; 3] {
    match style {
        // Parchment and dark brown, beside the retail windows.
        InterfaceStyle::Classic => [[255., 250., 226.], [214., 186., 120.], [38., 26., 14.]],
        // Pale blue and navy, as the Modern panels.
        InterfaceStyle::Modern => [[255., 255., 255.], [170., 204., 240.], [12., 22., 42.]],
    }
}

fn inside(p: (f32, f32)) -> bool {
    let mut odd = false;
    let mut b = ARROW[ARROW.len() - 1];
    for a in ARROW {
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            odd = !odd;
        }
        b = a;
    }
    odd
}

/// The distance from `p` to the outline.
fn edge(p: (f32, f32)) -> f32 {
    let mut best = f32::MAX;
    let mut b = ARROW[ARROW.len() - 1];
    for a in ARROW {
        let d = (b.0 - a.0, b.1 - a.1);
        let t = (((p.0 - a.0) * d.0 + (p.1 - a.1) * d.1) / (d.0 * d.0 + d.1 * d.1)).clamp(0., 1.);
        best = best.min((p.0 - a.0 - d.0 * t).hypot(p.1 - a.1 - d.1 * t));
        b = a;
    }
    best
}

/// The cursor at display scale `dpi`: straight-alpha RGBA, its side, and the
/// tip's pixel.
fn image(style: InterfaceStyle, dpi: f32) -> (Vec<u8>, u16, u16) {
    let dpi = if dpi.is_finite() {
        dpi.clamp(1., 4.)
    } else {
        1.
    };
    let unit = SIDE * dpi;
    let margin = (RIM * unit).ceil() + 1.;
    let side = (unit + 2. * margin).ceil() as usize;
    let [top, bottom, rim] = colours(style);
    let mut out = Vec::with_capacity(side * side * 4);
    const SAMPLES: usize = 4;
    for y in 0..side {
        for x in 0..side {
            let (mut sum, mut cover) = ([0f32; 3], 0f32);
            for s in 0..SAMPLES * SAMPLES {
                let at = |v: usize, s: usize| {
                    (v as f32 + (s as f32 + 0.5) / SAMPLES as f32 - margin) / unit
                };
                let p = (at(x, s % SAMPLES), at(y, s / SAMPLES));
                let colour = if edge(p) <= RIM {
                    rim
                } else if inside(p) {
                    std::array::from_fn(|i| top[i] + (bottom[i] - top[i]) * p.1.clamp(0., 1.))
                } else {
                    continue;
                };
                for (a, b) in sum.iter_mut().zip(colour) {
                    *a += b;
                }
                cover += 1.;
            }
            let n = cover.max(1.);
            out.extend(sum.map(|c| (c / n).round() as u8));
            out.push((cover / (SAMPLES * SAMPLES) as f32 * 255.).round() as u8);
        }
    }
    (out, side as u16, margin as u16)
}

/// The cursor the window shows now.
#[derive(Default)]
pub struct MouseCursor {
    shown: Option<(InterfaceStyle, u64)>,
}
impl MouseCursor {
    /// Give `window` the cursor of `style`, once per change of style or
    /// display scale.
    pub fn sync(&mut self, event_loop: &ActiveEventLoop, window: &Window, style: InterfaceStyle) {
        let want = (style, window.scale_factor().to_bits());
        if self.shown == Some(want) {
            return;
        }
        self.shown = Some(want);
        let (rgba, side, tip) = image(style, window.scale_factor() as f32);
        match CustomCursor::from_rgba(rgba, side, side, tip, tip) {
            Ok(source) => window.set_cursor(event_loop.create_custom_cursor(source)),
            Err(error) => log::warn!("mouse cursor: {error}; the desktop's is shown"),
        }
        window.set_cursor_visible(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_style_has_its_own_arrow_with_its_tip_on_the_hot_spot() {
        for dpi in [1., 1.5, 2., f32::NAN] {
            let mut seen = Vec::new();
            for style in InterfaceStyle::ALL {
                let (rgba, side, tip) = image(style, dpi);
                let (n, t) = (usize::from(side), usize::from(tip));
                assert_eq!(rgba.len(), n * n * 4);
                let alpha = |x: usize, y: usize| rgba[(y * n + x) * 4 + 3];
                assert!(alpha(t, t) > 200, "the tip is drawn");
                assert_eq!(alpha(n - 1, 0), 0);
                assert_eq!(alpha(n - 1, n - 1), 0);
                // The body below the tip is solid.
                assert_eq!(alpha(t + n / 8, t + n / 3), 255);
                seen.push(rgba);
            }
            assert_ne!(seen[0], seen[1]);
        }
    }
}
