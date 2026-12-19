//! The Classic interface's battlefield countdown (`crate::countdown`): the
//! original client opens its window record `cnttime` while a battlefield's
//! time limit runs, a 128x24 window on its gradient sprite with an
//! hourglass (`frames` sprite 197) at (4, 4) and the time right-aligned 16
//! from its right edge, 6 under its top. With the record (HUD cache version
//! 8) it is drawn so; without it (an older cache) an ENGINE-AUTHORED window
//! of the same size on the client's window theme, without the hourglass.
//!
//! ENGINE-AUTHORED either way: the place (the record's own place is the
//! cast bar's, which the client shares; here it stands just under the cast
//! bar's own place, and the HUD layout editor moves it, "Battlefield
//! time"), and the defeat count after the hourglass.
use super::*;
use crate::countdown::Countdown;
use crate::field::FieldArt;
use crate::layout::Transform;
use crate::placement::Element;

/// The record's name.
pub(crate) const RECORD: &str = "cnttime";
/// The window's rect in the client's design space: the record's own (and
/// the stand-in's).
pub(crate) const WINDOW: (i32, i32, i32, i32) = (16, 94, 128, 24);
/// How far under its own place the window stands: the cast bar's height
/// and a gap (the two share the record's place).
pub(crate) const UNDER_CAST: i32 = 24 + 4;
/// The hourglass sprite of the `frames` sheet and where it stands.
const ICON_SPRITE: usize = 197;
const ICON_AT: (i32, i32) = (4, 4);
const ICON_SIDE: i32 = 16;
/// The time's right edge from the window's right, and its top.
const TIME_RIGHT: i32 = 16;
const TIME_TOP: i32 = 6;

const LABEL: [f32; 4] = [0.85, 0.8, 0.6, 1.];
const WHITE: [f32; 4] = [1., 1., 1., 1.];

impl GameHud {
    /// The countdown to draw (`None`: none; Modern draws its own).
    pub fn set_countdown(&mut self, countdown: Option<Countdown>) {
        self.countdown = countdown;
    }

    /// The window's own place before the player's layout: the record's
    /// corner place (or the stand-in's, top left) moved under the cast bar.
    pub(crate) fn countdown_home(art: &FieldArt, screen: (u32, u32)) -> Transform {
        let t = if art.menu(RECORD).is_some() {
            art.place(RECORD, screen)
        } else {
            crate::field::place(0, screen)
        };
        Transform {
            oy: t.oy + UNDER_CAST as f32,
            ..t
        }
    }

    /// Paint the countdown (owned field units; `screen` is the UI
    /// viewport).
    pub(super) fn countdown_window(&mut self, art: &FieldArt, screen: (u32, u32)) {
        let Some(c) = self.countdown.clone() else {
            return;
        };
        let record = art.menu(RECORD).filter(|m| !m.elements.is_empty());
        let window = record.map_or(WINDOW, |m| m.rect(0));
        let home = Self::countdown_home(art, screen);
        let t = self.placed_at(Element::ClassicCountdown, home, window, screen);
        let label_x = match record {
            Some(_) => {
                self.owned_menu_at(art, RECORD, t);
                // The hourglass the client draws over its window.
                let icon = ["framesus", "frames"].iter().find_map(|n| {
                    art.layout
                        .sheets
                        .get(*n)
                        .and_then(|s| s.get(ICON_SPRITE))
                        .filter(|q| !q.is_empty())
                        .cloned()
                });
                if let Some(quads) = icon {
                    let at = (window.0 + ICON_AT.0, window.1 + ICON_AT.1);
                    art.layout
                        .paint_quads(&mut self.canvas, t, &quads, at, WHITE);
                    window.0 + ICON_AT.0 + ICON_SIDE + 3
                } else {
                    window.0 + ICON_AT.0
                }
            }
            None => {
                self.theme_under(t, window);
                let px = self.rect_px(t, window);
                self.bounds.push(px);
                window.0 + ICON_AT.0
            }
        };
        let time = c.time();
        let w = art.text_width(&time);
        let right = window.0 + window.2 - TIME_RIGHT;
        self.owned_text(art, t, &time, (right - w, window.1 + TIME_TOP), c.tint(), w);
        // ENGINE-AUTHORED: the defeat count, smaller, before it (the
        // window has no room for the content's name).
        let room = right - w - 4 - label_x;
        if let Some((d, n)) = c.defeated.filter(|_| room > 8) {
            self.fitted_text(
                art,
                t,
                &format!("{d}/{n}"),
                (label_x, window.1 + TIME_TOP + 1),
                LABEL,
                room,
                (0.85, 0.6),
            );
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::field::RetailField;
    use crate::placement::{Layout, Placement};

    pub(crate) fn countdown(seconds: u32) -> Countdown {
        Countdown {
            label: "Battlefield".into(),
            seconds,
            limit: 1800,
            warning: seconds < 60 && seconds > 0,
            pulse: 0,
            defeated: Some((1, 3)),
        }
    }

    fn rect(hud: &GameHud) -> Option<(f32, f32, f32, f32)> {
        hud.layout_rects()
            .iter()
            .find(|r| r.element == Element::ClassicCountdown)
            .map(|r| r.rect)
    }

    fn field(hud: &mut GameHud) {
        hud.set_retail_field(Some(RetailField {
            log_rows: crate::field::LOG_LINES,
            ui_percent: 100,
        }));
    }

    #[test]
    fn the_countdown_shows_the_time_left_only_while_set() {
        let Some(mut hud) = super::super::field::tests::hud_with_art() else {
            return;
        };
        let screen = (1280, 720);
        field(&mut hud);
        hud.update(super::super::field::tests::model(), screen, 1.)
            .unwrap();
        assert!(rect(&hud).is_none());
        for (seconds, text) in [(1800, "30:00"), (75, "1:15"), (5400, "1:30:00")] {
            hud.set_countdown(Some(countdown(seconds)));
            hud.update(super::super::field::tests::model(), screen, 1.)
                .unwrap();
            let lines = hud.visible_lines();
            assert!(lines.iter().any(|l| l == text), "{lines:?}");
            assert!(lines.iter().any(|l| l == "1/3"), "{lines:?}");
            let r = rect(&hud).unwrap();
            assert_eq!((r.2, r.3), (WINDOW.2 as f32, WINDOW.3 as f32));
        }
        // The battlefield over: no window.
        hud.set_countdown(None);
        hud.update(super::super::field::tests::model(), screen, 1.)
            .unwrap();
        assert!(rect(&hud).is_none());
    }

    /// With the client's `cnttime` record it stands under the cast bar's
    /// own place, the record's size; the layout moves it.
    #[test]
    fn the_record_stands_under_the_cast_bar_and_the_layout_moves_it() {
        use crate::layout::{Element as El, Menu};
        let mut art = super::super::field::tests::art();
        art.corners.insert(RECORD.into(), 0);
        art.layout.menus.push(Menu {
            name: RECORD.into(),
            space: (512, 448),
            elements: vec![El {
                x: 16,
                y: 94,
                w: 128,
                h: 24,
                c: 0,
                d: 0,
                nav: [0; 12],
                refs: vec![],
            }],
        });
        let Some(mut hud) = super::super::field::tests::hud_with_art() else {
            return;
        };
        hud.set_field_art(Some(std::sync::Arc::new(art)));
        field(&mut hud);
        let screen = (1280, 720);
        hud.set_countdown(Some(countdown(42)));
        hud.update(super::super::field::tests::model(), screen, 1.)
            .unwrap();
        let home = rect(&hud).unwrap();
        assert_eq!(home, (16., (94 + UNDER_CAST) as f32, 128., 24.));
        let mut layout = Layout::default();
        layout.set(
            Element::ClassicCountdown,
            Placement::from_rect((600., 300.), (128., 24.), (1280., 720.), 100),
        );
        hud.set_layout(layout, None);
        hud.update(super::super::field::tests::model(), screen, 1.)
            .unwrap();
        let moved = rect(&hud).unwrap();
        assert!(
            (moved.0 - 600.).abs() <= 1. && (moved.1 - 300.).abs() <= 1.,
            "{moved:?}"
        );
    }
}
