//! The mark of a notorious monster beside its name: a gold frame round a
//! violet field with a snarling face. ENGINE-AUTHORED art, drawn here.
use crate::hud::Canvas;

type P = (f32, f32);

fn inside(points: &[P], (x, y): P) -> bool {
    let mut odd = false;
    let mut j = points.len() - 1;
    for i in 0..points.len() {
        let ((ax, ay), (bx, by)) = (points[i], points[j]);
        if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax {
            odd = !odd;
        }
        j = i;
    }
    odd
}

/// The frame: a hexagon with a point at each corner, `r` out at its points.
fn frame(r: f32) -> [P; 12] {
    std::array::from_fn(|i| {
        let a = std::f32::consts::PI / 6. * i as f32;
        let r = if i % 2 == 0 { r } else { r * 0.8 };
        (r * a.sin(), -r * a.cos())
    })
}

/// The left half of the face, mirrored for the right one.
const EYE: [P; 4] = [
    (-0.45, -0.32),
    (-0.08, -0.06),
    (-0.16, 0.05),
    (-0.40, -0.02),
];
const HORN: [P; 3] = [(-0.42, -0.56), (-0.12, -0.27), (-0.30, -0.34)];
const MOUTH: [P; 8] = [
    (-0.44, 0.14),
    (-0.30, 0.26),
    (-0.20, 0.17),
    (-0.09, 0.28),
    (0.01, 0.19),
    (0.01, 0.42),
    (-0.16, 0.50),
    (-0.34, 0.40),
];

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0., 1.))
}

/// The colour at a point of the emblem (-1 to 1 each way), if it covers it.
fn colour(p: P) -> Option<[f32; 3]> {
    if !inside(&frame(1.), p) {
        return None;
    }
    // Lit from above.
    let light = 0.5 - p.1 * 0.5;
    if !inside(&frame(0.93), p) {
        return Some([52., 30., 8.]);
    }
    if !inside(&frame(0.70), p) {
        let rim = if inside(&frame(0.80), p) { 0.72 } else { 1. };
        let gold = mix([150., 92., 24.], [255., 226., 130.], light);
        return Some(gold.map(|v| v * rim));
    }
    if !inside(&frame(0.64), p) {
        return Some([58., 20., 70.]);
    }
    let left = (-p.0.abs(), p.1);
    if inside(&EYE, left) || inside(&HORN, left) || inside(&MOUTH, left) {
        return Some(mix([255., 176., 255.], [255., 250., 255.], light));
    }
    let edge = (p.0 * p.0 + p.1 * p.1).sqrt() / 0.64;
    Some(mix([214., 74., 238.], [92., 22., 138.], edge))
}

/// Paint the emblem `size` pixels across round (`cx`, `cy`).
pub fn paint(canvas: &mut Canvas, cx: f32, cy: f32, size: f32) {
    if !(size.is_finite() && cx.is_finite() && cy.is_finite()) || size < 2. {
        return;
    }
    const FINE: usize = 4;
    let r = size / 2.;
    let span = |c: f32, most: u32| {
        (
            (c - r).floor().max(0.) as u32,
            ((c + r).ceil().max(0.) as u32).min(most),
        )
    };
    let ((x0, x1), (y0, y1)) = (span(cx, canvas.width), span(cy, canvas.height));
    for y in y0..y1 {
        for x in x0..x1 {
            let (mut sum, mut hits) = ([0f32; 3], 0f32);
            for i in 0..FINE * FINE {
                let part = |i: usize| (i as f32 + 0.5) / FINE as f32;
                let p = (
                    (x as f32 + part(i % FINE) - cx) / r,
                    (y as f32 + part(i / FINE) - cy) / r,
                );
                if let Some(c) = colour(p) {
                    hits += 1.;
                    for (s, v) in sum.iter_mut().zip(c) {
                        *s += v;
                    }
                }
            }
            if hits > 0. {
                let at = (y as usize * canvas.width as usize + x as usize) * 4;
                crate::hud::blend(
                    &mut canvas.pixels[at..at + 4],
                    sum.map(|v| (v / hits).round().clamp(0., 255.) as u8),
                    hits / (FINE * FINE) as f32,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_emblem_has_a_gold_frame_a_violet_field_and_stays_in_its_box() {
        let mut c = Canvas {
            width: 60,
            height: 60,
            pixels: vec![0; 60 * 60 * 4],
        };
        paint(&mut c, 30., 30., 40.);
        let at =
            |x: usize, y: usize| <[u8; 4]>::try_from(&c.pixels[(y * 60 + x) * 4..][..4]).unwrap();
        assert_eq!(at(5, 30), [0; 4]);
        assert_eq!(at(30, 5), [0; 4]);
        let [r, g, b, a] = at(30, 14);
        assert!(a == 255 && r > g && g > b, "gold: {:?}", at(30, 14));
        let [r, g, b, _] = at(30, 29);
        assert!(b > r && r > g, "violet: {:?}", at(30, 29));
        // Off the canvas: nothing to do, and no panic.
        paint(&mut c, -100., 30., 40.);
        paint(&mut c, 59., 59., 40.);
        paint(&mut c, f32::NAN, 1., 40.);
    }
}
