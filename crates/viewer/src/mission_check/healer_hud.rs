//! Earned re194 profile: cold host projection into owned HUD art. No state grants.
use super::*;
use std::path::Path;

#[test]
fn earned_healer_owned_hud_survives_cold_continue() {
    let Some(output) = std::env::var_os("FFXI_EARNED_HEALER_HUD_OUTPUT") else {
        return;
    };
    let source = std::env::var_os("FFXI_EARNED_HEALER_PROFILE").expect("earned profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("catalog required");
    let connections = std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("connections required");
    let hud_path = std::env::var_os("FFXI_UI_HUD").expect("owned HUD cache required");
    let output = Path::new(&output);
    assert!(!output.exists());
    let parent = output.parent().unwrap().canonicalize().unwrap();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!parent.starts_with(repo));
    std::fs::create_dir(output).unwrap();
    let source = Path::new(&source);
    let profile = output.join("profile-copy");
    let originals = super::saved_battlefield::copy_profile(source, &profile).unwrap();
    std::fs::write(output.join("report.txt"), "INCOMPLETE\n").unwrap();
    let graph = Arc::new(world_host::connections::Graph::read(Path::new(&connections)).unwrap());
    let mut areas = Areas {
        choices: crate::area_catalog::read(Path::new(&catalog)).unwrap(),
        by_zone: HashMap::new(),
        graph,
        outfit: false,
    };
    let (host, _) = areas.continued(&profile, 100).unwrap();
    let checkpoint = host.checkpoint();
    let state = host.state();
    let career = state.career;
    let healer = world_core::party::Member::SanDoriaHealer;
    let progress = career
        .progress(
            world_core::jobs::Job::Warrior,
            world_core::job_content::rules_for(career).unwrap(),
        )
        .unwrap();
    assert_eq!(
        (state.cop.completed(), progress.level, progress.total_xp),
        (2, 1, 295)
    );
    assert_eq!(
        state.area_objective.phase(),
        world_core::area_objective::Phase::Claimed
    );
    assert!(career.party().is_active(healer));
    assert!(!state.party_battle.used());
    let hp = state.health.hp;
    let mp = state.magic.mana;
    let caps = world_core::resources::caps(career);
    let mut rows = vec![ui::field::Member {
        name: "Traveler".into(),
        hp: (hp.into(), caps.hp.into()),
        mp: (mp.into(), caps.mp.into()),
        ..Default::default()
    }];
    crate::play::test_field_companions(&mut rows, career, state.party_battle);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].hp, (0, 0));
    assert_eq!(
        rows[1].mp,
        (
            career.healer_companion_mp().into(),
            world_core::party::HEALER_MP_CAP.into()
        )
    );
    let name = rows[1].name.clone();
    drop(host);
    let (fresh, _) = areas.continued(&profile, 100).unwrap();
    assert_eq!(fresh.checkpoint(), checkpoint);
    let cache = asset_cache::ui_hud::read(Path::new(&hud_path)).unwrap();
    let art = Arc::new(viewer::lobby_art::hud_art(&cache).unwrap());
    let mut hud = ui::game::GameHud::new(crate::load_font().unwrap()).unwrap();
    hud.set_field_art(Some(art));
    hud.set_field(ui::field::FieldState {
        party: rows,
        ..Default::default()
    });
    let model = ui::game::Model {
        gil: None,
        modal: None,
        name: "Traveler".into(),
        job: "Warrior".into(),
        hp: (hp, caps.hp),
        mp: (mp, caps.mp),
        tp: 0,
        exp: None,
        status: String::new(),
        message: None,
        target: None,
        objective: String::new(),
        objective_detail: String::new(),
        chat: vec![],
    };
    for (width, height) in [(640, 480), (1280, 720)] {
        let canvas = hud
            .update(model.clone(), (width, height), 1.)
            .unwrap()
            .clone();
        let shown = hud.visible_lines();
        assert!(shown.iter().any(|s| s == &name));
        assert!(shown.iter().filter(|s| *s == "--").count() >= 2);
        renderer::OffscreenFrame {
            width,
            height,
            bytes_per_row: width * 4,
            pixels: canvas.pixels,
        }
        .write_png(&output.join(format!("healer-{width}x{height}.png")))
        .unwrap();
    }
    for (path, bytes) in originals {
        assert_eq!(std::fs::read(source.join(path)).unwrap(), bytes);
    }
    std::fs::write(output.join("report.txt"), format!("PASS\nEarned re194 source; actual host cold Continue twice, exact checkpoint; CoP2 WAR1 XP295 Field Practice claimed, active legacy healer, no party battle pack. Owned HUD CPU captures at 640x480 and 1280x720 show {name}, actual tracked MP, and unknown HP/TP as --. Source unchanged; no gameplay mutation. Prior earned provenance requires the re170/re176/re181b/re194 archives. CPU HUD captures do not establish a live-world GPU camera or original server behavior.\n")).unwrap();
}
