//! Front end S4f: offscreen captures of the owned field HUD (`FFXI_UI_HUD`)
//! over a flat backdrop, for review. Private outputs only.
//!
//! `capture_hud <hud-cache> <exclusive-output-dir> [WxH ...]`
//! Optional `FFXI_UI_ART` and `FFXI_UI_SKIN` use the normal owned menu
//! glyphs, pointer and window textures for production modal captures;
//! `FFXI_HUD_DPI` sets the HUD scale (default 1).
//! `FFXI_UI_ITEMS` adds the owned item names and icons;
//! `FFXI_CAPTURE_ONLY=a,b` keeps only the captures whose names start so.
//! `FFXI_CAPTURE_HOTBAR=1` adds a sample Classic hotbar over the retail field.
//! `FFXI_CAPTURE_PET=1` adds a sample pet gauge (a summoned avatar; `luopan`:
//! a Geomancer's luopan) over the field.
//! `FFXI_CAPTURE_TRACKER=1` adds a sample quest tracker over the field.
//! `FFXI_CAPTURE_MACROS=ctrl` (or `alt`) adds a sample macro palette of that
//! row over the retail field.
//! `FFXI_CAPTURE_COUNTDOWN=<seconds>` adds a sample battlefield countdown
//! with that time left over the retail field (`<seconds>:<tenth>` sets the
//! warning's pulse phase).
use std::path::Path;
use ui::field::{
    ActionList, ActionRow, EventWindow, FieldState, JobLevel, Member, MenuKind, MenuView, Status,
};
use ui::game::{Hit, Modal, Model, ServiceChoice, Target};

/// A sample pet gauge: a summoned avatar, or a luopan (no TP).
fn sample_pet(luopan: bool) -> ui::pet::PetGauge {
    if luopan {
        return ui::pet::PetGauge {
            name: "Luopan".into(),
            hp: (900, 1650),
            mp: (0, 0),
            tp: None,
        };
    }
    ui::pet::PetGauge {
        name: "Carbuncle".into(),
        hp: (310, 520),
        mp: (36, 50),
        tp: Some(1240),
    }
}

fn font() -> Result<Vec<u8>, String> {
    // re840: the owned font cache when `FFXI_UI_GAME_FONT` names one.
    if let Some(bytes) = viewer::game_font::from_env() {
        return Ok(bytes);
    }
    if let Some(p) = std::env::var_os("FFXI_UI_FONT") {
        return std::fs::read(p).map_err(|e| e.to_string());
    }
    std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf").map_err(|e| e.to_string())
}

fn model(target: bool) -> Model {
    Model {
        gil: Some(1234),
        modal: None,
        name: "Traveler".into(),
        job: "Warrior  Lv 12".into(),
        hp: (88, 240),
        mp: (31, 40),
        tp: 1450,
        exp: Some((300, 2200)),
        status: "Auto-attack   C Stop".into(),
        message: Some("The Mad Sheep takes 12 points of damage.".into()),
        target: target.then(|| Target {
            name: "Mad Sheep".into(),
            distance: "4.4'".into(),
            detail: "Easy prey".into(),
            hp: Some((30, 100)),
            hostile: true,
            notorious: false,
            note: String::new(),
        }),
        objective: "Defeat three Mad Sheep in West Ronfaure.".into(),
        objective_detail: "1/3 defeated".into(),
        chat: vec![],
    }
}

fn state(menu: Option<MenuView>, full: bool) -> FieldState {
    FieldState {
        party: vec![
            Member {
                name: "Traveler".into(),
                job: Some(JobLevel { job: 1, level: 12 }),
                sub: Some(JobLevel { job: 6, level: 6 }),
                hp: (88, 240),
                mp: (31, 40),
                tp: 1450,
                statuses: Vec::new(),
            },
            Member {
                name: "Curilla".into(),
                job: Some(JobLevel { job: 7, level: 20 }),
                sub: None,
                hp: (300, 310),
                mp: (60, 80),
                tp: 300,
                statuses: vec![2, 11],
            },
            Member {
                name: "Trion the Brave".into(),
                job: Some(JobLevel { job: 7, level: 75 }),
                sub: Some(JobLevel { job: 1, level: 37 }),
                hp: (1834, 2200),
                mp: (412, 600),
                tp: 2300,
                statuses: Vec::new(),
            },
        ],
        statuses: [
            (40, Some(1700)),
            (41, Some(1500)),
            (33, Some(12)),
            (3, Some(45)),
            (2, None),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (id, seconds))| Status {
            id,
            seconds,
            faded: i == 2,
            mark: String::new(),
        })
        .collect(),
        cast: Some(("Cure".into(), 600)),
        // re841: the last lines carry the client's text codes: a 1F
        // message colour, a 1E highlight and the auto-translate brackets.
        log: (1..=8)
            .map(|i| format!("Log line {i}: Traveler hits the Mad Sheep for {i} points of damage."))
            .chain([
                "\u{E215}Traveler casts Cure. Traveler recovers 30 HP.".to_string(),
                "To store an item, \u{E105}trade\u{E101} it to me.".to_string(),
                "(Traveler) \u{E027}Hello!\u{E028} \u{E027}Let's fight!\u{E028}".to_string(),
                "\u{E21F}Fire res. \u{E01F}+5  Ice \u{E020}+5  Dark \u{E026}-3".to_string(),
            ])
            .collect(),
        full_log: full,
        menu,
        event: None,
        actions: None,
        items: None,
    }
}

/// re821: a bag of engine-labelled rows for the owned item windows.
fn item_view(screen: ui::field::ItemScreen) -> ui::field::ItemView {
    let rows = [
        ("Potion", 12),
        ("Ether", 3),
        ("Bronze Sword", 1),
        ("Leather Vest", 1),
        ("Meat Jerky", 7),
        ("Distilled Water", 24),
        ("Flint Stone", 5),
        ("Arrowwood Log", 2),
        ("Silk Thread", 1),
        ("Fire Crystal", 18),
        ("Ice Crystal", 4),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (label, count))| ui::field::ItemRow {
        item: None,
        label: label.into(),
        count,
        equipped: i == 2,
        dim: i == 8,
        choose: Hit::ChooseItem(i as u32),
    })
    .collect();
    ui::field::ItemView {
        screen,
        bag: "Inventory".into(),
        used: 11,
        capacity: 30,
        rows,
        selected: 1,
        top: 0,
        stage: ui::field::ItemStage::Browse,
        info: Some(ui::field::ItemInfo {
            note: None,
            item: None,
            label: "Ether".into(),
            // re841: owned item text with element icons (version-2 items).
            lines: vec![
                "Restores 50 MP.".into(),
                "\u{E01F}+10 \u{E020}+10 \u{E021}+10 \u{E022}+10".into(),
                "\u{E023}+10 \u{E024}+10 \u{E025}+10 \u{E026}+10".into(),
            ],
        }),
        slots: (1..=16).map(|i| (None, Hit::ChooseItem(100 + i))).collect(),
        slot: 1,
        stats: (Some(31), Some(24)),
        sheet: Vec::new(),
        combat: Vec::new(),
        resists: Vec::new(),
        help: Some("Pick a made-up thing.".into()),
        notice: None,
        hotkeys: String::new(),
        frame: 2,
        focus_ticks: 0,
    }
}

/// The ability pages: job abilities, weapon skills, party abilities,
/// skillchains, Maat trials.
fn page_modal(which: u8) -> Modal {
    use ui::game::{
        AbilityChoice, MaatTrialChoice, ServiceChoice, SkillchainChoice, WeaponSkillChoice,
    };
    let names = [
        "Provoke",
        "Berserk",
        "Defender",
        "Warcry",
        "Aggressor",
        "Mighty Strikes",
        "Steal",
    ];
    match which {
        0 => Modal::Abilities {
            selected: 2,
            rows: names
                .iter()
                .enumerate()
                .map(|(i, n)| AbilityChoice {
                    id: i as u16 + 1,
                    label: (*n).into(),
                    details: vec![
                        "Raises defense, lowers attack.".into(),
                        "Recast 3:00".into(),
                    ],
                    blocker: (i == 1).then(|| "Recast is not ready".into()),
                    cancel_blocker: Some("Not active".into()),
                })
                .collect(),
        },
        1 | 2 => {
            let rows: Vec<WeaponSkillChoice> = ["Fast Blade", "Burning Blade", "Red Lotus Blade"]
                .iter()
                .enumerate()
                .map(|(i, n)| WeaponSkillChoice {
                    id: i as u16 + 1,
                    label: (*n).into(),
                    details: vec!["Two hits; damage varies with TP.".into()],
                    blocker: (i == 2).then(|| "Needs 1000 TP".into()),
                })
                .collect();
            if which == 1 {
                Modal::WeaponSkills {
                    selected: 1,
                    rows,
                    summary: "Weapon skills use TP.".into(),
                    adoption_blocker: None,
                }
            } else {
                Modal::PartyAbilities {
                    selected: 1,
                    member: Some(1),
                    enemy: None,
                    rows,
                    friends: vec![ServiceChoice {
                        id: 1,
                        label: "Companion One".into(),
                        blocker: None,
                    }],
                    summary: "Abilities aimed at an ally.".into(),
                    adoption_blocker: Some("Already adopted".into()),
                }
            }
        }
        3 => Modal::Skillchains {
            rows: ["Liquefaction", "Scission", "Detonation", "Fusion"]
                .iter()
                .enumerate()
                .map(|(i, n)| SkillchainChoice {
                    id: i as u8,
                    label: (*n).into(),
                    summary: "Fire damage after two weapon skills".into(),
                    discovered: i < 2,
                })
                .collect(),
            summary: "Chains found in play.".into(),
        },
        _ => Modal::MaatTrials {
            rows: ["Warrior", "Monk"]
                .iter()
                .enumerate()
                .map(|(i, n)| MaatTrialChoice {
                    id: i as u8,
                    label: (*n).into(),
                    gate: "Testimony 1/1".into(),
                    readiness: if i == 0 {
                        "Ready".into()
                    } else {
                        "Level 66 needed".into()
                    },
                    ready: i == 0,
                })
                .collect(),
            summary: "Maat's trials for the level cap.".into(),
        },
    }
}

/// A party of the player and two companions.
fn party_modal() -> Modal {
    Modal::Party {
        selected: 1,
        rows: [
            ("Adventurer", "WAR 12"),
            ("Companion One", "WHM 11"),
            ("Companion Two", "THF 12"),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (label, status))| ui::game::PartyRow {
            id: i as u8,
            label: label.into(),
            status: status.into(),
            hp: 180 - 30 * i as u16,
            hp_max: 200,
            mp: 40,
            mp_max: 60,
        })
        .collect(),
        order: 1,
        order_enabled: true,
        toggle_label: "Release".into(),
        toggle_blocker: None,
        recruit_blocker: Some("The party is full.".into()),
        medicine: Some(ui::game::MedicineSupply {
            label: "Potion".into(),
            cycle_enabled: true,
            held: 2,
            carried: 6,
            give_blocker: None,
            take_blocker: None,
        }),
        cleanse: None,
        equipment: Some(ui::game::PartyEquipment {
            enabled: false,
            note: "Trust equipment is fixed.".into(),
        }),
    }
}

/// The skills page.
fn skills_modal() -> Modal {
    Modal::Skills {
        page: 0,
        family_blocker: None,
        blade_blocker: None,
        defense_blocker: None,
        ranged_blocker: Some("No ranged weapon".into()),
        fire_blocker: None,
        attributes: [
            "STR 14", "DEX 12", "VIT 13", "AGI 10", "INT 8", "MND 9", "CHR 9",
        ]
        .map(String::from)
        .to_vec(),
        combat: "ATK 52 | DEF 48 | ACC 40 | EVA 38".into(),
        attribute_blocker: None,
        physical_blocker: None,
        trait_blocker: None,
        traits_enabled: true,
        rows: [
            "Sword 34 / 40",
            "Great Axe 30 / 40",
            "Evasion 28 / 37",
            "Parrying 26 / 37",
        ]
        .map(String::from)
        .to_vec(),
        summary: "Skills rise as you fight with them.".into(),
    }
}

/// The career page with a few spells.
fn career_modal() -> Modal {
    Modal::Career {
        targets: ["Self", "Party"]
            .into_iter()
            .enumerate()
            .map(|(id, label)| ui::game::MagicTargetChoice {
                id: id as u8,
                label: label.into(),
            })
            .collect(),
        selected_target: 0,
        selected: 1,
        spells: ["Cure", "Dia", "Protect", "Stone"]
            .into_iter()
            .enumerate()
            .map(|(i, label)| ui::game::SpellChoice {
                cancel_blocker: None,
                cast_blocker: (i == 3).then(|| "Not learned".into()),
                id: i as u16 + 1,
                label: label.into(),
                learned: i != 3,
                scrolls: 0,
                blocker: None,
                details: vec!["MP 8 | Cast 2.0s".into()],
            })
            .collect(),
        progress: vec![
            "Level 12 | EXP 1200 / 2400".into(),
            "Area: First Town".into(),
        ],
        jobs: None,
        title: Some("Pathfinder".into()),
    }
}

/// Travel in a journey, idle or under way.
fn travel_modal(progress: Option<&str>) -> Modal {
    Modal::Travel {
        destinations: ["Area One", "Area Two", "Area Three", "Area Four"]
            .map(String::from)
            .to_vec(),
        current: 0,
        selected: 2,
        journey: true,
        progress: progress.map(String::from),
        cancellable: true,
        error: None,
    }
}

/// A warp list of `n` destinations, the second one blocked.
fn warp_modal(n: u8) -> Modal {
    Modal::Warp {
        title: "Home Points".into(),
        lines: vec![
            "Choose a home point to travel to.".into(),
            "Travel costs no gil.".into(),
        ],
        rows: (0..n)
            .map(|id| ui::game::ServiceChoice {
                id,
                label: format!("Destination {}", id + 1),
                blocker: (id == 1).then(|| "Not yet registered".into()),
            })
            .collect(),
        selected: 0,
    }
}

/// The game menu, with the Holla retreat row, or asking to exit.
fn pause_modal(confirm_exit: bool, holla: bool) -> Modal {
    Modal::Pause {
        selected: if holla { 4 } else { 1 },
        confirm_exit,
        busy: false,
        online: true,
        message: None,
        error_detail: None,
        retreat: holla.then(|| ui::game::HollaRetreatChoice {
            epoch: 1,
            blocker: Some("Leave the fight first.".into()),
        }),
    }
}

/// NPC talk: a short line, or a long one with offers (one blocked).
fn talk_modal(offers: bool) -> Modal {
    let offer = |label: &str, blocker: Option<&str>| ui::game::EquipmentReward {
        item: world_core::inventory::Item::BronzeSword as u32,
        label: label.into(),
        blocker: blocker.map(str::to_string),
    };
    Modal::Dialogue {
        actor: 7,
        speaker: "Gate Guard".into(),
        body: if offers {
            "The roads east of the city are not safe this season. Orcs have been \
             seen near the river crossing, and the patrols have not come back. \
             If you mean to go, take what supplies you can carry and keep to the \
             road. Speak to me again when you return, and I will see you are \
             rewarded for your trouble."
                .into()
        } else {
            "Halt! State your business in the city.".into()
        },
        reward: offers.then(|| offer("Bronze Sword", None)),
        supplies: offers.then(|| offer("Field Supplies", None)),
        trade: offers.then(|| {
            offer(
                "Bat Wing x2 for 200 gil",
                Some("Bring the items in your bag"),
            )
        }),
        battlefield: None,
        trial: None,
        transport: None,
    }
}

/// Home storage with the bag (deposit) or the stored items (withdraw).
fn storage_modal(deposit: bool) -> Modal {
    use world_core::inventory::Item;
    let items = [
        (Item::TrainingSalve as u32, "Training Salve", 12, false),
        (Item::BronzeSword as u32, "Bronze Sword", 1, true),
        (Item::PoisonPotion as u32, "Poison Potion", 3, false),
        (Item::VenomPotion as u32, "Venom Potion", 1, false),
    ];
    let choices: Vec<ui::game::ItemChoice> = items
        .iter()
        .take(if deposit { 4 } else { 2 })
        .map(|&(id, label, count, equipped)| ui::game::ItemChoice {
            id,
            label: label.into(),
            count,
            equipped: equipped && deposit,
        })
        .collect();
    Modal::Storage {
        title: "Home Storage".into(),
        deposit,
        selected: Some(choices[0].id),
        quantity: 4,
        owned: 12,
        bag_used: 11,
        bag_capacity: 30,
        stored_used: 2,
        stored_capacity: 50,
        others: false,
        blocker: None,
        choices,
    }
}

/// A shop with twelve wares (two pages), browsing or confirming.
fn shop_modal(sell: bool, confirm: Option<bool>) -> Modal {
    use world_core::inventory::Item;
    let wares = [
        (Item::TrainingSalve as u32, "Training Salve", 24),
        (Item::BronzeSword as u32, "Bronze Sword", 246),
        (Item::PoisonPotion as u32, "Poison Potion", 180),
        (Item::VenomPotion as u32, "Venom Potion", 320),
    ];
    let choices: Vec<ui::game::ShopChoice> = (0..12)
        .map(|i| {
            let (id, label, unit) = wares[i % wares.len()];
            ui::game::ShopChoice {
                id: id + 100_000 * (i / wares.len()) as u32,
                label: label.into(),
                unit: unit * (1 + i as u32 / 4),
                owned: i as u16,
            }
        })
        .collect();
    let selected = choices[1].id;
    Modal::Shop {
        actor: 1,
        title: "Field Supplies".into(),
        sell,
        details: "A sword of bronze. DMG:9 Delay:231".into(),
        selected: Some(selected),
        quantity: 3,
        gil: 1234,
        total: 738,
        blocker: None,
        confirmation: confirm.map(|yes| ui::game::ShopConfirmation {
            label: "Bronze Sword".into(),
            count: 3,
            total: 738,
            yes,
            all: false,
            blocker: None,
        }),
        category: None,
        choices,
    }
}

/// The Auction House: the shop with a category.
fn auction_modal(sell: bool, confirm: Option<bool>) -> Modal {
    match shop_modal(sell, confirm) {
        Modal::Shop {
            actor,
            sell,
            choices,
            details,
            selected,
            quantity,
            gil,
            total,
            blocker,
            confirmation,
            ..
        } => Modal::Shop {
            actor,
            title: "Auction House".into(),
            sell,
            choices,
            details,
            selected,
            quantity,
            gil,
            total,
            blocker,
            confirmation,
            category: Some("Weapons (37)".into()),
        },
        other => other,
    }
}

fn item_modal(equipment: bool) -> Modal {
    if equipment {
        Modal::Equipment {
            slots: Vec::new(),
            slot: 0,
            choices: Vec::new(),
            selected: None,
            details: Vec::new(),
            defense: 24,
            status: String::new(),
            equip_enabled: false,
            owner: None,
        }
    } else {
        Modal::Items {
            bag_capacity: 30,
            choices: Vec::new(),
            selected: None,
            label: String::new(),
            details: Vec::new(),
            quantity: 1,
            owned: 0,
            use_label: "Use".into(),
            use_blocker: None,
            discard_blocker: None,
            confirmation: None,
            pending: 0,
            pending_details: None,
            collect_enabled: false,
        }
    }
}

/// A Classic hotbar with filled, recasting, blocked, item and fallback
/// slots (made-up labels).
fn sample_hotbar() -> ui::field::ClassicHotbar {
    use ui::field::HotbarSlot;
    let mut slots = vec![HotbarSlot::default(); 10];
    slots[0] = HotbarSlot {
        label: "Cure".into(),
        recast: Some((4, 5)),
        ..HotbarSlot::default()
    };
    slots[1] = HotbarSlot {
        label: "Self Cure".into(),
        fallback: true,
        ..HotbarSlot::default()
    };
    slots[2] = HotbarSlot {
        label: "Provoke".into(),
        recast: Some((75, 90)),
        ..HotbarSlot::default()
    };
    slots[3] = HotbarSlot {
        label: "Potion".into(),
        item: Some(4112),
        count: Some(12),
        ..HotbarSlot::default()
    };
    slots[4] = HotbarSlot {
        label: "Fast Blade".into(),
        blocked: true,
        ..HotbarSlot::default()
    };
    slots[6] = HotbarSlot {
        label: "Wave".into(),
        ..HotbarSlot::default()
    };
    ui::field::ClassicHotbar {
        set: 0,
        sets: 4,
        locked: false,
        slots,
        hint: Some("Hotbar 1-7: Wave".into()),
    }
}

/// A macro palette of the `alt` row with made-up titles.
fn sample_palette(alt: bool) -> ui::field::MacroPalette {
    let titles = if alt {
        [
            "Provoke", "", "Berserk", "", "", "Warcry", "", "", "", "Warp",
        ]
    } else {
        [
            "Cure", "Cure II", "Dia", "", "Protect", "", "Sneak", "Invisibl", "", "Warp",
        ]
    };
    ui::field::MacroPalette {
        book: 0,
        set: 2,
        alt,
        keys: if alt { "Alt" } else { "Ctrl" }.into(),
        titles: titles.iter().map(|t| t.to_string()).collect(),
    }
}

fn main() -> Result<(), String> {
    // re872: `FFXI_UI_FONT_CHOICE=engine` captures with the engine (sharp)
    // font, as `interface.toml`'s `ui_font = "engine"` does in the viewer.
    // re908: `engine` is the outline font, `smoothed` the traced one.
    ui::font::use_text_mode(ui::font::text_mode_named(
        std::env::var("FFXI_UI_FONT_CHOICE").ok().as_deref(),
    ));
    let a: Vec<_> = std::env::args().skip(1).collect();
    if a.len() < 2 {
        return Err("capture_hud <hud-cache> <exclusive-output-dir> [WxH ...]".into());
    }
    let out = Path::new(&a[1]);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    if out
        .canonicalize()
        .map_err(|e| e.to_string())?
        .starts_with(&repo)
    {
        return Err("Captures must be written outside the repository.".into());
    }
    let hud = asset_cache::ui_hud::read(Path::new(&a[0]))?;
    let art = std::sync::Arc::new(viewer::lobby_art::hud_art(&hud)?);
    let window_skin = if let Some(path) = std::env::var_os("FFXI_UI_SKIN") {
        let skin = asset_cache::ui_skin::read(Path::new(&path))?;
        Some(std::sync::Arc::new(ui::skin::WindowSkin::new(
            skin.images.map(|image| image.rgba),
        )?))
    } else {
        None
    };
    let menu_art = if let Some(path) = std::env::var_os("FFXI_UI_ART") {
        let art = asset_cache::ui_art::read(Path::new(&path))?;
        Some(std::sync::Arc::new(ui::art::UiArt::new(
            art.glyphs,
            art.pointer,
        )?))
    } else {
        None
    };

    // The owned item names and icons, when `FFXI_UI_ITEMS` names them.
    let item_art = viewer::lobby_art::load_items()?;
    let sizes: Vec<(u32, u32)> = if a.len() > 2 {
        a[2..]
            .iter()
            .map(|s| {
                let (w, h) = s.split_once('x').ok_or("size WxH")?;
                Ok((
                    w.parse().map_err(|_| "size")?,
                    h.parse().map_err(|_| "size")?,
                ))
            })
            .collect::<Result<_, String>>()?
    } else {
        vec![(1280, 720), (640, 480), (1920, 1080)]
    };
    let scenes: [(&str, bool, Option<MenuView>, bool); 6] = [
        ("field", false, None, false),
        (
            "battle",
            true,
            Some(MenuView {
                kind: MenuKind::Attack,
                focus: 1,
                disabled: vec![6],
                frame: 2,
                pressed: false,
                hotkeys: "C Disengage: Ready  Space Strike: Ready".into(),
                focus_ticks: 0,
            }),
            false,
        ),
        (
            "command",
            true,
            Some(MenuView {
                kind: MenuKind::Battle,
                focus: 2,
                disabled: vec![5],
                frame: 2,
                pressed: false,
                hotkeys: "5 Fast Blade: Unavailable  H Rest: Full HP".into(),
                focus_ticks: 0,
            }),
            false,
        ),
        (
            "menu",
            false,
            Some(MenuView {
                kind: MenuKind::Main,
                focus: 4,
                disabled: vec![7, 8, 9, 10],
                frame: 2,
                pressed: false,
                hotkeys: "1 Salve x3: Full HP".into(),
                focus_ticks: 0,
            }),
            false,
        ),
        ("fulllog", false, None, true),
        (
            "social",
            false,
            Some(MenuView {
                kind: MenuKind::Social,
                focus: 10,
                disabled: vec![5, 6, 8, 11],
                frame: 4,
                pressed: false,
                hotkeys: String::new(),
                focus_ticks: 0,
            }),
            false,
        ),
    ];
    // Synthetic state over owned art: these captures prove layout only;
    // PlayState tests separately exercise authority commands and payment.
    let mut scenes: Vec<_> = scenes
        .into_iter()
        .map(|(name, target, menu, full)| (name, target, menu, full, None, None))
        .collect();
    let category = |kind, focus| {
        Some(MenuView {
            kind,
            focus,
            disabled: if kind == MenuKind::Magic {
                vec![7, 8]
            } else {
                vec![5]
            },
            frame: 2,
            pressed: false,
            hotkeys: String::new(),
            focus_ticks: 0,
        })
    };
    scenes.push((
        "magic-menu",
        false,
        category(MenuKind::Magic, 1),
        false,
        None,
        None,
    ));
    scenes.push((
        "abilities-menu",
        false,
        category(MenuKind::Abilities, 2),
        false,
        None,
        None,
    ));
    let spells: Vec<ActionRow> = [
        (1, "Cure"),
        (2, "Cure II"),
        (3, "Cure III"),
        (4, "Cure IV"),
        (5, "Cure V"),
        (7, "Curaga"),
        (8, "Curaga II"),
        (9, "Curaga III"),
        (10, "Curaga IV"),
        (12, "Raise"),
        (13, "Raise II"),
        (43, "Protect"),
        (44, "Protect II"),
        (45, "Protect III"),
        (46, "Protect IV"),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (id, label))| ActionRow {
        id,
        label: label.into(),
        details: vec![
            "MP cost and casting time shown from the chosen spell".into(),
            if i == 2 {
                "Ready in 8s".into()
            } else {
                "Ready".into()
            },
        ],
        blocker: (i == 2).then(|| "Recast is not ready".into()),
        choose: Hit::ChooseSpell(id),
        confirm: Hit::CastSpell(id),
    })
    .collect();
    for (name, selected) in [("magic-list", 0), ("magic-recast", 2), ("magic-page2", 12)] {
        scenes.push((
            name,
            false,
            None,
            false,
            Some(ActionList {
                title: "White Magic".into(),
                record: "magic",
                selected,
                rows: spells.clone(),
                target: Some("Self".into()),
            }),
            None,
        ));
    }
    let abilities: Vec<ActionRow> = [
        "Provoke",
        "Berserk",
        "Defender",
        "Warcry",
        "Aggressor",
        "Retaliation",
        "Focus",
        "Dodge",
        "Chakra",
        "Boost",
        "Sneak Attack",
        "Trick Attack",
        "Flee",
        "Hide",
        "Steal",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, label)| ActionRow {
        id: i as u16,
        label: label.into(),
        details: vec![
            "Select an action to see its requirements and recast".into(),
            if i == 1 {
                "Ready in 45s".into()
            } else {
                "Target: Mad Sheep".into()
            },
        ],
        blocker: match i {
            0 => Some("Select a hostile target".into()),
            1 => Some("Recast is not ready".into()),
            _ => None,
        },
        choose: Hit::ChooseAbility(i as u16),
        confirm: Hit::UseAbility(i as u16),
    })
    .collect();
    for (name, selected) in [
        ("abilities-target", 0),
        ("abilities-recast", 1),
        ("abilities-page2", 12),
    ] {
        scenes.push((
            name,
            true,
            None,
            false,
            Some(ActionList {
                title: "Job Abilities".into(),
                record: "ability",
                selected,
                rows: abilities.clone(),
                target: Some("Mad Sheep".into()),
            }),
            None,
        ));
    }
    let emotes = world_core::emote::Kind::ALL
        .into_iter()
        .enumerate()
        .filter(|(_, kind)| !kind.routine())
        .take(15)
        .map(|(i, kind)| ActionRow {
            id: i as u16 + 1,
            label: kind.label().into(),
            details: vec!["Untargeted gesture | movement cancels".into()],
            blocker: None,
            choose: Hit::ChooseEmote(i as u16 + 1),
            confirm: Hit::UseEmote(i as u16 + 1),
        })
        .collect();
    scenes.push((
        "emotes",
        false,
        None,
        false,
        Some(ActionList {
            title: "Emotes".into(),
            // The viewer's choice: the client's emote list when present.
            record: if art.menu("emote").is_some() {
                "emote"
            } else {
                "ability"
            },
            selected: 0,
            rows: emotes,
            target: None,
        }),
        None,
    ));
    scenes.push((
        "dialogue-centered",
        false,
        None,
        false,
        None,
        Some(EventWindow {
            position: (Some(-50), Some(-50)),
            lines: vec!["A centered event message using percentage placement.".into()],
            options: vec!["Continue".into()],
            items: vec![],
            selected: 0,
        }),
    ));
    // Production modal variants and painter: synthetic values exercise the
    // actual Config and save-before-title panels, including disabled buttons.
    // These images are layout evidence, not a save/Continue acceptance run.
    let config = |audio_available: bool| Modal::Config {
        selected: if audio_available { 3 } else { 0 },
        status: if audio_available {
            "Audio 50% | M mute, F6/F7 volume".into()
        } else {
            "Audio unavailable".into()
        },
        rows: [
            "Toggle mute",
            "Volume down (5%)",
            "Volume up (5%)",
            "Movement: Run — toggle",
            "Camera: zoom in",
            "Camera: zoom out",
            "Camera: recenter behind player",
        ]
        .into_iter()
        .enumerate()
        .map(|(id, label)| ServiceChoice {
            id: id as u8,
            label: label.into(),
            blocker: (id < 3 && !audio_available).then(|| "Audio unavailable".into()),
        })
        .collect(),
    };
    let modal_scenes = vec![
        ("config", config(true)),
        ("config-audio-unavailable", config(false)),
        (
            "return-title-ready",
            Modal::ReturnTitle {
                blocker: None,
                busy: false,
                message: None,
            },
        ),
        (
            "return-title-paid-action",
            Modal::ReturnTitle {
                blocker: Some("Resume and finish or cancel the current action first.".into()),
                busy: false,
                message: None,
            },
        ),
        (
            "return-title-saving",
            Modal::ReturnTitle {
                blocker: None,
                busy: true,
                message: Some("Saving journey… please wait.".into()),
            },
        ),
        (
            "return-title-save-failed",
            Modal::ReturnTitle {
                blocker: None,
                busy: false,
                message: Some("Save failed: session remains open. Retry or Esc Resume.".into()),
            },
        ),
        ("inventory", item_modal(false)),
        ("equipment", item_modal(true)),
        ("shop-buy", shop_modal(false, None)),
        ("shop-sell", shop_modal(true, None)),
        ("shop-confirm", shop_modal(false, Some(true))),
        ("shop-cancel", shop_modal(false, Some(false))),
        ("auction", auction_modal(false, None)),
        ("auction-sell", auction_modal(true, None)),
        ("auction-confirm", auction_modal(false, Some(true))),
        ("storage-deposit", storage_modal(true)),
        ("storage-withdraw", storage_modal(false)),
        ("talk", talk_modal(false)),
        ("pause", pause_modal(false, false)),
        ("warp-long", warp_modal(12)),
        ("party", party_modal()),
        (
            "weapons",
            Modal::Inventory {
                storage_available: true,
                choices: [None, Some(1), Some(2)]
                    .into_iter()
                    .zip(["Unarmed", "Bronze Sword", "Bronze Axe"])
                    .map(|(id, label)| ui::game::WeaponChoice {
                        id,
                        label: label.into(),
                        equipped: id == Some(1),
                    })
                    .collect(),
                selected: Some(2),
                selected_name: "Bronze Axe".into(),
                status: "Ready to equip".into(),
                details: vec!["DMG 9 | Delay 276".into(), "Required level 1".into()],
                contents: vec!["Potion x3".into(), "Bronze Sword".into()],
                equip_enabled: true,
                collect_enabled: false,
                pending: 0,
                pending_details: None,
            },
        ),
        (
            "fishing",
            Modal::Fishing {
                title: "Something caught the hook!".into(),
                lines: vec!["You feel a strong pull.".into()],
                stamina: 60,
                max: 100,
                seconds: 25,
                limit: 60,
                arrow: 1,
                gold: false,
                help: "Arrow keys pull against the fish".into(),
                button: "Give up".into(),
            },
        ),
        ("page-abilities", page_modal(0)),
        ("page-weapon-skills", page_modal(1)),
        ("page-party-abilities", page_modal(2)),
        ("page-skillchains", page_modal(3)),
        ("page-maat", page_modal(4)),
        ("skills", skills_modal()),
        ("career", career_modal()),
        (
            "settings",
            Modal::Settings {
                tabs: ["Graphics", "Audio", "Controls", "Gameplay & UI"]
                    .map(String::from)
                    .to_vec(),
                page: 0,
                selected: 1,
                rows: [
                    ("Display mode", "Windowed", true),
                    ("Resolution", "1920 x 1080", true),
                    ("Frame limit", "60", true),
                    ("Draw distance", "Far", true),
                    ("Shadows", "On", true),
                    ("Interface", "Classic", true),
                    ("UI scale", "100%", true),
                    ("Apply", "", false),
                    ("Restore defaults", "", false),
                    ("Gamma", "1.0", true),
                ]
                .into_iter()
                .enumerate()
                .map(|(id, (label, value, adjustable))| ui::game::SettingsRow {
                    id: id as u8,
                    label: label.into(),
                    value: value.into(),
                    enabled: id != 4,
                    adjustable,
                })
                .collect(),
                more_above: false,
                more_below: true,
                note: "Resolution applies after a restart of the window.".into(),
                status: "Unsaved changes".into(),
            },
        ),
        ("travel", travel_modal(None)),
        ("travel-moving", travel_modal(Some("Travelling... 40%"))),
        ("warp-short", warp_modal(3)),
        (
            "passage",
            Modal::Passage {
                title: "Ferry".into(),
                status: vec![
                    "The ferry leaves when the bell rings.".into(),
                    "Fare: 100 gil.".into(),
                ],
                choices: vec![
                    ui::game::ServiceChoice {
                        id: 0,
                        label: "Board the ferry".into(),
                        blocker: None,
                    },
                    ui::game::ServiceChoice {
                        id: 1,
                        label: "Buy a ticket".into(),
                        blocker: Some("Not enough gil".into()),
                    },
                ],
                close: "Leave".into(),
            },
        ),
        ("pause-holla", pause_modal(false, true)),
        ("pause-exit", pause_modal(true, false)),
        ("talk-offers", talk_modal(true)),
        (
            "journal",
            Modal::Journal {
                kind: ui::game::JournalKind::Quest { tracked: false },
                page: 1,
                pages: 3,
                title: "Mission 2-1: The Rescue Drill".into(),
                body: [
                    "Status: Active",
                    "",
                    "The consul has asked you to look into the movements in the \
                     forests east of the city. Scouts report a camp beyond the river.",
                    "",
                    "Report to the gate guard, then travel through the forest and \
                     find the camp. Defeat the leader and recover the plans he carries.",
                    "",
                    "Reward: 1000 gil and a rank point toward the next mission.",
                ]
                .join("\n"),
            },
        ),
        (
            "equipment-help",
            Modal::EquipmentHelp {
                title: "Bronze Sword".into(),
                details: (1..=14)
                    .map(|i| format!("Detail line {i}: DMG 9 | Delay 231"))
                    .collect(),
            },
        ),
    ];
    // `FFXI_CAPTURE_ONLY=a,b`: only the captures whose names start so.
    let only: Vec<String> = std::env::var("FFXI_CAPTURE_ONLY")
        .map(|v| v.split(',').map(str::to_string).collect())
        .unwrap_or_default();
    let wanted = |name: &str| only.is_empty() || only.iter().any(|o| name.starts_with(o.as_str()));
    for (w, h) in sizes {
        let scene_states = scenes
            .clone()
            .into_iter()
            .map(|(name, target, menu, full, actions, event)| {
                (name, target, menu, full, actions, event, None)
            })
            .chain(
                modal_scenes
                    .clone()
                    .into_iter()
                    .map(|(name, modal)| (name, false, None, false, None, None, Some(modal))),
            );
        for (name, target, menu, full, actions, event, modal) in scene_states {
            if !wanted(name) {
                continue;
            }
            let mut g = ui::hud::SceneHud::new(font()?)?;
            g.set_field_art(Some(art.clone()));
            // The engine's own window layouts (the Classic windows setting).
            g.set_engine_windows(std::env::var_os("FFXI_UI_ENGINE_WINDOWS").is_some());
            g.set_window_skin(window_skin.clone());
            g.set_ui_art(menu_art.clone());
            g.set_item_art(item_art.clone());
            let mut projected = state(menu, full);
            projected.actions = actions;
            projected.event = event;
            if modal.is_some() {
                projected.cast = None;
            }
            // re821: the owned item and equipment windows (labels only; no
            // owned item records are needed for their frames and grid).
            let item_screen = match name {
                "inventory" => Some(ui::field::ItemScreen::Items),
                "equipment" => Some(ui::field::ItemScreen::Equipment),
                _ => None,
            };
            if let Some(screen) = item_screen {
                projected.items = Some(item_view(screen));
            }
            g.set_field(projected);
            // `FFXI_CAPTURE_HOTBAR=1`: a sample Classic hotbar over the
            // retail field (its log fully open).
            if std::env::var_os("FFXI_CAPTURE_HOTBAR").is_some() {
                g.set_retail_field(Some(ui::field::RetailField {
                    log_rows: ui::field::LOG_LINES,
                    ui_percent: ui::field::retail_ui_percent(h, 1., 1.),
                }));
                g.set_classic_hotbar(Some(sample_hotbar()));
            }
            if let Ok(row) = std::env::var("FFXI_CAPTURE_MACROS") {
                g.set_retail_field(Some(ui::field::RetailField {
                    log_rows: ui::field::LOG_LINES,
                    ui_percent: ui::field::retail_ui_percent(h, 1., 1.),
                }));
                g.set_classic_macro_palette(Some(sample_palette(row == "alt")));
            }
            if let Some(c) = sample_countdown() {
                g.set_retail_field(Some(ui::field::RetailField {
                    log_rows: ui::field::LOG_LINES,
                    ui_percent: ui::field::retail_ui_percent(h, 1., 1.),
                }));
                g.set_classic_countdown(Some(c));
            }
            if std::env::var_os("FFXI_CAPTURE_TRACKER").is_some() {
                g.set_retail_field(Some(ui::field::RetailField {
                    log_rows: ui::field::LOG_LINES,
                    ui_percent: ui::field::retail_ui_percent(h, 1., 1.),
                }));
                g.set_tracker(Some(ui::tracker::Tracker {
                    title: "Trust: your first alter ego".into(),
                    text: "Speak to Gondebaud in Southern San d'Oria and accept, to call party members.".into(),
                    way: Some("Go to East Ronfaure: 214m south (Southern San d'Oria is 2 areas away)".into()),
                }));
            }
            if let Ok(kind) = std::env::var("FFXI_CAPTURE_PET") {
                g.set_pet_gauge(Some(sample_pet(kind == "luopan")));
            }
            g.set_gameplay_mode(true);
            let mut presentation = model(target);
            presentation.modal = modal.clone();
            if matches!(modal, Some(Modal::ReturnTitle { .. })) {
                presentation.status = "Paused".into();
            }
            // re821: optional HUD scale (display scale x HUD scale setting).
            let dpi = std::env::var("FFXI_HUD_DPI")
                .ok()
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(1.);
            let canvas = g
                .update_game(presentation, (w, h), dpi)
                .ok_or("no canvas")?;
            // Over a mid-grey backdrop, straight alpha.
            let mut pixels = Vec::with_capacity(canvas.pixels.len());
            for p in canvas.pixels.as_chunks::<4>().0 {
                let a = f32::from(p[3]) / 255.;
                for (k, bg) in [70., 90., 80.].into_iter().enumerate() {
                    pixels.push((f32::from(p[k]) * a + bg * (1. - a)).round() as u8);
                }
                pixels.push(255);
            }
            let frame = renderer::OffscreenFrame {
                width: w,
                height: h,
                bytes_per_row: w * 4,
                pixels,
            };
            let path = out.join(format!("hud-{name}-{w}x{h}.png"));
            frame.write_png(&path).map_err(|e| e.to_string())?;
            // Bind readiness to the same production hit map as real pointer
            // input; a busy save must expose no confirmation or cancellation.
            let has = |hit| g.modal_hit_center(hit).is_some();
            match &modal {
                Some(Modal::Config { rows, .. }) => {
                    for row in rows {
                        if has(Hit::ConfigChoice(row.id)) != row.blocker.is_none() {
                            return Err(format!(
                                "{name}: Config row {} readiness mismatch",
                                row.id
                            ));
                        }
                    }
                    if !has(Hit::ConfigClose) {
                        return Err(format!("{name}: missing Close"));
                    }
                }
                Some(Modal::ReturnTitle { blocker, busy, .. })
                    if has(Hit::ReturnTitleConfirm) != (!busy && blocker.is_none())
                        || has(Hit::ReturnTitleCancel) != !busy =>
                {
                    return Err(format!("{name}: title controls readiness mismatch"));
                }
                _ => (),
            }

            println!(
                "wrote {} ({} visible lines)",
                path.display(),
                g.visible_lines().len()
            );
            for text in g.clipped_texts() {
                println!("  clipped: {text:?}");
            }
        }
    }
    Ok(())
}

/// `FFXI_CAPTURE_COUNTDOWN=<seconds>[:<tenth>]`: a sample countdown.
fn sample_countdown() -> Option<ui::countdown::Countdown> {
    let v = std::env::var("FFXI_CAPTURE_COUNTDOWN").ok()?;
    let (seconds, pulse) = v.split_once(':').unwrap_or((&v, "0"));
    let seconds: u32 = seconds.parse().ok()?;
    Some(ui::countdown::Countdown {
        label: "Battlefield".into(),
        seconds,
        limit: 1800,
        warning: seconds > 0 && seconds < 60,
        pulse: pulse.parse().unwrap_or(0),
        defeated: Some((1, 3)),
    })
}
