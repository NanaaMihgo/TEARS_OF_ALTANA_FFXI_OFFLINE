//! Catalog travel uses the same owned windows, font cells and selection hand.
use super::*;
impl GameHud {
    pub(super) fn area_loading(&mut self, m: &Model, screen: (u32, u32), d: f32) {
        let Some(Modal::AreaLoading {
            destination,
            message,
            failed,
            cancellable,
            progress,
        }) = &m.modal
        else {
            return;
        };
        self.dialogue = None;
        self.page = 0;
        self.pages = 1;
        // Opaque full-screen transition: the departing scene cannot look playable.
        self.fill(
            Rect {
                x: 0,
                y: 0,
                w: screen.0,
                h: screen.1,
            },
            [8, 12, 25, 255],
        );
        let x = (screen.0 as f32 / d - 560.) / 2.;
        let y = (screen.1 as f32 / d - 220.) / 2.;
        let window = rect(x, y, 560., 220., d, screen);
        self.bounds.push(window);
        self.frame(window, d);
        self.text(
            if *failed {
                "Area unavailable"
            } else {
                "Loading area"
            },
            rect(x + 16., y + 12., 528., 28., d, screen),
            20. * d,
            [236, 216, 149],
            1,
        );
        self.text(
            destination,
            rect(x + 16., y + 50., 528., 35., d, screen),
            18. * d,
            [235, 239, 251],
            1,
        );
        // re896: the load's stage on the client's own gauge (the field's
        // cast bar art when the owned HUD is loaded), with "n / m".
        let message_y = if let Some((step, steps)) = progress.filter(|_| !*failed) {
            let bar = rect(x + 16., y + 90., 440., 10., d, screen);
            let fraction = f32::from(step) / f32::from(steps.max(1));
            if !self.owned_progress(bar, fraction) {
                classic_progress(&mut self.canvas, bar, fraction);
            }
            self.text(
                &format!("{step} / {steps}"),
                rect(x + 468., y + 84., 76., 22., d, screen),
                13. * d,
                [168, 185, 214],
                1,
            );
            112.
        } else {
            94.
        };
        self.text(
            message,
            rect(x + 16., y + message_y, 528., 166. - message_y, d, screen),
            13. * d,
            [168, 185, 214],
            4,
        );
        if *cancellable || *failed {
            self.button(
                if *failed { "Back" } else { "Cancel" },
                rect(x + 444., y + 178., 100., 30., d, screen),
                Hit::TravelClose,
                true,
                d,
            );
        }
        // Frame interiors are translucent in the ordinary HUD. Composite them
        // against the loading matte here, never against the departing world.
        for pixel in self.canvas.pixels.as_chunks_mut::<4>().0 {
            let alpha = pixel[3] as u32;
            for (channel, background) in [8u32, 12, 25].into_iter().enumerate() {
                pixel[channel] =
                    ((pixel[channel] as u32 * alpha + background * (255 - alpha)) / 255) as u8;
            }
            pixel[3] = 255;
        }
        self.heights = (screen.1, 0);
    }

    /// re896: a progress gauge in `r` from the owned cast bar's art (the
    /// sprite the field's cast bar fills); `false` without the owned HUD.
    pub(super) fn owned_progress(&mut self, r: Rect, fraction: f32) -> bool {
        let Some(art) = self.field_art.clone() else {
            return false;
        };
        let cast_quad = || {
            let rf = art.menu("casttime")?.elements.get(1)?.refs.first()?;
            art.layout
                .sheets
                .get(&rf.sheet)?
                .get(rf.sprite as usize)?
                .first()
                .cloned()
        };
        let Some(q) = cast_quad() else {
            return false;
        };
        let (x0, y0) = q.verts[0];
        let (x1, y1) = q.verts[3];
        let (bw, bh) = (i32::from(x1 - x0), i32::from(y1 - y0));
        if bw <= 0 || bh <= 0 || r.w == 0 || r.h == 0 {
            return false;
        }
        let t = crate::layout::Transform {
            sx: r.w as f32 / bw as f32,
            sy: r.h as f32 / bh as f32,
            ox: r.x as f32,
            oy: r.y as f32,
        };
        // The trough: the sprite dimmed; the fill: the sprite cut to the
        // fraction at full strength (as the cast bar draws its progress).
        let mut quads = vec![crate::field::quad(
            q.image,
            (0, 0, bw, bh),
            q.src,
            [0x40, 0x40, 0x48, 0x80],
        )];
        let len = (bw as f32 * fraction.clamp(0., 1.)).round() as i32;
        if len > 0 {
            let src_w = ((q.src.0 as f32) * fraction.clamp(0., 1.)).max(1.) as i16;
            quads.push(crate::field::quad(
                q.image,
                (0, 0, len, bh),
                (src_w, q.src.1, q.src.2, q.src.3),
                [0x80, 0x80, 0x80, 0x80],
            ));
        }
        art.layout
            .paint_quads(&mut self.canvas, t, &quads, (0, 0), [1., 1., 1., 1.]);
        true
    }
}

/// re896: the authored Classic progress gauge (the original gauge's
/// track and a gold fill, as the HUD bars draw them), for the loading
/// screens without the owned cast bar art.
pub(crate) fn classic_progress(canvas: &mut Canvas, r: Rect, fraction: f32) {
    let value = (fraction.clamp(0., 1.) * 1000.).round() as u32;
    bar(
        canvas,
        r,
        value,
        1000,
        percent(value, 1000),
        [236, 216, 149],
    );
}

impl GameHud {
    pub(super) fn travel(&mut self, m: &Model, screen: (u32, u32), d: f32) {
        let Some(Modal::Travel {
            destinations,
            current,
            selected,
            journey,
            progress,
            cancellable,
            error,
        }) = &m.modal
        else {
            return;
        };
        self.dialogue = None;
        self.page = 0;
        self.pages = 1;
        let x = (screen.0 as f32 / d - 616.) / 2.;
        let y = (screen.1 as f32 / d - 436.) / 2.;
        let window = rect(x, y, 616., 436., d, screen);
        self.bounds.push(window);
        self.frame(window, d);
        let gold = [236, 216, 149];
        let white = [235, 239, 251];
        let muted = [168, 185, 214];
        self.text(
            "Travel",
            rect(x + 16., y + 12., 584., 27., d, screen),
            20. * d,
            gold,
            1,
        );
        self.text(
            if *journey {
                "Travel carries your character and saves your journey."
            } else {
                "Choose an area, then create or continue your character."
            },
            rect(x + 16., y + 45., 584., 40., d, screen),
            13. * d,
            white,
            2,
        );
        self.frame(rect(x + 16., y + 88., 584., 216., d, screen), d);
        for (index, name) in destinations.iter().take(8).enumerate() {
            let top = y + 92. + index as f32 * 26.;
            let row = rect(x + 24., top, 568., 25., d, screen);
            if index == *selected {
                self.selection_band(row);
                self.selection_hand(rect(x + 26., top + 2., 20., 20., d, screen));
            }
            let extent = name.chars().map(|c| self.advance(c, 14.)).sum::<f32>();
            let size = 14. * (411. / extent.max(1.)).min(1.);
            self.text(
                name,
                rect(x + 52., top, 412., 25., d, screen),
                size * d,
                if index == *selected { gold } else { white },
                1,
            );
            if index == *current {
                self.text(
                    "Current",
                    rect(x + 490., top, 98., 25., d, screen),
                    12. * d,
                    muted,
                    1,
                );
            }
            if progress.is_none() {
                self.hits.push((row, Hit::TravelChoose(index)));
            }
        }
        let message = progress
            .as_deref()
            .or(error.as_deref())
            .unwrap_or(if *journey {
                "Finish combat and close dialogue before travelling."
            } else {
                "Up/Down selects. Enter opens. Esc returns."
            });
        self.text(
            message,
            rect(x + 16., y + 314., 584., 67., d, screen),
            12. * d,
            if error.is_some() && progress.is_none() {
                gold
            } else {
                muted
            },
            4,
        );
        let open = if selected == current {
            "Return"
        } else if *journey {
            "Travel"
        } else {
            "Open area"
        };
        self.button(
            open,
            rect(x + 16., y + 394., 150., 30., d, screen),
            Hit::TravelOpen,
            progress.is_none() && *selected < destinations.len(),
            d,
        );
        self.button(
            if progress.is_some() { "Cancel" } else { "Back" },
            rect(x + 500., y + 394., 100., 30., d, screen),
            Hit::TravelClose,
            progress.is_none() || *cancellable,
            d,
        );
        self.heights = (window.y + window.h, 0);
    }
}
