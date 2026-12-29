//! The Classic interface's quest tracker (`crate::tracker`).
//!
//! ENGINE-AUTHORED: the original client has no tracker, so no record of its
//! own exists for it; it stands on the client's window theme, at the left
//! under the cast bar's and the battlefield countdown's places, where the
//! original draws nothing in the field.
//! It makes room for an open window or menu. The HUD layout editor moves it
//! ("Quest tracker").
use super::*;
use crate::field::FieldArt;
use crate::layout::Transform;
use crate::placement::Element;
use crate::tracker::{cut, TEXT_ROWS, WAY_ROWS};

/// The window's width, its place and its text's inset and row step.
const WIDTH: i32 = 210;
const AT: (i32, i32) = (16, 152);
const INSET: i32 = 7;
const ROW: i32 = 15;
const GOLD: [f32; 4] = [1., 0.86, 0.45, 1.];
const WAY: [f32; 4] = [0.62, 0.86, 1., 1.];
const TEXT: [f32; 4] = [1., 1., 1., 1.];

impl GameHud {
    /// The tracker to draw (`None`: nothing is followed; Modern draws its
    /// own from the same value).
    pub fn set_tracker(&mut self, tracker: Option<crate::tracker::Tracker>) {
        self.tracker = tracker;
    }
    pub(super) fn classic_tracker(&mut self, art: &FieldArt, screen: (u32, u32)) {
        let Some(tracker) = self.tracker.clone() else {
            return;
        };
        let room = WIDTH - 2 * INSET;
        let fit = |text: &str| art.fit_ellipsis(text, room);
        let mut rows = vec![(fit(&tracker.title), GOLD)];
        let step = cut(art.wrap(&tracker.text, room), TEXT_ROWS, fit);
        rows.extend(step.into_iter().map(|l| (l, TEXT)));
        if let Some(way) = &tracker.way {
            let way = cut(art.wrap(way, room), WAY_ROWS, fit);
            rows.extend(way.into_iter().map(|l| (l, WAY)));
        }
        let frame = (0, 0, WIDTH, 2 * INSET + rows.len() as i32 * ROW);
        let home = Transform {
            sx: 1.,
            sy: 1.,
            ox: AT.0 as f32,
            oy: AT.1 as f32,
        };
        let t = self.placed_at(Element::ClassicTracker, home, frame, screen);
        self.engine_box(t, frame);
        for (i, (line, tint)) in rows.iter().enumerate() {
            self.owned_text(art, t, line, (INSET, INSET + i as i32 * ROW), *tint, room);
        }
    }
    /// The ground of an engine window: the client's window theme, or a dark
    /// one without it.
    pub(super) fn engine_box(&mut self, t: Transform, frame: (i32, i32, i32, i32)) {
        let px = self.rect_px(t, frame);
        if self.skin.is_some() {
            self.theme_under(t, frame);
        } else {
            let w = self.canvas.width as usize;
            for y in px.y..px.y + px.h {
                for x in px.x..px.x + px.w {
                    let i = (y as usize * w + x as usize) * 4;
                    crate::hud::blend(&mut self.canvas.pixels[i..i + 4], [16, 14, 24], 0.7);
                }
            }
        }
        self.bounds.push(px);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::placement::{Layout, Placement};
    use crate::tracker::Tracker;

    /// Shown while something is followed, away while a window is open, and
    /// movable.
    #[test]
    fn the_classic_tracker_shows_the_step_and_the_way() {
        let Some(mut hud) = super::super::field::tests::hud_with_art() else {
            return;
        };
        let screen = (1280, 720);
        let model = super::super::field::tests::model;
        let place = |hud: &GameHud| {
            hud.layout_rects()
                .iter()
                .find(|r| r.element == Element::ClassicTracker)
                .map(|r| r.rect)
        };
        hud.set_retail_field(Some(crate::field::RetailField {
            log_rows: crate::field::LOG_LINES,
            ui_percent: 100,
        }));
        hud.set_field(crate::field::FieldState {
            log: vec!["Hello".into()],
            ..Default::default()
        });
        hud.update(model(), screen, 1.).unwrap();
        assert!(place(&hud).is_none());
        hud.set_tracker(Some(Tracker {
            title: "Minesweeper".into(),
            text: "Bring soot. ".repeat(40),
            way: Some("Exit 120m north".into()),
        }));
        hud.update(model(), screen, 1.).expect("a step repaints");
        let at = place(&hud).unwrap();
        for want in ["Minesweeper", "Bring soot", "120m north"] {
            assert!(
                hud.visible_lines().iter().any(|l| l.contains(want)),
                "{want}"
            );
        }
        assert_eq!(
            at.3 as i32,
            2 * INSET + ROW * (2 + TEXT_ROWS as i32),
            "a long step is cut"
        );
        let mut open = model();
        open.modal = Some(Modal::Warp {
            title: "Tutorial".into(),
            lines: Vec::new(),
            rows: Vec::new(),
            selected: 0,
        });
        hud.update(open, screen, 1.).unwrap();
        assert!(place(&hud).is_none(), "a window has the room");
        let mut layout = Layout::default();
        layout.set(
            Element::ClassicTracker,
            Placement::from_rect((300., 200.), (at.2, at.3), (1280., 720.), 100),
        );
        hud.set_layout(layout, None);
        hud.update(model(), screen, 1.).unwrap();
        let at = place(&hud).unwrap();
        assert_eq!((at.0, at.1), (300., 200.));
    }
}
