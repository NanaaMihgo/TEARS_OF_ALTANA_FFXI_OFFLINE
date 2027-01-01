//! re799: the job point menu (Abilities panel or merit menu, O): the 22
//! jobs with their job points, capacity points and points spent, each job's
//! ten types and its gifts, in the passage/warp window style, with the owned
//! job, type and gift text (`FFXI_UI_JOB_POINTS`, baked from slots 55694,
//! 55674 and 55651 by `asset-cache --example ui_job_points`). Without the
//! cache the rows read their LandSandBoat names. Enter raises the selected
//! type (ranks are never lowered); Esc goes back, then closes.
use super::*;
use ui::game::{Hit, Modal, ServiceChoice};
use world_core::job_points::{self as jp, Intent};
use world_core::jobs::Job;

/// Which page the menu shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum JobPointPage {
    /// Row `j - 1` opens job `j`.
    Jobs,
    /// Rows 0-9 are the job's types; row 10 opens its gifts.
    Job(Job),
    Gifts(Job),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct JobPointMenu {
    pub page: JobPointPage,
    pub selected: u16,
}

const GIFTS_ROW: usize = jp::PER_JOB;

fn owned_text() -> Option<&'static asset_cache::ui_job_points::JobPointText> {
    static TEXT: std::sync::OnceLock<Option<asset_cache::ui_job_points::JobPointText>> =
        std::sync::OnceLock::new();
    TEXT.get_or_init(|| {
        let path = std::env::var_os("FFXI_UI_JOB_POINTS")?;
        match asset_cache::ui_job_points::read(std::path::Path::new(&path)) {
            Ok(t) => Some(t),
            Err(e) => {
                log::error!("job point text: {e}; using LandSandBoat names");
                None
            }
        }
    })
    .as_ref()
}

fn job(n: usize) -> Job {
    Job::decode(n as u8 + 1).expect("22 jobs")
}
fn job_name(j: Job) -> String {
    owned_text().map_or_else(
        || j.label().to_string(),
        |t| t.jobs[j as usize - 1].name.clone(),
    )
}
fn job_help(j: Job) -> String {
    owned_text().map_or_else(String::new, |t| {
        t.jobs[j as usize - 1].help.replace('\n', " | ")
    })
}
fn type_at(j: Job, i: usize) -> usize {
    (j as usize - 1) * jp::PER_JOB + i
}
fn type_name(j: Job, i: usize) -> String {
    owned_text()
        .map(|t| t.types[type_at(j, i)].name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| jp::category(j, i).fallback_name())
}
fn type_help(j: Job, i: usize) -> String {
    owned_text().map_or_else(String::new, |t| {
        t.types[type_at(j, i)].help.replace('\n', " | ")
    })
}
/// A job's gifts as (catalog row, gift); LandSandBoat's melee and ranged
/// pair with one owned entry shows once.
fn gift_rows(j: Job) -> Vec<(usize, &'static jp::Gift)> {
    let all = &jp::catalog().gifts;
    let text = owned_text();
    all.iter()
        .enumerate()
        .filter(|(_, g)| g.job == j)
        .filter(|(i, g)| {
            *i == 0 || {
                let p = &all[i - 1];
                let same_entry = text
                    .is_some_and(|t| !t.gifts[*i].name.is_empty() && t.gifts[*i] == t.gifts[i - 1]);
                !(p.job == g.job && p.spent == g.spent && same_entry)
            }
        })
        .collect()
}
fn gift_name(i: usize, g: &jp::Gift) -> String {
    owned_text()
        .map(|t| t.gifts[i].name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| g.description.clone())
}
fn gift_help(i: usize) -> String {
    owned_text().map_or_else(String::new, |t| t.gifts[i].help.replace('\n', " | "))
}

impl PlayState {
    pub(super) fn open_job_points(&mut self) {
        self.ability_choice = None;
        self.merit_menu = None;
        self.notice = None;
        let selected = self.career.main().map_or(0, |j| j as u16 - 1);
        self.job_point_menu = Some(JobPointMenu {
            page: JobPointPage::Jobs,
            selected,
        });
    }
    fn job_ledger(&self) -> jp::Ledger {
        self.merits.job_points
    }
    fn job_point_blocker(&self, j: Job, i: usize) -> Option<&'static str> {
        if !self.merits.retail.active() {
            return Some("Retail job points are not active");
        }
        jp::raise_blocker(self.job_ledger(), self.key_items, j, i)
    }
    /// The job points Enter takes back from a type without a rule.
    fn job_point_return(&self, j: Job, i: usize) -> Option<u16> {
        (self.merits.retail.active()
            && self
                .key_items
                .has(world_core::key_items::KeyItem::JobBreaker))
        .then(|| self.job_ledger().take_back_value(j, i))
        .flatten()
    }
    pub(in crate::play) fn job_point_summary(&self, j: Job) -> String {
        let l = self.job_ledger();
        let level = self
            .career
            .main()
            .filter(|m| *m == j)
            .map_or("", |_| " | main job");
        format!(
            "{}: job points {}/{} | capacity points {}/{} | spent {}{level}",
            job_name(j),
            l.points(j),
            jp::catalog().stock,
            l.capacity(j),
            jp::catalog().capacity_per_point,
            l.spent(j)
        )
    }
    fn job_point_rows(&self, menu: JobPointMenu) -> Vec<ServiceChoice> {
        let l = self.job_ledger();
        match menu.page {
            JobPointPage::Jobs => (0..jp::JOBS)
                .map(|n| {
                    let j = job(n);
                    ServiceChoice {
                        item: None,
                        id: n as u8,
                        label: format!(
                            "{}  JP {}  CP {}  spent {}",
                            job_name(j),
                            l.points(j),
                            l.capacity(j),
                            l.spent(j)
                        ),
                        blocker: None,
                    }
                })
                .collect(),
            JobPointPage::Job(j) => (0..jp::PER_JOB)
                .map(|i| {
                    let back = self.job_point_return(j, i);
                    let next = match (back, l.next_cost(j, i)) {
                        (Some(value), _) => format!("no effect, take back {value}"),
                        (None, Some(cost)) => format!("next {cost}"),
                        (None, None) => "max".to_string(),
                    };
                    ServiceChoice {
                        item: None,
                        id: i as u8,
                        label: format!(
                            "{}  {}/{}  ({next})",
                            type_name(j, i),
                            l.rank(j, i),
                            jp::catalog().ranks
                        ),
                        blocker: self
                            .job_point_blocker(j, i)
                            .filter(|_| back.is_none())
                            .map(str::to_owned),
                    }
                })
                .chain(std::iter::once(ServiceChoice {
                    item: None,
                    id: GIFTS_ROW as u8,
                    label: format!(
                        "Gifts  {} of {} unlocked",
                        l.unlocked(j),
                        jp::gifts(j).count()
                    ),
                    blocker: None,
                }))
                .collect(),
            JobPointPage::Gifts(j) => {
                let spent = l.spent(j);
                gift_rows(j)
                    .into_iter()
                    .enumerate()
                    .map(|(n, (i, g))| ServiceChoice {
                        item: None,
                        id: n.min(255) as u8,
                        label: format!("{:>4} JP  {}", g.spent, gift_name(i, g)),
                        blocker: (g.spent > spent)
                            .then(|| format!("{} more job points spent", g.spent - spent)),
                    })
                    .collect()
            }
        }
    }
    pub(super) fn job_point_modal(&self) -> Option<Modal> {
        let menu = self.job_point_menu?;
        let rows = self.job_point_rows(menu);
        let selected = menu.selected.min(rows.len().saturating_sub(1) as u16);
        let (title, summary, help) = match menu.page {
            JobPointPage::Jobs => {
                let j = job(usize::from(selected));
                let menu_help = owned_text().map_or_else(
                    || "Enter: the job's job point categories".to_string(),
                    |t| t.menu[1].clone(),
                );
                (
                    "Job Points".to_string(),
                    self.job_point_summary(j),
                    format!("{menu_help} | {}", job_help(j)),
                )
            }
            JobPointPage::Job(j) => {
                let help = if usize::from(selected) == GIFTS_ROW {
                    "Enter: the gifts the job points spent on this job unlock".to_string()
                } else if let Some(value) = self.job_point_return(j, usize::from(selected)) {
                    format!(
                        "{} | No effect in this version | Enter takes one rank back ({value} JP)",
                        type_help(j, usize::from(selected))
                    )
                } else {
                    format!(
                        "{} | Enter raise (ranks are never lowered)",
                        type_help(j, usize::from(selected))
                    )
                };
                (job_name(j), self.job_point_summary(j), help)
            }
            JobPointPage::Gifts(j) => {
                let help = gift_rows(j)
                    .get(usize::from(selected))
                    .map_or_else(String::new, |(i, _)| gift_help(*i));
                (
                    format!("{} Gifts", job_name(j)),
                    self.job_point_summary(j),
                    help,
                )
            }
        };
        let mut lines = vec![summary, help];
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
    fn job_point_action(&mut self, index: usize) -> bool {
        let Some(menu) = self.job_point_menu else {
            return false;
        };
        match menu.page {
            JobPointPage::Jobs => {
                if index >= jp::JOBS {
                    return false;
                }
                self.notice = None;
                self.job_point_menu = Some(JobPointMenu {
                    page: JobPointPage::Job(job(index)),
                    selected: 0,
                });
                true
            }
            JobPointPage::Job(j) if index == GIFTS_ROW => {
                self.notice = None;
                self.job_point_menu = Some(JobPointMenu {
                    page: JobPointPage::Gifts(j),
                    selected: 0,
                });
                true
            }
            JobPointPage::Job(j) => {
                if index >= jp::PER_JOB {
                    return false;
                }
                if let Some(value) = self.job_point_return(j, index) {
                    let changed = self.command(Command::JobPoint(Intent::TakeBack {
                        job: j,
                        index: index as u8,
                    }));
                    self.set_notice(Some(if changed {
                        format!("{value} job points taken back.")
                    } else {
                        "Spend job points first, or stop moving.".into()
                    }));
                    return changed;
                }
                if let Some(reason) = self.job_point_blocker(j, index) {
                    self.set_notice(Some(reason.into()));
                    return false;
                }
                let changed = self.command(Command::JobPoint(Intent::Raise {
                    job: j,
                    index: index as u8,
                }));
                self.set_notice(Some(if changed {
                    format!(
                        "Your {} modification has risen to level {}.",
                        type_name(j, index),
                        self.job_ledger().rank(j, index)
                    )
                } else {
                    "Stop moving, then choose again.".into()
                }));
                changed
            }
            JobPointPage::Gifts(_) => false,
        }
    }
    pub(super) fn job_point_key(&mut self, key: KeyCode) -> KeyAction {
        let Some(menu) = self.job_point_menu else {
            return KeyAction::Handled;
        };
        let last = self.job_point_rows(menu).len().saturating_sub(1) as u16;
        match key {
            KeyCode::Escape => {
                self.notice = None;
                self.job_point_menu = match menu.page {
                    JobPointPage::Gifts(j) => Some(JobPointMenu {
                        page: JobPointPage::Job(j),
                        selected: GIFTS_ROW as u16,
                    }),
                    JobPointPage::Job(j) => Some(JobPointMenu {
                        page: JobPointPage::Jobs,
                        selected: j as u16 - 1,
                    }),
                    JobPointPage::Jobs => None,
                };
            }
            KeyCode::ArrowUp | KeyCode::KeyW => {
                self.job_point_menu = Some(JobPointMenu {
                    selected: menu.selected.min(last).saturating_sub(1),
                    ..menu
                });
            }
            KeyCode::ArrowDown | KeyCode::KeyS => {
                self.job_point_menu = Some(JobPointMenu {
                    selected: (menu.selected + 1).min(last),
                    ..menu
                });
            }
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                self.job_point_action(usize::from(menu.selected.min(last)));
            }
            _ => {}
        }
        KeyAction::Handled
    }
    pub(super) fn job_point_hit(&mut self, shown: &Modal, hit: Hit) -> bool {
        match hit {
            Hit::PassageAction(id)
                if matches!(shown, Modal::Warp { rows, .. }
                    if rows.iter().any(|r| r.id == id && r.blocker.is_none())) =>
            {
                if let Some(menu) = self.job_point_menu {
                    self.job_point_menu = Some(JobPointMenu {
                        selected: u16::from(id),
                        ..menu
                    });
                }
                self.job_point_action(usize::from(id))
            }
            Hit::PassageClose => self.job_point_key(KeyCode::Escape) == KeyAction::Handled,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fixture's level-50 Warrior with active retail merits, the Job
    /// Breaker and `points` Warrior job points.
    fn job_point_play(points: u32, breaker: bool) -> PlayState {
        super::super::tests::campaign_play(Job::Warrior, |cp| {
            let mut l = world_core::retail_merits::Ledger::default();
            l.activate();
            cp.merits.retail = l;
            let mut j = jp::Ledger::default();
            j.add_capacity(Job::Warrior, 30_000 * points + 4_321);
            cp.merits.job_points = j;
            if breaker {
                cp.key_items
                    .grant(world_core::key_items::KeyItem::JobBreaker);
            }
        })
    }

    #[test]
    fn the_job_point_menu_lists_jobs_raises_a_type_and_shows_gifts() {
        let mut play = job_point_play(12, true);
        play.open_job_points();
        let Some(Modal::Warp {
            title, rows, lines, ..
        }) = play.game_modal()
        else {
            panic!("job point menu missing");
        };
        assert_eq!(title, "Job Points");
        assert_eq!(rows.len(), 22);
        assert!(
            rows[0].label.contains("JP 12  CP 4321  spent 0"),
            "{:?}",
            rows[0]
        );
        assert!(lines
            .iter()
            .any(|l| l.contains("job points 12/500 | capacity points 4321/30000")));
        // Warrior (the main job, selected): Berserk Effect (row 1).
        play.key(KeyCode::Enter, false);
        let Some(Modal::Warp { rows, .. }) = play.game_modal() else {
            panic!("job page missing");
        };
        assert_eq!(rows.len(), 11);
        assert!(rows[1].label.contains("0/20  (next 1)"), "{:?}", rows[1]);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.merits.job_points.rank(Job::Warrior, 1), 2);
        assert_eq!(play.merits.job_points.points(Job::Warrior), 9);
        // The gifts page: 3 spent, none unlocked yet (the first at 5).
        for _ in 0..10 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        let Some(Modal::Warp { title, rows, .. }) = play.game_modal() else {
            panic!("gift page missing");
        };
        assert!(title.ends_with("Gifts"), "{title}");
        assert!(rows[0].label.contains("5 JP"), "{:?}", rows[0]);
        assert_eq!(rows[0].blocker.as_deref(), Some("2 more job points spent"));
        play.key(KeyCode::Escape, false);
        play.key(KeyCode::Escape, false);
        play.key(KeyCode::Escape, false);
        assert!(play.job_point_menu.is_none());
    }

    #[test]
    fn without_the_job_breaker_nothing_is_raised() {
        let mut play = job_point_play(3, false);
        play.open_job_points();
        play.key(KeyCode::Enter, false);
        let Some(Modal::Warp { rows, .. }) = play.game_modal() else {
            panic!("job page missing");
        };
        assert!(rows[0].blocker.as_deref().unwrap().contains("Job Breaker"));
        play.key(KeyCode::Enter, false);
        assert_eq!(play.merits.job_points.rank(Job::Warrior, 0), 0);
    }

    /// Opt-in capture of the job point menu (FFXI_JOB_POINT_MENU_CAPTURE=<new
    /// dir>, with the package's FFXI_UI_SKIN / FFXI_UI_ART and
    /// FFXI_UI_JOB_POINTS).
    #[test]
    fn job_point_menu_capture() {
        let Some(output) = std::env::var_os("FFXI_JOB_POINT_MENU_CAPTURE") else {
            return;
        };
        let out = std::path::PathBuf::from(output);
        assert!(!out.exists(), "capture output must be exclusive");
        std::fs::create_dir(&out).unwrap();
        let mut play = job_point_play(40, true);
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
        play.open_job_points();
        capture(&play, "1-jobs");
        play.key(KeyCode::Enter, false);
        capture(&play, "2-warrior");
        play.key(KeyCode::ArrowDown, false);
        for _ in 0..3 {
            play.key(KeyCode::Enter, false);
        }
        capture(&play, "3-berserk-raised");
        for _ in 0..10 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        capture(&play, "4-gifts");
    }
}
