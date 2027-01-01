//! re876: the Synthesis menu (main menu "Synthesis", or Y), in a list of
//! small rows (`Modal::Synthesis`). ENGINE layout (the retail window is a crystal
//! slot and eight material slots dragged from the bag; this keeps the same
//! choices in a list):
//! - the crystal and the eight material slots (Enter: pick from what the
//!   bag and the crafting satchel hold), Synthesize (the recipe they make,
//!   `world_core::crafting::find`), Synthesize all (the same again until
//!   the materials run out; the host runs it, `CraftIntent::SynthesizeAll`,
//!   and the row then stops it), Clear;
//! - Repeat last synthesis: the first row once something was made this
//!   session (also the chat line's `/lastsynth`);
//! - Recipes: by craft, the recipes near the craft's level (a recipe over
//!   it raises the skill); Enter fills the slots, buying what is missing
//!   from the crafting supplies first when they sell all of it;
//! - Crafts and guild ranks: each craft's skill and rank; Enter hands in
//!   the rank test item (its line names the guild master who takes it
//!   too); the renounceable crafts' rows below (re877:
//!   only with the Settings craft skill limit at Retail);
//! - Satchel: the crafting items outside the catalog; Enter sells one, U
//!   eats a food or uses a medicine (`world_core::meals`).
//! - re919: Desynthesis: by craft, the desynthesis recipes near the
//!   craft's level; Enter places the crystal and the item to take apart
//!   (then Synthesize). The Recipes pages list the key-item recipes too
//!   (blocked until the key item is held), and Crafts and guild ranks
//!   ends with Guild key items: each guild's key items, bought for their
//!   guild points in gil (ENGINE: no guild points are kept).
//!
//! Esc goes back a page, then closes.
use super::*;
use ui::game::{Hit, Modal, ServiceChoice};
use world_core::authority::CraftIntent;
use world_core::crafting::{self as craft, Craft};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SynthPage {
    Main,
    Crystal,
    /// Picking the material of this slot (0..8).
    Material(u8),
    RecipeCrafts,
    Recipes(Craft),
    Crafts,
    Satchel,
    /// re919: the crafts, then a craft's desynthesis recipes.
    DesynthCrafts,
    Desynth(Craft),
    /// re919: the guild key items.
    KeyItems,
}

/// A resolved synthesis's log lines (`first..=last`) and its notice, held
/// from the show's start until host tick `until` (`None`: not held;
/// `PlayState::hold_synthesis_result`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ResultLines {
    first: u64,
    last: u64,
    notice: Option<String>,
    until: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SynthesisMenu {
    pub page: SynthPage,
    pub selected: u16,
    pub crystal: Option<u16>,
    pub slots: [u16; 8],
}

const CRYSTAL_ROW: usize = 0;
const SYNTH_ROW: usize = 9;
/// Synthesize all; while the host does, Stop.
const SYNTH_ALL_ROW: usize = 10;
const CLEAR_ROW: usize = 11;
const RECIPES_ROW: usize = 12;
const CRAFTS_ROW: usize = 13;
const SATCHEL_ROW: usize = 14;
/// re919: the Desynthesis row of the main page.
const DESYNTH_ROW: usize = 15;
/// The Repeat row, first on the main page once there is one to repeat.
const REPEAT_ROW: usize = 16;
/// re919: the Guild key items row of the Crafts page.
const KEY_ITEMS_ROW: usize = 30;
/// The most rows a list page shows (row ids are bytes).
const LIST_MAX: usize = 200;
/// re900: the most crafts the summary line names.
const SUMMARY_CRAFTS: usize = 5;

fn name(id: u16) -> String {
    craft::item_name(id)
}

impl PlayState {
    /// re877: the craft skill limit in force (the Settings > Gameplay
    /// choice the host was handed).
    pub(super) fn craft_limit(&self) -> craft::CraftLimit {
        self.preferences.settings().rules.craft_limit
    }
    /// re877: the summary's limit line: the shared points over 70 under the
    /// retail limit, else that every craft rises to 110.
    fn craft_limit_line(&self, short: bool) -> String {
        let s = self.crafts.specialization();
        match self.craft_limit() {
            craft::CraftLimit::Retail => format!(
                "{} {}.{} of {}.0 shared",
                if short { "over 70:" } else { "Over 70.0:" },
                s / 10,
                s % 10,
                craft::SPECIALIZATION_POINTS / 10
            ),
            craft::CraftLimit::None => {
                if short {
                    "no craft limit (all to 110)".to_string()
                } else {
                    "No craft limit: all to 110".to_string()
                }
            }
        }
    }
    pub(super) fn open_synthesis(&mut self) {
        self.notice = None;
        self.synthesis_menu = Some(SynthesisMenu {
            page: SynthPage::Main,
            selected: 0,
            crystal: None,
            slots: [0; 8],
        });
    }
    /// Whether the item list's Use opens the Synthesis menu for `item`: a
    /// crystal starts a synthesis, as in the original game.
    pub(super) fn starts_synthesis(&self, item: world_core::inventory::Item) -> bool {
        self.career.campaign().is_some() && craft::element(item as u16).is_some()
    }
    /// The Synthesis menu with `crystal` placed.
    pub(super) fn open_synthesis_with(&mut self, crystal: u16) {
        self.open_synthesis();
        if let Some(m) = &mut self.synthesis_menu {
            m.crystal = Some(crystal);
            m.selected = 1 + u16::from(self.last_synthesis.is_some());
        }
    }
    /// Held minus what the slots already use.
    fn synth_free(&self, menu: &SynthesisMenu, id: u16) -> u16 {
        let used = menu.slots.iter().filter(|s| **s == id).count() as u16
            + u16::from(menu.crystal == Some(id));
        self.craft_held(id).saturating_sub(used)
    }
    fn synth_recipe(&self, menu: &SynthesisMenu) -> Option<&'static craft::Recipe> {
        craft::find(menu.crystal?, &menu.slots)
    }
    /// The crystals held (normal and high-quality ones).
    fn synth_crystals(&self) -> Vec<u16> {
        (4096..=4103)
            .chain(4238..=4245)
            .chain(6506..=6513)
            .filter(|c| self.craft_held(*c) > 0)
            .collect()
    }
    /// Every crafting material held: bag items a recipe uses, then the
    /// satchel.
    fn synth_materials(&self) -> Vec<u16> {
        let mut out: Vec<u16> = self
            .inventory
            .stacks
            .iter()
            .filter(|s| s.count > 0)
            .filter_map(|s| s.item)
            .map(|i| i as u16)
            .filter(|id| craft::item(*id).is_some() && craft::element(*id).is_none())
            .collect();
        out.sort_unstable();
        out.dedup();
        out.extend(self.crafts.satchel_held().into_iter().map(|(id, _)| id));
        out
    }
    /// re919: a craft's desynthesis recipes near its level.
    fn desynth_rows(&self, c: Craft) -> Vec<&'static craft::Recipe> {
        let level = i32::from(self.crafts.level(c));
        let mut v: Vec<&'static craft::Recipe> = craft::desynth_recipes()
            .iter()
            .filter(|r| r.main_craft() == c)
            .filter(|r| {
                let l = i32::from(r.level(c));
                l <= level + 15 && l > level - 11 && l <= 110
            })
            .collect();
        v.sort_by_key(|r| (r.level(c), r.id));
        v.truncate(LIST_MAX);
        v
    }
    /// re919: the guild key items as the page lists them (one row per
    /// guild offer).
    fn key_item_rows(&self) -> Vec<&'static craft::GuildKeyItem> {
        craft::guild_key_items()
            .iter()
            .filter(|k| k.sold())
            .take(LIST_MAX)
            .collect()
    }
    /// re919: why a recipe's row is blocked by its key item.
    fn key_blocker(&self, r: &craft::Recipe) -> Option<String> {
        (r.key_item != 0 && !self.crafts.extra.has_key(r.key_item))
            .then(|| format!("Needs key item: {}", craft::key_item_name(r.key_item)))
    }
    fn synth_recipe_rows(&self, c: Craft) -> Vec<&'static craft::Recipe> {
        let level = i32::from(self.crafts.level(c));
        // re919: the key-item recipes too.
        let mut v: Vec<&'static craft::Recipe> = craft::recipes()
            .iter()
            .chain(craft::key_recipes())
            .chain(craft::synergy_recipes())
            .filter(|r| r.main_craft() == c)
            .filter(|r| {
                let l = i32::from(r.level(c));
                l <= level + 15 && l > level - 11 && l <= 110
            })
            .collect();
        // When they are too many, the ones nearest the skill stay.
        v.sort_by_key(|r| ((i32::from(r.level(c)) - level).abs(), r.id));
        v.truncate(LIST_MAX);
        v.sort_by_key(|r| (r.level(c), r.id));
        v
    }
    /// What buying the missing crystal and materials of `r` costs, or the
    /// first missing item the supplies do not sell.
    fn synth_missing(&self, r: &craft::Recipe) -> Result<(Vec<(u16, u16)>, u32), u16> {
        let mut need: Vec<(u16, u16)> = Vec::new();
        if self.craft_held(r.crystal) == 0 && self.craft_held(r.hq_crystal) == 0 {
            need.push((r.crystal, 1));
        }
        for (id, n) in r.materials() {
            let held = self.craft_held(id);
            if held < n {
                need.push((id, n - held));
            }
        }
        let mut cost = 0u32;
        for (id, n) in &need {
            let price = craft::item(*id).and_then(|i| i.buy_price()).ok_or(*id)?;
            cost = cost.saturating_add(price.saturating_mul(u32::from(*n)));
        }
        Ok((need, cost))
    }
    /// Why an item the supplies do not sell is missing.
    fn synth_unsold(id: u16) -> String {
        if craft::item(id).is_some_and(|i| i.made) {
            format!("Synthesize {} first", name(id))
        } else {
            format!("Needs {} (not sold)", name(id))
        }
    }
    fn synthesis_rows(&self, menu: &SynthesisMenu) -> Vec<ServiceChoice> {
        let row = |id: usize, label: String, blocker: Option<String>| ServiceChoice {
            item: None,
            id: id as u8,
            label,
            // The row is small: the reason alone.
            blocker: blocker.map(|b| {
                b.strip_prefix("Synthesis canceled. ")
                    .map_or_else(|| b.clone(), str::to_string)
            }),
        };
        match menu.page {
            SynthPage::Main => {
                let mut v = Vec::new();
                if let Some((r, _)) = self.synth_repeat() {
                    v.push(row(
                        REPEAT_ROW,
                        format!("Repeat last synthesis: {}", r.summary()),
                        self.repeat_blocker(),
                    ));
                }
                v.push(row(
                    CRYSTAL_ROW,
                    menu.crystal.map_or_else(
                        || "Crystal: (choose)".to_string(),
                        |c| format!("Crystal: {} ({} held)", name(c), self.craft_held(c)),
                    ),
                    None,
                ));
                for (k, s) in menu.slots.iter().enumerate() {
                    v.push(row(
                        1 + k,
                        if *s == 0 {
                            format!("Material {}: (empty)", k + 1)
                        } else {
                            format!("Material {}: {}", k + 1, name(*s))
                        },
                        None,
                    ));
                }
                let recipe = self.synth_recipe(menu);
                let blocker = match (menu.crystal, recipe) {
                    (None, _) => Some("Choose a crystal".to_string()),
                    (_, None) if menu.slots.iter().all(|s| *s == 0) => {
                        Some("Choose the materials".to_string())
                    }
                    (Some(c), Some(r)) => self
                        .key_blocker(r)
                        .or_else(|| self.synthesis_blocker(r, c).map(|b| b.text().into())),
                    _ => None,
                };
                v.push(row(
                    SYNTH_ROW,
                    match recipe {
                        Some(r) => format!("Synthesize: {}", r.summary()),
                        None => "Synthesize".into(),
                    },
                    blocker.clone(),
                ));
                v.push(match self.craft_session.run {
                    Some(run) => row(
                        SYNTH_ALL_ROW,
                        format!("Stop synthesizing ({} done)", run.done),
                        None,
                    ),
                    None => {
                        let count = menu
                            .crystal
                            .zip(recipe)
                            .map_or(0, |(c, r)| self.synthesis_count(r, c));
                        row(
                            SYNTH_ALL_ROW,
                            format!("Synthesize all ({count})"),
                            blocker.or_else(|| self.synthesis_run_blocker().map(str::to_string)),
                        )
                    }
                });
                v.push(row(
                    CLEAR_ROW,
                    "Clear the crystal and materials".into(),
                    None,
                ));
                v.push(row(RECIPES_ROW, "Recipes".into(), None));
                v.push(row(CRAFTS_ROW, "Crafts and guild ranks".into(), None));
                v.push(row(
                    SATCHEL_ROW,
                    format!(
                        "Crafting satchel ({} kinds)",
                        self.crafts.satchel_held().len()
                    ),
                    None,
                ));
                v.push(row(DESYNTH_ROW, "Desynthesis".into(), None));
                v
            }
            SynthPage::DesynthCrafts => Craft::SYNTHESIS
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    row(
                        i,
                        format!("{}  {}", c.label(), self.crafts.summary(*c)),
                        None,
                    )
                })
                .collect(),
            SynthPage::Desynth(c) => self
                .desynth_rows(c)
                .into_iter()
                .enumerate()
                .map(|(i, r)| {
                    let item = r.ingredients[0];
                    let blocker = self
                        .crafts
                        .blocker(r)
                        .map(|b| b.text().to_string())
                        .or_else(|| {
                            (self.craft_held(item) == 0).then(|| format!("Needs {}", name(item)))
                        })
                        .or_else(|| {
                            (self.craft_held(r.crystal) == 0 && self.craft_held(r.hq_crystal) == 0)
                                .then(|| format!("Needs {}", name(r.crystal)))
                        });
                    let (out, qty) = r.results[0];
                    row(
                        i,
                        format!("{:>3} {} -> {} x{qty}", r.level(c), name(item), name(out)),
                        blocker,
                    )
                })
                .collect(),
            SynthPage::KeyItems => self
                .key_item_rows()
                .into_iter()
                .enumerate()
                .map(|(i, k)| {
                    let held = self.crafts.extra.has_key(k.id);
                    row(
                        i,
                        format!(
                            "{}: {}{}",
                            k.guild.label(),
                            k.name,
                            if held {
                                " (held)".to_string()
                            } else {
                                format!("  [{} gil]", k.gil())
                            }
                        ),
                        self.key_item_blocker(k.id),
                    )
                })
                .collect(),
            SynthPage::Crystal => self
                .synth_crystals()
                .into_iter()
                .enumerate()
                .map(|(i, c)| {
                    row(
                        i,
                        format!("{} ({} held)", name(c), self.craft_held(c)),
                        None,
                    )
                })
                .collect(),
            SynthPage::Material(slot) => {
                let mut v = vec![row(0, "(empty the slot)".into(), None)];
                let current = menu.slots[usize::from(slot)];
                for (i, id) in self
                    .synth_materials()
                    .into_iter()
                    .take(LIST_MAX)
                    .enumerate()
                {
                    let free = self.synth_free(menu, id) + u16::from(current == id);
                    v.push(row(
                        i + 1,
                        format!("{} ({free} free)", name(id)),
                        (free == 0).then(|| "All in the slots".to_string()),
                    ));
                }
                v
            }
            SynthPage::RecipeCrafts => Craft::SYNTHESIS
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    row(
                        i,
                        format!("{}  {}", c.label(), self.crafts.summary(*c)),
                        None,
                    )
                })
                .collect(),
            SynthPage::Recipes(c) => self
                .synth_recipe_rows(c)
                .into_iter()
                .enumerate()
                .map(|(i, r)| {
                    let blocker = self
                        .key_blocker(r)
                        .or_else(|| self.crafts.blocker(r).map(|b| b.text().to_string()))
                        .or_else(|| match self.synth_missing(r) {
                            Ok((need, _)) if need.is_empty() => None,
                            Ok((_, cost)) if cost > self.wallet.gil() => {
                                Some(format!("Missing materials cost {cost} gil"))
                            }
                            Ok(_) => None,
                            Err(id) => Some(Self::synth_unsold(id)),
                        });
                    let note = match self.synth_missing(r) {
                        Ok((need, cost)) if !need.is_empty() => format!("  [buy {cost} gil]"),
                        _ => String::new(),
                    };
                    row(
                        i,
                        format!(
                            "{:>3} {}{}{note}",
                            r.level(c),
                            r.name,
                            if r.involved().count() > 1 {
                                format!(
                                    " ({})",
                                    r.involved()
                                        .filter(|(k, _)| *k != c)
                                        .map(|(k, l)| format!("{} {l}", k.label()))
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                )
                            } else {
                                String::new()
                            }
                        ),
                        blocker,
                    )
                })
                .collect(),
            SynthPage::Crafts => {
                let mut v: Vec<ServiceChoice> = Craft::ALL
                    .iter()
                    .map(|c| {
                        let test = self
                            .crafts
                            .test_ready(*c)
                            .map_or_else(String::new, |t| format!("  test: {}", name(t)));
                        row(
                            c.index(),
                            format!("{}  {}{test}", c.label(), self.crafts.summary(*c)),
                            self.rank_test_blocker(*c),
                        )
                    })
                    .collect();
                let limit = self.craft_limit();
                for c in Craft::SYNTHESIS {
                    if self.crafts.renounceable(c, limit) {
                        v.push(row(
                            16 + c.index(),
                            format!("Renounce {} (to Craftsman 70.0)", c.label()),
                            None,
                        ));
                    }
                }
                v.push(row(
                    KEY_ITEMS_ROW,
                    format!("Guild key items ({} held)", self.crafts.extra.keys().len()),
                    None,
                ));
                v
            }
            SynthPage::Satchel => self
                .crafts
                .satchel_held()
                .into_iter()
                .take(LIST_MAX)
                .enumerate()
                .map(|(i, (id, n))| {
                    let price = craft::item(id).and_then(|i| i.sell_price());
                    row(
                        i,
                        format!(
                            "{} x{n}{}{}",
                            name(id),
                            price.map_or_else(String::new, |p| format!("  (sells {p} gil)")),
                            if world_core::meals::food(id).is_some() {
                                "  [food]"
                            } else if world_core::meals::medicine(id).is_some() {
                                "  [medicine]"
                            } else {
                                ""
                            }
                        ),
                        price.is_none().then(|| "Cannot be sold".to_string()),
                    )
                })
                .collect(),
        }
    }
    /// The Synthesis menu's summary line. re900: the highest
    /// [`SUMMARY_CRAFTS`] crafts by short name and skill, then how many
    /// more, so the line stays within the window's two rows in Classic and
    /// Modern however many crafts are raised (it wrapped past them with
    /// every craft's full name and rank; those are on the Crafts page).
    fn synthesis_summary(&self) -> String {
        let crafts = self.crafts.brief(SUMMARY_CRAFTS);
        format!(
            "{} | {} | {} gil",
            if crafts.is_empty() {
                "No craft skill yet"
            } else {
                &crafts
            },
            self.craft_limit_line(true),
            self.wallet.gil()
        )
    }
    /// Whether the window steps aside: the crystal is at work on the player
    /// and the window would cover it. A run of them keeps it, for its Stop
    /// row.
    fn synthesis_aside(&self) -> bool {
        self.craft_session.run.is_none()
            && self
                .synthesis_result
                .as_ref()
                .is_some_and(|r| r.until.is_some())
    }
    pub(super) fn synthesis_modal(&self) -> Option<Modal> {
        let menu = self.synthesis_menu.filter(|_| !self.synthesis_aside())?;
        let rows = self.synthesis_rows(&menu);
        let selected = menu.selected.min(rows.len().saturating_sub(1) as u16);
        let (title, help) = match menu.page {
            SynthPage::Main => (
                "Synthesis".to_string(),
                "Enter: choose | a crystal and up to eight materials make a recipe".to_string(),
            ),
            SynthPage::Crystal => ("Choose a crystal".into(), "Enter: place it".into()),
            SynthPage::Material(s) => (
                format!("Material {}", s + 1),
                "Enter: place it in the slot".into(),
            ),
            SynthPage::RecipeCrafts => ("Recipes".into(), "Enter: the craft's recipes".into()),
            SynthPage::Recipes(c) => (
                format!("{} recipes", c.label()),
                "Enter: fill the slots (buying what is missing) | A recipe over your level raises it: the farther over, the faster".into(),
            ),
            SynthPage::Crafts => (
                "Crafts and guild ranks".into(),
                format!(
                    "Enter: hand in the rank test item{}{}",
                    if self.craft_limit().is_retail() {
                        " | Renounce: back to Craftsman 70.0"
                    } else {
                        ""
                    },
                    rows.get(usize::from(selected))
                        .and_then(|r| Craft::decode(r.id).ok())
                        .map_or_else(String::new, |c| format!(" | {}", self.guild_line(c)))
                ),
            ),
            SynthPage::Satchel => (
                "Crafting satchel".into(),
                "Enter: sell one | U: eat or use (food and medicines)".into(),
            ),
            SynthPage::DesynthCrafts => (
                "Desynthesis".into(),
                "Enter: the craft's desynthesis recipes".into(),
            ),
            SynthPage::Desynth(c) => (
                format!("{} desynthesis", c.label()),
                "Enter: place the crystal and the item (then Synthesize)".into(),
            ),
            SynthPage::KeyItems => (
                "Guild key items".into(),
                "Enter: buy for its guild points in gil (no guild points are kept)".into(),
            ),
        };
        let mut lines = vec![self.synthesis_summary(), help];
        if let Some(notice) = &self.notice {
            lines.insert(0, notice.clone());
        }
        Some(Modal::Synthesis {
            title,
            lines,
            selected,
            rows,
        })
    }
    /// What the selected craft's next rank needs and who takes it.
    fn guild_line(&self, c: Craft) -> String {
        match self.crafts.test_advice(c) {
            Some(advice) => format!("{advice}, or hand it in here"),
            None => format!(
                "{} guild master: {}",
                c.label(),
                craft::guild_master_places(c)
            ),
        }
    }
    /// The main page on its row `row`.
    fn synth_main(&mut self, row: usize) {
        let first = usize::from(self.last_synthesis.is_some());
        self.synth_go(SynthPage::Main, (row + first) as u16);
    }
    /// The last synthesis's recipe and the crystal to repeat it with: the
    /// same one, else the other quality of it that is held.
    fn synth_repeat(&self) -> Option<(&'static craft::Recipe, u16)> {
        let (recipe, crystal) = self.last_synthesis?;
        let recipe = craft::recipe(recipe)?;
        let crystal = [crystal, recipe.crystal, recipe.hq_crystal]
            .into_iter()
            .find(|c| *c != 0 && self.craft_held(*c) > 0)
            .unwrap_or(crystal);
        Some((recipe, crystal))
    }
    /// Why the last synthesis cannot be repeated now.
    fn repeat_blocker(&self) -> Option<String> {
        let Some((recipe, crystal)) = self.synth_repeat() else {
            return Some("Nothing has been synthesized yet.".into());
        };
        self.key_blocker(recipe).or_else(|| {
            self.synthesis_blocker(recipe, crystal)
                .map(|b| b.text().into())
        })
    }
    /// The last synthesis again, from its materials (`/lastsynth`, the
    /// Repeat row).
    pub(super) fn repeat_synthesis(&mut self) -> bool {
        if let Some(why) = self.repeat_blocker() {
            self.set_notice(Some(why));
            return false;
        }
        let Some((recipe, crystal)) = self.synth_repeat() else {
            return false;
        };
        if let Some(m) = &mut self.synthesis_menu {
            m.crystal = Some(crystal);
            m.slots = [0; 8];
            m.slots[..recipe.ingredients.len()].copy_from_slice(&recipe.ingredients);
        }
        self.synth_command(CraftIntent::Synthesize {
            recipe: recipe.id,
            crystal,
        })
    }
    fn synth_go(&mut self, page: SynthPage, selected: u16) {
        if let Some(menu) = &mut self.synthesis_menu {
            menu.page = page;
            menu.selected = selected;
        }
    }
    /// The battle-log lines a command pushed (the notice of the menu).
    pub(super) fn synth_command(&mut self, intent: CraftIntent) -> bool {
        // A result still held shows now.
        self.release_synthesis_result(u64::MAX);
        let seen = self.battle.entries().back().map(|e| e.sequence);
        let changed = self.command(Command::Craft(intent));
        let fresh = |e: &&world_core::battle::Entry| seen.is_none_or(|s| e.sequence > s);
        let pushed: Vec<String> = self
            .battle
            .entries()
            .iter()
            .filter(fresh)
            .map(|e| crate::battle_log::craft_notice(&e.kind))
            .collect();
        let notice = (!pushed.is_empty()).then(|| pushed.join(" "));
        // A resolved synthesis is shown on the player (`synth_show`).
        if !self.observe_synthesis() {
            self.set_logged_notice(notice);
        }
        changed
    }
    /// Take up a synthesis the host resolved since the last look (asked
    /// for, or the next of a run): its result waits for the show and is the
    /// menu's notice. `false`: there was none.
    fn observe_synthesis(&mut self) -> bool {
        let made = self.craft_session.made;
        let seen = std::mem::replace(&mut self.synthesis_seen, made.map(|m| m.serial));
        let Some(made) = made.filter(|m| seen != Some(m.serial)) else {
            return false;
        };
        // A result still held shows now.
        self.release_synthesis_result(u64::MAX);
        // The Repeat row comes in above the others.
        if self.last_synthesis.is_none() {
            if let Some(m) = &mut self.synthesis_menu {
                m.selected += 1;
            }
        }
        self.last_synthesis = Some((made.recipe, made.crystal));
        let lines = || {
            self.battle
                .entries()
                .iter()
                .filter(|e| (made.first..=made.last).contains(&e.sequence))
                .map(|e| &e.kind)
        };
        let notice = Some(
            lines()
                .map(crate::battle_log::craft_notice)
                .collect::<Vec<_>>()
                .join(" "),
        );
        let request = crate::synth_show::Request::of(made.crystal, lines());
        if request.is_some() {
            self.synthesis_shown = request;
            self.synthesis_result = Some(ResultLines {
                first: made.first,
                last: made.last,
                notice: notice.clone(),
                until: None,
            });
        }
        self.set_logged_notice(notice);
        true
    }
    /// The synthesis resolved since the last call, for the show.
    pub fn take_synthesis_shown(&mut self) -> Option<crate::synth_show::Request> {
        self.observe_synthesis();
        self.synthesis_shown.take()
    }
    /// The show of the synthesis just taken holds its result's log lines
    /// and notice until host tick `until` (`synth_show`). ENGINE: the host
    /// has already resolved it.
    pub fn hold_synthesis_result(&mut self, until: u64) {
        let Some(result) = &mut self.synthesis_result else {
            return;
        };
        if result.until.is_none() {
            if result.notice.is_some() && self.notice == result.notice {
                self.notice = None;
            } else {
                // The notice has changed since: it is not held.
                result.notice = None;
            }
        }
        result.until = Some(until);
    }
    /// Shows a held result once host tick `now` reaches its time (`now` =
    /// `u64::MAX`: at once, the show ended early). A result never held is
    /// let go.
    pub fn release_synthesis_result(&mut self, now: u64) {
        let Some(result) = &self.synthesis_result else {
            return;
        };
        if result.until.is_some_and(|until| now < until) {
            return;
        }
        let notice = result.notice.clone().filter(|_| result.until.is_some());
        self.synthesis_result = None;
        if notice.is_some() {
            self.set_logged_notice(notice);
        }
    }
    /// Whether the log entry `sequence` is a held synthesis result line.
    pub(crate) fn synthesis_line_held(&self, sequence: u64) -> bool {
        self.synthesis_result
            .as_ref()
            .is_some_and(|r| r.until.is_some() && (r.first..=r.last).contains(&sequence))
    }
    fn synthesis_action(&mut self, index: usize) -> bool {
        let Some(menu) = self.synthesis_menu else {
            return false;
        };
        match menu.page {
            SynthPage::Main => match index {
                CRYSTAL_ROW => {
                    self.synth_go(SynthPage::Crystal, 0);
                    true
                }
                1..=8 => {
                    self.synth_go(SynthPage::Material(index as u8 - 1), 0);
                    true
                }
                SYNTH_ROW => {
                    let (Some(c), Some(r)) = (menu.crystal, self.synth_recipe(&menu)) else {
                        self.set_notice(Some(craft::Cancel::BadRecipe.text().into()));
                        return false;
                    };
                    let done = self.synth_command(CraftIntent::Synthesize {
                        recipe: r.id,
                        crystal: c,
                    });
                    // Keep the slots for the next synthesis while they last.
                    let spent = self.craft_held(c) == 0;
                    if let Some(m) = self.synthesis_menu.as_mut().filter(|_| spent) {
                        m.crystal = None;
                    }
                    done
                }
                SYNTH_ALL_ROW if self.craft_session.run.is_some() => {
                    self.synth_command(CraftIntent::StopSynthesis)
                }
                SYNTH_ALL_ROW => {
                    let (Some(c), Some(r)) = (menu.crystal, self.synth_recipe(&menu)) else {
                        self.set_notice(Some(craft::Cancel::BadRecipe.text().into()));
                        return false;
                    };
                    if let Some(why) = self.synthesis_run_blocker() {
                        self.set_notice(Some(why.into()));
                        return false;
                    }
                    self.synth_command(CraftIntent::SynthesizeAll {
                        recipe: r.id,
                        crystal: c,
                    })
                }
                REPEAT_ROW => self.repeat_synthesis(),
                CLEAR_ROW => {
                    if let Some(m) = &mut self.synthesis_menu {
                        m.crystal = None;
                        m.slots = [0; 8];
                    }
                    true
                }
                RECIPES_ROW => {
                    self.synth_go(SynthPage::RecipeCrafts, 0);
                    true
                }
                CRAFTS_ROW => {
                    self.synth_go(SynthPage::Crafts, 0);
                    true
                }
                SATCHEL_ROW => {
                    self.synth_go(SynthPage::Satchel, 0);
                    true
                }
                DESYNTH_ROW => {
                    self.synth_go(SynthPage::DesynthCrafts, 0);
                    true
                }
                _ => false,
            },
            SynthPage::DesynthCrafts => {
                let Some(c) = Craft::SYNTHESIS.get(index).copied() else {
                    return false;
                };
                self.synth_go(SynthPage::Desynth(c), 0);
                true
            }
            SynthPage::Desynth(c) => {
                let Some(r) = self.desynth_rows(c).get(index).copied() else {
                    return false;
                };
                let crystal = if self.craft_held(r.crystal) > 0 {
                    r.crystal
                } else {
                    r.hq_crystal
                };
                if self.craft_held(crystal) == 0 || self.craft_held(r.ingredients[0]) == 0 {
                    self.set_notice(Some(format!(
                        "Needs {} and {}.",
                        name(r.crystal),
                        name(r.ingredients[0])
                    )));
                    return false;
                }
                if let Some(m) = &mut self.synthesis_menu {
                    m.crystal = Some(crystal);
                    m.slots = [0; 8];
                    m.slots[0] = r.ingredients[0];
                }
                self.set_notice(Some(format!(
                    "{} is ready to desynthesize.",
                    name(r.ingredients[0])
                )));
                self.synth_main(SYNTH_ROW);
                true
            }
            SynthPage::KeyItems => {
                let Some(k) = self.key_item_rows().get(index).copied() else {
                    return false;
                };
                if let Some(why) = self.key_item_blocker(k.id) {
                    self.set_notice(Some(why));
                    return false;
                }
                self.synth_command(CraftIntent::KeyItem(k.id))
            }
            SynthPage::Crystal => {
                let Some(c) = self.synth_crystals().get(index).copied() else {
                    return false;
                };
                if let Some(m) = &mut self.synthesis_menu {
                    m.crystal = Some(c);
                }
                self.synth_main(CRYSTAL_ROW);
                true
            }
            SynthPage::Material(slot) => {
                let id = if index == 0 {
                    0
                } else {
                    let Some(id) = self.synth_materials().get(index - 1).copied() else {
                        return false;
                    };
                    let current = menu.slots[usize::from(slot)];
                    if self.synth_free(&menu, id) + u16::from(current == id) == 0 {
                        return false;
                    }
                    id
                };
                if let Some(m) = &mut self.synthesis_menu {
                    m.slots[usize::from(slot)] = id;
                }
                self.synth_main(usize::from(slot) + 1);
                true
            }
            SynthPage::RecipeCrafts => {
                let Some(c) = Craft::SYNTHESIS.get(index).copied() else {
                    return false;
                };
                self.synth_go(SynthPage::Recipes(c), 0);
                true
            }
            SynthPage::Recipes(c) => {
                let Some(r) = self.synth_recipe_rows(c).get(index).copied() else {
                    return false;
                };
                if let Some(why) = self.key_blocker(r) {
                    self.set_notice(Some(why));
                    return false;
                }
                if let Some(why) = self.crafts.blocker(r) {
                    self.set_notice(Some(why.text().into()));
                    return false;
                }
                let (need, cost) = match self.synth_missing(r) {
                    Ok(v) => v,
                    Err(id) => {
                        self.set_notice(Some(Self::synth_unsold(id)));
                        return false;
                    }
                };
                if cost > self.wallet.gil() {
                    self.set_notice(Some(format!("The missing materials cost {cost} gil.")));
                    return false;
                }
                let mut bought = Vec::new();
                for (id, n) in need {
                    if !self.synth_command(CraftIntent::Buy { item: id, count: n }) {
                        return false;
                    }
                    bought.push(self.notice.clone().unwrap_or_default());
                }
                let crystal = if self.craft_held(r.crystal) > 0 {
                    r.crystal
                } else {
                    r.hq_crystal
                };
                let mut slots = [0u16; 8];
                for (k, id) in r.ingredients.iter().enumerate() {
                    slots[k] = *id;
                }
                if let Some(m) = &mut self.synthesis_menu {
                    m.crystal = Some(crystal);
                    m.slots = slots;
                }
                self.set_notice(Some(if bought.is_empty() {
                    format!("{} is ready to synthesize.", r.name)
                } else {
                    format!("{} {} is ready to synthesize.", bought.join(" "), r.name)
                }));
                self.synth_main(SYNTH_ROW);
                true
            }
            SynthPage::Crafts => {
                if index == KEY_ITEMS_ROW {
                    self.synth_go(SynthPage::KeyItems, 0);
                    return true;
                }
                if index >= 16 {
                    let Ok(c) = Craft::decode((index - 16) as u8) else {
                        return false;
                    };
                    return self.synth_command(CraftIntent::Renounce(c));
                }
                let Ok(c) = Craft::decode(index as u8) else {
                    return false;
                };
                if let Some(why) = self.rank_test_blocker(c) {
                    self.set_notice(Some(why));
                    return false;
                }
                self.synth_command(CraftIntent::RankTest(c))
            }
            SynthPage::Satchel => {
                let Some((id, _)) = self.crafts.satchel_held().get(index).copied() else {
                    return false;
                };
                self.synth_command(CraftIntent::Sell { item: id, count: 1 })
            }
        }
    }
    pub(super) fn synthesis_key(&mut self, key: KeyCode) -> KeyAction {
        let Some(menu) = self.synthesis_menu else {
            return KeyAction::Handled;
        };
        // ENGINE: the window is back, with the result, at a key; the rest of
        // the show plays on behind it.
        if self.synthesis_aside() {
            if matches!(
                key,
                KeyCode::Escape | KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space
            ) {
                self.release_synthesis_result(u64::MAX);
            }
            return KeyAction::Handled;
        }
        let last = self.synthesis_rows(&menu).len().saturating_sub(1) as u16;
        match key {
            KeyCode::Escape => {
                self.notice = None;
                match menu.page {
                    SynthPage::Main => self.synthesis_menu = None,
                    SynthPage::Crystal => self.synth_main(CRYSTAL_ROW),
                    SynthPage::Material(s) => self.synth_main(usize::from(s) + 1),
                    SynthPage::RecipeCrafts => self.synth_main(RECIPES_ROW),
                    SynthPage::Recipes(c) => {
                        self.synth_go(SynthPage::RecipeCrafts, c.index() as u16 - 1)
                    }
                    SynthPage::Crafts => self.synth_main(CRAFTS_ROW),
                    SynthPage::Satchel => self.synth_main(SATCHEL_ROW),
                    SynthPage::DesynthCrafts => self.synth_main(DESYNTH_ROW),
                    SynthPage::Desynth(c) => {
                        self.synth_go(SynthPage::DesynthCrafts, c.index() as u16 - 1)
                    }
                    SynthPage::KeyItems => self.synth_go(SynthPage::Crafts, 0),
                }
            }
            KeyCode::ArrowUp | KeyCode::KeyW => {
                self.synth_go(menu.page, menu.selected.min(last).saturating_sub(1));
            }
            KeyCode::ArrowDown | KeyCode::KeyS => {
                self.synth_go(menu.page, (menu.selected + 1).min(last));
            }
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                let rows = self.synthesis_rows(&menu);
                if let Some(r) = rows.get(usize::from(menu.selected.min(last))) {
                    self.synthesis_action(usize::from(r.id));
                }
            }
            // The satchel's food and medicines (`world_core::meals`).
            KeyCode::KeyU if menu.page == SynthPage::Satchel => {
                let rows = self.synthesis_rows(&menu);
                let held = rows
                    .get(usize::from(menu.selected.min(last)))
                    .and_then(|r| self.crafts.satchel_held().get(usize::from(r.id)).copied());
                if let Some((item, _)) = held {
                    match self.satchel_use_blocker(item) {
                        Some(why) => self.set_notice(Some(why.into())),
                        None => {
                            self.synth_command(CraftIntent::Use(item));
                        }
                    }
                }
            }
            _ => {}
        }
        KeyAction::Handled
    }
    pub(super) fn synthesis_hit(&mut self, shown: &Modal, hit: Hit) -> bool {
        match hit {
            Hit::PassageAction(id)
                if matches!(shown, Modal::Synthesis { rows, .. }
                    if rows.iter().any(|r| r.id == id && r.blocker.is_none())) =>
            {
                if let Some(menu) = self.synthesis_menu {
                    let rows = self.synthesis_rows(&menu);
                    if let Some(at) = rows.iter().position(|r| r.id == id) {
                        self.synth_go(menu.page, at as u16);
                    }
                }
                self.synthesis_action(usize::from(id))
            }
            Hit::PassageClose => self.synthesis_key(KeyCode::Escape) == KeyAction::Handled,
            _ => false,
        }
    }
    /// The status window's crafting page rows (`Modal::Skills` page 5).
    pub(super) fn craft_skill_rows(&self) -> Vec<String> {
        Craft::ALL
            .iter()
            .map(|c| format!("{:<13} {}", c.label(), self.crafts.summary(*c)))
            .collect()
    }
    /// The crafting page's right column: the rank tests and the limit.
    pub(super) fn craft_details(&self) -> Vec<String> {
        let mut v = vec![self.craft_limit_line(false)];
        for c in Craft::ALL {
            if let Some(t) = self.crafts.test_ready(c) {
                v.push(format!(
                    "{} {} test:",
                    c.label(),
                    craft::rank_name(self.crafts.rank(c) + 1)
                ));
                v.push(format!("  {}", name(t)));
            }
        }
        v.truncate(8);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::inventory::Item;

    /// The fixture's Warrior with `gil` and twelve Wind Crystals.
    pub(in crate::play) fn crafting_play(gil: u32) -> PlayState {
        super::super::tests::campaign_play(world_core::jobs::Job::Warrior, |cp| {
            let mut b = cp.wallet.prepare().encode();
            b[16..20].copy_from_slice(&gil.to_le_bytes());
            cp.wallet = world_core::currency::Wallet::decode(&b).unwrap();
            assert!(cp.inventory.add(Item::WindCrystal, 12));
        })
    }

    /// Tester reports 0.142.0-rc17: a synthesis's lines stand in the log
    /// once, the skill before the result; the result is in the Items
    /// window; the last synthesis can be repeated.
    #[test]
    fn a_result_is_listed_logged_once_and_repeated() {
        use world_core::battle::Kind;
        let mut play = crafting_play(10_000);
        assert!(!play.space_confirms());
        play.open_synthesis();
        assert!(play.space_confirms());
        let recipe = craft::recipes()
            .iter()
            .find(|r| r.name == "Arrowwood Lumber" && r.crystal == Item::WindCrystal as u16)
            .unwrap();
        assert!(play.repeat_blocker().is_some());
        // Until one succeeds and raises the skill.
        let mut made = None;
        for _ in 0..12 {
            for (id, n) in recipe.materials() {
                assert!(play.synth_command(CraftIntent::Buy { item: id, count: n }));
            }
            let seen = play.battle.entries().back().map(|e| e.sequence);
            assert!(play.synth_command(CraftIntent::Synthesize {
                recipe: recipe.id,
                crystal: Item::WindCrystal as u16,
            }));
            let kinds: Vec<Kind> = play
                .battle
                .entries()
                .iter()
                .filter(|e| seen.is_none_or(|s| e.sequence > s))
                .map(|e| e.kind)
                .collect();
            if let Some(Kind::Synthesized { item, .. }) = kinds.last() {
                made = Some(*item);
                if kinds.len() > 1 {
                    assert!(matches!(kinds[0], Kind::CraftSkill(_)), "{kinds:?}");
                    break;
                }
            }
        }
        let made = made.expect("one of twelve succeeds");
        // The window shows the outcome; the field and the log do not
        // repeat it.
        assert!(play.notice.is_some());
        assert_eq!(play.field_notice(), None);
        let now = std::time::Instant::now();
        play.settle_notice(now, false);
        play.settle_notice(now + super::notices::NOTICE_LIFE, false);
        assert!(play
            .system_lines()
            .iter()
            .all(|l| !l.text.contains("Lumber")));
        // Repeat is the first row, and waits for its materials.
        let first =
            |play: &PlayState| play.synthesis_rows(&play.synthesis_menu.unwrap())[0].clone();
        assert_eq!(usize::from(first(&play).id), REPEAT_ROW);
        for (id, n) in recipe.materials() {
            while play.craft_held(id) >= n {
                assert!(play.synth_command(CraftIntent::Drop { item: id, count: 1 }));
            }
        }
        assert!(first(&play).blocker.is_some());
        assert!(!play.repeat_synthesis());
        for (id, n) in recipe.materials() {
            assert!(play.synth_command(CraftIntent::Buy { item: id, count: n }));
        }
        assert_eq!(first(&play).blocker, None);
        let crystals = play.inventory.count(Item::WindCrystal);
        play.synthesis_menu.as_mut().unwrap().selected = 0;
        play.key(KeyCode::Enter, false);
        assert_eq!(play.inventory.count(Item::WindCrystal), crystals - 1);
        // What was made is among the items, and can be dropped there.
        play.synthesis_menu = None;
        play.key(KeyCode::KeyI, false);
        play.open_items();
        let held = play.craft_held(made);
        let Some(Modal::Items { choices, .. }) = play.game_modal() else {
            panic!("item list missing");
        };
        let row = choices
            .iter()
            .find(|c| c.label == craft::item_name(made))
            .expect("the result is listed");
        assert_eq!(row.count, held);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseItem(row.id)));
        play.key(KeyCode::Delete, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.craft_held(made), held - 1);
    }

    #[test]
    fn the_synthesis_menu_buys_fills_and_synthesizes_a_recipe() {
        let mut play = crafting_play(0);
        play.open_synthesis();
        let Some(Modal::Synthesis { title, rows, .. }) = play.game_modal() else {
            panic!("synthesis menu missing");
        };
        assert_eq!(title, "Synthesis");
        assert_eq!(rows.len(), 16);
        assert_eq!(rows[SYNTH_ROW].blocker.as_deref(), Some("Choose a crystal"));
        // Recipes > Woodworking > Arrowwood Lumber (level 2): no logs and
        // no gil: the row says what it costs.
        for _ in 0..RECIPES_ROW {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::Enter, false);
        let Some(Modal::Synthesis { title, rows, .. }) = play.game_modal() else {
            panic!("recipes missing");
        };
        assert_eq!(title, "Woodworking recipes");
        let at = rows
            .iter()
            .position(|r| r.label.contains("Arrowwood Lumber"))
            .expect("Arrowwood Lumber listed");
        assert!(
            rows[at].blocker.as_deref().unwrap().contains("gil"),
            "{:?}",
            rows[at]
        );

        // With gil: Enter buys the log, fills the slots; Synthesize makes
        // the lumber and the log line reads the result and the skill-up.
        let mut play = crafting_play(10_000);
        play.open_synthesis();
        for _ in 0..RECIPES_ROW {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::Enter, false);
        for _ in 0..at {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        assert_eq!(play.crafts.satchel.count(688), 1);
        let Some(Modal::Synthesis {
            title, rows, lines, ..
        }) = play.game_modal()
        else {
            panic!("main page missing");
        };
        assert_eq!(title, "Synthesis");
        assert!(lines[0].contains("You buy 1 Arrowwood Log"), "{lines:?}");
        assert!(rows[CRYSTAL_ROW].label.contains("Wind Crystal"));
        assert!(rows[1].label.contains("Arrowwood Log"));
        assert!(rows[SYNTH_ROW].blocker.is_none(), "{:?}", rows[SYNTH_ROW]);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.inventory.count(Item::WindCrystal), 11);
        let Some(Modal::Synthesis { lines, .. }) = play.game_modal() else {
            panic!("main page missing");
        };
        assert!(
            lines[0].contains("You synthesized") || lines[0].contains("Synthesis failed"),
            "{lines:?}"
        );
        // The crafting page of the status window lists every craft.
        let rows = play.craft_skill_rows();
        assert_eq!(rows.len(), 9);
        assert!(rows[1].starts_with("Woodworking"), "{rows:?}");
        play.key(KeyCode::Escape, false);
        assert!(play.synthesis_menu.is_none());
    }

    /// The result's log lines and notice wait for the show's result; a
    /// result no show holds is let go.
    #[test]
    fn a_shown_synthesis_holds_its_result_until_the_show_reaches_it() {
        let synthesize = |play: &mut PlayState| {
            play.open_synthesis();
            for _ in 0..RECIPES_ROW {
                play.key(KeyCode::ArrowDown, false);
            }
            play.key(KeyCode::Enter, false);
            play.key(KeyCode::Enter, false);
            let Some(Modal::Synthesis { rows, .. }) = play.game_modal() else {
                panic!("recipes missing");
            };
            let at = rows
                .iter()
                .position(|r| r.label.contains("Arrowwood Lumber"))
                .expect("Arrowwood Lumber listed");
            for _ in 0..at {
                play.key(KeyCode::ArrowDown, false);
            }
            play.key(KeyCode::Enter, false);
            play.key(KeyCode::Enter, false);
        };
        let result = |line: &String| line.contains("synthesized") || line.contains("failed");
        let mut play = crafting_play(10_000);
        synthesize(&mut play);
        assert!(play.take_synthesis_shown().is_some());
        assert!(
            play.notice.as_ref().is_some_and(result),
            "{:?}",
            play.notice
        );
        play.hold_synthesis_result(500);
        assert_eq!(play.notice, None);
        assert!(!play.battle_rows(8).iter().any(result));
        // The window leaves the view to the crystal.
        assert!(play.game_modal().is_none());
        play.release_synthesis_result(499);
        assert!(!play.battle_rows(8).iter().any(result));
        play.release_synthesis_result(500);
        assert!(
            play.notice.as_ref().is_some_and(result),
            "{:?}",
            play.notice
        );
        assert!(play.battle_rows(8).iter().any(result));
        assert!(matches!(play.game_modal(), Some(Modal::Synthesis { .. })));

        // A key brings the window back before that, and only that.
        let mut play = crafting_play(10_000);
        synthesize(&mut play);
        assert!(play.take_synthesis_shown().is_some());
        play.hold_synthesis_result(500);
        let menu = play.synthesis_menu;
        play.key(KeyCode::ArrowDown, false);
        assert!(play.game_modal().is_none());
        play.key(KeyCode::Enter, false);
        assert!(matches!(play.game_modal(), Some(Modal::Synthesis { .. })));
        assert_eq!(play.synthesis_menu, menu);
        assert!(play.take_synthesis_shown().is_none(), "none made");

        // No show: nothing is held.
        let mut play = crafting_play(10_000);
        synthesize(&mut play);
        play.release_synthesis_result(0);
        assert!(play.notice.as_ref().is_some_and(result));
        assert!(play.battle_rows(8).iter().any(result));
        play.hold_synthesis_result(500);
        assert!(play.battle_rows(8).iter().any(result));

        // Ended early: shown at once.
        let mut play = crafting_play(10_000);
        synthesize(&mut play);
        play.hold_synthesis_result(500);
        play.release_synthesis_result(u64::MAX);
        assert!(play.battle_rows(8).iter().any(result));
    }

    /// "Synthesize all (N)" makes each in turn, shows each result, and its
    /// row stops the run; the last one made can be repeated.
    #[test]
    fn synthesize_all_shows_every_result_and_stops_from_its_row() {
        let mut play = crafting_play(10_000);
        let recipe = craft::recipes()
            .iter()
            .find(|r| r.name == "Arrowwood Lumber" && r.crystal == Item::WindCrystal as u16)
            .unwrap();
        for (id, n) in recipe.materials() {
            assert!(play.synth_command(CraftIntent::Buy {
                item: id,
                count: 9 * n
            }));
        }
        play.open_synthesis();
        let menu = play.synthesis_menu.as_mut().unwrap();
        menu.crystal = Some(Item::WindCrystal as u16);
        menu.slots = recipe.ingredients;
        let all = |play: &PlayState| {
            play.synthesis_rows(&play.synthesis_menu.unwrap())
                .into_iter()
                .find(|r| usize::from(r.id) == SYNTH_ALL_ROW)
                .unwrap()
        };
        assert_eq!(all(&play).label, "Synthesize all (9)");
        assert_eq!(all(&play).blocker, None);
        assert!(play.synthesis_action(SYNTH_ALL_ROW));
        assert_eq!(all(&play).label, "Stop synthesizing (1 done)");
        assert!(play.take_synthesis_shown().is_some());
        assert!(play.take_synthesis_shown().is_none(), "shown once");
        assert!(play.repeat_blocker().is_none());
        for _ in 0..310 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        // The next one's result is taken up without a command.
        play.set_notice(None);
        assert!(play.take_synthesis_shown().is_some());
        assert!(play
            .notice
            .as_ref()
            .is_some_and(|n| n.contains("synthesized") || n.contains("failed")));
        assert_eq!(all(&play).label, "Stop synthesizing (2 done)");
        assert!(play.synthesis_action(SYNTH_ALL_ROW));
        assert!(all(&play).label.starts_with("Synthesize all ("));
        assert!(play.notice.as_ref().unwrap().contains("You stop."));
    }

    /// The Crafts page names the guild master of the selected craft.
    #[test]
    fn the_crafts_page_names_the_guild_master() {
        let mut play = super::super::tests::campaign_play(world_core::jobs::Job::Warrior, |cp| {
            cp.crafts = craft::Record::default().with(Craft::Smithing, 100, 0);
        });
        play.open_synthesis();
        play.synth_go(SynthPage::Crafts, 0);
        let rows = play.synthesis_rows(&play.synthesis_menu.unwrap());
        let mut said = vec![];
        for at in 0..rows.len() {
            play.synthesis_menu.as_mut().unwrap().selected = at as u16;
            let Some(Modal::Synthesis { lines, .. }) = play.game_modal() else {
                panic!("crafts page missing");
            };
            said.push(lines.join(" "));
        }
        let smith = said.iter().find(|l| l.contains("Mevreauche")).unwrap();
        assert!(
            smith.contains("Take ") && smith.contains("Ghemp"),
            "{smith}"
        );
        assert!(said.iter().any(|l| l.contains("guild master: Faulpie")));
    }

    /// Opt-in capture of the Synthesis menu, a synthesis with its skill-up
    /// lines and the crafting skill pages (FFXI_SYNTHESIS_CAPTURE=<new dir>,
    /// with the package's FFXI_UI_SKIN / FFXI_UI_ART / FFXI_UI_BATTLEMSG).
    #[test]
    fn synthesis_capture() {
        let Some(output) = std::env::var_os("FFXI_SYNTHESIS_CAPTURE") else {
            return;
        };
        let out = std::path::PathBuf::from(output);
        assert!(!out.exists(), "capture output must be exclusive");
        // re900: `FFXI_UI_FONT_CHOICE=engine` captures with the Engine font.
        // re908: `engine` is the outline font, `smoothed` the traced one.
        ui::font::use_text_mode(ui::font::text_mode_named(
            std::env::var("FFXI_UI_FONT_CHOICE").ok().as_deref(),
        ));
        std::fs::create_dir(&out).unwrap();
        let mut hud = crate::load_hud().unwrap();
        hud.set_ui_art(crate::load_ui_art().unwrap());
        hud.set_window_skin(crate::load_ui_skin().unwrap());
        hud.set_gameplay_mode(true);
        if let Some(font) = std::env::var_os("FFXI_UI_GAME_FONT") {
            crate::add_modern_fonts(&mut hud, &std::fs::read(font).unwrap());
        }
        let screen = (1280, 720);
        let mut capture = |play: &PlayState, name: &str, modern: bool| {
            hud.set_modern(modern.then(|| ui::modern::ModernState {
                scale: 1.,
                clock: None,
                area: "Northern San d'Oria".into(),
                minimap: None,
                hotbar: vec![ui::modern::HotbarSlot::empty(); 10],
                hotbar_hint: None,
                hotbar_set: 0,
                hotbar_sets: 1,
                hotbar_locked: false,
                list_recasts: vec![],
                status_lines: vec![],
                hover: None,
                layout: Default::default(),
                edit: None,
                log_rows: None,
                chat: None,
                macros: None,
                countdown: None,
            }));
            let canvas = hud
                .update_game(play.game_ui_model("Aldric"), screen, 1.)
                .expect("a painted window");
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
                Some(Modal::Synthesis {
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
                Some(Modal::Skills {
                    rows, attributes, ..
                }) => rows.into_iter().chain(attributes).collect(),
                _ => vec![],
            };
            let mut log: Vec<String> = play
                .battle
                .entries()
                .iter()
                .map(|e| e.kind.line())
                .collect();
            if let Some(t) = crate::battle_log::table() {
                let foe = |_: world_core::practice::Opponent| (String::new(), false);
                let names = crate::battle_log::Names {
                    player: "Aldric",
                    player_female: false,
                    opponent: &foe,
                    pet: &crate::battle_log::generic_pet,
                };
                for e in play.battle.entries() {
                    if let Some((l, _)) = crate::battle_log::lines(t, &e.kind, None, &names) {
                        log.push(format!(
                            "owned: {}",
                            l.iter()
                                .map(|l| formats::text_codes::strip(l))
                                .collect::<Vec<_>>()
                                .join(" ")
                        ));
                    }
                }
            }
            std::fs::write(
                out.join(format!("{name}.txt")),
                [lines, vec!["-- log --".into()], log].concat().join("\n"),
            )
            .unwrap();
        };
        let mut play = crafting_play(10_000);
        // The log's owned wording needs the character's name.
        play.log_name = Some("Aldric".into());
        play.open_synthesis();
        capture(&play, "1-menu", false);
        for _ in 0..RECIPES_ROW {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::Enter, false);
        capture(&play, "2-recipes", false);
        let rows = play.synthesis_rows(&play.synthesis_menu.unwrap());
        let at = rows
            .iter()
            .position(|r| r.label.contains("Arrowwood Lumber"))
            .unwrap();
        for _ in 0..at {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        capture(&play, "3-filled", false);
        play.key(KeyCode::Enter, false);
        capture(&play, "4-result", false);
        capture(&play, "5-result-modern", true);
        play.key(KeyCode::Escape, false);
        // The crafting page with Smithing at 110.0 (Expert), Cooking above
        // 100 within the limit after renouncing nothing.
        let mut play = super::super::tests::campaign_play(world_core::jobs::Job::Warrior, |cp| {
            cp.crafts = craft::Record::default()
                .with(Craft::Smithing, 1100, 10)
                .with(Craft::Woodworking, 523, 5)
                .with(Craft::Cooking, 700, 7)
                .with(Craft::Alchemy, 98, 0)
                .with(Craft::Fishing, 31, 0);
        });
        play.skills_open = true;
        play.skills_page = 5;
        capture(&play, "6-skills-classic", false);
        capture(&play, "7-skills-modern", true);
        play.skills_open = false;
        play.open_synthesis();
        for _ in 0..CRAFTS_ROW {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        capture(&play, "8-crafts", false);
        // re877: the default craft skill limit (None): three crafts above
        // 100 at once, the Crafts page and the crafting page.
        let mut play = super::super::tests::campaign_play(world_core::jobs::Job::Warrior, |cp| {
            cp.crafts = craft::Record::default()
                .with(Craft::Smithing, 1100, 10)
                .with(Craft::Cooking, 1054, 10)
                .with(Craft::Alchemy, 1012, 10)
                .with(Craft::Woodworking, 873, 8)
                .with(Craft::Fishing, 31, 0);
        });
        assert_eq!(play.craft_limit(), craft::CraftLimit::None);
        play.open_synthesis();
        capture(&play, "9-none-menu", false);
        for _ in 0..CRAFTS_ROW {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        capture(&play, "10-none-crafts", false);
        play.key(KeyCode::Escape, false);
        play.key(KeyCode::Escape, false);
        play.skills_open = true;
        play.skills_page = 5;
        capture(&play, "11-none-skills-classic", false);
        // re900: all nine crafts raised: the summary line in Classic and
        // Modern, under each craft skill limit.
        let mut play = super::super::tests::campaign_play(world_core::jobs::Job::Warrior, |cp| {
            cp.crafts = craft::Record::default()
                .with(Craft::Fishing, 1100, 10)
                .with(Craft::Woodworking, 1100, 10)
                .with(Craft::Smithing, 1054, 10)
                .with(Craft::Goldsmithing, 1012, 10)
                .with(Craft::Clothcraft, 998, 9)
                .with(Craft::Leathercraft, 873, 8)
                .with(Craft::Bonecraft, 652, 6)
                .with(Craft::Alchemy, 431, 4)
                .with(Craft::Cooking, 1100, 10);
        });
        play.open_synthesis();
        capture(&play, "12-nine-menu-classic", false);
        capture(&play, "13-nine-menu-modern", true);
        let mut settings = play.preferences.settings().clone();
        settings.rules.craft_limit = craft::CraftLimit::Retail;
        play.set_settings(&settings, None);
        capture(&play, "14-nine-retail-classic", false);
        capture(&play, "15-nine-retail-modern", true);
        // re919: a desynthesis (a Bronze Dagger with a Lightning Crystal),
        // the key-item recipes and the guild key items.
        let mut play = super::super::tests::campaign_play(world_core::jobs::Job::Warrior, |cp| {
            cp.crafts = craft::Record::default()
                .with(Craft::Woodworking, 300, 3)
                .with(Craft::Smithing, 50, 3);
            assert!(cp.crafts.satchel.add(16448, 12));
            assert!(cp.inventory.add(Item::LightningCrystal, 12));
            let mut b = cp.wallet.prepare().encode();
            b[16..20].copy_from_slice(&50_000u32.to_le_bytes());
            cp.wallet = world_core::currency::Wallet::decode(&b).unwrap();
        });
        play.log_name = Some("Aldric".into());
        play.open_synthesis();
        for _ in 0..DESYNTH_ROW {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        capture(&play, "16-desynth-recipes", false);
        let rows = play.synthesis_rows(&play.synthesis_menu.unwrap());
        let at = rows
            .iter()
            .position(|r| r.label.contains("Bronze Dagger"))
            .expect("Bronze Dagger desynthesis listed");
        for _ in 0..at {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        capture(&play, "17-desynth-filled", false);
        for n in 0..12 {
            play.key(KeyCode::Enter, false);
            capture(&play, &format!("18-desynth-result-{n}"), false);
        }
        play.key(KeyCode::Escape, false);
        play.open_synthesis();
        play.synth_go(SynthPage::Recipes(Craft::Woodworking), 0);
        capture(&play, "19-recipes-with-key-items", false);
        play.synth_go(SynthPage::Crafts, 0);
        let rows = play.synthesis_rows(&play.synthesis_menu.unwrap());
        let at = rows
            .iter()
            .position(|r| r.id == KEY_ITEMS_ROW as u8)
            .unwrap();
        play.synth_go(SynthPage::Crafts, at as u16);
        play.key(KeyCode::Enter, false);
        capture(&play, "20-guild-key-items", false);
        // Lumberjack (Woodworking, Novice, 10,000).
        let rows = play.synthesis_rows(&play.synthesis_menu.unwrap());
        let at = rows
            .iter()
            .position(|r| r.label.contains("Lumberjack"))
            .unwrap();
        play.synth_go(SynthPage::KeyItems, at as u16);
        play.key(KeyCode::Enter, false);
        capture(&play, "21-key-item-bought", false);
    }

    /// re919: the Desynthesis pages place the crystal and the item, the
    /// result lands in the satchel; key-item recipes are listed but
    /// blocked until the guild key item is bought.
    #[test]
    fn desynthesis_and_guild_key_items_from_the_menu() {
        let mut play = super::super::tests::campaign_play(world_core::jobs::Job::Warrior, |cp| {
            cp.crafts = craft::Record::default()
                .with(Craft::Woodworking, 300, 3)
                .with(Craft::Smithing, 50, 3);
            assert!(cp.crafts.satchel.add(16448, 12));
            assert!(cp.inventory.add(Item::LightningCrystal, 12));
            let mut b = cp.wallet.prepare().encode();
            b[16..20].copy_from_slice(&50_000u32.to_le_bytes());
            cp.wallet = world_core::currency::Wallet::decode(&b).unwrap();
        });
        play.open_synthesis();
        play.synth_go(SynthPage::Desynth(Craft::Smithing), 0);
        let rows = play.synthesis_rows(&play.synthesis_menu.unwrap());
        let at = rows
            .iter()
            .position(|r| r.label.contains("Bronze Dagger -> Bronze Ingot"))
            .expect("listed");
        assert_eq!(rows[at].blocker, None);
        assert!(play.synthesis_action(usize::from(rows[at].id)));
        let menu = play.synthesis_menu.unwrap();
        assert_eq!(menu.crystal, Some(4100));
        assert_eq!(menu.slots[0], 16448);
        assert!(play.synth_recipe(&menu).unwrap().desynth);
        let (mut made, mut broke) = (0, 0);
        for _ in 0..12 {
            play.synthesis_action(SYNTH_ROW);
            let n = play.notice.clone().unwrap_or_default();
            made += usize::from(n.contains("Bronze Ingot") && !n.contains("failed"));
            broke += usize::from(n.contains("Synthesis failed"));
        }
        assert!(made + broke > 0);
        assert!(made > 0 && broke > 0, "{made} {broke}");
        assert!(play.crafts.satchel.count(649) + play.crafts.satchel.count(648) > 0);
        // A key-item recipe is listed, blocked by its key item.
        play.synth_go(SynthPage::Recipes(Craft::Woodworking), 0);
        let rows = play.synthesis_rows(&play.synthesis_menu.unwrap());
        assert!(rows
            .iter()
            .any(|r| r.blocker.as_deref() == Some("Needs key item: Lumberjack")));
        // The guild key items: Lumberjack bought at Novice.
        play.synth_go(SynthPage::KeyItems, 0);
        let rows = play.synthesis_rows(&play.synthesis_menu.unwrap());
        let at = rows
            .iter()
            .position(|r| r.label.contains("Woodworking: Lumberjack"))
            .unwrap();
        assert_eq!(rows[at].blocker, None);
        assert!(play.synthesis_action(usize::from(rows[at].id)));
        assert!(play.crafts.extra.has_key(1986));
        let rows = play.synthesis_rows(&play.synthesis_menu.unwrap());
        assert_eq!(rows[at].blocker.as_deref(), Some("Already held"));
        play.synth_go(SynthPage::Recipes(Craft::Woodworking), 0);
        let rows = play.synthesis_rows(&play.synthesis_menu.unwrap());
        assert!(!rows
            .iter()
            .any(|r| r.blocker.as_deref() == Some("Needs key item: Lumberjack")));
    }

    /// re900: with every craft raised the summary line names the five
    /// highest by short name and skill and counts the rest, so the limit
    /// and the gil stay on it.
    #[test]
    fn the_summary_line_stays_short_with_every_craft_raised() {
        let play = super::super::tests::campaign_play(world_core::jobs::Job::Warrior, |cp| {
            cp.crafts = Craft::ALL
                .into_iter()
                .enumerate()
                .fold(craft::Record::default(), |r, (i, c)| {
                    r.with(c, 1100 - 50 * i as u16, 10)
                });
        });
        let line = play.synthesis_summary();
        assert!(
            line.starts_with(
                "Fish 110.0, Wood 105.0, Smith 100.0, Gold 95.0, Cloth 90.0 +4 more | no craft limit (all to 110) | "
            ),
            "{line}"
        );
        assert!(line.ends_with(" gil") && line.len() < 120, "{line}");
    }

    /// re877: the Synthesis menu names the craft skill limit in force; with
    /// None (the default) it offers no renouncing, with Retail it shows the
    /// shared points and the renounceable crafts.
    #[test]
    fn the_crafts_page_follows_the_craft_skill_limit() {
        let mut play = super::super::tests::campaign_play(world_core::jobs::Job::Warrior, |cp| {
            cp.crafts = craft::Record::default()
                .with(Craft::Smithing, 1100, 10)
                .with(Craft::Cooking, 1054, 10);
        });
        let crafts_page = |play: &mut PlayState| {
            play.open_synthesis();
            for _ in 0..CRAFTS_ROW {
                play.key(KeyCode::ArrowDown, false);
            }
            play.key(KeyCode::Enter, false);
            let Some(Modal::Synthesis {
                title, lines, rows, ..
            }) = play.game_modal()
            else {
                panic!("crafts page missing");
            };
            assert_eq!(title, "Crafts and guild ranks");
            play.key(KeyCode::Escape, false);
            play.key(KeyCode::Escape, false);
            (lines, rows)
        };
        let (lines, rows) = crafts_page(&mut play);
        assert!(
            lines[0].contains("no craft limit (all to 110)"),
            "{lines:?}"
        );
        assert!(!lines[1].contains("Renounce"), "{lines:?}");
        assert!(!rows.iter().any(|r| r.label.starts_with("Renounce")));
        assert_eq!(play.craft_details()[0], "No craft limit: all to 110");

        let mut settings = play.preferences.settings().clone();
        settings.rules.craft_limit = craft::CraftLimit::Retail;
        play.set_settings(&settings, None);
        let (lines, rows) = crafts_page(&mut play);
        assert!(
            lines[0].contains("over 70: 75.4 of 40.0 shared"),
            "{lines:?}"
        );
        assert!(rows
            .iter()
            .any(|r| r.label == "Renounce Cooking (to Craftsman 70.0)"));
        assert_eq!(play.craft_details()[0], "Over 70.0: 75.4 of 40.0 shared");
    }
}
