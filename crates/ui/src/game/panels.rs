//! Dedicated game panels. Text/choices come from a read-only host projection;
//! hit intents are checked again by the viewer before gameplay dispatch.
use super::*;

pub(super) struct DialogueOffers<'a> {
    pub(super) reward: Option<&'a EquipmentReward>,
    pub(super) supplies: Option<&'a EquipmentReward>,
    pub(super) trade: Option<&'a EquipmentReward>,
    pub(super) battlefield: Option<&'a EquipmentReward>,
    pub(super) trial: Option<&'a EquipmentReward>,
    pub(super) transport: Option<&'a EquipmentReward>,
}

impl GameHud {
    pub(super) fn fill(&mut self, r: Rect, rgba: [u8; 4]) {
        for y in r.y..(r.y + r.h).min(self.canvas.height) {
            for x in r.x..(r.x + r.w).min(self.canvas.width) {
                let at = ((y * self.canvas.width + x) * 4) as usize;
                self.canvas.pixels[at..at + 4].copy_from_slice(&rgba);
            }
        }
    }
    /// re910: the text box that centres a one-row label's capitals on the
    /// middle of button `r` (`left` and `right` insets in pixels). A fixed
    /// 5-unit top put the label at the top of the taller buttons (the
    /// journal's, Adopt attributes) and let neighbouring buttons' labels
    /// stand on different lines.
    pub(super) fn label_box(&self, r: Rect, size: f32, left: f32, right: f32) -> Rect {
        let s = self.font.scaled(size);
        let (ascent, line) = (s.ascent(), s.ascent() - s.descent());
        // The client's text capitals are 11 of its 16-unit line.
        let cap = line * 11. / 16.;
        let baseline = (r.y as f32 + r.h as f32 / 2. + cap / 2.).round();
        let top = (baseline - ascent).max(r.y as f32 - ascent).floor();
        let bottom = (r.y + r.h) as f32 + 2.;
        Rect {
            x: r.x + left as u32,
            y: top.max(0.) as u32,
            w: r.w.saturating_sub((left + right) as u32),
            h: (bottom - top.max(0.)).max(1.) as u32,
        }
    }
    pub(super) fn button(&mut self, label: &str, r: Rect, hit: Hit, enabled: bool, d: f32) {
        // Retail parts: a choice is its label on the window, as the client's
        // command rows (no button box).
        let parts = self.parts.is_some();
        self.frame(r, d);
        self.text(
            label,
            self.label_box(r, 13. * d, 8. * d, 8. * d),
            13. * d,
            match (enabled, parts) {
                (true, false) => [239, 230, 183],
                (true, true) => [235, 239, 251],
                (false, _) => [151, 158, 176],
            },
            1,
        );
        if enabled {
            self.hits.push((r, hit));
        }
    }
    pub fn page(&mut self, forward: bool) {
        if self.dialogue.is_none() {
            return;
        }
        let next = if forward {
            (self.page + 1).min(self.pages - 1)
        } else {
            self.page.saturating_sub(1)
        };
        if next != self.page {
            self.page = next;
            self.key = None;
        }
    }
    pub fn first_page(&mut self) {
        if self.page != 0 {
            self.page = 0;
            self.key = None;
        }
    }
    pub fn page_info(&self) -> (usize, usize) {
        (self.page + 1, self.pages)
    }
    pub fn dialogue_more(&self, modal: &Modal) -> bool {
        self.key
            .as_ref()
            .is_some_and(|key| key.0.modal.as_ref() == Some(modal))
            && matches!(modal, Modal::Dialogue { .. })
            && self.page + 1 < self.pages
    }
    pub fn modal_hit(
        &self,
        point: (f32, f32),
        screen: (u32, u32),
        dpi: f32,
    ) -> Option<(Modal, Hit)> {
        let key = self.key.as_ref()?;
        if key.1 != screen || key.2 != self.window_scale(screen, dpi).to_bits() {
            return None;
        }
        let hit = self.hits.iter().find(|(r, _)| r.contains(point))?.1;
        Some((key.0.modal.clone()?, hit))
    }
    /// Every hit region of the last painted window.
    pub fn hit_regions(&self) -> Vec<(Rect, Hit)> {
        self.hits.clone()
    }
    pub fn hit_center(&self, hit: Hit) -> Option<(f32, f32)> {
        let r = self.hits.iter().find(|(_, h)| *h == hit)?.0;
        Some((r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.))
    }
    pub(super) fn inventory(&mut self, m: &Model, screen: (u32, u32), d: f32) {
        let Some(Modal::Inventory {
            storage_available,
            choices,
            selected,
            selected_name,
            status,
            details,
            contents,
            equip_enabled,
            collect_enabled,
            pending,
            pending_details,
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
        let white = [235, 239, 251];
        let gold = [236, 216, 149];
        let muted = [168, 185, 214];
        self.text(
            "Inventory",
            rect(x + 16., y + 12., 584., 27., d, screen),
            20. * d,
            gold,
            1,
        );
        self.text(
            &format!(
                "{} | {} | HP {}/{} | MP {}/{}",
                m.name, m.job, m.hp.0, m.hp.1, m.mp.0, m.mp.1
            ),
            rect(x + 16., y + 43., 584., 22., d, screen),
            13. * d,
            white,
            1,
        );
        for r in [
            rect(x + 12., y + 80., 276., 260., d, screen),
            rect(x + 300., y + 80., 304., 260., d, screen),
        ] {
            self.frame(r, d);
        }
        self.text(
            "Weapons",
            rect(x + 24., y + 88., 252., 22., d, screen),
            14. * d,
            gold,
            1,
        );
        let selected_index = choices.iter().position(|c| c.id == *selected).unwrap_or(0);
        let start = selected_index / 9 * 9;
        for (i, choice) in choices.iter().skip(start).take(9).enumerate() {
            let row = rect(x + 20., y + 114. + i as f32 * 22., 260., 22., d, screen);
            if choice.id == *selected {
                self.fill(row, [45, 58, 106, 240]);
            }
            if let Some(art) = &self.art {
                if choice.id == *selected {
                    art.paint_pointer(
                        &mut self.canvas,
                        rect(x + 20., y + 116. + i as f32 * 22., 18., 18., d, screen),
                    );
                }
                self.text(
                    &format!(
                        "{}{}",
                        choice.label,
                        if choice.equipped { " (equipped)" } else { "" }
                    ),
                    rect(x + 44., y + 114. + i as f32 * 22., 236., 22., d, screen),
                    13. * d,
                    if choice.id == *selected { gold } else { white },
                    1,
                );
            } else {
                self.text(
                    &format!(
                        "{}{}{}",
                        if choice.id == *selected { "> " } else { "  " },
                        choice.label,
                        if choice.equipped { " (equipped)" } else { "" }
                    ),
                    row,
                    13. * d,
                    if choice.id == *selected { gold } else { white },
                    1,
                );
            }
            self.hits.push((row, Hit::ChooseWeapon(choice.id)));
        }
        if choices.len() > 9 {
            self.button(
                "Prev",
                rect(x + 20., y + 316., 80., 22., d, screen),
                Hit::ChooseWeapon(choices[start.saturating_sub(9)].id),
                start > 0,
                d,
            );
            self.text(
                &format!("{}/{}", start / 9 + 1, choices.len().div_ceil(9)),
                rect(x + 108., y + 318., 60., 20., d, screen),
                12. * d,
                muted,
                1,
            );
            self.button(
                "Next",
                rect(x + 186., y + 316., 90., 22., d, screen),
                Hit::ChooseWeapon(choices[(start + 9).min(choices.len() - 1)].id),
                start + 9 < choices.len(),
                d,
            );
        }
        self.text(
            selected_name,
            rect(x + 312., y + 88., 280., 24., d, screen),
            17. * d,
            gold,
            1,
        );
        self.text(
            status,
            rect(x + 312., y + 114., 280., 33., d, screen),
            12. * d,
            white,
            2,
        );
        for (i, detail) in details.iter().take(3).enumerate() {
            self.text(
                detail,
                rect(x + 312., y + 150. + i as f32 * 17., 280., 18., d, screen),
                12. * d,
                muted,
                1,
            );
        }
        self.text(
            &format!("Owned items: {} | Items opens full bag", contents.len()),
            rect(x + 312., y + 204., 280., 18., d, screen),
            12. * d,
            gold,
            1,
        );
        for (i, line) in contents.iter().take(7).enumerate() {
            self.text(
                line,
                rect(x + 312., y + 224. + i as f32 * 14., 280., 16., d, screen),
                11. * d,
                white,
                1,
            );
        }
        self.text(
            pending_details
                .as_deref()
                .or(m.message.as_deref())
                .unwrap_or("Up/Down select a weapon. Enter equips. I/Esc closes."),
            rect(x + 16., y + 351., 584., 39., d, screen),
            13. * d,
            white,
            2,
        );
        self.button(
            "Equip",
            rect(x + 16., y + 394., 100., 30., d, screen),
            Hit::Equip(*selected),
            *equip_enabled,
            d,
        );
        self.button(
            &format!("Collect ({pending})"),
            rect(x + 124., y + 394., 130., 30., d, screen),
            Hit::Collect,
            *collect_enabled,
            d,
        );
        self.button(
            "Items",
            rect(x + 270., y + 394., 100., 30., d, screen),
            Hit::InventoryItems,
            true,
            d,
        );
        if *storage_available {
            self.button(
                "Storage",
                rect(x + 382., y + 394., 106., 30., d, screen),
                Hit::InventoryStorage,
                true,
                d,
            );
        }
        self.button(
            "Close",
            rect(x + 500., y + 394., 100., 30., d, screen),
            Hit::InventoryClose,
            true,
            d,
        );
        self.heights = (window.y + window.h, 0);
    }
    pub(super) fn dialogue_panel(
        &mut self,
        (actor, speaker, body): (u32, &str, &str),
        offers: DialogueOffers<'_>,
        screen: (u32, u32),
        d: f32,
    ) {
        let DialogueOffers {
            reward,
            supplies,
            trade,
            battlefield,
            trial,
            transport,
        } = offers;
        let identity = (actor, speaker.to_owned(), body.to_owned());
        if self.dialogue.as_ref() != Some(&identity) {
            self.page = 0;
            self.dialogue = Some(identity);
        }
        let w = (screen.0 as f32 / d - 24.).min(980.);
        let x = (screen.0 as f32 / d - w) / 2.;
        let reward_height = if reward.is_some() { 36. } else { 0. }
            + if supplies.is_some() { 36. } else { 0. }
            + if trade.is_some() { 36. } else { 0. }
            + if battlefield.is_some() { 36. } else { 0. }
            + if trial.is_some() { 36. } else { 0. }
            + if transport.is_some() { 36. } else { 0. };
        let y = screen.1 as f32 / d - 192. - reward_height;
        let r = rect(x, y, w, 180. + reward_height, d, screen);
        self.bounds.push(r);
        self.frame(r, d);
        self.text(
            speaker,
            rect(x + 12., y + 10., w - 24., 26., d, screen),
            18. * d,
            [236, 216, 149],
            1,
        );
        let size = 15. * d;
        let lines = wrap_text(body, (w - 24.) * d, |c| self.advance(c, size));
        let rows = 4usize;
        self.pages = lines.len().div_ceil(rows).max(1);
        self.page = self.page.min(self.pages - 1);
        for (i, line) in lines.iter().skip(self.page * rows).take(rows).enumerate() {
            self.text(
                line,
                rect(x + 12., y + 42. + i as f32 * 20., w - 24., 21., d, screen),
                size,
                [235, 239, 251],
                1,
            );
        }
        if let Some(reward) = reward {
            self.button(
                "Claim equipment",
                rect(x + 12., y + 130., 165., 30., d, screen),
                Hit::ClaimAreaEquipment(reward.item),
                reward.blocker.is_none() && self.page + 1 == self.pages,
                d,
            );
            self.text(
                &format!(
                    "{} | {}",
                    reward.label,
                    reward
                        .blocker
                        .as_deref()
                        .unwrap_or("Y Claim; then I to equip")
                ),
                rect(x + 185., y + 135., w - 197., 24., d, screen),
                12. * d,
                [235, 239, 251],
                1,
            );
        }
        if let Some(supplies) = supplies {
            let offset = if reward.is_some() { 36. } else { 0. };
            self.button(
                &supplies.label,
                rect(x + 12., y + 130. + offset, 165., 30., d, screen),
                Hit::OpenSupplies(supplies.item),
                supplies.blocker.is_none(),
                d,
            );
            self.text(
                supplies
                    .blocker
                    .as_deref()
                    .unwrap_or("V Open | Authored prices"),
                rect(x + 185., y + 135. + offset, w - 197., 24., d, screen),
                12. * d,
                [235, 239, 251],
                1,
            );
        }
        if let Some(trade) = trade {
            let offset =
                if reward.is_some() { 36. } else { 0. } + if supplies.is_some() { 36. } else { 0. };
            self.button(
                "Trade items",
                rect(x + 12., y + 130. + offset, 165., 30., d, screen),
                Hit::DialogueTrade,
                trade.blocker.is_none() && self.page + 1 == self.pages,
                d,
            );
            self.text(
                &format!(
                    "{} | {}",
                    trade.label,
                    trade.blocker.as_deref().unwrap_or("G Trade")
                ),
                rect(x + 185., y + 135. + offset, w - 197., 24., d, screen),
                12. * d,
                [235, 239, 251],
                1,
            );
        }
        if let Some(offer) = battlefield {
            let offset = if reward.is_some() { 36. } else { 0. }
                + if supplies.is_some() { 36. } else { 0. }
                + if trade.is_some() { 36. } else { 0. };
            self.button(
                "Enter battle",
                rect(x + 12., y + 130. + offset, 165., 30., d, screen),
                Hit::BattlefieldEnter,
                offer.blocker.is_none() && self.page + 1 == self.pages,
                d,
            );
            self.text(
                &format!(
                    "{} | {}",
                    offer.label,
                    offer.blocker.as_deref().unwrap_or("V Enter")
                ),
                rect(x + 185., y + 135. + offset, w - 197., 24., d, screen),
                12. * d,
                [235, 239, 251],
                1,
            );
        }
        if let Some(offer) = trial {
            let offset = if reward.is_some() { 36. } else { 0. }
                + if supplies.is_some() { 36. } else { 0. }
                + if trade.is_some() { 36. } else { 0. }
                + if battlefield.is_some() { 36. } else { 0. };
            self.button(
                "Shattering Stars",
                rect(x + 12., y + 130. + offset, 165., 30., d, screen),
                Hit::StarsCircle,
                offer.blocker.is_none() && self.page + 1 == self.pages,
                d,
            );
            self.text(
                &format!(
                    "{} | {}",
                    offer.label,
                    offer.blocker.as_deref().unwrap_or("B Confirm solo service")
                ),
                rect(x + 185., y + 135. + offset, w - 197., 24., d, screen),
                12. * d,
                [235, 239, 251],
                1,
            );
        }
        if let Some(offer) = transport {
            let offset = [reward, supplies, trade, battlefield, trial]
                .iter()
                .filter(|o| o.is_some())
                .count() as f32
                * 36.;
            self.button(
                "Travel to arena",
                rect(x + 12., y + 130. + offset, 165., 30., d, screen),
                Hit::MaatTransport,
                offer.blocker.is_none() && self.page + 1 == self.pages,
                d,
            );
            self.text(
                &format!(
                    "{} | {}",
                    offer.label,
                    offer.blocker.as_deref().unwrap_or("B Travel")
                ),
                rect(x + 185., y + 135. + offset, w - 197., 24., d, screen),
                12. * d,
                [235, 239, 251],
                1,
            );
        }
        let buttons_y = y + reward_height;
        if self.pages > 1 {
            self.button(
                "Previous",
                rect(x + 12., buttons_y + 138., 90., 30., d, screen),
                Hit::DialoguePage(false),
                self.page > 0,
                d,
            );
            self.button(
                "More",
                rect(x + 110., buttons_y + 138., 75., 30., d, screen),
                Hit::DialoguePage(true),
                self.page + 1 < self.pages,
                d,
            );
            self.text(
                &format!("{}/{}", self.page + 1, self.pages),
                rect(x + 193., buttons_y + 144., 60., 22., d, screen),
                12. * d,
                [168, 185, 214],
                1,
            );
        } else {
            self.text(
                "E/Enter Continue | Esc Close",
                rect(x + 12., buttons_y + 143., w - 244., 22., d, screen),
                12. * d,
                [168, 185, 214],
                1,
            );
        }
        // Read all text slices before advancing the host conversation.
        self.button(
            "Continue",
            rect(x + w - 220., buttons_y + 138., 100., 30., d, screen),
            Hit::DialogueContinue,
            self.page + 1 == self.pages,
            d,
        );
        self.button(
            "Close",
            rect(x + w - 112., buttons_y + 138., 100., 30., d, screen),
            Hit::DialogueClose,
            true,
            d,
        );
        self.heights.1 = ((204. + reward_height) * d) as u32;
    }
}
