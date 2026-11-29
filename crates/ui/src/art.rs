//! Caller-supplied owned ASCII cells/hand pixels. Metrics, gain, scaling and use
//! are authored; this does not decode the client's glyph tables or cursor dispatch.
use crate::{game::Rect, hud::Canvas, skin::over_pixel};
#[derive(Clone, Debug)]
pub struct UiArt {
    glyphs: Vec<u8>,
    pointer: Vec<u8>,
    advance: [u8; 95],
}
impl UiArt {
    pub fn new(glyphs: Vec<u8>, pointer: Vec<u8>) -> Result<Self, String> {
        if glyphs.len() != 95 * 16 * 16 * 4 || pointer.len() != 32 * 32 * 4 {
            return Err("UI art requires 95 16x16 RGBA cells and one 32x32 hand image.".into());
        }
        let mut advance = [5; 95];
        for (cell, rgba) in glyphs.as_chunks::<1024>().0.iter().enumerate() {
            let right = rgba
                .as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .filter(|(_, p)| p[3] > 0)
                .map(|(i, _)| i % 16 + 1)
                .max();
            if (cell == 0 && right.is_some()) || (cell != 0 && right.is_none()) {
                return Err("ASCII cells need a transparent space and a visible glyph for each printable character.".into());
            }
            if let Some(right) = right {
                advance[cell] = (right + 1) as u8;
            }
        }
        Ok(Self {
            glyphs,
            pointer,
            advance,
        })
    }
    pub fn glyph(&self, c: char) -> Option<&[u8]> {
        let index = (c as u32).checked_sub(32).filter(|i| *i < 95)? as usize;
        Some(&self.glyphs[index * 1024..(index + 1) * 1024])
    }
    pub fn advance(&self, c: char, size: f32) -> Option<f32> {
        let index = (c as u32).checked_sub(32).filter(|i| *i < 95)? as usize;
        Some(f32::from(self.advance[index]) * size / 16.)
    }
    /// Baseline is 14 pixels in the 16-pixel cell. Stored half-range font opacity/
    /// brightness is normalized with explicit 2x alpha / 1.5x RGB policy.
    pub fn paint_glyph(
        &self,
        canvas: &mut Canvas,
        c: char,
        position: (f32, f32),
        size: f32,
        color: [u8; 3],
        clip: Rect,
    ) {
        let Some(pixels) = self.glyph(c) else {
            return;
        };
        let top = position.1 - size * 14. / 16.;
        paint(
            canvas,
            pixels,
            16,
            (position.0, top),
            size,
            clip,
            Some(color),
        );
    }
    pub fn paint_pointer(&self, canvas: &mut Canvas, r: Rect) {
        paint(
            canvas,
            &self.pointer,
            32,
            (r.x as f32, r.y as f32),
            r.w.min(r.h) as f32,
            r,
            None,
        );
    }
}
fn paint(
    canvas: &mut Canvas,
    pixels: &[u8],
    width: u32,
    position: (f32, f32),
    size: f32,
    clip: Rect,
    tint: Option<[u8; 3]>,
) {
    if !size.is_finite()
        || size <= 0.
        || size > 256.
        || !position.0.is_finite()
        || !position.1.is_finite()
    {
        return;
    }
    let side = size.round().max(1.) as u32;
    let origin = (position.0.floor() as i32, position.1.floor() as i32);
    for y in 0..side {
        for x in 0..side {
            let px = i64::from(origin.0) + i64::from(x);
            let py = i64::from(origin.1) + i64::from(y);
            if px < i64::from(clip.x)
                || py < i64::from(clip.y)
                || px >= i64::from(clip.x.saturating_add(clip.w).min(canvas.width))
                || py >= i64::from(clip.y.saturating_add(clip.h).min(canvas.height))
            {
                continue;
            }
            let i = ((y * width / side) * width + x * width / side) as usize * 4;
            let mut over: [u8; 4] = pixels[i..i + 4].try_into().unwrap();
            if let Some(color) = tint {
                for i in 0..3 {
                    over[i] =
                        ((u32::from(over[i]) * 3 / 2).min(255) * u32::from(color[i]) / 255) as u8;
                }
                over[3] = over[3].saturating_mul(2);
            }
            let at = (py as usize * canvas.width as usize + px as usize) * 4;
            let under = canvas.pixels[at..at + 4].try_into().unwrap();
            canvas.pixels[at..at + 4].copy_from_slice(&over_pixel(under, over));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn art() -> UiArt {
        let mut glyphs = vec![0; 95 * 1024];
        for cell in 1..95 {
            let at = cell * 1024 + (3 * 16 + 2) * 4;
            glyphs[at..at + 4].copy_from_slice(&[170, 85, 34, 128]);
        }
        UiArt::new(glyphs, vec![255; 4096]).unwrap()
    }
    #[test]
    fn ascii_metrics_bounds_and_nonascii_fallback_are_explicit() {
        let a = art();
        assert_eq!(a.advance(' ', 16.), Some(5.));
        assert_eq!(a.advance('A', 16.), Some(4.));
        assert_eq!(a.advance('A', 8.), Some(2.));
        for c in ['\n', '\u{7f}', 'é', '歩', '→'] {
            assert!(a.glyph(c).is_none());
            assert!(a.advance(c, 16.).is_none());
        }
        assert!(UiArt::new(vec![], vec![]).is_err());
        assert!(UiArt::new(vec![0; 95 * 1024], vec![0; 4096]).is_err());
    }
    #[test]
    fn exact_gain_baseline_source_over_and_clipping_preserve_transparency() {
        let a = art();
        let mut canvas = Canvas {
            width: 32,
            height: 32,
            pixels: vec![0; 32 * 32 * 4],
        };
        let clip = Rect {
            x: 0,
            y: 0,
            w: 32,
            h: 32,
        };
        a.paint_glyph(&mut canvas, 'A', (4., 20.), 16., [200, 100, 50], clip);
        assert_eq!(
            &canvas.pixels[(9 * 32 + 6) * 4..(9 * 32 + 6) * 4 + 4],
            &[200, 49, 10, 255]
        );
        assert_eq!(
            canvas
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 0)
                .count(),
            1
        );
        let original = canvas.pixels.clone();
        a.paint_glyph(&mut canvas, 'A', (-100., 20.), 16., [255; 3], clip);
        assert_eq!(canvas.pixels, original);
        a.paint_pointer(
            &mut canvas,
            Rect {
                x: 31,
                y: 31,
                w: 16,
                h: 16,
            },
        );
        assert_eq!(&canvas.pixels[(31 * 32 + 31) * 4..], &[255; 4]);
        for size in [0., f32::NAN, f32::INFINITY, 257.] {
            a.paint_glyph(&mut canvas, 'A', (0., 0.), size, [255; 3], clip);
        }
    }
}
