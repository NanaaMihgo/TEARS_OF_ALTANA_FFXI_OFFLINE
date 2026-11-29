//! Paid passage choices use the same owned window/font painter as other services.
use super::*;
impl GameHud {
    pub(super) fn passage(&mut self, model: &Model, screen: (u32, u32), d: f32) {
        let Some(Modal::Passage {
            title,
            status,
            choices,
            close,
        }) = &model.modal
        else {
            return;
        };
        let w = (screen.0 as f32 / d - 24.).min(620.);
        let h = 426.;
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
        for (i, line) in status.iter().take(3).enumerate() {
            self.text(
                line,
                rect(x + 16., y + 50. + i as f32 * 48., w - 32., 44., d, screen),
                14. * d,
                [228, 232, 243],
                2,
            );
        }
        for (i, choice) in choices.iter().take(3).enumerate() {
            let top = y + 200. + i as f32 * 58.;
            self.button(
                &choice.label,
                rect(x + 16., top, w - 32., 30., d, screen),
                Hit::PassageAction(choice.id),
                choice.blocker.is_none(),
                d,
            );
            if let Some(reason) = &choice.blocker {
                self.text(
                    reason,
                    rect(x + 22., top + 32., w - 44., 22., d, screen),
                    12. * d,
                    [187, 190, 203],
                    1,
                );
            }
        }
        self.button(
            close,
            rect(x + 16., y + 382., w - 32., 30., d, screen),
            Hit::PassageClose,
            true,
            d,
        );
    }
}
