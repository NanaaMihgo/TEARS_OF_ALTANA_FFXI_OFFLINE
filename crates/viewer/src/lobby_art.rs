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
    log::info!(
        "owned item records loaded: {} engine items with owned names, descriptions and icons; source DAT reads disabled",
        art.len()
    );
    Ok(Some(Arc::new(art)))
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
                    e.item,
                    ItemEntry {
                        owned: e.owned,
                        kind: match e.kind {
                            Kind::General => ItemKind::General,
                            Kind::Usable => ItemKind::Usable,
                            Kind::Armor => ItemKind::Armor,
                            Kind::Weapon => ItemKind::Weapon,
                            // re795: the later tables are not baked yet.
                            Kind::Armor2 => ItemKind::Armor,
                            Kind::Armor3 => ItemKind::General,
                        },
                        name: e.name.clone(),
                        description: e.description.clone(),
                        rare: e.flags & formats::item_record::RARE != 0,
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
