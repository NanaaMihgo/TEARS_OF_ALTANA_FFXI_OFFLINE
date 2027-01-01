//! re751: the Home Point, Survival Guide and outpost teleporter menus,
//! projected from the authority's `State::warp_menu` while a site's dialogue
//! is open. A chosen row is one `Command::Warp`; the host then carries the
//! warp out (the world loading screen shows the arrival).
use super::*;
use ui::game::{Hit, Modal, ServiceChoice};
use world_core::warp_network::{Choice, Menu};

impl PlayState {
    /// The open site's menu, unless its book shows its area's page.
    pub(super) fn site_rows(&self) -> Option<Menu> {
        self.warp_menu()
            .filter(|m| !(self.book_services && self.serves_its_area(m)))
    }
    /// Whether the menu is of a book that its area's own population also
    /// holds: Garlaige Citadel's tome gives the field practice and sells
    /// supplies beside its regimes.
    fn serves_its_area(&self, menu: &Menu) -> bool {
        world_core::regimes::books()
            .iter()
            .any(|b| b.id == menu.site)
            && self
                .area
                .as_ref()
                .is_some_and(|a| a.actor(menu.site).is_some())
    }
    fn warp_rows(&self, menu: &Menu) -> Vec<ServiceChoice> {
        // What a row sells: its icon stands in the row, its card beside it.
        let item = |choice| match choice {
            Choice::Eminence(row) => self.eminence_item(row).map(|i| i as u32),
            _ => None,
        };
        menu.entries
            .iter()
            .enumerate()
            .map(|(i, e)| ServiceChoice {
                item: item(e.choice),
                id: i.min(255) as u8,
                label: e.label.clone(),
                blocker: e.blocker.clone(),
            })
            .collect()
    }
    pub(super) fn warp_modal(&self) -> Option<Modal> {
        let menu = self.site_rows()?;
        let mut rows = self.warp_rows(&menu);
        if self.serves_its_area(&menu) {
            rows.push(ServiceChoice {
                item: None,
                id: rows.len().min(255) as u8,
                label: "Field practice and supplies".into(),
                blocker: None,
            });
        }
        let mut lines = menu.lines.clone();
        if let Some(notice) = &self.notice {
            lines.insert(0, notice.clone());
        }
        Some(Modal::Warp {
            title: menu.title,
            lines,
            selected: self.warp_selected.min(rows.len().saturating_sub(1) as u16),
            rows,
        })
    }
    fn warp_action(&mut self, index: usize) -> bool {
        let Some(menu) = self.site_rows() else {
            return false;
        };
        if index == menu.entries.len() && self.serves_its_area(&menu) {
            self.book_services = true;
            self.warp_selected = 0;
            self.notice = None;
            return true;
        }
        let Some(entry) = menu.entries.get(index) else {
            return false;
        };
        if let Some(reason) = &entry.blocker {
            self.set_notice(Some(reason.clone()));
            return false;
        }
        let choice = entry.choice;
        let label = entry.label.clone();
        let changed = self.command(Command::Warp(choice));
        let notice = Some(if changed {
            self.warp_selected = 0;
            match choice {
                Choice::SetHome => {
                    world_core::warp_network::say(world_core::warp_network::lines::SET_DONE)
                }
                Choice::Go(key) if key.network == world_core::warp_network::Network::Outpost => {
                    world_core::warp_network::say(world_core::warp_network::lines::OUTPOST_JOURNEY)
                }
                Choice::Go(_) => format!("Teleporting to {label}."),
                // re803: the authority's own page names what it did.
                Choice::Abyssea(_) => label,
                // re817: the crystal trade: the new stock line.
                Choice::Kinetic => self
                    .site_rows()
                    .and_then(|m| m.lines.last().cloned())
                    .unwrap_or(label),
                // re839: a coalition desk row: the row taken.
                Choice::Coalition(_) => label,
                // A training regime's page or its cancellation.
                Choice::Regime(_) => label,
                // A conquest guard's row or a warp paid in conquest points.
                Choice::Conquest(_) => label,
                // A Sparks shop row.
                Choice::Eminence(_) => label,
                // A goblin's Prismatic Hourglass (Dynamis).
                Choice::Dynamis(_) => label,
                // Sagheera's Cosmo-Cleanse and the sectors' entries (Limbus).
                Choice::Limbus(_) => label,
                // A side system's row: its dialogue and the log say what it
                // did.
                Choice::Side(_) => String::new(),
            }
        } else {
            self.warp_blocker(choice)
                .unwrap_or_else(|| "Stop moving, then choose again.".into())
        })
        // An owned line the install does not give: no notice.
        .filter(|n| !n.is_empty());
        self.set_notice(notice);
        changed
    }
    pub(super) fn warp_key(&mut self, key: KeyCode) -> KeyAction {
        let count = self.site_rows().map_or(0, |m| {
            m.entries.len() + usize::from(self.serves_its_area(&m))
        }) as u16;
        let last = count.saturating_sub(1);
        match key {
            KeyCode::Escape => {
                self.warp_selected = 0;
                self.notice = None;
                self.close_dialogue();
            }
            KeyCode::ArrowUp | KeyCode::KeyW => {
                self.warp_selected = self.warp_selected.min(last).saturating_sub(1);
            }
            KeyCode::ArrowDown | KeyCode::KeyS => {
                self.warp_selected = (self.warp_selected + 1).min(last);
            }
            KeyCode::PageUp => {
                self.warp_selected = self
                    .warp_selected
                    .min(last)
                    .saturating_sub(ui::game::WARP_ROWS as u16);
            }
            KeyCode::PageDown => {
                self.warp_selected = (self.warp_selected + ui::game::WARP_ROWS as u16).min(last);
            }
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                self.warp_action(usize::from(self.warp_selected.min(last)));
            }
            _ => {}
        }
        KeyAction::Handled
    }
    pub(super) fn warp_hit(&mut self, shown: &Modal, hit: Hit) -> bool {
        match hit {
            Hit::PassageAction(id)
                if matches!(shown, Modal::Warp { rows, .. }
                    if rows.iter().any(|r| r.id == id && r.blocker.is_none())) =>
            {
                self.warp_selected = u16::from(id);
                self.warp_action(usize::from(id))
            }
            Hit::PassageClose => self.warp_key(KeyCode::Escape) == KeyAction::Handled,
            _ => false,
        }
    }
}
