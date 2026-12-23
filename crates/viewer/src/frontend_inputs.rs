//! re690 `--check-event-inputs`: the packaged front end. Every front-end
//! cache the launcher names (title screen, lobby and creation screens, race
//! performers and their backdrop, creation music and foley, interface
//! sounds, field HUD, battle messages, name colours, zone music and cast
//! motions) is present and decodes with the same readers play uses, and
//! damage numbers are switched on. Play falls back silently when one of
//! these is missing or stale; this check does not.
//!
//! re713: the title scenery list (`FFXI_UI_SCENERY`) is optional. When it
//! is set, the list must parse and every shot's bundle must read with a
//! visual mesh (one bundle in memory at a time), adding one PASS line.
//!
//! re840: the owned font cache (`FFXI_UI_GAME_FONT`) is optional. When it
//! is set it must decode strictly, adding one PASS line.
use asset_cache::ui_sounds::UiSound;
use std::ffi::OsString;
use std::path::PathBuf;

/// Every front-end variable, in check order. All are required.
pub const VARIABLES: [&str; 15] = [
    "FFXI_UI_ART",
    "FFXI_UI_SKIN",
    "FFXI_UI_TITLE",
    "FFXI_UI_LOBBY",
    "FFXI_UI_MUSIC",
    "FFXI_UI_PREVIEW",
    "FFXI_UI_BACKDROP",
    "FFXI_UI_SOUNDS",
    "FFXI_UI_SFX",
    "FFXI_UI_HUD",
    "FFXI_UI_BATTLEMSG",
    "FFXI_UI_NAMECOL",
    "FFXI_ZONE_MUSIC",
    "FFXI_CAST_MOTIONS",
    "FFXI_DAMAGE_NUMBERS",
];

/// The owned lobby menus the title, select and creation screens draw.
pub const LOBBY_MENUS: [&str; 15] = [
    "loby1win", "loby2win", "bgnamese", "dbnamese", "chmkrace", "race1", "chmkface", "chmkhair",
    "chmksize", "chmkjobs", "chmktown", "nation1", "chmkname", "ptc6yesn", "ptc9dele",
];

/// The field HUD menus play opens, including the magic and ability
/// sub-menus that HUD cache version 3 added.
pub const HUD_MENUS: [&str; 2] = ["mgcmenu", "abimenu"];

/// All PASS lines, or the first failure. `var` looks a variable up (the
/// process environment in play).
pub fn check(var: impl Fn(&str) -> Option<OsString>) -> Result<Vec<String>, String> {
    let missing: Vec<&str> = VARIABLES
        .iter()
        .copied()
        .filter(|name| var(name).is_none_or(|v| v.is_empty()))
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "front end incomplete: {} not set",
            missing.join(", ")
        ));
    }
    let path = |name: &str| PathBuf::from(var(name).unwrap());
    let file = |name: &str| -> Result<PathBuf, String> {
        let p = path(name);
        if p.is_file() {
            Ok(p)
        } else {
            Err(format!("{name}: {} is not a file", p.display()))
        }
    };
    let ctx = |name: &'static str| move |e: String| format!("{name}: {e}");
    let mut out = Vec::new();

    let art = asset_cache::ui_art::read(&file("FFXI_UI_ART")?).map_err(ctx("FFXI_UI_ART"))?;
    ui::art::UiArt::new(art.glyphs, art.pointer).map_err(ctx("FFXI_UI_ART"))?;
    let skin = asset_cache::ui_skin::read(&file("FFXI_UI_SKIN")?).map_err(ctx("FFXI_UI_SKIN"))?;
    ui::skin::WindowSkin::new(skin.images.map(|image| image.rgba)).map_err(ctx("FFXI_UI_SKIN"))?;
    out.push("PASS front end menu art: glyphs, pointer and four window textures".to_string());

    let title =
        asset_cache::ui_title::read(&file("FFXI_UI_TITLE")?).map_err(ctx("FFXI_UI_TITLE"))?;
    ui::title::TitleArt::new(title.key_art, title.logos).map_err(ctx("FFXI_UI_TITLE"))?;
    out.push(format!(
        "PASS front end title screen: key art {:016x}, logos {:016x}",
        title.key_source, title.logo_source
    ));

    let lobby =
        asset_cache::ui_lobby::read(&file("FFXI_UI_LOBBY")?).map_err(ctx("FFXI_UI_LOBBY"))?;
    let layouts = viewer::lobby_art::layout_art(&lobby).map_err(ctx("FFXI_UI_LOBBY"))?;
    for menu in LOBBY_MENUS {
        if layouts.menu(menu).is_none() {
            return Err(format!("FFXI_UI_LOBBY: lobby menu {menu} missing"));
        }
    }
    out.push(format!(
        "PASS front end lobby and creation screens: {} menus ({} drawn by lobby, select and creation), {} sheets",
        layouts.menus.len(),
        LOBBY_MENUS.len(),
        layouts.sheets.len()
    ));

    let dir = path("FFXI_UI_PREVIEW");
    let mut previews = 0;
    for race in 0..8 {
        let name = asset_cache::creation_preview::file_name(race);
        let p = dir.join(&name);
        if !p.is_file() {
            return Err(format!(
                "FFXI_UI_PREVIEW: race {race} performer {name} missing"
            ));
        }
        let cache = asset_cache::creation_preview::read(&p)
            .map_err(|e| format!("FFXI_UI_PREVIEW: {name}: {e}"))?;
        if cache.race != race {
            return Err(format!("FFXI_UI_PREVIEW: {name} holds race {}", cache.race));
        }
        for face in 0..formats::dancer::FACES {
            for hair in 0..2 {
                asset_cache::creation_preview::Preview::new(cache.clone(), face, hair).map_err(
                    |e| format!("FFXI_UI_PREVIEW: race {race} face {face} hair {hair}: {e}"),
                )?;
                previews += 1;
            }
        }
    }
    let backdrop = asset_cache::bundle::ExplorationBundle::read(&file("FFXI_UI_BACKDROP")?)
        .map_err(|e| format!("FFXI_UI_BACKDROP: {e}"))?;
    let (mesh, _) = backdrop
        .visual
        .as_ref()
        .ok_or("FFXI_UI_BACKDROP: backdrop has no visual mesh")?;
    out.push(format!(
        "PASS front end race intros: 8 race performers ({previews} face/hair previews) over the creation backdrop ({} vertices)",
        mesh.vertices.len()
    ));

    let music =
        asset_cache::ui_music::read(&file("FFXI_UI_MUSIC")?).map_err(ctx("FFXI_UI_MUSIC"))?;
    for track in asset_cache::ui_music::TRACKS {
        let stream = music
            .stream(track)
            .ok_or_else(|| format!("FFXI_UI_MUSIC: track {track} missing"))?;
        formats::bgw::decode(stream).map_err(|e| format!("FFXI_UI_MUSIC: track {track}: {e}"))?;
    }
    let sounds = asset_cache::creation_sounds::read(&file("FFXI_UI_SOUNDS")?)
        .map_err(ctx("FFXI_UI_SOUNDS"))?;
    for race in 0..8 {
        if !sounds.entries.iter().any(|e| e.race == race) {
            return Err(format!("FFXI_UI_SOUNDS: race {race} has no foley"));
        }
    }
    for e in &sounds.entries {
        sounds
            .pcm(e.race, &e.name)
            .map_err(|err| format!("FFXI_UI_SOUNDS: {}/{}: {err}", e.race, e.name))?;
    }
    out.push(format!(
        "PASS front end creation music and foley: {} tracks (8 races and nation), {} foley sounds for 8 races",
        asset_cache::ui_music::TRACKS.len(),
        sounds.entries.len()
    ));

    let sfx = asset_cache::ui_sounds::read(&file("FFXI_UI_SFX")?).map_err(ctx("FFXI_UI_SFX"))?;
    for sound in UiSound::ALL {
        sfx.pcm(sound)
            .map_err(|e| format!("FFXI_UI_SFX: {}: {e}", sound.name()))?;
    }
    out.push(format!(
        "PASS front end interface sounds: {} sounds",
        UiSound::ALL.len()
    ));

    let hud = asset_cache::ui_hud::read(&file("FFXI_UI_HUD")?).map_err(ctx("FFXI_UI_HUD"))?;
    for menu in HUD_MENUS {
        if !hud
            .menus
            .iter()
            .any(|(_, m)| formats::menu_layout::name_str(&m.name) == menu)
        {
            return Err(format!(
                "FFXI_UI_HUD: HUD menu {menu} missing (an older HUD cache; rebake it)"
            ));
        }
    }
    let field = viewer::lobby_art::hud_art(&hud).map_err(ctx("FFXI_UI_HUD"))?;
    out.push(format!(
        "PASS front end HUD: {} menus (magic and ability menus among them), {} status icons",
        field.layout.menus.len(),
        field.icons.len()
    ));
    // re732: the owned item records are optional; when named, they must
    // decode and the HUD cache must hold the item windows (version 4).
    if let Some(items) = var("FFXI_UI_ITEMS").filter(|v| !v.is_empty()) {
        let items = asset_cache::ui_items::read(&PathBuf::from(items))
            .and_then(|i| viewer::lobby_art::item_art(&i))
            .map_err(ctx("FFXI_UI_ITEMS"))?;
        for menu in asset_cache::ui_hud::ITEM_MENUS {
            if field.menu(menu).is_none() {
                return Err(format!(
                    "FFXI_UI_ITEMS: HUD menu {menu} missing (the item windows need HUD cache v4; rebake it)"
                ));
            }
        }
        out.push(format!(
            "PASS front end item windows: {} owned item records, {} item/equipment window records",
            items.len(),
            asset_cache::ui_hud::ITEM_MENUS.len()
        ));
    }

    let messages = asset_cache::ui_combat::read_messages(&file("FFXI_UI_BATTLEMSG")?)
        .map_err(ctx("FFXI_UI_BATTLEMSG"))?;
    let colours = asset_cache::ui_combat::read_colours(&file("FFXI_UI_NAMECOL")?)
        .map_err(ctx("FFXI_UI_NAMECOL"))?;
    out.push(format!(
        "PASS front end battle messages and name colours: {} message templates, {} name colours",
        messages.entries.len(),
        colours.names.len()
    ));

    let zone = asset_cache::zone_music::ZoneMusic::open(&file("FFXI_ZONE_MUSIC")?)
        .map_err(ctx("FFXI_ZONE_MUSIC"))?;
    let rows = asset_cache::zone_music::table();
    let wanted = asset_cache::zone_music::tracks(&rows);
    for track in &wanted {
        zone.decode(*track)
            .map_err(|e| format!("FFXI_ZONE_MUSIC: track {track}: {e}"))?;
    }
    out.push(format!(
        "PASS front end zone music: {} areas, all {} table tracks decode ({} cached)",
        rows.len(),
        wanted.len(),
        zone.tracks().count()
    ));

    let cast = asset_cache::original_cast::read(&file("FFXI_CAST_MOTIONS")?)
        .map_err(|e| format!("FFXI_CAST_MOTIONS: {e}"))?;
    for race in formats::pc_tables::LookRace::ALL {
        if !cast.entries.iter().any(|(r, _)| *r == race) {
            return Err(format!(
                "FFXI_CAST_MOTIONS: race {race:?} has no cast motions"
            ));
        }
    }
    out.push(format!(
        "PASS front end cast motions: {} race families over 8 races",
        cast.entries.len()
    ));

    let numbers = var("FFXI_DAMAGE_NUMBERS").unwrap();
    if !matches!(numbers.to_str(), Some("1" | "2")) {
        return Err(format!(
            "FFXI_DAMAGE_NUMBERS is {numbers:?}; damage numbers need 1 or 2"
        ));
    }
    out.push(format!(
        "PASS front end damage numbers: on (FFXI_DAMAGE_NUMBERS={})",
        numbers.to_string_lossy()
    ));
    if let Some(line) = check_scenery(&var)? {
        out.push(line);
    }
    if let Some(line) = check_game_font(&var)? {
        out.push(line);
    }
    if let Some(line) = check_action_motions(&var)? {
        out.push(line);
    }
    if let Some(line) = check_monster_skill_motions(&var)? {
        out.push(line);
    }
    if let Some(line) = check_action_effects(&var)? {
        out.push(line);
    }
    if let Some(line) = check_battle_effects(&var)? {
        out.push(line);
    }
    Ok(out)
}

/// The optional owned action effects cache (`FFXI_ACTION_EFFECTS`) and its
/// extra cache (`FFXI_ACTION_EFFECTS_EXTRA`, joined as play joins it, the
/// main cache's entry winning). `None` when the main cache is not set; set,
/// each must read (play leaves an unreadable extra cache out; this check
/// does not).
pub fn check_action_effects(
    var: impl Fn(&str) -> Option<OsString>,
) -> Result<Option<String>, String> {
    use asset_cache::action_effects::Cache;
    const ENV: &str = "FFXI_ACTION_EFFECTS";
    const EXTRA: &str = "FFXI_ACTION_EFFECTS_EXTRA";
    let Some(path) = var(ENV).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    let mut cache = Cache::read(std::path::Path::new(&path)).map_err(|e| format!("{ENV}: {e}"))?;
    let main = cache.entries.len();
    let extra = match var(EXTRA).filter(|v| !v.is_empty()) {
        Some(path) => {
            let extra =
                Cache::read(std::path::Path::new(&path)).map_err(|e| format!("{EXTRA}: {e}"))?;
            let n = extra.entries.len();
            format!(
                ", {} of {n} extra entries joined",
                crate::effects::join_extra(&mut cache, extra)
            )
        }
        None => String::new(),
    };
    cache
        .validate()
        .map_err(|e| format!("{ENV}: merged: {e}"))?;
    Ok(Some(format!(
        "PASS front end action effects: {main} entries{extra}, {} in all",
        cache.entries.len()
    )))
}

/// The optional battle effects caches (`FFXI_BATTLE_EFFECTS`, a path list
/// merged by key, the first cache's entry winning). `None` when not set; set,
/// every cache must read and the merged set must build the runtime.
pub fn check_battle_effects(
    var: impl Fn(&str) -> Option<OsString>,
) -> Result<Option<String>, String> {
    const ENV: &str = "FFXI_BATTLE_EFFECTS";
    let Some(paths) = var(ENV).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    let (caches, read, merged) =
        crate::effects::battle::BattleEffects::check(&paths).map_err(|e| format!("{ENV}: {e}"))?;
    Ok(Some(format!(
        "PASS front end battle effects: {caches} caches, {merged} routines ({} entries shadowed by an earlier cache)",
        read - merged
    )))
}

/// re717: the optional monster TP move body clip cache. `None` when it is
/// not set; set, it must read and hold the clips of every model the monster
/// skill table's species render with.
pub fn check_monster_skill_motions(
    var: impl Fn(&str) -> Option<OsString>,
) -> Result<Option<String>, String> {
    const ENV: &str = "FFXI_MONSTER_SKILL_MOTIONS";
    let Some(path) = var(ENV).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    let motions = asset_cache::monster_skill_motions::read(std::path::Path::new(&path))
        .map_err(|e| format!("{ENV}: {e}"))?;
    let rows = asset_cache::monster_models::table().map_err(|e| format!("{ENV}: {e}"))?;
    let table = world_core::monster_skills::table();
    for (species, _) in &table.species {
        let row = asset_cache::monster_models::lookup(&rows, species)
            .ok_or_else(|| format!("{ENV}: {species} has no monster model row"))?;
        if motions.model(row.identity).is_none() {
            return Err(format!("{ENV}: no clips for {species}'s model"));
        }
    }
    let clips: usize = motions
        .models
        .iter()
        .flat_map(|m| m.files.iter().map(|(_, c)| c.len()))
        .sum();
    Ok(Some(format!(
        "PASS front end monster skill motions: {} models, {clips} clips for {} species",
        motions.models.len(),
        table.species.len()
    )))
}

/// re714: the optional action body clip cache. `None` when it is not set;
/// set, it must read and hold every race.
pub fn check_action_motions(
    var: impl Fn(&str) -> Option<OsString>,
) -> Result<Option<String>, String> {
    const ENV: &str = "FFXI_ACTION_MOTIONS";
    let Some(path) = var(ENV).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    let motions = asset_cache::action_motions::read(std::path::Path::new(&path))
        .map_err(|e| format!("{ENV}: {e}"))?;
    for race in formats::pc_tables::LookRace::ALL {
        if motions.race(race).is_none() {
            return Err(format!("{ENV}: race {race:?} has no action motions"));
        }
    }
    let families: usize = motions
        .races
        .iter()
        .map(|r| r.families.len())
        .max()
        .unwrap_or(0);
    Ok(Some(format!(
        "PASS front end action motions: 8 races, {families} op 0x05 clip families"
    )))
}

/// re840: the optional owned font cache. `None` when it is not set.
pub fn check_game_font(var: impl Fn(&str) -> Option<OsString>) -> Result<Option<String>, String> {
    let Some(path) = var(viewer::game_font::ENV).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    let bytes = viewer::game_font::read(std::path::Path::new(&path))
        .map_err(|e| format!("{}: {e}", viewer::game_font::ENV))?;
    let font = ui::font::OwnedFont::decode(&bytes)?;
    Ok(Some(format!(
        "PASS front end owned font: {} text glyphs, {} name glyphs ({} bytes)",
        font.text.glyphs.len(),
        font.name.glyphs.len(),
        bytes.len()
    )))
}

/// re713: the optional title scenery list. `None` when it is not set.
pub fn check_scenery(var: impl Fn(&str) -> Option<OsString>) -> Result<Option<String>, String> {
    let Some(list) = var(viewer::title_scenery::ENV).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    let ctx = |e: String| format!("{}: {e}", viewer::title_scenery::ENV);
    let shots = viewer::title_scenery::read(std::path::Path::new(&list)).map_err(ctx)?;
    let mut triangles = 0;
    for (index, shot) in shots.iter().enumerate() {
        let prepared = viewer::title_scenery::prepare(index, shot)
            .map_err(|e| ctx(format!("shot {index} ({}): {e}", shot.name)))?;
        triangles += prepared.visual.0.indices.len() / 3;
    }
    Ok(Some(format!(
        "PASS front end title scenery: {} engine-authored shots, every bundle reads with a visual mesh ({triangles} triangles in all, one resident at a time)",
        shots.len()
    )))
}

/// The process environment form of [`check`].
pub fn check_environment() -> Result<Vec<String>, String> {
    check(|name| std::env::var_os(name))
}

/// The number of PASS lines a complete front end prints.
#[cfg(test)]
pub const PASS_LINES: usize = 11;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::path::Path;

    fn lookup<'a>(
        map: &'a HashMap<&'static str, OsString>,
    ) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| map.get(name).cloned()
    }

    fn full(dir: &Path) -> HashMap<&'static str, OsString> {
        VARIABLES
            .iter()
            .map(|name| {
                let value = if *name == "FFXI_DAMAGE_NUMBERS" {
                    OsString::from("1")
                } else {
                    dir.join(name.to_lowercase()).into_os_string()
                };
                (*name, value)
            })
            .collect()
    }

    #[test]
    fn every_front_end_variable_is_required() {
        let dir = std::env::temp_dir();
        let error = check(lookup(&HashMap::new())).unwrap_err();
        assert!(error.starts_with("front end incomplete: FFXI_UI_ART, FFXI_UI_SKIN"));
        assert!(error.contains("FFXI_DAMAGE_NUMBERS"));
        for name in VARIABLES {
            let mut map = full(&dir);
            map.remove(name);
            assert_eq!(
                check(lookup(&map)).unwrap_err(),
                format!("front end incomplete: {name} not set"),
            );
            map.insert(name, OsString::new());
            assert_eq!(
                check(lookup(&map)).unwrap_err(),
                format!("front end incomplete: {name} not set"),
            );
        }
    }

    #[test]
    fn a_missing_or_invalid_front_end_file_fails_naming_its_variable() {
        let dir = tempfile_dir("frontend-inputs-missing");
        let map = full(&dir);
        // Nothing exists: the first file named fails.
        assert!(check(lookup(&map))
            .unwrap_err()
            .starts_with("FFXI_UI_ART: "));
        // A present but invalid cache fails by its decoder, not silently.
        std::fs::write(dir.join("ffxi_ui_art"), b"FFXIUIAR not a cache").unwrap();
        let error = check(lookup(&map)).unwrap_err();
        assert!(error.starts_with("FFXI_UI_ART: "), "{error}");
        assert!(!error.contains("not a file"), "{error}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_check_lists_the_owned_menus_play_draws() {
        assert_eq!(VARIABLES.len(), 15);
        assert_eq!(VARIABLES[14], "FFXI_DAMAGE_NUMBERS");
        for screen in [
            "chmkrace", "chmkface", "chmkhair", "chmksize", "chmkjobs", "chmkname",
        ] {
            assert!(LOBBY_MENUS.contains(&screen));
        }
        assert_eq!(HUD_MENUS, ["mgcmenu", "abimenu"]);
    }

    /// Owned data: with every front-end variable naming the private caches
    /// (`FFXI_FRONTEND_CHECK=1` plus the variables), every PASS line prints.
    #[test]
    fn owned_front_end_caches_pass_when_supplied() {
        if std::env::var_os("FFXI_FRONTEND_CHECK").is_none() {
            return;
        }
        let lines = check_environment().unwrap();
        let scenery = std::env::var_os(viewer::title_scenery::ENV).is_some();
        let font = std::env::var_os(viewer::game_font::ENV).is_some();
        assert_eq!(
            lines.len(),
            PASS_LINES + usize::from(scenery) + usize::from(font)
        );
        assert!(lines.iter().all(|l| l.starts_with("PASS front end ")));
    }

    #[test]
    fn the_owned_font_cache_is_optional_and_checked_when_set() {
        let none = |_: &str| None;
        assert_eq!(check_game_font(none), Ok(None));
        let dir = tempfile_dir("re840-frontend-font");
        let path = dir.join("font.ui");
        std::fs::write(&path, b"FFXIUIFN broken").unwrap();
        let mut map = HashMap::new();
        map.insert(viewer::game_font::ENV, path.clone().into_os_string());
        let error = check_game_font(lookup(&map)).unwrap_err();
        assert!(error.starts_with("FFXI_UI_GAME_FONT: "), "{error}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_action_motion_cache_is_optional_and_checked_when_set() {
        let none = |_: &str| None;
        assert_eq!(check_action_motions(none), Ok(None));
        let dir = std::env::temp_dir().join(format!("re714-motions-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bad = dir.join("bad.motions");
        std::fs::write(&bad, b"not a cache").unwrap();
        let var =
            |name: &str| (name == "FFXI_ACTION_MOTIONS").then(|| bad.clone().into_os_string());
        let error = check_action_motions(var).unwrap_err();
        assert!(error.starts_with("FFXI_ACTION_MOTIONS:"), "{error}");
        let partial = dir.join("partial.motions");
        asset_cache::action_motions::write(
            &partial,
            &asset_cache::action_motions::ActionMotions {
                races: vec![asset_cache::action_motions::RaceMotions {
                    race: 1,
                    bones: 8,
                    ..Default::default()
                }],
            },
        )
        .unwrap();
        let var =
            |name: &str| (name == "FFXI_ACTION_MOTIONS").then(|| partial.clone().into_os_string());
        assert!(check_action_motions(var)
            .unwrap_err()
            .contains("has no action motions"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_monster_skill_motion_cache_is_optional_and_checked_when_set() {
        let none = |_: &str| None;
        assert_eq!(check_monster_skill_motions(none), Ok(None));
        let dir = std::env::temp_dir().join(format!("re717-motions-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bad = dir.join("bad.motions");
        std::fs::write(&bad, b"not a cache").unwrap();
        let var = |name: &str| {
            (name == "FFXI_MONSTER_SKILL_MOTIONS").then(|| bad.clone().into_os_string())
        };
        let error = check_monster_skill_motions(var).unwrap_err();
        assert!(error.starts_with("FFXI_MONSTER_SKILL_MOTIONS:"), "{error}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The action and battle effects caches are optional; set, they are read
    /// and merged as play does (the main / earlier cache winning a key), a
    /// cache past the old 4096-entry bound among them, and an unreadable one
    /// fails naming its variable.
    #[test]
    fn the_effects_caches_are_optional_and_merged_as_play_merges_them() {
        use asset_cache::action_effects::{battle, Cache, Entry};
        let none = |_: &str| None;
        assert_eq!(check_action_effects(none), Ok(None));
        assert_eq!(check_battle_effects(none), Ok(None));
        let dir = tempfile_dir("frontend-inputs-effects");
        let entry = |owner, routine| {
            let key = battle::key(owner, routine).unwrap();
            Entry {
                fire_provenance: None,
                trails: Vec::new(),
                actor_resources: None,
                cast: None,
                key,
                animation: key.action,
                slot: u32::from(key.action),
                source: 9,
                window: 3600,
                tracks: Vec::new(),
                program: None,
                particles: Default::default(),
                points: Vec::new(),
                sounds: Vec::new(),
            }
        };
        let cache = |models: std::ops::Range<u16>, routines: &[usize]| {
            let mut entries: Vec<_> = models
                .flat_map(|m| {
                    routines
                        .iter()
                        .map(move |r| entry(battle::Owner::Creature(m), *r))
                })
                .collect();
            entries.sort_by_key(|e| e.key);
            Cache { entries }
        };
        // 5,000 entries in one cache (over the old bound), a second cache
        // sharing 100 of its keys.
        let big = dir.join("big.effects");
        cache(1..1001, &[0, 1, 2, 3, 4]).write(&big).unwrap();
        let small = dir.join("small.effects");
        cache(901..1101, &[0]).write(&small).unwrap();
        let list = std::env::join_paths([&big, &small]).unwrap();
        let var = |name: &str| (name == "FFXI_BATTLE_EFFECTS").then(|| list.clone());
        assert_eq!(
            check_battle_effects(var).unwrap().unwrap(),
            "PASS front end battle effects: 2 caches, 5100 routines (100 entries shadowed by an earlier cache)"
        );
        let var = |name: &str| match name {
            "FFXI_ACTION_EFFECTS" => Some(big.clone().into_os_string()),
            "FFXI_ACTION_EFFECTS_EXTRA" => Some(small.clone().into_os_string()),
            _ => None,
        };
        assert_eq!(
            check_action_effects(var).unwrap().unwrap(),
            "PASS front end action effects: 5000 entries, 100 of 200 extra entries joined, 5100 in all"
        );
        let bad = dir.join("bad.effects");
        std::fs::write(&bad, b"not a cache").unwrap();
        let var = |name: &str| match name {
            "FFXI_ACTION_EFFECTS" => Some(big.clone().into_os_string()),
            "FFXI_ACTION_EFFECTS_EXTRA" => Some(bad.clone().into_os_string()),
            _ => None,
        };
        assert!(check_action_effects(var)
            .unwrap_err()
            .starts_with("FFXI_ACTION_EFFECTS_EXTRA: "));
        let list = std::env::join_paths([&big, &bad]).unwrap();
        let var = |name: &str| (name == "FFXI_BATTLE_EFFECTS").then(|| list.clone());
        assert!(check_battle_effects(var)
            .unwrap_err()
            .starts_with("FFXI_BATTLE_EFFECTS: "));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_title_scenery_list_is_optional_and_checked_when_set() {
        let none: HashMap<&'static str, OsString> = HashMap::new();
        assert_eq!(check_scenery(lookup(&none)), Ok(None));
        let dir = tempfile_dir("frontend-inputs-scenery");
        let list = dir.join("title.scenery");
        let mut map = HashMap::new();
        map.insert(viewer::title_scenery::ENV, list.clone().into_os_string());
        let error = check_scenery(lookup(&map)).unwrap_err();
        assert!(
            error.starts_with("FFXI_UI_SCENERY: read title scenery"),
            "{error}"
        );
        std::fs::write(
            &list,
            format!(
                "{}\nShot\tmissing.bin\t12:00\t18\t0,10,0\t5,10,0\t0,0,-40\t5,0,-40\t50\n",
                viewer::title_scenery::MAGIC
            ),
        )
        .unwrap();
        let error = check_scenery(lookup(&map)).unwrap_err();
        assert!(
            error.starts_with("FFXI_UI_SCENERY: shot 0 (Shot): "),
            "{error}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn tempfile_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        dir
    }
}
