//! Private native PUP layout checks; no character or profile is created.
use std::{path::Path, sync::Arc};
use ui::game::{AbilityChoice, GameHud, Hit, Modal, Model, WeaponSkillChoice};
use world_core::{
    puppetmaster::{Ability, Frame, Head},
    puppetmaster_gear as gear,
    puppetmaster_rewards::{Component, Merit},
};
fn row(id: u16, label: String, details: Vec<String>) -> AbilityChoice {
    AbilityChoice {
        id,
        label,
        details,
        blocker: None,
        cancel_blocker: Some("No active effect".into()),
    }
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("verify_wave_e_puppetmaster_ui CACHED_PACKAGE NEW_PRIVATE_OUTPUT".into());
    }
    let base = Path::new(&args[0]);
    let out = Path::new(&args[1]);
    let parent = out
        .parent()
        .ok_or("Missing output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if (!parent.starts_with("/tmp") && !parent.starts_with(repo.join("target"))) || out.exists() {
        return Err("Use a fresh private output below /tmp or target".into());
    }
    gear::validate_runtime()?;
    world_core::puppetmaster::validate_definition()?;
    world_core::puppetmaster_rewards::validate_definition()?;
    world_core::puppetmaster_effects::validate_definition()?;
    world_core::puppetmaster_triggers::validate_definition()?;
    world_core::puppetmaster_feedback::validate_definition()?;
    world_core::puppetmaster_circuits::validate_definition()?;
    world_core::puppetmaster_damage::validate_definition()?;
    let bundle = asset_cache::bundle::ExplorationBundle::read(&base.join("sandoria.bin"))?;
    let mut hud = GameHud::new(bundle.font)?;
    let skin = asset_cache::ui_skin::read(&base.join("window.skin"))?;
    hud.set_window_skin(Some(Arc::new(ui::skin::WindowSkin::new(
        skin.images.map(|i| i.rgba),
    )?)));
    let art = asset_cache::ui_art::read(&base.join("menu.art"))?;
    hud.set_ui_art(Some(Arc::new(ui::art::UiArt::new(
        art.glyphs,
        art.pointer,
    )?)));
    let model = Model {
        name: "Private Puppetmaster preview".into(),
        job: "Puppetmaster presentation".into(),
        hp: (700, 1000),
        mp: (0, 0),
        tp: 1000,
        status: "Automaton HP410/600 | MP100/180 | PUP gated".into(),
        exp: None,
        gil: Some(80000),
        message: None,
        target: None,
        objective: "Puppetmaster controls".into(),
        objective_detail: "Private rendering; earned progression is verified separately".into(),
        chat: Vec::new(),
        modal: None,
    };
    let mut groups: Vec<(&str, Vec<AbilityChoice>)> = Vec::new();
    groups.push((
        "abilities",
        Ability::ALL
            .into_iter()
            .map(|a| {
                row(
                    1199 + a as u16,
                    a.label().into(),
                    vec![
                        a.label().into(),
                        format!("Level{} | Own pet MP and TP", a.level()),
                        "Maneuvers steer autonomous choices; PUP remains gated".into(),
                    ],
                )
            })
            .collect(),
    ));
    groups.push((
        "configuration",
        Head::ALL
            .into_iter()
            .flat_map(|h| {
                Frame::ALL.into_iter().map(move |f| {
                    row(
                        1220 + (h as u16) * 4 + f as u16,
                        format!("{} / {}", h.label(), f.label()),
                        vec![
                            format!("{} / {}", h.label(), f.label()),
                            "Owned components only; customize while inactive".into(),
                            "Twelve attachment slots; eight additive elemental capacities".into(),
                        ],
                    )
                })
            })
            .collect(),
    ));
    groups.push((
        "components",
        Component::ALL
            .into_iter()
            .map(|c| {
                row(
                    1243 + c as u16,
                    format!("Earn {}", c.label()),
                    vec![
                        c.label().into(),
                        format!("{} gil | Level{}", c.price(), c.level()),
                        "Bounded authored acquisition; full ToAU route remains separate".into(),
                    ],
                )
            })
            .collect(),
    ));
    groups.push((
        "attachments",
        world_core::puppetmaster::attachments()
            .iter()
            .enumerate()
            .map(|(i, a)| {
                row(
                    1440 + i as u16,
                    a.label.into(),
                    vec![
                        a.label.into(),
                        format!("Element{} | Capacity{}", a.element, a.capacity),
                        "Own first; unique attachment; twelve slots; inactive only".into(),
                    ],
                )
            })
            .collect(),
    ));
    groups.push((
        "supplies",
        gear::supplies()
            .iter()
            .enumerate()
            .map(|(i, s)| {
                row(
                    1250 + i as u16,
                    s.item.label().into(),
                    vec![
                        s.item.label().into(),
                        format!("Valeriano | {} gil | Stack{}", s.price, s.stack),
                        "Animator Range and oil Ammo are nonprojectile equipment".into(),
                    ],
                )
            })
            .collect(),
    ));
    groups.push((
        "artifacts",
        gear::tables()
            .iter()
            .map(|s| {
                row(
                    1363 + s.piece as u16,
                    s.item.label().into(),
                    vec![
                        s.item.label().into(),
                        "Three accepted quests need subsequent source victory and return".into(),
                        "Turbo Animator occupies Range; other three pieces are commissions".into(),
                    ],
                )
            })
            .collect(),
    ));
    groups.push((
        "merits",
        Merit::ALL
            .into_iter()
            .map(|m| {
                row(
                    1369 + m as u16,
                    m.label().into(),
                    vec![
                        m.label().into(),
                        "Main75 | Shared earned pool | Separate group caps".into(),
                        "Actual skill, recast, HP and enemy-specific enmity consumers".into(),
                    ],
                )
            })
            .collect(),
    ));
    let mut cases: Vec<(String, Vec<AbilityChoice>, u16, bool)> = Vec::new();
    for (name, rows) in groups {
        for last in [false, true] {
            let selected = if last {
                rows.last().unwrap().id
            } else {
                rows[0].id
            };
            cases.push((
                format!("pup-{name}-{}", if last { "last" } else { "first" }),
                rows.clone(),
                selected,
                true,
            ));
        }
    }
    for (name, label, reason) in [
        ("unearned", "Activate", "Earn the starter assembly first"),
        (
            "capacity",
            "Equip attachment",
            "Elemental capacity exceeded",
        ),
        ("oil", "Repair", "Equip an eligible Automaton Oil in Ammo"),
    ] {
        let mut r = row(
            1200,
            label.into(),
            vec![
                label.into(),
                reason.into(),
                "Refused without spending resources".into(),
            ],
        );
        r.blocker = Some(reason.into());
        cases.push((format!("pup-blocked-{name}"), vec![r], 1200, false));
    }
    for (name, first, reason, shadows, duration, clock) in [
        (
            "adoption-ready",
            "Endracion | Earned starter adoption",
            None,
            0,
            0,
            0,
        ),
        (
            "adoption-pet-blocked",
            "Endracion | Dismiss the automaton",
            Some("Dismiss pets before adopting"),
            0,
            0,
            0,
        ),
        (
            "adopted-replicator",
            "Endracion | Already adopted",
            Some("Puppetmaster attachment mechanics already adopted"),
            2,
            1800,
            1200,
        ),
    ] {
        let mut r = row(
            1494,
            "Adopt attachment mechanics".into(),
            vec![
                first.into(),
                "Dismiss pets and finish combat and paid actions before adopting".into(),
                "Preserves resources, skills, ownership and paid clocks".into(),
                "Authored attachment mechanics; Puppetmaster access remains separately gated"
                    .into(),
                format!(
                    "Replicator shadows {shadows} | Duration {}s | Recast {}s (paid clocks)",
                    duration / 60,
                    clock / 60
                ),
            ],
        );
        if name != "adopted-replicator" {
            r.details.pop();
        }
        r.blocker = reason.map(str::to_owned);
        cases.push((format!("pup-{name}"), vec![r], 1494, reason.is_none()));
    }
    for (name, first, reason) in [
        (
            "triggered-adoption-prior-required",
            "Endracion | Requires prior attachment mechanics adoption",
            Some("Adopt Puppetmaster attachment mechanics first"),
        ),
        (
            "triggered-adoption-ready",
            "Endracion | Earned starter and prior mechanics adopted",
            None,
        ),
        (
            "triggered-adoption-pet-blocked",
            "Endracion | Dismiss the automaton",
            Some("Dismiss active pets before adopting triggered attachments"),
        ),
    ] {
        let mut r = row(
            1495,
            "Adopt triggered attachments".into(),
            vec![
                first.into(),
                "Dismiss pets and finish combat and paid actions before adopting".into(),
                "Preserves resources, skills, ownership, RNG and paid clocks".into(),
                "Low-HP Blink consumes Wind; Fire triggers finite Blaze Spikes".into(),
                "Authored preJune2010 policy; Puppetmaster access remains separately gated".into(),
            ],
        );
        r.blocker = reason.map(str::to_owned);
        cases.push((format!("pup-{name}"), vec![r], 1495, reason.is_none()));
    }
    for (name, images, image_ticks, blink_recast, power, spikes_ticks, spikes_recast) in [
        (
            "triggered-blink-spikes",
            2,
            1800u16,
            3000u16,
            20,
            1200u16,
            2700u16,
        ),
        ("triggered-expired-clocks", 0, 0, 1200, 0, 0, 900),
    ] {
        let r = row(
            1206,
            "Fire Maneuver".into(),
            vec![
                "Level1 | Ready in0s".into(),
                "Harlequin / Harlequin | Pet HP410/600 MP100/180 TP1000".into(),
                "Burden [25, 0, 0, 0, 0, 0, 0, 0] | Overload 0s | Fire:45s".into(),
                "Maneuvers steer autonomous actions; spells and weapon skills are selected by the automaton".into(),
                format!(
                    "Blink images {images} | Duration {}s | Paid recast {}s",
                    image_ticks.div_ceil(60), blink_recast.div_ceil(60)
                ),
                format!(
                    "Blaze Spikes power {power} | Duration {}s | Paid recast {}s",
                    spikes_ticks.div_ceil(60), spikes_recast.div_ceil(60)
                ),
            ],
        );
        cases.push((format!("pup-{name}"), vec![r], 1206, true));
    }
    for (name, first, reason) in [
        (
            "feedback-adoption-prior-required",
            "Endracion | Requires prior triggered attachment policy",
            Some("Adopt triggered Puppetmaster attachments first"),
        ),
        (
            "feedback-adoption-ready",
            "Endracion | Earned starter and prior triggered policy",
            None,
        ),
        (
            "feedback-adoption-pet-blocked",
            "Endracion | Dismiss the automaton",
            Some("Dismiss active pets before adopting decision and feedback policy"),
        ),
    ] {
        let mut r = row(
            1496,
            "Adopt automaton decisions".into(),
            vec![
                first.into(),
                "Dismiss pets and finish combat, movement and paid actions before adopting".into(),
                "Preserves resources, skills, ownership, RNG and paid clocks; PUP remains gated"
                    .into(),
                "Autonomous decisions, target observations, real hits and shared skillchains"
                    .into(),
            ],
        );
        r.blocker = reason.map(str::to_owned);
        cases.push((format!("pup-{name}"), vec![r], 1496, reason.is_none()));
    }
    for (name, decision, paid, window) in [
        (
            "feedback-paid-ws",
            "Decision 2s | Observed attack 5s defense 2s",
            "Paid Bone Crusher | TP spent 2177",
            "Close 7s (age 3s) | Burst Fusion 3s",
        ),
        (
            "feedback-expired-window",
            "Decision 0s | Observed attack 0s defense 0s",
            "Paid action none",
            "Shared target window none",
        ),
    ] {
        let mut r = row(
            1496,
            "Adopt automaton decisions".into(),
            vec![
                "Endracion | Decision and feedback policy adopted".into(),
                "Dismiss pets and finish combat, movement and paid actions before adopting".into(),
                "Preserves resources, skills, ownership, RNG and paid clocks; PUP remains gated"
                    .into(),
                decision.into(),
                paid.into(),
                window.into(),
            ],
        );
        r.blocker = Some("Puppetmaster decision and feedback policy already adopted".into());
        cases.push((format!("pup-{name}"), vec![r], 1496, false));
    }
    for (name, first, reason) in [
        (
            "circuits-adoption-prior-required",
            "Endracion | Requires prior decisions and feedback",
            Some("Adopt Puppetmaster decisions and feedback first"),
        ),
        (
            "circuits-adoption-ready",
            "Endracion | Earned starter and prior feedback",
            None,
        ),
        (
            "circuits-adoption-pet-blocked",
            "Endracion | Dismiss the automaton",
            Some("Dismiss active pets before adopting timed attachment circuits"),
        ),
    ] {
        let mut r = row(
            1497,
            "Adopt timed attachment circuits".into(),
            vec![
                first.into(),
                "Preserves resources, skills, ownership and paid clocks; PUP remains gated".into(),
                "Dismiss pets and finish combat, movement and paid actions".into(),
                "Independent timed actions, finite conversion and conserved spell payments".into(),
            ],
        );
        r.blocker = reason.map(str::to_owned);
        cases.push((format!("pup-{name}"), vec![r], 1497, reason.is_none()));
    }
    let quote = world_core::puppetmaster_circuits::quote_spell(
        world_core::puppetmaster::Action::Fire,
        true,
        true,
        true,
        1,
        2,
        2,
    )?;
    let payment = quote.pay(1)?;
    let paid_spell = format!(
        "Paid Fire MP {} / quoted {}",
        payment.paid_mp, quote.quoted_mp
    );
    for (name, resource, paid) in [
        (
            "circuits-paid-conversion",
            "Converter 180s | MP left 353 | Pulse in 1s",
            paid_spell.as_str(),
        ),
        (
            "circuits-expired-budget",
            "Converter 120s | MP left 0 | Pulse in 0s",
            "Paid action none",
        ),
    ] {
        let mut r = row(
            1497,
            "Adopt timed attachment circuits".into(),
            vec![
                "Endracion | Timed circuits adopted".into(),
                "Preserves resources, skills, ownership and paid clocks; PUP remains gated".into(),
                "Provoke 2s | Flash 3s | Stoneskin 4s".into(),
                "Shield Bash 180s | Eraser 60s | Economizer 150s".into(),
                resource.into(),
                paid.into(),
            ],
        );
        r.blocker = Some("Puppetmaster timed attachment circuits already adopted".into());
        cases.push((format!("pup-{name}"), vec![r], 1497, false));
    }
    for (name, first, reason) in [
        (
            "damage-adoption-prior-required",
            "Endracion | Requires prior timed attachment circuits",
            Some("Adopt Puppetmaster timed attachment circuits first"),
        ),
        (
            "damage-adoption-ready",
            "Endracion | Earned starter and prior timed circuits",
            None,
        ),
        (
            "damage-adoption-pet-blocked",
            "Endracion | Dismiss the automaton",
            Some("Dismiss active pets before adopting adaptive damage policy"),
        ),
    ] {
        let mut r = row(
            1498,
            "Adopt adaptive damage policy".into(),
            vec![
                first.into(),
                "Preserves resources, skills, ownership and paid clocks; PUP remains gated".into(),
                "Dismiss pets and finish combat, movement and paid actions".into(),
                "Successive damage resistance, accuracy tradeoff and Lightning procs".into(),
            ],
        );
        r.blocker = reason.map(str::to_owned);
        cases.push((format!("pup-{name}"), vec![r], 1498, reason.is_none()));
    }
    world_core::puppetmaster_trial_witness::validate_definition()?;
    for (name, id, label, status, reason) in [
        (
            "source-adopt",
            1500,
            "Adopt testimony source",
            "No testimony proof accepted",
            None,
        ),
        (
            "source-prerequisite",
            1500,
            "Adopt testimony source",
            "Three completed artifact quests required",
            Some("Earn main PUP66 and all three artifact quests first"),
        ),
        (
            "source-accepted",
            1501,
            "Accept testimony proof",
            "Defeat the Demon Knight in Castle Zvahl Keep",
            Some("Finish the current proof and claim its testimony first"),
        ),
        (
            "source-ready",
            1502,
            "Claim testimony",
            "Victory recorded; return to Endracion",
            None,
        ),
        (
            "source-issued",
            1502,
            "Claim testimony",
            "Testimony issued; keep it for your solo trial",
            Some("You already own the earned testimony"),
        ),
    ] {
        let mut r = row(
            id,
            label.into(),
            vec![
                "Endracion | PUP66 + 3 AF quests".into(),
                status.into(),
                "Accept, earn a new Demon Knight victory, then return to claim".into(),
                "One earned testimony; a lost item requires a fresh proof".into(),
                "Testimony chain only; solo trial remains unavailable".into(),
            ],
        );
        r.blocker = reason.map(str::to_owned);
        cases.push((format!("pup-{name}"), vec![r], id, reason.is_none()));
    }
    for (name, reason, paid) in [
        ("toolkit-ready", None, "No paid spell"),
        (
            "toolkit-shared-required",
            Some("Adopt shared combat, control magic and status rules first"),
            "No paid spell",
        ),
        (
            "toolkit-pet-blocked",
            Some("Dismiss active pets before adopting earlier-era toolkit policy"),
            "No paid spell",
        ),
        (
            "toolkit-paid-cure",
            Some("Puppetmaster earlier-era toolkit policy already adopted"),
            "Cure V | MP paid 135",
        ),
    ] {
        let mut r = row(
            1499,
            "Adopt repertoire".into(),
            vec![
                "Endracion | Requires adaptive damage policy".into(),
                "Head, earned magic skill and MP choose eligible spells".into(),
                "Casting recovery 15s | INT bonus 0".into(),
                paid.into(),
                "PUP remains gated pending trial, equipment and release checks".into(),
            ],
        );
        r.blocker = reason.map(str::to_owned);
        cases.push((format!("pup-{name}"), vec![r], 1499, reason.is_none()));
    }
    {
        use world_core::{
            pets::Owner,
            puppetmaster_damage::{steam_percent, Actor, Field, SteamFamily},
            puppetmaster_damage_catalog as catalog,
        };
        let mut field = Field::default();
        field.adopt();
        field.player = Actor {
            owner: Some(Owner::Player),
            generation: 3,
            scene: 11,
            population: 22,
            assembly: 33,
            ..Actor::default()
        };
        for _ in 0..3 {
            field.player.observe(Some(SteamFamily::Magic), 1);
        }
        for (name, water, dark, thunder) in [
            ("damage-steam-memory", 1, 1, 1),
            ("damage-cleared-memory", 0, 0, 0),
        ] {
            if water == 0 {
                field.arrive();
            }
            field.validate()?;
            let memory = field.player.steam;
            let cut = memory.map_or(0, |m| steam_percent(memory, m.family, water, 2));
            let mut r = row(
                1498,
                "Adopt adaptive damage policy".into(),
                vec![
                    "Endracion | Adaptive damage policy adopted".into(),
                    "Preserves resources, skills, ownership and paid clocks; PUP remains gated"
                        .into(),
                    format!(
                        "Steam {} {}/3 | Next matching cut {}%",
                        memory.map_or("none", |m| m.family.label()),
                        memory.map_or(0, |m| m.count),
                        cut
                    ),
                    format!(
                        "Smoke accuracy -{}% | Physical evasion +{}",
                        catalog::smoke_penalty(dark),
                        catalog::smoke_evasion(dark, 2)
                    ),
                    format!(
                        "Volt Gun proc {}% | Positive ordinary melee",
                        catalog::volt_chance(thunder)
                    ),
                ],
            );
            r.blocker = Some("Puppetmaster adaptive damage policy already adopted".into());
            cases.push((format!("pup-{name}"), vec![r], 1498, false));
        }
    }
    world_core::puppetmaster_trial_runtime::validate_definition()?;
    for (name, id, label, status, reason) in [
        (
            "trial-adopt",
            1503,
            "Adopt independent trial",
            "Bring an earned testimony to Endracion",
            None,
        ),
        (
            "trial-prerequisite",
            1503,
            "Adopt independent trial",
            "Complete source and combat prerequisites",
            Some("Earn PUP66, three artifact quests and full toolkit first"),
        ),
        (
            "trial-invite",
            1504,
            "Accept trial invitation",
            "One carried earned testimony; invitation costs0",
            None,
        ),
        (
            "trial-entry",
            1505,
            "Enter solo trial",
            "Invitation held; loading itself costs0",
            None,
        ),
        (
            "trial-active",
            1506,
            "Leave / withdraw trial",
            "Solo attempt1 | 487s remain",
            None,
        ),
        (
            "trial-defeat",
            1506,
            "Leave / withdraw trial",
            "Defeated; return retains0HP and paid costs",
            None,
        ),
        (
            "trial-report",
            1507,
            "Report trial victory",
            "Returned victorious; report to Endracion",
            None,
        ),
        (
            "trial-reported",
            1507,
            "Report trial victory",
            "Earned cap75 reported; replays grant no duplicate cap",
            Some("Win a new paid trial before reporting"),
        ),
    ] {
        let mut r = row(
            id,
            label.into(),
            vec![
                "Endracion | PUP66 + 3 AF quests".into(),
                status.into(),
                "One testimony paid only after checked room admission".into(),
                "Solo; ten minutes; defeat, withdrawal and retry retain costs".into(),
                "Authored Horlais mentor; native Aht Urhgan route remains separate".into(),
            ],
        );
        r.blocker = reason.map(str::to_owned);
        cases.push((format!("pup-{name}"), vec![r], id, reason.is_none()));
    }
    world_core::puppetmaster_stringing::validate_definition()?;
    // Presentation-only fixtures; source payment/combat/progress is verified
    // independently through the real command and persistence acceptance cases.
    for (name, id, label, status, reason) in [
        (
            "stringing-adopt",
            1510,
            "Adopt independent Stringing study",
            "No weapon, points or levels are granted",
            None,
        ),
        (
            "stringing-prerequisite",
            1511,
            "Commission Inferno Claws",
            "PUP75 | Three AF quests | Reported independent trial",
            Some("Earn the required Puppetmaster progression"),
        ),
        (
            "stringing-commission",
            1511,
            "Commission Inferno Claws",
            "15000 gil | One rare owned native18754",
            None,
        ),
        (
            "stringing-stored",
            1511,
            "Commission Inferno Claws",
            "One Inferno Claws is already in storage",
            Some("Withdraw the owned weapon; no duplicate commission"),
        ),
        (
            "stringing-studying",
            1512,
            "Inspect Stringing study",
            "Study120/250 | Actual paid player WS and chain points",
            Some("Finish the independent weapon study first"),
        ),
        (
            "stringing-ready",
            1512,
            "Inspect Stringing study",
            "250/250 | Temporary use requires equipped Inferno Claws",
            None,
        ),
        (
            "stringing-learned",
            1512,
            "Inspect Stringing study",
            "Permanent Stringing | MainPUP75 and legal H2H",
            Some("Permanent Stringing already learned"),
        ),
        (
            "stringing-recovery",
            1511,
            "Recover lost Inferno Claws",
            "15000 gil | Learned permission remains | No free duplicate",
            None,
        ),
    ] {
        let mut r = row(
            id,
            label.into(),
            vec![
                "Endracion | Stringing Pummel".into(),
                status.into(),
                "One actual master action:1 point; chain closure totals2/3/5".into(),
                "Exact weapon during study; source inspection learns permanent use".into(),
                "Authored commission; native Nyzul/Zalsuhm and Mythic remain separate".into(),
            ],
        );
        r.blocker = reason.map(str::to_owned);
        cases.push((format!("pup-{name}"), vec![r], id, reason.is_none()));
    }
    for (name, blocker) in [
        ("pup-aux-adopt", None),
        (
            "pup-aux-source-blocked",
            Some("Finish the current paid action and recovery"),
        ),
    ] {
        let mut r = row(
            1515,
            "Adopt auxiliary weapon skills".into(),
            vec![
                "PUP auxiliary | Endracion".into(),
                "Earned starter and adopted toolkit | No resource grants".into(),
                "13 native rows | Actual trained skills and support gates".into(),
                "Live recovery 60t | Travel and Continue preserve the clock".into(),
            ],
        );
        r.blocker = blocker.map(str::to_owned);
        cases.push((name.into(), vec![r], 1515, blocker.is_none()));
    }
    for (name, status, blocked) in [
        (
            "pup-gear-adopt",
            "Earned Starter and PTK | No item or resource grants",
            false,
        ),
        (
            "pup-gear-source-blocked",
            "Finish the actual paid action before adoption",
            true,
        ),
        (
            "pup-gear-rest-first",
            "Automaton rest: first pulse in1200 live ticks",
            false,
        ),
        (
            "pup-gear-rest-later",
            "Automaton rest: next pulse in600 live ticks",
            false,
        ),
    ] {
        let mut r = row(
            1516,
            "PUP artifact / animator effects".into(),
            vec![
                "PUP gear / master effects | Endracion".into(),
                status.into(),
                "Captured maneuver attributes survive unequip and Continue".into(),
                "Rest is separate from Regen; travel resets resting phase".into(),
            ],
        );
        r.blocker = blocked.then(|| status.into());
        cases.push((name.into(), vec![r], 1516, !blocked));
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    for (name, rows, selected, enabled) in cases {
        for screen in [(1280, 720), (640, 480)] {
            let mut m = model.clone();
            let detail = rows.iter().find(|r| r.id == selected).unwrap().details[0].clone();
            m.modal = Some(Modal::Abilities {
                rows: rows.clone(),
                selected,
            });
            hud.update(m, screen, 1.);
            if hud.hit_center(Hit::CancelAbility(selected)).is_some() {
                return Err(format!(
                    "{name}: non-removable action exposes Remove effect"
                ));
            }
            if hud.hit_center(Hit::UseAbility(selected)).is_some() != enabled {
                return Err(format!("{name}: actual blocked/enabled control disagrees"));
            }
            if !hud.visible_lines().iter().any(|l| l == &detail)
                && !((name.starts_with("pup-triggered-")
                    || name.starts_with("pup-feedback-")
                    || name.starts_with("pup-circuits-")
                    || name.starts_with("pup-damage-"))
                    && hud.visible_lines().join(" ").contains(&detail))
            {
                return Err(format!(
                    "{name}: selected detail loses its complete identity at {screen:?}: {detail}"
                ));
            }
            if name == "pup-adopted-replicator"
                && !hud
                    .visible_lines()
                    .iter()
                    .any(|line| line.contains("Replicator shadows 2"))
            {
                return Err(format!("{name}: finite shadow status absent at {screen:?}"));
            }
            if matches!(
                name.as_str(),
                "pup-triggered-blink-spikes" | "pup-triggered-expired-clocks"
            ) {
                for expected in &rows[0].details[4..6] {
                    if !hud.visible_lines().join(" ").contains(expected) {
                        return Err(format!(
                            "{name}: triggered finite status absent at {screen:?}: {expected}"
                        ));
                    }
                }
            }
            if matches!(
                name.as_str(),
                "pup-feedback-paid-ws" | "pup-feedback-expired-window"
            ) {
                for expected in &rows[0].details[3..6] {
                    if !hud.visible_lines().join(" ").contains(expected) {
                        return Err(format!(
                            "{name}: actual PFD status absent at {screen:?}: {expected}"
                        ));
                    }
                }
            }
            if matches!(
                name.as_str(),
                "pup-circuits-paid-conversion" | "pup-circuits-expired-budget"
            ) {
                for expected in &rows[0].details[2..6] {
                    if !hud.visible_lines().join(" ").contains(expected) {
                        return Err(format!(
                            "{name}: actual PCT status absent at {screen:?}: {expected}"
                        ));
                    }
                }
            }
            if matches!(
                name.as_str(),
                "pup-damage-steam-memory" | "pup-damage-cleared-memory"
            ) {
                for expected in &rows[0].details[2..5] {
                    if !hud.visible_lines().join(" ").contains(expected) {
                        return Err(format!(
                            "{name}: actual PDM status absent at {screen:?}: {expected}"
                        ));
                    }
                }
            }
            let expected = if enabled {
                Hit::UseAbility(selected)
            } else {
                Hit::AbilitiesClose
            };
            let (x, y) = hud
                .hit_center(expected)
                .ok_or_else(|| format!("{name}: expected control absent"))?;
            if x < 0. || y < 0. || x >= screen.0 as f32 || y >= screen.1 as f32 {
                return Err(format!("{name}: control leaves screen"));
            }
            let canvas = hud.canvas();
            renderer::OffscreenFrame {
                width: canvas.width,
                height: canvas.height,
                bytes_per_row: canvas.width * 4,
                pixels: canvas.pixels.clone(),
            }
            .write_png(&out.join(format!("{name}-{}x{}.png", screen.0, screen.1)))
            .map_err(|e| e.to_string())?;
        }
    }
    // Shared chain page must describe the actual opted-in policy as well.
    for screen in [(1280, 720), (640, 480)] {
        let rows = world_core::skillchains::Chain::EVERY
            .into_iter()
            .map(|chain| {
                let mask = world_core::puppetmaster_feedback_catalog::elements(chain);
                let elements = world_core::skillchains::Element::EVERY
                    .into_iter()
                    .enumerate()
                    .filter(|(i, _)| mask & (1 << i) != 0)
                    .map(|(_, e)| e.label())
                    .collect::<Vec<_>>()
                    .join("/");
                ui::game::SkillchainChoice {
                    id: chain as u8,
                    label: chain.label().into(),
                    summary: format!(
                        "Tier {} | {} | MB {}% | known",
                        world_core::skillchains::level(chain),
                        elements,
                        world_core::magic_hit::burst_percent(world_core::magic_hit::chained(0), 1)
                    ),
                    discovered: true,
                }
            })
            .collect();
        let mut m = model.clone();
        m.modal = Some(Modal::Skillchains {
            rows,
            summary: "3 second spell bursts | 14 of 14 found | WS cannot burst".into(),
        });
        hud.update(m, screen, 1.);
        for wanted in [
            "3 second spell bursts",
            "WS cannot burst",
            "MB 130%",
            "MB 150%",
            "MB 170%",
            "Fire/Wind/Lightning/Light",
            "Ice/Earth/Water/Darkness",
        ] {
            if !hud.visible_lines().join(" ").contains(wanted) {
                return Err(format!(
                    "PFD shared skillchains loses {wanted} at {screen:?}"
                ));
            }
        }
        let (x, y) = hud
            .hit_center(Hit::SkillchainsClose)
            .ok_or("PFD shared chain close absent")?;
        if x < 0. || y < 0. || x >= screen.0 as f32 || y >= screen.1 as f32 {
            return Err("PFD shared chain close leaves screen".into());
        }
        let canvas = hud.canvas();
        renderer::OffscreenFrame {
            width: canvas.width,
            height: canvas.height,
            bytes_per_row: canvas.width * 4,
            pixels: canvas.pixels.clone(),
        }
        .write_png(&out.join(format!(
            "pup-feedback-shared-skillchains-{}x{}.png",
            screen.0, screen.1
        )))
        .map_err(|e| e.to_string())?;
    }
    // Presentation-only metadata rows. Actual costs/effects and source/WS
    // predicates have separate command/host acceptance, not seeded screenshots.
    world_core::puppetmaster_auxiliary::validate_definition()?;
    for row in world_core::puppetmaster_auxiliary::ROWS {
        let enabled = row.support_mask == 0;
        for screen in [(1280, 720), (640, 480)] {
            let mut preview = model.clone();
            let heading = format!("{} | Skill {}", row.family.label(), row.threshold);
            let target = match row.kind {
                world_core::puppetmaster_auxiliary::Kind::SelfMp => {
                    "Self MP | No enemy required | Actual resource cap"
                }
                world_core::puppetmaster_auxiliary::Kind::PartyMp => {
                    "Nearby placed party MP | 10m and LOS | Actual caps"
                }
                world_core::puppetmaster_auxiliary::Kind::Drain => {
                    "Finite target MP into actual player MP room"
                }
                world_core::puppetmaster_auxiliary::Kind::WindArea => {
                    "True Wind area damage | Primary-centered 3.5m"
                }
                world_core::puppetmaster_auxiliary::Kind::Wind => {
                    "True Wind damage | Actual element resistance"
                }
                world_core::puppetmaster_auxiliary::Kind::Light => {
                    "True Light damage | Actual element resistance"
                }
                world_core::puppetmaster_auxiliary::Kind::Physical => {
                    "Actual physical contact | Native target effect"
                }
            };
            preview.modal = Some(Modal::WeaponSkills {
                selected: row.id.id(),
                summary: "Private auxiliary presentation; PUP gated".into(),
                adoption_blocker: Some("Independent auxiliary adoption shown separately".into()),
                rows: vec![WeaponSkillChoice {
                    id: row.id.id(),
                    label: row.name.into(),
                    blocker: (!enabled).then(|| "Select an earned eligible support job".into()),
                    details: vec![
                        heading.clone(),
                        target.into(),
                        format!("TP axis {:?} | Real TP payment | Recovery 60t", row.tp_kind),
                        "Authored numerical policy | Independent auxiliary adoption".into(),
                    ],
                }],
            });
            hud.update(preview, screen, 1.);
            if hud.hit_center(Hit::UseWeaponSkill(row.id.id())).is_some() != enabled {
                return Err(format!("{}: auxiliary WS control mismatch", row.name));
            }
            if !hud.visible_lines().join(" ").contains(&heading) {
                return Err(format!(
                    "{}: auxiliary identity lost at {screen:?}",
                    row.name
                ));
            }
            let hit = if enabled {
                Hit::UseWeaponSkill(row.id.id())
            } else {
                Hit::WeaponSkillsClose
            };
            let (x, y) = hud.hit_center(hit).ok_or("Auxiliary WS control absent")?;
            if x < 0. || y < 0. || x >= screen.0 as f32 || y >= screen.1 as f32 {
                return Err("Auxiliary WS control leaves screen".into());
            }
            let canvas = hud.canvas();
            renderer::OffscreenFrame {
                width: canvas.width,
                height: canvas.height,
                bytes_per_row: canvas.width * 4,
                pixels: canvas.pixels.clone(),
            }
            .write_png(&out.join(format!(
                "pup-aux-ws-{}-{}x{}.png",
                row.id.id(),
                screen.0,
                screen.1
            )))
            .map_err(|e| e.to_string())?;
        }
    }
    // Real typed equipment windows, separately from command/source layout.
    for (id, slot, detail) in [
        (
            40159,
            world_core::loadout::Slot::Head,
            "DEF15 HP+10 DEX+3 MND+3 | Automaton resting HP/MP+3",
        ),
        (
            40160,
            world_core::loadout::Slot::Body,
            "DEF36 HP+12 Accuracy+5 | Actual automaton HP/MP ceilings",
        ),
        (
            40161,
            world_core::loadout::Slot::Hands,
            "DEF12 HP+13 AGI+3 | Captured maneuver attribute+1 | Overload threshold105",
        ),
        (
            40162,
            world_core::loadout::Slot::Legs,
            "DEF25 HP+11 CHR+3 | Cure+5% | Casting injury interruption15%",
        ),
        (
            40163,
            world_core::loadout::Slot::Feet,
            "DEF11 HP+9 STR+3 Lightning resistance+10 | Paid Repair removes one ailment",
        ),
        (
            17859,
            world_core::loadout::Slot::Range,
            "Animator1 | Actual command eligibility; no extra stats",
        ),
        (
            17858,
            world_core::loadout::Slot::Range,
            "Turbo Animator40 | Live master DEX+2 | No recast speed change",
        ),
        (
            17857,
            world_core::loadout::Slot::Range,
            "Animator+1,71 | Live master DEX+4 | Actual frame HP/MP ceilings",
        ),
        (
            18733,
            world_core::loadout::Slot::Ammo,
            "Automaton Oil+2 | Actual paid finite Repair Regen; no initial HP heal",
        ),
    ] {
        let item = world_core::inventory::Item::decode(id)?;
        for screen in [(1280, 720), (640, 480)] {
            let mut preview = model.clone();
            preview.modal = Some(Modal::Equipment {
                slots: world_core::loadout::Slot::ALL
                    .into_iter()
                    .map(|s| ui::game::GearSlotChoice {
                        id: s as u8,
                        label: s.label().into(),
                        item: "Empty".into(),
                    })
                    .collect(),
                slot: slot as u8,
                choices: vec![
                    ui::game::WeaponChoice {
                        id: None,
                        label: "Empty".into(),
                        equipped: false,
                    },
                    ui::game::WeaponChoice {
                        id: Some(id),
                        label: item.label().into(),
                        equipped: false,
                    },
                ],
                selected: Some(id),
                details: vec![
                    item.label().into(),
                    detail.into(),
                    "Private PGE presentation | Earned copies and current eligibility required"
                        .into(),
                    "Caps increase without refill; removal clamps actual resources".into(),
                ],
                defense: 0,
                status: "Ready to equip".into(),
                equip_enabled: true,
                owner: None,
            });
            hud.update(preview, screen, 1.);
            let (x, y) = hud
                .hit_center(Hit::Equip(Some(id)))
                .ok_or("PGE equipment control absent")?;
            if x < 0. || y < 0. || x >= screen.0 as f32 || y >= screen.1 as f32 {
                return Err("PGE equipment control outside viewport".into());
            }
            if !hud.visible_lines().join(" ").contains(item.label()) {
                return Err("PGE selected gear identity lost".into());
            }
            let c = hud.canvas();
            renderer::OffscreenFrame {
                width: c.width,
                height: c.height,
                bytes_per_row: c.width * 4,
                pixels: c.pixels.clone(),
            }
            .write_png(&out.join(format!("pup-gear-item-{id}-{}x{}.png", screen.0, screen.1)))
            .map_err(|e| e.to_string())?;
        }
    }
    for tp in [1000, 2000, 3000] {
        for screen in [(1280, 720), (640, 480)] {
            let mut preview = model.clone();
            preview.modal = Some(Modal::WeaponSkills {
                selected: 2,
                summary: "Private PGE Shoulder presentation; PUP gated".into(),
                adoption_blocker: Some("Gear/master policy shown separately".into()),
                rows: vec![WeaponSkillChoice {
                    id: 2,
                    label: "Shoulder Tackle".into(),
                    blocker: None,
                    details: vec![
                        "Hand-to-hand | Native2 | Selected one contact".into(),
                        format!(
                            "TP{tp} | Stun chance{}%",
                            world_core::puppetmaster_gear_effects::shoulder_chance(tp)
                        ),
                        "Actual positive living primary | One saved proc draw | Stun120t".into(),
                        "Miss, zero, finishing hit and stale PET give no proc draw".into(),
                    ],
                }],
            });
            hud.update(preview, screen, 1.);
            let (x, y) = hud
                .hit_center(Hit::UseWeaponSkill(2))
                .ok_or("PGE Shoulder control absent")?;
            if x < 0. || y < 0. || x >= screen.0 as f32 || y >= screen.1 as f32 {
                return Err("PGE Shoulder control outside viewport".into());
            }
            let expected = format!(
                "Stun chance{}%",
                world_core::puppetmaster_gear_effects::shoulder_chance(tp)
            );
            if !hud.visible_lines().join(" ").contains(&expected) {
                return Err("PGE TP-dependent chance absent".into());
            }
            let c = hud.canvas();
            renderer::OffscreenFrame {
                width: c.width,
                height: c.height,
                bytes_per_row: c.width * 4,
                pixels: c.pixels.clone(),
            }
            .write_png(&out.join(format!(
                "pup-gear-shoulder-{tp}-{}x{}.png",
                screen.0, screen.1
            )))
            .map_err(|e| e.to_string())?;
        }
    }
    // Separate synthetic UI stress, not an authored item or gameplay proof.
    // Actual selected descriptions and ordinary viewer hits are captured by
    // play::equipment_help_tests with the explicit native-base/output inputs.
    let words: Vec<_> = (0..720).map(|n| format!("helpword{n:03}")).collect();
    for screen in [(1280, 720), (640, 480)] {
        let mut stress = model.clone();
        stress.modal = Some(Modal::EquipmentHelp {
            title: "Synthetic pagination stress; no gameplay claim".into(),
            details: vec![words.join(" ")],
        });
        hud.first_page();
        hud.update(stress.clone(), screen, 1.);
        let count = hud.page_info().1;
        if count < 2 {
            return Err("Long help was truncated instead of paginated".into());
        }
        let mut observed = Vec::new();
        for page in 1..=count {
            hud.update(stress.clone(), screen, 1.);
            if hud.page_info() != (page, count) {
                return Err("Help page identity/position changed on redraw".into());
            }
            observed.extend(hud.visible_lines().iter().flat_map(|line| {
                line.split_whitespace()
                    .filter(|word| word.starts_with("helpword"))
                    .map(str::to_owned)
            }));
            let c = hud.canvas();
            renderer::OffscreenFrame {
                width: c.width,
                height: c.height,
                bytes_per_row: c.width * 4,
                pixels: c.pixels.clone(),
            }
            .write_png(&out.join(format!(
                "pup-help-stress-{}x{}-page{page}.png",
                screen.0, screen.1
            )))
            .map_err(|e| e.to_string())?;
            if page < count {
                let point = hud
                    .hit_center(Hit::DialoguePage(true))
                    .ok_or("Missing help Next hit")?;
                let (shown, hit) = hud
                    .modal_hit(point, screen, 1.)
                    .ok_or("Help Next outside native bounds")?;
                if Some(shown) != stress.modal || hit != Hit::DialoguePage(true) {
                    return Err("Help Next hit changed selected content".into());
                }
                hud.page(true);
            }
        }
        if observed != words {
            return Err("Help pagination lost,duplicated or reordered words".into());
        }
    }
    println!("PASS Puppetmaster native captures; selected identities, bounds and blocked controls; private gated presentation only");
    Ok(())
}
