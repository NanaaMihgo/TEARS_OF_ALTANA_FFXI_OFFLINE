//! The Modern interface's battlefield countdown (ENGINE-AUTHORED, in the
//! Modern windows' own style; `crate::countdown` holds what it shows): a
//! small window under the round map with the content's name and defeat
//! count, the time left large on the right (red and pulsing under the
//! warning, as the original client's) and a thin bar of the limit left.
//! The HUD layout editor moves it ("Battlefield time").
use super::draw::*;
use super::*;
use crate::countdown::Countdown;

/// The window's size.
const SIZE: (f32, f32) = (210., 46.);
/// The gap kept under the round map.
const UNDER_MAP: f32 = 8.;
const PAD: f32 = 8.;

impl Painter<'_> {
    /// The countdown's own rect: under the round map, right-aligned with it.
    pub(super) fn countdown_rect(&self, state: &ModernState) -> R {
        let map = self.minimap_rect(state);
        R::new(
            self.w - 12. - SIZE.0,
            map.y + map.h + UNDER_MAP,
            SIZE.0,
            SIZE.1,
        )
    }

    pub(super) fn countdown(&mut self, c: &Countdown, state: &ModernState) {
        let r = self.countdown_rect(state);
        let s = self.s;
        let px = self.r(r.x, r.y, r.w, r.h);
        panel(self.canvas(), px, s);
        self.bound(px);
        self.text(
            &c.heading(),
            r.x + PAD,
            r.y + PAD + 13.,
            13.,
            TEXT_GOLD,
            false,
        );
        let tint = c.tint();
        let base = if c.seconds == 0 {
            TEXT_DIM
        } else if c.warning {
            HP
        } else {
            TEXT
        };
        // The pulse dims the time toward the panel.
        let rgb = base.map(|v| (f32::from(v) * (0.35 + 0.65 * tint[3])) as u8);
        let time = c.time();
        let tw = self.width(&time, 20., false);
        self.text(
            &time,
            r.x + r.w - PAD - tw,
            r.y + PAD + 18.,
            20.,
            rgb,
            false,
        );
        // The limit left.
        let bar = self.r(r.x + PAD, r.y + r.h - PAD - 5., r.w - 2. * PAD, 5.);
        let colour = if c.warning { HP } else { TEXT_GOLD };
        let max = c.limit.max(1);
        gauge(self.canvas(), bar, c.seconds.min(max), max, colour, s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::placement::Element;

    fn font() -> Option<Vec<u8>> {
        [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok())
    }

    fn overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
        a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
    }

    fn countdown(seconds: u32) -> Countdown {
        Countdown {
            label: "Assault".into(),
            seconds,
            limit: 1800,
            warning: seconds < 60,
            pulse: 3,
            defeated: Some((2, 4)),
        }
    }

    /// A banner lies over the middle of either interface and goes again.
    #[test]
    fn a_banner_shows_over_the_windows_and_goes() {
        let Some(font) = font() else {
            return;
        };
        for modern in [false, true] {
            let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
            hud.set_modern_fonts(font.clone(), None).unwrap();
            hud.set_modern(modern.then(super::super::tests::state));
            let model = super::super::tests::model;
            let screen = (1280, 720);
            let plain = hud.update_game(model(), screen, 1.).unwrap().pixels.clone();
            hud.set_banner(Some("R A N K   3".into()));
            let shown = hud.update_game(model(), screen, 1.).unwrap().pixels.clone();
            let changed: Vec<usize> = (0..plain.len() / 4)
                .filter(|i| plain[i * 4..][..4] != shown[i * 4..][..4])
                .collect();
            assert!(changed.len() > 1000, "{}", changed.len());
            let (left, right) = changed
                .iter()
                .map(|i| i % 1280)
                .fold((1280, 0), |(a, b), x| (a.min(x), b.max(x)));
            assert!(
                (left + right).abs_diff(1280) < 40,
                "centred: {left} {right}"
            );
            assert!(hud.update_game(model(), screen, 1.).is_none(), "unchanged");
            hud.set_banner(None);
            assert_eq!(hud.update_game(model(), screen, 1.).unwrap().pixels, plain);
        }
    }

    /// Shown only when set, with the time and the name; clear of the
    /// other default elements (a full party with a pet out and a long log)
    /// at every common size.
    #[test]
    fn the_modern_countdown_shows_the_time_clear_of_the_hud() {
        let Some(font) = font() else {
            return;
        };
        let full_party = || FieldState {
            party: (0..6)
                .map(|i| crate::field::Member {
                    name: format!("Member {i}"),
                    statuses: (0..8).collect(),
                    ..crate::field::Member::default()
                })
                .collect(),
            statuses: (0..12)
                .map(|id| crate::field::Status {
                    id,
                    seconds: None,
                    faded: false,
                    mark: String::new(),
                })
                .collect(),
            log: (0..9).map(|i| format!("Line {i}")).collect(),
            ..FieldState::default()
        };
        // At a HUD scale above 1 the design screen shrinks and the default
        // elements crowd each other (a full party list reaches the round
        // map itself, the hotbar the map's foot): there only the map and
        // the target are checked.
        for (screen, scale) in [
            ((1280, 720), 1.),
            ((1920, 1080), 1.),
            ((1024, 768), 1.),
            ((2560, 1440), 1.),
            ((2560, 1440), 1.5),
        ] {
            let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
            hud.set_modern_fonts(font.clone(), None).unwrap();
            hud.set_modern(Some(ModernState {
                scale,
                ..super::super::tests::state()
            }));
            hud.set_field(full_party());
            hud.set_pet_gauge(Some(crate::pet::PetGauge {
                name: "Carbuncle".into(),
                hp: (40, 80),
                mp: (25, 50),
                tp: Some(1200),
            }));
            hud.update_game(super::super::tests::model(), screen, 1.)
                .unwrap();
            assert!(!hud
                .layout_rects()
                .iter()
                .any(|r| r.element == Element::ModernCountdown));
            for seconds in [1800, 42, 0] {
                hud.set_modern(Some(ModernState {
                    scale,
                    countdown: Some(countdown(seconds)),
                    ..super::super::tests::state()
                }));
                hud.update_game(super::super::tests::model(), screen, 1.)
                    .unwrap();
                let lines = hud.visible_lines();
                let time = crate::countdown::clock(seconds);
                assert!(lines.contains(&time), "{lines:?}");
                assert!(lines.iter().any(|l| l == "Assault 2/4"), "{lines:?}");
                let rects = hud.layout_rects().to_vec();
                let mine = rects
                    .iter()
                    .find(|r| r.element == Element::ModernCountdown)
                    .expect("the countdown is a layout element")
                    .rect;
                assert!(mine.0 >= 0. && mine.0 + mine.2 <= screen.0 as f32);
                assert!(mine.1 >= 0. && mine.1 + mine.3 <= screen.1 as f32);
                for other in rects.iter().filter(|r| {
                    r.element != Element::ModernCountdown
                        && (scale == 1.
                            || matches!(r.element, Element::ModernMinimap | Element::ModernTarget))
                }) {
                    assert!(
                        !overlap(mine, other.rect),
                        "{:?} {:?} under the countdown {mine:?} at {screen:?} x{scale}",
                        other.element,
                        other.rect
                    );
                }
            }
        }
    }
}
