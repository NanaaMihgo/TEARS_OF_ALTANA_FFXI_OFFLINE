//! The Modern interface's quest tracker (ENGINE-AUTHORED, `crate::tracker`):
//! at the left under the two rows the status icons can take. It makes room
//! for an open window. The HUD layout editor moves it ("Quest tracker").
use super::draw::*;
use super::*;
use crate::tracker::{cut, Tracker, TEXT_ROWS, WAY_ROWS};

const WIDTH: f32 = 270.;
const TOP: f32 = 144.;
const INSET: f32 = 10.;
const ROW: f32 = 17.;
const WAY: [u8; 3] = [150, 196, 240];

impl Painter<'_> {
    fn tracker_rows(&self, tracker: &Tracker) -> (Vec<String>, Vec<String>) {
        let room = WIDTH - 2. * INSET;
        let fit = |text: &str| self.fit(text, 13., false, room);
        (
            cut(self.wrap(&tracker.text, 13., room), TEXT_ROWS, fit),
            tracker
                .way
                .as_ref()
                .map(|w| cut(self.wrap(w, 13., room), WAY_ROWS, fit))
                .unwrap_or_default(),
        )
    }
    pub(super) fn tracker_rect(&self, tracker: &Tracker) -> R {
        let (text, way) = self.tracker_rows(tracker);
        let rows = (text.len() + way.len()) as f32;
        R::new(14., TOP, WIDTH, 2. * INSET + 20. + rows * ROW)
    }
    pub(super) fn tracker(&mut self, tracker: &Tracker) {
        let r = self.tracker_rect(tracker);
        let s = self.s;
        let px = self.r(r.x, r.y, r.w, r.h);
        panel(self.canvas(), px, s);
        self.bound(px);
        let x = r.x + INSET;
        let title = self.fit(&tracker.title, 15., true, r.w - 2. * INSET);
        self.text(&title, x, r.y + INSET + 13., 15., TEXT_GOLD, true);
        let (text, way) = self.tracker_rows(tracker);
        let mut y = r.y + INSET + 33.;
        for (lines, rgb) in [(text, TEXT), (way, WAY)] {
            for line in lines {
                self.text(&line, x, y, 13., rgb, false);
                y += ROW;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::placement::Element;

    /// Shown while something is followed, clear of the other elements at
    /// every common size; away while a window is open.
    #[test]
    fn the_modern_tracker_shows_clear_of_the_hud() {
        let Some(font) = [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok()) else {
            return;
        };
        let hit = |a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)| {
            a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
        };
        for screen in [(1280, 720), (1920, 1080), (1024, 768), (2560, 1440)] {
            let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
            hud.set_modern_fonts(font.clone(), None).unwrap();
            hud.set_modern(Some(super::super::tests::state()));
            hud.set_field(FieldState {
                log: (0..9).map(|i| format!("Line {i}")).collect(),
                statuses: (0..32)
                    .map(|id| crate::field::Status {
                        id,
                        seconds: None,
                        faded: false,
                        mark: String::new(),
                    })
                    .collect(),
                ..FieldState::default()
            });
            let model = super::super::tests::model;
            let shown = |hud: &crate::hud::SceneHud| {
                hud.layout_rects()
                    .iter()
                    .find(|r| r.element == Element::ModernTracker)
                    .map(|r| r.rect)
            };
            hud.update_game(model(), screen, 1.).unwrap();
            assert!(shown(&hud).is_none());
            hud.set_tracker(Some(Tracker {
                title: "Minesweeper".into(),
                text: "Bring soot to the guard. ".repeat(20),
                way: Some("Exit to somewhere 120m north".into()),
            }));
            hud.update_game(model(), screen, 1.).expect("repaints");
            let at = shown(&hud).expect("the tracker is placed");
            for r in hud.layout_rects() {
                if r.element != Element::ModernTracker {
                    assert!(!hit(at, r.rect), "{screen:?}: {at:?} over {r:?}");
                }
            }
            let mut open = model();
            open.modal = Some(Modal::Warp {
                title: "Tutorial".into(),
                lines: Vec::new(),
                rows: Vec::new(),
                selected: 0,
            });
            hud.update_game(open, screen, 1.).unwrap();
            assert!(shown(&hud).is_none());
        }
    }
}
