//! re820: offscreen captures of the Modern interface (and the Classic one
//! from the same models) for review. Private outputs only.
//!
//! `capture_modern_hud <exclusive-output-dir> [WxH ...]`
//! Optional: `FFXI_UI_GAME_FONT` (re840 owned font cache), `FFXI_UI_HUD` (owned command records), `FFXI_UI_ITEMS` (owned
//! item names and icons), `FFXI_MODERN_BACKDROP` (a directory of raw RGB24
//! frames named `WxH.rgb` to draw over, else a flat backdrop),
//! `FFXI_CAPTURE_MACROS=ctrl` (or `alt`: a sample macro palette of that row
//! over the Modern scenes), `FFXI_CAPTURE_PET=1` (a sample pet gauge; `luopan`:
//! a luopan's), `FFXI_CAPTURE_COUNTDOWN=<seconds>` (a sample battlefield
//! countdown with that time left), `FFXI_CAPTURE_CHAT=<text>` (the chat box
//! with that line typed), `FFXI_CAPTURE_NOTORIOUS=1` (the target is a
//! notorious monster), `FFXI_CAPTURE_TRACKER=1` (a sample quest
//! tracker).
use std::path::Path;
use ui::field::{
    ActionList, ActionRow, FieldState, ItemInfo, ItemRow, ItemScreen, ItemStage, ItemView,
    JobLevel, Member, MenuKind, MenuView,
};
use ui::game::{Hit, Modal, Model, Target};
use ui::modern::{Clock, HotbarSlot, MapMark, Minimap, ModernState, SlotIcon};

fn model() -> Model {
    Model {
        gil: Some(1234),
        modal: None,
        name: "Vespera".into(),
        job: "Red Mage  Lv 4".into(),
        hp: (52, 64),
        mp: (48, 72),
        tp: 1192,
        exp: Some((800, 1250)),
        status: String::new(),
        message: None,
        target: Some(Target {
            name: "Mad Sheep".into(),
            distance: "4.4'".into(),
            detail: "Easy prey | 6.2m | C Attack".into(),
            hp: Some((62, 100)),
            hostile: true,
            notorious: std::env::var_os("FFXI_CAPTURE_NOTORIOUS").is_some(),
            note: String::new(),
        }),
        objective: String::new(),
        objective_detail: String::new(),
        chat: vec![],
    }
}

fn field(party: bool) -> FieldState {
    let mut members = vec![Member {
        name: "Vespera".into(),
        job: Some(JobLevel { job: 5, level: 4 }),
        sub: None,
        hp: (52, 64),
        mp: (48, 72),
        tp: 1192,
        statuses: vec![],
    }];
    if party {
        members.push(Member {
            name: "Curilla".into(),
            job: Some(JobLevel { job: 7, level: 6 }),
            sub: None,
            hp: (88, 110),
            mp: (20, 30),
            tp: 300,
            statuses: vec![],
        });
    }
    FieldState {
        party: members,
        log: vec![
            "Vespera casts Dia.".into(),
            "The Mad Sheep takes 4 points of damage.".into(),
            "The Mad Sheep hits Vespera for 6 points of damage.".into(),
            "Vespera hits the Mad Sheep for 9 points of damage.".into(),
            "Vespera uses an Insect Wing.".into(),
        ],
        ..FieldState::default()
    }
}

/// re892: the party with a support job on the first row (the job line's
/// slash and second level).
fn re892_field() -> FieldState {
    let mut f = field(true);
    f.party[0].sub = Some(JobLevel { job: 1, level: 16 });
    f
}

fn minimap() -> Minimap {
    let size = 96u32;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (x as f32 / size as f32, y as f32 / size as f32);
            let path = ((fx * 9. + (fy * 5.).sin() * 2.).sin() * 0.5 + 0.5) * 0.6
                + ((fy * 7.).cos() * 0.5 + 0.5) * 0.4;
            let wall = (fx - 0.5).abs() > 0.42 || (fy - 0.2).abs() < 0.02;
            let v = if wall { 30 } else { (90. + path * 90.) as u8 };
            rgba.extend([v / 2 + 20, v, v / 2 + 30, 235]);
        }
    }
    Minimap {
        size,
        rgba: std::sync::Arc::new(rgba),
        heading: 0.6,
        marks: vec![
            MapMark {
                x: 0.3,
                y: -0.2,
                color: [238, 77, 67],
                target: false,
                exit: false,
            },
            MapMark {
                x: -0.4,
                y: 0.35,
                color: [96, 236, 131],
                target: false,
                exit: false,
            },
            MapMark {
                x: 0.55,
                y: 0.5,
                color: [255, 211, 65],
                target: true,
                exit: false,
            },
            MapMark {
                x: -0.97,
                y: -0.1,
                color: [204, 145, 255],
                target: false,
                exit: true,
            },
        ],
        player: None,
        range: "96 m".into(),
        rotation: 0.,
        cone: None,
        grid: Some(ui::modern::MapGrid {
            middle: (0.1, -0.15),
            step: 0.45,
            squares: 16,
        }),
    }
}

fn state() -> ModernState {
    let glyph = |text: &str, hue: [u8; 3], label: &str| HotbarSlot {
        label: label.into(),
        icon: SlotIcon::Glyph {
            text: text.into(),
            hue,
        },
        count: None,
        recast: None,
        blocked: false,
    };
    let mut hotbar = vec![
        glyph("Dia", [226, 226, 210], "Dia"),
        glyph("CI", [226, 226, 210], "Cure"),
        HotbarSlot {
            label: "Insect Wing".into(),
            icon: SlotIcon::Item(846),
            count: Some(3),
            recast: None,
            blocked: false,
        },
        glyph("Wav", [226, 150, 190], "Wave"),
        HotbarSlot {
            recast: Some((1800, 3600)),
            ..glyph("FB", [214, 150, 70], "Fast Blade")
        },
        HotbarSlot {
            blocked: true,
            ..glyph("Pro", [200, 92, 70], "Provoke")
        },
    ];
    hotbar.resize(10, HotbarSlot::empty());
    // The Ctrl and Alt rows.
    hotbar.push(glyph("Sto", [150, 120, 80], "Stone"));
    hotbar.resize(20, HotbarSlot::empty());
    hotbar.push(glyph("Cur", [226, 226, 210], "Cure"));
    hotbar.resize(30, HotbarSlot::empty());
    ModernState {
        scale: 1.,
        clock: Some(Clock {
            weekday: "Firesday".into(),
            time: "20:19".into(),
            day: 0,
            moon: 57,
            waxing: true,
            weather: Some("Clear".into()),
        }),
        area: "South Gustaberg".into(),
        minimap: Some(minimap()),
        hotbar,
        hotbar_hint: None,
        hotbar_set: 0,
        hotbar_sets: 4,
        hotbar_locked: false,
        layout: Default::default(),
        edit: None,
        log_rows: None,
        chat: None,
        macros: None,
        countdown: None,
        list_recasts: vec![(3, 900, 1800)],
        status_lines: vec![
            "STR 9  DEX 8  VIT 8  AGI 7  INT 9  MND 9  CHR 8".into(),
            "ATK 21  DEF 19  ACC 34  EVA 30".into(),
        ],
        hover: None,
    }
}

/// re826: the everyday windows' models (engine wording from the panels).
fn windows() -> Vec<(&'static str, Modal, FieldState)> {
    use ui::field::{EventWindow, Status};
    use ui::game::{
        ItemChoice, JobService, MagicTargetChoice, PartyRow, ServiceChoice, SettingsRow,
        ShopChoice, SpellChoice,
    };
    let base = || FieldState {
        statuses: vec![
            Status {
                id: 40,
                seconds: Some(1620),
                faded: false,
                mark: String::new(),
            },
            Status {
                id: 41,
                seconds: Some(1610),
                faded: false,
                mark: String::new(),
            },
            Status {
                id: 33,
                seconds: Some(42),
                faded: false,
                mark: String::new(),
            },
            Status {
                id: 3,
                seconds: Some(9),
                faded: true,
                mark: String::new(),
            },
        ],
        ..field(true)
    };
    let shop_rows: Vec<ShopChoice> = [
        (4509, "Distilled Water", 10),
        (4378, "Selbina Milk", 60),
        (4096, "Fire Crystal", 120),
        (846, "Insect Wing", 1200),
        (12568, "Leather Vest", 604),
        (12696, "Leather Gloves", 224),
        (16465, "Bronze Knife", 140),
        (16640, "Bronze Axe", 290),
    ]
    .into_iter()
    .map(|(id, l, unit)| ShopChoice {
        id,
        label: l.into(),
        unit,
        owned: if id == 846 { 3 } else { 0 },
    })
    .collect();
    let shop = |sell: bool, category: Option<&str>, confirm: bool| Modal::Shop {
        actor: 1,
        title: if category.is_some() {
            "Auction House".into()
        } else {
            "Brunhilde's Armory".into()
        },
        sell,
        choices: shop_rows.clone(),
        details: "Prices are the shop's own. Purchases go to your bag.".into(),
        selected: Some(846),
        quantity: 2,
        gil: 1234,
        total: 2400,
        blocker: None,
        confirmation: confirm.then(|| ui::game::ShopConfirmation {
            label: "Insect Wing".into(),
            count: 2,
            total: 2400,
            yes: true,
            all: false,
            blocker: None,
        }),
        category: category.map(str::to_owned),
    };
    let equip_view = |choose: bool| {
        let slots = [
            Some(16465u32),
            None,
            Some(12568),
            None,
            None,
            None,
            Some(12696),
            None,
            None,
            None,
            None,
            Some(12824),
            None,
            None,
            None,
            Some(12952),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, item)| (item, Hit::GearSlot(i as u8)))
        .collect();
        ItemView {
            screen: ItemScreen::Equipment,
            bag: "Equipment".into(),
            used: 11,
            capacity: 30,
            rows: if choose {
                [None, Some(12568u32), Some(12569)]
                    .into_iter()
                    .map(|item| ItemRow {
                        item,
                        label: "Vest".into(),
                        count: 1,
                        equipped: item == Some(12568),
                        dim: false,
                        choose: Hit::ChooseWeapon(item),
                    })
                    .collect()
            } else {
                vec![]
            },
            selected: if choose { 2 } else { 0 },
            top: 0,
            stage: if choose {
                ItemStage::Choose
            } else {
                ItemStage::Browse
            },
            info: Some(ItemInfo {
                note: None,
                item: Some(if choose { 12569 } else { 12568 }),
                label: "Leather Vest".into(),
                lines: vec![],
            }),
            slots,
            slot: 3,
            stats: (None, Some(19)),
            sheet: Vec::new(),
            combat: Vec::new(),
            resists: Vec::new(),
            help: None,
            notice: None,
            hotkeys: "O Items  Z Storage  H Details".into(),
            frame: 0,
            focus_ticks: 0,
        }
    };
    let equipment_modal = Modal::Equipment {
        slots: vec![],
        slot: 2,
        choices: vec![],
        selected: None,
        details: vec![],
        defense: 19,
        status: String::new(),
        equip_enabled: true,
        owner: None,
    };
    let career = Modal::Career {
        title: None,
        targets: vec![MagicTargetChoice {
            id: 0,
            label: "Self".into(),
        }],
        selected_target: 0,
        selected: 1,
        spells: [
            "Cure", "Dia", "Protect", "Banish", "Barstone", "Paralyze", "Slow",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, l)| SpellChoice {
            cancel_blocker: Some("No active shield".into()),
            cast_blocker: (i > 3).then(|| "Not learned".into()),
            id: i as u16 + 1,
            label: l.into(),
            learned: i < 4,
            scrolls: if i < 4 { 0 } else { 1 },
            blocker: (i < 4).then(|| "Already learned".into()),
            details: vec![format!("{l} | MP 8 | Cast 2.0s"), "WHM 1 / RDM 3".into()],
        })
        .collect(),
        progress: [
            "Warrior Lv 2 | EXP 120/650",
            "Monk Lv 1",
            "White Mage Lv 1",
            "Black Mage Lv 1",
            "Red Mage Lv 4 | EXP 800/1250",
            "Thief Lv 1",
            "Paladin | quest",
            "Dark Knight | quest",
        ]
        .map(String::from)
        .to_vec(),
        jobs: Some(JobService {
            support_mode: false,
            support_status: "Complete Elder Memories with Isacio in Selbina at main level 18."
                .into(),
            clear_support_blocker: Some("No support job".into()),
            selected: Some(4),
            blocker: Some("Already selected; progress retained".into()),
            locked: vec![],
        }),
    };
    let storage = Modal::Storage {
        title: "Mog Safe".into(),
        deposit: true,
        choices: [
            (846u32, "Insect Wing", 3),
            (4509, "Distilled Water", 12),
            (12696, "Leather Gloves", 1),
        ]
        .into_iter()
        .map(|(id, l, c)| ItemChoice {
            id,
            label: l.into(),
            count: c,
            equipped: false,
        })
        .collect(),
        selected: Some(4509),
        quantity: 6,
        owned: 12,
        bag_used: 11,
        bag_capacity: 30,
        stored_used: 4,
        stored_capacity: 50,
        others: false,
        blocker: None,
    };
    let party = Modal::Party {
        selected: 2,
        rows: [
            ("Vespera", "RDM4 | leader", 52, 64, 48, 72),
            ("Kupipi", "WHM4 | alter ego", 70, 70, 110, 120),
            ("Excenmille", "PLD5 | alter ego", 120, 128, 20, 24),
            ("Ayla", "WHM30 | companion | Healer", 300, 312, 400, 410),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (l, st, hp, hpm, mp, mpm))| PartyRow {
            id: i as u8,
            label: l.into(),
            status: st.into(),
            hp,
            hp_max: hpm,
            mp,
            mp_max: mpm,
        })
        .collect(),
        order: 2,
        order_enabled: true,
        toggle_label: "Release".into(),
        toggle_blocker: None,
        recruit_blocker: Some("Recruit at a Rendezvous Point".into()),
        medicine: None,
        cleanse: None,
        equipment: None,
    };
    let warp = Modal::Warp {
        title: "Home Point #1".into(),
        lines: vec![
            "Southern San d'Oria | Home Point #1. Set this crystal as your home point, or travel to another one you have touched.".into(),
            "Travel costs 1,000 gil within a region.".into(),
        ],
        rows: [
            ("Set this home point", None),
            ("Southern San d'Oria #2", None),
            ("Northern San d'Oria #1", None),
            ("Port San d'Oria #1", Some("Not yet touched")),
            ("Bastok Markets #1", Some("Not enough gil")),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (l, b))| ServiceChoice {
            id: i as u8,
            label: l.into(),
            blocker: b.map(str::to_owned),
        })
        .collect(),
        selected: 1,
    };
    let settings = Modal::Settings {
        tabs: [
            "Graphics",
            "Audio",
            "Controls",
            "Gameplay & UI",
            "Interface",
        ]
        .map(String::from)
        .to_vec(),
        page: 4,
        selected: 1,
        rows: [
            ("HUD scale", "100%", true),
            ("Interface style", "Modern", true),
            ("Name plates", "On", true),
            ("Restore Interface defaults", "", false),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (l, v, adj))| SettingsRow {
            id: i as u8,
            label: l.into(),
            value: v.into(),
            enabled: true,
            adjustable: adj,
        })
        .collect(),
        more_above: false,
        more_below: false,
        note: "Applies now; saved in settings.toml and interface.toml.".into(),
        status: "Up/Down choose | Left/Right change | Tab page".into(),
    };
    // re910: the Text font row's three-line help and the full key line
    // (the help paragraph's line pitch).
    let settings_help = match settings.clone() {
        Modal::Settings {
            tabs,
            page,
            rows,
            more_above,
            more_below,
            ..
        } => Modal::Settings {
            tabs,
            page,
            selected: 0,
            rows: [("Text font", "Engine (sharp)")]
                .into_iter()
                .chain(rows.iter().map(|r| (r.label.as_str(), r.value.as_str())))
                .enumerate()
                .map(|(i, (l, v))| SettingsRow {
                    id: i as u8,
                    label: l.into(),
                    value: v.into(),
                    enabled: true,
                    adjustable: !v.is_empty(),
                })
                .collect(),
            more_above,
            more_below: !more_below,
            note: "Applies now to all text and HUD figures. Engine: a modern outline font at your screen's size. Classic (game): the original font and art, drawn clean at any size.".into(),
            status: "Up/Down choose | Left/Right change | Enter toggle | Tab page | Esc back".into(),
        },
        other => other,
    };
    let journal = Modal::Journal {
        kind: ui::game::JournalKind::Quest { tracked: false },
        page: 1,
        pages: 6,
        title: "Quest: The Merchant's Bidding".into(),
        body: "Parcarin in Southern San d'Oria wants rabbit hides.\n\nTrade three Rabbit Hides to Parcarin.\n\nReward: 600 gil and fame in San d'Oria.".into(),
    };
    let pause = Modal::Pause {
        selected: 1,
        confirm_exit: false,
        busy: false,
        online: true,
        message: None,
        error_detail: None,
        retreat: None,
    };
    let config = Modal::Config {
        selected: 2,
        status: "Choose a setting.".into(),
        rows: [
            "Music volume",
            "Effects volume",
            "Walk/Run",
            "Camera",
            "Name plates",
            "Battle log",
            "Key help",
            "Settings\u{2026}",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, l)| ServiceChoice {
            id: i as u8,
            label: l.into(),
            blocker: None,
        })
        .collect(),
    };
    let trust = ActionList {
        title: "Trust".into(),
        record: "ability",
        selected: 3,
        rows: [
            (
                896u16,
                "Shantotto",
                "BLM | 9 gambits | Enter: call (no MP)",
                None,
            ),
            (
                897,
                "Naji (in party)",
                "WAR | 7 gambits | Enter: release",
                None,
            ),
            (
                898,
                "Kupipi (in party)",
                "WHM | 18 gambits | Enter: release",
                None,
            ),
            (
                899,
                "Excenmille",
                "PLD | 3 gambits | Enter: call (no MP)",
                Some("Party is full"),
            ),
            (
                2000,
                "Companion: Ayla",
                "White Mage Lv30 | role Healer (Left/Right) | Enter: call",
                None,
            ),
            (
                2999,
                "Release all alter egos",
                "Every alter ego and companion leaves the party.",
                None,
            ),
        ]
        .into_iter()
        .map(|(id, l, d, b)| ActionRow {
            id,
            label: l.into(),
            details: vec![d.into()],
            blocker: b.map(str::to_owned),
            choose: Hit::ChooseFieldAction(id),
            confirm: Hit::FieldMenuConfirm(id),
        })
        .collect(),
        target: None,
    };
    let trust = ActionList {
        selected: 4,
        ..trust
    };
    vec![
        ("equipment", equipment_modal.clone(), FieldState {
            items: Some(equip_view(false)),
            ..base()
        }),
        ("equipment-choose", equipment_modal, FieldState {
            items: Some(equip_view(true)),
            ..base()
        }),
        ("status", career, base()),
        ("shop", shop(false, None, false), base()),
        ("shop-confirm", shop(false, None, true), base()),
        ("auction", shop(false, Some("Medicines (37)"), false), base()),
        ("storage", storage, base()),
        ("pause", pause, base()),
        ("config", config, base()),
        ("settings", settings, base()),
        ("settings-help", settings_help, base()),
        ("journal", journal, base()),
        ("party", party, base()),
        ("warp", warp, base()),
        (
            "trust",
            Modal::Abilities {
                selected: 0,
                rows: vec![],
            },
            FieldState {
                actions: Some(trust),
                ..base()
            },
        ),
        (
            "event",
            Modal::Abilities {
                selected: 0,
                rows: vec![],
            },
            FieldState {
                event: Some(EventWindow {
                    position: (None, None),
                    lines: vec![
                        "Curilla: Our knights stand ready. Will you lend your blade to the Kingdom?".into(),
                    ],
                    options: vec!["I will help.".into(), "Not now.".into()],
                    items: vec![],
                    selected: 0,
                }),
                ..FieldState::default()
            },
        ),
    ]
}

/// re841: the client's text codes (a 1E highlight, a 1F message colour,
/// the auto-translate brackets and element icons) in the event window and
/// the log.
fn re841_field() -> FieldState {
    use ui::field::EventWindow;
    FieldState {
        event: Some(EventWindow {
            position: (None, None),
            lines: vec![
                "Curilla: To store an item, \u{E105}trade\u{E101} it to me. The \u{E103}Rusty Key\u{E101} opens the \u{E106}Ranperre's Tomb\u{E101} gate.".into(),
            ],
            options: vec![],
            items: vec![],
            selected: 0,
        }),
        log: vec![
            "\u{E215}Vespera casts Cure. Vespera recovers 30 HP.".into(),
            "\u{E214}Vespera hits the Mad Sheep for 9 points of damage.".into(),
            "\u{E224}The Mad Sheep hits Vespera for 6 points of damage.".into(),
            "(Vespera) \u{E027}Hello!\u{E028} \u{E027}Let's fight!\u{E028} \u{E027}Thank you.\u{E028}".into(),
            "Fire res. \u{E01F}+5  Ice \u{E020}+5  Dark \u{E026}-3".into(),
        ],
        ..field(true)
    }
}

/// re834: the career sub-pages (engine wording from the Classic pages),
/// the equipment details and stats card, and the quantity step.
fn re834_scenes() -> Vec<(&'static str, Modal, FieldState, Option<Hit>)> {
    use ui::game::{
        AbilityChoice, MaatTrialChoice, ServiceChoice, SkillchainChoice, WeaponSkillChoice,
    };
    let ability = |id: u16, label: &str, blocker: Option<&str>, active: bool| AbilityChoice {
        id,
        label: label.into(),
        details: vec![
            format!("{label}: Recast 5:00 | Duration 3:00"),
            "Increases attack but lowers defense.".into(),
        ],
        blocker: blocker.map(str::to_owned),
        cancel_blocker: (!active).then(|| "Not active".into()),
    };
    let ws = |id: u16, label: &str, blocker: Option<&str>| WeaponSkillChoice {
        id,
        label: label.into(),
        details: vec![
            format!("{label}: Sword | TP 1000"),
            "Skillchain: Scission | Modifier STR 30%".into(),
        ],
        blocker: blocker.map(str::to_owned),
    };
    let mut out = vec![
        (
            "abilities",
            Modal::Abilities {
                selected: 2,
                rows: vec![
                    ability(1, "Berserk", None, true),
                    ability(2, "Warcry", None, false),
                    ability(3, "Provoke", Some("Ready in 0:24"), false),
                    ability(4, "Defender", Some("Requires level 25"), false),
                ],
            },
            field(true),
            None,
        ),
        (
            "party-abilities",
            Modal::PartyAbilities {
                selected: 1,
                member: Some(1),
                enemy: None,
                rows: vec![
                    ws(1, "Cover", None),
                    ws(2, "Rampart", Some("Requires a shield")),
                    ws(3, "Chivalry", None),
                ],
                friends: vec![
                    ServiceChoice {
                        id: 1,
                        label: "Curilla".into(),
                        blocker: None,
                    },
                    ServiceChoice {
                        id: 2,
                        label: "Excenmille".into(),
                        blocker: Some("Out of reach".into()),
                    },
                ],
                summary: "Party abilities follow the adopted party rules.".into(),
                adoption_blocker: None,
            },
            field(true),
            None,
        ),
        (
            "weapon-skills",
            Modal::WeaponSkills {
                selected: 2,
                rows: vec![
                    ws(1, "Fast Blade", None),
                    ws(2, "Burning Blade", None),
                    ws(3, "Red Lotus Blade", Some("Requires Sword skill 50")),
                    ws(4, "Flat Blade", None),
                    ws(5, "Shining Blade", Some("Requires Sword skill 75")),
                    ws(6, "Seraph Blade", Some("Requires Sword skill 100")),
                    ws(7, "Circle Blade", Some("Requires Sword skill 150")),
                ],
                summary: "TP 1192. Weapon skills use the adopted rules.".into(),
                adoption_blocker: Some("Already adopted".into()),
            },
            field(true),
            None,
        ),
        (
            "skillchains",
            Modal::Skillchains {
                rows: [
                    ("Scission", "Fast Blade > Burning Blade", true),
                    ("Liquefaction", "Burning Blade > Red Lotus", true),
                    ("Detonation", "", false),
                    ("Impaction", "", false),
                    ("Reverberation", "", false),
                    ("Induration", "", false),
                    ("Compression", "", false),
                    ("Transfixion", "Flat Blade > Fast Blade", true),
                ]
                .into_iter()
                .enumerate()
                .map(|(i, (l, sm, d))| SkillchainChoice {
                    id: i as u8,
                    label: l.into(),
                    summary: sm.into(),
                    discovered: d,
                })
                .collect(),
                summary: "Discovered by closing a chain in play.".into(),
            },
            field(true),
            None,
        ),
        (
            "maat",
            Modal::MaatTrials {
                rows: [
                    ("Warrior", "Horlais Peak", true),
                    ("Red Mage", "Balga's Dais", false),
                ]
                .into_iter()
                .enumerate()
                .map(|(i, (l, arena, ready))| MaatTrialChoice {
                    id: i as u8,
                    label: l.into(),
                    gate: format!(
                        "{arena} | Testimony: {}",
                        if ready { "carried" } else { "none" }
                    ),
                    readiness: if ready {
                        "Ready: talk to Maat".into()
                    } else {
                        "Needs level 66".into()
                    },
                    ready,
                })
                .collect(),
                summary: "Maat tests a job at level 66 and above.".into(),
            },
            field(true),
            None,
        ),
    ];
    for page in 0..5u8 {
        out.push((
            ["skills-0", "skills-1", "skills-2", "skills-3", "skills-4"][page as usize],
            Modal::Skills {
                page,
                family_blocker: None,
                blade_blocker: Some("Requires Sword skill 10".into()),
                defense_blocker: None,
                ranged_blocker: Some("No ranged weapon".into()),
                fire_blocker: Some("No ranged weapon".into()),
                attributes: [
                    "STR 9", "DEX 8", "VIT 8", "AGI 7", "INT 9", "MND 9", "CHR 8", "HP 64",
                ]
                .into_iter()
                .map(String::from)
                .collect(),
                combat: "ATK 21  DEF 19  ACC 34  EVA 30".into(),
                attribute_blocker: None,
                physical_blocker: None,
                trait_blocker: None,
                traits_enabled: page == 4,
                rows: [
                    "Sword 12 / 15",
                    "Dagger 4 / 15",
                    "Club 0 / 0",
                    "Evasion 10 / 15",
                    "Parrying 2 / 15",
                    "Shield 0 / 0",
                ]
                .into_iter()
                .map(String::from)
                .collect(),
                summary: "Skills rise with use up to the level's cap.".into(),
            },
            field(true),
            None,
        ));
    }
    out.push((
        "equipment-details",
        Modal::EquipmentHelp {
            title: "Leather Vest".into(),
            details: vec![
                "[Body] All Races".into(),
                "DEF:7 HP+10".into(),
                "Lv.7 WAR/RDM/THF/PLD/DRK/BST/BRD/RNG/SAM/NIN/DRG/BLU/COR/PUP/DNC".into(),
                "Equipped in the body slot.".into(),
            ],
        },
        field(true),
        None,
    ));
    // The quantity step (owned item windows: Classic draws `itemctrl`).
    let (items_modal, mut view) = items();
    view.stage = ItemStage::Quantity { count: 2, max: 3 };
    out.push((
        "quantity",
        items_modal.clone(),
        FieldState {
            items: Some(view),
            ..field(true)
        },
        None,
    ));
    // The inventory with the pointer over a piece of gear.
    let (_, view) = items();
    out.push((
        "inventory-hover",
        items_modal,
        FieldState {
            items: Some(view),
            ..field(true)
        },
        Some(Hit::ChooseItem(12696)),
    ));
    out
}

fn items() -> (Modal, ItemView) {
    let rows: Vec<(u32, &str, u16, bool)> = vec![
        (12568, "Leather Vest", 1, true),
        (12696, "Leather Gloves", 1, false),
        (12824, "Leather Trousers", 1, false),
        (12952, "Leather Highboots", 1, false),
        (16465, "Bronze Knife", 1, false),
        (846, "Insect Wing", 3, false),
        (4509, "Distilled Water", 12, false),
        (4378, "Selbina Milk", 2, false),
        (4096, "Fire Crystal", 8, false),
        (4097, "Ice Crystal", 4, false),
        (16640, "Bronze Axe", 1, false),
    ];
    let view = ItemView {
        screen: ItemScreen::Items,
        bag: "Inventory".into(),
        used: rows.len(),
        capacity: 30,
        rows: rows
            .iter()
            .map(|(id, label, count, equipped)| ItemRow {
                item: Some(*id),
                label: (*label).into(),
                count: *count,
                equipped: *equipped,
                dim: false,
                choose: Hit::ChooseItem(*id),
            })
            .collect(),
        selected: 5,
        top: 0,
        stage: ItemStage::Browse,
        info: Some(ItemInfo {
            note: None,
            // re841: Fighter's Lorica (engine 40002): owned text with a fire icon.
            item: Some(40002),
            label: "Fighter's Lorica".into(),
            // re841: element icons in owned item text.
            lines: vec![
                "A wing from an insect. Restores a little TP.".into(),
                "\u{E01F}+5 \u{E020}+5 \u{E021}+5 \u{E022}+5".into(),
                "\u{E023}+5 \u{E024}+5 \u{E025}-5 \u{E026}-5".into(),
            ],
        }),
        slots: vec![],
        slot: 0,
        stats: (None, None),
        sheet: Vec::new(),
        combat: Vec::new(),
        resists: Vec::new(),
        help: None,
        notice: None,
        hotkeys: String::new(),
        frame: 0,
        focus_ticks: 0,
    };
    let modal = Modal::Items {
        bag_capacity: 30,
        choices: vec![],
        selected: Some(846),
        label: "Insect Wing".into(),
        details: vec![],
        quantity: 1,
        owned: 3,
        use_label: "Use".into(),
        use_blocker: None,
        discard_blocker: None,
        confirmation: None,
        pending: 0,
        pending_details: None,
        collect_enabled: false,
    };
    (modal, view)
}

fn main() -> Result<(), String> {
    // re872: `FFXI_UI_FONT_CHOICE=engine` captures with the engine (sharp)
    // font, as `interface.toml`'s `ui_font = "engine"` does in the viewer.
    // re908: `engine` is the outline font, `smoothed` the traced one.
    ui::font::use_text_mode(ui::font::text_mode_named(
        std::env::var("FFXI_UI_FONT_CHOICE").ok().as_deref(),
    ));
    // re910: `FFXI_CAPTURE_ITALIC_FIGURES=1` draws the HUD figures in the
    // italic figure cut (re912: Settings > Interface > Figure style = Italic).
    ui::font::outline::use_italic_figures(
        std::env::var("FFXI_CAPTURE_ITALIC_FIGURES").as_deref() == Ok("1"),
    );
    let a: Vec<_> = std::env::args().skip(1).collect();
    let Some(out) = a.first().map(Path::new) else {
        return Err("capture_modern_hud <exclusive-output-dir> [WxH ...]".into());
    };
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
    let hud_art = viewer::lobby_art::load_hud()?;
    let item_art = viewer::lobby_art::load_items()?;
    // re896: the owned window skin (`FFXI_UI_SKIN`) and menu glyph art
    // (`FFXI_UI_ART`) for the Classic loading screens, as the viewer
    // draws its Classic windows.
    let window_skin = match std::env::var_os("FFXI_UI_SKIN") {
        Some(path) => {
            let skin = asset_cache::ui_skin::read(Path::new(&path))?;
            Some(std::sync::Arc::new(ui::skin::WindowSkin::new(
                skin.images.map(|image| image.rgba),
            )?))
        }
        None => None,
    };
    let menu_art = match std::env::var_os("FFXI_UI_ART") {
        Some(path) => {
            let art = asset_cache::ui_art::read(Path::new(&path))?;
            Some(std::sync::Arc::new(ui::art::UiArt::new(
                art.glyphs,
                art.pointer,
            )?))
        }
        None => None,
    };
    let sizes: Vec<(u32, u32)> = if a.len() > 1 {
        a[1..]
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
        vec![(1280, 720), (2560, 1440)]
    };
    // re840: `FFXI_UI_GAME_FONT` draws every face with the owned font cache.
    let owned = viewer::game_font::from_env();
    let font = match owned.clone() {
        Some(bytes) => bytes,
        None => std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf")
            .map_err(|e| e.to_string())?,
    };
    let (regular, italic) = if owned.is_some() {
        (Some(font.clone()), None)
    } else {
        viewer::modern_fonts()
    };
    let magic_menu = MenuView {
        kind: MenuKind::Magic,
        focus: 8,
        disabled: vec![7],
        frame: 0,
        pressed: false,
        hotkeys: String::new(),
        focus_ticks: 0,
    };
    let main_menu = MenuView {
        kind: MenuKind::Main,
        focus: 4,
        disabled: vec![7, 8, 9, 10, 11],
        frame: 0,
        pressed: false,
        hotkeys: String::new(),
        focus_ticks: 0,
    };
    let abilities = ActionList {
        title: "White Magic".into(),
        record: "magic",
        // Longer than one window: the list scrolls and shows its bar.
        selected: 14,
        rows: [
            "Cure", "Dia", "Protect", "Banish", "Barstone", "Paralyze", "Poisona", "Shell",
            "Blink", "Aquaveil", "Slow", "Cure II", "Raise", "Barfire", "Silence", "Erase",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, l)| ActionRow {
            id: i as u16 + 1,
            label: l.into(),
            details: vec![
                format!("{l}: MP 8 | Cast 2.0s | Recast 6s"),
                "Target: Mad Sheep".into(),
            ],
            blocker: (i == 4).then(|| "Not enough MP".into()),
            choose: Hit::ChooseSpell(i as u16 + 1),
            confirm: Hit::CastSpell(i as u16 + 1),
        })
        .collect(),
        target: Some("Mad Sheep".into()),
    };
    for &(w, h) in &sizes {
        let backdrop = std::env::var_os("FFXI_MODERN_BACKDROP")
            .and_then(|d| std::fs::read(Path::new(&d).join(format!("{w}x{h}.rgb"))).ok())
            .filter(|b| b.len() == (w * h * 3) as usize);
        let (items_modal, items_view) = items();
        let scenes: Vec<(&str, Model, FieldState, bool)> = vec![
            ("field", model(), field(false), true),
            (
                "menu",
                model(),
                FieldState {
                    menu: Some(main_menu.clone()),
                    ..field(true)
                },
                true,
            ),
            (
                "magic-menu",
                model(),
                FieldState {
                    menu: Some(magic_menu.clone()),
                    ..field(true)
                },
                true,
            ),
            (
                "inventory",
                Model {
                    modal: Some(items_modal),
                    ..model()
                },
                FieldState {
                    items: Some(items_view),
                    menu: Some(main_menu.clone()),
                    ..field(true)
                },
                true,
            ),
            (
                "magic",
                Model {
                    modal: Some(Modal::Career {
                        title: None,
                        targets: vec![],
                        selected_target: 0,
                        selected: 2,
                        spells: vec![],
                        progress: vec![],
                        jobs: None,
                    }),
                    ..model()
                },
                FieldState {
                    actions: Some(abilities.clone()),
                    cast: Some(("Cure".into(), 420)),
                    ..field(true)
                },
                true,
            ),
            (
                "dialogue",
                Model {
                    target: None,
                    modal: Some(Modal::Dialogue {
                        actor: 1,
                        speaker: "Curilla".into(),
                        body: "The Mad Sheep have been troubling the farms outside the gate. Will you lend us your blade? The knights will reward you well for each one you drive off.".into(),
                        reward: None,
                        supplies: None,
                        trade: None,
                        battlefield: None,
                        trial: None,
                        transport: None,
                    }),
                    ..model()
                },
                field(true),
                true,
            ),
            ("classic-field", model(), field(true), false),
            // re892: the retail Classic field (the UI viewport stretched at
            // 1440p) with a support job, for the HUD numbers' font.
            ("re892-classic-field", model(), re892_field(), false),
        ];
        let mut scenes = scenes;
        // re910: the dialogue window in Classic too (its paragraph's pitch).
        if let Some(dialogue) = scenes.iter().find(|s| s.0 == "dialogue").cloned() {
            scenes.push(("re910-classic-dialogue", dialogue.1, dialogue.2, false));
        }
        for (name, modal, f) in windows() {
            let event = f.event.is_some();
            scenes.push((
                name,
                Model {
                    modal: (!event).then_some(modal),
                    target: None,
                    ..model()
                },
                f,
                true,
            ));
        }
        let mut scenes: Vec<(String, Model, FieldState, bool, Option<Hit>)> = scenes
            .into_iter()
            .map(|(n, m, f, modern)| (n.to_string(), m, f, modern, None))
            .collect();
        // re841: the Classic engine windows (the retail field's whole-factor
        // scale) and the text codes, in Classic and Modern.
        for (name, modal, f) in windows() {
            if matches!(
                name,
                "shop"
                    | "shop-confirm"
                    | "settings"
                    | "settings-help"
                    | "journal"
                    | "config"
                    | "pause"
            ) {
                scenes.push((
                    format!("re841-classic-{name}"),
                    Model {
                        modal: Some(modal),
                        target: None,
                        ..model()
                    },
                    f,
                    false,
                    None,
                ));
            }
        }
        for modern in [true, false] {
            let tag = if modern { "modern" } else { "classic" };
            scenes.push((
                format!("re841-{tag}-codes"),
                model(),
                re841_field(),
                modern,
                None,
            ));
            scenes.push((
                format!("re841-{tag}-log"),
                model(),
                FieldState {
                    event: None,
                    ..re841_field()
                },
                modern,
                None,
            ));
        }
        // re834: the career sub-pages, the equipment details and the
        // quantity step, each in Modern and in Classic.
        for (name, modal, f, hover) in re834_scenes() {
            for modern in [true, false] {
                let tag = if modern { "" } else { "classic-" };
                scenes.push((
                    format!("{tag}{name}"),
                    Model {
                        modal: Some(modal.clone()),
                        target: None,
                        ..model()
                    },
                    f.clone(),
                    modern,
                    hover,
                ));
            }
        }
        // re834: the equipment stats card under the pointer (a slot, a
        // candidate) and from the selection.
        for (name, modal, f) in windows() {
            let hover = match name {
                "equipment" => Some(Hit::GearSlot(0)),
                "equipment-choose" => Some(Hit::ChooseWeapon(Some(12568))),
                _ => continue,
            };
            for (suffix, hover) in [("hover", hover), ("selected", None)] {
                scenes.push((
                    format!("{name}-{suffix}"),
                    Model {
                        modal: Some(modal.clone()),
                        target: None,
                        ..model()
                    },
                    f.clone(),
                    true,
                    hover,
                ));
            }
        }
        // re896: the zone-change / travel loading screen in both styles:
        // reading (cancellable), arriving, and an unavailable area.
        for modern in [true, false] {
            let tag = if modern { "modern" } else { "classic" };
            for (state_name, failed, cancellable, progress, message) in [
                (
                    "reading",
                    false,
                    true,
                    Some((1, 3)),
                    "Jugner Forest: Reading and decoding world… Esc cancels.",
                ),
                (
                    "preparing",
                    false,
                    true,
                    Some((2, 3)),
                    "Jugner Forest: Preparing collision and character… Esc cancels.",
                ),
                (
                    "arriving",
                    false,
                    false,
                    Some((3, 3)),
                    "Finishing travel. Controls return after arrival is confirmed.",
                ),
                (
                    "failed",
                    true,
                    false,
                    None,
                    "Jugner Forest could not be loaded: the area file is missing.",
                ),
            ] {
                scenes.push((
                    format!("re896-{tag}-loading-{state_name}"),
                    Model {
                        modal: Some(Modal::AreaLoading {
                            destination: "Jugner Forest".into(),
                            message: message.into(),
                            failed,
                            cancellable,
                            progress,
                        }),
                        ..model()
                    },
                    field(true),
                    modern,
                    None,
                ));
            }
        }
        // re912: the real Settings menu on its Interface page with Figure
        // style selected, in Modern and Classic: Engine (sharp) with
        // Upright and Italic, and a Classic font (the row greyed).
        for modern in [true, false] {
            let tag = if modern { "modern" } else { "classic" };
            for (state_name, font, figures) in [
                (
                    "upright",
                    viewer::settings::TextFont::Engine,
                    viewer::settings::FigureStyle::Upright,
                ),
                (
                    "italic",
                    viewer::settings::TextFont::Engine,
                    viewer::settings::FigureStyle::Italic,
                ),
                (
                    "classic-font",
                    viewer::settings::TextFont::Game,
                    viewer::settings::FigureStyle::Upright,
                ),
            ] {
                use viewer::settings::menu::{Input, Menu, Page, Where};
                let mut s = viewer::settings::Settings::default();
                s.gameplay.text_font = font;
                s.gameplay.figure_style = figures;
                let mut menu = Menu::new(s, Where::Game, None);
                while menu.page() != Page::Interface {
                    menu.input(Input::NextPage);
                }
                for _ in 0..11 {
                    menu.input(Input::Down);
                }
                scenes.push((
                    format!("re912-{tag}-settings-{state_name}"),
                    Model {
                        modal: Some(menu.modal()),
                        target: None,
                        ..model()
                    },
                    field(true),
                    modern,
                    None,
                ));
            }
        }
        // `FFXI_CAPTURE_PREFIX` captures only the scenes named so.
        let only = std::env::var("FFXI_CAPTURE_PREFIX").ok();
        for (name, m, f, modern, hover) in scenes {
            if only.as_deref().is_some_and(|p| !name.starts_with(p)) {
                continue;
            }
            let mut g = ui::hud::SceneHud::new(font.clone())?;
            g.set_field_art(hud_art.clone());
            g.set_item_art(item_art.clone());
            if name.starts_with("re896") {
                g.set_window_skin(window_skin.clone());
                g.set_ui_art(menu_art.clone());
            }
            g.set_modern_fonts(regular.clone().unwrap_or(font.clone()), italic.clone())?;
            // `FFXI_CAPTURE_MACROS`: a sample palette of the held row.
            let macros = std::env::var("FFXI_CAPTURE_MACROS").ok().map(|row| {
                let alt = row == "alt";
                let titles = if alt {
                    [
                        "Provoke", "", "Berserk", "", "", "Warcry", "", "", "", "Warp",
                    ]
                } else {
                    [
                        "Cure", "Cure II", "Dia", "", "Protect", "", "Sneak", "Invisibl", "",
                        "Warp",
                    ]
                };
                ui::field::MacroPalette {
                    book: 0,
                    set: 2,
                    alt,
                    keys: if alt { "Alt" } else { "Ctrl+Shift" }.into(),
                    titles: titles.iter().map(|t| t.to_string()).collect(),
                }
            });
            let countdown = std::env::var("FFXI_CAPTURE_COUNTDOWN")
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
                .map(|seconds| ui::countdown::Countdown {
                    label: "Assault".into(),
                    seconds,
                    limit: 1800,
                    warning: seconds > 0 && seconds < 60,
                    pulse: 0,
                    defeated: Some((2, 4)),
                });
            g.set_modern(modern.then(|| ModernState {
                hover,
                macros,
                countdown,
                chat: std::env::var("FFXI_CAPTURE_CHAT").ok().map(|draft| {
                    ui::modern::ChatBox {
                        error: draft
                            .starts_with("/x")
                            .then(|| "Unknown command: /x. Type /help for the list.".into()),
                        draft,
                        after: 0,
                    }
                }),
                ..state()
            }));
            if std::env::var_os("FFXI_CAPTURE_TRACKER").is_some() {
                g.set_tracker(Some(ui::tracker::Tracker {
                    title: "Trust: your first alter ego".into(),
                    text: "Speak to Gondebaud in Southern San d'Oria and accept, to call party members.".into(),
                    way: Some("Go to East Ronfaure: 214m south (Southern San d'Oria is 2 areas away)".into()),
                }));
            }
            if let Ok(kind) = std::env::var("FFXI_CAPTURE_PET") {
                g.set_pet_gauge(Some(if kind == "luopan" {
                    ui::pet::PetGauge {
                        name: "Luopan".into(),
                        hp: (900, 1650),
                        mp: (0, 0),
                        tp: None,
                    }
                } else {
                    ui::pet::PetGauge {
                        name: "Carbuncle".into(),
                        hp: (310, 520),
                        mp: (36, 50),
                        tp: Some(1240),
                    }
                }));
            }
            g.set_field(f);
            // re841: Classic takes the retail field (its whole-factor scale).
            if name.starts_with("re841-classic")
                || name.starts_with("re892-classic")
                || name.starts_with("re912-classic")
            {
                g.set_retail_field(Some(ui::field::RetailField {
                    log_rows: 5,
                    // re894: `FFXI_CAPTURE_HUD_SCALE` (e.g. 1.5) as the
                    // player's HUD scale, for a stretch that is not whole.
                    ui_percent: ui::field::retail_ui_percent(
                        h,
                        1.,
                        std::env::var("FFXI_CAPTURE_HUD_SCALE")
                            .ok()
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(1.),
                    ),
                }));
            }
            g.set_gameplay_mode(true);
            // re908: `FFXI_CAPTURE_DPI` (e.g. 1.25) as the viewer's display
            // scale times HUD scale for the Modern and engine windows.
            let dpi = std::env::var("FFXI_CAPTURE_DPI")
                .ok()
                .and_then(|v| v.parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v > 0.)
                .unwrap_or(1.);
            // re908: `FFXI_CAPTURE_BENCH=n` times n more frames of the scene,
            // the HP/TP figures changing every frame (each a full repaint).
            let bench: u32 = std::env::var("FFXI_CAPTURE_BENCH")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            if bench > 0 {
                let base = m.clone();
                g.update_game(base.clone(), (w, h), dpi);
                let start = std::time::Instant::now();
                for i in 0..bench {
                    let mut f = base.clone();
                    f.tp = (i * 37 % 3000) as u16;
                    f.hp.0 = (i % u32::from(f.hp.1.max(1))) as u16;
                    g.update_game(f, (w, h), dpi);
                }
                let ms = start.elapsed().as_secs_f64() * 1000. / f64::from(bench);
                println!("bench {name} {w}x{h} dpi {dpi}: {ms:.3} ms per frame over {bench}");
            }
            let canvas = g.update_game(m, (w, h), dpi).ok_or("no canvas")?;
            let mut pixels = Vec::with_capacity(canvas.pixels.len());
            for (i, p) in canvas.pixels.as_chunks::<4>().0.iter().enumerate() {
                let a = f32::from(p[3]) / 255.;
                let bg = match &backdrop {
                    Some(b) => [b[i * 3], b[i * 3 + 1], b[i * 3 + 2]].map(f32::from),
                    None => [70., 78., 92.],
                };
                for (k, bg) in bg.into_iter().enumerate() {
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
            let path = out.join(format!("modern-{name}-{w}x{h}.png"));
            frame.write_png(&path).map_err(|e| e.to_string())?;
            println!("{}", path.display());
        }
    }
    Ok(())
}
