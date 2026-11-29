//! re751: the Home Point, Survival Guide and outpost teleporter menus, a
//! scrolled list in the same owned window/font painter as the passages.
use super::*;

/// Rows shown at once.
pub const WARP_ROWS: usize = 8;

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
}
