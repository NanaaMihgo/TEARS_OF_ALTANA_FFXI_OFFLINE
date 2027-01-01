//! Front end S2: converts the private owned lobby cache (`FFXI_UI_LOBBY`, an
//! `asset_cache::ui_lobby` file) into the `ui::layout` compositor's types.
//!
//! Each record's design space is authored policy derived from its sprite
//! bounds (study `lobby-layout-r1` §4); the client's own mapping is not in
//! the data.
use asset_cache::ui_lobby::Lobby;
use formats::menu_layout::name_str;
use std::{collections::HashMap, sync::Arc};
use ui::layout::{Element, Image, LayoutArt, Menu, Quad, SpriteRef};

/// The design space of a lobby record (authored from sprite bounds).
pub fn design_space(name: &str) -> (u32, u32) {
    match name {
        "loby1win" | "loby2win" => (1024, 768),
        // dbnamese, acnamese and lobyhelp paint out to x=640.
        "dbaccwin" | "bgnamese" | "dbnamese" | "acnamese" | "lobyhelp" | "hnbackwi"
        | "ptcbgwin" => (640, 480),
        _ => (512, 448),
    }
}

pub fn layout_art(lobby: &Lobby) -> Result<LayoutArt, String> {
    let (sheets, images) =
        sheets_and_images(&lobby.textures, lobby.sheets.iter().map(|s| &s.sheet));
    let menus = lobby
        .menus
        .iter()
        .map(|(_, m)| {
            let name = name_str(&m.name).to_string();
            convert_menu(m, design_space(&name), |s| s)
        })
        .collect();
    let art = LayoutArt {
        menus,
        sheets,
        images,
    };
    art.validate()?;
    Ok(art)
}

type SheetMap = HashMap<String, Vec<Vec<Quad>>>;

/// The compositor's sheets and images from cached owned sheets and textures.
pub fn sheets_and_images<'a>(
    textures: &[asset_cache::ui_lobby::Texture],
    owned: impl Iterator<Item = &'a formats::menu_layout::SpriteSheet>,
) -> (SheetMap, Vec<Image>) {
    let mut image_index = HashMap::new();
    let mut images = Vec::new();
    for t in textures {
        image_index.insert(t.name, images.len());
        images.push(Image {
            width: t.width,
            height: t.height,
            rgba: t.rgba.clone(),
        });
    }
    let mut sheets = HashMap::new();
    for s in owned {
        let mut sprites = Vec::new();
        for sp in &s.sprites {
            let mut quads = Vec::new();
            for q in sp {
                let lower = q.texture.map(|c| c.to_ascii_lowercase());
                // Unreferenced sprites may draw from textures the cache did
                // not keep (the cache's closure guarantees every referenced
                // sprite's textures); they are never painted, so drop them.
                let Some(&image) = image_index.get(&lower) else {
                    continue;
                };
                quads.push(Quad {
                    verts: q.verts,
                    src: (q.w, q.h, q.u, q.v),
                    colors: q.colors,
                    // re821: the client's blend from the quad flags
                    // (FUN_1011bc10; supersedes S2e's plain alpha).
                    blend: ui::layout::Blend::from_flags(q.flags),
                    image,
                });
            }
            sprites.push(quads);
        }
        sheets.insert(name_str(&s.name).to_string(), sprites);
    }
    (sheets, images)
}

/// One owned record as a compositor menu; `sheet` maps each reference's
/// sheet name to the sheet drawn.
pub fn convert_menu(
    m: &formats::menu_layout::MenuLayout,
    space: (u32, u32),
    sheet: impl Fn(&str) -> &str,
) -> Menu {
    Menu {
        space,
        name: name_str(&m.name).to_string(),
        elements: m
            .elements
            .iter()
            .map(|e| Element {
                x: e.x,
                y: e.y,
                w: e.w,
                h: e.h,
                c: e.c,
                d: e.d,
                nav: e.nav,
                refs: e
                    .refs
                    .iter()
                    .map(|r| SpriteRef {
                        slot: r.slot,
                        sheet: sheet(name_str(&r.sheet)).to_string(),
                        sprite: r.sprite,
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// Design-space bounds (x0, y0, x1, y1) of everything a menu paints in its
/// normal state, for checking [`design_space`].
pub fn paint_bounds(art: &LayoutArt, menu: &Menu) -> Option<(i32, i32, i32, i32)> {
    let mut b: Option<(i32, i32, i32, i32)> = None;
    for (i, e) in menu.elements.iter().enumerate() {
        let (ax, ay) = menu.anchor(i);
        for r in e.refs.iter().filter(|r| r.slot == ui::layout::SLOT_NORMAL) {
            let Some(quads) = art
                .sheets
                .get(&r.sheet)
                .and_then(|s| s.get(r.sprite as usize))
            else {
                continue;
            };
            for q in quads {
                for (x, y) in q.verts {
                    let (x, y) = (ax + x as i32, ay + y as i32);
                    b = Some(b.map_or((x, y, x, y), |(a, c, d, f)| {
                        (a.min(x), c.min(y), d.max(x), f.max(y))
                    }));
                }
            }
        }
    }
    b
}

/// The lobby layouts from `FFXI_UI_LOBBY`, when set.
pub fn load() -> Result<Option<Arc<LayoutArt>>, String> {
    let Some(path) = std::env::var_os("FFXI_UI_LOBBY") else {
        return Ok(None);
    };
    let lobby = asset_cache::ui_lobby::read(std::path::Path::new(&path))?;
    let art = layout_art(&lobby)?;
    log::info!(
        "owned lobby layouts loaded: {} menus, {} sheets, {} textures; authored design-space fit; source DAT reads disabled",
        art.menus.len(),
        art.sheets.len(),
        art.images.len()
    );
    Ok(Some(Arc::new(art)))
}

/// Front end S4f: the owned field HUD from `FFXI_UI_HUD`, when set.
pub fn load_hud() -> Result<Option<Arc<ui::field::FieldArt>>, String> {
    let Some(path) = std::env::var_os("FFXI_UI_HUD") else {
        return Ok(None);
    };
    let hud = asset_cache::ui_hud::read(std::path::Path::new(&path))?;
    let art = hud_art(&hud)?;
    log::info!(
        "owned field HUD loaded: {} records, {} sheets, {} status icons; 512x448 records drawn 1:1 at corner anchors; source DAT reads disabled",
        art.layout.menus.len(),
        art.layout.sheets.len(),
        art.icons.len()
    );
    Ok(Some(Arc::new(art)))
}

/// re732: the owned item records from `FFXI_UI_ITEMS`, when set.
pub fn load_items() -> Result<Option<Arc<ui::items::ItemArt>>, String> {
    let Some(path) = std::env::var_os("FFXI_UI_ITEMS") else {
        return Ok(None);
    };
    let items = asset_cache::ui_items::read(std::path::Path::new(&path))?;
    let art = item_art(&items)?;
    ITEM_NAMES.get_or_init(|| {
        let named = items.entries.iter().filter(|e| !e.name.is_empty());
        named.map(|e| (e.item, e.name.as_str().into())).collect()
    });
    // The log and the menus name the dropped equipment as the install does.
    world_core::drop_gear::install_names(items.entries.iter().map(|e| (e.item, e.name.as_str())));
    log::info!(
        "owned item records loaded: {} engine items with owned names, descriptions and icons; source DAT reads disabled",
        art.len()
    );
    Ok(Some(Arc::new(art)))
}

/// The install's item names, for the event text ([`event_item_name`]).
static ITEM_NAMES: std::sync::OnceLock<std::collections::HashMap<u32, Box<str>>> =
    std::sync::OnceLock::new();

/// Item `id`'s name for the event text, when the events cache holds none (an
/// older bake): the install's from the item cache, else the engine's own.
pub fn event_item_name(id: u16) -> Option<(String, bool)> {
    let name = match ITEM_NAMES.get().and_then(|n| n.get(&u32::from(id))) {
        Some(name) => name.to_string(),
        None if world_core::conquest::carried(id) => world_core::conquest::name(id),
        None => return None,
    };
    let an = name.starts_with(|c: char| "aeiouAEIOU".contains(c));
    Some((name, an))
}

/// The item windows' form of the owned item cache.
pub fn item_art(items: &asset_cache::ui_items::Items) -> Result<ui::items::ItemArt, String> {
    use formats::item_record::Kind;
    use ui::items::{ItemEntry, ItemKind};
    ui::items::ItemArt::new(
        items
            .entries
            .iter()
            .map(|e| {
                (
                    // A build made before the artifact gear had its real
                    // numbers: its pictures are the same pieces'.
                    world_core::inventory::Item::decode(e.item).map_or(e.item, |i| i as u32),
                    ItemEntry {
                        owned: e.owned,
                        kind: match e.kind {
                            Kind::General => ItemKind::General,
                            Kind::Usable => ItemKind::Usable,
                            Kind::Armor => ItemKind::Armor,
                            Kind::Weapon => ItemKind::Weapon,
                            Kind::Armor2 => ItemKind::Armor,
                            Kind::Armor3 | Kind::Attachment | Kind::General2 => ItemKind::General,
                        },
                        name: e.name.clone(),
                        description: e.description.clone(),
                        // Chest and coffer keys stack here, so they are not shown
                        // as Rare.
                        rare: e.flags & formats::item_record::RARE != 0
                            && !world_core::inventory::treasure_key(e.item),
                        ex: e.flags & formats::item_record::EX != 0,
                        stack: e.stack,
                        level: e.level,
                        slots: e.slots,
                        races: e.races,
                        jobs: e.jobs,
                        skill: e.skill,
                        icon: Image {
                            width: asset_cache::ui_items::ICON,
                            height: asset_cache::ui_items::ICON,
                            rgba: e.icon.clone(),
                        },
                    },
                )
            })
            .collect(),
    )
}

/// The compositor form of the owned HUD cache.
pub fn hud_art(hud: &asset_cache::ui_hud::Hud) -> Result<ui::field::FieldArt, String> {
    use asset_cache::ui_hud::{help_id, sheet_for, JOB_SHEET, TEXT_SHEET};
    let (sheets, images) = sheets_and_images(&hud.textures, hud.sheets.iter().map(|s| &s.sheet));
    let mut corners = HashMap::new();
    let mut help = HashMap::new();
    let menus = hud
        .menus
        .iter()
        .map(|(_, m)| {
            let name = name_str(&m.name).to_string();
            for (i, e) in m.elements.iter().enumerate() {
                if let Some(text) = help_id(&e.strings).and_then(|id| hud.help(id)) {
                    help.insert((name.clone(), i), help_text(text));
                }
            }
            corners.insert(name, (m.root().index >> 8) as u8);
            convert_menu(m, (512, 448), sheet_for)
        })
        .collect();
    let side = hud.icon_side;
    let icons = hud
        .icons
        .iter()
        .map(|i| {
            (
                i.id,
                Image {
                    width: side,
                    height: side,
                    rgba: i.rgba.clone(),
                },
            )
        })
        .collect();
    ui::field::FieldArt::new(
        LayoutArt {
            menus,
            sheets,
            images,
        },
        corners,
        TEXT_SHEET,
        icons,
        side,
    )?
    .with_help(help)
    .with_job_sheet(JOB_SHEET)
}

/// A help string in the client's encoding as glyph characters: printable
/// ASCII as is, anything else as the replacement the text sheet draws.
fn help_text(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| {
            if (0x20..0x7f).contains(&b) {
                b as char
            } else {
                '?'
            }
        })
        .collect()
}

/// The original's title screen track ("Vana'diel March", the title screen
/// of the original release and Rise of the Zilart).
pub const TITLE_TRACK: u16 = 108;

/// The title, lobby and character-select music: [`TITLE_TRACK`] from the
/// event music cache (`FFXI_EVENT_MUSIC`, the owned tracks no area plays),
/// decoded on its own thread so the title draws at once.
pub struct TitleMusic {
    pending: Option<std::sync::mpsc::Receiver<Result<formats::bgw::Music, String>>>,
    music: Option<Arc<formats::bgw::Music>>,
}
impl TitleMusic {
    /// Starts decoding; `None` without the event music cache.
    pub fn start() -> Option<Self> {
        let path = std::env::var_os("FFXI_EVENT_MUSIC")?;
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("title-music-decode".into())
            .spawn(move || {
                let music = asset_cache::zone_music::ZoneMusic::open(std::path::Path::new(&path))
                    .and_then(|cache| cache.decode(TITLE_TRACK));
                let _ = send.send(music);
            })
            .map_err(|error| log::warn!("title music thread unavailable: {error}"))
            .ok()?;
        Some(Self {
            pending: Some(receive),
            music: None,
        })
    }
    /// The decoded track once it is ready.
    pub fn poll(&mut self) -> Option<Arc<formats::bgw::Music>> {
        if let Some(receive) = &self.pending {
            match receive.try_recv() {
                Ok(Ok(music)) => {
                    log::info!("title music: owned track {TITLE_TRACK} decoded");
                    self.music = Some(Arc::new(music));
                    self.pending = None;
                }
                Ok(Err(error)) => {
                    log::warn!("title music {TITLE_TRACK} unavailable ({error}); silent title");
                    self.pending = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.pending = None,
            }
        }
        self.music.clone()
    }
}

/// The owned creation music from `FFXI_UI_MUSIC`, when set.
pub fn load_music() -> Result<Option<Arc<asset_cache::ui_music::CreationMusic>>, String> {
    let Some(path) = std::env::var_os("FFXI_UI_MUSIC") else {
        return Ok(None);
    };
    let music = asset_cache::ui_music::read(std::path::Path::new(&path))?;
    log::info!(
        "owned creation music loaded: {} tracks; source file reads disabled",
        music.streams.len()
    );
    Ok(Some(Arc::new(music)))
}

#[cfg(test)]
mod owned_hud_tests {
    use ui::placement::Element;

    /// The install's HUD records, baked as the game build bakes them.
    fn owned_art() -> Option<ui::field::FieldArt> {
        let root = owned_tests::install()?;
        let read = |rel: &str| std::fs::read(std::path::Path::new(&root).join(rel)).unwrap();
        let b = [
            "ROM/119/51.DAT",
            "ROM/0/14.DAT",
            "ROM/178/46.DAT",
            "ROM/165/75.DAT",
        ]
        .map(read);
        let hud = asset_cache::ui_hud::convert([&b[0], &b[1], &b[2], &b[3]]).unwrap();
        Some(super::hud_art(&hud).unwrap())
    }

    /// The Modern style draws every command menu entry the cursor can reach
    /// in the install's records (the Magic menu's Geomancy and Trust could
    /// be selected but were not drawn).
    #[test]
    fn owned_modern_menus_name_every_entry_the_cursor_reaches() {
        use ui::field::MenuKind;
        let Some(art) = owned_art() else {
            return;
        };
        for kind in [
            MenuKind::Main,
            MenuKind::Social,
            MenuKind::Normal,
            MenuKind::Battle,
            MenuKind::Attack,
            MenuKind::Magic,
            MenuKind::Abilities,
        ] {
            assert!(art.menu(kind.record()).is_some(), "{kind:?}");
            let unnamed = ui::modern::unnamed_menu_entries(kind, &art);
            assert!(unnamed.is_empty(), "{kind:?}: {unnamed:?}");
        }
    }

    /// The main menu's added Key Items row in the install's own record: the
    /// cursor goes round over it, and it says what the social menu's says.
    #[test]
    fn owned_main_menu_ends_with_key_items() {
        use ui::{field::KEY_ITEMS_ROW, layout::Dir};
        let Some(art) = owned_art() else {
            return;
        };
        let menu = art.menu("menuwind").unwrap();
        assert_eq!(menu.elements.len(), KEY_ITEMS_ROW + 1);
        assert_eq!(menu.step(12, Dir::Down), KEY_ITEMS_ROW);
        assert_eq!(menu.step(KEY_ITEMS_ROW, Dir::Down), 1);
        assert_eq!(menu.step(1, Dir::Up), KEY_ITEMS_ROW);
        assert_eq!(menu.step(KEY_ITEMS_ROW, Dir::Up), 12);
        let (window, last, row) = (menu.rect(0), menu.rect(12), menu.rect(KEY_ITEMS_ROW));
        assert_eq!(row, (last.0, last.1 + last.3, last.2, last.3));
        assert!(row.1 + row.3 < window.1 + window.3);
        assert!(art.help("menuwind", KEY_ITEMS_ROW).is_some());
        assert_eq!(art.help("menuwind", KEY_ITEMS_ROW), art.help("socialme", 3));
    }

    /// The Classic windows on the install's own records, at their default
    /// places, keep apart at the common screen sizes and HUD scales: the
    /// party list with its job blocks, the log, the target window with its
    /// title, the status strip, the cast bar, the hotbar, the macro
    /// palette (on the install's own `mcr1pall`/`mcr2pall` windows), the
    /// pet gauge (in the install's one-row party frame), the battlefield
    /// countdown (on its own `cnttime` window) and the quest tracker.
    #[test]
    fn owned_classic_windows_keep_apart_at_every_size_and_hud_scale() {
        use ui::field::{ClassicHotbar, FieldState, HotbarSlot, JobLevel, Member, Status};
        let Some(art) = owned_art() else {
            return;
        };
        let Some(font) = [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok()) else {
            return;
        };
        // The macro palette's two rows are the client's own windows.
        for name in ["mcr1pall", "mcr2pall"] {
            assert_eq!(art.menu(name).map(|m| m.elements.len()), Some(11), "{name}");
        }
        // So is the countdown, with its hourglass.
        assert_eq!(
            art.menu("cnttime").map(|m| m.rect(0)),
            Some((16, 94, 128, 24))
        );
        assert!(art
            .layout
            .sheets
            .get("framesus")
            .and_then(|s| s.get(197))
            .is_some_and(|q| !q.is_empty()));
        // The target window's title stands this far above its rect.
        let target = art.menu("targetwi").unwrap().rect(0);
        let title = (target.1 - art.drawn_rect("targetwi").unwrap().1).max(0) as f32;
        let art = std::sync::Arc::new(art);
        let member = |name: &str, job: u8| Member {
            name: name.into(),
            job: Some(JobLevel { job, level: 2 }),
            sub: Some(JobLevel { job: 1, level: 1 }),
            hp: (101, 143),
            mp: (1870, 2257),
            tp: 1870,
            statuses: vec![40, 41],
        };
        let mut slots = vec![HotbarSlot::default(); 10];
        slots[0].label = "Combo".into();
        let bar = ClassicHotbar {
            set: 0,
            sets: 4,
            locked: false,
            slots,
            hint: None,
        };
        for screen in [(2510, 1346), (1920, 1080), (1280, 720), (3840, 2160)] {
            for hud_scale in [1., 1.25, 1.5, 2.] {
                let percent = ui::field::retail_ui_percent(screen.1, 1., hud_scale);
                let unit = f32::from(percent) / 100.;
                if (screen.1 as f32 / unit) < ui::field::DESIGN.1 as f32 {
                    continue;
                }
                for party in 1..=6usize {
                    let mut hud = ui::game::GameHud::new(font.clone()).unwrap();
                    hud.set_field_art(Some(art.clone()));
                    hud.set_retail_field(Some(ui::field::RetailField {
                        log_rows: ui::field::LOG_LINES,
                        ui_percent: percent,
                    }));
                    hud.set_field(FieldState {
                        party: (0..party)
                            .map(|i| member(["GrillThree", "Healer"][i % 2], 2 + i as u8))
                            .collect(),
                        statuses: (0..12)
                            .map(|i| Status {
                                id: 40 + i,
                                seconds: Some(120),
                                faded: false,
                                mark: String::new(),
                            })
                            .collect(),
                        cast: Some(("Cure".into(), 500)),
                        log: vec!["Hello".into()],
                        ..FieldState::default()
                    });
                    hud.set_hotbar(Some(bar.clone()));
                    hud.set_macro_palette(Some(ui::field::MacroPalette {
                        book: 0,
                        set: 0,
                        alt: party % 2 == 0,
                        keys: "Ctrl".into(),
                        titles: vec!["Combo".into(); 10],
                    }));
                    hud.set_countdown(Some(ui::countdown::Countdown {
                        label: "Battlefield".into(),
                        seconds: 42,
                        limit: 1800,
                        warning: true,
                        pulse: 2,
                        defeated: Some((1, 3)),
                    }));
                    hud.set_pet_gauge(Some(ui::pet::PetGauge {
                        name: "Carbuncle".into(),
                        hp: (40, 80),
                        mp: (25, 50),
                        tp: Some(1200),
                    }));
                    hud.set_tracker(Some(ui::tracker::Tracker {
                        title: "A quest".into(),
                        text: "Bring it to them. ".repeat(20),
                        way: Some("Go to the next area: 214m south. ".repeat(4)),
                    }));
                    let model = ui::game::Model {
                        gil: None,
                        modal: None,
                        name: "GrillThree".into(),
                        job: "Monk".into(),
                        hp: (101, 143),
                        mp: (0, 0),
                        tp: 1870,
                        exp: None,
                        status: String::new(),
                        message: None,
                        target: Some(ui::game::Target {
                            name: "Huge Hornet".into(),
                            distance: "4.4'".into(),
                            detail: String::new(),
                            hp: Some((83, 100)),
                            hostile: true,
                            notorious: false,
                            note: String::new(),
                        }),
                        objective: String::new(),
                        objective_detail: String::new(),
                        chat: vec![],
                    };
                    hud.update(model, screen, hud_scale).unwrap();
                    let shown: Vec<(Element, (f32, f32, f32, f32))> = hud
                        .layout_rects()
                        .iter()
                        .filter(|r| {
                            matches!(
                                r.element,
                                Element::ClassicParty
                                    | Element::ClassicLog
                                    | Element::ClassicTarget
                                    | Element::ClassicStatus
                                    | Element::ClassicCast
                                    | Element::ClassicHotbar
                                    | Element::ClassicMacros
                                    | Element::ClassicCountdown
                                    | Element::ClassicPet
                                    | Element::ClassicTracker
                            )
                        })
                        .map(|r| {
                            let mut rect = r.rect;
                            if r.element == Element::ClassicTarget {
                                rect.1 -= title * unit;
                                rect.3 += title * unit;
                            }
                            (r.element, rect)
                        })
                        .collect();
                    assert_eq!(shown.len(), 10, "{screen:?} x{hud_scale}: {shown:?}");
                    let apart = |a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)| {
                        a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1
                    };
                    for (i, (ea, a)) in shown.iter().enumerate() {
                        assert!(
                            a.0 >= 0.
                                && a.1 >= 0.
                                && a.0 + a.2 <= screen.0 as f32
                                && a.1 + a.3 <= screen.1 as f32,
                            "{ea:?} {a:?} off screen: {screen:?} x{hud_scale}, {party} in the party"
                        );
                        for (eb, b) in &shown[i + 1..] {
                            assert!(
                                apart(*a, *b),
                                "{ea:?} {a:?} on {eb:?} {b:?}: {screen:?} x{hud_scale}, {party} in the party"
                            );
                        }
                    }
                }
            }
        }
    }
}
