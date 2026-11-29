//! re896: entering the world from the title (Continue, a new character's
//! first area): the busy screen in both interface styles. Modern is the
//! shared Modern loading screen ([`crate::modern::loading`], the same one a
//! zone change shows); Classic keeps the client's look: the owned key art
//! dimmed behind an owned window-skin frame holding the destination, the
//! stage and the Classic gauge. The viewer supplies the destination and the
//! stage ([`TitleHud::set_loading`]).
use super::{TitleHud, DETAIL, SELECTED, TEXT};
use crate::game::Rect;
use crate::hud::Canvas;
use crate::modern::loading::{self, Ink, LoadingView};

impl Ink for TitleHud {
    fn canvas(&mut self) -> &mut Canvas {
        &mut self.canvas
    }
    fn text(&mut self, text: &str, x: f32, baseline: f32, size: f32, rgb: [u8; 3]) {
        if rgb == [0, 0, 0] {
            self.text_quiet(text, x, baseline, size, rgb);
        } else {
            TitleHud::text(self, text, x, baseline, size, rgb);
        }
    }
    fn width(&self, text: &str, size: f32) -> f32 {
        self.measure(text, size)
    }
}

impl TitleHud {
    /// re896: the busy screen's destination and the load's stage of its
    /// stages (`None`: not known), shown by both styles.
    pub fn set_loading(&mut self, area: Option<String>, progress: Option<(u8, u8)>) {
        let next = (area.filter(|a| !a.is_empty()), progress);
        if self.loading != next {
            self.loading = next;
            self.key = None;
        }
    }
    /// Modern: the shared loading screen.
    pub(super) fn modern_busy(&mut self, label: &str, screen: (u32, u32)) {
        let (area, progress) = self.loading.clone();
        let s = (screen.0 as f32 / 1280.).min(screen.1 as f32 / 720.);
        let (destination, message) = match &area {
            Some(area) => (area.as_str(), label),
            None => (label, ""),
        };
        let view = LoadingView {
            kicker: "Now loading",
            destination,
            message,
            progress,
            failed: false,
            button: None,
            hint: "",
        };
        // The backdrop is opaque; the scenery (if any) stays behind it.
        loading::paint(self, screen, s, &view);
        self.hint_drawn = true;
    }
    /// Classic: the label (and the destination and gauge when known) in
    /// the owned window frame over the dimmed key art.
    pub(super) fn classic_busy(&mut self, label: &str, w: f32, h: f32, s: f32) {
        let line = 24. * s;
        let pad = 16. * s;
        let (area, progress) = self.loading.clone();
        let rows = 1.
            + f32::from(u8::from(area.is_some())) * 1.2
            + f32::from(u8::from(progress.is_some())) * 0.9;
        let ww = (w - 32. * s).min(460. * s);
        let wh = pad * 2. + line * rows;
        let top = (h * 0.45).min(h - wh - 40. * s).max(4. * s);
        let win = self.window((w - ww) / 2., top, ww, wh, s);
        let mut y = win.y as f32 + pad + line * 0.7;
        let centre = |hud: &Self, text: &str, size: f32| {
            let width = hud.measure(text, size);
            win.x as f32 + ((ww - width) / 2.).max(8. * s)
        };
        if let Some(area) = &area {
            let area = self.fit(area, 19. * s, ww - 24. * s);
            let x = centre(self, &area, 19. * s);
            self.text(&area, x, y, 19. * s, SELECTED);
            y += line * 1.2;
        }
        let x = centre(self, label, 17. * s);
        self.text(label, x, y, 17. * s, TEXT);
        if let Some((step, steps)) = progress {
            y += line * 0.55;
            let count = format!("{step} / {steps}");
            let cw = self.measure(&count, 13. * s);
            let bar = Rect {
                x: (win.x as f32 + 24. * s) as u32,
                y: y as u32,
                w: (ww - 48. * s - cw - 10. * s).max(8.) as u32,
                h: (8. * s).max(3.) as u32,
            };
            crate::game::classic_progress(
                &mut self.canvas,
                bar,
                f32::from(step) / f32::from(steps.max(1)),
            );
            self.text(
                &count,
                (bar.x + bar.w) as f32 + 10. * s,
                y + 8. * s,
                13. * s,
                DETAIL,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::title::{Screen, TitleModel};

    fn model(label: &str) -> TitleModel {
        TitleModel {
            screen: Screen::Busy(label.into()),
            message: None,
            hint: "Please wait".into(),
        }
    }

    /// Both styles show the destination, the stage label and a filled
    /// gauge; Modern's backdrop is opaque at every size.
    fn font() -> Option<Vec<u8>> {
        [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok())
    }

    #[test]
    fn busy_screen_shows_destination_and_stage_in_both_styles() {
        let Some(font) = font() else {
            return;
        };
        for modern in [false, true] {
            for size in [(1280, 720), (1920, 1080), (800, 600)] {
                let mut hud = TitleHud::new(font.clone()).unwrap();
                hud.set_modern(modern);
                hud.set_loading(Some("Northern San d'Oria".into()), Some((2, 4)));
                let canvas = hud.update(&model("Loading Alice..."), size, 1.).unwrap();
                let opaque = canvas.pixels.chunks(4).all(|p| p[3] == 255);
                if modern {
                    assert!(opaque, "{size:?}: the Modern backdrop is opaque");
                }
                let shown = hud.visible_lines().join(" | ");
                assert!(shown.contains("Northern San d'Oria"), "{modern} {shown}");
                assert!(shown.contains("Loading Alice..."), "{modern} {shown}");
                assert!(shown.contains("2 / 4"), "{modern} {shown}");
                if modern {
                    assert!(shown.contains("NOW LOADING"), "{shown}");
                    assert!(!shown.contains("Please wait"), "the hint is the stage bar");
                }
            }
        }
        // Without a destination the label alone (as before re896).
        let mut hud = TitleHud::new(font).unwrap();
        hud.update(&model("Loading Alice..."), (1280, 720), 1.);
        let shown = hud.visible_lines().join(" | ");
        assert!(shown.contains("Loading Alice...") && !shown.contains(" / "));
    }
}
