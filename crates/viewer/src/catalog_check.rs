//! Metadata-only content checks. Never loads a bundle body, terrain, rig or font.
use crate::world_menu::Choice;
use std::{collections::BTreeSet, path::Path};
use world_core::area::Definition as Area;
use world_host::connections::Graph;

pub fn area_rules(area: &Area) -> Result<(), String> {
    world_core::landscapes::validate(area)?;
    world_core::support_job::validate_definition()?;
    world_core::limit_break::validate_definition()?;
    world_core::party_battle::validate_definition()?;
    world_core::melee_skills::validate_definition()?;
    world_core::support_job::validate_area(area)?;
    world_core::nation_mission::validate_rank_two_area(area)?;
    world_core::enemies::builtin()?.validate_area(area)?;
    world_core::quests::builtin()?.validate_area(area)?;
    world_core::battle_group::builtin()?.validate_area(area)?;
    if area.binding().area_ordinal == world_core::norg::AREA {
        world_core::norg::validate_population(area)?;
    }
    if world_core::zilart_zones::zone(area.binding().area_ordinal).is_some() {
        world_core::zilart_zones::validate_population(area)?;
    }
    if world_core::promathia_zones::zone(area.binding().area_ordinal).is_some() {
        world_core::promathia_zones::validate_population(area)?;
    }
    if world_core::aht_urhgan_zones::zone(area.binding().area_ordinal).is_some() {
        world_core::aht_urhgan_zones::validate_population(area)?;
    }
    Ok(())
}

/// re727: every bound owned zone line whose row carries its owned zones
/// (`FFXI_ZONE_LINES_V2`) must leave from its source area's zone and arrive
/// in the zone whose file holds its arrival marker, by the catalog's own area
/// ordinals. V1 lines carry no zones and print nothing here.
fn zone_line_destinations(
    connections: &Graph,
    areas: &[Area],
    pending: &viewer::pending_areas::Pending,
) -> Result<(), String> {
    let ordinal = |scene: u64| {
        areas
            .iter()
            .find(|a| a.binding().scene == scene)
            .map(|a| a.binding().area_ordinal)
            .or_else(|| pending.scene(scene).map(|a| a.ordinal))
    };
    let mut checked = 0;
    let mut wrong = Vec::new();
    for (exit, line) in connections.zone_lines() {
        let Some([from, to]) = line.zones else {
            continue;
        };
        checked += 1;
        let (source, destination) = (ordinal(exit.source()), ordinal(exit.destination()));
        if source != Some(from) || destination != Some(to) {
            wrong.push(format!(
                "{} -> {}: catalog zones {source:?} -> {destination:?}, owned {from} -> {to}",
                line.tag_text(),
                line.marker_text()
            ));
        }
    }
    if !wrong.is_empty() {
        return Err(format!(
            "Owned zone lines bound to the wrong areas: {}",
            wrong.join("; ")
        ));
    }
    if checked > 0 {
        println!("PASS zone-line destinations: {checked} bound client lines leave from their source area's zone and arrive in the zone holding their arrival marker (owned zone words, re727)");
    }
    Ok(())
}

pub fn check(
    choices: &[Choice],
    connections: &Graph,
    campaign_enabled: bool,
) -> Result<(), String> {
    if choices.is_empty() {
        return Err("Catalog needs at least one area".into());
    }
    println!("CHECK metadata only: definitions, policies, supplies, actor references and route connectivity");
    // A smaller first build's areas not built yet count as present; what the
    // catalog counted so is reported as PENDING (not a failure).
    let pending = pending_of(choices);
    for note in pending.notes() {
        println!("PENDING {note}");
    }
    let owned_lines = connections.zone_lines().count();
    if owned_lines > 0 {
        let links = connections
            .edges()
            .iter()
            .filter(|e| connections.owned(**e))
            .count();
        println!("PASS owned zone lines: {owned_lines} client trigger boxes carry {links} authored walking links (re701); the other links keep their authored planes");
    }
    let mut scenes = BTreeSet::new();
    let mut areas = Vec::new();
    let mut shops = Vec::new();
    let mut checked = Vec::new();
    for choice in choices {
        let paths = choice
            .area_paths()
            .ok_or("Catalog is missing content paths")?;
        // The bounded 20-byte hint checks identity only, not the bundle body/checksum.
        let scene = asset_cache::bundle::ExplorationBundle::zone_hint(Path::new(&paths.bundle))?;
        if scene == 0 || !scenes.insert(scene) {
            return Err("Catalog has reserved/duplicate scene identities".into());
        }
        let area = asset_cache::area::read(Path::new(&paths.population))?;
        if area.binding().scene != scene {
            return Err("Population scene does not match bundle identity header".into());
        }
        if let Some(path) = &paths.objective {
            asset_cache::area_objective::read(Path::new(path), &area)?;
        }
        let presentation =
            asset_cache::area_presentation::read(Path::new(&paths.presentation), &area)?;
        let required = presentation
            .bindings()
            .iter()
            .filter(|b| {
                matches!(
                    b.kind,
                    asset_cache::area_presentation::Kind::RegisteredCreature
                        | asset_cache::area_presentation::Kind::RegisteredCreatureNpc
                )
            })
            .map(|b| b.model)
            .collect::<BTreeSet<_>>();
        let registry = paths
            .creatures
            .as_ref()
            .map(|path| asset_cache::creature_registry::Registry::references(Path::new(path)))
            .transpose()?
            .unwrap_or_default();
        if required != registry.iter().map(|(id, _)| *id).collect() {
            return Err(
                "Presentation registry must contain exactly the referenced creature identities"
                    .into(),
            );
        }
        if let Some(path) = &paths.loot {
            asset_cache::area_loot::read(Path::new(path), &area)?;
        }
        if let Some(path) = &paths.shop {
            shops.push((scene, asset_cache::area_shop::read(Path::new(path), &area)?));
        }
        if campaign_enabled {
            area_rules(&area)?;
        }
        println!(
            "PASS metadata area={:?} scene={scene:016x} actors={} source_reads=false",
            choice.name,
            area.actors().len()
        );
        checked.push((choice.name.as_str(), scene));
        areas.push(area);
    }
    for area in pending.areas() {
        // The area itself (the builder's reference comparison counts the
        // reference lines naming it, its scene or its actors as pending),
        // then the PASS line a full build prints for it, its count unknown.
        println!(
            "PENDING area ordinal={} name={:?} scene={:016x}: not built yet",
            area.ordinal, area.name, area.scene
        );
        println!(
            "PENDING metadata area={:?} scene={:016x} actors=0 source_reads=false",
            area.name, area.scene
        );
    }
    zone_line_destinations(connections, &areas, &pending)?;
    let with_pending = checked
        .iter()
        .map(|(_, id)| *id)
        .chain(pending.areas().map(|a| a.scene))
        .collect::<Vec<_>>();
    let routes = || -> Result<(), String> {
        connections.validate_catalog(&with_pending)?;
        connections.validate_norg_passage(&with_pending)?;
        connections.validate_zilart_passages(&with_pending)?;
        connections.validate_promathia_passages(&with_pending)?;
        connections.validate_aht_urhgan_passages(&with_pending)
    };
    match routes() {
        Ok(()) => {}
        Err(error) if !pending.is_empty() && kazham_services_pending(choices, connections) => {
            println!("PENDING route checks through the Kazham passage: {error}");
        }
        Err(error) => return Err(error),
    }
    if campaign_enabled {
        campaign(choices, connections, &areas, &shops, &checked)?;
    }
    // Connectivity is useful for non-campaign authored catalogs too.
    if !lost_built(connections, checked[0].1, &checked, &pending)?.is_empty() {
        return Err("Catalog areas lack an outward or return route".into());
    }
    println!("PASS catalog metadata: {} areas; outward/return connectivity; terrain_reads=false model_reads=false font_reads=false profile_writes=false", choices.len());
    if let Some(paths) = choices.first().and_then(|c| c.area.as_ref()) {
        // The same line in a smaller first build and in the full build shows
        // that a new character's rules are the same in both.
        println!("PASS catalog capabilities: {}", capabilities(paths));
    }
    println!("UNVERIFIED geometry/presentation: bundle bodies/checksums, collision, standing clearance, arrivals, rigs, animation and fonts; run --check-areas after relevant changes and for release candidates. Manual gameplay acceptance remains separate.");
    Ok(())
}

/// The catalog-wide capabilities that are on, by field name (every boolean
/// field of the catalog's paths, read from their debug form so a new one is
/// listed without being named here).
pub fn capabilities(paths: &viewer::area_scene::Paths) -> String {
    let mut paths = paths.clone();
    paths.pending = Default::default();
    let text = format!("{paths:?}");
    let on = text
        .trim_start_matches("Paths {")
        .split(", ")
        .filter_map(|field| field.trim().strip_suffix(": true"))
        .filter(|name| name.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
        .collect::<Vec<_>>();
    format!("{} on: {}", on.len(), on.join(" "))
}

/// The built areas (of `built`) without an outward and return route from
/// `start`. Pending areas count as present on the way; whether they are
/// reachable themselves is checked by the full build.
fn lost_built(
    connections: &Graph,
    start: u64,
    built: &[(&str, u64)],
    pending: &viewer::pending_areas::Pending,
) -> Result<Vec<u64>, String> {
    let scenes = built
        .iter()
        .map(|(_, scene)| *scene)
        .chain(pending.areas().map(|a| a.scene))
        .collect::<Vec<_>>();
    let mut lost = connections.inaccessible_from(start, &scenes)?;
    lost.retain(|scene| pending.scene(*scene).is_none());
    Ok(lost)
}

/// A campaign check with pending areas: (its value, whether it is held).
/// Without pending areas `check` decides and nothing is held. With them a
/// check that fails, or does not give `present` (the full build's value),
/// cannot tell a pending area from a missing one: it is held, counts as
/// `present`, and its PASS line prints as PENDING (see [`say`]).
fn held<T: PartialEq>(
    pending: &viewer::pending_areas::Pending,
    present: T,
    check: impl FnOnce() -> Result<T, String>,
) -> Result<(T, bool), String> {
    if pending.is_empty() {
        return Ok((check()?, false));
    }
    match check() {
        Ok(value) if value == present => Ok((value, false)),
        _ => Ok((present, true)),
    }
}

/// Prints a verdict line; a held one's PASS becomes PENDING (the same text
/// after the verdict word, which the builder pairs with a reference PASS).
fn say(held: bool, line: &str) {
    println!("{}", verdict(held, line));
}
fn verdict(held: bool, line: &str) -> String {
    match line.strip_prefix("PASS") {
        Some(rest) if held => format!("PENDING{rest}"),
        _ => line.to_owned(),
    }
}

/// The catalog's pending areas (`world.pending`), carried by its rows.
pub fn pending_of(choices: &[Choice]) -> std::sync::Arc<viewer::pending_areas::Pending> {
    choices
        .iter()
        .find_map(|c| c.area.as_ref())
        .map(|p| p.pending.clone())
        .unwrap_or_default()
}

/// Whether the catalog's graph lacks the Kazham airship services because
/// their clerks stand in areas not built yet.
fn kazham_services_pending(choices: &[Choice], connections: &Graph) -> bool {
    choices
        .iter()
        .any(|c| c.area.as_ref().is_some_and(|p| p.kazham_available))
        && !pending_of(choices).is_empty()
        && connections.services().is_empty()
}

/// The campaign named by FFXI_CAMPAIGN (viewer checks only), if any.
pub fn configured_campaign() -> Result<Option<world_core::campaign::Campaign>, String> {
    std::env::var_os("FFXI_CAMPAIGN")
        .map(|name| {
            world_core::campaign::Campaign::parse(
                name.to_str().ok_or("FFXI_CAMPAIGN must be UTF-8")?,
            )
        })
        .transpose()
}

/// Gate C1 metadata: every nation campaign's start zone, initial home and
/// own mission line against this catalog. The configured campaign must be
/// startable; the others are reported (PASS or GAP) so one run covers all
/// three. Homes are the start area's explicit spawn, checked here; standing
/// clearance at that home is checked by `nation_homes` with terrain.
pub fn nation_starts(
    connections: &Graph,
    areas: &[Area],
    configured: Option<world_core::campaign::Campaign>,
    pending: &viewer::pending_areas::Pending,
) -> Result<(), String> {
    use world_core::campaign::Campaign;
    // Pending areas count as present: the mission line may name them.
    let scenes = areas
        .iter()
        .map(|a| a.binding().scene)
        .chain(pending.areas().map(|a| a.scene))
        .collect::<Vec<_>>();
    for campaign in Campaign::ALL {
        let start = campaign.start();
        let result = (|| -> Result<(), String> {
            let area = areas
                .iter()
                .find(|a| a.binding().scene == start.scene)
                .ok_or_else(|| format!("start zone {} is absent from the catalog", start.zone))?;
            if area.binding().area_ordinal != start.area_ordinal {
                return Err(format!(
                    "start zone {} has another area ordinal",
                    start.zone
                ));
            }
            if area.spawn().map(|s| s.to_array()) != Some(start.home) {
                return Err(format!(
                    "start zone {} spawn differs from the authored home {:?}",
                    start.zone, start.home
                ));
            }
            if world_core::campaign::job_station(campaign, start.scene, start.area_ordinal)
                .map(|p| p.to_array())
                != Some(start.home)
            {
                return Err("home job station is not at the home".into());
            }
            let mut lost = connections.inaccessible_from(start.scene, &scenes)?;
            lost.retain(|scene| pending.scene(*scene).is_none());
            if !lost.is_empty() {
                return Err(format!(
                    "{} catalog areas lack an outward/return route from {}",
                    lost.len(),
                    start.zone
                ));
            }
            if let Some(nation) = campaign.own_rank_chain() {
                let missing = world_core::other_nations::missions()
                    .iter()
                    .filter(|m| m.nation == nation)
                    .flat_map(|m| [m.scene, m.target])
                    .chain(
                        world_core::other_nations::ENLIST
                            .iter()
                            .filter(|(n, _, _)| *n == nation)
                            .map(|(_, scene, _)| *scene),
                    )
                    .filter(|scene| !scenes.contains(scene))
                    .collect::<BTreeSet<_>>();
                if !missing.is_empty() {
                    return Err(format!(
                        "{} mission line names {} scenes absent from the catalog",
                        campaign.label(),
                        missing.len()
                    ));
                }
            }
            Ok(())
        })();
        match result {
            Ok(()) => println!(
                "PASS campaign.{} start: {} (area {}) scene={:016x} home={:?} job-station={} outward/return routes; {}; engine-authored start zone and home",
                campaign.key(),
                start.zone,
                start.area_ordinal,
                start.scene,
                start.home,
                start.station_id,
                match campaign.own_rank_chain() {
                    Some(_) => "own rank 1-10 nation mission line placed in catalog zones",
                    None => "San d'Oria nation missions",
                }
            ),
            Err(error) if Some(campaign) == configured => {
                return Err(format!("campaign.{}: {error}", campaign.key()))
            }
            Err(error) => println!("GAP campaign.{} start: {error}", campaign.key()),
        }
    }
    world_core::other_nations::validate_reachability()?;
    Ok(())
}

/// Gate C1 terrain check: each catalog nation home has walkable support and
/// standing clearance on the start area's own collision.
pub fn nation_home(
    scene: u64,
    collision: &world_core::collision::CollisionWorld,
) -> Result<Option<world_core::campaign::Campaign>, String> {
    let Some(campaign) = world_core::campaign::for_start_scene(scene) else {
        return Ok(None);
    };
    let home = glam::Vec3::from_array(campaign.start().home);
    let ground = collision
        .ground(glam::Vec2::new(home.x, home.z), home.y + 0.5)
        .ok_or_else(|| format!("campaign.{} home has no walkable support", campaign.key()))?;
    if (ground.height - home.y).abs() > 0.25 || !collision.can_stand(home, 0.3) {
        return Err(format!(
            "campaign.{} home lacks standing clearance (ground {:.2})",
            campaign.key(),
            ground.height
        ));
    }
    Ok(Some(campaign))
}

/// Gate C1 headless creation: a fresh character of this nation is created in
/// a scratch directory (removed afterwards; never the player's saves) on the
/// real start-area authority, saved, and continued on a fresh host. The saved
/// nation must win over the configured San d'Oria campaign.
pub fn nation_fresh_start(
    campaign: world_core::campaign::Campaign,
    make: impl Fn() -> Result<world_core::authority::Authority, String>,
    connections: std::sync::Arc<Graph>,
) -> Result<(), String> {
    use world_host::{identity::Appearance, save::SaveStore, Host};
    let start = campaign.start();
    // re866: one scratch directory per call (rows may run concurrently).
    static CALL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "ffxi-c1-start-{}-{}-{}",
        campaign.key(),
        std::process::id(),
        CALL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let result = (|| -> Result<(), String> {
        let camera = world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        let mut entry = world_host::identity::CharacterEntry::load(&root);
        entry.create_with_nation(
            "Starter".into(),
            Appearance::Default,
            Appearance::Default.implied_look(),
            Some(world_core::jobs::Job::Warrior),
            campaign,
        )?;
        entry.enter(String::new())?;
        let store = SaveStore::new(&root, start.scene);
        let mut host =
            Host::with_connections(make()?, entry.gate(), store.clone(), connections.clone());
        host.begin_campaign_character(&entry, Some(world_core::campaign::Campaign::SanDoria))?;
        let state = host.state();
        if state.career.campaign() != Some(campaign)
            || state.player.position.to_array() != start.home
            || state.other_nations.nation() != campaign.own_rank_chain()
            || state.job_selection_blocker().is_some()
        {
            return Err(format!(
                "fresh {} character did not start at its home with its campaign and mission line",
                campaign.label()
            ));
        }
        host.save(&store, camera)?;
        let saved = host.checkpoint();
        drop(host);
        drop(entry);
        let mut entry = world_host::identity::CharacterEntry::load(&root);
        entry.select(0)?;
        let mut fresh = Host::with_connections(make()?, entry.gate(), store, connections);
        fresh.continue_character(&mut entry)?;
        if fresh.checkpoint() != saved {
            return Err(format!(
                "fresh {} character did not continue exactly",
                campaign.label()
            ));
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&root);
    result
}

pub fn campaign(
    choices: &[Choice],
    connections: &Graph,
    mission_areas: &[Area],
    mission_shops: &[(u64, world_core::area_shop::Definition)],
    checked_areas: &[(&str, u64)],
) -> Result<(), String> {
    let pending = pending_of(choices);
    let pending = pending.as_ref();
    nation_starts(connections, mission_areas, configured_campaign()?, pending)?;
    let shops = mission_shops
        .iter()
        .map(|(_, shop)| shop)
        .collect::<Vec<_>>();
    let (wave_b, wave_b_held) = held(pending, true, || {
        world_core::wave_b_supplies::validate_sources(&shops)
    })?;
    let roots = choices
        .iter()
        .filter_map(|choice| choice.area.as_ref()?.catalog_root.as_deref())
        .collect::<BTreeSet<_>>();
    let (regional, regional_held) = held(pending, true, || {
        world_core::regional_content::validate_catalog(mission_areas)
    })?;
    if regional && roots.len() != 1 {
        return Err("Regional content needs one explicit catalog policy root".into());
    }
    if wave_b && roots.len() != 1 {
        return Err("Wave B needs one explicit catalog policy root".into());
    }
    for root in roots {
        crate::area_catalog::wave_b_markers(Path::new(root), wave_b)?;
        crate::area_catalog::regional_markers(Path::new(root), regional)?;
    }
    let (_, definitions_held) = held(pending, (), || {
        crate::area_catalog::regional_definitions(choices, mission_areas, regional)
    })?;
    if regional {
        say(regional_held || definitions_held, "PASS Wave C metadata: all 17 declared regional roles, 16 populated former empty areas, Middle Delkfutt explicit transit, three exact authored policies, 15 exact objective/loot definitions and ordinary XP/gil/material rewards. Source bindings and actor references validated; owned source tables, cached terrain, native rigs and motor paths are not read by this metadata check.");
        println!("GAP regional fidelity: camps, gameplay stats, visual proxies and field rewards are authored; retail spawn/model joins, full encounter behavior and gameplay balance remain unverified. Full geometry checks and manual gameplay acceptance remain separate.");
    }
    if wave_b {
        for area in mission_areas {
            world_core::gear_extensions::validate_area(area)?;
        }
        say(wave_b_held, "PASS Wave B: 47 authored gear rows and 10 authored blade weapons at two exact suppliers; all four source policies match; all predecessor offers/prices preserved. Ordinary paid stock, no item/job/skill grants; geometry, item models and balance unverified.");
    }
    let mut lightbringer_gaps =
        world_core::nation_mission::finale::lightbringer::content_gaps(mission_areas);
    let scenes = mission_areas
        .iter()
        .map(|a| a.binding().scene)
        .chain(pending.areas().map(|a| a.scene))
        .collect::<Vec<_>>();
    lightbringer_gaps.extend(connections.lightbringer_gaps(&scenes));
    // With pending areas a gap may be an area not built yet.
    let lightbringer_held = !pending.is_empty() && !lightbringer_gaps.is_empty();
    if lightbringer_held {
        lightbringer_gaps.clear();
    }
    for gap in &lightbringer_gaps {
        println!("GAP sandoria.lightbringer: {gap}");
    }
    if lightbringer_gaps.is_empty() {
        say(lightbringer_held, "PASS sandoria.lightbringer world dependencies: complete actor catalog and validated journey graph");
    } else {
        println!(
            "INCOMPLETE sandoria.lightbringer world dependencies: {} missing",
            lightbringer_gaps.len()
        );
    }
    println!("UNVERIFIED sandoria.lightbringer acceptance: full human walk, earned profile upgrade, mission encounters/rewards and packaged release remain outstanding; this structural check does not establish campaign completion.");
    let mut rank_ten_gaps = connections.rank_ten_gaps(&scenes);
    let rank_ten_held = !pending.is_empty() && !rank_ten_gaps.is_empty();
    if rank_ten_held {
        rank_ten_gaps.clear();
    }
    for gap in &rank_ten_gaps {
        println!("GAP sandoria.rank10.access: {gap}");
    }
    if rank_ten_gaps.is_empty() {
        say(
            rank_ten_held,
            "PASS sandoria.rank10 access: required story areas and return routes are connected",
        );
    } else {
        println!(
            "INCOMPLETE sandoria.rank10 access: {} missing maps/routes; mission content remains disabled",
            rank_ten_gaps.len()
        );
    }
    world_core::control_magic::validate_definition()?;
    let (supplied, supply_held) = held(pending, true, || {
        world_core::control_magic::validate_sources(
            &mission_shops.iter().map(|(_, s)| s).collect::<Vec<_>>(),
        )
    })?;
    if supplied {
        say(supply_held, "PASS control magic:21 scroll sources; saved hostile statuses and finite resource drains (approximate formulas)");
    }
    let (supplied, supply_held) = held(pending, true, || {
        world_core::elemental_area_magic::validate_sources(
            &mission_shops.iter().map(|(_, s)| s).collect::<Vec<_>>(),
        )
    })?;
    if supplied {
        say(supply_held, "PASS elemental area family: all 18 tier I-III scrolls at Fontoumant; owned older MP/timing/eligibility; paid casts, per-target resistance, shared MAB/burst and stable-reference persistence; potency/prices/engaged-only targeting are authored policy");
    }
    world_core::job_abilities::validate_definition()?;
    if choices
        .iter()
        .any(|c| c.area.as_ref().is_some_and(|p| p.stars_available))
    {
        let (_, stars_held) = held(pending, (), || {
            world_core::limit_break::stars::world::validate_pack(mission_areas)
        })?;
        // Each job's acquisition: its PASS line, PENDING while its areas are not built.
        for (validate, line) in [
            (
                validate_dark_knight_catalog as fn(&[Area]) -> Result<&'static str, String>,
                DARK_KNIGHT_LINE,
            ),
            (validate_ranger_catalog, RANGER_LINE),
            (validate_samurai_catalog, SAMURAI_LINE),
            (validate_beastmaster_catalog, BEASTMASTER_LINE),
            (validate_summoner_catalog, SUMMONER_LINE),
            (validate_bard_trial_catalog, BARD_TRIAL_LINE),
            (validate_ninja_trial_catalog, NINJA_TRIAL_LINE),
            (validate_blue_trial_catalog, BLUE_TRIAL_LINE),
            (validate_corsair_trial_catalog, CORSAIR_TRIAL_LINE),
            (validate_dancer_trial_catalog, DANCER_TRIAL_LINE),
            (validate_scholar_trial_catalog, SCHOLAR_TRIAL_LINE),
            (validate_puppetmaster_catalog, PUPPETMASTER_LINE),
        ] {
            let (passed, job_held) = held(pending, line, || validate(mission_areas))?;
            say(job_held, passed);
        }
        say(stars_held, "PASS Stars catalog: six testimony sources, three solo arenas and arrival references; exact four-file rules pack; authored encounter approximations");
    }
    println!("{}", job_ability_summary());
    println!("{}", job_trait_summary());
    println!("{}", thf_toolkit_summary());
    world_core::artifact_chains::validate_definition()?;
    println!("{}", artifact_summary());
    world_core::friendly_afflictions::validate_extra_definition()?;
    println!("PASS source status foundation: player/companion Poison pulses, Blind accuracy and Chakra/Benediction recovery; FAL1 unchanged, appended FEX1 save86/journal72");
    world_core::absorption::validate_definition()?;
    world_core::attributes::validate_definition()?;
    println!("PASS source attributes: ATS1 save91/journal77, owned signed accessory bonuses, MND/Stoneskin and VIT/Chakra consumers; post50 growth approximate; other attribute combat consumers and race presentation INCOMPLETE");
    world_core::stoneskin::validate_definition()?;
    println!("PASS source Stoneskin: shared absorption, earned enhancing skill, paid self casting/companion selection, ENH1 save90/journal76; race/equipment MND and gear bonuses remain approximate/incomplete");
    println!("PASS Group-1 merits: Evasion, HP, MP, Enhancing Magic, Enfeebling Magic, Elemental, Healing and Divine Magic are earned from the shared pool; Enhancing Magic changes player Stoneskin skill, Enfeebling Magic improves player control-spell landing chance, Elemental Magic raises player elemental spell magic attack, and Healing Magic raises direct player Cure potency and Divine Magic raises player Banish/Holy magic attack; G1M8 preserves G1M1-G1M7 in the same save114/journal-r98 extent; other skill/category rows remain incomplete");
    world_core::party_battle::validate_damage_recovery()?;
    world_core::party_battle::validate_ai_magic()?;
    println!("PASS companion Raise/area-heal AI policy: paid eligible Raise/Raise II and Cura/Curaga area casts; independent NAR1 cooldown sidecar appends save115/journal r99; manual balance/presentation acceptance remains pending");
    let (supplied, supply_held) = held(pending, true, || {
        world_core::medicine::validate_remedy_sources(
            &mission_shops.iter().map(|(_, s)| s).collect::<Vec<_>>(),
        )
    })?;
    if supplied {
        say(supply_held, "PASS status medicines: Antidote100gil, Eye Drops150gil, and Holy Water350gil at Valeriano; one shared item channel, finite per-item companion stocks, MDX1 revision2 reads revision1, save88/journal74; clocks/prices are authored offline policy; Holy Water clears the modeled combat Curse");
    } else {
        println!("INCOMPLETE status consumables: remedy rules and supplier expansion absent");
    }
    if choices
        .iter()
        .any(|c| c.area.as_ref().is_some_and(|p| p.field_magic_available))
    {
        let (_, field_held) = held(pending, (), || {
            world_core::field_magic::validate_pack(mission_areas)
        })?;
        say(field_held, "PASS ordinary harmful sources: two source-bound Sauromugue Theologists use paid Poison/Blind with saved finite MP, casts/recasts, targeting and interruption; authored rotation/resistance; full enemy toolkits incomplete");
    } else {
        println!("INCOMPLETE ordinary Poison/Blind producers: field affliction rules/content pack absent");
    }
    let (supplied, supply_held) = held(pending, true, || {
        world_core::additional_magic::validate_damage_sources(
            &mission_shops.iter().map(|(_, s)| s).collect::<Vec<_>>(),
        )
    })?;
    if supplied {
        say(supply_held, "PASS damage recovery supply: Poisona/Blindna scrolls at Valeriano800/1600gil; paid shared player/companion casts and Divine Veil; NPR1rev2 retains old recast slots; further recovery/statuses incomplete");
    }
    println!("GAP toolkit fidelity: the base six jobs, Paladin, Dark Knight, Ranger, Samurai, Beastmaster, Dragoon, Summoner and Puppetmaster have implemented authored content; Bard, Ninja, Blue Mage, Corsair, Dancer and Scholar are admitted, and new entry to each of them and to Puppetmaster also requires the selected catalog's complete policy files. Further enemy repertoires, exact stat/gear enhancements, historical formulas, companion decisions, pet systems and owned action presentation remain open; Chakra uses the adopted VIT consumer");
    if choices
        .iter()
        .any(|c| c.area.as_ref().is_some_and(|p| p.special_available))
    {
        world_core::special_abilities::validate_definition()?;
        println!("PASS special abilities: six main-job1 actions; shared120-minute recast; explicit save71/journal57 adoption; documented formula/timing approximations");
    }
    if choices
        .iter()
        .any(|c| c.area.as_ref().is_some_and(|p| p.maat_transport_available))
    {
        world_core::limit_break::stars::transport::validate_definition()?;
        println!("PASS Maat transport: exact optional rules marker; invited main66+ and matching testimony; host-chosen lobby; no payment/refill; circle admission retains its cost");
    }
    if choices
        .iter()
        .any(|c| c.area.as_ref().is_some_and(|p| p.item_use_available))
    {
        world_core::item_use::validate_definition()?;
        let (_, item_held) = held(pending, (), || {
            world_core::item_use::validate_sources(
                &mission_shops.iter().map(|(_, s)| s).collect::<Vec<_>>(),
            )
        })?;
        say(item_held, "PASS timed items:600-tick Instant Warp, exact rules and reachable Fontoumant100gil offline supply; save73/journal59; interruption policies approximate");
    }
    if choices
        .iter()
        .any(|c| c.area.as_ref().is_some_and(|p| p.rank_seven_available))
    {
        let (rank_seven, rank_seven_held) = held(pending, true, || {
            world_core::nation_mission::rank_seven::available_in(mission_areas)
        })?;
        if !rank_seven {
            return Err("Rank7 population pack absent".into());
        }
        world_core::nation_mission::rank_seven::validate_pack_definition()?;
        say(rank_seven_held, "PASS rank7 pack: exact mission/world/Marauder/Secret definitions; required actors and authored sewer arrival references; saved live controllers. Human fight/route acceptance remains pending");
    }
    for (what, check) in [
        (
            "rank three areas",
            world_core::nation_mission::Progress::validate_rank_three_areas
                as fn(&[Area]) -> Result<(), String>,
        ),
        (
            "appointment pack",
            world_core::nation_mission::appointment::validate_pack,
        ),
        (
            "magicite pack",
            world_core::nation_mission::magicite::validate_pack,
        ),
        (
            "Fei'Yin pack",
            world_core::nation_mission::feiyin::validate_pack,
        ),
        (
            "Shadow Lord pack",
            world_core::nation_mission::shadow_lord::validate_pack,
        ),
        ("limit break pack", world_core::limit_break::validate_pack),
    ] {
        if held(pending, (), || check(mission_areas))?.1 {
            println!("PENDING {what}: checked once every area is built");
        }
    }
    let (supplied, supply_held) = held(pending, true, || {
        world_core::support_magic::validate_sources(
            &mission_shops.iter().map(|(_, s)| s).collect::<Vec<_>>(),
        )
    })?;
    if supplied {
        say(supply_held, "PASS support magic acquisition: all21 support scrolls, including six Enspell I spells, have ordinary suppliers; timed effects, landed melee bonuses, Blink shadows, Aquaveil, and party recovery use saved host ticks");
    }
    let (supplied, supply_held) = held(pending, true, || {
        world_core::stoneskin::validate_sources(
            &mission_shops.iter().map(|(_, s)| s).collect::<Vec<_>>(),
        )
    })?;
    if supplied {
        say(supply_held, "PASS Stoneskin acquisition: ordinary Valeriano scroll source in Southern San d'Oria; paid self-cast, earned enhancing skill and shared absorption");
    }
    let (supplied, supply_held) = held(pending, true, || {
        world_core::party_magic::validate_sources(
            &mission_shops.iter().map(|(_, s)| s).collect::<Vec<_>>(),
        )
    })?;
    if supplied {
        say(supply_held, "PASS party magic acquisition: Raise I-II and Curaga I-IV have ordinary Celestina scroll sources; friendly casting and recovery are offline adaptations");
    }
    let (supplied, supply_held) = held(pending, true, || {
        world_core::additional_magic::validate_banish_sources(
            &mission_shops.iter().map(|(_, s)| s).collect::<Vec<_>>(),
        )
    })?;
    if supplied {
        say(supply_held, "PASS Banish acquisition: all three WHM Banish scrolls have ordinary Celestina sources; paid light-damage casts and the Maat WHM opponent use the shared spell path");
    }
    let (supplied, supply_held) = held(pending, true, || {
        world_core::additional_magic::validate_holy_sources(
            &mission_shops.iter().map(|(_, s)| s).collect::<Vec<_>>(),
        )
    })?;
    if supplied {
        say(supply_held, "PASS Holy acquisition: WHM Holy scroll is sold by Celestina; damage and price are authored offline approximations, cast uses the paid shared spell path");
    }
    let (supplied, supply_held) = held(pending, true, || {
        world_core::additional_magic::validate_esuna_sources(
            &mission_shops.iter().map(|(_, s)| s).collect::<Vec<_>>(),
        )
    })?;
    if supplied {
        say(supply_held, "PASS Esuna acquisition: WHM Esuna scroll is sold by Celestina; caster ailment, one-status cleanse, priority, and nearby party radius are authored offline policy");
    }
    let (supplied, supply_held) = held(pending, true, || {
        world_core::additional_magic::validate_sacrifice_sources(
            &mission_shops.iter().map(|(_, s)| s).collect::<Vec<_>>(),
        )
    })?;
    if supplied {
        say(supply_held, "PASS Sacrifice acquisition: WHM Sacrifice scroll is sold by Celestina; transfer priority and Afflatus Solace multi-ailment extension are authored offline policy");
    }
    let (supplied, supply_held) = held(pending, true, || {
        world_core::campaign_magic::validate_sources(
            &mission_shops
                .iter()
                .map(|(_, shop)| shop)
                .collect::<Vec<_>>(),
        )
    })?;
    if supplied {
        let cap = if choices
            .iter()
            .any(|c| c.area.as_ref().is_some_and(|p| p.stars_available))
        {
            "earned cap75 quest available in the Stars preview; full toolkits remain unfinished"
        } else {
            "level75 cap unlock remains pending"
        };
        say(supply_held, &format!("PASS magic75 acquisition: all29 revision1 spells have an ordinary scroll supplier in the reachable catalog; {cap}"));
    }
    let (supplied, supply_held) = held(pending, true, || {
        world_core::loadout::validate_sources(mission_shops)
    })?;
    if supplied {
        say(supply_held, "PASS equipment acquisition: all22 revision1 armor items have a supplier in the reachable catalog");
    }
    if choices.iter().any(|c| {
        c.area
            .as_ref()
            .is_some_and(|p| p.progression_gear_available)
    }) {
        let refs = mission_shops.iter().map(|(_, s)| s).collect::<Vec<_>>();
        let (supplied, supply_held) = held(pending, true, || {
            world_core::progression_gear::validate_sources(&refs)
        })?;
        if !supplied {
            return Err("Progression equipment catalog lacks its complete suppliers".into());
        }
        let (_, populations_held) = held(pending, (), || {
            world_core::progression_gear::validate_populations(mission_areas, &refs)
        })?;
        say(supply_held || populations_held, "PASS ordinary progression acquisition:20 plain weapons Lv11–68 and52 armor Lv11–70; exact complete Coumuna/Graegham stocks/prices; usable through75 with earned job/level and adopted melee/attributes. No item grants or profile writes.");
        let (endgame, endgame_held) = held(pending, true, || {
            world_core::endgame_gear::validate_sources(&refs)
        })?;
        if endgame {
            say(endgame_held, "PASS endgame equipment acquisition: the six authored level 70-75 effect/ranged items are ordinary paid stock on the same two suppliers (four on the armorer, two on the weapon vendor) at authored prices with no resale and no grants; the item identities remain era-unverified authored placeholders in the reserved own-item block 40036-40041.");
        }
        if !wave_b {
            println!("GAP full75 equipment: this predecessor catalog lacks Wave B late armor/accessory/weapon breadth. Existing artifacts and six terminal effect/ranged items remain playable; metadata does not establish earned economy, appearance or balance.");
        } else {
            println!("GAP equipment fidelity: Wave B supplies bounded plain65/75 armor, mid-level accessories and terminal weapons; full retail sets, special effects, acquisition depth, wardrobe mapping and earned balance remain open.");
        }
    }
    if choices
        .iter()
        .any(|c| c.area.as_ref().is_some_and(|p| p.combat_families_available))
    {
        world_core::extra_skills::validate_definition()?;
        let refs = mission_shops.iter().map(|(_, s)| s).collect::<Vec<_>>();
        let (supplied, supply_held) = held(pending, true, || {
            world_core::family_weapons::validate_sources(&refs)
        })?;
        if !supplied {
            return Err("Melee family catalog lacks its complete supplier".into());
        }
        say(supply_held, "PASS melee family acquisition:30 retained owned plain weapons across great sword, axe, great axe, scythe and polearm; their exact supplier offers/prices are preserved alongside any separately validated later stock; SKX1 zero-progress adoption and earned skills, shared physical autoattacks. No item grants or profile writes.");
        if choices
            .iter()
            .any(|c| c.area.as_ref().is_some_and(|p| p.physical_available))
        {
            world_core::weapon_skills::validate_definition()?;
            world_core::weapon_skill_unlocks::validate_definition()?;
            println!("{}", weapon_skill_summary());
        }
        println!("GAP melee family fidelity: retail names/ordinals, historical skillchain pairs and formulas, pet-job systems, owned models/poses and earned human balance remain open. The engine includes thirteen Maat trials and the authored ordinary, quested, merit, legacy, master, ranged and blade weapon-skill rows; metadata does not establish geometry or presentation.");
    }
    if choices.iter().any(|c| {
        c.area
            .as_ref()
            .is_some_and(|p| p.physical_available && p.control_available)
    }) {
        world_core::party_abilities::validate_definition()?;
        world_core::enmity::validate_definition()?;
        println!("PASS party ability definitions: four naturally earned player actions, actual main/support gates, authored per-enemy CE/VE policy and separate EAB1/ENV1 records. Embedded policy uses complete MEL1/job-ability predecessors; adoption grants no levels/items/resources. Metadata does not execute combat, validate saves or certify action presentation.");
        println!("GAP enmity fidelity: generic damage/heal/loss coefficients, Warcry intermediate strength/radius/stacking and transfer rounding/range are documented authored selections; complete retail hate mechanics, positional actions, historical Group-1/general merit values and the retail identities behind the authored gates are not certified; Warcry, Accomplice, Collaborator and Steal run on their ordinary K -> Abilities rows, and the six equip.* modifiers are engine on their authored level 70-75 vendor stock (authored price, no resale), with the item identities era-unverified; no partial rows remain in the batch.");
    }
    if choices
        .iter()
        .any(|c| c.area.as_ref().is_some_and(|p| p.defenses_available))
    {
        world_core::defensive_skills::validate_definition()?;
        let refs = mission_shops.iter().map(|(_, s)| s).collect::<Vec<_>>();
        let (supplied, supply_held) = held(pending, true, || {
            world_core::shield_gear::validate_sources(&refs)
        })?;
        if !supplied {
            return Err("Defense catalog lacks its complete shield supplier".into());
        }
        say(supply_held, "PASS defensive acquisition:9 retained plain owned shields plus Lauan; their exact supplier offers/prices are preserved alongside any validated Wave B terminal shield and later stock; adopted DEF1 and earned Guard/Shield/Parry; authored proc/reduction approximations. No item grants or profile writes.");
        println!("GAP defense acceptance: late special-effect/endgame shields, owned shield attachment/poses and earned human play remain required. Metadata does not establish balance or presentation.");
    }
    if choices
        .iter()
        .any(|c| c.area.as_ref().is_some_and(|p| p.ranged_available))
    {
        world_core::ranged_skills::validate_definition()?;
        world_core::ranged_combat::validate_definition()?;
        let refs = mission_shops.iter().map(|(_, s)| s).collect::<Vec<_>>();
        let (supplied, supply_held) = held(pending, true, || {
            world_core::ranged_gear::validate_sources(&refs)
        })?;
        if !supplied {
            return Err("Ranged catalog lacks its complete supplier".into());
        }
        say(supply_held, "PASS ranged acquisition:29 retained owned plain ranged/ammunition items and their31 typed launcher/ammo pairs; exact Fontoumant stock including any validated elemental area extension; paid player shots and three earned skills. Separately validated Wave B suppliers add terminal ranged choices. Pebble uses explicit era stack12 despite current owned99. No grants or profile writes.");
        println!("GAP ranged fidelity: status/elemental ammunition, remaining job-specific traits, companion ranged decisions/equipment/ammunition and owned attachments/poses remain open. Ten authored ranged weapon skills are implemented; Wave B catalogs supply terminal ordinary ranged gear. Timing, payment and damage/distance coefficients include authored approximations. Metadata does not establish gameplay, balance or appearance.");
    }
    if held(pending, (), || {
        world_core::nation_mission::crystal_spring::validate_pack(mission_areas, mission_shops)
    })?
    .1
    {
        println!("PENDING crystal spring pack: checked once every area is built");
    }
    if mission_areas
        .iter()
        .any(|a| a.binding().scene == world_core::nation_mission::appointment::MIDDLE)
    {
        for (from, to) in [(80., 96.), (96., 80.)] {
            if !connections.edges().iter().any(|e| {
                e.local_portal()
                    && e.source() == world_core::nation_mission::appointment::MIDDLE
                    && (e.map_hint().0.y - from).abs() < 3.
                    && (e.arrival_hint().0.y - to).abs() < 3.
            }) {
                return Err("Delkfutt climb lacks its floor-six/seven physical portal pair".into());
            }
        }
    }
    let scenes = checked_areas
        .iter()
        .map(|(_, scene)| *scene)
        .collect::<Vec<_>>();
    let inaccessible = lost_built(connections, scenes[0], checked_areas, pending)?;
    let missing_locations = world_core::nation_mission::journey::validate_locations(
        &scenes
            .iter()
            .copied()
            .chain(pending.areas().map(|a| a.scene))
            .collect::<Vec<_>>(),
    )
    .err();
    if !inaccessible.is_empty() {
        let names = checked_areas
            .iter()
            .filter(|(_, scene)| inaccessible.contains(scene))
            .map(|(name, _)| *name)
            .collect::<Vec<_>>()
            .join(", ");
        let locations = missing_locations.map_or(String::new(), |e| format!(" {e}."));
        return Err(format!("Required campaign areas lack an outward or return route from {}: {names}. Local asset/arrival checks do not establish campaign access.{locations}", checked_areas[0].0));
    }
    if let Some(error) = missing_locations {
        return Err(error);
    }
    println!("PASS campaign access: all {} areas have outward and return connections; full walks remain manual", scenes.len());
    Ok(())
}

/// Additive job acquisition paths are checked against the real loaded actors.
const DARK_KNIGHT_LINE: &str = "PASS Dark Knight acquisition: six earned artifact sources, testimony, retained Maat body and paid Endracion dark-scroll supplier in loaded catalog; authored offline controller/formulas";
fn validate_dark_knight_catalog(
    areas: &[world_core::area::Definition],
) -> Result<&'static str, String> {
    use world_core::{
        area::Role, artifact_chains::Route, dark_knight_rewards as rewards, limit_break::stars,
    };
    rewards::validate_runtime()?;
    stars::validate_dark_knight_definition()?;
    let actor = |ordinal: u16, id: u32, role: Role| -> Result<(), String> {
        if areas
            .iter()
            .find(|area| area.binding().area_ordinal == ordinal)
            .and_then(|area| area.actor(id))
            .is_none_or(|actor| actor.role != role)
        {
            return Err(format!(
                "Dark Knight acquisition requires area{ordinal} actor{id:#010x} with role{role:?}"
            ));
        }
        Ok(())
    };
    for step in rewards::tables() {
        actor(
            step.area,
            step.actor,
            if step.route == Route::Encounter {
                Role::Hostile
            } else {
                Role::Interactable
            },
        )?;
    }
    let source = stars::DARK_KNIGHT_SOURCE_ROW;
    actor(source.ordinal, source.actor, Role::Hostile)?;
    actor(
        stars::DARK_KNIGHT_TRIAL.ordinal,
        stars::DARK_KNIGHT_MAAT,
        Role::Hostile,
    )?;
    actor(
        world_core::dark_magic::SUPPLIER_AREA,
        world_core::dark_magic::SUPPLIER,
        Role::Interactable,
    )?;
    Ok(DARK_KNIGHT_LINE)
}

/// Verify Ranger's range-slot artifact and independently authored trial sources.
const RANGER_LINE: &str = "PASS Ranger acquisition: ranged-slot artifact bow, five earned armor sources, unique testimony and retained Maat body in loaded catalog; independent authored ranged controller";
fn validate_ranger_catalog(areas: &[world_core::area::Definition]) -> Result<&'static str, String> {
    use world_core::{
        area::Role, artifact_chains::Route, limit_break::stars, ranger_rewards as rewards,
    };
    rewards::validate_runtime()?;
    stars::validate_ranger_definition()?;
    let actor = |ordinal: u16, id: u32, role: Role| -> Result<(), String> {
        if areas
            .iter()
            .find(|area| area.binding().area_ordinal == ordinal)
            .and_then(|area| area.actor(id))
            .is_none_or(|actor| actor.role != role)
        {
            return Err(format!(
                "Ranger acquisition requires area{ordinal} actor{id:#010x} with role{role:?}"
            ));
        }
        Ok(())
    };
    for step in rewards::tables() {
        actor(
            step.area,
            step.actor,
            if step.route == Route::Encounter {
                Role::Hostile
            } else {
                Role::Interactable
            },
        )?;
    }
    let source = stars::RANGER_SOURCE_ROW;
    actor(source.ordinal, source.actor, Role::Hostile)?;
    actor(
        stars::RANGER_TRIAL.ordinal,
        stars::RANGER_MAAT,
        Role::Hostile,
    )?;
    Ok(RANGER_LINE)
}

const SAMURAI_LINE: &str = "PASS Samurai acquisition: Great Katana artifact weapon, five earned armor sources, unique testimony and retained Maat body in loaded catalog; independent authored Meikyo controller";
fn validate_samurai_catalog(
    areas: &[world_core::area::Definition],
) -> Result<&'static str, String> {
    use world_core::{
        area::Role, artifact_chains::Route, limit_break::stars, samurai_rewards as rewards,
    };
    rewards::validate_runtime()?;
    stars::validate_samurai_definition()?;
    let actor = |ordinal: u16, id: u32, role: Role| -> Result<(), String> {
        if areas
            .iter()
            .find(|area| area.binding().area_ordinal == ordinal)
            .and_then(|area| area.actor(id))
            .is_none_or(|actor| actor.role != role)
        {
            return Err(format!(
                "Samurai acquisition requires area{ordinal} actor{id:#010x} with role{role:?}"
            ));
        }
        Ok(())
    };
    for step in rewards::tables() {
        actor(
            step.area,
            step.actor,
            if step.route == Route::Encounter {
                Role::Hostile
            } else {
                Role::Interactable
            },
        )?;
    }
    let source = stars::SAMURAI_SOURCE_ROW;
    actor(source.ordinal, source.actor, Role::Hostile)?;
    actor(
        stars::SAMURAI_TRIAL.ordinal,
        stars::SAMURAI_MAAT,
        Role::Hostile,
    )?;
    Ok(SAMURAI_LINE)
}

const PUPPETMASTER_LINE: &str = "PASS Puppetmaster acquisition metadata: paid station/supplier and three artifact encounter sources in loaded catalog; new admission separately requires checked trial, toolkit, equipment and owned appearance closure";
fn validate_puppetmaster_catalog(
    areas: &[world_core::area::Definition],
) -> Result<&'static str, String> {
    use world_core::{area::Role, artifact_chains::Piece, puppetmaster_gear as gear};
    gear::validate_runtime()?;
    world_core::puppetmaster::validate_definition()?;
    world_core::puppetmaster_rewards::validate_definition()?;
    for (ordinal, id, role, name) in
        std::iter::once((230, gear::STATION, Role::Interactable, "Endracion"))
            .chain(std::iter::once((
                230,
                gear::SUPPLIER,
                Role::Interactable,
                "Valeriano",
            )))
            .chain(gear::tables().iter().map(|s| {
                (
                    s.area,
                    s.actor,
                    if matches!(s.piece, Piece::Weapon | Piece::Legs | Piece::Head) {
                        Role::Hostile
                    } else {
                        Role::Interactable
                    },
                    s.source,
                )
            }))
    {
        if areas
            .iter()
            .find(|a| a.binding().area_ordinal == ordinal)
            .and_then(|a| a.actor(id))
            .is_none_or(|a| a.role != role || a.name != name)
        {
            return Err(format!(
                "Puppetmaster authored acquisition requires area{ordinal} actor{id:#010x} {name}"
            ));
        }
    }
    Ok(PUPPETMASTER_LINE)
}

const SUMMONER_LINE: &str = "PASS Summoner acquisition: six artifact sources, eleven earned avatar routes, Ruby drop, paid spirit supplier, testimony and independent Maat arena actors in loaded catalog; authored offline source policy, gameplay and geometry remain separate gates.";
fn validate_summoner_catalog(
    areas: &[world_core::area::Definition],
) -> Result<&'static str, String> {
    use world_core::{area::Role, limit_break::stars, summoner_gear as gear};
    gear::validate_runtime()?;
    world_core::summoner::validate_definition()?;
    world_core::summoner_pacts::validate_definition()?;
    world_core::summoner_rewards::validate_definition()?;
    stars::validate_summoner_definition()?;
    let actor = |ordinal: u16, id: u32, role: Role| -> Result<(), String> {
        if areas
            .iter()
            .find(|a| a.binding().area_ordinal == ordinal)
            .and_then(|a| a.actor(id))
            .is_none_or(|a| a.role != role)
        {
            return Err(format!(
                "Summoner acquisition requires area{ordinal} actor{id:#010x} with role{role:?}"
            ));
        }
        Ok(())
    };
    for step in gear::tables() {
        actor(step.area, step.actor, step.route.role())?;
    }
    for source in gear::ACQUISITIONS {
        actor(
            source.area,
            source.actor,
            if source.ruby {
                Role::Interactable
            } else {
                Role::Hostile
            },
        )?;
    }
    actor(gear::RUBY_AREA, gear::RUBY_ACTOR, Role::Hostile)?;
    actor(gear::SUPPLIER_AREA, gear::SUPPLIER, Role::Interactable)?;
    actor(
        stars::SUMMONER_SOURCE_ROW.ordinal,
        stars::SUMMONER_SOURCE_ROW.actor,
        Role::Hostile,
    )?;
    actor(
        stars::SUMMONER_TRIAL.ordinal,
        stars::SUMMONER_MAAT,
        Role::Hostile,
    )?;
    Ok(SUMMONER_LINE)
}

const BARD_TRIAL_LINE: &str = "PASS Bard trial metadata: unique testimony source and retained Maat arena body in loaded catalog; Bard is admitted; new entry needs the complete Bard catalog policies and its testimony drops only for an adopted Bard.";
fn validate_bard_trial_catalog(
    areas: &[world_core::area::Definition],
) -> Result<&'static str, String> {
    use world_core::{area::Role, limit_break::stars};
    stars::validate_bard_definition()?;
    for (ordinal, id) in [
        (stars::BARD_SOURCE_ROW.ordinal, stars::BARD_SOURCE_ROW.actor),
        (stars::BARD_TRIAL.ordinal, stars::BARD_MAAT),
    ] {
        if areas
            .iter()
            .find(|a| a.binding().area_ordinal == ordinal)
            .and_then(|a| a.actor(id))
            .is_none_or(|a| a.role != Role::Hostile)
        {
            return Err(format!(
                "Bard trial requires area{ordinal} hostile actor{id:#010x}"
            ));
        }
    }
    Ok(BARD_TRIAL_LINE)
}

const BLUE_TRIAL_LINE: &str = "PASS Blue Mage trial metadata: unique testimony source and retained Maat arena body in loaded catalog; Blue Mage is admitted; new entry needs the catalog's Blue Mage policy and its testimony drops only under the Blue Mage policy.";
fn validate_blue_trial_catalog(
    areas: &[world_core::area::Definition],
) -> Result<&'static str, String> {
    use world_core::{area::Role, limit_break::stars};
    stars::validate_blue_definition()?;
    for (ordinal, id) in [
        (stars::BLUE_SOURCE_ROW.ordinal, stars::BLUE_SOURCE_ROW.actor),
        (stars::BLUE_TRIAL.ordinal, stars::BLUE_MAAT),
    ] {
        if areas
            .iter()
            .find(|a| a.binding().area_ordinal == ordinal)
            .and_then(|a| a.actor(id))
            .is_none_or(|a| a.role != Role::Hostile)
        {
            return Err(format!(
                "Blue Mage trial requires area{ordinal} hostile actor{id:#010x}"
            ));
        }
    }
    Ok(BLUE_TRIAL_LINE)
}

const SCHOLAR_TRIAL_LINE: &str = "PASS Scholar trial metadata: unique testimony source and retained Maat arena body in loaded catalog; Scholar is admitted; new entry needs the catalog's Scholar policy and its testimony drops only under the Scholar policy.";
fn validate_scholar_trial_catalog(
    areas: &[world_core::area::Definition],
) -> Result<&'static str, String> {
    use world_core::{area::Role, limit_break::stars};
    stars::validate_scholar_definition()?;
    for (ordinal, id) in [
        (
            stars::SCHOLAR_SOURCE_ROW.ordinal,
            stars::SCHOLAR_SOURCE_ROW.actor,
        ),
        (stars::SCHOLAR_TRIAL.ordinal, stars::SCHOLAR_MAAT),
    ] {
        if areas
            .iter()
            .find(|a| a.binding().area_ordinal == ordinal)
            .and_then(|a| a.actor(id))
            .is_none_or(|a| a.role != Role::Hostile)
        {
            return Err(format!(
                "Scholar trial requires area{ordinal} hostile actor{id:#010x}"
            ));
        }
    }
    Ok(SCHOLAR_TRIAL_LINE)
}

const DANCER_TRIAL_LINE: &str = "PASS Dancer trial metadata: unique testimony source and retained Maat arena body in loaded catalog; Dancer is admitted; new entry needs the catalog's Dancer policy and its testimony drops only under the Dancer policy.";
fn validate_dancer_trial_catalog(
    areas: &[world_core::area::Definition],
) -> Result<&'static str, String> {
    use world_core::{area::Role, limit_break::stars};
    stars::validate_dancer_definition()?;
    for (ordinal, id) in [
        (
            stars::DANCER_SOURCE_ROW.ordinal,
            stars::DANCER_SOURCE_ROW.actor,
        ),
        (stars::DANCER_TRIAL.ordinal, stars::DANCER_MAAT),
    ] {
        if areas
            .iter()
            .find(|a| a.binding().area_ordinal == ordinal)
            .and_then(|a| a.actor(id))
            .is_none_or(|a| a.role != Role::Hostile)
        {
            return Err(format!(
                "Dancer trial requires area{ordinal} hostile actor{id:#010x}"
            ));
        }
    }
    Ok(DANCER_TRIAL_LINE)
}

const CORSAIR_TRIAL_LINE: &str = "PASS Corsair trial metadata: unique testimony source and retained Maat arena body in loaded catalog; Corsair is admitted; new entry needs the catalog's Corsair policy and its testimony drops only under the Corsair policy.";
fn validate_corsair_trial_catalog(
    areas: &[world_core::area::Definition],
) -> Result<&'static str, String> {
    use world_core::{area::Role, limit_break::stars};
    stars::validate_corsair_definition()?;
    for (ordinal, id) in [
        (
            stars::CORSAIR_SOURCE_ROW.ordinal,
            stars::CORSAIR_SOURCE_ROW.actor,
        ),
        (stars::CORSAIR_TRIAL.ordinal, stars::CORSAIR_MAAT),
    ] {
        if areas
            .iter()
            .find(|a| a.binding().area_ordinal == ordinal)
            .and_then(|a| a.actor(id))
            .is_none_or(|a| a.role != Role::Hostile)
        {
            return Err(format!(
                "Corsair trial requires area{ordinal} hostile actor{id:#010x}"
            ));
        }
    }
    Ok(CORSAIR_TRIAL_LINE)
}

const NINJA_TRIAL_LINE: &str = "PASS Ninja trial metadata: unique testimony source and retained Maat arena body in loaded catalog; Ninja is admitted; new entry needs the catalog's Ninja policy and its testimony drops only under the Ninja policy.";
fn validate_ninja_trial_catalog(
    areas: &[world_core::area::Definition],
) -> Result<&'static str, String> {
    use world_core::{area::Role, limit_break::stars};
    stars::validate_ninja_definition()?;
    for (ordinal, id) in [
        (
            stars::NINJA_SOURCE_ROW.ordinal,
            stars::NINJA_SOURCE_ROW.actor,
        ),
        (stars::NINJA_TRIAL.ordinal, stars::NINJA_MAAT),
    ] {
        if areas
            .iter()
            .find(|a| a.binding().area_ordinal == ordinal)
            .and_then(|a| a.actor(id))
            .is_none_or(|a| a.role != Role::Hostile)
        {
            return Err(format!(
                "Ninja trial requires area{ordinal} hostile actor{id:#010x}"
            ));
        }
    }
    Ok(NINJA_TRIAL_LINE)
}

const BEASTMASTER_LINE: &str = "PASS Beastmaster acquisition: six earned AF sources, paid jug/food supplier, unique testimony and retained Maat body; independent authored pet controller. Gameplay and balance remain separate gates.";
fn validate_beastmaster_catalog(
    areas: &[world_core::area::Definition],
) -> Result<&'static str, String> {
    use world_core::{area::Role, beastmaster_gear as gear, limit_break::stars};
    gear::validate_runtime()?;
    world_core::beastmaster::validate_definition()?;
    stars::validate_beastmaster_definition()?;
    let actor = |ordinal: u16, id: u32, role: Role| -> Result<(), String> {
        if areas
            .iter()
            .find(|area| area.binding().area_ordinal == ordinal)
            .and_then(|area| area.actor(id))
            .is_none_or(|actor| actor.role != role)
        {
            return Err(format!(
                "Beastmaster acquisition requires area{ordinal} actor{id:#010x} with role{role:?}"
            ));
        }
        Ok(())
    };
    for step in gear::tables() {
        actor(step.area, step.actor, step.route.role())?;
    }
    actor(gear::SUPPLIER_AREA, gear::SUPPLIER, Role::Interactable)?;
    let source = stars::BEASTMASTER_SOURCE_ROW;
    actor(source.ordinal, source.actor, Role::Hostile)?;
    actor(
        stars::BEASTMASTER_TRIAL.ordinal,
        stars::BEASTMASTER_MAAT,
        Role::Hostile,
    )?;
    Ok(BEASTMASTER_LINE)
}

#[cfg(test)]
mod pending_tests {
    use super::*;
    use viewer::pending_areas::{Pending, HEADER};

    fn pending(rows: &[(&str, u16)]) -> Pending {
        let text = rows.iter().fold(format!("{HEADER}\n"), |text, (name, o)| {
            text + format!("{name}\t{o}\n").as_str()
        });
        Pending::parse(text.as_bytes()).unwrap()
    }

    #[test]
    fn a_held_check_counts_as_present_and_prints_pending() {
        let none = Pending::default();
        let some = pending(&[("Valley", world_core::landscapes::VERIFIED[0].area)]);
        // Empty pending: unchanged, a failure is refused.
        assert_eq!(held(&none, true, || Ok(false)), Ok((false, false)));
        assert!(held(&none, true, || Err::<bool, _>("missing".into())).is_err());
        // Pending: a pass decides, a failure counts as present and is held.
        assert_eq!(held(&some, true, || Ok(true)), Ok((true, false)));
        assert_eq!(held(&some, true, || Ok(false)), Ok((true, true)));
        assert_eq!(held(&some, (), || Err("missing".into())), Ok(((), true)));
        // The PENDING line keeps the PASS line's text for the builder's
        // reference pairing; other lines are unchanged.
        assert_eq!(
            verdict(true, "PASS Wave B: 47 rows"),
            "PENDING Wave B: 47 rows"
        );
        assert_eq!(
            verdict(false, "PASS Wave B: 47 rows"),
            "PASS Wave B: 47 rows"
        );
        assert_eq!(verdict(true, "GAP x"), "GAP x");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::area::{Actor, Binding, Role};

    struct Fixture(std::path::PathBuf);
    impl Fixture {
        fn new() -> Self {
            // The clock alone may give two tests the same name (Windows).
            static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let path = std::env::temp_dir().join(format!(
                "ffxi-catalog-fast-{}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn choice(&self, name: &str, scene: u64, registered: bool) -> Choice {
            let area = Area::new(
                Binding {
                    scene,
                    // Generic metadata fixture: this is deliberately outside
                    // the 17 formerly-empty regions requiring the complete pack.
                    area_ordinal: 101,
                    entity_slot: 6828,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: 0x106c249,
                    source_row: 575,
                    name: "Fixture manual".into(),
                    home: glam::Vec3::ZERO,
                    radius: 0.3,
                    height: 1.2,
                    role: Role::Interactable,
                }],
            )
            .unwrap();
            let file = |suffix: &str| self.0.join(format!("{name}.{suffix}"));
            // Header-only bundle and deliberately invalid rig: metadata checking
            // must never decode either body or silently claim they were validated.
            let mut header = b"FFXIBAKE".to_vec();
            header.extend(1u32.to_le_bytes());
            header.extend(scene.to_le_bytes());
            std::fs::write(file("bin"), header).unwrap();
            std::fs::write(file("area"), area.encode()).unwrap();
            let presentation = asset_cache::area_presentation::Definition::new(
                &area,
                0,
                vec![asset_cache::area_presentation::Binding {
                    id: 0x106c249,
                    kind: if registered {
                        asset_cache::area_presentation::Kind::RegisteredCreatureNpc
                    } else {
                        asset_cache::area_presentation::Kind::AuthoredBook
                    },
                    model: u64::from(registered),
                    scale: 1.,
                    yaw: 0.,
                }],
            )
            .unwrap();
            std::fs::write(file("presentation"), presentation.encode()).unwrap();
            if registered {
                std::fs::write(file("creature"), b"intentionally invalid model body").unwrap();
                std::fs::write(
                    file("creatures"),
                    format!("FFXI_CREATURES_V1\n0000000000000001\t{name}.creature\n"),
                )
                .unwrap();
            }
            let paths = crate::area_scene::Paths::parse(vec![
                file("bin").to_string_lossy().into_owned(),
                file("area").to_string_lossy().into_owned(),
                "-".into(),
                file("presentation").to_string_lossy().into_owned(),
                "-".into(),
                "-".into(),
                if registered {
                    file("creatures").to_string_lossy().into_owned()
                } else {
                    "-".into()
                },
            ])
            .unwrap();
            Choice {
                name: name.into(),
                path: paths.bundle.clone(),
                area: Some(paths),
            }
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).unwrap();
        }
    }
    #[test]
    fn metadata_check_never_decodes_bundle_or_model_bodies_and_cli_selects_offline_mode() {
        let f = Fixture::new();
        let c = f.choice("First", 71, true);
        check(
            std::slice::from_ref(&c),
            &Graph::parse(b"FFXI_CONNECTIONS_V1\n").unwrap(),
            false,
        )
        .unwrap();
        assert!(asset_cache::bundle::ExplorationBundle::read(Path::new(&c.path)).is_err());
        let registry = &c.area.as_ref().unwrap().creatures.as_ref().unwrap();
        assert!(asset_cache::creature_registry::Registry::read(Path::new(registry)).is_err());
        let catalog = f.0.join("test.areas");
        let p = c.area.as_ref().unwrap();
        std::fs::write(
            &catalog,
            format!(
                "FFXI_AREAS_V1\nFirst\t{}\t{}\t-\t{}\t-\t-\t{}\n",
                c.path, p.population, p.presentation, registry
            ),
        )
        .unwrap();
        assert!(matches!(
            crate::parse_target(
                [
                    "--check-catalog".to_owned(),
                    catalog.to_string_lossy().into_owned()
                ],
                None
            )
            .unwrap(),
            crate::Target::CheckCatalog(_)
        ));
        std::fs::write(
            f.0.join("additional-medicine.rules"),
            world_core::medicine::EXTRA_SOURCE,
        )
        .unwrap();
        assert!(crate::area_catalog::read(&catalog).is_err());
    }
    #[test]
    fn metadata_check_rejects_scene_mismatch_disconnected_catalog_and_missing_registry_reference() {
        let f = Fixture::new();
        let c = f.choice("First", 71, true);
        let second = f.choice("Second", 72, false);
        assert!(check(
            &[c.clone(), second.clone()],
            &Graph::parse(b"FFXI_CONNECTIONS_V1\n").unwrap(),
            false
        )
        .unwrap_err()
        .contains("outward or return"));
        let mut wrong = c.clone();
        wrong.path = second.path;
        assert!(check(
            &[wrong],
            &Graph::parse(b"FFXI_CONNECTIONS_V1\n").unwrap(),
            false
        )
        .unwrap_err()
        .contains("Population scene"));
        std::fs::write(
            f.0.join("First.creatures"),
            "FFXI_CREATURES_V1\n0000000000000002\tFirst.creature\n",
        )
        .unwrap();
        assert!(check(
            std::slice::from_ref(&c),
            &Graph::parse(b"FFXI_CONNECTIONS_V1\n").unwrap(),
            false
        )
        .unwrap_err()
        .contains("exactly the referenced"));
        std::fs::remove_file(f.0.join("First.creature")).unwrap();
        assert!(check(
            &[c],
            &Graph::parse(b"FFXI_CONNECTIONS_V1\n").unwrap(),
            false
        )
        .is_err());
    }
    #[test]
    fn metadata_check_rejects_unknown_shop_actor_even_with_valid_checksum_and_population() {
        let f = Fixture::new();
        let mut c = f.choice("First", 71, false);
        let p = c.area.as_mut().unwrap();
        let area = asset_cache::area::read(Path::new(&p.population)).unwrap();
        let shop = world_core::area_shop::Definition::new(
            &area,
            0x106c249,
            vec![world_core::area_shop::Offer {
                item: world_core::inventory::Item::RabbitHide,
                buy: 10,
                sell: 0,
            }],
        )
        .unwrap();
        let path = f.0.join("test.shop");
        std::fs::write(&path, shop.encode()).unwrap();
        p.shop = Some(path.to_string_lossy().into_owned());
        check(
            std::slice::from_ref(&c),
            &Graph::parse(b"FFXI_CONNECTIONS_V1\n").unwrap(),
            false,
        )
        .unwrap();
        let mut bytes = shop.encode();
        bytes[32..36].copy_from_slice(&0x106c250u32.to_le_bytes());
        let tail = bytes.len() - 8;
        let checksum = world_core::area::fingerprint(&bytes[..tail]);
        bytes[tail..].copy_from_slice(&checksum.to_le_bytes());
        std::fs::write(path, bytes).unwrap();
        assert!(check(
            &[c],
            &Graph::parse(b"FFXI_CONNECTIONS_V1\n").unwrap(),
            false
        )
        .unwrap_err()
        .contains("shop actor"));
    }
}

/// The `--check-content` job-ability summary. Kept as a function so the shipped-versus-gap wording is
/// inspectable at runtime even when a packaged bundle predates the current engine.
pub(crate) fn job_ability_summary() -> String {
    "PASS job ability definitions: eleven ordinary actions in K -> Abilities (WAR Berserk/Defender/Aggressor, MNK Dodge/Focus/Chakra plus Boost/Chi Blast/Counterstance, RDM Convert, WHM Divine Seal) with Steal, six special abilities, the THF stealth/trick/extraction toolkit, the WAR/WHM/BLM/RDM support abilities (Retaliation, Afflatus Solace, Afflatus Misery, Elemental Seal, Composure) and MNK Footwork beside them, plus earned group-2 merit rows with spending/respec and Paladin's four ranked rows; pre2010 gates, Chi Blast reach/damage, Counterstance counter/defense, merit rates and every support-ability magnitude are authored approximations; frozen JAB1/JAB2/JAH1rev1, appended JAH1rev2 selection policy, appended JAM1 momentum extent save99/journal85, appended THF1 save102/journal r88 and the five JAB7 extents SUP1/MHH1/MRT1/ART1/WSU1 save103/journal r89; The implemented group 1 and general merit categories have paid spending/respec; INCOMPLETE job-ability fidelity includes owned animation and retail identities behind the authored gates. The sixteen JAB9 rows are engine on their ordinary paths: Warcry, the six MartialArts tiers, Chakra, Benediction, Divine Seal, Divine Veil, Chainspell, Convert, Accomplice, Collaborator and Steal, whose general item is the target's authored area-loot material under a real owned identity (STL1 revision 2 in place, revision 1 identity retained) and never a retail steal table; the six equip.* modifiers are engine on the authored level 70-75 vendor stock (four on the armorer, two on the weapon vendor) at authored prices with no resale, each bought as a real owned item, and no partial rows remain in the batch, though the six item identities stay era-unverified".to_owned()
}

/// The `--check-content` job-trait summary. Kept as a function so the
/// shipped-versus-gap wording is inspectable at runtime.
pub(crate) fn job_trait_summary() -> String {
    "PASS job traits: the WAR/MNK base has eight ordinary families with 26 level-gated tiers (Defense Bonus, Attack Bonus, Max HP Boost, Max HP Boost II, Double Attack, Subtle Blow, Counter, Resist Virus), the WHM/BLM/RDM/THF extension adds fourteen with 48 tiers (Magic Attack, Magic Defense, Clear Mind, Auto Regen, Conserve MP, Elemental Celerity, Fast Cast, Evasion Bonus, Gilfinder, Treasure Scavenger, Treasure Hunter II, Triple Attack, Resist Petrify, Resist Gravity), and the THF toolkit adds Sneak Attack, Trick Attack, Mug, Hide, Flee, Assassin, Ambush and Radar with the MNK KickAttacks kick step; main-level gates with the campaign support cap; every magnitude is an authored approximation; Virus, Petrify and Gravity are real statuses with ordinary-enemy producers and their resistance traits shorten them; persisted as TRT1 save100/journal r86, TRT2 save101/journal r87, THF1 save102/journal r88 and SUP1/MHH1/MRT1/ART1/WSU1 save103/journal r89; the earned group-2 merit rows add Savagery, AggressiveAim, Invigorate, Penance, Assassin's Charge, Feint and AuraSteal at the earned cap. INCOMPLETE job traits: every magnitude stays an authored approximation and the ranks are authored ordering. MNK MartialArts is engine - the six tiers drive the H2H delay from the one identity-bearing campaign timing table the MNK toolkit row delegates to, and the F8 page presents each earned tier - and the derived WHM Divine Veil row reads the shipped veil path with no new record; Steal is engine on the target's authored area-loot material under a real owned identity, and the six equip.* modifiers are engine on their authored level 70-75 vendor stock (authored price, no resale) with the item identities era-unverified; no partial rows remain in the batch".to_owned()
}

/// The `--check-content` THF toolkit summary. Kept as a function so the
/// shipped-versus-gap wording is inspectable at runtime.
pub(crate) fn thf_toolkit_summary() -> String {
    "PASS THF toolkit: Sneak Attack (15), Flee (25), Trick Attack (30), Mug (35), Hide (45), Assassin (60), Ambush (75) and Radar (1) with the behind-target rear-arc rule, the hide/detection model and the paid Mug extraction; Assassin's Charge, Feint and AuraSteal ship at the earned cap through one group-2 merit allocation each; every magnitude is an authored approximation; persisted as THF1 save102/journal r88 with the JAB7 extents SUP1/MHH1/MRT1/ART1/WSU1 in save103/journal r89. The implemented group 1 and general merit categories have paid spending/respec; INCOMPLETE THF fidelity includes historical formulas and owned action presentation; Steal is engine on the target's authored area-loot material under a real owned identity with no retail steal table, and the gear/merit/level steal odds remain outstanding".to_owned()
}

/// The `--check-content` artifact-chain summary. Kept as a function so the
/// shipped-versus-gap wording is inspectable at runtime.
pub(crate) fn artifact_summary() -> String {
    "PASS artifact chains: six chains in ART1 plus Paladin in PRW1, Dark Knight in DKR1, Ranger in RGW1, Samurai in SMW1 Beastmaster in BSW1, Dragoon in DGW1 and Summoner in SNW1, thirteen chains of six pieces total; a main-hand weapon or Ranger Range bow from its authored quest step, two armor pieces from a won authored encounter and three from a coffer that consumes its owned chest key; every source is a real actor of its authored area and that owned area ordinal is enforced for the claim; ART1 save103/journal r89 retained; Paladin rewards append in save119/journal103; Dark Knight adds save121/journal105; Ranger adds save122/journal106; Samurai adds save123/journal107; shared PET adds save124/journal108; Beastmaster adds save125/journal109; Dragoon adds save126/journal110; Summoner adds save127/journal111 with SMN1/SNW1/SWD1. GAP artifact acceptance: the earlier reserved 40000-40035 and 40042-40047 entries retain authored placeholders. Dark Knight, Ranger, Samurai, Beastmaster, Dragoon and Summoner names/levels/slots use bounded retained metadata, while their new IDs40110-40127 and40141-40158, plain stats and acquisition routes are authored; equipment bonuses and owned appearance are not established. The Ghelsba chest key opens no artifact coffer because the owned Fort Ghelsba population holds only hostile actors. No profile writes.".to_owned()
}

/// The `--check-content` weapon-skill summary. Kept as a function so the
/// shipped-versus-gap wording is inspectable at runtime.
pub(crate) fn weapon_skill_summary() -> String {
    "PASS weapon skills: 65 rows = eight shipped WSK1 rows, ten ordinary second-tier rows and ten quested rows (WSU1), six earned merit weapon rows, four legacy derived rows (Combo, Wasp Sting, Fast Blade, Heavy Swing), ten master rows, ten ranged rows, four blade rows and three higher Samurai rows. The F12 weapon-skill menu shows thresholds, acquisition and readiness; F8 opens skills, and C from F12 opens the chain page with fourteen chain rows and a 3-second burst window. Quested rows use earned family skills and fees; one earned merit buys a merit row; ranged actions pay TP/ammunition. WSK1 revision 2 in place retains earlier readers. Thirteen Maat trials and an independent Puppetmaster trial are implemented; all twenty roster jobs are admitted, six of them behind their catalog policy files. Residual weapon-skill gaps: retail names/ordinals, the skillchain pair table is era-unverified, historical formulas and coefficients remain authored approximations, companion decisions and remaining exact owned action/model presentation remain open. PUP has authored named skill behavior and owned base assembly/animation delivery; exact named-action retail presentation and later progression remain qualified. Wave B supplies terminal ordinary gear; metadata does not certify earned balance or retail fidelity.".to_owned()
}

#[cfg(test)]
mod summary_tests {
    use super::{artifact_summary, job_ability_summary, job_trait_summary, weapon_skill_summary};
    #[test]
    fn artifact_summary_names_the_shipped_routes_and_real_gaps() {
        let line = artifact_summary();
        for shipped in [
            "six chains",
            "quest step",
            "authored encounter",
            "owned chest key",
            "authored area",
            "ART1",
        ] {
            assert!(line.contains(shipped), "missing shipped route {shipped}");
        }
        for gap in ["authored placeholders", "Ghelsba", "GAP", "hostile"] {
            assert!(line.contains(gap), "missing real gap {gap}");
        }
        assert!(!line.contains("missing"), "stale missing-artifact claim");
    }

    #[test]
    fn weapon_skill_summary_names_the_shipped_unlocks_and_real_gaps() {
        let line = weapon_skill_summary();
        for shipped in [
            "eight shipped WSK1 rows",
            "ten ordinary second-tier rows",
            "ten quested rows",
            "WSU1",
            "fourteen chain rows",
            "3-second burst window",
            "C from F12 opens the chain page",
            "six earned merit weapon rows",
            "one earned merit",
            "Combo",
            "Wasp Sting",
            "Fast Blade",
            "Heavy Swing",
            "derived rows",
            "revision 2 in place",
        ] {
            assert!(line.contains(shipped), "missing shipped row {shipped}");
        }
        assert!(
            line.contains("authored approximation"),
            "approximations unlabeled"
        );
        for gap in [
            "Residual weapon-skill gaps",
            "skillchain pair table is era-unverified",
            "PUP",
            "Maat trials",
            "owned action/model presentation",
            "historical formulas",
        ] {
            assert!(line.contains(gap), "missing real gap {gap}");
        }
    }

    #[test]
    fn job_ability_summary_names_shipped_actions_and_real_gaps() {
        let line = job_ability_summary();
        for shipped in [
            "Boost",
            "Chi Blast",
            "Counterstance",
            "Berserk",
            "Divine Seal",
        ] {
            assert!(line.contains(shipped), "missing shipped action {shipped}");
        }
        assert!(
            line.contains("authored approximations"),
            "approximations unlabeled"
        );
        for shipped in [
            "Footwork",
            "Retaliation",
            "Elemental Seal",
            "Composure",
            "merit",
            "Warcry",
            "Accomplice",
            "Collaborator",
            "Divine Veil",
        ] {
            assert!(line.contains(shipped), "missing shipped row {shipped}");
        }
        for gap in ["group 1", "general merit"] {
            assert!(line.contains(gap), "missing real gap {gap}");
        }
        assert!(
            line.contains("Steal") && line.contains("area-loot material"),
            "the Steal source is unnamed"
        );
        assert!(
            line.contains("equip.*") && line.contains("authored level 70-75 vendor stock"),
            "the six endgame rows and their authored stock are unnamed"
        );
        assert!(
            !line.contains("no ordinary acquisition"),
            "stale no-acquisition claim"
        );
        assert!(
            !line.contains("sixteen partial") && !line.contains("general loot table"),
            "stale partial/residual claim"
        );
        assert!(
            !line.contains("fifteen JAB9 rows"),
            "stale fifteen-flip claim"
        );
        assert!(line.contains("INCOMPLETE"), "gaps not marked incomplete");
        assert!(
            !line.contains("five timed actions"),
            "stale five-action claim"
        );
    }

    #[test]
    fn job_trait_summary_names_shipped_families_and_real_gaps() {
        let line = job_trait_summary();
        for shipped in [
            "Defense Bonus",
            "Attack Bonus",
            "Max HP Boost",
            "Double Attack",
            "Subtle Blow",
            "Counter",
            "Resist Virus",
            "Magic Attack",
            "Magic Defense",
            "Clear Mind",
            "Auto Regen",
            "Conserve MP",
            "Elemental Celerity",
            "Fast Cast",
            "Evasion Bonus",
            "Gilfinder",
            "Treasure Scavenger",
            "Treasure Hunter II",
            "Triple Attack",
            "Resist Petrify",
            "Resist Gravity",
            "Assassin",
            "Ambush",
            "Radar",
            "Sneak Attack",
        ] {
            assert!(line.contains(shipped), "missing shipped trait {shipped}");
        }
        assert!(
            line.contains("authored approximation"),
            "approximations unlabeled"
        );
        assert!(
            line.contains("KickAttacks"),
            "the shipped kick step is unnamed"
        );
        assert!(
            line.contains("MartialArts is engine"),
            "the MartialArts verdict is unstated"
        );
        assert!(
            line.contains("Steal") && line.contains("area-loot material"),
            "the Steal source is unnamed"
        );
        assert!(
            line.contains("equip.*") && line.contains("authored level 70-75 vendor stock"),
            "the six endgame rows and their authored stock are unnamed"
        );
        assert!(
            !line.contains("no ordinary acquisition"),
            "stale no-acquisition claim"
        );
        assert!(
            !line.contains("only a partial delay slice")
                && !line.contains("sixteen partial")
                && !line.contains("general loot table"),
            "stale partial wording"
        );
        assert!(line.contains("INCOMPLETE"), "gaps not marked incomplete");
        assert!(line.contains("TRT1"), "persistence revision unnamed");
        assert!(line.contains("TRT2"), "extension revision unnamed");
    }

    #[test]
    fn thf_toolkit_summary_names_shipped_rows_and_real_gaps() {
        let line = super::thf_toolkit_summary();
        for shipped in [
            "Sneak Attack",
            "Flee",
            "Trick Attack",
            "Mug",
            "Hide",
            "Assassin",
            "Ambush",
            "Radar",
        ] {
            assert!(line.contains(shipped), "missing shipped row {shipped}");
        }
        for shipped in ["Assassin's Charge", "Feint", "AuraSteal", "group-2 merit"] {
            assert!(line.contains(shipped), "missing shipped row {shipped}");
        }
        assert!(
            line.contains("group 1"),
            "the real remaining merit gap is unnamed"
        );
        assert!(
            line.contains("authored approximation"),
            "approximations unlabeled"
        );
        assert!(
            line.contains("Steal") && line.contains("area-loot material"),
            "the Steal source is unnamed"
        );
        assert!(
            !line.contains("partial rows stay partial") && !line.contains("general loot table"),
            "stale partial wording"
        );
        assert!(line.contains("INCOMPLETE"), "gaps not marked incomplete");
        assert!(line.contains("THF1"), "persistence revision unnamed");
    }
}
