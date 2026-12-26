//! re878: the Fishing menu, the cast, the wait and the fight window.
use super::*;

const WILLOW: u16 = 17391;
const LITTLE_WORM: u16 = 17396;

/// The fixture's Warrior in West Ronfaure (Knightwell, a whole-zone
/// fishing area) with Willow Fishing Rods and Little Worms.
pub(in crate::play) fn fishing_play(worms: u16) -> PlayState {
    super::super::tests::campaign_play_in(100, world_core::jobs::Job::Warrior, |cp| {
        assert!(cp.crafts.satchel.add(WILLOW, 9));
        assert!(cp.crafts.satchel.add(LITTLE_WORM, worms));
    })
}

fn tri(x: f32, y: f32, z: f32, s: f32) -> [glam::Vec3; 3] {
    [
        glam::Vec3::new(x - s, y, z - s),
        glam::Vec3::new(x + s, y, z - s),
        glam::Vec3::new(x, y, z + s),
    ]
}

#[test]
fn the_water_report_needs_water_within_reach_and_below() {
    let feet = glam::Vec3::new(0., 5., 0.);
    assert_eq!(water_report(&[], feet), 0);
    // Under the player, a little below the feet.
    assert_eq!(water_report(&[tri(0., 3., 0., 2.)], feet), 1);
    // Beside the shore within reach.
    assert_eq!(water_report(&[tri(REACH + 1., 3., 0., 2.)], feet), 1);
    // Too far, above the head, or far below.
    assert_eq!(water_report(&[tri(40., 3., 0., 2.)], feet), 2);
    assert_eq!(water_report(&[tri(0., 9., 0., 2.)], feet), 2);
    assert_eq!(water_report(&[tri(0., -20., 0., 2.)], feet), 2);
}

fn rows(play: &PlayState) -> (String, Vec<ui::game::ServiceChoice>) {
    match play.game_modal() {
        Some(Modal::Warp { title, rows, .. }) => (title, rows),
        other => panic!("fishing menu missing: {other:?}"),
    }
}

/// Run frames until the line's phase leaves `Waiting`.
fn wait_for_bite(play: &mut PlayState) {
    for _ in 0..200 {
        if !matches!(
            play.fishing_view.as_ref().map(|v| v.phase),
            Some(FishPhase::Waiting)
        ) {
            return;
        }
        play.update(Vec2::ZERO, 0.1);
    }
    panic!("the line never came back");
}

/// Answer every arrow until the fight ends.
fn fight(play: &mut PlayState) {
    for _ in 0..(60 * 70) {
        let arrow = match play.game_modal() {
            Some(Modal::Fishing { arrow, .. }) => arrow,
            _ => 0,
        };
        if arrow < 0 {
            play.key(KeyCode::ArrowLeft, false);
        } else if arrow > 0 {
            play.key(KeyCode::ArrowRight, false);
        }
        play.update(Vec2::ZERO, 1. / 60.);
        if !matches!(
            play.fishing_view.as_ref().map(|v| v.phase),
            Some(FishPhase::Fight(_))
        ) {
            return;
        }
    }
    panic!("the fight never ended");
}

#[test]
fn the_fishing_menu_equips_casts_and_fights_to_a_catch() {
    let mut play = fishing_play(99);
    play.open_fishing();
    let (title, r) = rows(&play);
    assert_eq!(title, "Fishing");
    assert_eq!(r.len(), 6);
    assert_eq!(r[ATTIRE_ROW].label, "Fishing attire (0 worn)");
    assert_eq!(
        r[CAST_ROW].blocker.as_deref(),
        Some("You can't fish without a rod in your hands.")
    );
    assert_eq!(
        r[SUPPLY_ROW].blocker.as_deref(),
        Some("No fishing shop in this area")
    );
    // Range: the Willow rod; Ammo: the worms.
    play.key(KeyCode::ArrowDown, false);
    play.key(KeyCode::Enter, false);
    let (title, r) = rows(&play);
    assert_eq!(title, "Range (rods)");
    assert!(r[1].label.starts_with("Willow Fishing Rod"));
    play.key(KeyCode::ArrowDown, false);
    play.key(KeyCode::Enter, false);
    assert_eq!(play.fishing.rod, WILLOW);
    play.key(KeyCode::ArrowDown, false);
    play.key(KeyCode::Enter, false);
    play.key(KeyCode::ArrowDown, false);
    play.key(KeyCode::Enter, false);
    assert_eq!(play.fishing.bait, LITTLE_WORM);
    let (_, r) = rows(&play);
    assert!(r[CAST_ROW].blocker.is_none(), "{:?}", r[CAST_ROW]);
    assert!(r[BAIT_ROW].label.contains("Little Worm (99 held)"));
    // Cast until a fish is landed: the window shows the wait, the gauge
    // and the arrows, then the catch.
    let mut caught = false;
    for _ in 0..30 {
        if play.fishing_view.is_none() {
            if play.fishing_menu.is_none() {
                play.open_fishing();
            }
            for _ in 0..5 {
                play.key(KeyCode::ArrowUp, false);
            }
            play.key(KeyCode::Enter, false);
        }
        assert!(play.fishing_view.is_some(), "{:?}", play.notice);
        assert!(play.fishing_menu.is_none());
        match play.game_modal() {
            Some(Modal::Fishing { help, max, .. }) => {
                assert!(help.starts_with("Waiting"));
                assert_eq!(max, 0);
            }
            other => panic!("{other:?}"),
        }
        // No walking while the line is out.
        let before = play.player.position;
        play.update(Vec2::new(0., 1.), 0.1);
        assert_eq!(play.player.position, before);
        wait_for_bite(&mut play);
        if let Some(FishPhase::Fight(_)) = play.fishing_view.as_ref().map(|v| v.phase) {
            match play.game_modal() {
                Some(Modal::Fishing {
                    max, limit, lines, ..
                }) => {
                    assert!(max > 0 && limit > 0);
                    assert!(
                        lines
                            .iter()
                            .any(|l| l.starts_with("Something caught the hook")
                                || l.starts_with("You feel something")
                                || l.starts_with("Something clamps")),
                        "{lines:?}"
                    );
                }
                other => panic!("{other:?}"),
            }
            fight(&mut play);
        }
        if let Some(Modal::Fishing { lines, .. }) = play.game_modal() {
            caught |= lines.iter().any(|l| l.starts_with("You caught "));
        }
        // Enter closes the result.
        play.key(KeyCode::Enter, false);
        assert!(play.fishing_view.is_none());
        if caught {
            break;
        }
    }
    assert!(caught, "no catch in 30 casts");
    assert!(play.fishing.caught > 0);
}

#[test]
fn escape_reels_in_and_slash_fish_casts() {
    let mut play = fishing_play(12);
    {
        // Equip through the host as the menu does.
        assert!(play.fish_command(FishIntent::Gear {
            rod: WILLOW,
            bait: LITTLE_WORM
        }));
    }
    assert!(play.fish_cast());
    play.key(KeyCode::Escape, false);
    match play.game_modal() {
        Some(Modal::Fishing { lines, .. }) => {
            assert!(lines.iter().any(|l| l == "You give up."), "{lines:?}")
        }
        other => panic!("{other:?}"),
    }
    play.key(KeyCode::Enter, false);
    assert!(play.fishing_view.is_none());
    // The field menu's Fish opens the menu; without gear a cast opens it.
    let mut bare = super::super::tests::campaign_play(world_core::jobs::Job::Warrior, |_| {});
    assert!(!bare.fish_cast());
    assert!(bare.fishing_menu.is_some());
    // re922: the refusal is the menu's status, and the log's own row (not
    // a field notice that would pass into the log a second time).
    match bare.game_modal() {
        Some(Modal::Warp { lines, .. }) => {
            assert!(lines[0].contains("without a rod"), "{lines:?}")
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(bare.notice, None);
    let rows = bare.battle_rows(8);
    assert_eq!(
        rows.iter().filter(|l| l.contains("without a rod")).count(),
        1,
        "{rows:?}"
    );
}

/// Opt-in capture of the Fishing menu, the line, the fight gauge, a catch
/// and a skill-up (FFXI_FISHING_CAPTURE=<new dir>, with the package's
/// FFXI_UI_SKIN / FFXI_UI_ART / FFXI_UI_BATTLEMSG).
#[test]
fn fishing_capture() {
    let Some(output) = std::env::var_os("FFXI_FISHING_CAPTURE") else {
        return;
    };
    let out = std::path::PathBuf::from(output);
    assert!(!out.exists(), "capture output must be exclusive");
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
            area: "West Ronfaure".into(),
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
            for (i, c) in p[..3].iter_mut().enumerate() {
                // A water-blue backdrop under the windows.
                let back = [28u32, 52, 74][i];
                *c = ((u32::from(*c) * a + back * (255 - a)) / 255) as u8;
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
        let mut lines: Vec<String> = match play.game_modal() {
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
            Some(m @ Modal::Fishing { .. }) => vec![format!("{m:?}")],
            _ => vec![],
        };
        lines.push("-- log --".into());
        lines.extend(play.battle.entries().iter().map(|e| e.kind.line()));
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
                    lines.push(format!(
                        "owned: {}",
                        l.iter()
                            .map(|l| formats::text_codes::strip(l))
                            .collect::<Vec<_>>()
                            .join(" ")
                    ));
                }
            }
        }
        std::fs::write(out.join(format!("{name}.txt")), lines.join("\n")).unwrap();
    };
    let mut play = fishing_play(99);
    play.log_name = Some("Aldric".into());
    assert!(play.fish_command(FishIntent::Gear {
        rod: WILLOW,
        bait: LITTLE_WORM
    }));
    play.notice = None;
    play.open_fishing();
    capture(&play, "1-menu", false);
    capture(&play, "1-menu-modern", true);
    let mut fought = false;
    let mut skilled = false;
    for _ in 0..80 {
        play.fishing_menu = None;
        if !play.fish_cast() {
            break;
        }
        if !fought {
            capture(&play, "2-cast-waiting", false);
        }
        wait_for_bite(&mut play);
        if let Some(FishPhase::Fight(_)) = play.fishing_view.as_ref().map(|v| v.phase) {
            // Let an arrow show, then capture the gauge.
            for _ in 0..240 {
                play.update(Vec2::ZERO, 1. / 60.);
                if matches!(play.game_modal(), Some(Modal::Fishing { arrow, .. }) if arrow != 0) {
                    break;
                }
            }
            if !fought {
                capture(&play, "3-fight-classic", false);
                capture(&play, "3-fight-modern", true);
                fought = true;
            }
            fight(&mut play);
        }
        let lines = match play.game_modal() {
            Some(Modal::Fishing { lines, .. }) => lines,
            _ => vec![],
        };
        if lines.iter().any(|l| l.starts_with("You caught ")) {
            let skill = lines.iter().any(|l| l.contains("fishing skill rises"));
            if skill && !skilled {
                capture(&play, "4-caught-skillup-classic", false);
                capture(&play, "4-caught-skillup-modern", true);
                skilled = true;
            } else if !skill && !out.join("4-caught.png").exists() {
                capture(&play, "4-caught", false);
            }
        }
        play.key(KeyCode::Enter, false);
        if skilled && fought {
            break;
        }
    }
    assert!(fought && skilled, "fought {fought} skilled {skilled}");
    play.open_fishing();
    capture(&play, "5-menu-after", false);
}

/// re916: a hook with `outcome`, a fish or (`monster`) a monster.
fn hooked(outcome: world_core::fishing::Outcome, monster: bool) -> Option<fish::Hook> {
    Some(fish::Hook {
        catch: if monster {
            fish::Catch::Monster { id: 0x0106_4001 }
        } else {
            fish::Catch::Fish { id: 4401, count: 1 }
        },
        level: 10,
        size: u8::from(monster),
        legendary: false,
        stamina: 100,
        regen: 128,
        movement: 10,
        attack: 100,
        heal: 10,
        delay: 10,
        time_limit: 60,
        sense: fish::Sense::Good,
        special: 10,
        outcome,
        length: 0,
        weight: 0,
    })
}

#[test]
fn fight_ends_and_pulls_map_to_the_owned_routines() {
    use world_core::fishing::{Lost, Outcome};
    // re916: a landed monster comes up (`fsh5`); one that gets away does
    // not.
    assert_eq!(
        result_show(FightEnd::Landed, hooked(Outcome::Lands, true)),
        Show::Monster
    );
    assert_eq!(
        result_show(FightEnd::Landed, hooked(Outcome::LineSnaps, true)),
        Show::LineBreaks
    );
    assert_eq!(result_show(FightEnd::GaveUp, None), Show::Stop);
    // re882: LandSandBoat's fishing animations as the client names them.
    assert_eq!(
        result_show(FightEnd::Landed, hooked(Outcome::Lands, false)),
        Show::Caught
    );
    assert_eq!(
        result_show(FightEnd::Landed, hooked(Outcome::RodBreaks, false)),
        Show::RodBreaks
    );
    assert_eq!(
        result_show(FightEnd::Landed, hooked(Outcome::LineSnaps, false)),
        Show::LineBreaks
    );
    assert_eq!(
        result_show(
            FightEnd::Landed,
            hooked(Outcome::Lost(Lost::TooSmall), false)
        ),
        Show::Stop
    );
    assert_eq!(
        result_show(FightEnd::TimeUp, hooked(Outcome::Lands, false)),
        Show::Stop
    );
    assert_eq!(
        result_show(FightEnd::GaveUp, hooked(Outcome::Lands, false)),
        Show::Stop
    );
    assert_eq!(fight_show(None, false), Show::Bite);
    assert_eq!(fight_show(None, true), Show::Fight);
    assert_eq!(fight_show(Some(Dir::Left), false), Show::PullLeft);
    assert_eq!(fight_show(Some(Dir::Right), true), Show::PullRight);
    // The float's height: the nearest drawn water below the feet.
    let feet = glam::Vec3::new(0., 5., 0.);
    assert_eq!(water_drop(&[], feet), DEFAULT_DROP);
    assert!((water_drop(&[tri(0., 3., 0., 2.), tri(4., 2., 0., 1.)], feet) - 2.).abs() < 1e-5);
}

#[test]
fn the_body_shows_the_cast_bite_fight_and_result_with_the_rod() {
    let mut play = fishing_play(99);
    assert!(play.fish_command(FishIntent::Gear {
        rod: WILLOW,
        bait: LITTLE_WORM
    }));
    assert!(play.fishing_pose().is_none());
    let mut seen = std::collections::BTreeSet::new();
    let mut results = std::collections::BTreeSet::new();
    for _ in 0..30 {
        assert!(play.fish_cast());
        let pose = play.fishing_pose().unwrap();
        assert_eq!(pose.show, Show::Cast);
        // The Willow Fishing Rod: model 10.
        assert_eq!(pose.rod, Some(10));
        play.update(Vec2::ZERO, 0.5);
        assert!(play.fishing_pose().unwrap().ticks > 20.);
        wait_for_bite(&mut play);
        let show = play.fishing_pose().unwrap().show;
        seen.insert(show);
        if matches!(
            play.fishing_view.as_ref().map(|v| v.phase),
            Some(FishPhase::Fight(_))
        ) {
            assert_eq!(show, Show::Bite);
            for _ in 0..(60 * 70) {
                let (phase, arrow) = play.verification_fish_phase();
                if phase != "fight" {
                    break;
                }
                let show = play.fishing_pose().unwrap().show;
                seen.insert(show);
                match arrow {
                    -1 => assert_eq!(show, Show::PullLeft),
                    1 => assert_eq!(show, Show::PullRight),
                    _ => assert!(matches!(show, Show::Bite | Show::Fight)),
                }
                play.verification_fish_answer();
                play.update(Vec2::ZERO, 1. / 60.);
            }
        }
        let result = play.fishing_pose().unwrap();
        assert!(result.show.ends(), "{result:?}");
        results.insert(result.show);
        // The result plays out after the window closes, then ends.
        play.key(KeyCode::Enter, false);
        assert!(play.fishing_view.is_none());
        assert!(play.fishing_pose().is_some());
        for _ in 0..16 {
            play.update(Vec2::ZERO, 1.);
        }
        assert!(play.fishing_pose().is_none());
        if results.contains(&Show::Caught) && seen.contains(&Show::Fight) {
            break;
        }
    }
    assert!(results.contains(&Show::Caught), "{results:?}");
    assert!(
        seen.contains(&Show::Fight)
            && (seen.contains(&Show::PullLeft) || seen.contains(&Show::PullRight)),
        "{seen:?}"
    );
    // Reeling in shows the stop; walking away ends the show.
    assert!(play.fish_cast());
    play.key(KeyCode::Escape, false);
    assert_eq!(play.fishing_pose().unwrap().show, Show::Stop);
    play.key(KeyCode::Enter, false);
    play.update(Vec2::new(0., 1.), 0.5);
    play.update(Vec2::new(0., 1.), 0.5);
    assert!(play.fishing_pose().is_none());
}

/// re922 (v135 captures: "You caught a monster!Enemy 01067001 encounter
/// started." beside "Stag Crab encounter started."): a hooked monster's
/// lines are in the log once each, each its own row, the monster by its
/// name (never a raw entity id); the fishing window shows them the same
/// way, and no field notice repeats them.
#[test]
fn a_hooked_monster_is_logged_once_by_name_one_line_each() {
    let mut play = fishing_play(99);
    assert!(play.fish_command(FishIntent::Gear {
        rod: WILLOW,
        bait: LITTLE_WORM
    }));
    let now = std::time::Instant::now();
    for cast in 0..400 {
        let since = play.battle.entries().back().map(|e| e.sequence);
        assert!(play.fish_cast(), "cast {cast}: {:?}", play.battle_rows(4));
        assert_eq!(play.notice, None);
        wait_for_bite(&mut play);
        fight(&mut play);
        play.settle_notice(now, false);
        let window = match play.game_modal() {
            Some(Modal::Fishing { lines, .. }) => lines,
            other => panic!("{other:?}"),
        };
        if !window.iter().any(|l| l == "You caught a monster!") {
            play.key(KeyCode::Enter, false);
            continue;
        }
        let pushed = play.fish_lines(since);
        let rows = play.battle_rows(pushed.len() + 4);
        for l in window.iter().chain(&pushed).chain(&rows) {
            assert!(!l.contains("Enemy 0"), "a raw id: {l:?} in {rows:?}");
        }
        let started: Vec<_> = rows
            .iter()
            .filter(|l| l.ends_with("encounter started."))
            .collect();
        assert_eq!(started.len(), 1, "{rows:?}");
        let name = started[0].trim_end_matches(" encounter started.");
        assert!(
            world_core::fishing::extras::zone_mobs(100).any(|m| m.name == name),
            "{name:?}"
        );
        assert_eq!(
            rows.iter()
                .filter(|l| l.contains("You caught a monster!"))
                .count(),
            1,
            "{rows:?}"
        );
        assert!(
            rows.contains(&"You caught a monster!".to_string()),
            "{rows:?}"
        );
        // Each message is its own row: no row holds two sentences.
        for r in &rows {
            assert!(!r.contains("!You") && !r.contains("! You"), "{rows:?}");
        }
        // The passing of time adds nothing more to the log.
        play.key(KeyCode::Enter, false);
        play.settle_notice(now + super::notices::NOTICE_LIFE * 2, false);
        assert_eq!(play.battle_rows(pushed.len() + 4), rows);
        return;
    }
    panic!("no monster in 400 casts");
}

/// Two triangles: the rectangle x0..x1, z0..z1 at height y.
fn rect(x0: f32, x1: f32, z0: f32, z1: f32, y: f32) -> [[glam::Vec3; 3]; 2] {
    let v = |x, z| glam::Vec3::new(x, y, z);
    [
        [v(x0, z0), v(x1, z0), v(x1, z1)],
        [v(x0, z0), v(x1, z1), v(x0, z1)],
    ]
}

/// re922 (v135 Port San d'Oria capture: the float and line on the
/// pavement beside the angler, the canal 1.2 m east and 5.55 m down): the
/// float lands on the water the cast was allowed by, the angler turned to
/// face it; facing the water keeps the heading; no water near is no spot.
#[test]
fn the_float_lands_on_the_water_the_cast_found() {
    let feet = glam::Vec3::new(-36.75, 4., -63.);
    // A canal from 1.2 m east of the feet, 8 m wide, 5.55 m down.
    let canal = rect(-35.55, -27.55, -80., -46., -1.55);
    let east = std::f32::consts::FRAC_PI_2;
    let on_water = |s: CastSpot| {
        let p = glam::Vec2::new(feet.x, feet.z)
            + glam::Vec2::new(s.heading.sin(), s.heading.cos()) * s.reach;
        let tris: Vec<&[glam::Vec3; 3]> = canal.iter().collect();
        water_height(&tris, p).is_some_and(|y| (feet.y - y - s.drop).abs() < 1e-3)
    };
    assert_eq!(water_report(&canal, feet), 1);
    // Facing away (west) as in the capture: turned east, onto the canal,
    // past the rod's tip.
    let s = cast_spot(&canal, feet, -east, &|_, _| true).unwrap();
    assert!((s.heading - east).abs() < 0.05, "{s:?}");
    assert!(s.reach >= FLOAT_MIN && s.reach <= FLOAT_MAX, "{s:?}");
    assert!((s.drop - 5.55).abs() < 1e-3, "{s:?}");
    assert!(on_water(s), "{s:?}");
    // Facing it at an angle (north-east): the facing is kept.
    let ne = std::f32::consts::FRAC_PI_4;
    let s = cast_spot(&canal, feet, ne, &|_, _| true).unwrap();
    assert_eq!(s.heading, ne);
    assert!(s.reach >= FLOAT_MIN && on_water(s), "{s:?}");
    // Facing along the shore (south, +z... here -z is south): no water
    // along it, so turned to the water.
    let s = cast_spot(&canal, feet, std::f32::consts::PI, &|_, _| true).unwrap();
    assert!((s.heading - east).abs() < 0.05 && on_water(s), "{s:?}");
    // A narrow ditch running north-south 1 m east: the float lands in it,
    // as far out along it as the minimum allows.
    let ditch = rect(-35.75, -35.25, -80., -46., 3.);
    let s = cast_spot(&ditch, feet, -east, &|_, _| true).unwrap();
    let q = glam::Vec2::new(feet.x, feet.z)
        + glam::Vec2::new(s.heading.sin(), s.heading.cos()) * s.reach;
    assert!((-35.75..=-35.25).contains(&q.x), "{s:?} {q:?}");
    assert!(s.reach >= FLOAT_MIN && (s.drop - 1.).abs() < 1e-3, "{s:?}");
    // A pool 1 m across, 1 m east: nearer than the minimum, the float
    // lands in it all the same.
    let pool = rect(-35.75, -34.75, -63.5, -62.5, 3.);
    let s = cast_spot(&pool, feet, -east, &|_, _| true).unwrap();
    assert!((s.heading - east).abs() < 0.05, "{s:?}");
    assert!(
        s.reach > 0.9 && s.reach < 2.1 && (s.drop - 1.).abs() < 1e-3,
        "{s:?}"
    );
    // Standing over the water: a spot on it.
    let pond = rect(-50., -20., -80., -40., 3.5);
    let s = cast_spot(&pond, feet, 0.3, &|_, _| true).unwrap();
    assert_eq!(s.heading, 0.3);
    assert!(s.reach >= FLOAT_MIN && (s.drop - 0.5).abs() < 1e-3, "{s:?}");
    // re922 (the v135 Port San d'Oria walk): the water layer runs on under
    // the quay the angler stands on; only the open canal east of x =
    // -35.55 counts, so facing west turns east.
    let under = rect(-50., -27.55, -80., -46., -1.55);
    let quay = |q: glam::Vec2, _: f32| q.x > -35.55;
    let s = cast_spot(&under, feet, -east, &quay).unwrap();
    assert!((s.heading - east).abs() < 0.05, "{s:?}");
    assert!(s.reach >= FLOAT_MIN && feet.x + s.reach > -35.55, "{s:?}");
    // With no cover, west is water too and the facing is kept.
    let s = cast_spot(&under, feet, -east, &|_, _| true).unwrap();
    assert!(
        (s.heading - (std::f32::consts::TAU - east)).abs() < 1e-4,
        "{s:?}"
    );
    // Out of reach, above the feet or far below: no spot.
    assert!(cast_spot(&rect(0., 10., -80., -46., -1.55), feet, east, &|_, _| true).is_none());
    assert!(cast_spot(
        &rect(-35.55, -27.55, -80., -46., 6.),
        feet,
        east,
        &|_, _| true
    )
    .is_none());
    assert!(cast_spot(
        &rect(-35.55, -27.55, -80., -46., -20.),
        feet,
        east,
        &|_, _| true
    )
    .is_none());
    assert!(cast_spot(&[], feet, east, &|_, _| true).is_none());
}

/// re922: while the cast shows, the body faces the float and the float's
/// spot goes to the drawn pose (on the water, in actor space).
#[test]
fn the_angler_faces_the_float_while_the_cast_shows() {
    let mut play = fishing_play(99);
    assert!(play.fish_command(FishIntent::Gear {
        rod: WILLOW,
        bait: LITTLE_WORM
    }));
    let feet = play.player.position;
    let heading = play.player.heading;
    // Water 2 m to the player's right (beside, not ahead), 2 m down.
    let right = glam::Vec2::new(
        (heading - std::f32::consts::FRAC_PI_2).sin(),
        (heading - std::f32::consts::FRAC_PI_2).cos(),
    );
    let c = glam::Vec2::new(feet.x, feet.z) + right * 7.;
    let mut water = Vec::new();
    for t in rect(c.x - 5., c.x + 5., c.y - 5., c.y + 5., feet.y - 2.) {
        water.push(t);
    }
    play.fishing_water = water;
    assert_eq!(play.fishing_heading(), None);
    assert!(play.fish_cast(), "{:?}", play.battle_rows(3));
    let want = cast_spot(&play.fishing_water, feet, heading, &|_, _| true).unwrap();
    assert_eq!(play.fishing_heading(), Some(want.heading));
    let pose = play.fishing_pose().unwrap();
    assert_eq!(pose.reach, Some(want.reach));
    assert!((pose.drop - 2.).abs() < 1e-3, "{pose:?}");
    let (_, rotation, _) = play.actor_model().to_scale_rotation_translation();
    let forward = rotation * glam::Vec3::Z;
    let to = glam::Vec2::new(want.heading.sin(), want.heading.cos());
    assert!(glam::Vec2::new(forward.x, forward.z).dot(to) > 0.99);
    // The host's own heading is unchanged.
    assert_eq!(play.player.heading, heading);
}
