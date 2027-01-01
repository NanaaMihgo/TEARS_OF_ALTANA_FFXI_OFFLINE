//! re794: the merit menu (Abilities panel, N): retail merit categories and
//! upgrades in the passage/warp window style, with the owned category and
//! merit text (`FFXI_UI_MERITS`, baked from slot 55686 by
//! `asset-cache --example ui_merits`). Without the cache the rows read their
//! LandSandBoat names. Enter raises the selected merit; X lowers it (no
//! points return, as in retail); Esc returns to the categories, then closes.
//! O opens the job point menu (re799).
use super::*;
use ui::game::{Hit, Modal, ServiceChoice};
use world_core::retail_merits::{self as rm, Intent};

/// Which page the menu shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MeritPage {
    /// Row 0 switches limit mode; row `1 + c` opens category `c`.
    Categories,
    /// The merits of one category, in table order.
    Category(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct MeritMenu {
    pub page: MeritPage,
    pub selected: u16,
}

fn owned_text() -> Option<&'static asset_cache::ui_merits::MeritText> {
    static TEXT: std::sync::OnceLock<Option<asset_cache::ui_merits::MeritText>> =
        std::sync::OnceLock::new();
    TEXT.get_or_init(|| {
        let path = std::env::var_os("FFXI_UI_MERITS")?;
        match asset_cache::ui_merits::read(std::path::Path::new(&path)) {
            Ok(t) => Some(t),
            Err(e) => {
                log::error!("merit text: {e}; using LandSandBoat names");
                None
            }
        }
    })
    .as_ref()
}

pub(super) fn category_name(c: usize) -> String {
    owned_text().map_or_else(
        || rm::category(c).key.replace('_', " "),
        |t| t.categories[c].name.clone(),
    )
}
fn category_help(c: usize) -> String {
    owned_text().map_or_else(String::new, |t| t.categories[c].help.replace('\n', " | "))
}
pub(super) fn merit_name(i: usize) -> String {
    owned_text()
        .map(|t| t.merits[i].name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| rm::merit(i).fallback_name())
}
fn merit_help(i: usize) -> String {
    owned_text().map_or_else(String::new, |t| t.merits[i].help.replace('\n', " | "))
}

/// Categories a job menu shows: the general ones, weapon skills, and the
/// groups of the 22 engine jobs (GEO and RUN from re795).
fn shown(c: usize) -> bool {
    let k = rm::category(c);
    k.jobs == 0 || k.job().is_some()
}
fn categories() -> Vec<usize> {
    (0..rm::catalog().categories.len())
        .filter(|c| shown(*c))
        .collect()
}

impl PlayState {
    pub(super) fn open_merits(&mut self) {
        self.ability_choice = None;
        self.notice = None;
        self.merit_menu = Some(MeritMenu {
            page: MeritPage::Categories,
            selected: 0,
        });
    }
    fn ledger(&self) -> rm::Ledger {
        self.merits.retail
    }
    fn limit_mode_blocker(&self) -> Option<&'static str> {
        rm::limit_mode_blocker(self.career, self.key_items, self.merits.retail)
    }
    pub(in crate::play) fn merit_summary(&self) -> String {
        let l = self.ledger();
        format!(
            "Merit points {}/{} | Limit points {}/{} | {}",
            l.points(),
            l.stock_cap(),
            l.limit(),
            rm::LIMIT_PER_POINT,
            if l.limit_mode() {
                "Limit mode (EXP becomes limit points)"
            } else {
                "EXP mode"
            }
        )
    }
    fn merit_rows(&self, menu: MeritMenu) -> Vec<ServiceChoice> {
        let l = self.ledger();
        match menu.page {
            MeritPage::Categories => {
                let mode = ServiceChoice {
                    item: None,
                    id: 0,
                    label: format!("Limit mode: {}", if l.limit_mode() { "on" } else { "off" }),
                    blocker: if l.limit_mode() {
                        None
                    } else {
                        self.limit_mode_blocker().map(str::to_owned)
                    },
                };
                std::iter::once(mode)
                    .chain(categories().into_iter().enumerate().map(|(n, c)| {
                        let k = rm::category(c);
                        let group = match k.group() {
                            1 => " (group 1)",
                            2 => " (group 2)",
                            _ => "",
                        };
                        ServiceChoice {
                            item: None,
                            id: (n + 1).min(255) as u8,
                            label: format!(
                                "{}{group}  {}/{}",
                                category_name(c),
                                l.category_spent(c),
                                k.max
                            ),
                            blocker: None,
                        }
                    }))
                    .collect()
            }
            MeritPage::Category(c) => rm::in_category(c)
                .enumerate()
                .map(|(n, i)| {
                    let m = rm::merit(i);
                    let next = l
                        .next_cost(i)
                        .map_or_else(|| "max".to_string(), |c| format!("next {c}"));
                    ServiceChoice {
                        item: None,
                        id: n.min(255) as u8,
                        label: format!(
                            "{}  {}/{}  ({next})",
                            merit_name(i),
                            l.rank(i),
                            m.upgrades()
                        ),
                        blocker: l.raise_blocker(i).map(str::to_owned),
                    }
                })
                .collect(),
        }
    }
    pub(super) fn merit_modal(&self) -> Option<Modal> {
        let menu = self.merit_menu?;
        let rows = self.merit_rows(menu);
        let selected = menu.selected.min(rows.len().saturating_sub(1) as u16);
        let (title, help) = match menu.page {
            MeritPage::Categories => {
                let help = categories()
                    .get(usize::from(selected).wrapping_sub(1))
                    .map_or_else(
                        || "Enter: switch limit mode | Enter on a category: its merits".to_string(),
                        |c| category_help(*c),
                    );
                ("Merit Points".to_string(), help)
            }
            MeritPage::Category(c) => {
                let i = rm::in_category(c).nth(usize::from(selected));
                (
                    category_name(c),
                    i.map_or_else(String::new, |i| {
                        format!("{} | Enter raise, X lower (no refund)", merit_help(i))
                    }),
                )
            }
        };
        let mut lines = vec![self.merit_summary(), help];
        if let Some(notice) = &self.notice {
            lines.insert(0, notice.clone());
        }
        Some(Modal::Warp {
            title,
            lines,
            selected,
            rows,
        })
    }
    fn merit_action(&mut self, index: usize) -> bool {
        let Some(menu) = self.merit_menu else {
            return false;
        };
        match menu.page {
            MeritPage::Categories if index == 0 => {
                let on = !self.ledger().limit_mode();
                if on {
                    if let Some(reason) = self.limit_mode_blocker() {
                        self.set_notice(Some(reason.into()));
                        return false;
                    }
                }
                let changed = self.command(Command::RetailMerit(Intent::LimitMode(on)));
                self.set_notice(Some(if on {
                    "Limit mode: EXP becomes limit points.".into()
                } else {
                    "EXP mode.".into()
                }));
                changed
            }
            MeritPage::Categories => {
                let Some(c) = categories().get(index - 1).copied() else {
                    return false;
                };
                self.notice = None;
                self.merit_menu = Some(MeritMenu {
                    page: MeritPage::Category(c),
                    selected: 0,
                });
                true
            }
            MeritPage::Category(c) => {
                let Some(i) = rm::in_category(c).nth(index) else {
                    return false;
                };
                if let Some(reason) = self.ledger().raise_blocker(i) {
                    self.set_notice(Some(reason.into()));
                    return false;
                }
                let changed = self.command(Command::RetailMerit(Intent::Raise(i as u16)));
                self.set_notice(Some(if changed {
                    format!("{} raised to {}.", merit_name(i), self.ledger().rank(i))
                } else {
                    "Stop moving, then choose again.".into()
                }));
                changed
            }
        }
    }
    fn merit_lower(&mut self) -> bool {
        let Some(MeritMenu {
            page: MeritPage::Category(c),
            selected,
        }) = self.merit_menu
        else {
            return false;
        };
        let Some(i) = rm::in_category(c).nth(usize::from(selected)) else {
            return false;
        };
        let changed = self.command(Command::RetailMerit(Intent::Lower(i as u16)));
        self.set_notice(Some(if changed {
            format!("{} lowered to {}.", merit_name(i), self.ledger().rank(i))
        } else {
            "Nothing to lower.".into()
        }));
        changed
    }
    pub(super) fn merit_key(&mut self, key: KeyCode) -> KeyAction {
        let Some(menu) = self.merit_menu else {
            return KeyAction::Handled;
        };
        let last = self.merit_rows(menu).len().saturating_sub(1) as u16;
        match key {
            KeyCode::Escape => {
                self.notice = None;
                self.merit_menu = match menu.page {
                    MeritPage::Category(c) => Some(MeritMenu {
                        page: MeritPage::Categories,
                        selected: categories()
                            .iter()
                            .position(|k| *k == c)
                            .map_or(0, |n| n as u16 + 1),
                    }),
                    MeritPage::Categories => None,
                };
            }
            KeyCode::ArrowUp | KeyCode::KeyW => {
                self.merit_menu = Some(MeritMenu {
                    selected: menu.selected.min(last).saturating_sub(1),
                    ..menu
                });
            }
            KeyCode::ArrowDown | KeyCode::KeyS => {
                self.merit_menu = Some(MeritMenu {
                    selected: (menu.selected + 1).min(last),
                    ..menu
                });
            }
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                self.merit_action(usize::from(menu.selected.min(last)));
            }
            KeyCode::KeyX | KeyCode::Delete => {
                self.merit_lower();
            }
            // re799: the job point menu.
            KeyCode::KeyO => self.open_job_points(),
            _ => {}
        }
        KeyAction::Handled
    }
    pub(super) fn merit_hit(&mut self, shown: &Modal, hit: Hit) -> bool {
        match hit {
            Hit::PassageAction(id)
                if matches!(shown, Modal::Warp { rows, .. }
                    if rows.iter().any(|r| r.id == id && r.blocker.is_none())) =>
            {
                if let Some(menu) = self.merit_menu {
                    self.merit_menu = Some(MeritMenu {
                        selected: u16::from(id),
                        ..menu
                    });
                }
                self.merit_action(usize::from(id))
            }
            Hit::PassageClose => self.merit_key(KeyCode::Escape) == KeyAction::Handled,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::jobs::Job;

    /// The fixture's level-50 Warrior with active retail merits and `points`
    /// to spend (general merits count at any level).
    fn merit_play(points: u32) -> PlayState {
        super::super::tests::campaign_play(Job::Warrior, |cp| {
            let mut l = rm::Ledger::default();
            l.activate();
            l.grant_points(points);
            l.add_limit(3_500);
            cp.merits.retail = l;
        })
    }

    #[test]
    fn the_merit_menu_lists_categories_and_raises_and_lowers_a_merit() {
        let mut play = merit_play(20);
        play.open_merits();
        let Some(Modal::Warp {
            title, rows, lines, ..
        }) = play.game_modal()
        else {
            panic!("merit menu missing");
        };
        assert_eq!(title, "Merit Points");
        assert!(lines
            .iter()
            .any(|l| l.contains("Merit points 20/30 | Limit points 3500/10000")));
        assert!(rows[0].label.starts_with("Limit mode: off"));
        assert!(rows[0].blocker.is_some(), "no Limit Breaker yet");
        // re795: every category, GEO's and RUN's included.
        assert_eq!(rows.len(), 1 + 50);
        // Attributes (row 2), then STR.
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        let Some(Modal::Warp { rows, .. }) = play.game_modal() else {
            panic!("category page missing");
        };
        assert_eq!(rows.len(), 7);
        assert!(rows[0].label.contains("0/15"), "{:?}", rows[0]);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.merits.retail.rank(rm::index("str").unwrap()), 1);
        assert_eq!(play.merits.retail.points(), 17);
        play.key(KeyCode::KeyX, false);
        assert_eq!(play.merits.retail.rank(rm::index("str").unwrap()), 0);
        assert_eq!(play.merits.retail.points(), 17, "lowering returns nothing");
        play.key(KeyCode::Escape, false);
        play.key(KeyCode::Escape, false);
        assert!(play.merit_menu.is_none());
    }

    /// Opt-in capture of the merit menu (FFXI_MERIT_MENU_CAPTURE=<new dir>,
    /// with the package's FFXI_UI_SKIN / FFXI_UI_ART and FFXI_UI_MERITS).
    #[test]
    fn merit_menu_capture() {
        let Some(output) = std::env::var_os("FFXI_MERIT_MENU_CAPTURE") else {
            return;
        };
        let out = std::path::PathBuf::from(output);
        assert!(!out.exists(), "capture output must be exclusive");
        std::fs::create_dir(&out).unwrap();
        let mut play = merit_play(27);
        let mut hud = crate::load_hud().unwrap();
        hud.set_ui_art(crate::load_ui_art().unwrap());
        hud.set_window_skin(crate::load_ui_skin().unwrap());
        hud.set_gameplay_mode(true);
        let screen = (1280, 720);
        let mut capture = |play: &PlayState, name: &str| {
            let canvas = hud
                .update_game(play.game_ui_model("Traveler"), screen, 1.)
                .expect("a painted menu");
            let mut pixels = canvas.pixels.clone();
            // Over a dark backdrop, so the window's own alpha shows.
            for p in pixels.chunks_mut(4) {
                let a = u32::from(p[3]);
                for c in &mut p[..3] {
                    *c = ((u32::from(*c) * a + 24 * (255 - a)) / 255) as u8;
                }
                p[3] = 255;
            }
            renderer::offscreen::OffscreenFrame {
                width: canvas.width,
                height: canvas.height,
                bytes_per_row: canvas.width * 4,
                pixels,
            }
            .write_png(&out.join(format!("{name}.png")))
            .unwrap();
            let lines = match play.game_modal() {
                Some(Modal::Warp {
                    title, lines, rows, ..
                }) => {
                    let mut v = vec![title];
                    v.extend(lines);
                    v.extend(rows.into_iter().map(|r| match r.blocker {
                        Some(b) => format!("{} [{b}]", r.label),
                        None => r.label,
                    }));
                    v
                }
                _ => vec![],
            };
            std::fs::write(out.join(format!("{name}.txt")), lines.join("\n")).unwrap();
        };
        play.open_merits();
        capture(&play, "1-categories");
        for _ in 0..2 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        capture(&play, "2-attributes");
        play.key(KeyCode::Enter, false);
        capture(&play, "3-str-raised");
        play.key(KeyCode::Escape, false);
        for _ in 0..4 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        capture(&play, "4-weapon-skills");
    }
}
