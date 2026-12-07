//! re878: the Classic fishing window (ENGINE layout in the owned window
//! and font painter): the cast's log lines, the fish's stamina gauge, the
//! time left and the two arrows of the fight (the lit one to answer, gold
//! on a gold arrow), a Give up button.
use super::*;

impl GameHud {
    /// A filled arrow pointing left or right, `lit` drawn bright.
    fn fish_arrow(&mut self, r: Rect, right: bool, color: [u8; 4]) {
        let h = r.h.max(2);
        for row in 0..h {
            // Half-width of the triangle at this row.
            let mid = h as f32 / 2.;
            let span = ((1. - ((row as f32 + 0.5) - mid).abs() / mid) * r.w as f32) as u32;
            if span == 0 {
                continue;
            }
            let x = if right { r.x } else { r.x + r.w - span };
            self.fill(
                Rect {
                    x,
                    y: r.y + row,
                    w: span,
                    h: 1,
                },
                color,
            );
        }
    }

    pub(super) fn fishing(&mut self, model: &Model, screen: (u32, u32), d: f32) {
        let Some(Modal::Fishing {
            title,
            lines,
            stamina,
            max,
            seconds,
            limit,
            arrow,
            gold,
            help,
            button,
        }) = &model.modal
        else {
            return;
        };
        let w = (screen.0 as f32 / d - 24.).min(460.);
        let h = 214.;
        let x = (screen.0 as f32 / d - w) * 0.5;
        let y = (screen.1 as f32 / d - h - 150.).max(8.);
        let r = rect(x, y, w, h, d, screen);
        self.bounds.push(r);
        self.frame(r, d);
        self.text(
            title,
            rect(x + 16., y + 10., w - 140., 26., d, screen),
            17. * d,
            [239, 230, 183],
            1,
        );
        if *limit > 0 {
            self.text(
                &format!("{seconds} s"),
                rect(x + w - 110., y + 12., 94., 22., d, screen),
                14. * d,
                [228, 232, 243],
                1,
            );
        }
        // The fish's stamina, then the time left.
        let bar = |hud: &mut Self, top: f32, label: &str, v: u32, m: u32, rgb: [u8; 4]| {
            hud.text(
                label,
                rect(x + 16., top - 3., 70., 18., d, screen),
                12. * d,
                [187, 190, 203],
                1,
            );
            let back = rect(x + 84., top, w - 100., 12., d, screen);
            // Retail parts: the client's progress bar (its cast bar).
            let fraction = if m > 0 {
                v.min(m) as f32 / m as f32
            } else {
                0.
            };
            if hud.parts.is_some() && hud.owned_progress(back, fraction) {
                return;
            }
            hud.fill(back, [20, 22, 34, 255]);
            if m > 0 {
                let mut fill = back;
                fill.w = (back.w as f32 * (v.min(m) as f32 / m as f32)) as u32;
                hud.fill(fill, rgb);
            }
        };
        bar(self, y + 46., "Fish", *stamina, *max, [222, 96, 64, 255]);
        bar(self, y + 66., "Time", *seconds, *limit, [92, 150, 232, 255]);
        // The arrows.
        let ay = y + 86.;
        let color = |on: bool| {
            if !on {
                [70, 74, 92, 255]
            } else if *gold {
                [250, 204, 72, 255]
            } else {
                [236, 236, 244, 255]
            }
        };
        let left = rect(x + w * 0.5 - 92., ay, 64., 40., d, screen);
        let right = rect(x + w * 0.5 + 28., ay, 64., 40., d, screen);
        self.fish_arrow(left, false, color(*arrow < 0));
        self.fish_arrow(right, true, color(*arrow > 0));
        self.hits.push((left, Hit::FishArrow(false)));
        self.hits.push((right, Hit::FishArrow(true)));
        for (i, line) in lines.iter().rev().take(3).rev().enumerate() {
            self.text(
                line,
                rect(x + 16., y + 130. + i as f32 * 18., w - 32., 18., d, screen),
                12. * d,
                [228, 232, 243],
                1,
            );
        }
        self.text(
            help,
            rect(x + 16., y + 188., w - 150., 18., d, screen),
            11. * d,
            [187, 190, 203],
            1,
        );
        self.button(
            button,
            rect(x + w - 128., y + 180., 112., 26., d, screen),
            Hit::FishGiveUp,
            true,
            d,
        );
    }
}
