//! re878: the Modern fishing window (ENGINE window in the engine's own
//! Modern style, no other game's art): the cast's lines, the fish's
//! stamina and time gauges, the two arrows (gold on a gold arrow) and Give
//! up. The same `Modal::Fishing` and hits as Classic.
use super::draw::*;
use super::*;

impl Painter<'_> {
    pub(super) fn fishing(&mut self, model: &Model) {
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
        let (w, h) = (460f32.min(self.w - 24.), 232.);
        let x = (self.w - w) / 2.;
        let y = (self.h - h - 170.).max(8.);
        self.window(x, y, w, h, title);
        if *limit > 0 {
            self.text_right(
                &format!("{seconds} s"),
                x + w - 20.,
                y + 22.,
                14.,
                TEXT_GOLD,
                false,
            );
        }
        let s = self.s;
        for (k, (label, v, m, rgb)) in [
            ("Fish", *stamina, *max, [214, 98, 70]),
            ("Time", *seconds, *limit, [96, 152, 226]),
        ]
        .into_iter()
        .enumerate()
        {
            let gy = y + 46. + k as f32 * 22.;
            self.text(label, x + 20., gy + 11., 12.5, TEXT_DIM, true);
            let r = self.r(x + 70., gy, w - 92., 12.);
            gauge(self.canvas(), r, v, m, rgb, s);
        }
        // The arrows: the lit one points the way to pull.
        let (cx, cy) = (x + w / 2., y + 116.);
        for (right, on) in [(false, *arrow < 0), (true, *arrow > 0)] {
            let color: Rgba = if !on {
                [64, 60, 54, 200]
            } else if *gold {
                [255, 204, 84, 255]
            } else {
                [240, 236, 226, 255]
            };
            let (tip, base) = if right {
                (cx + 96., cx + 40.)
            } else {
                (cx - 96., cx - 40.)
            };
            let p = [
                (self.u(base), self.u(cy - 20.)),
                (self.u(tip), self.u(cy)),
                (self.u(base), self.u(cy + 20.)),
            ];
            triangle(self.canvas(), p, color, 1.);
            let hx = if right { cx + 40. } else { cx - 96. };
            self.hit(hx, cy - 20., 56., 40., Hit::FishArrow(right));
        }
        let shown: Vec<String> = lines.iter().rev().take(3).rev().cloned().collect();
        for (i, line) in shown.iter().enumerate() {
            let line = self.fit(line, 12.5, false, w - 40.);
            self.text(&line, x + 20., y + 162. + i as f32 * 17., 12.5, TEXT, false);
        }
        let by = y + h - 36.;
        let help = self.fit(help, 11.5, true, w - 170.);
        self.text(&help, x + 20., by + 18., 11.5, TEXT_DIM, true);
        self.button(
            button,
            x + w - 138.,
            by,
            120.,
            28.,
            Some(Hit::FishGiveUp),
            false,
        );
    }
}
