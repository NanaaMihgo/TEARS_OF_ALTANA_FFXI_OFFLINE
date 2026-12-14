//! Explicit actual-area catalogs. This is a private authored configuration,
//! never a retail zone table; every row supplies explicit gameplay sidecars.
//! An objective column of `-` explicitly selects exploration without a hunt.
use crate::{area_scene::Paths, catalog_choice::Choice};
use std::{io::Read, path::Path};
const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_AREAS: usize = 512;
fn puppetmaster_appearance_manifest(root: &Path) -> Result<Option<String>, String> {
    let path = root.join(asset_cache::puppetmaster_appearance::FILE_NAME);
    match std::fs::metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("Read Puppetmaster appearance declaration: {error}")),
        Ok(metadata) if !metadata.is_file() => {
            return Err("Puppetmaster appearance declaration must be a file".into());
        }
        Ok(_) => {}
    }
    let canonical = path.canonicalize().map_err(|error| error.to_string())?;
    if !canonical.starts_with(root) {
        return Err("Puppetmaster appearance declaration escapes catalog root".into());
    }
    asset_cache::puppetmaster_appearance::Registry::references(&path)?;
    Ok(Some(
        path.to_str()
            .ok_or("Puppetmaster appearance path must be UTF-8")?
            .to_owned(),
    ))
}

/// The catalog's rows as [`read`] parses them, without its content checks
/// (the rule packs, the pending areas): for reading the areas of an earlier
/// build of a catalog (`save_rebase::keep`), whose rules may be another
/// engine's.
pub fn read_unchecked(path: &Path) -> Result<Vec<Choice>, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("Open area catalog {}: {e}", path.display()))?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| format!("Area catalog directory: {e}"))?;
    parse(&bytes, &parent)
}

pub fn read(path: &Path) -> Result<Vec<Choice>, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("Open area catalog {}: {e}", path.display()))?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    // Resolve against a fixed absolute catalog directory, never the working
    // directory at the time a background travel worker happens to start.
    let parent = parent
        .canonicalize()
        .map_err(|e| format!("Area catalog directory: {e}"))?;
    let mut choices = parse(&bytes, &parent)?;
    // Only read small population definitions here; terrain/rigs remain streamed.
    // A partial Clouds catalog fails before character creation or Continue.
    let populations = choices
        .iter()
        .filter_map(|c| c.area.as_ref())
        .map(|p| asset_cache::area::read(Path::new(&p.population)))
        .collect::<Result<Vec<_>, _>>()?;
    // A smaller first build's areas not built yet: a requirement in one of
    // them counts as present (crate::pending_areas).
    let mut pending = crate::pending_areas::Pending::read(&parent)?;
    pending.disjoint_from(
        &choices
            .iter()
            .zip(&populations)
            .map(|(c, a)| (c.name.clone(), a.binding().area_ordinal, a.binding().scene))
            .collect::<Vec<_>>(),
    )?;
    let built = populations
        .iter()
        .map(|a| a.binding().area_ordinal)
        .collect::<Vec<_>>();
    let scenes = populations
        .iter()
        .map(|a| a.binding().scene)
        .chain(pending.areas().map(|a| a.scene))
        .collect::<Vec<_>>();
    let regional = pending.require(
        "Regional content",
        &world_core::regional_content::ORDINALS,
        &built,
        true,
        || world_core::regional_content::validate_catalog(&populations),
    )?;
    regional_markers(&parent, regional)?;
    pending.require(
        "Regional objectives and loot",
        &world_core::regional_content::ORDINALS,
        &built,
        (),
        || regional_definitions(&choices, &populations, regional),
    )?;
    let clouds = pending.require(
        "Clouds",
        &world_core::limit_break::clouds::recipients()?
            .iter()
            .map(|r| r.ordinal)
            .collect::<Vec<_>>(),
        &built,
        true,
        || world_core::limit_break::clouds::available_in(&populations),
    )?;
    let kazham = match std::fs::File::open(parent.join("kazham.rules")) {
        Ok(file) => {
            let expected = world_core::kazham::SOURCE;
            let mut b = Vec::new();
            file.take(expected.len() as u64 + 1)
                .read_to_end(&mut b)
                .map_err(|e| e.to_string())?;
            if b != expected.as_bytes() {
                return Err("Unknown Kazham passage rules; preserve saves".into());
            }
            pending.require(
                "Kazham passage",
                &world_core::kazham::acquisition_areas(),
                &built,
                (),
                || world_core::kazham::validate_acquisition(&populations),
            )?;
            true
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(format!("Read Kazham passage rules: {e}")),
    };
    let mut shops = Vec::new();
    for c in &choices {
        if let Some(p) = &c.area {
            if let Some(shop) = &p.shop {
                let area = asset_cache::area::read(Path::new(&p.population))?;
                shops.push(
                    asset_cache::area_shop::read(Path::new(shop), &area)
                        .map_err(|error| format!("Shop {} in {}: {error}", shop, c.name))?,
                );
            }
        }
    }
    let control = pending.tolerate("control magic sources", true, || {
        world_core::control_magic::validate_sources(&shops.iter().collect::<Vec<_>>())
    })?;
    let recovery_sources = pending.tolerate("additional magic sources", true, || {
        world_core::additional_magic::validate_sources(&shops.iter().collect::<Vec<_>>())
    })?;
    let status_recovery_sources = pending.tolerate(
        "additional magic status recovery campaign sources",
        true,
        || {
            world_core::additional_magic::validate_status_recovery_campaign_sources(
                &shops.iter().collect::<Vec<_>>(),
            )
        },
    )?;
    let mut recovery_markers = 0;
    for (name, expected) in [
        (
            "additional-magic.rules",
            world_core::additional_magic::SOURCE,
        ),
        (
            "recovery-magic.rules",
            world_core::additional_magic::RECOVERY_SOURCE,
        ),
        (
            "recovery-supply.rules",
            world_core::additional_magic::SUPPLY_SOURCE,
        ),
        (
            "companion-recovery.rules",
            world_core::party_battle::ADDITIONAL_SOURCE,
        ),
    ] {
        match std::fs::File::open(parent.join(name)) {
            Ok(file) => {
                let mut b = Vec::new();
                file.take(expected.len() as u64 + 1)
                    .read_to_end(&mut b)
                    .map_err(|e| e.to_string())?;
                if b != expected.as_bytes() {
                    return Err(format!("Unknown recovery rules: {name}; preserve saves"));
                }
                recovery_markers += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Read recovery rules {name}: {e}")),
        }
    }
    let additional = match (recovery_markers, recovery_sources, control) {
        (0, false, _) => false,
        (4, true, true) => true,
        _ => {
            return Err("Incomplete recovery rules/acquisition/control pack; preserve saves".into())
        }
    };
    if additional && !status_recovery_sources {
        return Err(
            "Status recovery spell catalog has no complete supplier; preserve saves".into(),
        );
    }
    let damage_sources = pending.tolerate("additional magic damage sources", true, || {
        world_core::additional_magic::validate_damage_sources(&shops.iter().collect::<Vec<_>>())
    })?;
    let mut damage_markers = 0;
    for (name, expected) in [
        (
            "damage-recovery-magic.rules",
            world_core::additional_magic::DAMAGE_SOURCE,
        ),
        (
            "damage-recovery-supply.rules",
            world_core::additional_magic::DAMAGE_SUPPLY_SOURCE,
        ),
        (
            "companion-damage-recovery.rules",
            world_core::party_battle::DAMAGE_RECOVERY_SOURCE,
        ),
        (
            "friendly-damage-afflictions.rules",
            world_core::friendly_afflictions::EXTRA_SOURCE,
        ),
    ] {
        match std::fs::File::open(parent.join(name)) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(expected.len() as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                if bytes != expected.as_bytes() {
                    return Err(format!(
                        "Unknown damage recovery rules: {name}; preserve saves"
                    ));
                }
                damage_markers += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Read damage recovery rules: {e}")),
        }
    }
    if !matches!(
        (damage_markers, damage_sources, additional),
        (0, false, _) | (4, true, true)
    ) {
        return Err("Incomplete damage recovery rules/acquisition pack; preserve saves".into());
    }
    let field_magic = match std::fs::File::open(parent.join("field-affliction-magic.rules")) {
        Ok(file) => {
            let mut bytes = Vec::new();
            file.take(world_core::field_magic::SOURCE.len() as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes != world_core::field_magic::SOURCE.as_bytes()
                || !damage_sources
                || damage_markers != 4
            {
                return Err(
                    "Unknown/incomplete field affliction magic/recovery pack; preserve saves"
                        .into(),
                );
            }
            pending.tolerate("Field casting", (), || {
                world_core::field_magic::validate_pack(&populations)
            })?;
            true
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(format!("Read field casting rules: {e}")),
    };
    let medicine_sources = pending.tolerate("medicine sources", true, || {
        world_core::medicine::validate_sources(&shops.iter().collect::<Vec<_>>())
    })?;
    let mut medicine_markers = 0;
    for (name, expected) in [
        ("medicine.rules", world_core::medicine::SOURCE),
        ("medicine-supply.rules", world_core::medicine::SUPPLY_SOURCE),
    ] {
        match std::fs::File::open(parent.join(name)) {
            Ok(file) => {
                let mut b = Vec::new();
                file.take(expected.len() as u64 + 1)
                    .read_to_end(&mut b)
                    .map_err(|e| e.to_string())?;
                if b != expected.as_bytes() {
                    return Err(format!("Unknown medicine rules: {name}; preserve saves"));
                }
                medicine_markers += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Read medicine {name}: {e}")),
        }
    }
    let medicine = match (medicine_markers, medicine_sources, additional) {
        (0, false, _) => false,
        (2, true, true) => true,
        _ => return Err("Incomplete medicine acquisition/recovery pack; preserve saves".into()),
    };
    let mut fountain_markers = 0;
    for (name, expected) in world_core::nation_mission::finale::fountain::PACK_MARKERS {
        match std::fs::File::open(parent.join(name)) {
            Ok(file) => {
                let mut b = Vec::new();
                file.take(expected.len() as u64 + 1)
                    .read_to_end(&mut b)
                    .map_err(|e| e.to_string())?;
                if b != expected.as_bytes() {
                    return Err(format!("Unknown Fountain rules: {name}; preserve saves"));
                }
                fountain_markers += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Read Fountain rules {name}: {e}")),
        }
    }
    let fountain = match fountain_markers {
        0 => false,
        4 if medicine
            && pending.tolerate("Full Moon Fountain", true, || {
                world_core::nation_mission::finale::fountain::available_in(&populations)
            })? =>
        {
            true
        }
        _ => return Err("Incomplete Fountain actors/recovery/rules; preserve saves".into()),
    };
    let lightbringer = match std::fs::File::open(parent.join("lightbringer.rules")) {
        Ok(file) => {
            let expected = world_core::nation_mission::finale::lightbringer::PACK_MARKER;
            let mut bytes = Vec::new();
            file.take(expected.len() as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            let gaps = pending.tolerate("Lightbringer", Vec::new(), || {
                Ok(world_core::nation_mission::finale::lightbringer::content_gaps(&populations))
            })?;
            if bytes != expected.as_bytes() || !fountain || !kazham || !gaps.is_empty() {
                return Err(format!(
                    "Unknown/incomplete Lightbringer actor/acquisition pack; preserve saves. {}",
                    gaps.join("; ")
                ));
            }
            let route_path = parent.join("jungle.connections");
            let route_bytes = std::fs::read(&route_path)
                .map_err(|e| format!("Lightbringer route catalog {}: {e}", route_path.display()))?;
            let graph = world_host::connections::Graph::parse(&route_bytes)?;
            pending.tolerate("Lightbringer routes", (), || {
                graph
                    .with_kazham_services(&populations)?
                    .validate_lightbringer_pack(&scenes)
            })?;
            true
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(format!("Read Lightbringer content marker: {e}")),
    };
    let rank_ten = match std::fs::File::open(parent.join("rank-ten.rules")) {
        Ok(file) => {
            let expected = world_core::nation_mission::finale::rank_ten::PACK_MARKER;
            let mut bytes = Vec::new();
            file.take(expected.len() as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes != expected.as_bytes() || !lightbringer {
                return Err("Unknown/incomplete rank-ten rules or missing Lightbringer predecessor; preserve saves".into());
            }
            if !pending.tolerate("Rank ten", true, || {
                world_core::nation_mission::finale::rank_ten::available_in(&populations)
            })? {
                return Err("Rank-ten rules require all source-bound areas and encounter actors; preserve saves".into());
            }
            let route_bytes = std::fs::read(parent.join("rank-ten.connections"))
                .map_err(|e| format!("Rank-ten route catalog: {e}"))?;
            let graph = world_host::connections::Graph::parse(&route_bytes)?;
            pending.tolerate("Rank-ten routes", (), || {
                let graph = graph.with_kazham_services(&populations)?;
                graph.validate_lightbringer_pack(&scenes)?;
                graph.validate_rank_ten_pack(&scenes)
            })?;
            true
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(format!("Read rank-ten content marker: {e}")),
    };
    let remedy_sources = pending.tolerate("medicine remedy sources", true, || {
        world_core::medicine::validate_remedy_sources(&shops.iter().collect::<Vec<_>>())
    })?;
    let mut remedy_markers = 0;
    for (name, expected) in [
        (
            "additional-medicine.rules",
            world_core::medicine::EXTRA_SOURCE,
        ),
        (
            "medicine-remedies.rules",
            world_core::medicine::REMEDIES_SOURCE,
        ),
        (
            "medicine-remedy-supply.rules",
            world_core::medicine::REMEDY_SUPPLY_SOURCE,
        ),
    ] {
        match std::fs::File::open(parent.join(name)) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(expected.len() as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                if bytes != expected.as_bytes() {
                    return Err(format!("Unknown remedy rules: {name}; preserve saves"));
                }
                remedy_markers += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Read remedy rules: {e}")),
        }
    }
    let remedies = match (remedy_markers, remedy_sources, medicine, damage_sources) {
        (0, false, _, _) => false,
        (3, true, true, true) => true,
        _ => return Err("Incomplete remedy rules/supplies/recovery pack; preserve saves".into()),
    };
    let complete = pending.tolerate("complete magic sources", true, || {
        world_core::complete_magic::validate_sources(&shops.iter().collect::<Vec<_>>())
    })?;
    for (name, expected) in [
        ("complete-magic.rules", world_core::complete_magic::SOURCE),
        ("complete-merits.rules", world_core::merits::COMPLETE_SOURCE),
        (
            "complete-spell-policy.rules",
            world_core::complete_magic::POLICY,
        ),
    ] {
        match std::fs::File::open(parent.join(name)) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(expected.len() as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                if !complete || bytes != expected.as_bytes() {
                    return Err(format!("Mismatched complete spell policy: {name}"));
                }
            }
            Err(e) if !complete && e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Incomplete spell content {name}: {e}")),
        }
    }
    if complete {
        pending.tolerate("Spell travel destinations", (), || {
            world_core::spell_travel::validate_destinations(&populations)
        })?;
    }
    let elemental_area = pending.tolerate("elemental area magic sources", true, || {
        world_core::elemental_area_magic::validate_sources(&shops.iter().collect::<Vec<_>>())
    })?;
    let elemental_marker = parent.join("elemental-area-magic.rules");
    match std::fs::File::open(&elemental_marker) {
        Ok(file) => {
            let expected = world_core::elemental_area_magic::SOURCE;
            let mut bytes = Vec::new();
            file.take(expected.len() as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if !elemental_area || !additional || bytes != expected.as_bytes() {
                return Err(
                    "Incomplete elemental area family, acquisition or additional spell pack".into(),
                );
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !elemental_area => {}
        Err(e) => return Err(format!("Elemental area policy: {e}; preserve saves")),
    }
    let stoneskin_sources = pending.tolerate("stoneskin sources", true, || {
        world_core::stoneskin::validate_sources(&shops.iter().collect::<Vec<_>>())
    })?;
    let mut stoneskin_markers = 0;
    for (name, expected) in [
        ("friendly-absorption.rules", world_core::absorption::SOURCE),
        ("stoneskin-magic.rules", world_core::stoneskin::SOURCE),
        (
            "stoneskin-supply.rules",
            world_core::stoneskin::SUPPLY_SOURCE,
        ),
        (
            "enhancing-progression.rules",
            world_core::stoneskin::PROGRESSION_SOURCE,
        ),
    ] {
        match std::fs::File::open(parent.join(name)) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(expected.len() as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                if bytes != expected.as_bytes() {
                    return Err(format!("Unknown Stoneskin policy: {name}; preserve saves"));
                }
                stoneskin_markers += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Read Stoneskin policy: {e}")),
        }
    }
    let absorption = match (
        stoneskin_markers,
        stoneskin_sources,
        damage_sources,
        additional,
    ) {
        (0, false, _, _) => false,
        (4, true, true, true) => true,
        _ => {
            return Err(
                "Incomplete Stoneskin policies/supplies/recovery pack; preserve saves".into(),
            )
        }
    };
    let stat_sources = pending.tolerate("stat gear sources", true, || {
        world_core::stat_gear::validate_sources(&shops.iter().collect::<Vec<_>>())
    })?;
    let mut stat_markers = 0;
    for (name, expected) in [
        ("attributes.rules", world_core::attributes::SOURCE),
        ("stat-gear.rules", world_core::stat_gear::SOURCE),
    ] {
        match std::fs::File::open(parent.join(name)) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(expected.len() as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                if bytes != expected.as_bytes() {
                    return Err(format!("Unknown attribute policy: {name}"));
                }
                stat_markers += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Attribute policy read: {e}")),
        }
    }
    if stat_markers > 0 {
        world_core::attributes::validate_definition()?;
    }
    let attributes = match (stat_sources, stat_markers, absorption) {
        (false, 0, _) => false,
        (true, 2, true) => true,
        _ => return Err("Incomplete attribute/gear/Stoneskin pack".into()),
    };
    if attributes {
        world_core::race_attributes::validate_definition()?;
    }
    let physical = physical_marker(&parent, attributes, additional)?;
    let progression_gear =
        progression_gear_markers(&parent, physical, &shops, &mut pending, &populations)?;
    let combat_families = combat_family_markers(&parent, progression_gear, &shops, &mut pending)?;
    let defenses = defense_markers(&parent, combat_families, &shops, &mut pending)?;
    let ranged = ranged_markers(&parent, defenses, &shops, &mut pending)?;
    let wave_b = pending.tolerate("wave b supplies sources", true, || {
        world_core::wave_b_supplies::validate_sources(&shops.iter().collect::<Vec<_>>())
    })?;
    wave_b_markers(&parent, wave_b)?;
    let royal = pending.require(
        "Royal missions",
        &world_core::nation_mission::royal::AREAS,
        &built,
        true,
        || world_core::nation_mission::royal::available_in(&populations),
    )?;
    if royal && !control {
        return Err("Royal missions require the complete control scroll supply".into());
    }
    let special_marker = parent.join("special-abilities.rules");
    let special = match std::fs::File::open(&special_marker) {
        Ok(file) => {
            let mut marker = Vec::new();
            file.take(world_core::special_abilities::SOURCE.len() as u64 + 1)
                .read_to_end(&mut marker)
                .map_err(|e| e.to_string())?;
            if marker != world_core::special_abilities::SOURCE.as_bytes() || !royal || !control {
                return Err("Unknown/incomplete special ability pack; preserve saves and install its complete catalog".into());
            }
            world_core::special_abilities::validate_definition()?;
            true
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(format!("Read special ability content: {e}")),
    };
    let stars = stars_markers(&parent)?;
    if stars {
        if !special || !royal || !control || !clouds {
            return Err(
                "Stars requires the complete special ability, Royal and Clouds checkpoints".into(),
            );
        }
        pending.tolerate("Stars", (), || {
            world_core::limit_break::stars::world::validate_pack(&populations)
        })?;
    }
    let maat_transport = match std::fs::File::open(parent.join("stars-transport.rules")) {
        Ok(file) => {
            let expected = world_core::limit_break::stars::transport::SOURCE;
            let mut bytes = Vec::new();
            file.take(expected.len() as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if !stars || bytes != expected.as_bytes() {
                return Err("Unknown/incomplete Maat transport pack; preserve saves".into());
            }
            world_core::limit_break::stars::transport::validate_definition()?;
            true
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(format!("Read Maat transport rules: {e}")),
    };

    let mut item_markers = 0;
    for (name, expected) in [
        ("item-use.rules", world_core::item_use::SOURCE),
        ("item-use-supply.rules", world_core::item_use::SUPPLY_SOURCE),
    ] {
        match std::fs::File::open(parent.join(name)) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(expected.len() as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                if !stars || bytes != expected.as_bytes() {
                    return Err(format!("Unknown/incomplete timed item pack: {name}"));
                }
                item_markers += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Read timed item rules: {e}")),
        }
    }
    if item_markers == 1 {
        return Err("Timed items require their rules and acquisition pack together".into());
    }
    let item_use = item_markers == 2;
    if item_use {
        world_core::item_use::validate_definition()?;
        pending.tolerate("item use sources", (), || {
            world_core::item_use::validate_sources(&shops.iter().collect::<Vec<_>>())
        })?;
    }
    let rank_population = pending.tolerate("Rank seven", true, || {
        world_core::nation_mission::rank_seven::available_in(&populations)
    })?;
    let rank_seven = rank_seven_markers(&parent)?;
    if rank_population != rank_seven || rank_seven && (!item_use || !maat_transport || !stars) {
        return Err("Rank7 missions require the complete populations, four rules markers and Stars services checkpoint; preserve saves".into());
    }
    if rank_seven {
        world_core::nation_mission::rank_seven::validate_pack_definition()?;
    }
    if physical && combat_families {
        // Embedded WS policy is distinct from the frozen MEL1/SKX1 sidecars.
        world_core::weapon_skills::validate_definition()?;
    }
    if physical && control {
        world_core::party_abilities::validate_definition()?;
        world_core::enmity::validate_definition()?;
    }
    let puppetmaster_trial_source = pending.tolerate("Puppetmaster trial witness", true, || {
        world_core::puppetmaster_trial_witness::available_in(&populations)
    })?;
    world_core::puppetmaster_stringing::validate_definition()?;
    world_core::puppetmaster_auxiliary::validate_definition()?;
    world_core::puppetmaster_gear_effects::validate_definition()?;
    let puppetmaster_trial_runtime = puppetmaster_trial_runtime_capability(
        &choices,
        &populations,
        puppetmaster_trial_source
            && stars
            && physical
            && control
            && combat_families
            && defenses
            && ranged
            && additional
            && absorption
            && attributes
            && field_magic,
    )?;
    let puppetmaster_acquisitions = pending.tolerate("Puppetmaster acquisitions", true, || {
        world_core::puppetmaster_admission::acquisition_available_in(&populations)
    })?;
    let puppetmaster_appearances = puppetmaster_appearance_manifest(&parent)?;
    // References establish a candidate only. Content::read must decode every
    // declared model before configuring actual session readiness.
    let puppetmaster_complete_candidate = puppetmaster_trial_runtime
        && puppetmaster_acquisitions
        && progression_gear
        && combat_families
        && wave_b
        && puppetmaster_appearances.is_some();
    let bard = bard_markers(&parent)?;
    let bard_tempo = bard_tempo_markers(&parent)?;
    let bard_hostile = bard_hostile_markers(&parent)?;
    let bard_enfeebling = bard_enfeebling_markers(&parent)?;
    let bard_sleep = bard_sleep_markers(&parent)?;
    let ambient = ambient_markers(&parent, physical, control)?;
    let bard_horde = bard_horde_markers(&parent)?;
    let bard_elegy = bard_elegy_markers(&parent)?;
    let job_dependencies = stars && physical && control;
    let ninja = job_policy_markers(&parent, world_core::jobs::Job::Ninja, job_dependencies)?;
    let blue = job_policy_markers(&parent, world_core::jobs::Job::BlueMage, job_dependencies)?;
    let corsair = job_policy_markers(&parent, world_core::jobs::Job::Corsair, job_dependencies)?;
    let dancer = job_policy_markers(&parent, world_core::jobs::Job::Dancer, job_dependencies)?;
    let scholar = job_policy_markers(&parent, world_core::jobs::Job::Scholar, job_dependencies)?;
    // The expansion chains. With pending areas, a stage whose areas are not
    // all built counts as its full-build value: on when its policy file (read
    // and checked here) and its predecessor are.
    use world_core::content_policies as policies;
    let policy = |file| exact_policy_file(&parent, file);
    let zilart = pending.tolerate(
        "Rise of the Zilart",
        policy(policies::ZILART)? && kazham,
        || zilart_markers(&parent, &populations, kazham),
    )?;
    let cop = pending.tolerate(
        "Chains of Promathia",
        policy(policies::COP)? && zilart,
        || cop_markers(&parent, &populations, zilart),
    )?;
    let cop_spires = pending.tolerate("Chains of Promathia 1-3", cop, || {
        cop_spire_markers(&populations, cop)
    })?;
    let cop_chapter_two = pending.tolerate("Chains of Promathia chapter 2", cop_spires, || {
        cop_chapter_two_markers(&populations, cop_spires)
    })?;
    let cop_chapter_three =
        pending.tolerate("Chains of Promathia chapter 3", cop_chapter_two, || {
            cop_chapter_three_markers(&populations, cop_chapter_two)
        })?;
    let cop_chapter_four =
        pending.tolerate("Chains of Promathia chapter 4", cop_chapter_three, || {
            cop_chapter_four_markers(&populations, cop_chapter_three)
        })?;
    let cop_chapter_five =
        pending.tolerate("Chains of Promathia chapter 5", cop_chapter_four, || {
            cop_chapter_five_markers(&populations, cop_chapter_four)
        })?;
    let cop_louverance =
        pending.tolerate("Chains of Promathia Louverance", cop_chapter_five, || {
            cop_louverance_markers(&populations, cop_chapter_five)
        })?;
    let cop_three_paths =
        pending.tolerate("Chains of Promathia Three Paths", cop_louverance, || {
            cop_three_paths_markers(&populations, cop_louverance)
        })?;
    let cop_chapters_six_seven = pending.tolerate(
        "Chains of Promathia chapters 6 and 7",
        cop_three_paths,
        || cop_chapters_six_seven_markers(&populations, cop_three_paths),
    )?;
    let cop_chapter_eight = pending.tolerate(
        "Chains of Promathia chapter 8",
        cop_chapters_six_seven,
        || cop_chapter_eight_markers(&populations, cop_chapters_six_seven),
    )?;
    let cop_dawn = pending.tolerate(
        "Chains of Promathia Dawn",
        policy(policies::COP_DAWN)? && cop_chapter_eight,
        || cop_dawn_markers(&parent, &populations, cop_chapter_eight),
    )?;
    let cop_bibiki = pending.tolerate(
        "Chains of Promathia Bibiki Bay",
        cop_chapters_six_seven,
        || cop_bibiki_markers(&populations, cop_chapters_six_seven),
    )?;
    let cop_teleports = pending.tolerate(
        "Chains of Promathia teleports",
        policy(policies::COP_TELEPORTS)? && cop_chapter_eight,
        || cop_teleport_markers(&parent, &populations, cop_chapter_eight),
    )?;
    let cop_psoxja = pending.tolerate("Chains of Promathia Pso'Xja", cop_chapter_five, || {
        cop_psoxja_markers(&populations, cop_chapter_five)
    })?;
    let cop_paradox = pending.tolerate(
        "Empyreal Paradox",
        policy(policies::COP_PARADOX)? && cop_dawn,
        || cop_paradox_markers(&parent, &populations, cop_dawn),
    )?;
    let zilart_paradox = pending.tolerate(
        "Rise of the Zilart Empyreal Paradox",
        policy(policies::ZILART_PARADOX)? && zilart && cop_paradox,
        || zilart_paradox_markers(&parent, &populations, zilart && cop_paradox),
    )?;
    let toau = pending.tolerate("Treasures of Aht Urhgan", policy(policies::TOAU)?, || {
        toau_markers(&parent, &populations)
    })?;
    let toau_missions = toau
        && pending.tolerate("Treasures of Aht Urhgan missions", true, || {
            world_core::aht_urhgan_zones::missions_in(&populations)
        })?;
    let toau_chapter_one =
        pending.tolerate("Treasures of Aht Urhgan chapter 1", toau_missions, || {
            toau_chapter_one_markers(&populations, toau_missions)
        })?;
    let toau_chapter_two = pending.tolerate(
        "Treasures of Aht Urhgan chapter 2",
        toau_chapter_one,
        || toau_chapter_two_markers(&populations, toau_chapter_one),
    )?;
    let toau_chapter_three = pending.tolerate(
        "Treasures of Aht Urhgan chapter 3",
        toau_chapter_two,
        || toau_chapter_three_markers(&populations, toau_chapter_two),
    )?;
    let toau_chapter_four = pending.tolerate(
        "Treasures of Aht Urhgan chapter 4",
        toau_chapter_three,
        || toau_chapter_four_markers(&populations, toau_chapter_three),
    )?;
    let toau_chapter_five = pending.tolerate(
        "Treasures of Aht Urhgan chapter 5",
        toau_chapter_four,
        || toau_chapter_five_markers(&populations, toau_chapter_four),
    )?;
    let toau_chapter_six = pending.tolerate(
        "Treasures of Aht Urhgan chapter 6",
        toau_chapter_five,
        || toau_chapter_six_markers(&populations, toau_chapter_five),
    )?;
    let toau_finale = toau_finale_markers(&parent, toau && toau_chapter_six)?;
    let pending = std::sync::Arc::new(pending);
    for choice in &mut choices {
        if let Some(paths) = &mut choice.area {
            paths.catalog_root = Some(
                parent
                    .to_str()
                    .ok_or("Catalog directory must be UTF-8")?
                    .to_owned(),
            );
            paths.clouds_available = clouds;
            paths.control_available = control;
            paths.royal_available = royal;
            paths.special_available = special;
            paths.stars_available = stars;
            paths.puppetmaster_trial_source_available = puppetmaster_trial_source;
            paths.puppetmaster_trial_runtime_available = puppetmaster_trial_runtime;
            paths.puppetmaster_stringing_available = puppetmaster_trial_runtime;
            paths.puppetmaster_auxiliary_available = puppetmaster_trial_runtime;
            paths.puppetmaster_gear_effects_available = puppetmaster_trial_runtime;
            paths.bard_available = bard;
            paths.bard_tempo_available = bard_tempo;
            paths.bard_hostile_available = bard_hostile;
            paths.bard_enfeebling_available = bard_enfeebling;
            paths.bard_sleep_available = bard_sleep;
            paths.bard_horde_available = bard_horde;
            paths.bard_elegy_available = bard_elegy;
            paths.ninja_available = ninja;
            paths.blue_available = blue;
            paths.corsair_available = corsair;
            paths.dancer_available = dancer;
            paths.scholar_available = scholar;
            paths.zilart_available = zilart;
            paths.cop_available = cop;
            paths.cop_spires = cop_spires;
            paths.cop_chapter_two = cop_chapter_two;
            paths.cop_chapter_three = cop_chapter_three;
            paths.cop_chapter_four = cop_chapter_four;
            paths.cop_chapter_five = cop_chapter_five;
            paths.cop_louverance = cop_louverance;
            paths.cop_three_paths = cop_three_paths;
            paths.cop_chapters_six_seven = cop_chapters_six_seven;
            paths.cop_chapter_eight = cop_chapter_eight;
            paths.cop_dawn = cop_dawn;
            paths.cop_bibiki = cop_bibiki;
            paths.cop_teleports = cop_teleports;
            paths.cop_psoxja = cop_psoxja;
            paths.cop_paradox = cop_paradox;
            paths.zilart_paradox = zilart_paradox;
            paths.toau_available = toau;
            paths.toau_missions = toau_missions;
            paths.toau_chapter_one = toau_chapter_one;
            paths.toau_chapter_two = toau_chapter_two;
            paths.toau_chapter_three = toau_chapter_three;
            paths.toau_chapter_four = toau_chapter_four;
            paths.toau_chapter_five = toau_chapter_five;
            paths.toau_chapter_six = toau_chapter_six;
            paths.toau_finale = toau_finale;
            paths.ambient_available = ambient;
            paths.puppetmaster_complete_candidate = puppetmaster_complete_candidate;
            paths.puppetmaster_appearances = puppetmaster_appearances.clone();
            paths.maat_transport_available = maat_transport;
            paths.item_use_available = item_use;
            paths.rank_seven_available = rank_seven;
            paths.absorption_available = absorption;
            paths.attributes_available = attributes;
            paths.physical_available = physical;
            paths.progression_gear_available = progression_gear;
            paths.combat_families_available = combat_families;
            paths.defenses_available = defenses;
            paths.ranged_available = ranged;
            paths.additional_available = additional;
            paths.field_magic_available = field_magic;
            paths.medicine_available = medicine;
            paths.remedies_available = remedies;
            paths.kazham_available = kazham;
            paths.fountain_available = fountain;
            paths.lightbringer_available = lightbringer;
            paths.rank_ten_available = rank_ten;
            paths.pending = pending.clone();
        }
    }
    Ok(choices)
}
/// Catalog-wide capability is carried by every ordinary area, including the
/// return station. Older valid Horlais revisions remain ordinary-only.
fn puppetmaster_trial_runtime_capability(
    choices: &[Choice],
    populations: &[world_core::area::Definition],
    dependencies: bool,
) -> Result<bool, String> {
    if !dependencies {
        return Ok(false);
    }
    world_core::puppetmaster_trial_runtime::validate_definition()?;
    let candidates = populations
        .iter()
        .filter(|area| {
            area.binding().scene == world_core::puppetmaster_trial_instance::SCENE
                || area.binding().area_ordinal == world_core::puppetmaster_trial_instance::AREA
        })
        .collect::<Vec<_>>();
    let base = match candidates.as_slice() {
        [] => return Ok(false),
        [base] => *base,
        _ => {
            return Err(
                "Puppetmaster trial requires one unambiguous ordinary Horlais catalog row".into(),
            )
        }
    };
    let Ok(derived) = world_core::puppetmaster_trial_instance::derive(base) else {
        return Ok(false);
    };
    let paths = choices
        .iter()
        .filter_map(|choice| choice.area.as_ref())
        .zip(populations)
        .find_map(|(paths, area)| (area.identity() == base.identity()).then_some(paths))
        .ok_or("Puppetmaster trial base population has no ordinary catalog source")?;
    let presentation = asset_cache::area_presentation::read(Path::new(&paths.presentation), base)?;
    Ok(asset_cache::puppetmaster_trial_instance::derive(base, &presentation, &derived).is_ok())
}
/// Optional primitive policy capability. This does not admit the Bard job,
/// earned sources, trial or presentation. Partial/changed declarations refuse.
pub fn bard_markers(parent: &Path) -> Result<bool, String> {
    let sources = [
        ("bard-knowledge.rules", world_core::bard_knowledge::SOURCE),
        ("bard-music.rules", world_core::bard_music::SOURCE),
        ("bard-runtime.rules", world_core::bard_runtime::SOURCE),
        ("bard-effects.rules", world_core::bard_effects::SOURCE),
        ("bard-gear.rules", world_core::bard_gear::SOURCE),
        ("bard-items.rules", world_core::bard_items::SOURCE),
        ("bard-context.rules", world_core::bard_context::SOURCE),
    ];
    let mut found = 0;
    for (name, expected) in sources {
        let path = parent.join(name);
        match std::fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("Read Bard policy {name}: {e}")),
            Ok(meta) if !meta.is_file() || meta.file_type().is_symlink() => {
                return Err(format!("Bard policy {name} must be an ordinary file"))
            }
            Ok(_) => {}
        }
        let mut bytes = Vec::new();
        std::fs::File::open(&path)
            .map_err(|e| format!("Read Bard policy {name}: {e}"))?
            .take(expected.len() as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes != expected.as_bytes() {
            return Err(format!("Unknown Bard policy {name}; preserve saves"));
        }
        found += 1;
    }
    if found == 0 {
        return Ok(false);
    }
    if found != sources.len() {
        return Err("Incomplete Bard primitive policy group; preserve saves".into());
    }
    world_core::bard_context::validate_definition()?;
    Ok(true)
}

/// Independent opt-in master-tempo extension; seven-file catalogs stay exact.
pub fn bard_tempo_markers(parent: &Path) -> Result<bool, String> {
    let path = parent.join("bard-tempo.rules");
    match std::fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(format!("Read master tempo policy: {error}")),
        Ok(metadata) if !metadata.is_file() || metadata.file_type().is_symlink() => {
            return Err("Master tempo policy must be an ordinary file".into())
        }
        Ok(_) => {}
    }
    if !bard_markers(parent)? {
        return Err("Master tempo requires the complete Bard primitive policy group".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(world_core::bard_tempo::SOURCE.len() as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes != world_core::bard_tempo::SOURCE.as_bytes() {
        return Err("Unknown master tempo policy; preserve saves".into());
    }
    world_core::bard_tempo::validate_definition()?;
    Ok(true)
}

/// Independent Requiem-only opt-in; old primitive catalogs stay exact.
pub fn bard_hostile_markers(parent: &Path) -> Result<bool, String> {
    let path = parent.join("bard-hostile.rules");
    match std::fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(format!("Read hostile Bard policy: {error}")),
        Ok(metadata) if !metadata.is_file() || metadata.file_type().is_symlink() => {
            return Err("Hostile Bard policy must be an ordinary file".into())
        }
        Ok(_) => {}
    }
    if !bard_markers(parent)? {
        return Err("Hostile Bard requires the complete Bard primitive policy group".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(world_core::bard_hostile::SOURCE.len() as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes != world_core::bard_hostile::SOURCE.as_bytes() {
        return Err("Unknown hostile Bard policy; preserve saves".into());
    }
    world_core::bard_hostile::validate_definition()?;
    Ok(true)
}

/// Separate Threnody/Finale opt-in; the Requiem-only policy stays exact.
pub fn bard_enfeebling_markers(parent: &Path) -> Result<bool, String> {
    let path = parent.join("bard-enfeebling.rules");
    match std::fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(format!("Read enfeebling Bard policy: {error}")),
        Ok(metadata) if !metadata.is_file() || metadata.file_type().is_symlink() => {
            return Err("Enfeebling Bard policy must be an ordinary file".into())
        }
        Ok(_) => {}
    }
    if !bard_markers(parent)? || !bard_hostile_markers(parent)? {
        return Err(
            "Enfeebling Bard requires the complete Bard primitives and exact hostile v1 policy"
                .into(),
        );
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(world_core::bard_enfeebling::SOURCE.len() as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes != world_core::bard_enfeebling::SOURCE.as_bytes() {
        return Err("Unknown enfeebling Bard policy; preserve saves".into());
    }
    world_core::bard_enfeebling::validate_definition()?;
    Ok(true)
}

/// Independent Foe sleep opt-in; both earlier hostile policies stay exact.
pub fn bard_sleep_markers(parent: &Path) -> Result<bool, String> {
    let path = parent.join("bard-sleep.rules");
    match std::fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(format!("Read sleep Bard policy: {error}")),
        Ok(metadata) if !metadata.is_file() || metadata.file_type().is_symlink() => {
            return Err("Bard sleep policy must be an ordinary file".into())
        }
        Ok(_) => {}
    }
    if !bard_markers(parent)? || !bard_hostile_markers(parent)? {
        return Err(
            "Bard sleep requires the complete Bard primitives and exact hostile v1 policy".into(),
        );
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(world_core::bard_sleep::SOURCE.len() as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes != world_core::bard_sleep::SOURCE.as_bytes() {
        return Err("Unknown sleep Bard policy; preserve saves".into());
    }
    world_core::bard_sleep::validate_definition()?;
    Ok(true)
}

/// Read one exact optional policy file. Absent is `Ok(false)`; a present file
/// must be an ordinary non-symlink file holding exactly `policy.source`.
pub fn exact_policy_file(
    parent: &Path,
    policy: world_core::content_policies::PolicyFile,
) -> Result<bool, String> {
    let name = policy.name;
    let path = parent.join(name);
    match std::fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(format!("Read policy {name}: {error}")),
        Ok(metadata) if !metadata.is_file() || metadata.file_type().is_symlink() => {
            return Err(format!("Policy {name} must be an ordinary file"));
        }
        Ok(_) => {}
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("Read policy {name}: {e}"))?
        .take(policy.source.len() as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes != policy.source.as_bytes() {
        return Err(format!("Unknown policy {name}; preserve saves"));
    }
    Ok(true)
}

/// Horde Lullaby opt-in; packaged sleep policies that predate it stay exact.
pub fn bard_horde_markers(parent: &Path) -> Result<bool, String> {
    let present =
        std::fs::symlink_metadata(parent.join(world_core::content_policies::BARD_HORDE.name))
            .is_ok();
    if present && !bard_sleep_markers(parent)? {
        return Err("Horde Lullaby requires the complete Bard sleep policy".into());
    }
    exact_policy_file(parent, world_core::content_policies::BARD_HORDE)
}

/// Elegy opt-in; packaged enfeebling policies that predate it stay exact.
pub fn bard_elegy_markers(parent: &Path) -> Result<bool, String> {
    let present =
        std::fs::symlink_metadata(parent.join(world_core::content_policies::BARD_ELEGY.name))
            .is_ok();
    if present && !bard_enfeebling_markers(parent)? {
        return Err("Elegy requires the complete Bard enfeebling policy".into());
    }
    exact_policy_file(parent, world_core::content_policies::BARD_ELEGY)
}

/// One job's own consumer policy (Ninja, Blue Mage, Corsair, Dancer or
/// Scholar). Its trial, artifacts and combat use the Stars, physical and
/// control packs, so a present policy without them refuses the catalog.
pub fn job_policy_markers(
    parent: &Path,
    job: world_core::jobs::Job,
    dependencies: bool,
) -> Result<bool, String> {
    let policy = world_core::content_policies::job_policy(job)
        .ok_or_else(|| format!("{} has no catalog policy", job.label()))?;
    if !exact_policy_file(parent, policy)? {
        return Ok(false);
    }
    if !dependencies {
        return Err(format!(
            "{} policy requires the Stars, physical and control packs; preserve saves",
            job.label()
        ));
    }
    world_core::content_policies::validate_job(job)?;
    Ok(true)
}

/// Rise of the Zilart opt-in: needs the validated Norg landscape, the
/// Kazham pack whose resident completes Mission 3 and the three battlefield
/// arenas with their opponents.
pub fn zilart_markers(
    parent: &Path,
    populations: &[world_core::area::Definition],
    kazham: bool,
) -> Result<bool, String> {
    if !exact_policy_file(parent, world_core::content_policies::ZILART)? {
        return Ok(false);
    }
    let norg = populations
        .iter()
        .filter(|area| area.binding().area_ordinal == world_core::norg::AREA)
        .collect::<Vec<_>>();
    match norg.as_slice() {
        [area] if kazham => world_core::norg::validate_population(area)?,
        _ => {
            return Err(
                "Rise of the Zilart requires one Norg area and the Kazham pack; preserve saves"
                    .into(),
            )
        }
    }
    // The arena battlefields (from zilart-working-r8) cannot be won without
    // their arenas, so earlier Zilart stages are refused here.
    world_core::zilart_zones::validate_arenas(populations)?;
    world_core::zilart_missions::validate_definition()?;
    Ok(true)
}

/// Chains of Promathia opt-in (27B): needs the Rise of the Zilart policy, a
/// Tavnazian Safehold holding exactly its mission residents, and Upper Jeuno
/// and Ru'Lude Gardens, where the policy adds its session speakers.
pub fn cop_markers(
    parent: &Path,
    populations: &[world_core::area::Definition],
    zilart: bool,
) -> Result<bool, String> {
    if !exact_policy_file(parent, world_core::content_policies::COP)? {
        return Ok(false);
    }
    if !zilart {
        return Err(
            "Chains of Promathia requires the Rise of the Zilart policy; preserve saves".into(),
        );
    }
    let safehold = populations
        .iter()
        .filter(|a| {
            a.binding().area_ordinal == world_core::promathia_zones::TAVNAZIAN_SAFEHOLD.area
        })
        .collect::<Vec<_>>();
    if !matches!(safehold.as_slice(), [area] if world_core::promathia_zones::safehold_residents_placed(area))
    {
        return Err(
            "Chains of Promathia requires one Tavnazian Safehold with its mission residents; preserve saves"
                .into(),
        );
    }
    for a in world_core::cop_missions::SESSION_ACTORS {
        let hosts = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .collect::<Vec<_>>();
        let [area] = hosts.as_slice() else {
            return Err(format!(
                "Chains of Promathia requires one area for {}; preserve saves",
                a.name
            ));
        };
        // The speaker must stand clear of every population actor.
        if area
            .actors()
            .iter()
            .any(|actor| actor.id == a.id || actor.home.distance(a.home) < 3.)
        {
            return Err(format!(
                "{} crowds a population actor; preserve saves",
                a.name
            ));
        }
    }
    world_core::cop_missions::validate_definition()?;
    Ok(true)
}

/// Chains of Promathia 1-3 (27C): with the policy on, a catalog carrying the
/// three Spires (each with exactly its boss) and the three Promyvions where
/// the Memory Flux entrances stand fights 1-3 there. A catalog without any
/// Spire (`cop-working-r2`) keeps the 27B stop at 1-3; one with only some of
/// them is refused, since a 1-3 battlefield could never be won.
pub fn cop_spire_markers(
    populations: &[world_core::area::Definition],
    cop: bool,
) -> Result<bool, String> {
    if !cop || !world_core::promathia_zones::validate_spires(populations)? {
        return Ok(false);
    }
    for a in world_core::cop_missions::SPIRE_ENTRANCES {
        let hosts = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .collect::<Vec<_>>();
        let [area] = hosts.as_slice() else {
            return Err(format!(
                "Chains of Promathia requires one area for the {} at area {}; preserve saves",
                a.name, a.area
            ));
        };
        if area
            .actors()
            .iter()
            .any(|actor| actor.id == a.id || actor.home.distance(a.home) < 3.)
        {
            return Err(format!(
                "The {} of area {} crowds a population actor; preserve saves",
                a.name, a.area
            ));
        }
    }
    Ok(true)
}

/// Chains of Promathia chapter 2 (27D): with the policy and the Spires on, a
/// catalog carrying Misareaux Coast, Phomiuna Aqueducts, Riverne - Site #A01
/// and Monarch Linn (each with exactly its authored population) plays 2-3 to
/// 2-5 there. A catalog without any of them (`cop-working-r3`) keeps the 27C
/// stop at 2-3; one with only some of them is refused, since Ancient Vows
/// could then never be won. Without the policy or the Spires the zones are
/// plain landscapes (their populations are still checked).
pub fn cop_chapter_two_markers(
    populations: &[world_core::area::Definition],
    cop_spires: bool,
) -> Result<bool, String> {
    let present = world_core::promathia_zones::validate_chapter_two(populations)?;
    Ok(present && cop_spires)
}

/// Chains of Promathia chapter 3 (27E): with chapter 2 on, a catalog carrying
/// Carpenters' Landing, Attohwa Chasm, Pso'Xja and The Shrouded Maw (each with
/// exactly its authored population) plays 3-1 to 3-5, provided Metalworks,
/// Ru'Lude Gardens, Lower Jeuno and Tahrongi Canyon are present for the
/// chapter's session actors, each clear of every population actor. A catalog
/// without any of the zones (`cop-working-r4`) keeps the 27D stop at 3-1; one
/// with only some of them is refused, since Darkness Named could then never
/// be won. Without chapter 2 the zones are plain landscapes (their
/// populations are still checked).
pub fn cop_chapter_three_markers(
    populations: &[world_core::area::Definition],
    cop_chapter_two: bool,
) -> Result<bool, String> {
    if !world_core::promathia_zones::validate_chapter_three(populations)? || !cop_chapter_two {
        return Ok(false);
    }
    for a in world_core::cop_missions::CHAPTER_THREE_SPEAKERS
        .iter()
        .chain([&world_core::cop_missions::MAW_ENTRANCE])
    {
        let hosts = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .collect::<Vec<_>>();
        let [area] = hosts.as_slice() else {
            return Err(format!(
                "Chains of Promathia chapter 3 requires one area for {} (area {}); preserve saves",
                a.name, a.area
            ));
        };
        if area
            .actors()
            .iter()
            .any(|actor| actor.id == a.id || actor.home.distance(a.home) < 3.)
        {
            return Err(format!(
                "{} of area {} crowds a population actor; preserve saves",
                a.name, a.area
            ));
        }
    }
    Ok(true)
}

/// Chains of Promathia chapter 4 (27F): with chapter 3 on, a catalog carrying
/// the Sacrarium and Sealion's Den (each with exactly its authored
/// population) and Ouryu in Monarch Linn plays 4-1 to 4-4, provided the
/// Tavnazian Safehold and Misareaux Coast are present for the chapter's
/// session actors (the Walnut Door and the Dilapidated Gate), each clear of
/// every population actor. A catalog without them (`cop-working-r5`) keeps
/// the 27E stop at 4-1; one with only some of them is refused, since The
/// Savage could then never be won. Without chapter 3 the zones are plain
/// landscapes (their populations are still checked).
pub fn cop_chapter_four_markers(
    populations: &[world_core::area::Definition],
    cop_chapter_three: bool,
) -> Result<bool, String> {
    if !world_core::promathia_zones::validate_chapter_four(populations)? || !cop_chapter_three {
        return Ok(false);
    }
    for a in &world_core::cop_missions::CHAPTER_FOUR_SESSION_ACTORS {
        let hosts = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .collect::<Vec<_>>();
        let [area] = hosts.as_slice() else {
            return Err(format!(
                "Chains of Promathia chapter 4 requires one area for {} (area {}); preserve saves",
                a.name, a.area
            ));
        };
        if area
            .actors()
            .iter()
            .any(|actor| actor.id == a.id || actor.home.distance(a.home) < 3.)
        {
            return Err(format!(
                "{} of area {} crowds a population actor; preserve saves",
                a.name, a.area
            ));
        }
    }
    Ok(true)
}

/// Chains of Promathia chapter 5 (27G): with chapter 4 on, a catalog carrying
/// Promyvion - Vahzl and the Spire of Vahzl (each with exactly its authored
/// population) plays 5-1 and 5-2, provided Pso'Xja is present for the 5-1
/// session actor (the Stone Door), clear of every population actor. A
/// catalog without them (`cop-working-r6`) keeps the 27F stop at 5-1; one
/// with only one of them is refused, since Desires of Emptiness could then
/// never be won. Without chapter 4 the zones are plain landscapes (their
/// populations are still checked).
pub fn cop_chapter_five_markers(
    populations: &[world_core::area::Definition],
    cop_chapter_four: bool,
) -> Result<bool, String> {
    if !world_core::promathia_zones::validate_chapter_five(populations)? || !cop_chapter_four {
        return Ok(false);
    }
    for a in &world_core::cop_missions::CHAPTER_FIVE_SESSION_ACTORS {
        let hosts = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .collect::<Vec<_>>();
        let [area] = hosts.as_slice() else {
            return Err(format!(
                "Chains of Promathia chapter 5 requires one area for {} (area {}); preserve saves",
                a.name, a.area
            ));
        };
        if area
            .actors()
            .iter()
            .any(|actor| actor.id == a.id || actor.home.distance(a.home) < 3.)
        {
            return Err(format!(
                "{} of area {} crowds a population actor; preserve saves",
                a.name, a.area
            ));
        }
    }
    Ok(true)
}

/// Chains of Promathia 5-3, Louverance's path (27H): with chapter 5 on, a
/// catalog carrying Oldton Movalpolos, Newton Movalpolos and Mine Shaft #2716
/// (each with exactly its authored population, its speakers and entrance
/// being residents) plays that path, provided Konschtat Highlands is present
/// for the way in. A catalog without them (`cop-working-r7`) keeps the 27G
/// stop at 5-3; one with only some of them is refused, since A Century of
/// Hardship could then never be won. Without chapter 5 the zones are plain
/// landscapes (their populations are still checked).
pub fn cop_louverance_markers(
    populations: &[world_core::area::Definition],
    cop_chapter_five: bool,
) -> Result<bool, String> {
    if !world_core::promathia_zones::validate_louverance(populations)? || !cop_chapter_five {
        return Ok(false);
    }
    let konschtat = world_core::promathia_zones::KONSCHTAT_SCENE;
    if populations
        .iter()
        .filter(|p| p.binding().scene == konschtat)
        .count()
        != 1
    {
        return Err(
            "Louverance's path requires one Konschtat Highlands area for its way in; preserve saves"
                .into(),
        );
    }
    Ok(true)
}

/// Chains of Promathia 5-3, Tenzen's and Ulmia's paths (27H2): with
/// Louverance's path on, a catalog carrying Uleguerand Range, Bearclaw
/// Pinnacle and Boneyard Gully (each with exactly its authored population)
/// plays the other two paths, provided Xarcabard and Attohwa Chasm are
/// present for the ways in and each path session actor's area is present
/// once, the actor clear of every population actor. A catalog without them
/// (`cop-working-r8`) keeps the 27H stop at 5-3; one with only some of them
/// is refused. Without Louverance's path the zones are plain landscapes
/// (their populations are still checked).
pub fn cop_three_paths_markers(
    populations: &[world_core::area::Definition],
    cop_louverance: bool,
) -> Result<bool, String> {
    if !world_core::promathia_zones::validate_ulmia(populations)? || !cop_louverance {
        return Ok(false);
    }
    for (scene, name) in [
        (world_core::promathia_zones::XARCABARD_SCENE, "Xarcabard"),
        (
            world_core::promathia_zones::ATTOHWA_CHASM.scene,
            "Attohwa Chasm",
        ),
    ] {
        if populations
            .iter()
            .filter(|p| p.binding().scene == scene)
            .count()
            != 1
        {
            return Err(format!(
                "Ulmia's path requires one {name} area for its way in; preserve saves"
            ));
        }
    }
    for a in &world_core::cop_missions::THREE_PATHS_SESSION_ACTORS {
        let hosts = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .collect::<Vec<_>>();
        let [area] = hosts.as_slice() else {
            return Err(format!(
                "The three paths require one area for {} (area {}); preserve saves",
                a.name, a.area
            ));
        };
        if area
            .actors()
            .iter()
            .any(|actor| actor.id == a.id || actor.home.distance(a.home) < 3.)
        {
            return Err(format!(
                "{} of area {} crowds a population actor; preserve saves",
                a.name, a.area
            ));
        }
    }
    Ok(true)
}

/// Chains of Promathia chapters 6 and 7 (27I): with the three paths on, a
/// catalog carrying the extended shapes of Misareaux Coast, Carpenters'
/// Landing and Sealion's Den (each with exactly its authored population)
/// plays 6-1 to 7-5, provided Upper Jeuno and Selbina are each present once
/// with their session actor (the Marble Bridge door, Mathilde's Son) clear
/// of every population actor. A catalog without the extended
/// shapes (`cop-working-r10`) keeps the 27H2 stop at 6-1; one with only some
/// of them is refused. Without the three paths the shapes are still checked
/// but nothing is played.
pub fn cop_chapters_six_seven_markers(
    populations: &[world_core::area::Definition],
    cop_three_paths: bool,
) -> Result<bool, String> {
    use world_core::cop_missions as cm;
    if !world_core::promathia_zones::validate_late(populations)? || !cop_three_paths {
        return Ok(false);
    }
    for a in &cm::CHAPTERS_SIX_SEVEN_SESSION_ACTORS {
        let hosts = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .collect::<Vec<_>>();
        let [area] = hosts.as_slice() else {
            return Err(format!(
                "Chapters 6 and 7 require one area for {} (area {}); preserve saves",
                a.name, a.area
            ));
        };
        if area
            .actors()
            .iter()
            .any(|actor| actor.id == a.id || actor.home.distance(a.home) < 3.)
        {
            return Err(format!(
                "{} of area {} crowds a population actor; preserve saves",
                a.name, a.area
            ));
        }
    }
    Ok(true)
}

/// Chains of Promathia chapter 8 (27J): with chapters 6 and 7 on, a catalog
/// carrying Al'Taieu, the Grand Palace of Hu'Xzoi and The Garden of Ru'Hmet
/// (each with exactly its authored population, its entrances being
/// residents) plays 8-1 to 8-3, provided Sealion's Den (the way in) is
/// present once. A catalog without them (`cop-working-r11`) keeps the 27I
/// stop at 8-1; one with only some of them is refused, since a chapter 8
/// fight could then never be won. Without chapters 6 and 7 the zones are
/// plain landscapes (their populations are still checked).
pub fn cop_chapter_eight_markers(
    populations: &[world_core::area::Definition],
    cop_chapters_six_seven: bool,
) -> Result<bool, String> {
    if !world_core::promathia_zones::validate_chapter_eight(populations)? || !cop_chapters_six_seven
    {
        return Ok(false);
    }
    let den = world_core::promathia_zones::SEALIONS_DEN;
    if populations
        .iter()
        .filter(|p| p.binding().scene == den.scene && p.binding().area_ordinal == den.area)
        .count()
        != 1
    {
        return Err(
            "Chains of Promathia chapter 8 requires one Sealion's Den area for its way in; preserve saves"
                .into(),
        );
    }
    Ok(true)
}

/// Chains of Promathia 5-1's Nunyunuwi (27O): with chapter 5 on, a catalog
/// carrying Pso'Xja in its extended shape (exactly its 27E field hostiles,
/// four gargoyles and Nunyunuwi) fights 5-1 at the Stone Door. One with
/// Pso'Xja's 27E shape (`cop-working-r16` and earlier) keeps the authored
/// outcome. Without chapter 5 the extended shape is refused: its gargoyles
/// and hidden opponent belong to that chapter.
pub fn cop_psoxja_markers(
    populations: &[world_core::area::Definition],
    cop_chapter_five: bool,
) -> Result<bool, String> {
    if !world_core::promathia_zones::validate_psoxja(populations)? {
        return Ok(false);
    }
    if !cop_chapter_five {
        return Err(
            "Pso'Xja's extended shape requires Chains of Promathia chapter 5; preserve saves"
                .into(),
        );
    }
    Ok(true)
}

/// Chains of Promathia 7-4's Dalham (27L): with chapters 6 and 7 on, a
/// catalog carrying Bibiki Bay (exactly its authored population, its "???"
/// being a resident) also needs Dalham for 7-4, provided Buburimu Peninsula
/// (the way in) is present once. A catalog without it (`cop-working-r13`)
/// keeps the 27I rule. Without chapters 6 and 7 Bibiki Bay is a plain
/// landscape (its population is still checked).
pub fn cop_bibiki_markers(
    populations: &[world_core::area::Definition],
    cop_chapters_six_seven: bool,
) -> Result<bool, String> {
    if !world_core::promathia_zones::validate_bibiki(populations)? || !cop_chapters_six_seven {
        return Ok(false);
    }
    let buburimu = world_core::promathia_zones::BUBURIMU_SCENE;
    if populations
        .iter()
        .filter(|p| {
            p.binding().scene == buburimu
                && p.binding().area_ordinal == world_core::promathia_zones::BUBURIMU_AREA
        })
        .count()
        != 1
    {
        return Err(
            "Bibiki Bay's Dalham requires one Buburimu Peninsula area for its way in; preserve saves"
                .into(),
        );
    }
    Ok(true)
}

/// Chains of Promathia 8-4 Dawn (27K): the exact `cop-dawn.rules` policy
/// beside a catalog that plays chapter 8 settles Dawn as an authored outcome
/// at The Garden of Ru'Hmet's Cermet Portal (a session actor, so the r12
/// population is unchanged). Without the file (`cop-working-r12`) the line
/// keeps the 27J stop at Dawn; with it but without chapter 8 the catalog is
/// refused, since Dawn could then never be reached.
pub fn cop_dawn_markers(
    parent: &Path,
    populations: &[world_core::area::Definition],
    cop_chapter_eight: bool,
) -> Result<bool, String> {
    let policy = world_core::content_policies::COP_DAWN;
    if !exact_policy_file(parent, policy)? {
        return Ok(false);
    }
    if !cop_chapter_eight {
        return Err(
            "Chains of Promathia 8-4 Dawn requires a catalog playing chapter 8; preserve saves"
                .into(),
        );
    }
    let a = world_core::cop_missions::DAWN_ENTRANCE;
    let hosts = populations
        .iter()
        .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
        .collect::<Vec<_>>();
    let [area] = hosts.as_slice() else {
        return Err("8-4 Dawn requires one Garden of Ru'Hmet area; preserve saves".into());
    };
    if area
        .actors()
        .iter()
        .any(|actor| actor.id == a.id || actor.home.distance(a.home) < 3.)
    {
        return Err(format!(
            "{} of The Garden of Ru'Hmet crowds a population actor; preserve saves",
            a.name
        ));
    }
    Ok(true)
}

/// Chains of Promathia 8-4 Dawn in Empyreal Paradox (27Q): the exact
/// `cop-paradox.rules` policy and Empyreal Paradox (exactly Promathia,
/// `promathia_zones::validate_paradox`) together, beside a catalog playing
/// the 27K Dawn policy, make Dawn a real fight. A catalog with neither
/// (`cop-working-r18`) keeps Dawn authored; one with only one of the two, or
/// without the Dawn policy, is refused so saves are preserved.
pub fn cop_paradox_markers(
    parent: &Path,
    populations: &[world_core::area::Definition],
    cop_dawn: bool,
) -> Result<bool, String> {
    let policy = exact_policy_file(parent, world_core::content_policies::COP_PARADOX)?;
    let arena = world_core::promathia_zones::validate_paradox(populations)?;
    match (policy, arena) {
        (false, false) => Ok(false),
        (true, true) if cop_dawn => Ok(true),
        (true, true) => Err(
            "Empyreal Paradox's Dawn requires a catalog with the 8-4 Dawn policy; preserve saves"
                .into(),
        ),
        (true, false) => {
            Err("cop-paradox.rules requires Empyreal Paradox in the catalog; preserve saves".into())
        }
        (false, true) => Err(
            "Empyreal Paradox requires the exact cop-paradox.rules policy; preserve saves".into(),
        ),
    }
}

/// Zilart's Apocalypse Nigh in Empyreal Paradox (27R): the exact
/// `zilart-paradox.rules` policy and Empyreal Paradox staging Kam'lanaut and
/// Eald'narche beside Promathia (`zilart_paradox::validate`) together, beside
/// a catalog playing Zilart and 27Q's Empyreal Paradox (`paradox`), make
/// Apocalypse Nigh a real fight. A catalog with neither (`cop-working-r19`,
/// every Zilart package) keeps it authored; one with only one of the two, or
/// without its dependencies, is refused so saves are preserved.
pub fn zilart_paradox_markers(
    parent: &Path,
    populations: &[world_core::area::Definition],
    paradox: bool,
) -> Result<bool, String> {
    let policy = exact_policy_file(parent, world_core::content_policies::ZILART_PARADOX)?;
    let pair = world_core::zilart_paradox::validate(populations)?;
    match (policy, pair) {
        (false, false) => Ok(false),
        (true, true) if paradox => Ok(true),
        (true, true) => Err(
            "Apocalypse Nigh in Empyreal Paradox requires the Zilart and Empyreal Paradox policies; preserve saves"
                .into(),
        ),
        (true, false) => Err(
            "zilart-paradox.rules requires Empyreal Paradox with Kam'lanaut and Eald'narche; preserve saves"
                .into(),
        ),
        (false, true) => Err(
            "Kam'lanaut and Eald'narche in Empyreal Paradox require the exact zilart-paradox.rules policy; preserve saves"
                .into(),
        ),
    }
}

/// Chains of Promathia chapter 8 teleports (27N): the exact
/// `cop-teleports.rules` policy beside a catalog that plays chapter 8 makes
/// the chapter 8 passages host-only teleports taken at their devices
/// (session actors, so the r15 populations are unchanged). Without the file
/// (`cop-working-r15`) they stay walking links; with it but without chapter
/// 8 the catalog is refused. Each device's zone must be present once, and
/// no population actor may stand on or beside a device.
pub fn cop_teleport_markers(
    parent: &Path,
    populations: &[world_core::area::Definition],
    cop_chapter_eight: bool,
) -> Result<bool, String> {
    let policy = world_core::content_policies::COP_TELEPORTS;
    if !exact_policy_file(parent, policy)? {
        return Ok(false);
    }
    if !cop_chapter_eight {
        return Err(
            "The Chains of Promathia teleports require a catalog playing chapter 8; preserve saves"
                .into(),
        );
    }
    world_core::cop_missions::validate_teleports()?;
    for a in world_core::cop_missions::TELEPORT_DEVICES {
        let hosts = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .collect::<Vec<_>>();
        let [area] = hosts.as_slice() else {
            return Err(format!(
                "The {} teleport requires one area for its zone; preserve saves",
                a.name
            ));
        };
        if area
            .actors()
            .iter()
            .any(|actor| actor.id == a.id || actor.home.distance(a.home) < 3.)
        {
            return Err(format!(
                "The {} teleport device crowds a population actor; preserve saves",
                a.name
            ));
        }
    }
    Ok(true)
}

/// Treasures of Aht Urhgan 28C: a mission catalog (`toau.rules` with
/// Whitegate's residents) that also carries Wajaom Woodlands and Bhaflau
/// Thickets, each with exactly its authored population
/// (`aht_urhgan_zones::validate_chapter_one`), plays the line to Undersea
/// Scouting with the Runic Portals, provided the areas of the Runic Portals
/// and the session speakers (Chateau d'Oraguille and Ru'Lude Gardens) are
/// present once each. A catalog without the zones (`toau-working-r2`) keeps
/// the 28B stop; one with only one of them, or with them but without the
/// missions, is refused. A session speaker (Halver, the Audience Chamber
/// door) held by its 84-area population must be held at its registered home;
/// every other device stands clear of the population actors.
pub fn toau_chapter_one_markers(
    populations: &[world_core::area::Definition],
    toau_missions: bool,
) -> Result<bool, String> {
    if !world_core::aht_urhgan_zones::validate_chapter_one(populations)? {
        return Ok(false);
    }
    if !toau_missions {
        return Err(
            "Wajaom Woodlands and Bhaflau Thickets require the Treasures of Aht Urhgan missions; preserve saves"
                .into(),
        );
    }
    world_core::aht_urhgan_zones::validate_portals()?;
    world_core::toau_missions::validate_definition()?;
    for a in world_core::aht_urhgan_zones::RUNIC_PORTALS
        .iter()
        .chain(&world_core::toau_missions::SESSION_SPEAKERS)
    {
        let hosts = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .collect::<Vec<_>>();
        let [area] = hosts.as_slice() else {
            return Err(format!(
                "Treasures of Aht Urhgan requires one area for {} (area {}); preserve saves",
                a.name, a.area
            ));
        };
        if let Some(held) = area.actor(a.id) {
            if !world_core::toau_missions::SESSION_SPEAKERS.contains(a)
                || held.home.x != a.home.x
                || held.home.z != a.home.z
            {
                return Err(format!(
                    "{} of area {} is held by its population elsewhere; preserve saves",
                    a.name, a.area
                ));
            }
        } else if area
            .actors()
            .iter()
            .any(|actor| actor.home.distance(a.home) < 3.)
        {
            return Err(format!(
                "{} of area {} crowds a population actor; preserve saves",
                a.name, a.area
            ));
        }
    }
    Ok(true)
}

/// Treasures of Aht Urhgan 28D: a 28C catalog that also carries Nashmau,
/// Caedarva Mire, Aydeewa Subterrane and the Alzadaal Undersea Ruins, each
/// with exactly its authored population
/// (`toau_chapter_two::validate_chapter_two`), plays the line to The Black
/// Coffin with the Silver Sea ferry and the Undersea Scouting route. A
/// catalog without them (`toau-working-r3`) keeps the 28C stop; one with
/// only some of them, or with them but without the 28C zones, is refused.
/// Every route device stands on its area, clear of the population actors.
pub fn toau_chapter_two_markers(
    populations: &[world_core::area::Definition],
    toau_chapter_one: bool,
) -> Result<bool, String> {
    if !world_core::toau_chapter_two::validate_chapter_two(populations)? {
        return Ok(false);
    }
    if !toau_chapter_one {
        return Err(
            "Nashmau, Caedarva Mire, Aydeewa Subterrane and the Alzadaal Undersea Ruins require Wajaom Woodlands and Bhaflau Thickets; preserve saves"
                .into(),
        );
    }
    world_core::toau_chapter_two::validate_routes()?;
    world_core::toau_missions::validate_definition()?;
    for a in &world_core::toau_chapter_two::DEVICES {
        let hosts = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .collect::<Vec<_>>();
        let [area] = hosts.as_slice() else {
            return Err(format!(
                "Treasures of Aht Urhgan requires one area for {} (area {}); preserve saves",
                a.name, a.area
            ));
        };
        if area.actor(a.id).is_some()
            || area
                .actors()
                .iter()
                .any(|actor| actor.home.distance(a.home) < 3.)
        {
            return Err(format!(
                "{} of area {} crowds a population actor; preserve saves",
                a.name, a.area
            ));
        }
    }
    Ok(true)
}

/// Treasures of Aht Urhgan 28E: a 28D catalog that also carries Arrapago
/// Reef with exactly its authored population
/// (`toau_chapter_three::validate_chapter_three`) fights The Black Coffin at
/// the Cutter and plays the line to Shield of Diplomacy. A catalog without
/// it (`toau-working-r5`) keeps the 28D stop; Arrapago without the 28D zones
/// is refused. Every 28E session speaker stands on its area, clear of the
/// population actors.
pub fn toau_chapter_three_markers(
    populations: &[world_core::area::Definition],
    toau_chapter_two: bool,
) -> Result<bool, String> {
    if !world_core::toau_chapter_three::validate_chapter_three(populations)? {
        return Ok(false);
    }
    if !toau_chapter_two {
        return Err(
            "Arrapago Reef requires Nashmau, Caedarva Mire, Aydeewa Subterrane and the Alzadaal Undersea Ruins; preserve saves"
                .into(),
        );
    }
    world_core::toau_chapter_three::validate_routes()?;
    world_core::toau_missions::validate_definition()?;
    for a in &world_core::toau_chapter_three::SESSION_SPEAKERS {
        let hosts = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .collect::<Vec<_>>();
        let [area] = hosts.as_slice() else {
            return Err(format!(
                "Treasures of Aht Urhgan requires one area for {} (area {}); preserve saves",
                a.name, a.area
            ));
        };
        if area.actor(a.id).is_some()
            || area
                .actors()
                .iter()
                .any(|actor| actor.home.distance(a.home) < 3.)
        {
            return Err(format!(
                "{} of area {} crowds a population actor; preserve saves",
                a.name, a.area
            ));
        }
    }
    Ok(true)
}

/// Treasures of Aht Urhgan 28F: a 28E catalog that also carries Mount
/// Zhayolm and the Navukgo Execution Chamber with exactly their authored
/// populations (`toau_chapter_four::validate_chapter_four`) fights Shield of
/// Diplomacy at the Decorative Bronze Gate and plays the line to Puppet in
/// Peril. A catalog without them (`toau-working-r6`) keeps the 28E stop;
/// either zone alone, or both without Arrapago Reef, is refused. The 28F
/// session speaker stands on its area, clear of the population actors.
pub fn toau_chapter_four_markers(
    populations: &[world_core::area::Definition],
    toau_chapter_three: bool,
) -> Result<bool, String> {
    if !world_core::toau_chapter_four::validate_chapter_four(populations)? {
        return Ok(false);
    }
    if !toau_chapter_three {
        return Err(
            "Mount Zhayolm and the Navukgo Execution Chamber require Arrapago Reef; preserve saves"
                .into(),
        );
    }
    world_core::toau_chapter_four::validate_routes()?;
    world_core::toau_missions::validate_definition()?;
    for a in &world_core::toau_chapter_four::SESSION_SPEAKERS {
        let hosts = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .collect::<Vec<_>>();
        let [area] = hosts.as_slice() else {
            return Err(format!(
                "Treasures of Aht Urhgan requires one area for {} (area {}); preserve saves",
                a.name, a.area
            ));
        };
        if area.actor(a.id).is_some()
            || area
                .actors()
                .iter()
                .any(|actor| actor.home.distance(a.home) < 3.)
        {
            return Err(format!(
                "{} of area {} crowds a population actor; preserve saves",
                a.name, a.area
            ));
        }
    }
    Ok(true)
}

/// Treasures of Aht Urhgan 28G: a 28F catalog that also carries the Jade
/// Sepulcher, Periqia and Talacca Cove with exactly their authored
/// populations (`toau_chapter_five::validate_chapter_five`) fights Puppet in
/// Peril, Shades of Vengeance and Legacy of the Lost and plays the line to
/// Stirrings of War. A catalog without them (`toau-working-r7`) keeps the 28F
/// stop; a part of the three, or all three without Mount Zhayolm and Navukgo,
/// is refused. The 28G devices (the Caedarva Runic Seal and Periqia's Rune
/// of Release) stand on their areas, clear of the population actors.
pub fn toau_chapter_five_markers(
    populations: &[world_core::area::Definition],
    toau_chapter_four: bool,
) -> Result<bool, String> {
    if !world_core::toau_chapter_five::validate_chapter_five(populations)? {
        return Ok(false);
    }
    if !toau_chapter_four {
        return Err(
            "The Jade Sepulcher, Periqia and Talacca Cove require Mount Zhayolm and the Navukgo Execution Chamber; preserve saves"
                .into(),
        );
    }
    world_core::toau_chapter_five::validate_routes()?;
    world_core::toau_missions::validate_definition()?;
    for a in &world_core::toau_chapter_five::DEVICES {
        let hosts = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .collect::<Vec<_>>();
        let [area] = hosts.as_slice() else {
            return Err(format!(
                "Treasures of Aht Urhgan requires one area for {} (area {}); preserve saves",
                a.name, a.area
            ));
        };
        if area.actor(a.id).is_some()
            || area
                .actors()
                .iter()
                .any(|actor| actor.home.distance(a.home) < 3.)
        {
            return Err(format!(
                "{} of area {} crowds a population actor; preserve saves",
                a.name, a.area
            ));
        }
    }
    Ok(true)
}

/// Treasures of Aht Urhgan 28H: a 28G catalog that also carries Nyzul Isle
/// with exactly its authored population
/// (`toau_chapter_six::validate_chapter_six`) fights Path of Darkness and
/// Nashmeira's Plea and plays the line to Ragnarok. A catalog without it
/// (`toau-working-r8`) keeps the 28G stop; Nyzul Isle without the Jade
/// Sepulcher, Periqia and Talacca Cove is refused. The 28H session actors
/// (the Nyzul Isle stand-in's devices, Rodin-Comidin and the Wajaom
/// Leypoint; Pherimociel is Chains of Promathia's) stand on their areas,
/// clear of the population actors.
pub fn toau_chapter_six_markers(
    populations: &[world_core::area::Definition],
    toau_chapter_five: bool,
) -> Result<bool, String> {
    if !world_core::toau_chapter_six::validate_chapter_six(populations)? {
        return Ok(false);
    }
    if !toau_chapter_five {
        return Err(
            "Nyzul Isle requires the Jade Sepulcher, Periqia and Talacca Cove; preserve saves"
                .into(),
        );
    }
    world_core::toau_chapter_six::validate_routes()?;
    world_core::toau_missions::validate_definition()?;
    for a in world_core::toau_chapter_six::DEVICES
        .iter()
        .chain(&world_core::toau_chapter_six::SESSION_SPEAKERS[1..])
    {
        let hosts = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .collect::<Vec<_>>();
        let [area] = hosts.as_slice() else {
            return Err(format!(
                "Treasures of Aht Urhgan requires one area for {} (area {}); preserve saves",
                a.name, a.area
            ));
        };
        if area.actor(a.id).is_some()
            || area
                .actors()
                .iter()
                .any(|actor| actor.home.distance(a.home) < 3.)
        {
            return Err(format!(
                "{} of area {} crowds a population actor; preserve saves",
                a.name, a.area
            ));
        }
    }
    Ok(true)
}

/// Treasures of Aht Urhgan 28I: the exact `toau-finale.rules` policy beside
/// a `toau.rules` catalog that plays Nyzul Isle (28H) stages missions 45 to
/// 48 and finishes the line. No zone, population or session actor is added
/// (the finale speaks through Naja Salaheem and the 28E Imperial Whitegate),
/// so nothing else is checked. Without the file (`toau-working-r9`) the line
/// keeps the Ragnarok stop; with it but without the 28H catalog the catalog
/// is refused, since the finale could never be reached.
pub fn toau_finale_markers(parent: &Path, toau_chapter_six: bool) -> Result<bool, String> {
    if !exact_policy_file(parent, world_core::content_policies::TOAU_FINALE)? {
        return Ok(false);
    }
    if !toau_chapter_six {
        return Err(
            "The Treasures of Aht Urhgan finale requires the toau.rules catalog with Nyzul Isle; preserve saves"
                .into(),
        );
    }
    world_core::toau_missions::validate_definition()?;
    Ok(true)
}

/// Treasures of Aht Urhgan (28A): the exact `toau.rules` policy and a
/// catalog carrying Aht Urhgan Whitegate and Al Zahbi (spawn-only) with
/// Mhaura (`aht_urhgan_zones::validate_catalog`) go together. Without both
/// (every earlier catalog) nothing changes; either one alone, or a partial
/// shape, is refused so saves are preserved. Each ferry device's zone must be
/// present once, and no population actor may stand on or beside a device
/// (they are session actors, so Mhaura's population is unchanged).
pub fn toau_markers(
    parent: &Path,
    populations: &[world_core::area::Definition],
) -> Result<bool, String> {
    let policy = exact_policy_file(parent, world_core::content_policies::TOAU)?;
    let zones = world_core::aht_urhgan_zones::validate_catalog(populations)?;
    match (policy, zones) {
        (false, false) => return Ok(false),
        (true, false) => {
            return Err(
                "toau.rules requires Aht Urhgan Whitegate, Al Zahbi and Mhaura; preserve saves"
                    .into(),
            )
        }
        (false, true) => return Err(
            "Aht Urhgan Whitegate and Al Zahbi require the exact toau.rules policy; preserve saves"
                .into(),
        ),
        (true, true) => {}
    }
    world_core::aht_urhgan_zones::validate_ferries()?;
    for a in world_core::aht_urhgan_zones::FERRY_DEVICES {
        let hosts = populations
            .iter()
            .filter(|p| p.binding().area_ordinal == a.area && p.binding().scene == a.scene)
            .collect::<Vec<_>>();
        let [area] = hosts.as_slice() else {
            return Err(format!(
                "The ferry device {} requires one area for its zone; preserve saves",
                a.name
            ));
        };
        if area
            .actors()
            .iter()
            .any(|actor| actor.id == a.id || actor.home.distance(a.home) < 3.)
        {
            return Err(format!(
                "The ferry device {} crowds a population actor; preserve saves",
                a.name
            ));
        }
    }
    Ok(true)
}

/// Ordinary native combat opt-in, separate from every frozen Bard policy.
pub fn ambient_markers(parent: &Path, physical: bool, control: bool) -> Result<bool, String> {
    let path = parent.join("ambient-combat.rules");
    match std::fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(format!("Read ambient combat policy: {error}")),
        Ok(metadata) if !metadata.is_file() || metadata.file_type().is_symlink() => {
            return Err("Ambient combat policy must be an ordinary file".into());
        }
        Ok(_) => {}
    }
    if !physical || !control {
        return Err(
            "Ambient combat requires complete physical, control and party ability policies".into(),
        );
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(world_core::ambient_combat::SOURCE.len() as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes != world_core::ambient_combat::SOURCE.as_bytes() {
        return Err("Unknown ambient combat policy; preserve saves".into());
    }
    world_core::ambient_combat::validate_definition()?;
    world_core::party_abilities::validate_definition()?;
    world_core::enmity::validate_definition()?;
    Ok(true)
}

/// The stock and all four exact source policies are one optional additive pack.
/// Older catalogs with neither retain their existing behavior.
/// Only bounded metadata and exact authored policies are checked here. Cached
/// terrain, model bodies and fonts remain outside this pre-character gate.
pub fn regional_markers(parent: &Path, populated: bool) -> Result<bool, String> {
    let mut count = 0;
    for (name, expected) in world_core::regional_content::sources() {
        match std::fs::File::open(parent.join(name)) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(expected.len() as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                if bytes != expected.as_bytes() {
                    return Err(format!(
                        "Unknown regional content policy {name}; preserve saves"
                    ));
                }
                count += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Read regional content policy {name}: {e}")),
        }
    }
    match (count, populated) {
        (0, false) => Ok(false),
        (3, true) => Ok(true),
        _ => Err("Incomplete regional actor/role/policy pack; require all 17 declared roles and all three exact policies; preserve saves".into()),
    }
}

/// Exact generated sidecars prevent a marker-only or partly rewarded regional
/// pack. Old catalogs without regional actors remain supported.
pub fn regional_definitions(
    choices: &[Choice],
    areas: &[world_core::area::Definition],
    enabled: bool,
) -> Result<(), String> {
    if !enabled {
        return Ok(());
    }
    let mut objectives = 0;
    let mut loots = 0;
    for region in world_core::regional_content::regions()? {
        let (index, area) = areas
            .iter()
            .enumerate()
            .find(|(_, a)| a.binding().area_ordinal == region.ordinal)
            .ok_or("Missing regional population")?;
        let paths = choices
            .get(index)
            .and_then(|c| c.area.as_ref())
            .ok_or("Missing explicit regional catalog paths")?;
        match (
            world_core::regional_content::objective(area)?,
            paths.objective.as_deref(),
        ) {
            (Some(expected), Some(path)) => {
                let actual = asset_cache::area_objective::read(Path::new(path), area)?;
                if actual.encode() != expected.encode() {
                    return Err(format!(
                        "Regional objective differs from exact authored rewards in area {}",
                        region.ordinal
                    ));
                }
                objectives += 1;
            }
            (None, None) => {}
            _ => {
                return Err(format!(
                    "Regional objective presence mismatch in area {}",
                    region.ordinal
                ))
            }
        }
        match (
            world_core::regional_content::loot(area)?,
            paths.loot.as_deref(),
        ) {
            (Some(expected), Some(path)) => {
                let actual = asset_cache::area_loot::read(Path::new(path), area)?;
                if actual.encode() != expected.encode() {
                    return Err(format!(
                        "Regional loot differs from exact authored drops in area {}",
                        region.ordinal
                    ));
                }
                loots += 1;
            }
            (None, None) => {}
            _ => {
                return Err(format!(
                    "Regional loot presence mismatch in area {}",
                    region.ordinal
                ))
            }
        }
    }
    if objectives != 15 || loots != 15 {
        return Err(
            "Regional combat pack requires 15 exact objectives and 15 exact loot definitions"
                .into(),
        );
    }
    Ok(())
}

pub fn wave_b_markers(parent: &Path, stock: bool) -> Result<bool, String> {
    let mut present = 0;
    for (name, expected) in world_core::wave_b_supplies::POLICY_MARKERS {
        match std::fs::File::open(parent.join(name)) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(expected.len() as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|error| error.to_string())?;
                if bytes != expected.as_bytes() {
                    return Err(format!("Unknown Wave B policy {name}; preserve saves"));
                }
                present += 1;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("Read Wave B policy {name}: {error}")),
        }
    }
    match (stock, present) {
        (false, 0) => Ok(false),
        (true, 4) => Ok(true),
        _ => Err(
            "Wave B requires both complete equipment suppliers and all four exact source policies"
                .into(),
        ),
    }
}
fn ranged_markers(
    parent: &Path,
    predecessor: bool,
    shops: &[world_core::area_shop::Definition],
    pending: &mut crate::pending_areas::Pending,
) -> Result<bool, String> {
    let supplied = pending.tolerate("ranged gear sources", true, || {
        world_core::ranged_gear::validate_sources(&shops.iter().collect::<Vec<_>>())
    })?;
    let mut count = 0;
    for (name, source) in [
        ("ranged-skills.rules", world_core::ranged_skills::SOURCE),
        ("ranged-combat.rules", world_core::ranged_combat::SOURCE),
        ("ranged-gear.rules", world_core::ranged_gear::SOURCE),
    ] {
        match std::fs::File::open(parent.join(name)) {
            Ok(file) => {
                let mut b = Vec::new();
                file.take(source.len() as u64 + 1)
                    .read_to_end(&mut b)
                    .map_err(|e| e.to_string())?;
                if b != source.as_bytes() {
                    return Err(format!("Unknown ranged policy: {name}"));
                }
                count += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Ranged policy read: {e}")),
        }
    }
    match (count, supplied, predecessor) {
        (0, false, _) => Ok(false),
        (3, true, true) => {
            world_core::ranged_skills::validate_definition()?;
            world_core::ranged_combat::validate_definition()?;
            Ok(true)
        }
        _ => Err("Incomplete ranged policies/stock/predecessor; preserve saves".into()),
    }
}
fn defense_markers(
    parent: &Path,
    predecessor: bool,
    shops: &[world_core::area_shop::Definition],
    pending: &mut crate::pending_areas::Pending,
) -> Result<bool, String> {
    let supplied = pending.tolerate("shield gear sources", true, || {
        world_core::shield_gear::validate_sources(&shops.iter().collect::<Vec<_>>())
    })?;
    let mut count = 0;
    for (name, source) in [
        (
            "defensive-skills.rules",
            world_core::defensive_skills::SOURCE,
        ),
        ("shield-gear.rules", world_core::shield_gear::SOURCE),
    ] {
        match std::fs::File::open(parent.join(name)) {
            Ok(file) => {
                let mut b = Vec::new();
                file.take(source.len() as u64 + 1)
                    .read_to_end(&mut b)
                    .map_err(|e| e.to_string())?;
                if b != source.as_bytes() {
                    return Err(format!("Unknown defense policy: {name}"));
                }
                count += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Defense policy read: {e}")),
        }
    }
    match (count, supplied, predecessor) {
        (0, false, _) => Ok(false),
        (2, true, true) => {
            world_core::defensive_skills::validate_definition()?;
            Ok(true)
        }
        _ => Err("Incomplete defense policies/stock/predecessor; preserve saves".into()),
    }
}
fn combat_family_markers(
    parent: &Path,
    predecessor: bool,
    shops: &[world_core::area_shop::Definition],
    pending: &mut crate::pending_areas::Pending,
) -> Result<bool, String> {
    let supplied = pending.tolerate("family weapons sources", true, || {
        world_core::family_weapons::validate_sources(&shops.iter().collect::<Vec<_>>())
    })?;
    let mut count = 0;
    for (name, source) in [
        (
            "combat-skills-extension.rules",
            world_core::extra_skills::SOURCE,
        ),
        ("family-weapons.rules", world_core::family_weapons::SOURCE),
    ] {
        match std::fs::File::open(parent.join(name)) {
            Ok(file) => {
                let mut b = Vec::new();
                file.take(source.len() as u64 + 1)
                    .read_to_end(&mut b)
                    .map_err(|e| e.to_string())?;
                if b != source.as_bytes() {
                    return Err(format!("Unknown melee family policy: {name}"));
                }
                count += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Melee family policy read: {e}")),
        }
    }
    match (count, supplied, predecessor) {
        (0, false, _) => Ok(false),
        (2, true, true) => {
            world_core::extra_skills::validate_definition()?;
            Ok(true)
        }
        _ => Err("Incomplete melee family policies/stock/predecessor; preserve saves".into()),
    }
}
fn progression_gear_markers(
    parent: &Path,
    physical: bool,
    shops: &[world_core::area_shop::Definition],
    pending: &mut crate::pending_areas::Pending,
    areas: &[world_core::area::Definition],
) -> Result<bool, String> {
    let refs = shops.iter().collect::<Vec<_>>();
    let supplied = pending.tolerate("progression gear sources", true, || {
        world_core::progression_gear::validate_sources(&refs)
    })?;
    let mut markers = 0;
    for (name, source) in [
        (
            "progression-gear.rules",
            world_core::progression_gear::SOURCE,
        ),
        (
            "progression-weapons.rules",
            world_core::progression_weapons::SOURCE,
        ),
        (
            "progression-armor.rules",
            world_core::progression_armor::SOURCE,
        ),
        ("endgame-gear.rules", world_core::endgame_gear::SOURCE),
    ] {
        match std::fs::File::open(parent.join(name)) {
            Ok(file) => {
                let mut b = Vec::new();
                file.take(source.len() as u64 + 1)
                    .read_to_end(&mut b)
                    .map_err(|e| e.to_string())?;
                if b != source.as_bytes() {
                    return Err(format!("Unknown progression equipment policy: {name}"));
                }
                markers += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Progression equipment policy: {e}")),
        }
    }
    // The level 70-75 stock ships with its own policy marker, so a catalog with
    // the stock and without that exact source is refused instead of guessed.
    let endgame = pending.tolerate("endgame gear sources", markers == 4, || {
        world_core::endgame_gear::validate_sources(&refs)
    })?;
    match (markers, supplied, physical, endgame) {
        (0, false, _, false) => Ok(false),
        (3, true, true, false) => {
            pending.tolerate("progression gear populations", (), || {
                world_core::progression_gear::validate_populations(areas, &refs)
            })?;
            Ok(true)
        }
        (4, true, true, true) => {
            pending.tolerate("progression gear populations", (), || {
                world_core::progression_gear::validate_populations(areas, &refs)
            })?;
            Ok(true)
        }
        _ => Err(
            "Incomplete progression equipment policies/suppliers/melee pack; preserve saves".into(),
        ),
    }
}
fn physical_marker(parent: &Path, attributes: bool, additional: bool) -> Result<bool, String> {
    match std::fs::File::open(parent.join("physical-melee.rules")) {
        Ok(file) => {
            let mut bytes = Vec::new();
            file.take(world_core::physical::SOURCE.len() as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes != world_core::physical::SOURCE.as_bytes() || !attributes || !additional {
                return Err("Unknown/incomplete physical melee pack".into());
            }
            world_core::physical::validate_definition()?;
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("Melee policy read: {e}")),
    }
}
fn rank_seven_markers(parent: &Path) -> Result<bool, String> {
    let mut count = 0;
    for (name, expected) in world_core::nation_mission::rank_seven::PACK_MARKERS {
        match std::fs::File::open(parent.join(name)) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(expected.len() as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                if bytes != expected.as_bytes() {
                    return Err(format!("Unknown rank7 rules: {name}; preserve saves"));
                }
                count += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Read rank7 rules {name}: {e}")),
        }
    }
    match count {
        0 => Ok(false),
        4 => Ok(true),
        _ => Err(
            "Incomplete rank7 rules pack; install all four definitions and preserve saves".into(),
        ),
    }
}
fn stars_markers(parent: &Path) -> Result<bool, String> {
    let sources = [
        ("stars.rules", world_core::limit_break::stars::SOURCE),
        (
            "stars-world.rules",
            world_core::limit_break::stars::world::SOURCE,
        ),
        ("steal.rules", world_core::steal::SOURCE),
        ("maat.rules", world_core::maat::SOURCE),
    ];
    let mut count = 0;
    for (name, expected) in sources {
        match std::fs::File::open(parent.join(name)) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(expected.len() as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                if bytes != expected.as_bytes() {
                    return Err(format!("Unknown Stars pack rules: {name}; preserve saves and install the complete checkpoint"));
                }
                count += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Read Stars pack {name}: {e}")),
        }
    }
    match count {
        0 => Ok(false),
        4 => Ok(true),
        _ => Err(
            "Incomplete Stars rules pack; preserve saves and install all four definitions".into(),
        ),
    }
}
fn parse(bytes: &[u8], parent: &Path) -> Result<Vec<Choice>, String> {
    if bytes.len() > MAX_BYTES {
        return Err("Area catalog exceeds 2 MiB.".into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "Area catalog must be UTF-8.")?;
    let mut lines = text.lines();
    if lines.next() != Some("FFXI_AREAS_V1") {
        return Err("Expected FFXI_AREAS_V1 area catalog header.".into());
    }
    let mut areas = Vec::new();
    let mut names = std::collections::HashSet::new();
    let mut bundles = std::collections::HashSet::new();
    for (index, line) in lines.enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if areas.len() == MAX_AREAS {
            return Err("Area catalog contains at most 512 areas.".into());
        }
        let fields: Vec<_> = line.split('\t').collect();
        if !(5..=8).contains(&fields.len()) {
            return Err(format!(
                "Area catalog row {} needs a name and four to seven tab-separated paths.",
                index + 2
            ));
        }
        let name = fields[0];
        if name.trim().is_empty()
            || name.len() > 32
            || name.chars().any(char::is_control)
            || !names.insert(name.to_owned())
        {
            return Err(
                "Area names must be unique, nonempty and at most 32 bytes without controls.".into(),
            );
        }
        let paths = fields[1..]
            .iter()
            .enumerate()
            .map(|(column, field)| {
                if field.is_empty() || field.len() > 4096 || field.chars().any(char::is_control) {
                    return Err(
                        "Area catalog paths must be nonempty, bounded and without controls.".into(),
                    );
                }
                // Optional objective/loot/shop/creature registry columns accept explicit absence.
                // Preserve it before relative-path resolution.
                if matches!(column, 2 | 4 | 5 | 6) && *field == "-" {
                    return Ok("-".to_owned());
                }
                let path = Path::new(field);
                let path = if path.is_absolute() {
                    path.to_path_buf()
                } else {
                    parent.join(path)
                };
                path.to_str()
                    .map(String::from)
                    .ok_or_else(|| "Resolved area path must be UTF-8.".into())
            })
            .collect::<Result<Vec<_>, String>>()?;
        let paths = Paths::parse(paths)?;
        if !bundles.insert(paths.bundle.clone()) {
            return Err("Area bundles must be unique.".into());
        }
        areas.push(Choice {
            name: name.to_owned(),
            path: paths.bundle.clone(),
            area: Some(paths),
        });
    }
    if areas.is_empty() {
        return Err("Area catalog needs at least one area.".into());
    }
    Ok(areas)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puppetmaster_catalog_references_do_not_certify_cache_bodies() {
        struct Scratch(std::path::PathBuf);
        impl Drop for Scratch {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let path = std::env::temp_dir().join(format!(
            "ffxi-pup-catalog-references-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&path).unwrap();
        let scratch = Scratch(path.canonicalize().unwrap());
        assert_eq!(puppetmaster_appearance_manifest(&scratch.0).unwrap(), None);
        let manifest = scratch
            .0
            .join(asset_cache::puppetmaster_appearance::FILE_NAME);
        let rows = (38..62)
            .map(|profile| {
                let file = format!("pup-{profile}.automaton");
                // Deliberately invalid bodies: reference checks may inspect
                // contained paths/extents but cannot promote these to readiness.
                std::fs::write(scratch.0.join(&file), [0u8; 64]).unwrap();
                (profile, u64::from(profile) + 1, file)
            })
            .collect::<Vec<_>>();
        asset_cache::puppetmaster_appearance::Registry::write(&manifest, &rows).unwrap();
        assert_eq!(
            puppetmaster_appearance_manifest(&scratch.0).unwrap(),
            Some(manifest.to_str().unwrap().to_owned())
        );
        assert!(asset_cache::puppetmaster_appearance::Registry::read(&manifest).is_err());
        std::fs::write(&manifest, b"included malformed metadata").unwrap();
        assert!(puppetmaster_appearance_manifest(&scratch.0).is_err());
        std::fs::remove_file(&manifest).unwrap();
        std::fs::create_dir(&manifest).unwrap();
        assert!(puppetmaster_appearance_manifest(&scratch.0).is_err());
    }

    #[test]
    fn regional_policy_markers_reject_missing_partial_mutated_or_unpopulated_pack() {
        let root =
            std::env::temp_dir().join(format!("ffxi-regional-markers-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        assert!(!regional_markers(&root, false).unwrap());
        assert!(regional_markers(&root, true).is_err());
        for (index, (name, source)) in world_core::regional_content::sources()
            .into_iter()
            .enumerate()
        {
            std::fs::write(root.join(name), source).unwrap();
            assert!(regional_markers(&root, false).is_err());
            if index < 2 {
                assert!(regional_markers(&root, true).is_err());
            }
        }
        assert!(regional_markers(&root, true).unwrap());
        let (name, source) = world_core::regional_content::sources()[1];
        let mut bad = source.as_bytes().to_vec();
        bad.push(b' ');
        std::fs::write(root.join(name), bad).unwrap();
        assert!(regional_markers(&root, true).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn regional_sidecars_reject_valid_but_changed_rewards_and_missing_loot() {
        use world_core::{
            area::{Actor, Binding, Definition as Area},
            regional_content as regional,
        };
        let root =
            std::env::temp_dir().join(format!("ffxi-regional-sidecars-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let mut areas = Vec::new();
        let mut choices = Vec::new();
        for region in regional::regions().unwrap() {
            let actors = regional::actors(region.ordinal)
                .unwrap()
                .into_iter()
                .map(|a| Actor {
                    id: a.id,
                    source_row: a.row,
                    name: a.name.clone(),
                    home: glam::Vec3::new(a.offset[0], 0., a.offset[1]),
                    radius: 0.3,
                    height: 1.8,
                    role: a.role,
                })
                .collect();
            let area = Area::new_with_spawn(
                Binding {
                    scene: u64::from(region.ordinal) + 1000,
                    area_ordinal: region.ordinal,
                    entity_slot: region.entity_slot,
                    entity_source: region.entity_source,
                    area_source: region.area_source,
                },
                actors,
                glam::Vec3::ZERO,
            )
            .unwrap();
            let objective = root.join(format!("{}.objective", region.ordinal));
            let loot = root.join(format!("{}.loot", region.ordinal));
            let objective_name = if let Some(d) = regional::objective(&area).unwrap() {
                std::fs::write(&objective, d.encode()).unwrap();
                objective.to_string_lossy().into_owned()
            } else {
                "-".into()
            };
            let loot_name = if let Some(d) = regional::loot(&area).unwrap() {
                std::fs::write(&loot, d.encode()).unwrap();
                loot.to_string_lossy().into_owned()
            } else {
                "-".into()
            };
            let paths = Paths::parse(vec![
                "unread.bundle".into(),
                "unread.area".into(),
                objective_name,
                "unread.presentation".into(),
                loot_name,
            ])
            .unwrap();
            choices.push(Choice {
                name: region.ordinal.to_string(),
                path: "unread.bundle".into(),
                area: Some(paths),
            });
            areas.push(area);
        }
        assert!(regional::validate_catalog(&areas).unwrap());
        regional_definitions(&choices, &areas, true).unwrap();
        let (index, area) = areas
            .iter()
            .enumerate()
            .find(|(_, a)| {
                regional::region(a.binding().area_ordinal).unwrap().role
                    == regional::RegionRole::Combat
            })
            .unwrap();
        let region = regional::region(area.binding().area_ordinal).unwrap();
        let changed = world_core::area_objective::Definition::new(
            area,
            region.giver,
            regional::actors(region.ordinal)
                .unwrap()
                .into_iter()
                .filter(|a| a.role == world_core::area::Role::Hostile)
                .map(|a| a.id)
                .collect(),
            region.required,
            region.reward_xp + 1,
        )
        .unwrap();
        let paths = choices[index].area.as_ref().unwrap();
        std::fs::write(paths.objective.as_ref().unwrap(), changed.encode()).unwrap();
        assert!(regional_definitions(&choices, &areas, true).is_err());
        std::fs::write(
            paths.objective.as_ref().unwrap(),
            regional::objective(area).unwrap().unwrap().encode(),
        )
        .unwrap();
        std::fs::remove_file(paths.loot.as_ref().unwrap()).unwrap();
        assert!(regional_definitions(&choices, &areas, true).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn wave_b_policy_markers_require_complete_stock_and_all_exact_sources() {
        let root =
            std::env::temp_dir().join(format!("ffxi-wave-b-policies-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        assert!(!wave_b_markers(&root, false).unwrap());
        assert!(wave_b_markers(&root, true).is_err());
        for (index, (name, source)) in world_core::wave_b_supplies::POLICY_MARKERS
            .into_iter()
            .enumerate()
        {
            std::fs::write(root.join(name), source).unwrap();
            assert!(wave_b_markers(&root, false).is_err());
            if index < 3 {
                assert!(wave_b_markers(&root, true).is_err());
            }
        }
        assert!(wave_b_markers(&root, true).unwrap());
        let (name, source) = world_core::wave_b_supplies::POLICY_MARKERS[0];
        let mut bad = source.as_bytes().to_vec();
        bad.push(b' ');
        std::fs::write(root.join(name), bad).unwrap();
        assert!(wave_b_markers(&root, true).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn physical_marker_requires_exact_policy_and_complete_dependencies() {
        let base =
            std::env::temp_dir().join(format!("ffxi-physical-marker-{}", std::process::id()));
        std::fs::create_dir(&base).unwrap();
        assert!(
            !physical_marker(&base, true, true).unwrap(),
            "missing marker retains legacy rules"
        );
        let path = base.join("physical-melee.rules");
        std::fs::write(&path, world_core::physical::SOURCE).unwrap();
        assert!(physical_marker(&base, true, true).unwrap());
        for (attributes, additional) in [(false, true), (true, false), (false, false)] {
            assert!(physical_marker(&base, attributes, additional).is_err());
        }
        for bytes in [
            b"".as_slice(),
            b"FFXI_PHYSICAL_MELEE 2\n".as_slice(),
            &world_core::physical::SOURCE.as_bytes()[..world_core::physical::SOURCE.len() - 1],
            format!("{}unknown-policy\n", world_core::physical::SOURCE).as_bytes(),
        ] {
            std::fs::write(&path, bytes).unwrap();
            assert!(physical_marker(&base, true, true).is_err());
        }
        std::fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn rank_seven_markers_reject_partial_unknown_and_oversized_rules() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("ffxi-rank7-markers-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        assert!(!rank_seven_markers(&root).unwrap());
        for (i, (name, text)) in world_core::nation_mission::rank_seven::PACK_MARKERS
            .into_iter()
            .enumerate()
        {
            std::fs::write(root.join(name), text).unwrap();
            if i < 3 {
                assert!(rank_seven_markers(&root).is_err());
            }
        }
        assert!(rank_seven_markers(&root).unwrap());
        for (name, text) in world_core::nation_mission::rank_seven::PACK_MARKERS {
            std::fs::write(root.join(name), format!("{text}unknown-revision")).unwrap();
            assert!(rank_seven_markers(&root).is_err());
            std::fs::write(root.join(name), text).unwrap();
        }
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn stars_capability_requires_all_exact_rules_and_never_ignores_corruption() {
        let root = std::env::temp_dir().join(format!("ffxi-stars-markers-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        assert!(!stars_markers(&root).unwrap());
        let sources = [
            ("stars.rules", world_core::limit_break::stars::SOURCE),
            (
                "stars-world.rules",
                world_core::limit_break::stars::world::SOURCE,
            ),
            ("steal.rules", world_core::steal::SOURCE),
            ("maat.rules", world_core::maat::SOURCE),
        ];
        for (i, (name, text)) in sources.iter().enumerate() {
            std::fs::write(root.join(name), text).unwrap();
            if i < 3 {
                assert!(stars_markers(&root).is_err());
            }
        }
        assert!(stars_markers(&root).unwrap());
        for (name, text) in sources {
            std::fs::write(root.join(name), format!("{text}unknown-revision\n")).unwrap();
            assert!(stars_markers(&root).is_err(), "{name}");
            std::fs::write(root.join(name), text).unwrap();
        }
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn puppetmaster_runtime_capability_keeps_partial_and_older_catalogs_ordinary() {
        use world_core::area::{Binding, Definition};
        let make = |population_source| {
            Definition::new(
                Binding {
                    scene: world_core::puppetmaster_trial_instance::SCENE,
                    area_ordinal: 139,
                    entity_slot: 6859,
                    entity_source: population_source,
                    area_source: 2,
                },
                vec![world_core::area::Actor {
                    id: 10,
                    source_row: 1,
                    name: "Older circle".into(),
                    home: glam::Vec3::ZERO,
                    radius: 0.1,
                    height: 0.8,
                    role: world_core::area::Role::Interactable,
                }],
            )
            .unwrap()
        };
        assert!(!puppetmaster_trial_runtime_capability(&[], &[], false).unwrap());
        assert!(!puppetmaster_trial_runtime_capability(&[], &[], true).unwrap());
        assert!(
            !puppetmaster_trial_runtime_capability(&[], &[make(1)], true).unwrap(),
            "older ordinary population cannot adopt the derived policy"
        );
        assert!(puppetmaster_trial_runtime_capability(&[], &[make(1), make(2)], true).is_err());
    }
    /// A resolved path as the catalogs write it, whatever separator the
    /// platform joined it with.
    fn unix(path: &str) -> String {
        path.replace('\\', "/")
    }
    fn catalog() -> String {
        "FFXI_AREAS_V1\nFirst area\tone.bin\tone.area\tone.objective\tone.presentation\tone.loot\tone.shop\nSecond area\t/two.bin\ttwo.area\ttwo.objective\ttwo.presentation\n".into()
    }
    #[test]
    fn complete_explicit_rows_resolve_relative_paths_and_keep_optional_definitions() {
        let choices = parse(catalog().as_bytes(), Path::new("/private/catalog")).unwrap();
        assert_eq!(choices.len(), 2);
        assert_eq!(unix(&choices[0].path), "/private/catalog/one.bin");
        let area = choices[0].area_paths().unwrap();
        assert_eq!(unix(&area.population), "/private/catalog/one.area");
        assert_eq!(
            area.shop.as_deref().map(unix).as_deref(),
            Some("/private/catalog/one.shop")
        );
        let area = choices[1].area_paths().unwrap();
        assert_eq!(area.bundle, "/two.bin");
        assert!(area.loot.is_none() && area.shop.is_none());
        let mut choice = choices[0].clone();
        choice.path = "/replacement.bin".into();
        assert_eq!(choice.area_paths().unwrap().bundle, choice.path);
        assert!(parse(
            catalog().replace('\n', "\r\n").as_bytes(),
            Path::new("/private")
        )
        .is_ok());
    }
    #[test]
    fn explicit_absent_objective_survives_catalog_path_resolution() {
        let choices = parse(
            b"FFXI_AREAS_V1\nExploration\tfield.bin\tfield.area\t-\tfield.presentation\n",
            Path::new("/private"),
        )
        .unwrap();
        let paths = choices[0].area_paths().unwrap();
        assert!(paths.objective.is_none());
        assert_eq!(unix(&paths.population), "/private/field.area");
        assert_eq!(unix(&paths.presentation), "/private/field.presentation");
        // An actual filename remains required; absence is never inferred from
        // a missing/unreadable file or from an actor's label.
        let choices = parse(
            b"FFXI_AREAS_V1\nHunt\tfield.bin\tfield.area\tmissing.objective\tfield.presentation\n",
            Path::new("/private"),
        )
        .unwrap();
        assert_eq!(
            choices[0]
                .area_paths()
                .unwrap()
                .objective
                .as_deref()
                .map(unix)
                .as_deref(),
            Some("/private/missing.objective")
        );
    }
    #[test]
    fn registry_column_resolves_relative_paths_and_preserves_explicit_absence() {
        for (column, expected) in [
            ("models.creatures", Some("/private/models.creatures")),
            ("-", None),
        ] {
            let row = format!("FFXI_AREAS_V1\nField\tfield.bin\tfield.area\t-\tfield.presentation\t-\t-\t{column}\n");
            let choices = parse(row.as_bytes(), Path::new("/private")).unwrap();
            let paths = choices[0].area_paths().unwrap();
            assert_eq!(paths.creatures.as_deref().map(unix).as_deref(), expected);
            assert!(paths.objective.is_none() && paths.loot.is_none() && paths.shop.is_none());
            assert!(parse(
                format!("{}\textra", row.trim_end()).as_bytes(),
                Path::new("/private")
            )
            .is_err());
        }
    }
    #[test]
    fn town_shop_needs_no_objective_or_loot_table() {
        let choices = parse(
            b"FFXI_AREAS_V1\nTown\ttown.bin\ttown.area\t-\ttown.presentation\t-\ttown.shop\n",
            Path::new("/private"),
        )
        .unwrap();
        let paths = choices[0].area_paths().unwrap();
        assert!(paths.objective.is_none() && paths.loot.is_none());
        assert_eq!(
            paths.shop.as_deref().map(unix).as_deref(),
            Some("/private/town.shop")
        );
    }
    #[test]
    fn normal_registry_is_not_limited_by_the_debug_picker() {
        let rows = (0..MAX_AREAS)
            .map(|i| format!("Area {i}\t{i}.bin\tpopulation\tobjective\tpresentation\n"))
            .collect::<String>();
        assert_eq!(
            parse(
                format!("FFXI_AREAS_V1\n{rows}").as_bytes(),
                Path::new("/private")
            )
            .unwrap()
            .len(),
            MAX_AREAS
        );
        assert_eq!(
            parse(
                b"FFXI_AREAS_V1\nOne\tbundle\tpopulation\tobjective\tpresentation\n",
                Path::new("/private")
            )
            .unwrap()
            .len(),
            1
        );
    }
    #[test]
    fn malformed_ambiguous_incomplete_and_unbounded_catalogs_reject() {
        let root = Path::new("/private");
        for text in ["", "FFXI_AREAS_V2\n", "FFXI_AREAS_V1\nName\tbundle\n"] {
            assert!(parse(text.as_bytes(), root).is_err());
        }
        for text in [
            catalog().replace("Second area", "First area"),
            catalog().replace("/two.bin", "one.bin"),
            catalog().replace("one.area", ""),
            catalog().replace("one.area", "bad\0path"),
            catalog().replace("one.area", &"x".repeat(4097)),
            catalog().replace("First area", &"x".repeat(33)),
        ] {
            assert!(parse(text.as_bytes(), root).is_err());
        }
        assert!(parse(&vec![b'x'; MAX_BYTES + 1], root).is_err());
        assert!(parse(b"FFXI_AREAS_V1\n\xff", root).is_err());
        let rows = (0..=MAX_AREAS)
            .map(|i| format!("Area {i}\t{i}.bin\tpopulation\tobjective\tpresentation\n"))
            .collect::<String>();
        assert!(parse(format!("FFXI_AREAS_V1\n{rows}").as_bytes(), root).is_err());
    }
}

#[cfg(test)]
mod bard_policy_tests {
    use super::*;
    #[test]
    fn bard_primitive_policy_group_is_optional_exact_complete_and_not_a_job_gate() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-bard-policy-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        assert!(!bard_markers(&root).unwrap());
        assert!(!bard_tempo_markers(&root).unwrap());
        std::fs::write(
            root.join("bard-tempo.rules"),
            world_core::bard_tempo::SOURCE,
        )
        .unwrap();
        assert!(bard_tempo_markers(&root).is_err());
        std::fs::remove_file(root.join("bard-tempo.rules")).unwrap();
        let sources = [
            ("bard-knowledge.rules", world_core::bard_knowledge::SOURCE),
            ("bard-music.rules", world_core::bard_music::SOURCE),
            ("bard-runtime.rules", world_core::bard_runtime::SOURCE),
            ("bard-effects.rules", world_core::bard_effects::SOURCE),
            ("bard-gear.rules", world_core::bard_gear::SOURCE),
            ("bard-items.rules", world_core::bard_items::SOURCE),
            ("bard-context.rules", world_core::bard_context::SOURCE),
        ];
        for (index, (name, expected)) in sources.iter().enumerate() {
            std::fs::write(root.join(name), expected).unwrap();
            if index + 1 < sources.len() {
                assert!(bard_markers(&root).is_err());
            }
        }
        assert!(bard_markers(&root).unwrap());
        // The row, not this catalog marker, admits Bard.
        assert!(world_core::job_access::enabled(world_core::jobs::Job::Bard));
        let file = root.join("bard-music.rules");
        std::fs::write(&file, format!("{}\n", world_core::bard_music::SOURCE)).unwrap();
        assert!(bard_markers(&root).is_err());
        std::fs::write(&file, world_core::bard_music::SOURCE).unwrap();
        #[cfg(unix)]
        {
            let actual = root.join("actual-bard-music.rules");
            std::fs::rename(&file, &actual).unwrap();
            std::os::unix::fs::symlink(&actual, &file).unwrap();
            assert!(bard_markers(&root).is_err());
            std::fs::remove_file(&file).unwrap();
            std::fs::rename(actual, &file).unwrap();
        }
        assert!(bard_markers(&root).unwrap());
        assert!(!bard_tempo_markers(&root).unwrap());
        let tempo = root.join("bard-tempo.rules");
        std::fs::write(&tempo, world_core::bard_tempo::SOURCE).unwrap();
        assert!(bard_tempo_markers(&root).unwrap());
        std::fs::write(&tempo, format!("{}\n", world_core::bard_tempo::SOURCE)).unwrap();
        assert!(bard_tempo_markers(&root).is_err());
        std::fs::write(&tempo, world_core::bard_tempo::SOURCE).unwrap();
        #[cfg(unix)]
        {
            let actual = root.join("actual-bard-tempo.rules");
            std::fs::rename(&tempo, &actual).unwrap();
            std::os::unix::fs::symlink(&actual, &tempo).unwrap();
            assert!(bard_tempo_markers(&root).is_err());
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod admission_policy_tests {
    use super::*;
    use world_core::{content_policies as policy, jobs::Job};
    fn temporary(label: &str) -> std::path::PathBuf {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "ffxi-admission-policy-{label}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir(&root).unwrap();
        root
    }
    fn write_bard_group(root: &Path) {
        for (name, source) in [
            ("bard-knowledge.rules", world_core::bard_knowledge::SOURCE),
            ("bard-music.rules", world_core::bard_music::SOURCE),
            ("bard-runtime.rules", world_core::bard_runtime::SOURCE),
            ("bard-effects.rules", world_core::bard_effects::SOURCE),
            ("bard-gear.rules", world_core::bard_gear::SOURCE),
            ("bard-items.rules", world_core::bard_items::SOURCE),
            ("bard-context.rules", world_core::bard_context::SOURCE),
            ("bard-hostile.rules", world_core::bard_hostile::SOURCE),
        ] {
            std::fs::write(root.join(name), source).unwrap();
        }
    }
    #[test]
    fn job_policies_are_optional_exact_dependent_and_ordinary_files() {
        let root = temporary("jobs");
        for (job, file) in policy::JOBS {
            // Absent: predecessor catalogs stay ordinary and exact.
            assert!(!job_policy_markers(&root, job, true).unwrap());
            assert!(!job_policy_markers(&root, job, false).unwrap());
            let path = root.join(file.name);
            std::fs::write(&path, file.source).unwrap();
            assert!(job_policy_markers(&root, job, true).unwrap(), "{job:?}");
            assert!(
                job_policy_markers(&root, job, false).is_err(),
                "{job:?} without its Stars/physical/control packs"
            );
            for changed in [
                b"changed".to_vec(),
                format!("{}\n", file.source).into_bytes(),
                file.source.as_bytes()[..file.source.len() - 1].to_vec(),
            ] {
                std::fs::write(&path, changed).unwrap();
                assert!(job_policy_markers(&root, job, true).is_err(), "{job:?}");
            }
            std::fs::remove_file(&path).unwrap();
            std::fs::create_dir(&path).unwrap();
            assert!(job_policy_markers(&root, job, true).is_err());
            std::fs::remove_dir(&path).unwrap();
            #[cfg(unix)]
            {
                let actual = root.join(format!("actual-{}", file.name));
                std::fs::write(&actual, file.source).unwrap();
                std::os::unix::fs::symlink(&actual, &path).unwrap();
                assert!(job_policy_markers(&root, job, true).is_err());
                std::fs::remove_file(&path).unwrap();
                std::fs::remove_file(&actual).unwrap();
            }
        }
        assert!(job_policy_markers(&root, Job::Warrior, true).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn horde_and_elegy_require_their_exact_bard_predecessors() {
        let root = temporary("bard");
        assert!(!bard_horde_markers(&root).unwrap());
        assert!(!bard_elegy_markers(&root).unwrap());
        std::fs::write(
            root.join(policy::BARD_HORDE.name),
            policy::BARD_HORDE.source,
        )
        .unwrap();
        std::fs::write(
            root.join(policy::BARD_ELEGY.name),
            policy::BARD_ELEGY.source,
        )
        .unwrap();
        assert!(bard_horde_markers(&root).is_err(), "Horde without sleep");
        assert!(
            bard_elegy_markers(&root).is_err(),
            "Elegy without enfeebling"
        );
        write_bard_group(&root);
        std::fs::write(
            root.join("bard-sleep.rules"),
            world_core::bard_sleep::SOURCE,
        )
        .unwrap();
        assert!(bard_horde_markers(&root).unwrap());
        assert!(
            bard_elegy_markers(&root).is_err(),
            "Elegy still lacks enfeebling"
        );
        std::fs::write(
            root.join("bard-enfeebling.rules"),
            world_core::bard_enfeebling::SOURCE,
        )
        .unwrap();
        assert!(bard_elegy_markers(&root).unwrap());
        std::fs::write(root.join(policy::BARD_HORDE.name), b"changed").unwrap();
        assert!(bard_horde_markers(&root).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn zilart_requires_one_validated_norg_and_the_kazham_pack() {
        let root = temporary("zilart");
        assert!(!zilart_markers(&root, &[], true).unwrap());
        std::fs::write(root.join(policy::ZILART.name), policy::ZILART.source).unwrap();
        // The 84-area working catalog has no Norg: a copied marker refuses.
        assert!(zilart_markers(&root, &[], true).is_err());
        assert!(zilart_markers(&root, &[], false).is_err());
        std::fs::write(root.join(policy::ZILART.name), b"changed").unwrap();
        assert!(zilart_markers(&root, &[], true).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn cop_spires_need_the_policy_all_three_bosses_and_their_promyvions() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            cop_missions as cm, promathia_zones as pz,
        };
        let area = |z: pz::Zone, actors: Vec<Actor>| {
            Definition::new_with_spawn(
                Binding {
                    scene: z.scene,
                    area_ordinal: z.area,
                    entity_slot: z.entity_slot(),
                    entity_source: z.entity_source,
                    area_source: 92,
                },
                actors,
                z.spawn,
            )
            .unwrap()
        };
        let boss = |z: pz::Zone| {
            let f = pz::battlefield_foes(z.area)[0];
            Actor {
                id: f.id,
                source_row: f.row,
                name: f.name.into(),
                home: f.home,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }
        };
        let mut full = pz::SPIRE_ZONES.map(|z| area(z, vec![boss(z)])).to_vec();
        full.extend(pz::PROMYVIONS.map(|z| area(z, vec![])));
        assert!(cop_spire_markers(&full, true).unwrap());
        assert!(!cop_spire_markers(&full, false).unwrap(), "policy off");
        // The r2 shape: no Spire at all keeps the 27B stop.
        assert!(!cop_spire_markers(&full[3..], true).unwrap());
        // Only some Spires, a Spire without its boss, or a missing Promyvion
        // refuse.
        let mut two = full.clone();
        two.remove(1);
        assert!(cop_spire_markers(&two, true).is_err());
        let mut empty = full.clone();
        empty[0] = area(pz::SPIRE_OF_HOLLA, vec![]);
        assert!(cop_spire_markers(&empty, true).is_err());
        assert!(cop_spire_markers(&full[..5], true).is_err());
        // A Promyvion actor crowding the Memory Flux refuses.
        let mut crowded = full;
        let flux = cm::SPIRE_ENTRANCES[1];
        crowded[4] = area(
            pz::PROMYVIONS[1],
            vec![Actor {
                id: 0x01012017,
                source_row: 0x17,
                name: "Gorger".into(),
                home: flux.home + glam::Vec3::X,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
        );
        assert!(cop_spire_markers(&crowded, true).is_err());
    }
    #[test]
    fn cop_louverance_needs_chapter_five_its_three_zones_and_konschtat() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            promathia_zones as pz,
        };
        let bind = |scene, area: u16, source| Binding {
            scene,
            area_ordinal: area,
            entity_slot: 6720 + u32::from(area),
            entity_source: source,
            area_source: 92,
        };
        let actor = |id: u32, row: u32, name: &str, home: glam::Vec3, role| Actor {
            id,
            source_row: row,
            name: name.into(),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        };
        let population = |z: pz::Zone| {
            let mut v = pz::louverance_residents(z.area)
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .collect::<Vec<_>>();
            for h in pz::field_hostiles(z.area)
                .iter()
                .chain(pz::battlefield_foes(z.area))
            {
                v.push(actor(h.id, h.row, h.name, h.home, Role::Hostile));
            }
            Definition::new_with_spawn(bind(z.scene, z.area, z.entity_source), v, z.spawn).unwrap()
        };
        let konschtat = Definition::new_with_spawn(
            bind(pz::KONSCHTAT_SCENE, pz::KONSCHTAT_AREA, 91),
            vec![],
            glam::Vec3::ZERO,
        )
        .unwrap();
        let zones = pz::LOUVERANCE_ZONES.map(population).to_vec();
        let full = [zones.clone(), vec![konschtat.clone()]].concat();
        assert!(cop_louverance_markers(&full, true).unwrap());
        assert!(
            !cop_louverance_markers(&full, false).unwrap(),
            "without chapter 5 the line keeps its stop"
        );
        // The r7 shape: no Louverance zone keeps the 27G stop at 5-3.
        assert!(!cop_louverance_markers(std::slice::from_ref(&konschtat), true).unwrap());
        // Only some of the zones refuses even with the capability off.
        for skip in 0..3 {
            let mut partial = full.clone();
            partial.remove(skip);
            assert!(cop_louverance_markers(&partial, true).is_err(), "{skip}");
            assert!(cop_louverance_markers(&partial, false).is_err(), "{skip}");
        }
        // Without Konschtat Highlands (the way in) it is refused.
        assert!(cop_louverance_markers(&zones, true).is_err());
    }
    #[test]
    fn cop_chapter_eight_needs_chapters_six_seven_its_three_zones_and_the_den() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            promathia_zones as pz,
        };
        let bind = |scene, area: u16, source| Binding {
            scene,
            area_ordinal: area,
            entity_slot: 6720 + u32::from(area),
            entity_source: source,
            area_source: 92,
        };
        let actor = |id: u32, row: u32, name: &str, home: glam::Vec3, role| Actor {
            id,
            source_row: row,
            name: name.into(),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        };
        let population = |z: pz::Zone| {
            let mut v = pz::chapter_eight_residents(z.area)
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .collect::<Vec<_>>();
            for h in pz::field_hostiles(z.area)
                .iter()
                .chain(pz::battlefield_foes(z.area))
            {
                v.push(actor(h.id, h.row, h.name, h.home, Role::Hostile));
            }
            Definition::new_with_spawn(bind(z.scene, z.area, z.entity_source), v, z.spawn).unwrap()
        };
        let den = pz::SEALIONS_DEN;
        let den_area =
            Definition::new_with_spawn(bind(den.scene, den.area, 91), vec![], den.spawn).unwrap();
        let zones = pz::CHAPTER_EIGHT_ZONES.map(population).to_vec();
        let full = [zones.clone(), vec![den_area.clone()]].concat();
        assert!(cop_chapter_eight_markers(&full, true).unwrap());
        assert!(
            !cop_chapter_eight_markers(&full, false).unwrap(),
            "without chapters 6 and 7 the line keeps its stop"
        );
        // The r11 shape: no chapter 8 zone keeps the 27I stop at 8-1.
        assert!(!cop_chapter_eight_markers(std::slice::from_ref(&den_area), true).unwrap());
        // Only some of the zones refuses even with the capability off.
        for skip in 0..3 {
            let mut partial = full.clone();
            partial.remove(skip);
            assert!(cop_chapter_eight_markers(&partial, true).is_err(), "{skip}");
            assert!(
                cop_chapter_eight_markers(&partial, false).is_err(),
                "{skip}"
            );
        }
        // Without the Den (its way in) it is refused.
        assert!(cop_chapter_eight_markers(&zones, true).is_err());
        // A population that differs from the authored one is refused.
        let mut wrong = full.clone();
        let z = pz::AL_TAIEU;
        wrong[0] =
            Definition::new_with_spawn(bind(z.scene, z.area, z.entity_source), vec![], z.spawn)
                .unwrap();
        assert!(cop_chapter_eight_markers(&wrong, true).is_err());
    }
    #[test]
    fn cop_bibiki_needs_chapters_six_seven_its_exact_population_and_buburimu() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            promathia_zones as pz,
        };
        let bind = |scene, area: u16, source| Binding {
            scene,
            area_ordinal: area,
            entity_slot: 6720 + u32::from(area),
            entity_source: source,
            area_source: 92,
        };
        let actor = |id: u32, row: u32, name: &str, home: glam::Vec3, role| Actor {
            id,
            source_row: row,
            name: name.into(),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        };
        let z = pz::BIBIKI_BAY;
        let mut v = pz::bibiki_residents(z.area)
            .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
            .collect::<Vec<_>>();
        for h in pz::battlefield_foes(z.area) {
            v.push(actor(h.id, h.row, h.name, h.home, Role::Hostile));
        }
        let bibiki =
            Definition::new_with_spawn(bind(z.scene, z.area, z.entity_source), v, z.spawn).unwrap();
        let buburimu = Definition::new_with_spawn(
            bind(pz::BUBURIMU_SCENE, pz::BUBURIMU_AREA, 91),
            vec![],
            glam::Vec3::ZERO,
        )
        .unwrap();
        let full = vec![bibiki.clone(), buburimu.clone()];
        assert!(cop_bibiki_markers(&full, true).unwrap());
        assert!(
            !cop_bibiki_markers(&full, false).unwrap(),
            "without chapters 6 and 7 Bibiki Bay is a plain landscape"
        );
        // The r13 shape: no Bibiki Bay keeps the 27I rule.
        assert!(!cop_bibiki_markers(std::slice::from_ref(&buburimu), true).unwrap());
        // Without Buburimu (its way in), or with Bibiki twice, it is refused.
        assert!(cop_bibiki_markers(std::slice::from_ref(&bibiki), true).is_err());
        assert!(
            cop_bibiki_markers(&[bibiki.clone(), bibiki.clone(), buburimu.clone()], true).is_err()
        );
        assert!(
            cop_bibiki_markers(&[full.clone(), vec![buburimu.clone()]].concat(), true).is_err()
        );
        // A population that differs from the authored one is refused, even
        // with the capability off; so is one without Dalham.
        let spawn_only =
            Definition::new_with_spawn(bind(z.scene, z.area, z.entity_source), vec![], z.spawn)
                .unwrap();
        assert!(cop_bibiki_markers(&[spawn_only.clone(), buburimu.clone()], true).is_err());
        assert!(cop_bibiki_markers(&[spawn_only, buburimu], false).is_err());
    }
    #[test]
    fn cop_psoxja_needs_chapter_five_and_the_exact_extended_population() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            promathia_zones as pz,
        };
        let z = pz::PSOXJA;
        let bind = Binding {
            scene: z.scene,
            area_ordinal: z.area,
            entity_slot: 6720 + u32::from(z.area),
            entity_source: z.entity_source,
            area_source: 92,
        };
        let actor = |h: &world_core::zilart_zones::Hostile| Actor {
            id: h.id,
            source_row: h.row,
            name: h.name.into(),
            home: h.home,
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        };
        let base = pz::field_hostiles(z.area)
            .iter()
            .map(actor)
            .collect::<Vec<_>>();
        let mut full = base.clone();
        full.extend(
            pz::psoxja_foes(z.area)
                .iter()
                .chain(pz::psoxja_opponents(z.area))
                .map(actor),
        );
        let area = |v: Vec<Actor>| Definition::new_with_spawn(bind, v, z.spawn).unwrap();
        // The r16 shape keeps the authored outcome; no Pso'Xja at all too.
        assert!(!cop_psoxja_markers(&[area(base.clone())], true).unwrap());
        assert!(!cop_psoxja_markers(&[], true).unwrap());
        // The extended shape fights 5-1 with chapter 5, and is refused
        // without it or listed twice.
        assert!(cop_psoxja_markers(&[area(full.clone())], true).unwrap());
        assert!(cop_psoxja_markers(&[area(full.clone())], false).is_err());
        assert!(cop_psoxja_markers(&[area(full.clone()), area(full.clone())], true).is_err());
        // A partial extension (no Nunyunuwi) is refused.
        let mut partial = full.clone();
        partial.pop();
        assert!(cop_psoxja_markers(&[area(partial)], true).is_err());
    }
    #[test]
    fn cop_teleports_need_their_exact_policy_chapter_eight_and_each_device_zone_once() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            cop_missions::TELEPORT_DEVICES,
            promathia_zones as pz,
        };
        let zone = |z: pz::Zone, extra: Vec<Actor>| {
            Definition::new_with_spawn(
                Binding {
                    scene: z.scene,
                    area_ordinal: z.area,
                    entity_slot: 6720 + u32::from(z.area),
                    entity_source: z.entity_source,
                    area_source: 92,
                },
                extra,
                z.spawn,
            )
            .unwrap()
        };
        let zones = || {
            vec![
                zone(pz::SEALIONS_DEN, vec![]),
                zone(pz::AL_TAIEU, vec![]),
                zone(pz::GRAND_PALACE_OF_HU_XZOI, vec![]),
                zone(pz::GARDEN_OF_RU_HMET, vec![]),
            ]
        };
        let root = std::env::temp_dir().join(format!("ffxi-cop-teleports-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        // Absent (the r15 shape): off, whatever else the catalog holds.
        assert!(!cop_teleport_markers(&root, &zones(), true).unwrap());
        assert!(!cop_teleport_markers(&root, &zones(), false).unwrap());
        let file = root.join(world_core::content_policies::COP_TELEPORTS.name);
        std::fs::write(&file, world_core::content_policies::COP_TELEPORTS.source).unwrap();
        assert!(cop_teleport_markers(&root, &zones(), true).unwrap());
        // Present without chapter 8, without a device's zone, with one twice
        // or with an actor beside a device: refused.
        assert!(cop_teleport_markers(&root, &zones(), false).is_err());
        for skip in 0..4 {
            let mut v = zones();
            v.remove(skip);
            assert!(cop_teleport_markers(&root, &v, true).is_err(), "{skip}");
        }
        let mut twice = zones();
        twice.push(zone(pz::AL_TAIEU, vec![]));
        assert!(cop_teleport_markers(&root, &twice, true).is_err());
        for d in TELEPORT_DEVICES {
            let mut v = zones();
            let z = [
                pz::SEALIONS_DEN,
                pz::AL_TAIEU,
                pz::GRAND_PALACE_OF_HU_XZOI,
                pz::GARDEN_OF_RU_HMET,
            ]
            .into_iter()
            .position(|z| z.scene == d.scene)
            .unwrap();
            v[z] = zone(
                [
                    pz::SEALIONS_DEN,
                    pz::AL_TAIEU,
                    pz::GRAND_PALACE_OF_HU_XZOI,
                    pz::GARDEN_OF_RU_HMET,
                ][z],
                vec![Actor {
                    id: d.id ^ 0x800,
                    source_row: d.row + 1,
                    name: "???".into(),
                    home: d.home + glam::Vec3::X,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                }],
            );
            assert!(cop_teleport_markers(&root, &v, true).is_err(), "{}", d.name);
        }
        // A changed policy file is refused.
        std::fs::write(&file, "FFXI_COP_TELEPORTS_POLICY 2\n").unwrap();
        assert!(cop_teleport_markers(&root, &zones(), true).is_err());
        std::fs::remove_file(&file).unwrap();
        std::fs::remove_dir(&root).unwrap();
    }
    #[test]
    fn toau_needs_its_exact_policy_both_zones_and_one_mhaura_and_the_reverse() {
        use world_core::{
            aht_urhgan_zones as az,
            area::{Actor, Binding, Definition, Role},
        };
        let zone = |scene: u64, area: u16, source: u64, spawn: glam::Vec3, extra: Vec<Actor>| {
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: area,
                    entity_slot: 6720 + u32::from(area),
                    entity_source: source,
                    area_source: 92,
                },
                extra,
                spawn,
            )
            .unwrap()
        };
        let mhaura = |extra| {
            zone(
                az::MHAURA_SCENE,
                az::MHAURA_AREA,
                9,
                glam::Vec3::new(0., 4., 102.),
                extra,
            )
        };
        let toau = |z: az::Zone| zone(z.scene, z.area, z.entity_source, z.spawn, vec![]);
        let full = || {
            vec![
                mhaura(vec![]),
                toau(az::AHT_URHGAN_WHITEGATE),
                toau(az::AL_ZAHBI),
            ]
        };
        let root = std::env::temp_dir().join(format!("ffxi-toau-policy-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        // No file and no zones (every earlier catalog): off.
        assert!(!toau_markers(&root, &[mhaura(vec![])]).unwrap());
        assert!(!toau_markers(&root, &[]).unwrap());
        // The zones without the policy: refused.
        assert!(toau_markers(&root, &full()).is_err_and(|e| e.contains("toau.rules")));
        let file = root.join(world_core::content_policies::TOAU.name);
        std::fs::write(&file, world_core::content_policies::TOAU.source).unwrap();
        assert!(toau_markers(&root, &full()).unwrap());
        // The policy without the zones, with one of them, or without Mhaura.
        assert!(toau_markers(&root, &[mhaura(vec![])]).is_err());
        for skip in 0..3 {
            let mut v = full();
            v.remove(skip);
            assert!(toau_markers(&root, &v).is_err(), "{skip}");
        }
        // A population actor on or beside Dieh Yamilsiah: refused.
        let d = az::FERRY_DEVICES[0];
        for (id, offset) in [(d.id, 9.), (d.id ^ 0x800, 1.)] {
            let mut v = full();
            v[0] = mhaura(vec![Actor {
                id,
                source_row: d.row,
                name: "Dieh Yamilsiah".into(),
                home: d.home + glam::Vec3::X * offset,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }]);
            assert!(toau_markers(&root, &v).is_err_and(|e| e.contains("crowds")));
        }
        // A changed policy file is refused.
        std::fs::write(&file, "FFXI_TOAU_POLICY 2\n").unwrap();
        assert!(toau_markers(&root, &full()).is_err());
        assert!(toau_markers(&root, &[]).is_err());
        std::fs::remove_file(&file).unwrap();
        std::fs::remove_dir(&root).unwrap();
    }
    #[test]
    fn toau_chapter_one_needs_the_missions_both_zones_and_its_speakers_held_at_home() {
        use world_core::{
            aht_urhgan_zones as az,
            area::{Actor, Binding, Definition, Role},
            toau_missions as tm,
        };
        let zone = |scene: u64, area: u16, source: u64, spawn: glam::Vec3, actors: Vec<Actor>| {
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: area,
                    entity_slot: 6720 + u32::from(area),
                    entity_source: source,
                    area_source: 92,
                },
                actors,
                spawn,
            )
            .unwrap()
        };
        let actor = |id: u32, row: u32, name: &str, home: glam::Vec3, role: Role| Actor {
            id,
            source_row: row,
            name: name.into(),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        };
        let held = |a: world_core::cop_missions::SessionActor, home: glam::Vec3| {
            zone(
                a.scene,
                a.area,
                u64::from(a.area),
                glam::Vec3::ZERO,
                vec![actor(a.id, a.row, a.name, home, Role::Interactable)],
            )
        };
        let wg = az::AHT_URHGAN_WHITEGATE;
        let field = |z: az::Zone| {
            let actors = az::chapter_one_residents(z.area)
                .iter()
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .chain(
                    az::field_hostiles(z.area)
                        .iter()
                        .map(|h| actor(h.id, h.row, h.name, h.home, Role::Hostile)),
                )
                .collect();
            zone(z.scene, z.area, z.entity_source, z.spawn, actors)
        };
        let r2 = || {
            vec![
                zone(
                    az::MHAURA_SCENE,
                    az::MHAURA_AREA,
                    9,
                    glam::Vec3::new(0., 4., 102.),
                    vec![],
                ),
                zone(
                    wg.scene,
                    wg.area,
                    wg.entity_source,
                    wg.spawn,
                    az::WHITEGATE_RESIDENTS
                        .iter()
                        .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                        .collect(),
                ),
                zone(
                    az::AL_ZAHBI.scene,
                    az::AL_ZAHBI.area,
                    az::AL_ZAHBI.entity_source,
                    az::AL_ZAHBI.spawn,
                    vec![],
                ),
                held(tm::HALVER, tm::HALVER.home),
                held(tm::AUDIENCE_CHAMBER_DOOR, tm::AUDIENCE_CHAMBER_DOOR.home),
            ]
        };
        let r3 = || {
            let mut v = r2();
            v.extend([field(az::WAJAOM_WOODLANDS), field(az::BHAFLAU_THICKETS)]);
            v
        };
        // The r2 shape: off, with or without the missions.
        assert!(!toau_chapter_one_markers(&r2(), true).unwrap());
        assert!(!toau_chapter_one_markers(&r2(), false).unwrap());
        // The r3 shape: on with the missions, refused without them.
        assert!(toau_chapter_one_markers(&r3(), true).unwrap());
        assert!(toau_chapter_one_markers(&r3(), false).is_err());
        // One zone alone, or a zone in another population, is refused.
        let mut lone = r2();
        lone.push(field(az::WAJAOM_WOODLANDS));
        assert!(toau_chapter_one_markers(&lone, true).is_err());
        let mut spawn_only = r2();
        spawn_only.extend([
            field(az::WAJAOM_WOODLANDS),
            zone(
                az::BHAFLAU_THICKETS.scene,
                az::BHAFLAU_THICKETS.area,
                az::BHAFLAU_THICKETS.entity_source,
                az::BHAFLAU_THICKETS.spawn,
                vec![],
            ),
        ]);
        assert!(toau_chapter_one_markers(&spawn_only, true).is_err());
        // A speaker held away from its registered home, or its area absent.
        let mut moved = r3();
        moved[3] = held(tm::HALVER, tm::HALVER.home + glam::Vec3::X);
        assert!(toau_chapter_one_markers(&moved, true).is_err_and(|e| e.contains("elsewhere")));
        let mut absent = r3();
        absent.remove(4);
        assert!(toau_chapter_one_markers(&absent, true).is_err_and(|e| e.contains("one area")));
        // An unheld speaker may not crowd a population actor.
        let mut crowded = r3();
        crowded[3] = zone(
            tm::CHATEAU_SCENE,
            tm::CHATEAU_AREA,
            233,
            glam::Vec3::ZERO,
            vec![actor(
                tm::HALVER.id ^ 0x800,
                9,
                "Guard",
                tm::HALVER.home + glam::Vec3::X,
                Role::Interactable,
            )],
        );
        assert!(toau_chapter_one_markers(&crowded, true).is_err_and(|e| e.contains("crowds")));
    }
    #[test]
    fn toau_chapter_two_needs_chapter_one_all_four_zones_and_clear_devices() {
        use world_core::{
            aht_urhgan_zones as az,
            area::{Actor, Binding, Definition, Role},
            toau_chapter_two as ch2,
        };
        let zone = |z: az::Zone, actors: Vec<Actor>| {
            Definition::new_with_spawn(
                Binding {
                    scene: z.scene,
                    area_ordinal: z.area,
                    entity_slot: z.entity_slot(),
                    entity_source: z.entity_source,
                    area_source: 92,
                },
                actors,
                z.spawn,
            )
            .unwrap()
        };
        let actor = |id: u32, row: u32, name: &str, home: glam::Vec3, role: Role| Actor {
            id,
            source_row: row,
            name: name.into(),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        };
        let populated = |z: az::Zone| {
            let actors = az::WHITEGATE_RESIDENTS
                .iter()
                .filter(|_| z == az::AHT_URHGAN_WHITEGATE)
                .chain(az::chapter_one_residents(z.area))
                .chain(ch2::residents(z.area))
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .chain(
                    az::field_hostiles(z.area)
                        .iter()
                        .chain(ch2::field_hostiles(z.area))
                        .chain(ch2::battlefield_foes(z.area))
                        .map(|h| actor(h.id, h.row, h.name, h.home, Role::Hostile)),
                )
                .collect();
            zone(z, actors)
        };
        let mhaura = Definition::new_with_spawn(
            Binding {
                scene: az::MHAURA_SCENE,
                area_ordinal: az::MHAURA_AREA,
                entity_slot: 6720 + u32::from(az::MHAURA_AREA),
                entity_source: 9,
                area_source: 92,
            },
            vec![],
            glam::Vec3::new(0., 4., 102.),
        )
        .unwrap();
        let r3 = || {
            let mut v = vec![mhaura.clone()];
            v.extend(
                az::ZONES
                    .into_iter()
                    .chain(az::CHAPTER_ONE_ZONES)
                    .map(populated),
            );
            v
        };
        let r4 = || {
            let mut v = r3();
            v.extend(ch2::ZONES.map(populated));
            v
        };
        assert!(!toau_chapter_two_markers(&r3(), true).unwrap());
        assert!(toau_chapter_two_markers(&r4(), true).unwrap());
        assert!(toau_chapter_two_markers(&r4(), false).is_err());
        // Some of the four, or one spawn-only, is refused.
        let mut some = r3();
        some.extend(ch2::ZONES[..3].iter().map(|z| populated(*z)));
        assert!(toau_chapter_two_markers(&some, true).is_err());
        let mut bare = r3();
        bare.extend(ch2::ZONES[..3].iter().map(|z| populated(*z)));
        bare.push(zone(ch2::ZONES[3], vec![]));
        assert!(toau_chapter_two_markers(&bare, true).is_err());
        // The four without the 28C zones are refused.
        let mut headless = vec![mhaura.clone()];
        headless.extend(az::ZONES.map(populated));
        headless.extend(ch2::ZONES.map(populated));
        assert!(toau_chapter_two_markers(&headless, true).is_err());
        // Jazaraat missing from Caedarva is refused.
        let mut no_foe = r4();
        let caedarva = no_foe
            .iter()
            .position(|p| p.binding().scene == ch2::CAEDARVA_MIRE.scene)
            .unwrap();
        no_foe[caedarva] = zone(
            ch2::CAEDARVA_MIRE,
            ch2::residents(ch2::CAEDARVA_MIRE.area)
                .iter()
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .collect(),
        );
        assert!(toau_chapter_two_markers(&no_foe, true).is_err());
    }
    #[test]
    fn toau_chapter_three_needs_chapter_two_arrapago_and_clear_speakers() {
        use world_core::{
            aht_urhgan_zones as az,
            area::{Actor, Binding, Definition, Role},
            toau_chapter_three as ch3, toau_chapter_two as ch2,
        };
        let zone = |z: az::Zone, actors: Vec<Actor>| {
            Definition::new_with_spawn(
                Binding {
                    scene: z.scene,
                    area_ordinal: z.area,
                    entity_slot: z.entity_slot(),
                    entity_source: z.entity_source,
                    area_source: 92,
                },
                actors,
                z.spawn,
            )
            .unwrap()
        };
        let actor = |id: u32, row: u32, name: &str, home: glam::Vec3, role: Role| Actor {
            id,
            source_row: row,
            name: name.into(),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        };
        let populated = |z: az::Zone| {
            let actors = az::WHITEGATE_RESIDENTS
                .iter()
                .filter(|_| z == az::AHT_URHGAN_WHITEGATE)
                .chain(az::chapter_one_residents(z.area))
                .chain(ch2::residents(z.area))
                .chain(ch3::residents(z.area))
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .chain(
                    az::field_hostiles(z.area)
                        .iter()
                        .chain(ch2::field_hostiles(z.area))
                        .chain(ch2::battlefield_foes(z.area))
                        .chain(ch3::field_hostiles(z.area))
                        .chain(ch3::battlefield_foes(z.area))
                        .map(|h| actor(h.id, h.row, h.name, h.home, Role::Hostile)),
                )
                .collect();
            zone(z, actors)
        };
        let mhaura = Definition::new_with_spawn(
            Binding {
                scene: az::MHAURA_SCENE,
                area_ordinal: az::MHAURA_AREA,
                entity_slot: 6720 + u32::from(az::MHAURA_AREA),
                entity_source: 9,
                area_source: 92,
            },
            vec![],
            glam::Vec3::new(0., 4., 102.),
        )
        .unwrap();
        let r5 = || {
            let mut v = vec![mhaura.clone()];
            v.extend(
                az::ZONES
                    .into_iter()
                    .chain(az::CHAPTER_ONE_ZONES)
                    .chain(ch2::ZONES)
                    .map(populated),
            );
            v
        };
        let r6 = || {
            let mut v = r5();
            v.extend(ch3::ZONES.map(populated));
            v
        };
        assert!(!toau_chapter_three_markers(&r5(), true).unwrap());
        assert!(toau_chapter_three_markers(&r6(), true).unwrap());
        assert!(toau_chapter_three_markers(&r6(), false).is_err());
        // Arrapago spawn-only, or without the crew, is refused.
        let mut bare = r5();
        bare.push(zone(ch3::ARRAPAGO_REEF, vec![]));
        assert!(toau_chapter_three_markers(&bare, true).is_err());
        let mut no_crew = r5();
        no_crew.push(zone(
            ch3::ARRAPAGO_REEF,
            ch3::residents(ch3::ARRAPAGO_REEF.area)
                .iter()
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .collect(),
        ));
        assert!(toau_chapter_three_markers(&no_crew, true).is_err());
        // Arrapago without the 28D zones is refused.
        let mut headless = vec![mhaura.clone()];
        headless.extend(
            az::ZONES
                .into_iter()
                .chain(az::CHAPTER_ONE_ZONES)
                .chain(ch3::ZONES)
                .map(populated),
        );
        assert!(toau_chapter_three_markers(&headless, true).is_err());
        // A population actor moved beside a 28E session speaker is refused
        // (its authored placement no longer matches).
        let mut crowded = r6();
        let wg = crowded
            .iter()
            .position(|p| p.binding().scene == az::AHT_URHGAN_WHITEGATE.scene)
            .unwrap();
        let mut actors = crowded[wg].actors().to_vec();
        actors[1].home = ch3::IMPERIAL_WHITEGATE.home + glam::Vec3::X;
        crowded[wg] = zone(az::AHT_URHGAN_WHITEGATE, actors);
        assert!(toau_chapter_three_markers(&crowded, true).is_err());
    }
    #[test]
    fn toau_chapter_four_needs_chapter_three_both_zones_and_clear_speakers() {
        use world_core::{
            aht_urhgan_zones as az,
            area::{Actor, Binding, Definition, Role},
            toau_chapter_four as ch4, toau_chapter_three as ch3, toau_chapter_two as ch2,
        };
        let zone = |z: az::Zone, actors: Vec<Actor>| {
            Definition::new_with_spawn(
                Binding {
                    scene: z.scene,
                    area_ordinal: z.area,
                    entity_slot: z.entity_slot(),
                    entity_source: z.entity_source,
                    area_source: 92,
                },
                actors,
                z.spawn,
            )
            .unwrap()
        };
        let actor = |id: u32, row: u32, name: &str, home: glam::Vec3, role: Role| Actor {
            id,
            source_row: row,
            name: name.into(),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        };
        let populated = |z: az::Zone| {
            let actors = az::WHITEGATE_RESIDENTS
                .iter()
                .filter(|_| z == az::AHT_URHGAN_WHITEGATE)
                .chain(az::chapter_one_residents(z.area))
                .chain(ch2::residents(z.area))
                .chain(ch3::residents(z.area))
                .chain(ch4::residents(z.area))
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .chain(
                    az::field_hostiles(z.area)
                        .iter()
                        .chain(ch2::field_hostiles(z.area))
                        .chain(ch2::battlefield_foes(z.area))
                        .chain(ch3::field_hostiles(z.area))
                        .chain(ch3::battlefield_foes(z.area))
                        .chain(ch4::field_hostiles(z.area))
                        .chain(ch4::battlefield_foes(z.area))
                        .map(|h| actor(h.id, h.row, h.name, h.home, Role::Hostile)),
                )
                .collect();
            zone(z, actors)
        };
        let mhaura = Definition::new_with_spawn(
            Binding {
                scene: az::MHAURA_SCENE,
                area_ordinal: az::MHAURA_AREA,
                entity_slot: 6720 + u32::from(az::MHAURA_AREA),
                entity_source: 9,
                area_source: 92,
            },
            vec![],
            glam::Vec3::new(0., 4., 102.),
        )
        .unwrap();
        let r6 = || {
            let mut v = vec![mhaura.clone()];
            v.extend(
                az::ZONES
                    .into_iter()
                    .chain(az::CHAPTER_ONE_ZONES)
                    .chain(ch2::ZONES)
                    .chain(ch3::ZONES)
                    .map(populated),
            );
            v
        };
        let r7 = || {
            let mut v = r6();
            v.extend(ch4::ZONES.map(populated));
            v
        };
        assert!(!toau_chapter_four_markers(&r6(), true).unwrap());
        assert!(toau_chapter_four_markers(&r7(), true).unwrap());
        assert!(toau_chapter_four_markers(&r7(), false).is_err());
        // The r6 shape is unchanged by the 28F code.
        assert!(toau_chapter_three_markers(&r6(), true).unwrap());
        // Either zone alone is refused.
        for z in ch4::ZONES {
            let mut one = r6();
            one.push(populated(z));
            assert!(toau_chapter_four_markers(&one, true).is_err(), "{}", z.name);
        }
        // Navukgo spawn-only, or without Khimaira, is refused.
        let mut bare = r6();
        bare.push(populated(ch4::MOUNT_ZHAYOLM));
        bare.push(zone(ch4::NAVUKGO_EXECUTION_CHAMBER, vec![]));
        assert!(toau_chapter_four_markers(&bare, true).is_err());
        let mut no_foe = r6();
        no_foe.push(populated(ch4::MOUNT_ZHAYOLM));
        no_foe.push(zone(
            ch4::NAVUKGO_EXECUTION_CHAMBER,
            ch4::NAVUKGO_RESIDENTS
                .iter()
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .collect(),
        ));
        assert!(toau_chapter_four_markers(&no_foe, true).is_err());
        // Both zones without Arrapago Reef are refused.
        let mut headless = vec![mhaura.clone()];
        headless.extend(
            az::ZONES
                .into_iter()
                .chain(az::CHAPTER_ONE_ZONES)
                .chain(ch2::ZONES)
                .chain(ch4::ZONES)
                .map(populated),
        );
        assert!(toau_chapter_four_markers(&headless, true).is_err());
        // A population actor moved beside the 28F session speaker is refused.
        let mut crowded = r7();
        let wg = crowded
            .iter()
            .position(|p| p.binding().scene == az::AHT_URHGAN_WHITEGATE.scene)
            .unwrap();
        let mut actors = crowded[wg].actors().to_vec();
        actors[1].home = ch4::WALAHRA_DOOR.home + glam::Vec3::X;
        crowded[wg] = zone(az::AHT_URHGAN_WHITEGATE, actors);
        assert!(toau_chapter_four_markers(&crowded, true).is_err());
    }
    #[test]
    fn toau_chapter_five_needs_chapter_four_all_three_zones_and_clear_devices() {
        use world_core::{
            aht_urhgan_zones as az,
            area::{Actor, Binding, Definition, Role},
            toau_chapter_five as ch5, toau_chapter_four as ch4, toau_chapter_three as ch3,
            toau_chapter_two as ch2,
        };
        let zone = |z: az::Zone, actors: Vec<Actor>| {
            Definition::new_with_spawn(
                Binding {
                    scene: z.scene,
                    area_ordinal: z.area,
                    entity_slot: z.entity_slot(),
                    entity_source: z.entity_source,
                    area_source: 92,
                },
                actors,
                z.spawn,
            )
            .unwrap()
        };
        let actor = |id: u32, row: u32, name: &str, home: glam::Vec3, role: Role| Actor {
            id,
            source_row: row,
            name: name.into(),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        };
        let populated = |z: az::Zone| {
            let actors = az::WHITEGATE_RESIDENTS
                .iter()
                .filter(|_| z == az::AHT_URHGAN_WHITEGATE)
                .chain(az::chapter_one_residents(z.area))
                .chain(ch2::residents(z.area))
                .chain(ch3::residents(z.area))
                .chain(ch4::residents(z.area))
                .chain(ch5::residents(z.area))
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .chain(
                    az::field_hostiles(z.area)
                        .iter()
                        .chain(ch2::field_hostiles(z.area))
                        .chain(ch2::battlefield_foes(z.area))
                        .chain(ch3::field_hostiles(z.area))
                        .chain(ch3::battlefield_foes(z.area))
                        .chain(ch4::field_hostiles(z.area))
                        .chain(ch4::battlefield_foes(z.area))
                        .chain(ch5::field_hostiles(z.area))
                        .chain(ch5::battlefield_foes(z.area))
                        .map(|h| actor(h.id, h.row, h.name, h.home, Role::Hostile)),
                )
                .collect();
            zone(z, actors)
        };
        let mhaura = Definition::new_with_spawn(
            Binding {
                scene: az::MHAURA_SCENE,
                area_ordinal: az::MHAURA_AREA,
                entity_slot: 6720 + u32::from(az::MHAURA_AREA),
                entity_source: 9,
                area_source: 92,
            },
            vec![],
            glam::Vec3::new(0., 4., 102.),
        )
        .unwrap();
        let r7 = || {
            let mut v = vec![mhaura.clone()];
            v.extend(
                az::ZONES
                    .into_iter()
                    .chain(az::CHAPTER_ONE_ZONES)
                    .chain(ch2::ZONES)
                    .chain(ch3::ZONES)
                    .chain(ch4::ZONES)
                    .map(populated),
            );
            v
        };
        let r8 = || {
            let mut v = r7();
            v.extend(ch5::ZONES.map(populated));
            v
        };
        assert!(!toau_chapter_five_markers(&r7(), true).unwrap());
        assert!(toau_chapter_five_markers(&r8(), true).unwrap());
        assert!(toau_chapter_five_markers(&r8(), false).is_err());
        // The r7 shape is unchanged by the 28G code.
        assert!(toau_chapter_four_markers(&r7(), true).unwrap());
        assert!(toau_chapter_four_markers(&r8(), true).unwrap());
        // A part of the three zones is refused.
        for z in ch5::ZONES {
            let mut one = r7();
            one.push(populated(z));
            assert!(toau_chapter_five_markers(&one, true).is_err(), "{}", z.name);
            let mut two = r7();
            two.extend(ch5::ZONES.into_iter().filter(|o| *o != z).map(populated));
            assert!(toau_chapter_five_markers(&two, true).is_err(), "{}", z.name);
        }
        // Periqia spawn-only, or Talacca without Gessho, is refused.
        let mut bare = r7();
        bare.push(populated(ch5::JADE_SEPULCHER));
        bare.push(zone(ch5::PERIQIA, vec![]));
        bare.push(populated(ch5::TALACCA_COVE));
        assert!(toau_chapter_five_markers(&bare, true).is_err());
        let mut no_foe = r7();
        no_foe.push(populated(ch5::JADE_SEPULCHER));
        no_foe.push(populated(ch5::PERIQIA));
        no_foe.push(zone(
            ch5::TALACCA_COVE,
            ch5::TALACCA_RESIDENTS
                .iter()
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .collect(),
        ));
        assert!(toau_chapter_five_markers(&no_foe, true).is_err());
        // All three without Mount Zhayolm and Navukgo are refused.
        let mut headless = vec![mhaura.clone()];
        headless.extend(
            az::ZONES
                .into_iter()
                .chain(az::CHAPTER_ONE_ZONES)
                .chain(ch2::ZONES)
                .chain(ch3::ZONES)
                .chain(ch5::ZONES)
                .map(populated),
        );
        assert!(toau_chapter_five_markers(&headless, true).is_err());
        // A Caedarva population actor moved beside the Runic Seal is refused
        // (by the exact population check, before the device clearance).
        let mut crowded = r8();
        let ca = crowded
            .iter()
            .position(|p| p.binding().scene == ch2::CAEDARVA_MIRE.scene)
            .unwrap();
        let mut actors = crowded[ca].actors().to_vec();
        actors[0].home = ch5::DEVICES[0].home + glam::Vec3::X;
        crowded[ca] = zone(ch2::CAEDARVA_MIRE, actors);
        assert!(toau_chapter_five_markers(&crowded, true).is_err());
    }
    #[test]
    fn toau_finale_needs_its_exact_policy_and_the_nyzul_isle_catalog() {
        let root = std::env::temp_dir().join(format!("ffxi-toau-finale-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        // Absent (the r9 shape): off, whatever else the catalog holds.
        assert!(!toau_finale_markers(&root, true).unwrap());
        assert!(!toau_finale_markers(&root, false).unwrap());
        let file = root.join(world_core::content_policies::TOAU_FINALE.name);
        std::fs::write(&file, world_core::content_policies::TOAU_FINALE.source).unwrap();
        assert!(toau_finale_markers(&root, true).unwrap());
        // Present without the 28H catalog: refused.
        assert!(toau_finale_markers(&root, false).is_err());
        // A changed policy file is refused.
        std::fs::write(&file, "FFXI_TOAU_FINALE_POLICY 2\n").unwrap();
        assert!(toau_finale_markers(&root, true).is_err());
        std::fs::remove_file(&file).unwrap();
        std::fs::remove_dir(&root).unwrap();
    }
    #[test]
    fn toau_chapter_six_needs_chapter_five_nyzul_isle_and_clear_session_actors() {
        use world_core::{
            aht_urhgan_zones as az,
            area::{Actor, Binding, Definition, Role},
            toau_chapter_five as ch5, toau_chapter_four as ch4, toau_chapter_six as ch6,
            toau_chapter_three as ch3, toau_chapter_two as ch2,
        };
        let zone = |z: az::Zone, actors: Vec<Actor>| {
            Definition::new_with_spawn(
                Binding {
                    scene: z.scene,
                    area_ordinal: z.area,
                    entity_slot: z.entity_slot(),
                    entity_source: z.entity_source,
                    area_source: 92,
                },
                actors,
                z.spawn,
            )
            .unwrap()
        };
        let actor = |id: u32, row: u32, name: &str, home: glam::Vec3, role: Role| Actor {
            id,
            source_row: row,
            name: name.into(),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        };
        let populated = |z: az::Zone| {
            let actors = az::WHITEGATE_RESIDENTS
                .iter()
                .filter(|_| z == az::AHT_URHGAN_WHITEGATE)
                .chain(az::chapter_one_residents(z.area))
                .chain(ch2::residents(z.area))
                .chain(ch3::residents(z.area))
                .chain(ch4::residents(z.area))
                .chain(ch5::residents(z.area))
                .chain(ch6::residents(z.area))
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .chain(
                    az::field_hostiles(z.area)
                        .iter()
                        .chain(ch2::field_hostiles(z.area))
                        .chain(ch2::battlefield_foes(z.area))
                        .chain(ch3::field_hostiles(z.area))
                        .chain(ch3::battlefield_foes(z.area))
                        .chain(ch4::field_hostiles(z.area))
                        .chain(ch4::battlefield_foes(z.area))
                        .chain(ch5::field_hostiles(z.area))
                        .chain(ch5::battlefield_foes(z.area))
                        .chain(ch6::field_hostiles(z.area))
                        .chain(ch6::battlefield_foes(z.area))
                        .map(|h| actor(h.id, h.row, h.name, h.home, Role::Hostile)),
                )
                .collect();
            zone(z, actors)
        };
        let mhaura = Definition::new_with_spawn(
            Binding {
                scene: az::MHAURA_SCENE,
                area_ordinal: az::MHAURA_AREA,
                entity_slot: 6720 + u32::from(az::MHAURA_AREA),
                entity_source: 9,
                area_source: 92,
            },
            vec![],
            glam::Vec3::new(0., 4., 102.),
        )
        .unwrap();
        let r8 = || {
            let mut v = vec![mhaura.clone()];
            v.extend(
                az::ZONES
                    .into_iter()
                    .chain(az::CHAPTER_ONE_ZONES)
                    .chain(ch2::ZONES)
                    .chain(ch3::ZONES)
                    .chain(ch4::ZONES)
                    .chain(ch5::ZONES)
                    .map(populated),
            );
            v
        };
        let r9 = || {
            let mut v = r8();
            v.extend(ch6::ZONES.map(populated));
            v
        };
        assert!(!toau_chapter_six_markers(&r8(), true).unwrap());
        assert!(toau_chapter_six_markers(&r9(), true).unwrap());
        assert!(toau_chapter_six_markers(&r9(), false).is_err());
        // The r8 shape is unchanged by the 28H code.
        assert!(toau_chapter_five_markers(&r8(), true).unwrap());
        assert!(toau_chapter_five_markers(&r9(), true).unwrap());
        // Nyzul Isle spawn-only, or without Alexander, is refused.
        let mut bare = r8();
        bare.push(zone(ch6::NYZUL_ISLE, vec![]));
        assert!(toau_chapter_six_markers(&bare, true).is_err());
        let mut no_alexander = r9();
        let last = no_alexander.len() - 1;
        let actors = no_alexander[last]
            .actors()
            .iter()
            .filter(|a| a.name != "Alexander")
            .cloned()
            .collect();
        no_alexander[last] = zone(ch6::NYZUL_ISLE, actors);
        assert!(toau_chapter_six_markers(&no_alexander, true).is_err());
        // Nyzul Isle without the 28G zones is refused.
        let mut headless = vec![mhaura.clone()];
        headless.extend(
            az::ZONES
                .into_iter()
                .chain(az::CHAPTER_ONE_ZONES)
                .chain(ch2::ZONES)
                .chain(ch3::ZONES)
                .chain(ch4::ZONES)
                .chain(ch6::ZONES)
                .map(populated),
        );
        assert!(toau_chapter_six_markers(&headless, true).is_err());
        // An Alzadaal population actor moved beside the Runic Portal is
        // refused (by the exact population check, before the clearance).
        let mut crowded = r9();
        let al = crowded
            .iter()
            .position(|p| p.binding().scene == ch2::ALZADAAL_UNDERSEA_RUINS.scene)
            .unwrap();
        let mut actors = crowded[al].actors().to_vec();
        actors[0].home = ch6::DEVICES[0].home + glam::Vec3::X;
        crowded[al] = zone(ch2::ALZADAAL_UNDERSEA_RUINS, actors);
        assert!(toau_chapter_six_markers(&crowded, true).is_err());
    }
    #[test]
    fn zilart_paradox_needs_its_exact_policy_the_pair_and_its_dependencies() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            promathia_zones as pz, zilart_paradox as zp,
            zilart_zones::Hostile,
        };
        let z = pz::EMPYREAL_PARADOX;
        let paradox = |foes: &[Hostile]| {
            let actors = foes
                .iter()
                .map(|f| Actor {
                    id: f.id,
                    source_row: f.row,
                    name: f.name.into(),
                    home: f.home,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                })
                .collect();
            Definition::new_with_spawn(
                Binding {
                    scene: z.scene,
                    area_ordinal: z.area,
                    entity_slot: z.entity_slot(),
                    entity_source: z.entity_source,
                    area_source: 93,
                },
                actors,
                z.spawn,
            )
            .unwrap()
        };
        let all = [pz::DAWN_FOES[0], zp::NIGH_FOES[0], zp::NIGH_FOES[1]];
        let r19 = vec![paradox(&pz::DAWN_FOES)];
        let r20 = vec![paradox(&all)];
        let root = std::env::temp_dir().join(format!("ffxi-zilart-paradox-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        // Neither the file nor the pair (r19 and every Zilart package): off.
        assert!(!zilart_paradox_markers(&root, &r19, true).unwrap());
        assert!(!zilart_paradox_markers(&root, &[], true).unwrap());
        assert!(!zilart_paradox_markers(&root, &[], false).unwrap());
        // 27Q's markers accept both Paradox shapes.
        assert!(pz::validate_paradox(&r19).unwrap() && pz::validate_paradox(&r20).unwrap());
        // The pair without the file is refused.
        assert!(zilart_paradox_markers(&root, &r20, true).is_err());
        let file = root.join(world_core::content_policies::ZILART_PARADOX.name);
        std::fs::write(&file, world_core::content_policies::ZILART_PARADOX.source).unwrap();
        // The file without the pair, or without its dependencies, is refused.
        assert!(zilart_paradox_markers(&root, &r19, true).is_err());
        assert!(zilart_paradox_markers(&root, &[], true).is_err());
        assert!(zilart_paradox_markers(&root, &r20, false).is_err());
        assert!(zilart_paradox_markers(&root, &r20, true).unwrap());
        // Exactly the pair beside Promathia, at their homes, once.
        let half = vec![paradox(&all[..2])];
        assert!(zilart_paradox_markers(&root, &half, true).is_err());
        let mut moved = all;
        moved[2].home.x += 4.;
        assert!(zilart_paradox_markers(&root, &[paradox(&moved)], true).is_err());
        let twice = vec![r20[0].clone(), r20[0].clone()];
        assert!(zilart_paradox_markers(&root, &twice, true).is_err());
        // A changed policy file is refused.
        std::fs::write(&file, "FFXI_ZILART_PARADOX_POLICY 2\n").unwrap();
        assert!(zilart_paradox_markers(&root, &r20, true).is_err());
        std::fs::remove_file(&file).unwrap();
        std::fs::remove_dir(&root).unwrap();
    }
    #[test]
    fn cop_paradox_needs_its_exact_policy_the_arena_and_the_dawn_policy() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            promathia_zones as pz,
        };
        let z = pz::EMPYREAL_PARADOX;
        let paradox = |actors: Vec<Actor>| {
            Definition::new_with_spawn(
                Binding {
                    scene: z.scene,
                    area_ordinal: z.area,
                    entity_slot: z.entity_slot(),
                    entity_source: z.entity_source,
                    area_source: 93,
                },
                actors,
                z.spawn,
            )
            .unwrap()
        };
        let promathia = |home: glam::Vec3| {
            let f = pz::DAWN_FOES[0];
            Actor {
                id: f.id,
                source_row: f.row,
                name: f.name.into(),
                home,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }
        };
        let root = std::env::temp_dir().join(format!("ffxi-cop-paradox-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let arena = vec![paradox(vec![promathia(pz::DAWN_FOES[0].home)])];
        // Neither the file nor the arena (the r18 shape): off.
        assert!(!cop_paradox_markers(&root, &[], true).unwrap());
        assert!(!cop_paradox_markers(&root, &[], false).unwrap());
        // The arena without the file is refused.
        assert!(cop_paradox_markers(&root, &arena, true).is_err());
        let file = root.join(world_core::content_policies::COP_PARADOX.name);
        std::fs::write(&file, world_core::content_policies::COP_PARADOX.source).unwrap();
        // The file without the arena, or without the Dawn policy, is refused.
        assert!(cop_paradox_markers(&root, &[], true).is_err());
        assert!(cop_paradox_markers(&root, &arena, false).is_err());
        assert!(cop_paradox_markers(&root, &arena, true).unwrap());
        // The arena must hold exactly Promathia, once.
        assert!(cop_paradox_markers(&root, &[paradox(vec![])], true).is_err());
        let moved = vec![paradox(vec![promathia(glam::Vec3::new(500., 0., 500.))])];
        assert!(cop_paradox_markers(&root, &moved, true).is_err());
        let twice = vec![arena[0].clone(), arena[0].clone()];
        assert!(cop_paradox_markers(&root, &twice, true).is_err());
        // A changed policy file is refused.
        std::fs::write(&file, "FFXI_COP_PARADOX_POLICY 2\n").unwrap();
        assert!(cop_paradox_markers(&root, &arena, true).is_err());
        std::fs::remove_file(&file).unwrap();
        std::fs::remove_dir(&root).unwrap();
    }
    #[test]
    fn cop_dawn_needs_its_exact_policy_chapter_eight_and_one_clear_ru_hmet() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            cop_missions::DAWN_ENTRANCE,
            promathia_zones as pz,
        };
        let z = pz::GARDEN_OF_RU_HMET;
        let actor = |id: u32, row: u32, name: &str, home: glam::Vec3, role| Actor {
            id,
            source_row: row,
            name: name.into(),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        };
        let ru_hmet = |extra: Vec<Actor>| {
            let mut v = pz::chapter_eight_residents(z.area)
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .collect::<Vec<_>>();
            v.extend(extra);
            Definition::new_with_spawn(
                Binding {
                    scene: z.scene,
                    area_ordinal: z.area,
                    entity_slot: 6720 + u32::from(z.area),
                    entity_source: z.entity_source,
                    area_source: 92,
                },
                v,
                z.spawn,
            )
            .unwrap()
        };
        let root = std::env::temp_dir().join(format!("ffxi-cop-dawn-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let zones = vec![ru_hmet(vec![])];
        // Absent (the r12 shape): off, whatever else the catalog holds.
        assert!(!cop_dawn_markers(&root, &zones, true).unwrap());
        assert!(!cop_dawn_markers(&root, &zones, false).unwrap());
        let file = root.join(world_core::content_policies::COP_DAWN.name);
        std::fs::write(&file, world_core::content_policies::COP_DAWN.source).unwrap();
        assert!(cop_dawn_markers(&root, &zones, true).unwrap());
        // Present without chapter 8, without Ru'Hmet, with Ru'Hmet twice or
        // crowded at the portal: refused.
        assert!(cop_dawn_markers(&root, &zones, false).is_err());
        assert!(cop_dawn_markers(&root, &[], true).is_err());
        assert!(cop_dawn_markers(&root, &[zones[0].clone(), zones[0].clone()], true).is_err());
        let crowded = ru_hmet(vec![actor(
            0x010231ed,
            487,
            "Cermet Portal",
            DAWN_ENTRANCE.home + glam::Vec3::X,
            Role::Interactable,
        )]);
        assert!(cop_dawn_markers(&root, &[crowded], true).is_err());
        // A changed policy file is refused.
        std::fs::write(&file, "FFXI_COP_DAWN_POLICY 2\n").unwrap();
        assert!(cop_dawn_markers(&root, &zones, true).is_err());
        std::fs::remove_file(&file).unwrap();
        std::fs::remove_dir(&root).unwrap();
    }
    #[test]
    fn cop_chapters_six_seven_need_the_three_paths_extended_zones_and_session_hosts() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            cop_missions as cm, promathia_zones as pz,
        };
        let bind = |scene, area: u16, source| Binding {
            scene,
            area_ordinal: area,
            entity_slot: 6720 + u32::from(area),
            entity_source: source,
            area_source: 92,
        };
        let actor = |id: u32, row: u32, name: &str, home: glam::Vec3, role| Actor {
            id,
            source_row: row,
            name: name.into(),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        };
        // Each zone's base population, optionally with its 27I extension.
        let population = |z: pz::Zone, extended: bool| {
            let mut v = pz::chapter_two_residents(z.area)
                .chain(pz::chapter_three_residents(z.area))
                .chain(pz::chapter_four_residents(z.area))
                .chain(pz::late_residents(z.area).filter(|_| extended))
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .collect::<Vec<_>>();
            for h in pz::field_hostiles(z.area)
                .iter()
                .chain(pz::battlefield_foes(z.area))
                .chain(pz::late_foes(z.area).iter().filter(|_| extended))
            {
                v.push(actor(h.id, h.row, h.name, h.home, Role::Hostile));
            }
            Definition::new_with_spawn(bind(z.scene, z.area, z.entity_source), v, z.spawn).unwrap()
        };
        let empty = |scene, area| {
            Definition::new_with_spawn(bind(scene, area, 91), vec![], glam::Vec3::ZERO).unwrap()
        };
        let zones = pz::LATE_ZONES.map(|z| population(z, true)).to_vec();
        let hosts = cm::CHAPTERS_SIX_SEVEN_SESSION_ACTORS
            .iter()
            .map(|a| empty(a.scene, a.area))
            .collect::<Vec<_>>();
        let full = [zones.clone(), hosts.clone()].concat();
        assert!(cop_chapters_six_seven_markers(&full, true).unwrap());
        assert!(
            !cop_chapters_six_seven_markers(&full, false).unwrap(),
            "without the three paths the line keeps its stop"
        );
        // The r10 shape: the base populations keep the 27H2 stop at 6-1.
        let r10 = [
            pz::LATE_ZONES.map(|z| population(z, false)).to_vec(),
            hosts.clone(),
        ]
        .concat();
        assert!(!cop_chapters_six_seven_markers(&r10, true).unwrap());
        // Only some extended zones refuses even with the capability off.
        for i in 0..3 {
            let mut mixed = full.clone();
            mixed[i] = population(pz::LATE_ZONES[i], false);
            assert!(cop_chapters_six_seven_markers(&mixed, true).is_err(), "{i}");
            assert!(
                cop_chapters_six_seven_markers(&mixed, false).is_err(),
                "{i}"
            );
        }
        // Without a session actor's host, or with one crowded, it is refused.
        for skip in 3..full.len() {
            let mut missing = full.clone();
            missing.remove(skip);
            assert!(
                cop_chapters_six_seven_markers(&missing, true).is_err(),
                "{skip}"
            );
        }
        let a = cm::CHAPTERS_SIX_SEVEN_SESSION_ACTORS[1];
        let mut crowded = zones;
        crowded.push(hosts[0].clone());
        crowded.push(
            Definition::new_with_spawn(
                bind(a.scene, a.area, 91),
                vec![actor(
                    0x01000001 | (u32::from(a.area) << 12),
                    1,
                    "Crowd",
                    a.home + glam::Vec3::X,
                    Role::Interactable,
                )],
                glam::Vec3::ZERO,
            )
            .unwrap(),
        );
        assert!(cop_chapters_six_seven_markers(&crowded, true).is_err());
    }
    #[test]
    fn cop_three_paths_need_louverance_their_zones_ways_in_and_session_hosts() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            cop_missions as cm, promathia_zones as pz,
        };
        let bind = |scene, area: u16, source| Binding {
            scene,
            area_ordinal: area,
            entity_slot: 6720 + u32::from(area),
            entity_source: source,
            area_source: 92,
        };
        let actor = |id: u32, row: u32, name: &str, home: glam::Vec3, role| Actor {
            id,
            source_row: row,
            name: name.into(),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        };
        let population = |z: pz::Zone| {
            let mut v = pz::ulmia_residents(z.area)
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .collect::<Vec<_>>();
            for h in pz::field_hostiles(z.area)
                .iter()
                .chain(pz::battlefield_foes(z.area))
            {
                v.push(actor(h.id, h.row, h.name, h.home, Role::Hostile));
            }
            Definition::new_with_spawn(bind(z.scene, z.area, z.entity_source), v, z.spawn).unwrap()
        };
        let empty = |scene, area| {
            Definition::new_with_spawn(bind(scene, area, 91), vec![], glam::Vec3::ZERO).unwrap()
        };
        let zones = pz::ULMIA_ZONES.map(population).to_vec();
        let ways = vec![
            empty(pz::XARCABARD_SCENE, pz::XARCABARD_AREA),
            empty(pz::ATTOHWA_CHASM.scene, pz::ATTOHWA_CHASM.area),
        ];
        // Each session actor's host, once (Pso'Xja's stands for itself).
        let hosts = cm::THREE_PATHS_SESSION_ACTORS
            .iter()
            .map(|a| empty(a.scene, a.area))
            .collect::<Vec<_>>();
        let full = [zones.clone(), ways.clone(), hosts.clone()].concat();
        assert!(cop_three_paths_markers(&full, true).unwrap());
        assert!(
            !cop_three_paths_markers(&full, false).unwrap(),
            "without Louverance's path the line keeps its stop"
        );
        // The r8 shape: no Ulmia zone keeps the 27H stop at 5-3.
        let r8 = [ways.clone(), hosts.clone()].concat();
        assert!(!cop_three_paths_markers(&r8, true).unwrap());
        // Only some of the zones refuses even with the capability off.
        for skip in 0..3 {
            let mut partial = full.clone();
            partial.remove(skip);
            assert!(cop_three_paths_markers(&partial, true).is_err(), "{skip}");
            assert!(cop_three_paths_markers(&partial, false).is_err(), "{skip}");
        }
        // Without a way in, or a session actor's host, it is refused.
        for skip in 3..full.len() {
            let mut missing = full.clone();
            missing.remove(skip);
            assert!(cop_three_paths_markers(&missing, true).is_err(), "{skip}");
        }
        // A population actor crowding a session actor is refused.
        let a = cm::THREE_PATHS_SESSION_ACTORS[0];
        let mut crowded = [zones, ways].concat();
        crowded.push(
            Definition::new_with_spawn(
                bind(a.scene, a.area, 91),
                vec![actor(
                    0x01000001 | (u32::from(a.area) << 12),
                    1,
                    "Crowd",
                    a.home + glam::Vec3::X,
                    Role::Interactable,
                )],
                glam::Vec3::ZERO,
            )
            .unwrap(),
        );
        crowded.extend(hosts[1..].iter().cloned());
        assert!(cop_three_paths_markers(&crowded, true).is_err());
    }
    #[test]
    fn cop_chapter_five_needs_chapter_four_its_zones_and_the_psoxja_door() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            cop_missions as cm, promathia_zones as pz,
        };
        let bind = |scene, area: u16, source| Binding {
            scene,
            area_ordinal: area,
            entity_slot: 6720 + u32::from(area),
            entity_source: source,
            area_source: 92,
        };
        let actor = |id: u32, row: u32, name: &str, home: glam::Vec3, role| Actor {
            id,
            source_row: row,
            name: name.into(),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        };
        let population = |z: pz::Zone| {
            let mut v = pz::chapter_five_residents(z.area)
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .collect::<Vec<_>>();
            for h in pz::field_hostiles(z.area)
                .iter()
                .chain(pz::battlefield_foes(z.area))
            {
                v.push(actor(h.id, h.row, h.name, h.home, Role::Hostile));
            }
            Definition::new_with_spawn(bind(z.scene, z.area, z.entity_source), v, z.spawn).unwrap()
        };
        let door = cm::STONE_DOOR;
        let psoxja = |actors| {
            Definition::new_with_spawn(bind(door.scene, door.area, 91), actors, glam::Vec3::ZERO)
                .unwrap()
        };
        let zones = pz::CHAPTER_FIVE_ZONES.map(population).to_vec();
        let full = [zones.clone(), vec![psoxja(vec![])]].concat();
        assert!(cop_chapter_five_markers(&full, true).unwrap());
        assert!(
            !cop_chapter_five_markers(&full, false).unwrap(),
            "without chapter 4 the line keeps its stop"
        );
        // The r6 shape: no chapter 5 zone keeps the 27F stop at 5-1.
        assert!(!cop_chapter_five_markers(&[psoxja(vec![])], true).unwrap());
        // Only one of the zones refuses even with the capability off.
        for skip in 0..2 {
            let mut partial = full.clone();
            partial.remove(skip);
            assert!(cop_chapter_five_markers(&partial, true).is_err(), "{skip}");
            assert!(cop_chapter_five_markers(&partial, false).is_err(), "{skip}");
        }
        // A missing Pso'Xja, or one whose population crowds the door, is
        // refused.
        assert!(cop_chapter_five_markers(&zones, true).is_err());
        let crowded = [
            zones.clone(),
            vec![psoxja(vec![actor(
                0x01009071,
                113,
                "Labyrinth Lizard",
                door.home + glam::Vec3::X,
                Role::Hostile,
            )])],
        ]
        .concat();
        assert!(cop_chapter_five_markers(&crowded, true).is_err());
    }
    #[test]
    fn cop_chapter_four_needs_chapter_three_its_zones_ouryu_and_the_session_areas() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            cop_missions as cm, promathia_zones as pz,
        };
        let bind = |scene, area: u16, source| Binding {
            scene,
            area_ordinal: area,
            entity_slot: 6720 + u32::from(area),
            entity_source: source,
            area_source: 92,
        };
        let actor = |id: u32, row: u32, name: &str, home: glam::Vec3, role| Actor {
            id,
            source_row: row,
            name: name.into(),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        };
        let population = |z: pz::Zone, foes: &[world_core::zilart_zones::Hostile]| {
            let mut v = pz::chapter_four_residents(z.area)
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .collect::<Vec<_>>();
            for h in pz::field_hostiles(z.area).iter().chain(foes) {
                v.push(actor(h.id, h.row, h.name, h.home, Role::Hostile));
            }
            Definition::new_with_spawn(bind(z.scene, z.area, z.entity_source), v, z.spawn).unwrap()
        };
        let host = |a: &cm::SessionActor, actors| {
            Definition::new_with_spawn(bind(a.scene, a.area, 91), actors, glam::Vec3::ZERO).unwrap()
        };
        let mut zones = pz::CHAPTER_FOUR_ZONES
            .map(|z| population(z, pz::battlefield_foes(z.area)))
            .to_vec();
        zones.push(population(pz::MONARCH_LINN, &pz::LINN_WITH_OURYU));
        let hosts = cm::CHAPTER_FOUR_SESSION_ACTORS
            .iter()
            .map(|a| host(a, vec![]))
            .collect::<Vec<_>>();
        let full = [zones.clone(), hosts.clone()].concat();
        assert!(cop_chapter_four_markers(&full, true).unwrap());
        assert!(
            !cop_chapter_four_markers(&full, false).unwrap(),
            "without chapter 3 the line keeps its stop"
        );
        // The r5 shape: no chapter 4 zone and the Mammets alone keeps the
        // 27E stop at 4-1.
        let r5 = [
            vec![population(pz::MONARCH_LINN, &pz::LINN_FOES)],
            hosts.clone(),
        ]
        .concat();
        assert!(!cop_chapter_four_markers(&r5, true).unwrap());
        // Only some of the zones, or the zones without Ouryu, refuse even
        // with the capability off.
        for skip in 0..3 {
            let mut partial = full.clone();
            partial.remove(skip);
            assert!(cop_chapter_four_markers(&partial, true).is_err(), "{skip}");
            assert!(cop_chapter_four_markers(&partial, false).is_err(), "{skip}");
        }
        let mut mammets_only = full.clone();
        mammets_only[2] = population(pz::MONARCH_LINN, &pz::LINN_FOES);
        assert!(cop_chapter_four_markers(&mammets_only, true).is_err());
        // A missing session area, or one whose population crowds the actor,
        // is refused.
        for i in 0..hosts.len() {
            let mut missing = full.clone();
            missing.remove(3 + i);
            assert!(cop_chapter_four_markers(&missing, true).is_err(), "{i}");
        }
        let mut crowded = full.clone();
        let a = cm::WALNUT_DOOR;
        crowded[3] = host(
            &a,
            vec![actor(
                0x0101a00a,
                9,
                "Justinius",
                a.home + glam::Vec3::X,
                Role::Interactable,
            )],
        );
        assert!(cop_chapter_four_markers(&crowded, true).is_err());
    }
    #[test]
    fn cop_chapter_three_needs_chapter_two_its_zones_and_the_speaker_areas() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            cop_missions as cm, promathia_zones as pz,
        };
        let bind = |scene, area: u16, source| Binding {
            scene,
            area_ordinal: area,
            entity_slot: 6720 + u32::from(area),
            entity_source: source,
            area_source: 92,
        };
        let actor = |id: u32, row: u32, name: &str, home: glam::Vec3, role| Actor {
            id,
            source_row: row,
            name: name.into(),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        };
        let population = |z: pz::Zone| {
            let mut v = pz::chapter_three_residents(z.area)
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .collect::<Vec<_>>();
            for h in pz::field_hostiles(z.area)
                .iter()
                .chain(pz::battlefield_foes(z.area))
            {
                v.push(actor(h.id, h.row, h.name, h.home, Role::Hostile));
            }
            Definition::new_with_spawn(bind(z.scene, z.area, z.entity_source), v, z.spawn).unwrap()
        };
        let host = |a: &cm::SessionActor, actors| {
            Definition::new_with_spawn(bind(a.scene, a.area, 91), actors, glam::Vec3::ZERO).unwrap()
        };
        let zones = pz::CHAPTER_THREE_ZONES.map(population).to_vec();
        let mut hosts = Vec::new();
        for a in cm::CHAPTER_THREE_SPEAKERS.iter().chain([&cm::MAW_ENTRANCE]) {
            hosts.push(host(a, vec![]));
        }
        let full = [zones.clone(), hosts.clone()].concat();
        assert!(cop_chapter_three_markers(&full, true).unwrap());
        assert!(
            !cop_chapter_three_markers(&full, false).unwrap(),
            "without chapter 2 the line keeps its stop"
        );
        // The r4 shape: no chapter 3 zone keeps the 27D stop at 3-1.
        assert!(!cop_chapter_three_markers(&hosts, true).unwrap());
        // Only some zones refuse, even with the capability off.
        for skip in 0..4 {
            let mut partial = full.clone();
            partial.remove(skip);
            assert!(cop_chapter_three_markers(&partial, true).is_err(), "{skip}");
            assert!(
                cop_chapter_three_markers(&partial, false).is_err(),
                "{skip}"
            );
        }
        // A missing speaker area, or one whose population crowds the speaker,
        // is refused.
        for i in 0..hosts.len() {
            let mut missing = full.clone();
            missing.remove(4 + i);
            assert!(cop_chapter_three_markers(&missing, true).is_err(), "{i}");
        }
        let mut crowded = full.clone();
        let a = cm::CID;
        crowded[4] = host(
            &a,
            vec![actor(
                0x010ed028,
                40,
                "Grohm",
                a.home + glam::Vec3::X,
                Role::Interactable,
            )],
        );
        assert!(cop_chapter_three_markers(&crowded, true).is_err());
        // A Shrouded Maw without Diabolos is refused.
        let mut bare = full;
        let z = pz::SHROUDED_MAW;
        bare[3] =
            Definition::new_with_spawn(bind(z.scene, z.area, z.entity_source), vec![], z.spawn)
                .unwrap();
        assert!(cop_chapter_three_markers(&bare, true).is_err());
    }
    #[test]
    fn cop_chapter_two_needs_the_spires_and_all_four_zones_with_exact_populations() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            promathia_zones as pz,
        };
        let area = |z: pz::Zone, actors: Vec<Actor>| {
            Definition::new_with_spawn(
                Binding {
                    scene: z.scene,
                    area_ordinal: z.area,
                    entity_slot: z.entity_slot(),
                    entity_source: z.entity_source,
                    area_source: 92,
                },
                actors,
                z.spawn,
            )
            .unwrap()
        };
        let actor = |id: u32, row: u32, name: &str, home: glam::Vec3, role| Actor {
            id,
            source_row: row,
            name: name.into(),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        };
        let population = |z: pz::Zone| {
            let mut v = pz::chapter_two_residents(z.area)
                .map(|r| actor(r.id, r.row, r.name, r.home, Role::Interactable))
                .collect::<Vec<_>>();
            for h in pz::field_hostiles(z.area)
                .iter()
                .chain(pz::battlefield_foes(z.area))
            {
                v.push(actor(h.id, h.row, h.name, h.home, Role::Hostile));
            }
            area(z, v)
        };
        let full = pz::CHAPTER_TWO_ZONES.map(population).to_vec();
        assert!(cop_chapter_two_markers(&full, true).unwrap());
        assert!(
            !cop_chapter_two_markers(&full, false).unwrap(),
            "without the Spires (or the policy) the line keeps its stop"
        );
        // The r3 shape: no chapter 2 zone keeps the 27C stop at 2-3.
        assert!(!cop_chapter_two_markers(&[], true).unwrap());
        // Only some zones, a spawn-only Monarch Linn or an extra actor refuse,
        // even with the capability off.
        for skip in 0..4 {
            let mut partial = full.clone();
            partial.remove(skip);
            assert!(cop_chapter_two_markers(&partial, true).is_err(), "{skip}");
            assert!(cop_chapter_two_markers(&partial, false).is_err(), "{skip}");
        }
        let mut bare = full.clone();
        bare[3] = area(pz::MONARCH_LINN, vec![]);
        assert!(cop_chapter_two_markers(&bare, true).is_err());
        let mut extra = full;
        let z = pz::MISAREAUX_COAST;
        let mut actors = extra[0].actors().to_vec();
        actors.push(actor(
            0x0101914c,
            325,
            "Prishe",
            z.spawn + glam::Vec3::X * 4.,
            Role::Interactable,
        ));
        extra[0] = area(z, actors);
        assert!(cop_chapter_two_markers(&extra, true).is_err());
    }
    #[test]
    fn cop_requires_zilart_the_safehold_residents_and_both_jeuno_speaker_areas() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            cop_missions as cm, promathia_zones as pz,
        };
        let root = temporary("cop");
        assert!(!cop_markers(&root, &[], true).unwrap(), "absent: off");
        std::fs::write(root.join(policy::COP.name), policy::COP.source).unwrap();
        let area = |scene: u64, ordinal: u16, slot: u32, source: u64, actors: Vec<Actor>, spawn| {
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: ordinal,
                    entity_slot: slot,
                    entity_source: source,
                    area_source: 92,
                },
                actors,
                spawn,
            )
            .unwrap()
        };
        let z = pz::TAVNAZIAN_SAFEHOLD;
        let residents = pz::SAFEHOLD_RESIDENTS
            .map(|r| Actor {
                id: r.id,
                source_row: r.row,
                name: r.name.into(),
                home: r.home,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            })
            .to_vec();
        let safehold = |actors| {
            area(
                z.scene,
                z.area,
                z.entity_slot(),
                z.entity_source,
                actors,
                z.spawn,
            )
        };
        let jeuno = area(
            cm::UPPER_JEUNO_SCENE,
            244,
            6964,
            91,
            vec![],
            glam::Vec3::new(-100., 0., 180.),
        );
        let rulude = area(cm::RULUDE_SCENE, 243, 6963, 91, vec![], glam::Vec3::ZERO);
        let full = vec![safehold(residents.clone()), jeuno.clone(), rulude.clone()];
        assert!(cop_markers(&root, &full, true).unwrap());
        // Without Zilart, the 27A spawn-only Safehold, or a missing Jeuno area: refused.
        assert!(cop_markers(&root, &full, false).is_err());
        assert!(cop_markers(
            &root,
            &[safehold(vec![]), jeuno.clone(), rulude.clone()],
            true
        )
        .is_err());
        assert!(cop_markers(&root, &full[..2], true).is_err());
        assert!(
            cop_markers(&root, &[], true).is_err(),
            "84-area catalog refuses a copied marker"
        );
        // A population actor crowding Monberaux's place refuses.
        let crowded = area(
            cm::UPPER_JEUNO_SCENE,
            244,
            6964,
            91,
            vec![Actor {
                id: 0x010f404a,
                source_row: 74,
                name: "Coumuna".into(),
                home: cm::MONBERAUX.home + glam::Vec3::X,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
            glam::Vec3::new(-100., 0., 180.),
        );
        assert!(cop_markers(&root, &[safehold(residents), crowded, rulude], true).is_err());
        std::fs::write(root.join(policy::COP.name), b"changed").unwrap();
        assert!(cop_markers(&root, &full, true).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}

/// A smaller first build: a requirement in a pending area counts as present,
/// one neither built nor pending is refused, and without pending areas the
/// checks decide as before.
#[cfg(test)]
mod pending_tests {
    use crate::pending_areas::{Pending, HEADER};
    use world_core::area::{Actor, Binding, Definition as Area};

    fn pending(ordinals: &[u16]) -> Pending {
        let text = ordinals.iter().fold(format!("{HEADER}\n"), |text, o| {
            text + format!("Area {o}\t{o}\n").as_str()
        });
        Pending::parse(text.as_bytes()).unwrap()
    }
    fn regional_area(region: &world_core::regional_content::Region) -> Area {
        let actors = world_core::regional_content::actors(region.ordinal)
            .unwrap()
            .into_iter()
            .map(|a| Actor {
                id: a.id,
                source_row: a.row,
                name: a.name.clone(),
                home: glam::Vec3::new(a.offset[0], 0., a.offset[1]),
                radius: 0.3,
                height: 1.8,
                role: a.role,
            })
            .collect();
        Area::new_with_spawn(
            Binding {
                scene: world_core::landscapes::VERIFIED
                    .iter()
                    .find(|l| l.area == region.ordinal)
                    .unwrap()
                    .scene,
                area_ordinal: region.ordinal,
                entity_slot: region.entity_slot,
                entity_source: region.entity_source,
                area_source: region.area_source,
            },
            actors,
            glam::Vec3::ZERO,
        )
        .unwrap()
    }

    #[test]
    fn regional_content_with_pending_areas() {
        use world_core::regional_content::{regions, validate_catalog, ORDINALS};
        let regions = regions().unwrap();
        let areas = regions[..4]
            .iter()
            .map(|r| regional_area(r))
            .collect::<Vec<_>>();
        let built = areas
            .iter()
            .map(|a| a.binding().area_ordinal)
            .collect::<Vec<_>>();
        let rest = regions[4..].iter().map(|r| r.ordinal).collect::<Vec<_>>();
        let check = || validate_catalog(&areas);
        // Unchanged without pending areas: a partial pack is refused.
        assert!(Pending::default()
            .require("Regional", &ORDINALS, &built, true, check)
            .is_err());
        // The rest pending: present.
        let mut p = pending(&rest);
        assert_eq!(
            p.require("Regional", &ORDINALS, &built, true, check),
            Ok(true)
        );
        assert_eq!(p.notes().len(), 1);
        // One of the rest neither built nor pending: refused.
        let mut p = pending(&rest[1..]);
        assert!(p
            .require("Regional", &ORDINALS, &built, true, check)
            .is_err());
        // Every area built, nothing pending: the check decides (and passes).
        let all = regions.iter().map(|r| regional_area(r)).collect::<Vec<_>>();
        assert_eq!(validate_catalog(&all), Ok(true));
    }

    #[test]
    fn clouds_kazham_and_royal_with_pending_areas() {
        let clouds = world_core::limit_break::clouds::recipients()
            .unwrap()
            .iter()
            .map(|r| r.ordinal)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        let kazham = world_core::kazham::acquisition_areas();
        let royal = world_core::nation_mission::royal::AREAS.to_vec();
        for (what, required) in [("Clouds", clouds), ("Kazham", kazham), ("Royal", royal)] {
            // Some built (their check would refuse the partial pack), the
            // rest pending: present.
            let (built, rest) = required.split_at(1);
            let mut p = pending(rest);
            assert_eq!(
                p.require(what, &required, built, true, || Err("partial".into())),
                Ok(true),
                "{what}"
            );
            // A required area neither built nor pending: refused.
            let mut p = pending(&rest[1..]);
            assert!(p
                .require(what, &required, built, true, || Ok(true))
                .is_err());
            // Nothing pending: the check decides as before.
            assert!(Pending::default()
                .require(what, &required, built, true, || Err::<bool, _>(
                    "partial".into()
                ))
                .is_err());
        }
        // The real checks without pending areas, on an empty catalog: Clouds
        // and Royal are absent, Kazham is refused.
        assert_eq!(
            world_core::limit_break::clouds::available_in(&[]),
            Ok(false)
        );
        assert_eq!(
            world_core::nation_mission::royal::available_in(&[]),
            Ok(false)
        );
        assert!(world_core::kazham::validate_acquisition(&[]).is_err());
    }

    #[test]
    fn the_required_areas_are_verified_landscapes() {
        // Each named area is one a pending row can name.
        for ordinal in world_core::kazham::acquisition_areas()
            .into_iter()
            .chain(world_core::nation_mission::royal::AREAS)
            .chain(world_core::regional_content::ORDINALS)
        {
            assert!(
                world_core::landscapes::VERIFIED
                    .iter()
                    .any(|l| l.area == ordinal),
                "{ordinal}"
            );
        }
    }
}

/// The builder's starter set against the engine: the rows it leaves out are
/// a `world.pending` the engine reads, and every area a rule pack names is
/// built or pending, so the starter build's packs are those of the full
/// build. Reads the recipe (no game data).
#[cfg(test)]
mod starter_recipe_tests {
    use crate::pending_areas::{Pending, HEADER};
    use std::path::Path;

    #[test]
    fn the_starter_set_keeps_every_named_requirement_built_or_pending() {
        let recipe = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/game-recipe");
        let text = |path: &Path| std::fs::read_to_string(path).unwrap();
        let starter = text(&recipe.join("starter.areas"))
            .lines()
            .map(str::trim)
            .filter(|l| l.ends_with(".area"))
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let ordinal = |area: &str| -> u16 {
            text(&recipe.join("world").join(format!("{area}-plan")))
                .lines()
                .find_map(|l| l.strip_prefix("ordinal "))
                .unwrap()
                .parse()
                .unwrap()
        };
        let catalog = text(&recipe.join("world/world.areas"));
        let mut lines = catalog.lines();
        assert_eq!(lines.next(), Some("FFXI_AREAS_V1"));
        let (mut built, mut pending) = (Vec::new(), format!("{HEADER}\n"));
        for row in lines.filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let fields = row.split('\t').collect::<Vec<_>>();
            let o = ordinal(fields[2]);
            if starter.iter().any(|s| s == fields[2]) {
                let scene = world_core::landscapes::VERIFIED
                    .iter()
                    .find(|l| l.area == o)
                    .unwrap()
                    .scene;
                built.push((fields[0].to_owned(), o, scene));
            } else {
                pending += &format!("{}\t{o}\n", fields[0]);
            }
        }
        assert_eq!(built.len(), starter.len(), "every starter area is a row");
        // What world:areas writes (one name<TAB>ordinal row per row left out).
        let pending = Pending::parse(pending.as_bytes()).unwrap();
        pending.disjoint_from(&built).unwrap();
        assert!(!pending.is_empty());
        let built_ordinals = built.iter().map(|b| b.1).collect::<Vec<_>>();
        let present = |o: &u16| built_ordinals.contains(o) || pending.ordinal(*o).is_some();
        let clouds = world_core::limit_break::clouds::recipients()
            .unwrap()
            .iter()
            .map(|r| r.ordinal)
            .collect::<Vec<_>>();
        for (what, required) in [
            ("regional", world_core::regional_content::ORDINALS.to_vec()),
            ("Clouds", clouds),
            ("Kazham", world_core::kazham::acquisition_areas()),
            ("Royal", world_core::nation_mission::royal::AREAS.to_vec()),
        ] {
            let missing = required.iter().filter(|o| !present(o)).collect::<Vec<_>>();
            assert!(missing.is_empty(), "{what}: {missing:?}");
        }
        // Each nation's start zone is built: a new character starts there.
        for campaign in world_core::campaign::Campaign::ALL {
            let start = campaign.start();
            assert!(built.iter().any(|b| b.2 == start.scene), "{}", start.zone);
        }
    }
}
