//! The Classic interface's hotbar (ENGINE-AUTHORED: the client has no
//! hotbar). Ten slots on keys 1..9 and 0 and a set tab, drawn on the
//! client's window theme (the same theme and recessed slots the engine's
//! windows use, `crate::skin`) and its text, list arrows and item icons;
//! no art of its own. By default it stands centred just above the log,
//! right of the command menus' and action lists' column and left of the
//! target window (on a screen too narrow for that, right-aligned above the
//! target window's title); the HUD layout editor moves it ("Hotbar").
//!
//! Every size here is authored, in the owned field's UI units.
use super::*;
use crate::field::{ClassicHotbar, FieldArt};
use crate::layout::Transform;
use crate::placement::Element;

/// One slot's size and the gap between slots.
pub(crate) const SLOT: (i32, i32) = (44, 32);
pub(crate) const GAP: i32 = 2;
/// The set tab left of the slots (its number and two arrows).
pub(crate) const TAB: i32 = 16;
/// The padding inside the bar's window.
pub(crate) const PAD: i32 = 4;
/// The bar's size: the tab and ten slots in one row.
pub(crate) const BAR: (i32, i32) = (
    PAD * 2 + TAB + GAP + 10 * SLOT.0 + 9 * GAP,
    PAD * 2 + SLOT.1,
);
/// The padlock's tab over the bar's left end.
const LOCK_W: i32 = 20;
/// The default distance from the right edge and above the log's top (or,
/// on a narrow screen, the target window's title).
const RIGHT: i32 = 16;
const ABOVE: i32 = 4;
/// The gap kept beside the left column's windows and the target window.
const BESIDE: i32 = 6;

const WHITE: [f32; 4] = [1., 1., 1., 1.];
const GREY: [f32; 4] = [0.72, 0.72, 0.72, 1.];
const KEY: [f32; 4] = [0.85, 0.8, 0.6, 1.];
/// The dark laid over a slot while its recast runs.
const SHADE: [u8; 4] = [0, 0, 0, 150];
const RECAST: [f32; 4] = [1.0, 0.85, 0.35, 1.];

impl GameHud {
    /// The Classic hotbar to draw (`None`: none; Modern draws its own).
    pub fn set_hotbar(&mut self, hotbar: Option<ClassicHotbar>) {
        self.hotbar = hotbar;
    }

    /// The pointer target under `point` in the last paint (the hotbar's
    /// slots and set arrows, the action lists' rows, a window's targets),
    /// whether or not a modal is open; `None` when the last paint was for
    /// another size.
    pub fn field_hit(&self, point: (f32, f32), screen: (u32, u32), dpi: f32) -> Option<Hit> {
        let key = self.key.as_ref()?;
        if key.1 != screen || key.2 != self.window_scale(screen, dpi).to_bits() {
            return None;
        }
        // The last painted (topmost) target first.
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| r.contains(point))
            .map(|(_, h)| *h)
    }

    /// The bar's own place (UI units) before the player's layout: just
    /// above the log's top edge, centred on the screen but kept right of
    /// the log's own window (the column the command menus, the action lists
    /// and their details windows open in) and left of the target window
    /// (with its title). Where the screen is too narrow for that, right
    /// aligned above the target window's title.
    pub(crate) fn hotbar_home(art: &FieldArt, screen: (u32, u32)) -> (i32, i32) {
        let (sw, sh) = (screen.0 as i32, screen.1 as i32);
        // The target window as drawn (its title tab stands above its rect).
        let target = art.drawn_rect("targetwi").map(|r| {
            let t = art.place("targetwi", screen);
            (t.ox as i32 + r.0, t.oy as i32 + r.1)
        });
        let log = art.menu("logwindo").map(|m| {
            let t = art.place("logwindo", screen);
            let r = m.rect(0);
            (t.ox as i32 + r.0 + r.2, t.oy as i32 + r.1)
        });
        if let Some((log_right, log_top)) = log {
            let left = log_right + BESIDE;
            let right = target.map_or(sw - RIGHT, |(x, _)| x - BESIDE);
            if right - left >= BAR.0 {
                let x = ((sw - BAR.0) / 2).clamp(left, right - BAR.0);
                return (x, (log_top - ABOVE - BAR.1).max(0));
            }
        }
        let x = sw - RIGHT - BAR.0;
        let top = target.map_or(sh - 200, |(_, y)| y);
        (x.max(0), (top - ABOVE - BAR.1).max(0))
    }

    /// Paint the bar (owned field units; `screen` is the UI viewport).
    pub(super) fn classic_hotbar(&mut self, art: &FieldArt, screen: (u32, u32)) {
        let Some(bar) = self.hotbar.clone() else {
            return;
        };
        let (hx, hy) = Self::hotbar_home(art, screen);
        let home = Transform {
            sx: 1.,
            sy: 1.,
            ox: hx as f32,
            oy: hy as f32,
        };
        let t = self.placed_at(Element::ClassicHotbar, home, (0, 0, BAR.0, BAR.1), screen);
        self.theme_under(t, (0, 0, BAR.0, BAR.1));
        let whole = self.rect_px(t, (0, 0, BAR.0, BAR.1));
        self.bounds.push(whole);
        // The set tab: its number between the list arrows (`numctrl` 4
        // up, 3 down, as the action lists' page marks).
        let tab = (PAD, PAD, TAB, SLOT.1);
        let label = format!("{}", bar.set + 1);
        let w = art.text_width(&label);
        self.owned_text(
            art,
            t,
            &label,
            (tab.0 + (TAB - w) / 2, tab.1 + (SLOT.1 - 16) / 2),
            KEY,
            TAB,
        );
        let marks = art
            .layout
            .sheets
            .get("numctrl")
            .is_some_and(|s| s.len() > 4);
        for (sprite, y, forward) in [(4, tab.1 - 2, false), (3, tab.1 + SLOT.1 - 12, true)] {
            if marks {
                art.layout.paint_turned_sprite(
                    &mut self.canvas,
                    t,
                    "numctrl",
                    sprite,
                    (tab.0 + 3, y),
                );
            }
            let r = self.rect_px(t, (tab.0, y.max(tab.1), TAB, 12));
            self.hits.push((r, Hit::HotbarSet(forward)));
        }
        let skin = self.skin.clone();
        for (i, slot) in bar.slots.iter().take(10).enumerate() {
            let x = PAD + TAB + GAP + i as i32 * (SLOT.0 + GAP);
            let r = (x, PAD, SLOT.0, SLOT.1);
            let px = self.rect_px(t, r);
            if let Some(skin) = &skin {
                skin.paint_inset(&mut self.canvas, px, t.sx);
            }
            self.hits.push((px, Hit::HotbarSlot(i as u8)));
            let empty = slot.label.is_empty();
            let dim = slot.blocked || slot.fallback;
            // The slot's key, top left.
            let key = format!("{}", (i + 1) % 10);
            self.small_text(
                art,
                t,
                &key,
                (x + 2, PAD),
                if empty { GREY } else { KEY },
                0.7,
            );
            if empty {
                continue;
            }
            if let Some(icon) = slot.item.and_then(|id| self.list_icon(id)) {
                let (ix, iy) = t.point((x + SLOT.0 - 18) as f32, (PAD + 1) as f32);
                self.icon(&icon, (ix, iy), slot.blocked);
            }
            if let Some(count) = slot.count {
                let text = format!("{count}");
                let w = (art.text_width(&text) as f32 * 0.7).ceil() as i32;
                let at = if slot.item.is_some() {
                    (x + SLOT.0 - 2 - w, PAD + 9)
                } else {
                    (x + SLOT.0 - 2 - w, PAD)
                };
                self.small_text(art, t, &text, at, WHITE, 0.7);
            }
            // The name along the slot's foot, smaller to fit.
            let tint = if dim { GREY } else { WHITE };
            self.fitted_text(
                art,
                t,
                &slot.label,
                (x + 2, PAD + SLOT.1 - 16),
                tint,
                SLOT.0 - 4,
                (0.75, 0.8),
            );
            if let Some((seconds, total)) = slot.recast.filter(|r| r.0 > 0) {
                // The shade over the slot drains to its foot as the recast
                // runs out.
                use crate::modern::draw::{fill_round, R};
                let h = px.h as f32 * seconds.min(total) as f32 / total.max(1) as f32;
                let shade = R::new(px.x as f32, (px.y + px.h) as f32 - h, px.w as f32, h);
                fill_round(&mut self.canvas, shade, 0., SHADE, SHADE);
                let text = if seconds >= 60 {
                    format!("{}:{:02}", seconds / 60, seconds % 60)
                } else {
                    format!("{seconds}")
                };
                let w = art.text_width(&text);
                self.owned_text(
                    art,
                    t,
                    &text,
                    (x + (SLOT.0 - w) / 2, PAD + 6),
                    RECAST,
                    SLOT.0,
                );
            }
        }
        // The padlock, a small tab over the bar's left end.
        let tab = (0, -16, LOCK_W, 15);
        self.theme_under(t, tab);
        let r = self.rect_px(t, tab);
        self.bounds.push(r);
        self.hits.push((r, Hit::HotbarLock));
        let side = 11. * t.sx;
        crate::modern::draw::padlock(
            &mut self.canvas,
            r.x as f32 + (r.w as f32 - side) / 2.,
            r.y as f32 + (r.h as f32 - side) / 2.,
            side,
            bar.locked,
        );
        // The line over the bar (how to fill it, the last change).
        if let Some(hint) = bar.hint.as_deref().filter(|h| !h.is_empty()) {
            let room = BAR.0 - 8 - LOCK_W;
            let w = (art.text_width(hint) as f32 * 0.8).ceil() as i32;
            let w = w.min(room);
            let strip = (BAR.0 - w - 8, -16, w + 8, 15);
            self.theme_under(t, strip);
            self.fitted_text(
                art,
                t,
                hint,
                (strip.0 + 4, strip.1 + 1),
                WHITE,
                w,
                (0.8, 0.5),
            );
        }
    }

    /// `text` at `scale` of the field's text size, its top at `at`.
    fn small_text(
        &mut self,
        art: &FieldArt,
        t: Transform,
        text: &str,
        at: (i32, i32),
        tint: [f32; 4],
        scale: f32,
    ) {
        let (px, py) = t.point(at.0 as f32, at.1 as f32);
        let small = Transform {
            sx: t.sx * scale,
            sy: t.sy * scale,
            ox: px,
            oy: py,
        };
        let room = (art.text_width(text) + 2).max(1);
        self.owned_text(art, small, text, (0, 0), tint, room);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{HotbarSlot, RetailField};
    use crate::placement::{Layout, Placement};

    fn bar() -> ClassicHotbar {
        let mut slots = vec![HotbarSlot::default(); 10];
        slots[0] = HotbarSlot {
            label: "Cure".into(),
            recast: Some((12, 30)),
            ..HotbarSlot::default()
        };
        slots[1] = HotbarSlot {
            label: "Salve".into(),
            count: Some(3),
            fallback: true,
            ..HotbarSlot::default()
        };
        slots[9] = HotbarSlot {
            label: "Fast Blade".into(),
            blocked: true,
            ..HotbarSlot::default()
        };
        ClassicHotbar {
            set: 1,
            sets: 4,
            locked: false,
            slots,
            hint: Some("Hotbar 2-1: Cure".into()),
        }
    }

    fn overlap(a: Rect, b: Rect) -> bool {
        a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
    }

    #[test]
    fn the_bar_draws_ten_slots_and_set_arrows_clear_of_the_retail_windows() {
        let Some(mut hud) = super::super::field::tests::hud_with_art() else {
            return;
        };
        for (screen, percent) in [((1280, 720), 100), ((640, 480), 100), ((2560, 1440), 200)] {
            hud.set_retail_field(Some(RetailField {
                log_rows: crate::field::LOG_LINES,
                ui_percent: percent,
            }));
            hud.set_layout(Layout::default(), None);
            hud.set_hotbar(None);
            hud.update(super::super::field::tests::model(), screen, 1.)
                .unwrap();
            let without = hud.layout_rects().to_vec();
            assert!(hud.field_hit((1., 1.), screen, 1.).is_none());
            hud.set_hotbar(Some(bar()));
            hud.update(super::super::field::tests::model(), screen, 1.)
                .unwrap();
            let hits = hud.hit_regions();
            let slots: Vec<Rect> = (0..10u8)
                .map(|i| {
                    hits.iter()
                        .find(|(_, h)| *h == Hit::HotbarSlot(i))
                        .unwrap_or_else(|| panic!("slot {i} at {screen:?}"))
                        .0
                })
                .collect();
            for f in [false, true] {
                assert!(
                    hits.iter().any(|(_, h)| *h == Hit::HotbarSet(f)),
                    "{screen:?}"
                );
            }
            // Slots in a row, left to right, apart, on screen.
            for w in slots.windows(2) {
                assert!(w[0].x + w[0].w <= w[1].x, "{screen:?}");
            }
            for s in &slots {
                assert!(s.w > 0 && s.h > 0);
                assert!(s.x + s.w <= screen.0 && s.y + s.h <= screen.1);
                // A click lands on the slot.
                let c = (s.x as f32 + s.w as f32 / 2., s.y as f32 + s.h as f32 / 2.);
                assert!(hud.covers(c));
            }
            let c = (
                slots[3].x as f32 + slots[3].w as f32 / 2.,
                slots[3].y as f32 + slots[3].h as f32 / 2.,
            );
            assert_eq!(hud.field_hit(c, screen, 1.), Some(Hit::HotbarSlot(3)));
            // Clear of the retail windows drawn without the bar.
            let rects = hud.layout_rects().to_vec();
            let bar = rects
                .iter()
                .find(|r| r.element == Element::ClassicHotbar)
                .expect("the bar is a layout element");
            let bar_px = Rect {
                x: bar.rect.0.max(0.) as u32,
                y: bar.rect.1.max(0.) as u32,
                w: bar.rect.2.max(0.) as u32,
                h: bar.rect.3.max(0.) as u32,
            };
            for other in without.iter().filter(|r| {
                matches!(
                    r.element,
                    Element::ClassicLog
                        | Element::ClassicParty
                        | Element::ClassicTarget
                        | Element::ClassicStatus
                        | Element::ClassicCast
                )
            }) {
                let o = Rect {
                    x: other.rect.0.max(0.) as u32,
                    y: other.rect.1.max(0.) as u32,
                    w: other.rect.2.max(0.) as u32,
                    h: other.rect.3.max(0.) as u32,
                };
                assert!(
                    !overlap(bar_px, o),
                    "{:?} {o:?} under the bar {bar_px:?} at {screen:?}",
                    other.element
                );
            }
            // Its slot labels are drawn.
            assert!(hud.visible_lines().iter().any(|l| l.contains("Cure")));
        }
    }

    #[test]
    fn the_layout_moves_the_bar_and_its_hit_areas() {
        let Some(mut hud) = super::super::field::tests::hud_with_art() else {
            return;
        };
        let screen = (1280, 720);
        hud.set_retail_field(Some(RetailField {
            log_rows: crate::field::LOG_LINES,
            ui_percent: 100,
        }));
        hud.set_hotbar(Some(bar()));
        hud.update(super::super::field::tests::model(), screen, 1.)
            .unwrap();
        let home = hud
            .hit_regions()
            .into_iter()
            .find(|(_, h)| *h == Hit::HotbarSlot(0))
            .unwrap()
            .0;
        let mut layout = Layout::default();
        layout.set(
            Element::ClassicHotbar,
            Placement::from_rect((40., 40.), (BAR.0 as f32, BAR.1 as f32), (1280., 720.), 100),
        );
        hud.set_layout(layout, None);
        hud.update(super::super::field::tests::model(), screen, 1.)
            .unwrap();
        let moved = hud
            .hit_regions()
            .into_iter()
            .find(|(_, h)| *h == Hit::HotbarSlot(0))
            .unwrap()
            .0;
        assert_ne!(home, moved);
        assert!(moved.y < 120, "{moved:?}");
    }

    /// The Classic windows as drawn by default (party with job blocks,
    /// log, target, status strip, cast bar, hotbar, the macro palette
    /// shown while Ctrl or Alt is held, the pet gauge and the battlefield
    /// countdown) keep apart at the
    /// common screen sizes and HUD scales; the hotbar stands above the log
    /// where there is room beside the left column, and the status strip is
    /// centred across the top.
    #[test]
    fn default_classic_windows_keep_apart_at_every_size_and_hud_scale() {
        use crate::field::{FieldState, JobLevel, Member, Status};
        let Some(mut hud) = super::super::field::tests::hud_with_art() else {
            return;
        };
        let member = |name: &str, job: u8| Member {
            name: name.into(),
            job: Some(JobLevel { job, level: 2 }),
            hp: (101, 143),
            mp: (1870, 2257),
            tp: 1870,
            ..Member::default()
        };
        let as_px = |r: (f32, f32, f32, f32)| Rect {
            x: r.0.max(0.) as u32,
            y: r.1.max(0.) as u32,
            w: r.2.max(0.) as u32,
            h: r.3.max(0.) as u32,
        };
        for screen in [(2510, 1346), (1920, 1080), (1280, 720), (3840, 2160)] {
            for hud_scale in [1., 1.25, 1.5, 2.] {
                let percent = crate::field::retail_ui_percent(screen.1, 1., hud_scale);
                let unit = f32::from(percent) / 100.;
                let view = (
                    (screen.0 as f32 / unit) as u32,
                    (screen.1 as f32 / unit) as u32,
                );
                if view.1 < crate::field::DESIGN.1 as u32 {
                    // Shorter than the client's own windows' screen: they
                    // stack over each other wherever the hotbar goes.
                    continue;
                }
                hud.set_retail_field(Some(RetailField {
                    log_rows: crate::field::LOG_LINES,
                    ui_percent: percent,
                }));
                hud.set_layout(Layout::default(), None);
                hud.set_field(FieldState {
                    party: vec![member("GrillThree", 2), member("Healer", 3)],
                    statuses: vec![Status {
                        id: 40,
                        seconds: Some(120),
                        faded: false,
                        mark: String::new(),
                    }],
                    cast: Some(("Cure".into(), 500)),
                    log: vec!["Hello".into()],
                    ..FieldState::default()
                });
                hud.set_hotbar(Some(bar()));
                hud.set_macro_palette(Some(super::super::palette::tests::palette(true)));
                hud.set_countdown(Some(super::super::countdown::tests::countdown(42)));
                hud.set_pet_gauge(Some(super::super::pet::tests::gauge(Some(1200))));
                hud.update(super::super::field::tests::model(), screen, hud_scale)
                    .unwrap();
                let rects = hud.layout_rects().to_vec();
                let shown: Vec<_> = rects
                    .iter()
                    .filter(|r| {
                        matches!(
                            r.element,
                            Element::ClassicParty
                                | Element::ClassicLog
                                | Element::ClassicTarget
                                | Element::ClassicStatus
                                | Element::ClassicCast
                                | Element::ClassicHotbar
                                | Element::ClassicMacros
                                | Element::ClassicCountdown
                                | Element::ClassicPet
                        )
                    })
                    .collect();
                assert_eq!(shown.len(), 9, "{screen:?} x{hud_scale}: {shown:?}");
                for (i, a) in shown.iter().enumerate() {
                    let pa = as_px(a.rect);
                    assert!(
                        pa.x + pa.w <= screen.0 && pa.y + pa.h <= screen.1,
                        "{:?} off screen at {screen:?} x{hud_scale}",
                        a.element
                    );
                    for b in &shown[i + 1..] {
                        assert!(
                            !overlap(pa, as_px(b.rect)),
                            "{:?} {:?} and {:?} {:?} at {screen:?} x{hud_scale}",
                            a.element,
                            a.rect,
                            b.element,
                            b.rect
                        );
                    }
                }
                let find = |e: Element| rects.iter().find(|r| r.element == e).unwrap().rect;
                let (hotbar, log) = (find(Element::ClassicHotbar), find(Element::ClassicLog));
                // Room beside the left column (the test log ends at 382)
                // and the target window (128 from the right): above the
                // log, its foot ABOVE units over the log's top.
                if view.0 as i32 >= 382 + BESIDE + BAR.0 + BESIDE + 128 {
                    let gap = log.1 - (hotbar.1 + hotbar.3);
                    assert!(
                        (gap - ABOVE as f32 * unit).abs() <= unit,
                        "{hotbar:?} over {log:?} at {screen:?} x{hud_scale}"
                    );
                }
                // The status strip centred across the top.
                let status = find(Element::ClassicStatus);
                let centre = status.0 + status.2 / 2.;
                assert!(
                    (centre - screen.0 as f32 / 2.).abs() <= unit * 2.,
                    "{status:?} at {screen:?} x{hud_scale}"
                );
            }
        }
    }

    /// The hotbar's own place: above the log, centred, right of the log's
    /// window and left of the target window's title; right-aligned above
    /// the target window on a narrow screen.
    #[test]
    fn the_bar_stands_above_the_log_and_falls_back_over_the_target() {
        let art = super::super::field::tests::art();
        for screen in [(1280, 720), (2510, 1346), (1920, 1080)] {
            let (x, y) = GameHud::hotbar_home(&art, screen);
            // The test log: (16, 298, 366, 134) from the bottom-left.
            let log_top = screen.1 as i32 - 448 + 298;
            assert_eq!(y + BAR.1 + ABOVE, log_top, "{screen:?}");
            assert!(x >= 16 + 366, "{screen:?}: {x}");
            assert!(x + BAR.0 <= screen.0 as i32 - 128, "{screen:?}: {x}");
            if screen.0 >= 1280 {
                assert_eq!(x, (screen.0 as i32 - BAR.0) / 2, "{screen:?}");
            }
        }
        // Too narrow beside the log: right-aligned over the target window.
        let (x, y) = GameHud::hotbar_home(&art, (800, 600));
        assert_eq!(x, 800 - RIGHT - BAR.0);
        assert_eq!(y + BAR.1 + ABOVE, 600 - 448 + 252);
    }
}
