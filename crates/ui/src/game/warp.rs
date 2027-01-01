//! re751: the Home Point, Survival Guide and outpost teleporter menus, a
//! scrolled list in the same owned window/font painter as the passages.
use super::*;

/// Rows shown at once.
pub const WARP_ROWS: usize = 8;
/// The Synthesis menu's rows shown at once, where the screen has room for
/// them, and a row's height: a crystal, eight materials and every action.
pub const SYNTHESIS_ROWS: usize = 18;
pub(crate) const SYNTHESIS_PITCH: f32 = 20.;

impl GameHud {
    pub(super) fn warp(&mut self, model: &Model, screen: (u32, u32), d: f32) {
        let Some(Modal::Warp {
            title,
            lines,
            rows,
            selected,
        }) = &model.modal
        else {
            return;
        };
        let w = (screen.0 as f32 / d - 24.).min(640.);
        let h = 520.;
        let x = (screen.0 as f32 / d - w) * 0.5;
        let y = (screen.1 as f32 / d - h).max(8.) * 0.5;
        let r = rect(x, y, w, h, d, screen);
        self.bounds.push(r);
        self.frame(r, d);
        self.text(
            title,
            rect(x + 16., y + 12., w - 32., 28., d, screen),
            18. * d,
            [239, 230, 183],
            1,
        );
        for (i, line) in lines.iter().take(2).enumerate() {
            self.text(
                line,
                rect(x + 16., y + 46. + i as f32 * 40., w - 32., 38., d, screen),
                13. * d,
                [228, 232, 243],
                2,
            );
        }
        let selected = usize::from(*selected).min(rows.len().saturating_sub(1));
        let first = selected
            .saturating_sub(WARP_ROWS - 1)
            .min(rows.len().saturating_sub(WARP_ROWS));
        for (slot, (i, row)) in rows
            .iter()
            .enumerate()
            .skip(first)
            .take(WARP_ROWS)
            .enumerate()
        {
            let top = y + 132. + slot as f32 * 40.;
            let label = if i == selected {
                format!("> {}", row.label)
            } else {
                row.label.clone()
            };
            self.button(
                &label,
                rect(x + 16., top, w - 32., 26., d, screen),
                Hit::PassageAction(row.id),
                row.blocker.is_none(),
                d,
            );
            if let Some(reason) = &row.blocker {
                self.text(
                    reason,
                    rect(x + 24., top + 26., w - 48., 14., d, screen),
                    11. * d,
                    [187, 190, 203],
                    1,
                );
            }
        }
        let more = if rows.is_empty() {
            String::new()
        } else {
            format!(
                "{}{}{} of {} | Up/Down select, Enter choose",
                if first > 0 { "More above | " } else { "" },
                if first + WARP_ROWS < rows.len() {
                    "More below | "
                } else {
                    ""
                },
                selected + 1,
                rows.len()
            )
        };
        self.text(
            &more,
            rect(x + 16., y + 456., w - 32., 18., d, screen),
            12. * d,
            [187, 190, 203],
            1,
        );
        self.button(
            "Esc Close",
            rect(x + 16., y + 478., w - 32., 30., d, screen),
            Hit::PassageClose,
            true,
            d,
        );
    }

    /// The Synthesis menu ([`Modal::Synthesis`]) in small rows; a refusal
    /// stands at the right of its row.
    pub(super) fn synthesis(&mut self, model: &Model, screen: (u32, u32), d: f32) {
        let Some(Modal::Synthesis {
            title,
            lines,
            rows,
            selected,
        }) = &model.modal
        else {
            return;
        };
        const HEAD: f32 = 92.;
        const FOOT: f32 = 54.;
        let (sw, sh) = (screen.0 as f32 / d, screen.1 as f32 / d);
        let room = ((sh - 16. - HEAD - FOOT) / SYNTHESIS_PITCH) as usize;
        let shown = rows.len().clamp(4, SYNTHESIS_ROWS).min(room.max(4));
        let w = (sw - 24.).min(600.);
        let h = HEAD + shown as f32 * SYNTHESIS_PITCH + FOOT;
        let x = (sw - w) * 0.5;
        let y = ((sh - h) * 0.5).max(4.);
        let r = rect(x, y, w, h, d, screen);
        self.bounds.push(r);
        self.frame(r, d);
        self.text(
            title,
            rect(x + 14., y + 8., w - 28., 22., d, screen),
            15. * d,
            [239, 230, 183],
            1,
        );
        let text = lines
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join(" | ");
        self.text(
            &text,
            rect(x + 14., y + 30., w - 28., 60., d, screen),
            12. * d,
            [228, 232, 243],
            3,
        );
        let selected = usize::from(*selected).min(rows.len().saturating_sub(1));
        let first = selected
            .saturating_sub(shown - 1)
            .min(rows.len().saturating_sub(shown));
        for (slot, (i, row)) in rows.iter().enumerate().skip(first).take(shown).enumerate() {
            let top = y + HEAD + slot as f32 * SYNTHESIS_PITCH;
            // Around the text, which stands at the top of its row.
            let bar = rect(x + 14., top - 4., w - 28., SYNTHESIS_PITCH - 1., d, screen);
            if i == selected {
                self.selection_fill(bar);
            }
            let split = if row.blocker.is_some() { 0.56 } else { 1. };
            let inner = w - 52.;
            self.text(
                &row.label,
                rect(x + 30., top, inner * split, SYNTHESIS_PITCH, d, screen),
                12. * d,
                if row.blocker.is_none() {
                    [235, 239, 251]
                } else {
                    [150, 154, 168]
                },
                1,
            );
            if let Some(reason) = &row.blocker {
                self.text(
                    reason,
                    rect(
                        x + 38. + inner * split,
                        top,
                        inner * (1. - split) - 8.,
                        SYNTHESIS_PITCH,
                        d,
                        screen,
                    ),
                    12. * d,
                    [187, 190, 203],
                    1,
                );
            } else {
                self.hits.push((bar, Hit::PassageAction(row.id)));
            }
        }
        if !rows.is_empty() {
            let more = format!(
                "{} of {}{} | Up/Down select, Enter choose",
                selected + 1,
                rows.len(),
                match (first > 0, first + shown < rows.len()) {
                    (true, true) => " (more above and below)",
                    (true, false) => " (more above)",
                    (false, true) => " (more below)",
                    _ => "",
                }
            );
            self.text(
                &more,
                rect(x + 14., y + h - FOOT + 4., w - 28., 20., d, screen),
                12. * d,
                [187, 190, 203],
                1,
            );
        }
        self.button(
            "Esc Close",
            rect(x + 14., y + h - 28., w - 28., 24., d, screen),
            Hit::PassageClose,
            true,
            d,
        );
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A filled Synthesis menu: seventeen rows, one of them refused.
    pub(crate) fn menu() -> Modal {
        Modal::Synthesis {
            title: "Synthesis".into(),
            lines: vec![
                "Smith 10.0 | no craft limit (all to 110) | 10,000 gil".into(),
                "Enter: choose".into(),
            ],
            rows: (0..17)
                .map(|id| ServiceChoice {
                    item: None,
                    id,
                    label: format!("Material {id}: Bronze Ingot (12 held)"),
                    blocker: (id == 9).then(|| "Choose the materials".into()),
                })
                .collect(),
            selected: 16,
        }
    }

    /// The Synthesis menu's seventeen rows all show, inside the window and
    /// apart, at the common sizes.
    #[test]
    fn the_synthesis_menu_shows_a_whole_recipe_at_once() {
        let Some(font) = [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok()) else {
            return;
        };
        for screen in [
            (1280, 720),
            (1366, 768),
            (1920, 1080),
            (2560, 1440),
            (3840, 2160),
        ] {
            let mut hud = GameHud::new(font.clone()).unwrap();
            let model = Model {
                modal: Some(menu()),
                ..super::super::field::tests::model()
            };
            hud.update(model, screen, 1.).unwrap();
            let bounds = hud.bounds[0];
            let mut rows: Vec<Rect> = hud
                .hits
                .iter()
                .filter(|(_, h)| matches!(h, Hit::PassageAction(_)))
                .map(|(r, _)| *r)
                .collect();
            // Every row but the refused one answers.
            assert_eq!(rows.len(), 16, "{screen:?}");
            rows.sort_by_key(|r| r.y);
            assert!(rows.windows(2).all(|w| w[0].y + w[0].h <= w[1].y));
            assert!(rows.iter().all(|r| bounds.encloses(*r)), "{screen:?}");
            assert!(bounds.y + bounds.h <= screen.1);
            assert!(hud.clipped_texts().is_empty(), "{:?}", hud.clipped_texts());
        }
    }
}
