//! Authored game windows, painted from read-only presentation models.
//! Owned window textures are supplied at runtime; gameplay commands stay in the host.
use crate::font::Face;
use crate::hud::{blend, wrap_text, Canvas};
use crate::placement::{Element, Window};

/// re844: the (x0, y0, x1, y1) box around `rects`.
fn union_rects(rects: &[Rect]) -> Option<(i32, i32, i32, i32)> {
    rects.iter().fold(None, |acc, r| {
        let (x0, y0) = (r.x as i32, r.y as i32);
        let (x1, y1) = (x0 + r.w as i32, y0 + r.h as i32);
        Some(match acc {
            None => (x0, y0, x1, y1),
            Some(a) => (a.0.min(x0), a.1.min(y0), a.2.max(x1), a.3.max(y1)),
        })
    })
}
mod board;
mod character;
pub(crate) use character::{split_rank, split_trait};
mod countdown;
mod field;
mod gear;
mod hotbar;
mod items;
mod journal;
mod menus;
mod owned_items;
mod palette;
mod panels;
mod parts;
mod passage;
mod pet;
mod prompt;
mod quest_log;
mod retail;
mod settings;
mod tracker;
pub use settings::panel_model;
#[cfg(test)]
mod fit_tests;
mod shop;
mod travel;
pub(crate) use travel::classic_progress;
mod warp;
// re878: the fishing window.
mod fishing;
#[cfg(test)]
pub(crate) use warp::tests as warp_tests;
pub(crate) use warp::SYNTHESIS_PITCH;
pub use warp::{SYNTHESIS_ROWS, WARP_ROWS};

/// The game menu's rows, top to bottom: four fixed rows, Withdraw from
/// Holla when it is offered, Tutorial, Settings, and Return to Title last.
pub fn pause_labels(retreat: bool) -> Vec<&'static str> {
    let mut rows = vec!["Resume", "Save", "Save & Exit", "Exit without saving"];
    if retreat {
        rows.push("Withdraw from Holla");
    }
    rows.extend(["Tutorial", "Settings", "Return to Title"]);
    rows
}
/// The game menu's Tutorial row (see [`pause_labels`]).
pub fn pause_tutorial_row(retreat: bool) -> usize {
    4 + usize::from(retreat)
}
/// The game menu's Settings row (see [`pause_labels`]).
pub fn pause_settings_row(retreat: bool) -> usize {
    5 + usize::from(retreat)
}
/// The game menu's Return to Title row (see [`pause_labels`]).
pub fn pause_title_row(retreat: bool) -> usize {
    6 + usize::from(retreat)
}
/// Whether the game menu's row `i` answers: none while a save runs; only
/// Resume, Exit without saving and Settings once the connection stopped;
/// Withdraw from Holla only when nothing blocks it.
pub fn pause_row_ready(
    i: usize,
    busy: bool,
    online: bool,
    retreat: &Option<HollaRetreatChoice>,
) -> bool {
    !busy
        && (online || i == 0 || i == 3 || i == pause_settings_row(retreat.is_some()))
        && (i != 4 || retreat.as_ref().is_none_or(|o| o.blocker.is_none()))
}

/// What a [`Modal::Journal`] page is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum JournalKind {
    /// A journal page the tracker has no use for.
    #[default]
    Plain,
    /// A mission or quest under way: whether the tracker follows it.
    Quest { tracked: bool },
    /// Records of Eminence: its button opens the lists.
    Eminence,
    /// A page of the Tutorial window.
    Tutorial,
    /// A key item and what it is.
    KeyItem,
}
impl JournalKind {
    /// The window's own title, where it is not the journal.
    pub fn heading(self) -> Option<&'static str> {
        match self {
            Self::Tutorial => Some("Tutorial"),
            Self::KeyItem => Some("Key Items"),
            _ => None,
        }
    }
    /// The track button's label, on a page that has one.
    pub fn track_label(self) -> Option<&'static str> {
        match self {
            Self::Quest { tracked: false } => Some("Track"),
            Self::Quest { tracked: true } => Some("Untrack"),
            Self::Eminence => Some("Open"),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeaponChoice {
    pub id: Option<u32>,
    pub label: String,
    pub equipped: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GearSlotChoice {
    pub id: u8,
    pub label: String,
    pub item: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EquipmentReward {
    pub item: u32,
    pub label: String,
    pub blocker: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobService {
    pub support_mode: bool,
    pub support_status: String,
    pub clear_support_blocker: Option<String>,
    /// Index into the six displayed starting jobs, never a wire command.
    pub selected: Option<u8>,
    pub blocker: Option<String>,
    /// The rows of jobs the character does not have yet: grey, not chosen.
    pub locked: Vec<u8>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbilityChoice {
    pub id: u16,
    pub label: String,
    pub details: Vec<String>,
    pub blocker: Option<String>,
    pub cancel_blocker: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeaponSkillChoice {
    /// Native weapon-skill identity, never a visible row index.
    pub id: u16,
    pub label: String,
    pub details: Vec<String>,
    pub blocker: Option<String>,
}
/// One skillchain row as the ordinary page shows it: its authored identity, the
/// state the career has actually reached, and whether play has discovered it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillchainChoice {
    /// The chain's stable authored ordinal, never a visible row index.
    pub id: u8,
    pub label: String,
    pub summary: String,
    pub discovered: bool,
}
/// One authored Maat trial as the ordinary page shows it: the job and its arena,
/// the authored gate with what the bag actually carries, and the engine's own
/// live refusal reason or the state that lets the attempt start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MaatTrialChoice {
    /// The trial's stable job ordinal, never a visible row index.
    pub id: u8,
    pub label: String,
    pub gate: String,
    pub readiness: String,
    pub ready: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MagicTargetChoice {
    pub id: u8,
    pub label: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpellChoice {
    pub cancel_blocker: Option<String>,
    pub cast_blocker: Option<String>,
    pub id: u16,
    pub label: String,
    pub learned: bool,
    pub scrolls: u16,
    pub blocker: Option<String>,
    pub details: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemChoice {
    pub id: u32,
    pub label: String,
    pub count: u16,
    pub equipped: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemConfirmation {
    pub item: u32,
    pub label: String,
    pub count: u16,
    pub expected: u16,
    pub blocker: Option<String>,
    pub yes: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShopChoice {
    pub id: u32,
    pub label: String,
    pub unit: u32,
    pub owned: u16,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShopConfirmation {
    pub label: String,
    pub count: u16,
    pub total: u32,
    pub yes: bool,
    pub blocker: Option<String>,
    /// Everything listed is sold at once: `count` items in all.
    pub all: bool,
}
impl ShopConfirmation {
    /// The prompt's question; `buy` is the word for buying one item.
    pub fn question(&self, sell: bool, buy: &str) -> String {
        if self.all {
            format!(
                "Sell all {} items for {} gil? Are you sure?",
                self.count, self.total
            )
        } else {
            format!(
                "{} {} x{} for {} gil?",
                if sell { "Sell" } else { buy },
                self.label,
                self.count,
                self.total
            )
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartyRow {
    pub id: u8,
    pub label: String,
    pub status: String,
    pub hp: u16,
    pub hp_max: u16,
    pub mp: u16,
    pub mp_max: u16,
}
/// re875: the Party window's Equipment button for the selected member: a
/// character companion's equipment screen (`enabled`), or a Trust alter
/// ego's fixed equipment (disabled), with the line that says which.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartyEquipment {
    pub enabled: bool,
    pub note: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MedicineSupply {
    pub label: String,
    pub cycle_enabled: bool,
    pub held: u16,
    pub carried: u16,
    pub give_blocker: Option<String>,
    pub take_blocker: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceChoice {
    pub id: u8,
    pub label: String,
    pub blocker: Option<String>,
    /// The item the row is about: its icon stands in the row and its card
    /// beside the list.
    pub item: Option<u32>,
}
/// One Settings row: its stable row index on the page, the setting, its
/// shown value and whether Left/Right arrows step it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsRow {
    pub id: u8,
    pub label: String,
    pub value: String,
    pub enabled: bool,
    pub adjustable: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HollaRetreatChoice {
    pub epoch: u64,
    pub blocker: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Modal {
    Config {
        selected: u8,
        status: String,
        rows: Vec<ServiceChoice>,
    },
    ReturnTitle {
        blocker: Option<String>,
        busy: bool,
        message: Option<String>,
    },
    /// The paged Settings window (re693); `rows` are the visible slice.
    Settings {
        tabs: Vec<String>,
        page: u8,
        selected: u8,
        rows: Vec<SettingsRow>,
        more_above: bool,
        more_below: bool,
        note: String,
        status: String,
    },
    Emotes {
        selected: u16,
        rows: Vec<AbilityChoice>,
    },
    Passage {
        title: String,
        status: Vec<String>,
        choices: Vec<ServiceChoice>,
        close: String,
    },
    /// re878: the fishing line and fight (ENGINE window): the log lines of
    /// the cast, the fish's stamina gauge, the time left and the arrow to
    /// answer (-1 left, 1 right, 0 none; gold on a gold arrow).
    Fishing {
        title: String,
        lines: Vec<String>,
        stamina: u32,
        max: u32,
        seconds: u32,
        limit: u32,
        arrow: i8,
        gold: bool,
        help: String,
        /// The button: "Give up" or "Close".
        button: String,
    },
    /// re751: a Home Point, Survival Guide or outpost teleporter menu; each
    /// row's id is its index.
    Warp {
        title: String,
        lines: Vec<String>,
        rows: Vec<ServiceChoice>,
        selected: u16,
    },
    /// The Synthesis menu: as [`Modal::Warp`], in small rows, so a whole
    /// recipe and its actions show at once.
    Synthesis {
        title: String,
        lines: Vec<String>,
        rows: Vec<ServiceChoice>,
        selected: u16,
    },
    Abilities {
        selected: u16,
        rows: Vec<AbilityChoice>,
    },
    PartyAbilities {
        selected: u16,
        member: Option<u8>,
        enemy: Option<u32>,
        rows: Vec<WeaponSkillChoice>,
        friends: Vec<ServiceChoice>,
        summary: String,
    },
    WeaponSkills {
        selected: u16,
        rows: Vec<WeaponSkillChoice>,
        summary: String,
    },
    Skillchains {
        rows: Vec<SkillchainChoice>,
        summary: String,
    },
    MaatTrials {
        rows: Vec<MaatTrialChoice>,
        summary: String,
    },
    Skills {
        page: u8,
        /// Why a ranged shot cannot start (page 3).
        fire_blocker: Option<String>,
        attributes: Vec<String>,
        combat: String,
        /// A line each; on the Job Traits page (4) every trait is its name,
        /// a tab, its job and level, a new line and what it does.
        rows: Vec<String>,
        /// The first trait shown on the Job Traits page.
        first: usize,
        summary: String,
    },
    Equipment {
        slots: Vec<GearSlotChoice>,
        slot: u8,
        choices: Vec<WeaponChoice>,
        selected: Option<u32>,
        details: Vec<String>,
        defense: u16,
        status: String,
        equip_enabled: bool,
        /// re875: whose equipment it is (a character companion's name, job
        /// and level); `None` for the player's own.
        owner: Option<String>,
    },
    EquipmentHelp {
        title: String,
        details: Vec<String>,
    },
    Party {
        selected: u8,
        rows: Vec<PartyRow>,
        order: u8,
        order_enabled: bool,
        toggle_label: String,
        toggle_blocker: Option<String>,
        recruit_blocker: Option<String>,
        medicine: Option<MedicineSupply>,
        /// Esuna/Erase/Sacrifice readiness for the selected member; replaces the
        /// subtitle so the party panel needs no extra layout space.
        cleanse: Option<String>,
        /// re875: the selected member's equipment offer (`None`: an
        /// authored companion or an empty seat).
        equipment: Option<PartyEquipment>,
    },
    Journal {
        kind: JournalKind,
        page: usize,
        pages: usize,
        title: String,
        body: String,
    },
    /// The journal window: missions, quests and titles by group
    /// (`crate::journal_view`).
    QuestLog(crate::journal_view::View),
    AreaLoading {
        destination: String,
        message: String,
        failed: bool,
        cancellable: bool,
        /// re896: the load's stage of its stages (reading, preparing,
        /// arriving), shown as the progress bar; `None`: no stage known.
        progress: Option<(u8, u8)>,
    },
    Travel {
        destinations: Vec<String>,
        current: usize,
        selected: usize,
        journey: bool,
        progress: Option<String>,
        cancellable: bool,
        error: Option<String>,
    },
    Shop {
        actor: u32,
        /// Window title: "Field Supplies" or a re705 shopkeeper's shop.
        title: String,
        sell: bool,
        choices: Vec<ShopChoice>,
        details: String,
        selected: Option<u32>,
        quantity: u16,
        gil: u32,
        total: u32,
        blocker: Option<String>,
        confirmation: Option<ShopConfirmation>,
        /// re811: the Auction House's category being browsed ("All (412)",
        /// "Weapons (37)"...); `None` for an ordinary shop.
        category: Option<String>,
    },
    Storage {
        /// re775: "Home Storage | Offline service" or "Mog Safe".
        title: String,
        deposit: bool,
        choices: Vec<ItemChoice>,
        selected: Option<u32>,
        quantity: u16,
        owned: u16,
        bag_used: usize,
        bag_capacity: usize,
        stored_used: usize,
        stored_capacity: usize,
        /// Whether another bag can be shown in its place (Tab).
        others: bool,
        blocker: Option<String>,
    },
    Items {
        bag_capacity: usize,
        choices: Vec<ItemChoice>,
        selected: Option<u32>,
        label: String,
        details: Vec<String>,
        quantity: u16,
        owned: u16,
        use_label: String,
        use_blocker: Option<String>,
        discard_blocker: Option<String>,
        confirmation: Option<ItemConfirmation>,
        pending: u16,
        pending_details: Option<String>,
        collect_enabled: bool,
    },
    Career {
        targets: Vec<MagicTargetChoice>,
        selected_target: u8,
        selected: u16,
        spells: Vec<SpellChoice>,
        progress: Vec<String>,
        jobs: Option<JobService>,
        /// re846: the current title (drawn under the name).
        title: Option<String>,
    },
    Pause {
        selected: u8,
        confirm_exit: bool,
        busy: bool,
        online: bool,
        message: Option<String>,
        error_detail: Option<String>,
        retreat: Option<HollaRetreatChoice>,
    },
    HollaRetreat {
        offer: HollaRetreatChoice,
        busy: bool,
        yes: bool,
    },
    Dialogue {
        actor: u32,
        speaker: String,
        body: String,
        reward: Option<EquipmentReward>,
        supplies: Option<EquipmentReward>,
        trade: Option<EquipmentReward>,
        battlefield: Option<EquipmentReward>,
        trial: Option<EquipmentReward>,
        transport: Option<EquipmentReward>,
    },
    Inventory {
        storage_available: bool,
        choices: Vec<WeaponChoice>,
        selected: Option<u32>,
        selected_name: String,
        status: String,
        details: Vec<String>,
        contents: Vec<String>,
        equip_enabled: bool,
        collect_enabled: bool,
        pending: u16,
        pending_details: Option<String>,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    ConfigChoice(u8),
    ConfigClose,
    SettingsTab(u8),
    SettingsRow(u8),
    /// Row id and direction (true = Right / increase).
    SettingsAdjust(u8, bool),
    SettingsClose,
    ReturnTitleConfirm,
    ReturnTitleCancel,
    ChooseEmote(u16),
    UseEmote(u16),
    ChooseFieldAction(u16),
    FieldMenuConfirm(u16),
    FieldMenuBack,
    FieldMenuPage(bool),
    PartyAbilitiesOpen,
    ChoosePartyAbility(u16),
    PartyAbilityFriend(u8),
    UsePartyAbility(u16, Option<u8>),
    PartyAbilitiesClose,
    WeaponSkillsOpen,
    SkillchainsOpen,
    SkillchainsClose,
    MaatTrialsOpen,
    MaatTrialsClose,
    ChooseWeaponSkill(u16),
    UseWeaponSkill(u16),
    WeaponSkillsPage(bool),
    WeaponSkillsClose,
    PassageAction(u8),
    /// re878: the fishing fight's arrows (true: right) and giving up.
    FishArrow(bool),
    FishGiveUp,
    PassageClose,
    CareerAbilities,
    ChooseAbility(u16),
    UseAbility(u16),
    CancelAbility(u16),
    AbilitiesPage(bool),
    AbilitiesClose,
    CareerSkills,
    SkillsClose,
    /// re876: the crafting page's Synthesis button.
    SynthesisOpen,
    /// The Job Traits page from this trait on.
    TraitsFrom(u16),
    FireRanged,
    SkillsPage(u8),
    GearSlot(u8),
    PartyChoose(u8),
    PartyToggle,
    PartyRecruit,
    /// re875: the selected character companion's equipment screen.
    PartyEquipment,
    PartyOrder(u8),
    PartyMedicine(bool),
    PartyMedicineSelect(bool),
    PartyClose,
    JournalPage(bool),
    JournalClose,
    /// The journal window's tabs, groups and entries.
    JournalTab(u8),
    JournalGroup(u16),
    JournalEntry(u16),
    /// Back to the list before (Classic shows one list at a time).
    JournalBack,
    /// A page up (false) or down in one of its lists.
    JournalScroll(crate::journal_view::Pane, bool),
    /// The empty part of one of its lists or its text.
    JournalPane(crate::journal_view::Pane),
    /// Follow the shown journal page with the quest tracker, or stop.
    JournalTrack,
    TravelChoose(usize),
    TravelOpen,
    TravelClose,
    /// A Classic hotbar slot (0..10): the slot's digit.
    HotbarSlot(u8),
    /// The Classic hotbar's set arrows: the next (true) or previous set.
    HotbarSet(bool),
    /// The hotbar's padlock: lock or unlock its slots.
    HotbarLock,
    /// A cell of the macro palette: the shown set's slot (0..20, the Ctrl
    /// row then the Alt row).
    MacroSlot(u8),
    OpenSupplies(u32),
    ShopTab(bool),
    ShopChoose(u32),
    ShopQuantity(bool),
    /// re811: the previous (false) or next (true) Auction House category.
    ShopCategory(bool),
    ShopTrade,
    /// Sell everything the list shows, after a question.
    ShopSellAll,
    ShopConfirm,
    ShopCancel,
    ShopClose,
    InventoryItems,
    InventoryStorage,
    StorageTab(bool),
    StorageChoose(u32),
    StorageQuantity(bool),
    StorageAll,
    StorageTransfer,
    StorageClose,
    /// The next (or previous) bag in the storage window.
    StorageNext(bool),
    ItemsWeapons,
    ChooseItem(u32),
    ItemQuantity(bool),
    /// re834: the quantity step's Min (false) / Max (true), OK and Cancel
    /// (the Modern stepper; the item window's Home/End, Enter and Esc).
    ItemQuantityLimit(bool),
    ItemQuantityConfirm,
    ItemQuantityCancel,
    UseItem(u32),
    DiscardItem(u32),
    ItemConfirmDiscard,
    ItemCancelDiscard,
    /// re732: an `iuse` element (1 Use, 2 Drop) of the owned item windows.
    ItemCommand(u8),
    /// re732: open the `itmsortw` menu (0) or pick its element (1 Auto, 2 Manual).
    ItemSort(u8),
    ChooseSpell(u16),
    CastSpell(u16),
    CancelStoneskin,
    MagicTarget(bool),
    LearnSpell(u16),
    ChooseJob(u8),
    ChangeJob(u8),
    CareerClose,
    SupportMode(bool),
    ClearSupport,
    PauseChoice(u8),
    PauseConfirmExit,
    PauseCancelExit,
    HollaRetreatConfirm,
    HollaRetreatCancel,
    ChooseWeapon(Option<u32>),
    Equip(Option<u32>),
    EquipmentHelp,
    EquipmentHelpClose,
    Collect,
    InventoryClose,
    ClaimAreaEquipment(u32),
    DialogueContinue,
    DialogueClose,
    DialogueTrade,
    BattlefieldEnter,
    StarsCircle,
    MaatTransport,
    DialoguePage(bool),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub name: String,
    /// How far away it is ("4.4'"), shown beside the name; empty for none.
    pub distance: String,
    pub detail: String,
    pub hp: Option<(u16, u16)>,
    pub hostile: bool,
    /// A notorious monster: its emblem stands beside the name.
    pub notorious: bool,
    /// A second line, empty for none: what examining it tells besides
    /// `detail` ("High evasion, low defense"), or the actor selected while
    /// this one is fought.
    pub note: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub gil: Option<u32>,
    pub modal: Option<Modal>,
    pub name: String,
    pub job: String,
    pub hp: (u16, u16),
    pub mp: (u16, u16),
    pub tp: u16,
    pub exp: Option<(u32, u32)>,
    pub status: String,
    pub message: Option<String>,
    pub target: Option<Target>,
    pub objective: String,
    pub objective_detail: String,
    pub chat: Vec<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}
impl Rect {
    pub fn contains(self, p: (f32, f32)) -> bool {
        p.0.is_finite()
            && p.1.is_finite()
            && p.0 >= self.x as f32
            && p.1 >= self.y as f32
            && p.0 < (self.x + self.w) as f32
            && p.1 < (self.y + self.h) as f32
    }
    /// `other` lies wholly inside this rect.
    pub fn encloses(self, other: Rect) -> bool {
        other.x >= self.x
            && other.y >= self.y
            && other.x + other.w <= self.x + self.w
            && other.y + other.h <= self.y + self.h
    }
}
fn scale(screen: (u32, u32), dpi: f32) -> f32 {
    let requested = if dpi.is_finite() {
        dpi.clamp(0.5, 4.)
    } else {
        1.
    };
    requested
        .min(screen.0 as f32 / 640.)
        .min(screen.1 as f32 / 480.)
        .max(0.25)
}
fn rect(x: f32, y: f32, w: f32, h: f32, d: f32, screen: (u32, u32)) -> Rect {
    let x = (x * d).round() as u32;
    let y = (y * d).round() as u32;
    Rect {
        x: x.min(screen.0),
        y: y.min(screen.1),
        w: ((w * d).round() as u32).min(screen.0.saturating_sub(x)),
        h: ((h * d).round() as u32).min(screen.1.saturating_sub(y)),
    }
}
pub fn paint_frame(canvas: &mut Canvas, r: Rect) {
    for y in r.y..(r.y + r.h).min(canvas.height) {
        for x in r.x..(r.x + r.w).min(canvas.width) {
            let edge = x == r.x || y == r.y || x + 1 == r.x + r.w || y + 1 == r.y + r.h;
            let inner = x == r.x + 1 || y == r.y + 1 || x + 2 == r.x + r.w || y + 2 == r.y + r.h;
            let t = (y - r.y) * 16 / r.h.max(1);
            let color = if edge {
                [146, 163, 194, 245]
            } else if inner {
                [41, 65, 113, 245]
            } else {
                [14, (32 - t / 2) as u8, (76 - t) as u8, 225]
            };
            let i = ((y * canvas.width + x) * 4) as usize;
            canvas.pixels[i..i + 4].copy_from_slice(&color);
        }
    }
}
/// A gauge bar. `shown` is the displayed percent while it catches up with
/// the value (original gauge: solid to the lower of the two, a translucent
/// trail over the changing part); at rest the bar is drawn exactly. The
/// track darkens when the value is 0.
fn bar(canvas: &mut Canvas, r: Rect, value: u32, max: u32, shown: i32, color: [u8; 3]) {
    let filled = u64::from(value.min(max)) * u64::from(r.w) / u64::from(max.max(1));
    let actual = percent(value, max);
    let other = if shown == actual {
        filled
    } else {
        shown.clamp(0, 100) as u64 * u64::from(r.w) / 100
    };
    let (solid, trail) = (filled.min(other), filled.max(other));
    // Trail alpha 0x30 of 0x80 over the track.
    let mix = |c: u8, t: u8| ((u16::from(c) * 3 + u16::from(t) * 5) / 8) as u8;
    let track = [6, 14, 29];
    let dim = value == 0;
    for y in r.y..(r.y + r.h).min(canvas.height) {
        for x in r.x..(r.x + r.w).min(canvas.width) {
            let at = u64::from(x - r.x);
            let (rgb, alpha) = if at < solid {
                (color, 245)
            } else if at < trail {
                (
                    [
                        mix(color[0], track[0]),
                        mix(color[1], track[1]),
                        mix(color[2], track[2]),
                    ],
                    245,
                )
            } else if dim {
                // The original dims the frame to 0x30 of 0x80; an opaque
                // darker track keeps the HUD backdrop from reading as fill.
                (track.map(|c| (u16::from(c) * 3 / 8) as u8), 245)
            } else {
                (track, 245)
            };
            let i = ((y * canvas.width + x) * 4) as usize;
            canvas.pixels[i..i + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], alpha]);
        }
    }
}
/// The original HP number colours (`menu hpcol`, 0x80 = 1.0 doubled to
/// 8-bit): white, yellow, orange, red. Replaced by the owned sheet when set.
pub const HP_COLOURS: [[u8; 3]; 4] = [
    [254, 254, 254],
    [254, 254, 128],
    [254, 192, 128],
    [254, 128, 128],
];
/// The `hpcol` entry for an HP percent: 25 or less red, 26 to 50 orange, 51 to
/// 75 yellow, above white. The original's steps lie one percent lower; ENGINE:
/// these are the ones the undead's nose for low HP goes by.
pub fn hp_colour_index(percent: i32) -> usize {
    match percent {
        ..=25 => 3,
        26..=50 => 2,
        51..=75 => 1,
        _ => 0,
    }
}
fn percent(value: u32, max: u32) -> i32 {
    (u64::from(value.min(max)) * 100 / u64::from(max.max(1))) as i32
}
/// The percent [`hp_colour_index`] goes by: a part of a percent counts as a
/// whole one, so HP just above three quarters is not yellow yet.
pub fn hp_colour_percent(hp: u32, max: u32) -> i32 {
    (u64::from(hp.min(max)) * 100).div_ceil(u64::from(max.max(1))) as i32
}
/// The original gauge catch-up: each step moves the displayed percent by
/// trunc(15 % of the gap) and snaps once that step is 0 (a gap of 6 or less).
pub fn gauge_step(shown: i32, actual: i32) -> i32 {
    let step = ((actual - shown) as f32 * 0.15) as i32;
    if step == 0 {
        actual
    } else {
        shown + step
    }
}
/// Displayed gauge percents (HP, MP, TP, target HP), advanced at the
/// original's per-frame rate on a fixed 60 Hz basis.
#[derive(Default)]
struct Gauges {
    animate: bool,
    pending: f32,
    shown: [Option<i32>; 4],
    target: Option<String>,
}
impl Gauges {
    fn update(&mut self, actual: [i32; 4], target: Option<&str>) -> [i32; 4] {
        if self.target.as_deref() != target {
            self.target = target.map(str::to_owned);
            self.shown[3] = None;
        }
        let steps = if self.animate {
            let steps = (self.pending * 60.).floor().min(30.);
            self.pending = (self.pending - steps / 60.).clamp(0., 1. / 60.);
            steps as u32
        } else {
            0
        };
        std::array::from_fn(|i| {
            let mut shown = match self.shown[i] {
                Some(v) if self.animate => v,
                _ => actual[i],
            };
            for _ in 0..steps {
                shown = gauge_step(shown, actual[i]);
            }
            self.shown[i] = Some(shown);
            shown
        })
    }
}
/// Model, screen, scale bits and the displayed gauge percents.
type WindowKey = (
    Model,
    (u32, u32),
    u32,
    [i32; 4],
    crate::field::FieldState,
    Option<crate::field::RetailField>,
    crate::placement::Layout,
    Option<crate::placement::EditOverlay>,
    Option<crate::field::ClassicHotbar>,
    Option<crate::field::MacroPalette>,
    Option<crate::countdown::Countdown>,
    (
        Option<crate::pet::PetGauge>,
        Option<crate::enemy::EnemyGauge>,
        Option<crate::tracker::Tracker>,
    ),
);
pub struct GameHud {
    hits: Vec<(Rect, Hit)>,
    dialogue: Option<(u32, String, String)>,
    page: usize,
    pages: usize,
    /// Where the journal window's lists are scrolled to.
    journal_scroll: crate::journal_view::Scroll,
    skin: Option<std::sync::Arc<crate::skin::WindowSkin>>,
    art: Option<std::sync::Arc<crate::art::UiArt>>,
    font: Face,
    key: Option<WindowKey>,
    /// re868: [`crate::font::generation`] at the last repaint.
    font_generation: u64,
    gauges: Gauges,
    canvas: Canvas,
    bounds: Vec<Rect>,
    /// re821: the windows framed this paint; a frame inside one is a row
    /// or panel of that window, not another window.
    windows: Vec<Rect>,
    visible: Vec<String>,
    /// re841: texts that did not fit their box this paint (cut rows or
    /// a row below the box).
    clipped: Vec<String>,
    heights: (u32, u32),
    hp_colours: [[u8; 3]; 4],
    field_art: Option<std::sync::Arc<crate::field::FieldArt>>,
    /// The log window's theme and frame as last painted.
    log_frame: crate::layout::PaintCache<field::LogFrame>,
    /// While an engine window paints over the owned field art: that art
    /// and the window's scale, so its text, buttons, insets and hand are
    /// the client's parts (`game::parts`).
    parts: Option<(std::sync::Arc<crate::field::FieldArt>, f32)>,
    field: crate::field::FieldState,
    /// re837: the retail field presentation (Classic's default).
    retail: Option<crate::field::RetailField>,
    /// The Classic windows in the engine's own layouts: no retail windows
    /// and no retail parts (the player's choice).
    engine_windows: bool,
    map_reserve: Option<u32>,
    item_art: Option<std::sync::Arc<crate::items::ItemArt>>,
    /// 16 px list icons, made once per item from the owned 32 px icons.
    half_icons: std::collections::HashMap<u32, crate::layout::Image>,
    /// re843: where the player moved the owned field's elements.
    layout: crate::placement::Layout,
    /// re843: the layout editor's outlines and help (edit mode).
    edit: Option<crate::placement::EditOverlay>,
    /// re843: the owned field elements drawn this paint, in the UI
    /// viewport's pixels while painting, then in screen pixels.
    placed: Vec<(crate::placement::Element, (i32, i32, i32, i32))>,
    layout_rects: Vec<crate::placement::LayoutRect>,
    /// The Classic hotbar to draw over the owned field (`hotbar`).
    hotbar: Option<crate::field::ClassicHotbar>,
    /// The macro palette to draw over the owned field (`palette`).
    macros: Option<crate::field::MacroPalette>,
    /// The battlefield countdown to draw over the owned field
    /// (`countdown`).
    countdown: Option<crate::countdown::Countdown>,
    /// The pet gauge to draw over the owned field (`pet`).
    pet: Option<crate::pet::PetGauge>,
    /// The enemy gauge to draw over the owned field (`enemy`).
    enemy: Option<crate::enemy::EnemyGauge>,
    /// The quest tracker to draw over the owned field (`tracker`).
    tracker: Option<crate::tracker::Tracker>,
}
impl GameHud {
    pub fn new(font: Vec<u8>) -> Result<Self, String> {
        Ok(Self {
            hits: vec![],
            dialogue: None,
            journal_scroll: Default::default(),
            page: 0,
            pages: 1,
            skin: None,
            art: None,
            font: Face::from_bytes(font).map_err(|e| format!("Game UI font: {e}"))?,
            key: None,
            font_generation: crate::font::generation(),
            gauges: Gauges::default(),
            canvas: Canvas {
                width: 0,
                height: 0,
                pixels: vec![],
            },
            bounds: vec![],
            windows: vec![],
            visible: vec![],
            clipped: vec![],
            engine_windows: false,
            heights: (0, 0),
            hp_colours: HP_COLOURS,
            field_art: None,
            log_frame: Default::default(),
            parts: None,
            field: crate::field::FieldState::default(),
            retail: None,
            map_reserve: None,
            item_art: None,
            half_icons: Default::default(),
            layout: Default::default(),
            edit: None,
            placed: Vec::new(),
            layout_rects: Vec::new(),
            hotbar: None,
            macros: None,
            countdown: None,
            pet: None,
            enemy: None,
            tracker: None,
        })
    }
    /// re843: the player's HUD layout and, in edit mode, its overlay.
    pub fn set_layout(
        &mut self,
        layout: crate::placement::Layout,
        edit: Option<crate::placement::EditOverlay>,
    ) {
        self.layout = layout;
        self.edit = edit;
    }
    /// re843: where the owned field's elements were drawn (screen pixels).
    pub fn layout_rects(&self) -> &[crate::placement::LayoutRect] {
        &self.layout_rects
    }
    /// The owned `hpcol` colours (8-bit RGB, white, yellow, orange, red).
    pub fn set_hp_colours(&mut self, colours: [[u8; 3]; 4]) {
        self.hp_colours = colours;
        self.key = None;
    }
    /// The HP number colour for `hp` of `max`.
    pub(crate) fn hp_colour(&self, hp: u32, max: u32) -> [u8; 3] {
        self.hp_colours[hp_colour_index(hp_colour_percent(hp, max))]
    }
    pub fn set_window_skin(&mut self, skin: Option<std::sync::Arc<crate::skin::WindowSkin>>) {
        self.skin = skin;
        self.log_frame = Default::default();
        self.key = None;
    }
    /// Let the HP/MP/TP and target gauges ease toward new values over
    /// `dt` seconds; without calls they show the values at once.
    pub fn advance_gauges(&mut self, dt: f32) {
        self.gauges.animate = true;
        if dt.is_finite() {
            self.gauges.pending += dt.clamp(0., 0.5);
        }
    }
    pub fn set_ui_art(&mut self, art: Option<std::sync::Arc<crate::art::UiArt>>) {
        self.art = art;
        self.page = 0;
        self.pages = 1;
        self.key = None;
    }
    fn advance(&self, c: char, size: f32) -> f32 {
        self.ascii_art()
            .and_then(|a| a.advance(c, size))
            .unwrap_or_else(|| self.font.scaled(size).advance(c))
    }
    /// re841: `text` cut to `width` pixels at `size` with an ellipsis (the
    /// client's own '…' cell), or whole when it fits.
    pub(crate) fn fit_ellipsis(&self, text: &str, width: f32, size: f32) -> String {
        let w = |s: &str| s.chars().map(|c| self.advance(c, size)).sum::<f32>();
        if w(text) <= width {
            return text.to_string();
        }
        let dots = self.advance('…', size);
        let mut out = String::new();
        let mut used = 0.;
        for c in text.chars() {
            let a = self.advance(c, size);
            if used + a + dots > width {
                break;
            }
            used += a;
            out.push(c);
        }
        out.truncate(out.trim_end().len());
        out.push('…');
        out
    }
    /// re840: the authored ASCII cells, unless the owned font draws text.
    fn ascii_art(&self) -> Option<&crate::art::UiArt> {
        self.art.as_deref().filter(|_| self.font.takes_cell_art())
    }
    /// re821: the owned HUD drawn as the client draws it at a menu
    /// resolution below the window's: every record 1:1 in a UI viewport of
    /// the screen divided by the whole HUD scale `d` (at least 1), then the
    /// viewport stretched over the screen (the client's UI viewport,
    /// SPEC-hud §3; the stretch filter is engine policy: nearest at whole
    /// scales, bilinear otherwise). Hit and window rects are scaled with it.
    /// Returns `f`'s (top, bottom) heights in screen pixels and the whole
    /// scale used for engine reserves.
    fn owned_scaled(
        &mut self,
        screen: (u32, u32),
        d: f32,
        f: impl FnOnce(&mut Self, (u32, u32)) -> (u32, u32),
    ) -> ((u32, u32), u32) {
        let k = if d.is_finite() { d.max(1.) } else { 1. };
        // re837: the retail field's own menu resolution.
        let k = self
            .retail
            .map_or(k, |r| (f32::from(r.ui_percent) / 100.).max(1.));
        let ui = (
            ((screen.0 as f32 / k).round() as u32).max(crate::field::DESIGN.0 as u32),
            ((screen.1 as f32 / k).round() as u32).max(crate::field::DESIGN.1 as u32),
        );
        if ui.0 >= screen.0 || ui.1 >= screen.1 {
            let placed = self.placed.len();
            let heights = f(self, screen);
            self.place_rects(placed, (1., 1.));
            return (heights, 1);
        }
        let (sx, sy) = (screen.0 as f32 / ui.0 as f32, screen.1 as f32 / ui.1 as f32);
        let full = std::mem::replace(
            &mut self.canvas,
            Canvas {
                width: ui.0,
                height: ui.1,
                pixels: vec![0; ui.0 as usize * ui.1 as usize * 4],
            },
        );
        let (hits, bounds) = (self.hits.len(), self.bounds.len());
        let placed = self.placed.len();
        // re892: the engine font's glyphs are drawn after the stretch at
        // the screen's own size (sharp), not stretched with the viewport.
        crate::field::defer_text();
        let heights = f(self, ui);
        self.place_rects(placed, (sx, sy));
        let small = std::mem::replace(&mut self.canvas, full);
        crate::layout::stretch(&small, &mut self.canvas);
        crate::field::draw_deferred(&small, &mut self.canvas);
        let grow = |r: &mut Rect| {
            let x0 = (r.x as f32 * sx).floor() as u32;
            let y0 = (r.y as f32 * sy).floor() as u32;
            let x1 = (((r.x + r.w) as f32 * sx).ceil() as u32).min(screen.0);
            let y1 = (((r.y + r.h) as f32 * sy).ceil() as u32).min(screen.1);
            *r = Rect {
                x: x0.min(screen.0),
                y: y0.min(screen.1),
                w: x1.saturating_sub(x0),
                h: y1.saturating_sub(y0),
            };
        };
        self.hits[hits..].iter_mut().for_each(|(r, _)| grow(r));
        self.bounds[bounds..].iter_mut().for_each(grow);
        let scale = |v: u32, s: f32| ((v as f32 * s).round() as u32).min(screen.1);
        (
            (scale(heights.0, sy), scale(heights.1, sy)),
            sy.round().max(1.) as u32,
        )
    }
    /// re844: an engine window for `m`'s modal painted by `f` where the
    /// player's layout puts it (screen pixels, `d` per Classic unit).
    fn modal_window(&mut self, m: &Model, screen: (u32, u32), d: f32, f: impl FnOnce(&mut Self)) {
        let element = m
            .modal
            .as_ref()
            .and_then(Window::of_modal)
            .map(Element::ClassicWindow);
        self.with_parts(d, |hud| hud.window_at(element, screen, d, false, f));
    }
    /// re844: paint a window through `f`: in place when the layout leaves
    /// it there (the same pixels as before), else on a layer composited
    /// where its placement puts it, its bounds, window rects and pointer
    /// targets moved alike. The window's rect is the union of the bounds
    /// `f` records; `screen` and `unit` (pixels per Classic unit) are in
    /// the space `f` paints in (`ui`: the owned UI viewport, whose rects
    /// are noted for [`Self::place_rects`]).
    pub(crate) fn window_at<T>(
        &mut self,
        element: Option<Element>,
        screen: (u32, u32),
        unit: f32,
        ui: bool,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let Some(element) = element else {
            return f(self);
        };
        let (b, w, h) = (self.bounds.len(), self.windows.len(), self.hits.len());
        let Some(place) = self.layout.get(element).copied() else {
            let out = f(self);
            if let Some(r) = union_rects(&self.bounds[b..]) {
                self.note_window(element, (r.0, r.1, r.2 - r.0, r.3 - r.1), unit, ui);
            }
            return out;
        };
        let blank = Canvas {
            width: self.canvas.width,
            height: self.canvas.height,
            pixels: vec![0; self.canvas.pixels.len()],
        };
        let full = std::mem::replace(&mut self.canvas, blank);
        let noted = crate::field::deferred_len();
        let out = f(self);
        let layer = std::mem::replace(&mut self.canvas, full);
        let Some(own) = union_rects(&self.bounds[b..]) else {
            let all = (0, 0, layer.width as i32, layer.height as i32);
            crate::placement::composite(&mut self.canvas, &layer, all, (0, 0));
            crate::field::defer_moved(noted, (0, 0), &self.canvas);
            return out;
        };
        let u = unit.max(0.01);
        let size = ((own.2 - own.0) as f32, (own.3 - own.1) as f32);
        let at = place.resolve(
            (size.0 / u, size.1 / u),
            (screen.0 as f32 / u, screen.1 as f32 / u),
        );
        let offset = (
            (at.0 * u).round() as i32 - own.0,
            (at.1 * u).round() as i32 - own.1,
        );
        // The layer holds only the window: all of it moves.
        let all = (0, 0, layer.width as i32, layer.height as i32);
        crate::placement::composite(&mut self.canvas, &layer, all, offset);
        crate::field::defer_moved(noted, offset, &self.canvas);
        let shift = |r: &mut Rect| {
            r.x = (r.x as i32 + offset.0).max(0) as u32;
            r.y = (r.y as i32 + offset.1).max(0) as u32;
        };
        self.bounds[b..].iter_mut().for_each(shift);
        self.windows[w..].iter_mut().for_each(shift);
        self.hits[h..].iter_mut().for_each(|x| shift(&mut x.0));
        let moved = (
            own.0 + offset.0,
            own.1 + offset.1,
            own.2 - own.0,
            own.3 - own.1,
        );
        self.note_window(element, moved, unit, ui);
        out
    }
    /// re844: where a window was drawn, for the layout editor.
    fn note_window(&mut self, element: Element, r: (i32, i32, i32, i32), unit: f32, ui: bool) {
        if ui {
            if !self.placed.iter().any(|p| p.0 == element) {
                self.placed.push((element, r));
            }
        } else if !self.layout_rects.iter().any(|p| p.element == element) {
            self.layout_rects.push(crate::placement::LayoutRect {
                element,
                rect: (r.0 as f32, r.1 as f32, r.2 as f32, r.3 as f32),
                unit,
            });
        }
    }
    /// re844: edit mode after the frame: the windows' outlines (screen
    /// pixels; the owned field's elements were outlined with it) and the
    /// help window.
    fn edit_windows(&mut self, screen: (u32, u32), d: f32) {
        let Some(edit) = self.edit.clone() else {
            return;
        };
        let rects: Vec<_> = self
            .layout_rects
            .iter()
            .filter(|r| r.element.window().is_some())
            .copied()
            .collect();
        for r in rects {
            let selected = edit.selected == Some(r.element);
            let colour = if selected {
                crate::placement::SELECTED
            } else {
                crate::placement::OUTLINE
            };
            let px = (
                r.rect.0.round() as i32,
                r.rect.1.round() as i32,
                r.rect.2.round() as i32,
                r.rect.3.round() as i32,
            );
            let width = ((if selected { 2. } else { 1. }) * r.unit).round().max(1.) as i32;
            crate::placement::outline(&mut self.canvas, px, colour, width);
            let label = r.element.label();
            let size = 13. * d;
            let tw = label.chars().map(|c| self.advance(c, size)).sum::<f32>() + 8. * d;
            let th = (18. * d).round() as i32;
            let ly = if px.1 >= th { px.1 - th } else { px.1 + 1 };
            let tag = (px.0.max(0), ly, tw.ceil() as i32, th);
            crate::placement::outline(&mut self.canvas, tag, [0, 0, 0, 200], th);
            let tag_rect = Rect {
                x: (tag.0 as f32 + 4. * d) as u32,
                y: (tag.1 as f32 + d) as u32,
                w: tw.ceil() as u32,
                h: th as u32,
            };
            let rgb = if selected {
                [255, 214, 96]
            } else {
                [235, 239, 251]
            };
            self.text(label, tag_rect, size, rgb, 1);
        }
        self.edit_banner(screen, d);
    }
    /// re843: edit mode's help window, top centre in screen pixels.
    fn edit_banner(&mut self, screen: (u32, u32), d: f32) {
        let Some(edit) = self.edit.clone() else {
            return;
        };
        let w = (screen.0 as f32 / d - 32.).min(620.);
        let x = (screen.0 as f32 / d - w) / 2.;
        let r = rect(x, 8., w, 96., d, screen);
        self.frame(r, d);
        let title = match edit.selected {
            Some(e) => format!("HUD layout: {}", e.label()),
            None => "HUD layout".into(),
        };
        self.text(
            &title,
            rect(x + 14., 14., w - 28., 22., d, screen),
            15. * d,
            [236, 216, 149],
            1,
        );
        let line = edit.status.as_deref().unwrap_or(&edit.help).to_owned();
        self.text(
            &line,
            rect(x + 14., 36., w - 28., 64., d, screen),
            12. * d,
            [235, 239, 251],
            4,
        );
        self.visible.push(title);
        self.visible.push(line);
    }
    /// re843: the elements placed since `from` (UI viewport pixels) as
    /// screen rects at `scale` screen pixels per UI pixel.
    fn place_rects(&mut self, from: usize, scale: (f32, f32)) {
        for &(element, r) in &self.placed[from..] {
            self.layout_rects.push(crate::placement::LayoutRect {
                element,
                rect: (
                    r.0 as f32 * scale.0,
                    r.1 as f32 * scale.1,
                    r.2 as f32 * scale.0,
                    r.3 as f32 * scale.1,
                ),
                unit: scale.0,
            });
        }
    }
    fn frame(&mut self, r: Rect, dpi: f32) {
        // A retail window has no inset panels: its rows sit on the frame.
        if self.parts.is_some() && self.windows.iter().any(|w| w.encloses(r)) {
            return;
        }
        if let Some(skin) = self.skin.clone() {
            // re821: a frame inside a window already painted is one of its
            // rows or panels: an inset, not a second window.
            if self.windows.iter().any(|w| w.encloses(r)) {
                skin.paint_inset(&mut self.canvas, r, dpi);
            } else {
                skin.paint(&mut self.canvas, r, dpi);
                self.windows.push(r);
            }
        } else {
            paint_frame(&mut self.canvas, r);
        }
    }
    pub fn canvas(&self) -> &Canvas {
        &self.canvas
    }
    pub fn covers(&self, p: (f32, f32)) -> bool {
        self.bounds.iter().any(|r| r.contains(p))
    }
    pub fn panel_heights(&self) -> (u32, u32) {
        self.heights
    }
    /// The bottom band the local map must keep clear.
    pub fn map_bottom(&self) -> u32 {
        self.map_reserve.unwrap_or(self.heights.1)
    }
    /// re841: the engine windows' scale: the display scale, and with the
    /// retail field at least its whole-factor menu resolution (2560x1440
    /// draws them at 2x, as the owned HUD).
    pub(crate) fn window_scale(&self, screen: (u32, u32), dpi: f32) -> f32 {
        let d = scale(screen, dpi);
        self.retail
            .map_or(d, |r| d.max(f32::from(r.ui_percent) / 100.))
    }
    /// re841: the texts that did not fit their boxes in the last paint.
    pub fn clipped_texts(&self) -> &[String] {
        &self.clipped
    }
    pub fn visible_lines(&self) -> &[String] {
        &self.visible
    }
    /// re841: a text's clipping is recorded ([`Self::clipped_texts`]) and
    /// logged at debug level.
    fn clip(&mut self, text: &str, r: Rect) {
        log::debug!("re841: text clipped in its {}x{} box: {text:?}", r.w, r.h);
        self.clipped.push(text.to_string());
    }
    fn text(&mut self, text: &str, r: Rect, size: f32, color: [u8; 3], rows: usize) {
        let step = self.line_step(size);
        self.text_step(text, r, size, color, rows, step)
    }
    /// re910: the row step of wrapped text at `size`: 1.25 of the line the
    /// face really draws. The client's text face never draws under 1:1 (a
    /// 12 or 13 px request draws its 16 px line), so 1.3 of the requested
    /// size (1.3 x 12 = 15.6 px) left the rows of a help paragraph nearly
    /// touching.
    pub(crate) fn line_step(&self, size: f32) -> f32 {
        let s = self.font.scaled(size);
        1.25 * size.max(s.ascent() - s.descent())
    }
    /// [`Self::text`] with its own row step (pixels).
    fn text_step(
        &mut self,
        text: &str,
        r: Rect,
        size: f32,
        color: [u8; 3],
        rows: usize,
        step: f32,
    ) {
        if let Some((art, unit)) = self.parts.clone() {
            self.parts_text(&art, unit, text, r, color, rows, step);
            return;
        }
        let face = self.font.clone();
        let font = face.scaled(size);
        let art = self.art.clone();
        let art = art.as_deref().filter(|_| face.takes_cell_art());
        let advance = |c| {
            art.and_then(|a| a.advance(c, size))
                .unwrap_or_else(|| font.advance(c))
        };
        let lines = wrap_text(text, r.w as f32, advance);
        if lines.len() > rows {
            self.clip(text, r);
        }
        // re841: in-string colour codes switch the colour for the rest of
        // the text (across its wrapped rows); 1E 01 returns to `color`.
        let mut ink = color;
        for (row, line) in lines.iter().take(rows).enumerate() {
            let baseline = r.y as f32 + font.ascent() + row as f32 * step;
            if baseline + font.descent().abs() > (r.y + r.h) as f32 {
                self.clip(text, r);
                break;
            }
            self.visible.push(line.clone());
            let mut x = r.x as f32;
            let mut previous = None;
            for c in line.chars() {
                if let Some(code) = crate::font::code_colour(c) {
                    ink = code.unwrap_or(color);
                    continue;
                }
                let color = ink;
                if let Some(art) = art.filter(|a| a.glyph(c).is_some()) {
                    art.paint_glyph(
                        &mut self.canvas,
                        c,
                        (x, r.y as f32 + size * 14. / 16. + row as f32 * step),
                        size,
                        color,
                        r,
                    );
                    x += advance(c);
                    previous = None;
                    continue;
                }
                x += font.kern(previous, c);
                // re894: in a stretched viewport the glyph is noted and
                // drawn after the stretch at the screen's size.
                let clip = (
                    r.x as i32,
                    r.y as i32,
                    (r.x + r.w).min(self.canvas.width) as i32,
                    (r.y + r.h).min(self.canvas.height) as i32,
                );
                let noted = crate::field::defer_face_glyph(
                    &self.canvas,
                    &face,
                    c,
                    (x, baseline),
                    size,
                    color,
                    clip,
                );
                if !noted {
                    font.draw(c, x, baseline, |px, py, coverage, ink| {
                        if px >= r.x as i32
                            && py >= r.y as i32
                            && px < (r.x + r.w).min(self.canvas.width) as i32
                            && py < (r.y + r.h).min(self.canvas.height) as i32
                        {
                            let i = (py as usize * self.canvas.width as usize + px as usize) * 4;
                            blend(&mut self.canvas.pixels[i..i + 4], ink.on(color), coverage);
                        }
                    });
                }
                x += font.advance(c);
                previous = Some(c);
            }
        }
    }
    pub fn update(&mut self, model: Model, screen: (u32, u32), dpi: f32) -> Option<&Canvas> {
        if screen.0 == 0 || screen.1 == 0 {
            self.hits.clear();
            self.bounds.clear();
            self.visible.clear();
            self.clipped.clear();
            self.heights = (0, 0);
            self.key = None;
            return None;
        }
        let d = self.window_scale(screen, dpi);
        let shown = self.gauges.update(
            [
                percent(model.hp.0.into(), model.hp.1.into()),
                percent(model.mp.0.into(), model.mp.1.into()),
                percent(model.tp.into(), 3000),
                model
                    .target
                    .as_ref()
                    .and_then(|t| t.hp)
                    .map_or(0, |(v, m)| percent(v.into(), m.into())),
            ],
            model.target.as_ref().map(|t| t.name.as_str()),
        );
        let key = (
            model,
            screen,
            d.to_bits(),
            shown,
            self.field.clone(),
            self.retail,
            self.layout.clone(),
            self.edit.clone(),
            self.hotbar.clone(),
            self.macros.clone(),
            self.countdown.clone(),
            (self.pet.clone(), self.enemy.clone(), self.tracker.clone()),
        );
        if self.key.as_ref() == Some(&key) && self.font_generation == crate::font::generation() {
            return None;
        }
        self.canvas = Canvas {
            width: screen.0,
            height: screen.1,
            pixels: vec![0; screen.0 as usize * screen.1 as usize * 4],
        };
        self.bounds.clear();
        self.windows.clear();
        self.hits.clear();
        self.visible.clear();
        self.placed.clear();
        self.layout_rects.clear();
        self.clipped.clear();
        self.paint_frame(&key, screen, d);
        // re844: edit mode outlines the windows and shows its help.
        self.edit_windows(screen, d);
        self.key = Some(key);
        self.font_generation = crate::font::generation();
        Some(&self.canvas)
    }
    /// One frame of the game windows (`key` holds the model and the
    /// gauges shown).
    fn paint_frame(&mut self, key: &WindowKey, screen: (u32, u32), d: f32) {
        let m = &key.0;
        if matches!(m.modal, Some(Modal::Passage { .. })) && !self.retail_modal(m) {
            self.with_parts(d, |hud| hud.passage(m, screen, d));
            return;
        }
        if matches!(m.modal, Some(Modal::Warp { .. })) && !self.retail_modal(m) {
            self.with_parts(d, |hud| hud.warp(m, screen, d));
            return;
        }
        if matches!(m.modal, Some(Modal::Synthesis { .. })) {
            // Over the owned HUD, as the retail windows: its log says what
            // each synthesis gave.
            if !self.engine_windows && self.field_art.is_some() {
                let shown = key.3;
                let (heights, k) =
                    self.owned_scaled(screen, d, |hud, ui| hud.owned_field(m, ui, shown));
                self.heights = heights;
                self.map_reserve = Some((field::MAP_RESERVE * k).min(screen.1));
            }
            self.with_parts(d * 0.85, |hud| hud.synthesis(m, screen, d));
            return;
        }
        if matches!(m.modal, Some(Modal::Fishing { .. })) {
            self.with_parts(d, |hud| hud.fishing(m, screen, d));
            return;
        }
        if matches!(m.modal, Some(Modal::AreaLoading { .. })) {
            self.with_parts(d, |hud| hud.area_loading(m, screen, d));
            return;
        }
        if matches!(m.modal, Some(Modal::Travel { .. })) && !self.retail_modal(m) {
            self.with_parts(d, |hud| hud.travel(m, screen, d));
            return;
        }
        // The retail windows over the owned HUD: shop, storage, equipment
        // help, journal (the Auction House keeps the engine window: retail
        // draws it on its own `auc*` records).
        if self.retail_modal(m) {
            let shown = key.3;
            let (heights, k) = self.owned_scaled(screen, d, |hud, ui| {
                let heights = hud.owned_field(m, ui, shown);
                hud.retail_window_for(m, ui);
                heights
            });
            self.heights = heights;
            self.map_reserve = Some((field::MAP_RESERVE * k).min(screen.1));
            return;
        }
        if self.field.actions.is_none()
            && matches!(
                m.modal,
                Some(
                    Modal::Config { .. }
                        | Modal::Settings { .. }
                        | Modal::ReturnTitle { .. }
                        | Modal::Emotes { .. }
                        | Modal::Career { .. }
                        | Modal::Abilities { .. }
                        | Modal::PartyAbilities { .. }
                        | Modal::WeaponSkills { .. }
                        | Modal::Skillchains { .. }
                        | Modal::MaatTrials { .. }
                        | Modal::Skills { .. }
                        | Modal::Pause { .. }
                        | Modal::HollaRetreat { .. }
                        | Modal::Journal { .. }
                        | Modal::Party { .. }
                )
            )
        {
            self.modal_window(m, screen, d, |h| h.menu_panel(m, screen, d));
            return;
        }
        if matches!(m.modal, Some(Modal::QuestLog(_))) {
            self.modal_window(m, screen, d, |h| h.quest_log_panel(m, screen, d));
            return;
        }
        if matches!(m.modal, Some(Modal::Shop { .. })) {
            self.modal_window(m, screen, d, |h| h.shop(m, screen, d));
            return;
        }
        if matches!(m.modal, Some(Modal::Storage { .. })) {
            self.modal_window(m, screen, d, |h| h.storage(m, screen, d));
            return;
        }
        // re732: the owned item and equipment windows over the owned HUD.
        if self.owned_items_ready()
            && matches!(m.modal, Some(Modal::Items { .. } | Modal::Equipment { .. }))
        {
            let shown = key.3;
            let (heights, k) = self.owned_scaled(screen, d, |hud, ui| {
                let heights = hud.owned_field(m, ui, shown);
                // re844: the item windows where the player moved them (UI
                // viewport pixels are the Classic units here).
                let window = m.modal.as_ref().and_then(Window::of_modal);
                let element = window.map(Element::ClassicWindow);
                hud.window_at(element, ui, 1., true, |h| h.owned_items(ui));
                hud.owned_items_help(ui);
                heights
            });
            self.heights = heights;
            self.map_reserve = Some((field::MAP_RESERVE * k).min(screen.1));
            return;
        }
        if matches!(m.modal, Some(Modal::Items { .. })) {
            self.modal_window(m, screen, d, |h| h.items(m, screen, d));
            return;
        }
        if matches!(m.modal, Some(Modal::Equipment { .. })) {
            self.modal_window(m, screen, d, |h| h.equipment(m, screen, d));
            return;
        }
        if matches!(m.modal, Some(Modal::EquipmentHelp { .. })) {
            self.modal_window(m, screen, d, |h| h.equipment_help(m, screen, d));
            return;
        }
        if matches!(m.modal, Some(Modal::Inventory { .. })) {
            self.modal_window(m, screen, d, |h| h.inventory(m, screen, d));
            return;
        }
        // NPC talk on the client's event message window.
        if self.retail_dialogue_ready(m) {
            let shown = key.3;
            let (heights, k) =
                self.owned_scaled(screen, d, |hud, ui| hud.retail_dialogue(m, ui, shown));
            self.heights = heights;
            self.map_reserve = Some((field::MAP_RESERVE * k).min(screen.1));
            return;
        }
        if self.field_art.is_some() {
            let shown = key.3;
            let (heights, k) =
                self.owned_scaled(screen, d, |hud, ui| hud.owned_field(m, ui, shown));
            self.heights = heights;
            // The local map clears everything from the target window down
            // (the owned windows below the map on the right edge).
            self.map_reserve = Some((field::MAP_RESERVE * k).min(screen.1));
        } else {
            self.map_reserve = None;
            let player = rect(12., 12., 288., 154., d, screen);
            let objective = rect(12., 178., 288., 110., d, screen);
            let chat_height = 124.;
            let chat_y = screen.1 as f32 / d - chat_height - 12.;
            let chat = rect(
                12.,
                chat_y,
                (screen.0 as f32 / d - 24.).min(620.),
                chat_height,
                d,
                screen,
            );
            self.bounds.extend([player, objective]);
            for r in [player, objective] {
                self.frame(r, d);
            }
            if !matches!(m.modal, Some(Modal::Dialogue { .. })) {
                self.bounds.push(chat);
                self.frame(chat, d);
            }
            let white = [235, 239, 251];
            let muted = [168, 185, 214];
            let gold = [236, 216, 149];
            self.text(
                &m.name,
                rect(
                    24.,
                    21.,
                    if m.gil.is_some() { 150. } else { 260. },
                    25.,
                    d,
                    screen,
                ),
                18. * d,
                white,
                1,
            );
            if let Some(gil) = m.gil {
                self.text(
                    &format!("{gil} gil"),
                    rect(185., 24., 101., 20., d, screen),
                    12. * d,
                    gold,
                    1,
                );
            }
            self.text(
                &m.job,
                rect(24., 45., 260., 20., d, screen),
                13. * d,
                gold,
                1,
            );
            for (row, (label, value, max, color)) in [
                ("HP", u32::from(m.hp.0), u32::from(m.hp.1), [63, 184, 107]),
                ("MP", u32::from(m.mp.0), u32::from(m.mp.1), [111, 140, 232]),
                ("TP", u32::from(m.tp), 3000, [223, 183, 70]),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 69. + row as f32 * 22.;
                self.text(label, rect(24., y, 28., 20., d, screen), 13. * d, muted, 1);
                bar(
                    &mut self.canvas,
                    rect(55., y + 4., 141., 10., d, screen),
                    value,
                    max,
                    key.3[row],
                    color,
                );
                self.text(
                    &format!("{value}/{max}"),
                    rect(204., y, 83., 20., d, screen),
                    13. * d,
                    if row == 0 {
                        self.hp_colour(value, max)
                    } else {
                        white
                    },
                    1,
                );
            }
            self.text(
                &m.status,
                rect(24., 137., 182., 21., d, screen),
                12. * d,
                muted,
                1,
            );
            if let Some((xp, next)) = m.exp {
                self.text(
                    &format!("EXP {xp}/{next}"),
                    rect(206., 137., 80., 21., d, screen),
                    11. * d,
                    gold,
                    1,
                );
            }
            self.text(
                "OBJECTIVE",
                rect(24., 188., 260., 21., d, screen),
                13. * d,
                gold,
                1,
            );
            self.text(
                &m.objective,
                rect(24., 210., 260., 55., d, screen),
                14. * d,
                white,
                3,
            );
            self.text(
                &m.objective_detail,
                rect(24., 266., 260., 18., d, screen),
                11. * d,
                muted,
                1,
            );
            if let Some(target) = &m.target {
                let x = (screen.0 as f32 / d / 2. - 140.)
                    .max(312.)
                    .min(screen.0 as f32 / d - 292.);
                let r = rect(x, 12., 280., 92., d, screen);
                self.bounds.push(r);
                self.frame(r, d);
                self.text(
                    &target.name,
                    rect(x + 12., 22., 256., 24., d, screen),
                    17. * d,
                    if target.hostile {
                        [244, 172, 154]
                    } else {
                        white
                    },
                    1,
                );
                self.text(
                    &target.detail,
                    rect(x + 12., 48., 256., 20., d, screen),
                    13. * d,
                    muted,
                    1,
                );
                if let Some((hp, max)) = target.hp {
                    bar(
                        &mut self.canvas,
                        rect(x + 12., 78., 180., 10., d, screen),
                        u32::from(hp),
                        u32::from(max),
                        key.3[3],
                        [191, 77, 73],
                    );
                    self.text(
                        &format!("{hp}/{max}"),
                        rect(x + 200., 73., 68., 22., d, screen),
                        13. * d,
                        self.hp_colour(hp.into(), max.into()),
                        1,
                    );
                }
            }
            if let Some(message) = m.message.as_ref().filter(|_| m.modal.is_none()) {
                let x = (screen.0 as f32 / d / 2. - 140.)
                    .max(312.)
                    .min(screen.0 as f32 / d - 292.);
                let r = rect(x, 116., 280., 82., d, screen);
                self.bounds.push(r);
                self.frame(r, d);
                self.text(
                    message,
                    rect(x + 12., 126., 256., 65., d, screen),
                    14. * d,
                    white,
                    3,
                );
            }
            for (row, line) in m
                .chat
                .iter()
                .take(4)
                .filter(|_| m.modal.is_none())
                .enumerate()
            {
                self.text(
                    line,
                    rect(
                        24.,
                        chat_y + 10. + row as f32 * 25.,
                        chat.w as f32 / d - 24.,
                        24.,
                        d,
                        screen,
                    ),
                    14. * d,
                    if row == 0 { gold } else { white },
                    1,
                );
            }
            self.heights = (
                objective.y + objective.h + ((12. * d).round() as u32),
                chat.h + ((24. * d).round() as u32),
            );
        }
        if let Some(Modal::Dialogue {
            actor,
            speaker,
            body,
            reward,
            supplies,
            trade,
            battlefield,
            trial,
            transport,
        }) = &m.modal
        {
            let element = Some(Element::ClassicWindow(Window::Dialogue));
            self.window_at(element, screen, d, false, |h| {
                h.dialogue_panel(
                    (*actor, speaker, body),
                    panels::DialogueOffers {
                        reward: reward.as_ref(),
                        supplies: supplies.as_ref(),
                        trade: trade.as_ref(),
                        battlefield: battlefield.as_ref(),
                        trial: trial.as_ref(),
                        transport: transport.as_ref(),
                    },
                    screen,
                    d,
                )
            });
        } else {
            self.dialogue = None;
            self.page = 0;
            self.pages = 1;
        }
    }
}

mod storage;
mod talk;

#[cfg(test)]
mod gauge_tests {
    use super::*;

    #[test]
    fn hp_numbers_change_at_three_quarters_half_and_one_quarter() {
        for (p, i) in [
            (0, 3),
            (25, 3),
            (26, 2),
            (50, 2),
            (51, 1),
            (75, 1),
            (76, 0),
            (100, 0),
        ] {
            assert_eq!(hp_colour_index(p), i, "{p}%");
        }
        // Anything above the step keeps the better colour: 127 of 168 is
        // 75.6 %, 126 exactly three quarters.
        for (hp, i) in [
            (168, 0),
            (127, 0),
            (126, 1),
            (85, 1),
            (84, 2),
            (43, 2),
            (42, 3),
            (0, 3),
        ] {
            assert_eq!(hp_colour_index(hp_colour_percent(hp, 168)), i, "{hp}/168");
        }
        let hud = GameHud::new(Vec::new());
        assert!(hud.is_err(), "no font, no HUD");
    }

    #[test]
    fn gauges_ease_by_fifteen_percent_snap_within_six_and_trail() {
        assert_eq!(gauge_step(100, 0), 85);
        assert_eq!(gauge_step(10, 4), 4, "a gap of 6 snaps");
        assert_eq!(gauge_step(11, 4), 10);
        let mut g = Gauges::default();
        assert_eq!(g.update([100, 0, 0, 0], None)[0], 100);
        assert_eq!(g.update([40, 0, 0, 0], None)[0], 40, "no clock: immediate");
        g.animate = true;
        g.pending = 1. / 60.;
        assert_eq!(g.update([0, 0, 0, 0], None)[0], 34);
        g.pending = 0.5;
        assert_eq!(g.update([0, 0, 0, 0], None)[0], 0, "30 steps settle it");
        g.pending = 1. / 60.;
        assert_eq!(g.update([0, 0, 0, 80], Some("Rabbit"))[3], 80, "new target");
        let mut c = Canvas {
            width: 10,
            height: 1,
            pixels: vec![0; 40],
        };
        let r = Rect {
            x: 0,
            y: 0,
            w: 10,
            h: 1,
        };
        bar(&mut c, r, 3, 10, 70, [200, 100, 0]);
        assert_eq!(&c.pixels[..4], &[200, 100, 0, 245]);
        assert_eq!(&c.pixels[16..20], &[78, 46, 18, 245], "trail");
        assert_eq!(&c.pixels[36..40], &[6, 14, 29, 245]);
        bar(&mut c, r, 0, 10, 0, [200, 100, 0]);
        assert_eq!(&c.pixels[..4], &[2, 5, 10, 245], "the empty gauge dims");
    }
}
