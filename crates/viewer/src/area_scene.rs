//! Explicit cached-area inputs and authored book presentation. Retail object
//! art/model binding is unfinished; this prop never masquerades as a decoded model.
use engine::{
    mesh::MeshData,
    surface::{AlphaMode, MeshSurface, RgbaImage, SurfaceVertex},
};
use glam::{Mat4, Vec3};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paths {
    /// Policy provenance is the catalog's directory, independent of reused
    /// absolute bundle/population paths in an additive working catalog.
    pub catalog_root: Option<String>,
    pub clouds_available: bool,
    pub control_available: bool,
    pub ambient_available: bool,
    pub royal_available: bool,
    pub special_available: bool,
    pub stars_available: bool,
    pub puppetmaster_trial_source_available: bool,
    pub puppetmaster_trial_runtime_available: bool,
    pub puppetmaster_stringing_available: bool,
    pub puppetmaster_auxiliary_available: bool,
    pub puppetmaster_gear_effects_available: bool,
    pub bard_available: bool,
    pub bard_tempo_available: bool,
    pub bard_hostile_available: bool,
    pub bard_enfeebling_available: bool,
    pub bard_sleep_available: bool,
    pub bard_horde_available: bool,
    pub bard_elegy_available: bool,
    pub ninja_available: bool,
    pub blue_available: bool,
    pub corsair_available: bool,
    pub dancer_available: bool,
    pub scholar_available: bool,
    pub zilart_available: bool,
    pub cop_available: bool,
    /// The catalog also carries the three Spires (27C).
    pub cop_spires: bool,
    /// The catalog also carries the chapter 2 zones (27D).
    pub cop_chapter_two: bool,
    /// The catalog also carries the chapter 3 zones (27E).
    pub cop_chapter_three: bool,
    /// The catalog also carries the chapter 4 zones and Ouryu (27F).
    pub cop_chapter_four: bool,
    /// The catalog also carries Promyvion - Vahzl and its Spire (27G).
    pub cop_chapter_five: bool,
    /// The catalog also carries Louverance's path of 5-3 (27H).
    pub cop_louverance: bool,
    /// The catalog also carries Tenzen's and Ulmia's paths of 5-3 (27H2).
    pub cop_three_paths: bool,
    /// The catalog also carries Chains of Promathia chapters 6 and 7 (27I).
    pub cop_chapters_six_seven: bool,
    /// The catalog also carries Chains of Promathia chapter 8 (27J).
    pub cop_chapter_eight: bool,
    /// The catalog also carries the exact 8-4 Dawn policy (27K).
    pub cop_dawn: bool,
    /// The catalog also carries Bibiki Bay, so 7-4 also needs Dalham (27L).
    pub cop_bibiki: bool,
    /// The catalog also carries the exact chapter 8 teleport policy (27N).
    pub cop_teleports: bool,
    /// The catalog also carries Pso'Xja's extended shape, so 5-1 is fought
    /// against Nunyunuwi (27O).
    pub cop_psoxja: bool,
    /// The catalog also carries Empyreal Paradox and the exact
    /// `cop-paradox.rules` policy, so 8-4 Dawn is fought there (27Q).
    pub cop_paradox: bool,
    /// The catalog also carries the exact `zilart-paradox.rules` policy and
    /// Empyreal Paradox stages Kam'lanaut and Eald'narche, so Zilart's
    /// Apocalypse Nigh is fought there (27R).
    pub zilart_paradox: bool,
    /// The catalog also carries the exact `toau.rules` policy with Aht Urhgan
    /// Whitegate, Al Zahbi and Mhaura, so the Mhaura ferry runs (28A).
    pub toau_available: bool,
    /// The `toau.rules` catalog's Aht Urhgan Whitegate also holds its mission
    /// residents, so the Treasures of Aht Urhgan missions run (28B).
    pub toau_missions: bool,
    /// The mission catalog also carries Wajaom Woodlands and Bhaflau
    /// Thickets, so the Runic Portals run and the line reaches Undersea
    /// Scouting (28C).
    pub toau_chapter_one: bool,
    /// The 28C catalog also carries Nashmau, Caedarva Mire, Aydeewa
    /// Subterrane and the Alzadaal Undersea Ruins, so the Silver Sea ferry
    /// and the Undersea Scouting route run and the line reaches The Black
    /// Coffin (28D).
    pub toau_chapter_two: bool,
    /// The 28D catalog also carries Arrapago Reef, so The Black Coffin is
    /// fought at the Cutter and the line reaches Shield of Diplomacy (28E).
    pub toau_chapter_three: bool,
    /// The 28E catalog also carries Mount Zhayolm and the Navukgo Execution
    /// Chamber, so Shield of Diplomacy is fought at the Decorative Bronze
    /// Gate and the line reaches Puppet in Peril (28F).
    pub toau_chapter_four: bool,
    /// The 28F catalog also carries the Jade Sepulcher, Periqia and Talacca
    /// Cove, so missions 29 to 37 are played and the line reaches Stirrings
    /// of War (28G).
    pub toau_chapter_five: bool,
    /// The 28G catalog also carries Nyzul Isle, so missions 38 to 44 are
    /// played and the line reaches Ragnarok (28H).
    pub toau_chapter_six: bool,
    /// The 28H catalog also carries the exact `toau-finale.rules` policy, so
    /// missions 45 to 48 are played and the line completes (28I).
    pub toau_finale: bool,
    pub puppetmaster_complete_candidate: bool,
    pub puppetmaster_appearances: Option<String>,
    pub maat_transport_available: bool,
    pub item_use_available: bool,
    pub rank_seven_available: bool,
    pub absorption_available: bool,
    pub attributes_available: bool,
    pub physical_available: bool,
    pub progression_gear_available: bool,
    pub combat_families_available: bool,
    pub defenses_available: bool,
    pub ranged_available: bool,
    pub additional_available: bool,
    pub field_magic_available: bool,
    pub medicine_available: bool,
    pub remedies_available: bool,
    pub kazham_available: bool,
    pub fountain_available: bool,
    pub lightbringer_available: bool,
    pub rank_ten_available: bool,
    pub bundle: String,
    pub population: String,
    pub objective: Option<String>,
    pub presentation: String,
    pub loot: Option<String>,
    pub shop: Option<String>,
    pub creatures: Option<String>,
    /// The catalog's areas not built yet (`world.pending`; empty without it).
    pub pending: std::sync::Arc<crate::pending_areas::Pending>,
}
impl Paths {
    pub fn parse(args: Vec<String>) -> Result<Self, String> {
        if !matches!(args.len(), 4..=7)
            || args
                .iter()
                .any(|s| s.is_empty() || s.len() > 4096 || s.chars().any(char::is_control))
        {
            return Err(
                "Area needs <bundle> <population> <objective or -> <presentation> [<loot> [<shop> [<creatures>]]]."
                    .into(),
            );
        }
        let mut args = args.into_iter();
        Ok(Self {
            catalog_root: None,
            clouds_available: false,
            control_available: false,
            ambient_available: false,
            royal_available: false,
            special_available: false,
            stars_available: false,
            puppetmaster_trial_source_available: false,
            puppetmaster_trial_runtime_available: false,
            puppetmaster_stringing_available: false,
            puppetmaster_auxiliary_available: false,
            puppetmaster_gear_effects_available: false,
            bard_available: false,
            bard_tempo_available: false,
            bard_hostile_available: false,
            bard_enfeebling_available: false,
            bard_sleep_available: false,
            bard_horde_available: false,
            bard_elegy_available: false,
            ninja_available: false,
            blue_available: false,
            corsair_available: false,
            dancer_available: false,
            scholar_available: false,
            zilart_available: false,
            cop_available: false,
            cop_spires: false,
            cop_chapter_two: false,
            cop_chapter_three: false,
            cop_chapter_four: false,
            cop_chapter_five: false,
            cop_louverance: false,
            cop_three_paths: false,
            cop_chapters_six_seven: false,
            cop_chapter_eight: false,
            cop_dawn: false,
            cop_bibiki: false,
            cop_teleports: false,
            cop_psoxja: false,
            cop_paradox: false,
            zilart_paradox: false,
            toau_available: false,
            toau_missions: false,
            toau_chapter_one: false,
            toau_chapter_two: false,
            toau_chapter_three: false,
            toau_chapter_four: false,
            toau_chapter_five: false,
            toau_chapter_six: false,
            toau_finale: false,
            puppetmaster_complete_candidate: false,
            puppetmaster_appearances: None,
            maat_transport_available: false,
            item_use_available: false,
            rank_seven_available: false,
            absorption_available: false,
            attributes_available: false,
            physical_available: false,
            progression_gear_available: false,
            combat_families_available: false,
            defenses_available: false,
            ranged_available: false,
            additional_available: false,
            field_magic_available: false,
            medicine_available: false,
            remedies_available: false,
            kazham_available: false,
            fountain_available: false,
            lightbringer_available: false,
            rank_ten_available: false,
            bundle: args.next().unwrap(),
            population: args.next().unwrap(),
            objective: args.next().filter(|path| path != "-"),
            presentation: args.next().unwrap(),
            loot: args.next().filter(|path| path != "-"),
            shop: args.next().filter(|path| path != "-"),
            creatures: args.next().filter(|path| path != "-"),
            pending: Default::default(),
        })
    }
}
/// Recheck policy provenance when actual content is read, after catalog
/// selection. A cached flag cannot authorize a missing or replaced policy.
fn bard_hostile_capability(paths: &Paths, bard_available: bool) -> Result<bool, String> {
    if !paths.bard_hostile_available {
        return Ok(false);
    }
    let root = paths
        .catalog_root
        .as_ref()
        .ok_or("Hostile Bard capability lacks its catalog root")?;
    if !bard_available || !crate::area_catalog::bard_hostile_markers(std::path::Path::new(root))? {
        return Err("Hostile Bard capability lacks its complete exact policies".into());
    }
    Ok(true)
}

/// Recheck policy provenance when actual content is read, after catalog
/// selection. A cached flag cannot authorize a missing or replaced policy.
fn bard_enfeebling_capability(paths: &Paths, bard_available: bool) -> Result<bool, String> {
    if !paths.bard_enfeebling_available {
        return Ok(false);
    }
    let root = paths
        .catalog_root
        .as_ref()
        .ok_or("Enfeebling Bard capability lacks its catalog root")?;
    if !bard_available
        || !paths.bard_hostile_available
        || !crate::area_catalog::bard_enfeebling_markers(std::path::Path::new(root))?
    {
        return Err("Enfeebling Bard capability lacks its complete exact policies".into());
    }
    Ok(true)
}

/// Recheck policy provenance when actual content is read, after catalog
/// selection. A cached flag cannot authorize a missing or replaced policy.
fn bard_sleep_capability(paths: &Paths, bard_available: bool) -> Result<bool, String> {
    if !paths.bard_sleep_available {
        return Ok(false);
    }
    let root = paths
        .catalog_root
        .as_ref()
        .ok_or("Bard sleep capability lacks its catalog root")?;
    if !bard_available
        || !paths.bard_hostile_available
        || !crate::area_catalog::bard_sleep_markers(std::path::Path::new(root))?
    {
        return Err("Bard sleep capability lacks its complete exact policies".into());
    }
    Ok(true)
}

/// Recheck policy provenance when actual content is read, after catalog
/// selection. A cached flag cannot authorize a missing or replaced policy.
fn policy_capabilities(
    paths: &Paths,
    bard_sleep: bool,
    bard_enfeebling: bool,
) -> Result<world_core::content_policies::Selected, String> {
    use world_core::{content_policies as policy, jobs::Job};
    let recheck = |selected: bool, file: policy::PolicyFile, dependencies: bool| {
        if !selected {
            return Ok(false);
        }
        let root = paths
            .catalog_root
            .as_ref()
            .ok_or_else(|| format!("Policy {} lacks its catalog root", file.name))?;
        if !dependencies
            || !crate::area_catalog::exact_policy_file(std::path::Path::new(root), file)?
        {
            return Err(format!(
                "Policy {} lacks its complete exact selected policies",
                file.name
            ));
        }
        Ok::<bool, String>(true)
    };
    let job_dependencies =
        paths.stars_available && paths.physical_available && paths.control_available;
    let job = |selected: bool, job: Job| {
        let file = policy::job_policy(job).ok_or("Job without a catalog policy")?;
        let ok = recheck(selected, file, job_dependencies)?;
        if ok {
            policy::validate_job(job)?;
        }
        Ok::<bool, String>(ok)
    };
    let cop = recheck(
        paths.cop_available,
        policy::COP,
        paths.zilart_available && paths.kazham_available,
    )?;
    let toau = recheck(paths.toau_available, policy::TOAU, true)?;
    Ok(world_core::content_policies::Selected {
        bard_horde: recheck(paths.bard_horde_available, policy::BARD_HORDE, bard_sleep)?,
        bard_elegy: recheck(
            paths.bard_elegy_available,
            policy::BARD_ELEGY,
            bard_enfeebling,
        )?,
        ninja: job(paths.ninja_available, Job::Ninja)?,
        blue: job(paths.blue_available, Job::BlueMage)?,
        corsair: job(paths.corsair_available, Job::Corsair)?,
        dancer: job(paths.dancer_available, Job::Dancer)?,
        scholar: job(paths.scholar_available, Job::Scholar)?,
        zilart: recheck(
            paths.zilart_available,
            policy::ZILART,
            paths.kazham_available,
        )?,
        cop,
        cop_spires: cop && paths.cop_spires,
        cop_chapter_two: cop && paths.cop_spires && paths.cop_chapter_two,
        cop_chapter_three: cop
            && paths.cop_spires
            && paths.cop_chapter_two
            && paths.cop_chapter_three,
        cop_chapter_four: cop
            && paths.cop_spires
            && paths.cop_chapter_two
            && paths.cop_chapter_three
            && paths.cop_chapter_four,
        cop_chapter_five: cop
            && paths.cop_spires
            && paths.cop_chapter_two
            && paths.cop_chapter_three
            && paths.cop_chapter_four
            && paths.cop_chapter_five,
        cop_louverance: cop
            && paths.cop_spires
            && paths.cop_chapter_two
            && paths.cop_chapter_three
            && paths.cop_chapter_four
            && paths.cop_chapter_five
            && paths.cop_louverance,
        cop_three_paths: cop
            && paths.cop_spires
            && paths.cop_chapter_two
            && paths.cop_chapter_three
            && paths.cop_chapter_four
            && paths.cop_chapter_five
            && paths.cop_louverance
            && paths.cop_three_paths,
        cop_chapters_six_seven: cop
            && paths.cop_spires
            && paths.cop_chapter_two
            && paths.cop_chapter_three
            && paths.cop_chapter_four
            && paths.cop_chapter_five
            && paths.cop_louverance
            && paths.cop_three_paths
            && paths.cop_chapters_six_seven,
        cop_chapter_eight: cop
            && paths.cop_spires
            && paths.cop_chapter_two
            && paths.cop_chapter_three
            && paths.cop_chapter_four
            && paths.cop_chapter_five
            && paths.cop_louverance
            && paths.cop_three_paths
            && paths.cop_chapters_six_seven
            && paths.cop_chapter_eight,
        cop_dawn: recheck(
            paths.cop_dawn,
            policy::COP_DAWN,
            cop && paths.cop_spires
                && paths.cop_chapter_two
                && paths.cop_chapter_three
                && paths.cop_chapter_four
                && paths.cop_chapter_five
                && paths.cop_louverance
                && paths.cop_three_paths
                && paths.cop_chapters_six_seven
                && paths.cop_chapter_eight,
        )?,
        cop_bibiki: cop
            && paths.cop_spires
            && paths.cop_chapter_two
            && paths.cop_chapter_three
            && paths.cop_chapter_four
            && paths.cop_chapter_five
            && paths.cop_louverance
            && paths.cop_three_paths
            && paths.cop_chapters_six_seven
            && paths.cop_bibiki,
        cop_teleports: recheck(
            paths.cop_teleports,
            policy::COP_TELEPORTS,
            cop && paths.cop_spires
                && paths.cop_chapter_two
                && paths.cop_chapter_three
                && paths.cop_chapter_four
                && paths.cop_chapter_five
                && paths.cop_louverance
                && paths.cop_three_paths
                && paths.cop_chapters_six_seven
                && paths.cop_chapter_eight,
        )?,
        cop_psoxja: cop
            && paths.cop_spires
            && paths.cop_chapter_two
            && paths.cop_chapter_three
            && paths.cop_chapter_four
            && paths.cop_chapter_five
            && paths.cop_psoxja,
        cop_paradox: recheck(
            paths.cop_paradox,
            policy::COP_PARADOX,
            cop && paths.cop_dawn
                && paths.cop_spires
                && paths.cop_chapter_two
                && paths.cop_chapter_three
                && paths.cop_chapter_four
                && paths.cop_chapter_five
                && paths.cop_louverance
                && paths.cop_three_paths
                && paths.cop_chapters_six_seven
                && paths.cop_chapter_eight,
        )?,
        zilart_paradox: recheck(
            paths.zilart_paradox,
            policy::ZILART_PARADOX,
            paths.zilart_available
                && paths.cop_paradox
                && cop
                && paths.cop_dawn
                && paths.cop_chapter_eight,
        )?,
        toau,
        toau_missions: toau && paths.toau_missions,
        toau_chapter_one: toau && paths.toau_missions && paths.toau_chapter_one,
        toau_chapter_two: toau
            && paths.toau_missions
            && paths.toau_chapter_one
            && paths.toau_chapter_two,
        toau_chapter_three: toau
            && paths.toau_missions
            && paths.toau_chapter_one
            && paths.toau_chapter_two
            && paths.toau_chapter_three,
        toau_chapter_four: toau
            && paths.toau_missions
            && paths.toau_chapter_one
            && paths.toau_chapter_two
            && paths.toau_chapter_three
            && paths.toau_chapter_four,
        toau_chapter_five: toau
            && paths.toau_missions
            && paths.toau_chapter_one
            && paths.toau_chapter_two
            && paths.toau_chapter_three
            && paths.toau_chapter_four
            && paths.toau_chapter_five,
        toau_chapter_six: toau
            && paths.toau_missions
            && paths.toau_chapter_one
            && paths.toau_chapter_two
            && paths.toau_chapter_three
            && paths.toau_chapter_four
            && paths.toau_chapter_five
            && paths.toau_chapter_six,
        toau_finale: recheck(
            paths.toau_finale,
            policy::TOAU_FINALE,
            toau && paths.toau_missions
                && paths.toau_chapter_one
                && paths.toau_chapter_two
                && paths.toau_chapter_three
                && paths.toau_chapter_four
                && paths.toau_chapter_five
                && paths.toau_chapter_six,
        )?,
    })
}

/// Recheck the selected ordinary-combat marker before a new or restored session.
fn ambient_capability(paths: &Paths) -> Result<bool, String> {
    if !paths.ambient_available {
        return Ok(false);
    }
    let root = paths
        .catalog_root
        .as_ref()
        .ok_or("Ambient capability lacks its catalog root")?;
    if !crate::area_catalog::ambient_markers(
        std::path::Path::new(root),
        paths.physical_available,
        paths.control_available,
    )? {
        return Err("Ambient capability lacks its exact selected policy".into());
    }
    Ok(true)
}

pub struct Content {
    pub clouds_available: bool,
    pub control_available: bool,
    pub ambient_available: bool,
    pub royal_available: bool,
    pub special_available: bool,
    pub stars_available: bool,
    pub puppetmaster_trial_source_available: bool,
    pub puppetmaster_trial_runtime_available: bool,
    pub puppetmaster_stringing_available: bool,
    pub puppetmaster_auxiliary_available: bool,
    pub puppetmaster_gear_effects_available: bool,
    pub bard_available: bool,
    pub bard_tempo_available: bool,
    pub bard_hostile_available: bool,
    pub bard_enfeebling_available: bool,
    pub bard_sleep_available: bool,
    pub bard_horde_available: bool,
    pub bard_elegy_available: bool,
    pub ninja_available: bool,
    pub blue_available: bool,
    pub corsair_available: bool,
    pub dancer_available: bool,
    pub scholar_available: bool,
    pub zilart_available: bool,
    pub cop_available: bool,
    pub cop_spires: bool,
    pub cop_chapter_two: bool,
    pub cop_chapter_three: bool,
    pub cop_chapter_four: bool,
    pub cop_chapter_five: bool,
    pub cop_louverance: bool,
    pub cop_three_paths: bool,
    pub cop_chapters_six_seven: bool,
    pub cop_chapter_eight: bool,
    pub cop_dawn: bool,
    pub cop_bibiki: bool,
    pub cop_teleports: bool,
    pub cop_psoxja: bool,
    pub cop_paradox: bool,
    pub zilart_paradox: bool,
    pub toau_available: bool,
    pub toau_missions: bool,
    pub toau_chapter_one: bool,
    pub toau_chapter_two: bool,
    pub toau_chapter_three: bool,
    pub toau_chapter_four: bool,
    pub toau_chapter_five: bool,
    pub toau_chapter_six: bool,
    pub toau_finale: bool,
    pub puppetmaster_complete_available: bool,
    pub puppetmaster_appearances: asset_cache::puppetmaster_appearance::Registry,
    pub maat_transport_available: bool,
    pub item_use_available: bool,
    pub rank_seven_available: bool,
    pub absorption_available: bool,
    pub attributes_available: bool,
    pub physical_available: bool,
    pub progression_gear_available: bool,
    pub combat_families_available: bool,
    pub defenses_available: bool,
    pub ranged_available: bool,
    pub additional_available: bool,
    pub field_magic_available: bool,
    pub medicine_available: bool,
    pub remedies_available: bool,
    pub kazham_available: bool,
    pub fountain_available: bool,
    pub lightbringer_available: bool,
    pub rank_ten_available: bool,
    pub creatures: asset_cache::creature_registry::Registry,
    pub area: std::sync::Arc<world_core::area::Definition>,
    pub objective: Option<std::sync::Arc<world_core::area_objective::Definition>>,
    pub presentation: std::sync::Arc<asset_cache::area_presentation::Definition>,
    pub loot: Option<std::sync::Arc<world_core::area_loot::Definition>>,
    pub shop: Option<std::sync::Arc<world_core::area_shop::Definition>>,
}
impl Content {
    pub fn read(
        paths: &Paths,
        creature: Option<&asset_cache::creature::Creature>,
        character: Option<&asset_cache::character::AnimatedCharacter>,
    ) -> Result<Self, String> {
        let area = std::sync::Arc::new(asset_cache::area::read(std::path::Path::new(
            &paths.population,
        ))?);
        let objective = paths
            .objective
            .as_ref()
            .map(|path| {
                asset_cache::area_objective::read(std::path::Path::new(path), &area)
                    .map(std::sync::Arc::new)
            })
            .transpose()?;
        let presentation = std::sync::Arc::new(asset_cache::area_presentation::read(
            std::path::Path::new(&paths.presentation),
            &area,
        )?);
        let creatures = paths
            .creatures
            .as_ref()
            .map(|path| asset_cache::creature_registry::Registry::read(std::path::Path::new(path)))
            .transpose()?
            .unwrap_or_default();
        let puppetmaster_appearances = paths
            .puppetmaster_appearances
            .as_ref()
            .map(|path| {
                asset_cache::puppetmaster_appearance::Registry::read(std::path::Path::new(path))
            })
            .transpose()?
            .unwrap_or_default();
        let puppetmaster_complete_available =
            paths.puppetmaster_complete_candidate && puppetmaster_appearances.complete();
        let bard_available = if paths.bard_available {
            let root = paths
                .catalog_root
                .as_ref()
                .ok_or("Bard capability lacks its catalog policy root")?;
            if !crate::area_catalog::bard_markers(std::path::Path::new(root))? {
                return Err("Bard capability lacks its exact policy group".into());
            }
            true
        } else {
            false
        };

        let bard_tempo_available = if paths.bard_tempo_available {
            let root = paths
                .catalog_root
                .as_ref()
                .ok_or("Tempo capability lacks its catalog root")?;
            if !bard_available
                || !crate::area_catalog::bard_tempo_markers(std::path::Path::new(root))?
            {
                return Err("Master tempo capability lacks its complete exact policies".into());
            }
            true
        } else {
            false
        };

        let bard_hostile_available = bard_hostile_capability(paths, bard_available)?;
        let bard_enfeebling_available = bard_enfeebling_capability(paths, bard_available)?;
        let bard_sleep_available = bard_sleep_capability(paths, bard_available)?;
        let policies = policy_capabilities(paths, bard_sleep_available, bard_enfeebling_available)?;
        let ambient_available = ambient_capability(paths)?;

        presentation.validate_registry(&area, creature, character, &creatures)?;
        let loot = paths
            .loot
            .as_ref()
            .map(|path| {
                asset_cache::area_loot::read(std::path::Path::new(path), &area)
                    .map(std::sync::Arc::new)
            })
            .transpose()?;
        let shop = paths
            .shop
            .as_ref()
            .map(|path| {
                asset_cache::area_shop::read(std::path::Path::new(path), &area)
                    .map(std::sync::Arc::new)
            })
            .transpose()?;
        for binding in presentation.bindings() {
            let mesh = match binding.kind {
                asset_cache::area_presentation::Kind::BundledBat
                | asset_cache::area_presentation::Kind::BundledCreature => creature
                    .ok_or("Missing area creature rig.")?
                    .mesh(asset_cache::creature::Motion::Idle, 0.)
                    .map_err(|e| e.to_string())?,
                asset_cache::area_presentation::Kind::RegisteredCreature
                | asset_cache::area_presentation::Kind::RegisteredCreatureNpc => creatures
                    .get(binding.model)
                    .ok_or("Missing registered area creature rig.")?
                    .mesh(asset_cache::creature::Motion::Idle, 0.)
                    .map_err(|e| e.to_string())?,
                asset_cache::area_presentation::Kind::AuthoredBook => book(),
                asset_cache::area_presentation::Kind::LandscapeAnchor => continue,
                asset_cache::area_presentation::Kind::BundledHume
                | asset_cache::area_presentation::Kind::BundledHumeAlternate
                | asset_cache::area_presentation::Kind::BundledHumeHostile => character
                    .ok_or("Missing NPC character rig.")?
                    .mesh(asset_cache::character::Locomotion::Idle, 0.)
                    .map_err(|e| e.to_string())?,
            };
            let height =
                mesh.bounds().ok_or("Empty area actor presentation.")?.max[1] * binding.scale + 0.2;
            if !height.is_finite() || !(0.2..=32.).contains(&height) {
                return Err("Area actor presentation has invalid label height.".into());
            }
        }
        Ok(Self {
            clouds_available: paths.clouds_available,
            control_available: paths.control_available,
            ambient_available,
            royal_available: paths.royal_available,
            special_available: paths.special_available,
            stars_available: paths.stars_available,
            puppetmaster_trial_source_available: paths.puppetmaster_trial_source_available,
            puppetmaster_trial_runtime_available: paths.puppetmaster_trial_runtime_available,
            puppetmaster_stringing_available: paths.puppetmaster_stringing_available,
            puppetmaster_auxiliary_available: paths.puppetmaster_auxiliary_available,
            puppetmaster_gear_effects_available: paths.puppetmaster_gear_effects_available,
            bard_available,
            bard_tempo_available,
            bard_hostile_available,
            bard_enfeebling_available,
            bard_sleep_available,
            bard_horde_available: policies.bard_horde,
            bard_elegy_available: policies.bard_elegy,
            ninja_available: policies.ninja,
            blue_available: policies.blue,
            corsair_available: policies.corsair,
            dancer_available: policies.dancer,
            scholar_available: policies.scholar,
            zilart_available: policies.zilart,
            cop_available: policies.cop,
            cop_spires: policies.cop_spires,
            cop_chapter_two: policies.cop_chapter_two,
            cop_chapter_three: policies.cop_chapter_three,
            cop_chapter_four: policies.cop_chapter_four,
            cop_chapter_five: policies.cop_chapter_five,
            cop_louverance: policies.cop_louverance,
            cop_three_paths: policies.cop_three_paths,
            cop_chapters_six_seven: policies.cop_chapters_six_seven,
            cop_chapter_eight: policies.cop_chapter_eight,
            cop_dawn: policies.cop_dawn,
            cop_bibiki: policies.cop_bibiki,
            cop_teleports: policies.cop_teleports,
            cop_psoxja: policies.cop_psoxja,
            cop_paradox: policies.cop_paradox,
            zilart_paradox: policies.zilart_paradox,
            toau_available: policies.toau,
            toau_missions: policies.toau_missions,
            toau_chapter_one: policies.toau_chapter_one,
            toau_chapter_two: policies.toau_chapter_two,
            toau_chapter_three: policies.toau_chapter_three,
            toau_chapter_four: policies.toau_chapter_four,
            toau_chapter_five: policies.toau_chapter_five,
            toau_chapter_six: policies.toau_chapter_six,
            toau_finale: policies.toau_finale,
            puppetmaster_complete_available,
            puppetmaster_appearances,
            maat_transport_available: paths.maat_transport_available,
            item_use_available: paths.item_use_available,
            rank_seven_available: paths.rank_seven_available,
            absorption_available: paths.absorption_available,
            attributes_available: paths.attributes_available,
            physical_available: paths.physical_available,
            progression_gear_available: paths.progression_gear_available,
            combat_families_available: paths.combat_families_available,
            defenses_available: paths.defenses_available,
            ranged_available: paths.ranged_available,
            additional_available: paths.additional_available,
            field_magic_available: paths.field_magic_available,
            medicine_available: paths.medicine_available,
            remedies_available: paths.remedies_available,
            kazham_available: paths.kazham_available,
            fountain_available: paths.fountain_available,
            lightbringer_available: paths.lightbringer_available,
            rank_ten_available: paths.rank_ten_available,
            creatures,
            area,
            objective,
            presentation,
            loot,
            shop,
        })
    }
    /// Select a derived encounter over the same original terrain. This changes
    /// neither the ordinary catalog row nor any retained on-disk sidecar.
    pub fn read_selected(
        paths: &Paths,
        creature: Option<&asset_cache::creature::Creature>,
        character: Option<&asset_cache::character::AnimatedCharacter>,
        selection: world_core::WorldSelection,
    ) -> Result<Self, String> {
        selection.validate()?;
        let mut content = Self::read(paths, creature, character)?;
        if selection.scene != content.area.binding().scene {
            return Err("Selected world differs from its actual area terrain scene".into());
        }
        if let world_core::WorldVariant::PuppetmasterTrial(attempt) = selection.variant {
            if !content.puppetmaster_trial_runtime_available {
                return Err(
                    "Selected Puppetmaster trial requires the complete catalog capability".into(),
                );
            }
            let derived = world_core::puppetmaster_trial_instance::derive(&content.area)?;
            if attempt.population != derived.population.identity() {
                return Err(
                    "Selected Puppetmaster attempt differs from its derived population".into(),
                );
            }
            let presentation = asset_cache::puppetmaster_trial_instance::derive(
                &content.area,
                &content.presentation,
                &derived,
            )?;
            content.area = std::sync::Arc::new(derived.population);
            content.presentation = std::sync::Arc::new(presentation);
            content.objective = None;
            content.loot = None;
            content.shop = None;
            content.creatures = asset_cache::creature_registry::Registry::default();
            content.presentation.validate_registry(
                &content.area,
                creature,
                character,
                &content.creatures,
            )?;
        }
        Ok(content)
    }
    /// The catalog-selected post-Puppetmaster job and Zilart policies.
    pub fn content_policies(&self) -> world_core::content_policies::Selected {
        world_core::content_policies::Selected {
            bard_horde: self.bard_horde_available,
            bard_elegy: self.bard_elegy_available,
            ninja: self.ninja_available,
            blue: self.blue_available,
            corsair: self.corsair_available,
            dancer: self.dancer_available,
            scholar: self.scholar_available,
            zilart: self.zilart_available,
            cop: self.cop_available,
            cop_spires: self.cop_spires,
            cop_chapter_two: self.cop_chapter_two,
            cop_chapter_three: self.cop_chapter_three,
            cop_chapter_four: self.cop_chapter_four,
            cop_chapter_five: self.cop_chapter_five,
            cop_louverance: self.cop_louverance,
            cop_three_paths: self.cop_three_paths,
            cop_chapters_six_seven: self.cop_chapters_six_seven,
            cop_chapter_eight: self.cop_chapter_eight,
            cop_dawn: self.cop_dawn,
            cop_bibiki: self.cop_bibiki,
            cop_teleports: self.cop_teleports,
            cop_psoxja: self.cop_psoxja,
            cop_paradox: self.cop_paradox,
            zilart_paradox: self.zilart_paradox,
            toau: self.toau_available,
            toau_missions: self.toau_missions,
            toau_chapter_one: self.toau_chapter_one,
            toau_chapter_two: self.toau_chapter_two,
            toau_chapter_three: self.toau_chapter_three,
            toau_chapter_four: self.toau_chapter_four,
            toau_chapter_five: self.toau_chapter_five,
            toau_chapter_six: self.toau_chapter_six,
            toau_finale: self.toau_finale,
        }
    }
    pub fn authority(
        &self,
        mesh: &MeshData,
        scene: u64,
    ) -> Result<world_core::authority::Authority, String> {
        let authority = crate::scene_authority::build_area_authority(
            mesh,
            scene,
            self.area.clone(),
            self.objective.clone(),
        )?
        .with_character_storage()?
        // re794: retail merits own every character's merits.
        .with_retail_merits(true)?
        .with_clouds_content(self.clouds_available)?
        .with_control_content(self.control_available)?
        .with_royal_content(self.royal_available)?
        .with_special_content(self.special_available)?
        .with_steal_content(self.stars_available)?
        .with_stars_content(self.stars_available)?
        .with_puppetmaster_trial_source_content(self.puppetmaster_trial_source_available)?
        .with_puppetmaster_trial_runtime_content(self.puppetmaster_trial_runtime_available)?
        .with_puppetmaster_stringing_content(self.puppetmaster_stringing_available)?
        .with_puppetmaster_auxiliary_content(self.puppetmaster_auxiliary_available)?
        .with_puppetmaster_gear_effects_content(self.puppetmaster_gear_effects_available)?
        .with_bard_content(self.bard_available)?
        .with_bard_tempo_content(self.bard_tempo_available)?
        .with_bard_hostile_content(self.bard_hostile_available)?
        .with_bard_sleep_content(self.bard_sleep_available)?
        .with_bard_enfeebling_content(self.bard_enfeebling_available)?
        .with_content_policies(self.content_policies())?
        .with_maat_transport_content(self.maat_transport_available)?
        .with_item_use_content(self.item_use_available)?
        .with_rank_seven_content(self.rank_seven_available)?
        .with_additional_content(self.additional_available)?
        .with_absorption_content(self.absorption_available)?
        .with_attribute_content(self.attributes_available)?
        // Revision two adds Tarutaru, Mithra and Galka; Hume and Elvaan
        // records keep their revision-one encoding.
        .with_race_attribute_source(
            self.attributes_available
                .then_some(world_core::race_attributes::SOURCE_V2),
        )?
        .with_physical_content(self.physical_available)?
        .with_progression_gear_content(self.progression_gear_available)?
        .with_combat_family_content(self.combat_families_available)?
        .with_weapon_skill_content(self.physical_available && self.combat_families_available)?
        .with_party_ability_content(self.physical_available && self.control_available)?
        .with_ambient_content(self.ambient_available)?
        .with_defense_content(self.defenses_available)?
        .with_ranged_content(self.ranged_available)?
        .with_field_magic_content(self.field_magic_available)?
        .with_medicine_content(self.medicine_available)?
        .with_remedy_content(self.remedies_available)?
        .with_kazham_content(self.kazham_available)?
        .with_fountain_content(self.fountain_available)?
        .with_lightbringer_content(self.lightbringer_available)?
        .with_rank_ten_content(self.rank_ten_available)?
        .with_puppetmaster_complete_content(self.puppetmaster_complete_available)?
        // Job traits and abilities are the character's as soon as they are
        // earned.
        .with_automatic_packs(true);
        let authority = match self.loot.as_ref() {
            Some(loot) => authority.with_area_loot(loot.clone()),
            None => Ok(authority),
        }?;
        match self.shop.as_ref() {
            Some(shop) => authority.with_area_shop(shop.clone()),
            None => Ok(authority),
        }
    }
}
/// How the scene draws one actor of the loaded area: its explicit presentation
/// binding, or, for a session actor the authority adds outside the population
/// (which the presentation sidecar never binds), the Hume figure or the
/// object marker. `None` presentation (no sidecar) leaves the actor unbound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NpcVisual {
    Bound(asset_cache::area_presentation::Binding),
    SessionFigure,
    SessionObject,
    Unbound,
}
pub fn npc_visual(
    presentation: Option<&asset_cache::area_presentation::Definition>,
    area: Option<&world_core::area::Definition>,
    id: u32,
) -> Result<NpcVisual, String> {
    match world_core::session_actors::presentation_kind(area, id) {
        Some(world_core::session_actors::SessionKind::Figure) => {
            return Ok(NpcVisual::SessionFigure)
        }
        Some(world_core::session_actors::SessionKind::Object) => {
            return Ok(NpcVisual::SessionObject)
        }
        None => {}
    }
    // re807: a quest monster an event called up (`world_core::quest_spawns`)
    // joins the live population without a sidecar binding; the viewer
    // streams its entity row's rig (`resident_stream`).
    if world_core::quest_spawns::spawn(id).is_some()
        && presentation.is_some_and(|p| p.binding(id).is_none())
    {
        return Ok(NpcVisual::Unbound);
    }
    match presentation {
        Some(p) => p
            .binding(id)
            .map(NpcVisual::Bound)
            .ok_or_else(|| "Area actor has no explicit presentation.".into()),
        None => Ok(NpcVisual::Unbound),
    }
}
/// Whether area actor `id`, which the plan draws as `kind`, wears its own
/// retail look instead (`world_core::lsb_npcs::appearance`): a person the
/// plan marks with a book or lends another person's rig. A look that is an
/// owned model is drawn before this is asked (`npc_body::npc_model`).
pub fn wears_own_look(kind: asset_cache::area_presentation::Kind, id: u32) -> bool {
    use asset_cache::area_presentation::Kind;
    matches!(kind, Kind::AuthoredBook | Kind::RegisteredCreatureNpc)
        && world_core::lsb_npcs::appearance(id).is_some()
}
/// re751: whether actor `id` of the area is a Home Point crystal.
pub fn home_point_site(area: Option<&world_core::area::Definition>, id: u32) -> bool {
    area.and_then(|a| world_core::warp_network::site_for(a.binding().area_ordinal, id))
        .is_some_and(|s| matches!(s.role, world_core::warp_network::Role::HomePoint(_)))
}
/// Whether an object drawn by no model of its own is a book in the original
/// too. Every other one the plans mark with a book ("???" spots, doors,
/// levers, a quest's places) shows its name alone.
pub fn is_book(name: &str) -> bool {
    matches!(name, "Field Manual" | "Grounds Tome")
}
/// How high the name of a "???" stands over the ground.
pub const SPOT_HEIGHT: f32 = 0.2;
pub fn book() -> MeshData {
    let mut mesh = MeshData::new();
    crate::scene_primitives::add_box(
        &mut mesh,
        Vec3::new(0., 1., 0.),
        Vec3::new(0.035, 0.025, 0.24),
        [0.35, 0.16, 0.06],
    );
    for side in [-1., 1.] {
        let mut leaf = MeshData::new();
        crate::scene_primitives::add_box(
            &mut leaf,
            Vec3::new(side * 0.14, -0.018, 0.),
            Vec3::new(0.14, 0.018, 0.24),
            [0.27, 0.12, 0.06],
        );
        crate::scene_primitives::add_box(
            &mut leaf,
            Vec3::new(side * 0.14, 0.013, 0.),
            Vec3::new(0.125, 0.018, 0.22),
            [0.91, 0.85, 0.65],
        );
        for row in 0..7 {
            crate::scene_primitives::add_box(
                &mut leaf,
                Vec3::new(side * 0.145, 0.033, -0.15 + row as f32 * 0.046),
                Vec3::new(0.095, 0.002, 0.003),
                [0.27, 0.19, 0.1],
            );
        }
        let rotation = Mat4::from_rotation_z(side * 0.23);
        let start = mesh.vertices.len() as u32;
        for mut vertex in leaf.vertices {
            vertex.position =
                (rotation.transform_point3(Vec3::from(vertex.position)) + Vec3::Y).to_array();
            vertex.normal = rotation
                .transform_vector3(Vec3::from(vertex.normal))
                .to_array();
            mesh.vertices.push(vertex);
        }
        mesh.indices
            .extend(leaf.indices.into_iter().map(|i| i + start));
    }
    mesh
}
/// re751: the engine's Home Point marker, an ENGINE-AUTHORED stand-in for the
/// owned crystal (the owned look model 51, `ROM/3/25.DAT`, is an effect-type
/// model the field renderer does not draw yet): a pale blue six-sided
/// bipyramid floating over a low stone base, about the crystal's height.
pub fn crystal() -> MeshData {
    let mut mesh = MeshData::new();
    crate::scene_primitives::add_box(
        &mut mesh,
        Vec3::new(0., 0.12, 0.),
        Vec3::new(0.55, 0.12, 0.55),
        [0.42, 0.4, 0.37],
    );
    let (mid, half, radius) = (1.55, 0.85, 0.42);
    let ring = |k: u32| {
        let a = std::f32::consts::TAU * k as f32 / 6.;
        Vec3::new(a.cos() * radius, mid, a.sin() * radius)
    };
    for (tip, color) in [
        (Vec3::new(0., mid + half, 0.), [0.62, 0.86, 1.0]),
        (Vec3::new(0., mid - half, 0.), [0.38, 0.62, 0.92]),
    ] {
        for k in 0..6 {
            let (a, b) = if tip.y > mid {
                (ring(k + 1), ring(k))
            } else {
                (ring(k), ring(k + 1))
            };
            let normal = (a - tip).cross(b - tip).normalize_or_zero();
            mesh.push_triangle(
                tip.to_array(),
                a.to_array(),
                b.to_array(),
                normal.to_array(),
                color,
            );
        }
    }
    mesh
}
/// A battlefield's Burning Circle where the build holds no zone flames, from
/// which the zone file's own is drawn (`viewer::zone_flames`). ENGINE-AUTHORED:
/// a sigil flat on the ground, two glowing rings and a six-pointed star.
pub fn burning_circle() -> MeshData {
    let mut mesh = MeshData::new();
    let at = |turn: f32, radius: f32, y: f32| {
        let a = std::f32::consts::TAU * turn;
        [a.cos() * radius, y, a.sin() * radius]
    };
    let mut quad = |a, b, c, d, color| {
        mesh.push_triangle(a, b, c, [0., 1., 0.], color);
        mesh.push_triangle(a, c, d, [0., 1., 0.], color);
    };
    const SIDES: usize = 48;
    for (inner, outer, color) in [(1.28, 1.4, [1., 0.45, 0.08]), (1.05, 1.1, [1., 0.75, 0.25])] {
        for k in 0..SIDES {
            let (a, b) = (k as f32 / SIDES as f32, (k + 1) as f32 / SIDES as f32);
            quad(
                at(a, inner, 0.03),
                at(b, inner, 0.03),
                at(b, outer, 0.03),
                at(a, outer, 0.03),
                color,
            );
        }
    }
    // Two triangles, each side a band, one a hair over the other.
    for k in 0..6 {
        let y = 0.035 + 0.005 * (k % 2) as f32;
        let (a, b) = (k as f32 / 6., (k + 2) as f32 / 6.);
        quad(
            at(a, 0.92, y),
            at(b, 0.92, y),
            at(b, 1.04, y),
            at(a, 1.04, y),
            [1., 0.6, 0.15],
        );
    }
    mesh
}
pub fn burning_circle_surface() -> MeshSurface {
    MeshSurface {
        vertices: vec![crystal_surface().vertices[0]; burning_circle().vertices.len()],
        ..crystal_surface()
    }
}
pub fn crystal_surface() -> MeshSurface {
    MeshSurface {
        repeat: false,
        vertices: vec![
            SurfaceVertex {
                uv: [0.5; 2],
                layer: 0,
                alpha_cutoff: 0.,
                alpha_mode: AlphaMode::OPAQUE,
                opacity: 1.,
            };
            crystal().vertices.len()
        ],
        images: vec![RgbaImage {
            width: 1,
            height: 1,
            pixels: vec![255; 4],
        }],
    }
}
pub fn book_surface() -> MeshSurface {
    MeshSurface {
        repeat: false,
        vertices: vec![
            SurfaceVertex {
                uv: [0.5; 2],
                layer: 0,
                alpha_cutoff: 0.,
                alpha_mode: AlphaMode::OPAQUE,
                opacity: 1.,
            };
            book().vertices.len()
        ],
        images: vec![RgbaImage {
            width: 1,
            height: 1,
            pixels: vec![255; 4],
        }],
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_burning_circle_has_a_whole_mesh() {
        let mesh = super::burning_circle();
        let bounds = mesh.bounds().unwrap();
        // Flat on the ground, a step wide.
        assert!(bounds.max[0] > 1. && bounds.max[1] < 0.1 && bounds.min[1] > 0.);
        assert_eq!(
            super::burning_circle_surface().vertices.len(),
            mesh.vertices.len()
        );
        assert_eq!(mesh.indices.len(), (48 * 2 + 6) * 2 * 3);
    }
    use super::*;
    #[test]
    fn every_session_actor_of_an_area_resolves_a_presentation() {
        use world_core::area::{Binding, Definition};
        let empty = |scene, area_ordinal| {
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal,
                    entity_slot: 6720 + u32::from(area_ordinal),
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                Vec3::ZERO,
            )
            .unwrap()
        };
        let den = empty(
            world_core::promathia_zones::SEALIONS_DEN.scene,
            world_core::promathia_zones::SEALIONS_DEN.area,
        );
        let sidecar = asset_cache::area_presentation::Definition::new(&den, 0, vec![]).unwrap();
        let sueleen = world_core::cop_missions::TELEPORT_DEVICES[0];
        assert_eq!(
            npc_visual(Some(&sidecar), Some(&den), sueleen.id),
            Ok(NpcVisual::SessionFigure),
            "Sueleen in Sealion's Den"
        );
        // Every registered session actor resolves in its own area, through
        // the same function the scene loader and --check-areas use; any other
        // unbound actor is refused.
        for t in world_core::session_actors::REGISTRY {
            for (a, k) in t.actors.iter().zip(t.kinds) {
                let host = empty(a.scene, a.area);
                let sidecar =
                    asset_cache::area_presentation::Definition::new(&host, 0, vec![]).unwrap();
                let expected = match k {
                    world_core::session_actors::SessionKind::Figure => NpcVisual::SessionFigure,
                    world_core::session_actors::SessionKind::Object => NpcVisual::SessionObject,
                };
                assert_eq!(
                    npc_visual(Some(&sidecar), Some(&host), a.id),
                    Ok(expected),
                    "{}",
                    a.name
                );
                // A neighbouring id is unbound unless it is itself a
                // session actor of the area (re707: a town shopkeeper) or a
                // quest monster (an Assault mission's, which streams
                // unbound by the rule above).
                let near = a.id ^ 0x40;
                if world_core::session_actors::presentation_kind(Some(&host), near).is_none()
                    && world_core::quest_spawns::spawn(near).is_none()
                {
                    assert!(npc_visual(Some(&sidecar), Some(&host), a.id ^ 0x40).is_err());
                    assert_eq!(
                        npc_visual(None, Some(&host), a.id ^ 0x40),
                        Ok(NpcVisual::Unbound)
                    );
                }
            }
        }
    }
    #[test]
    fn exploration_authority_has_no_training_story_or_hunt_and_restores_exactly() {
        std::thread::Builder::new()
            .name("exploration-authority-test".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(exploration_authority_test_body)
            .unwrap()
            .join()
            .unwrap();
    }
    fn exploration_authority_test_body() {
        use std::sync::Arc;
        use world_core::area::{Actor, Binding, Definition, Role};
        let mesh = MeshData {
            vertices: [
                [-20., 0., -20.],
                [-20., 0., 20.],
                [20., 0., 20.],
                [20., 0., -20.],
            ]
            .map(|p| engine::mesh::MeshVertex::new(p, [0., 1., 0.], [1.; 3]))
            .to_vec(),
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        let area = Arc::new(
            Definition::new(
                Binding {
                    scene: 71,
                    // Generic exploration fixture, outside regional pack admission.
                    area_ordinal: 101,
                    entity_slot: 6828,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: 0x106c249,
                    source_row: 575,
                    name: "Fixture manual".into(),
                    home: Vec3::new(-8., 0., 0.),
                    radius: 0.3,
                    height: 1.2,
                    role: Role::Interactable,
                }],
            )
            .unwrap(),
        );
        let presentation = Arc::new(
            asset_cache::area_presentation::Definition::new(
                &area,
                0,
                vec![asset_cache::area_presentation::Binding {
                    id: 0x106c249,
                    kind: asset_cache::area_presentation::Kind::AuthoredBook,
                    model: 0,
                    scale: 1.,
                    yaw: 0.,
                }],
            )
            .unwrap(),
        );
        let content = Content {
            clouds_available: false,
            control_available: false,
            ambient_available: false,
            royal_available: false,
            special_available: false,
            stars_available: false,
            puppetmaster_trial_source_available: false,
            puppetmaster_trial_runtime_available: false,
            puppetmaster_stringing_available: false,
            puppetmaster_auxiliary_available: false,
            puppetmaster_gear_effects_available: false,
            bard_available: false,
            bard_tempo_available: false,
            bard_hostile_available: false,
            bard_enfeebling_available: false,
            bard_sleep_available: false,
            bard_horde_available: false,
            bard_elegy_available: false,
            ninja_available: false,
            blue_available: false,
            corsair_available: false,
            dancer_available: false,
            scholar_available: false,
            zilart_available: false,
            cop_available: false,
            cop_spires: false,
            cop_chapter_two: false,
            cop_chapter_three: false,
            cop_chapter_four: false,
            cop_chapter_five: false,
            cop_louverance: false,
            cop_three_paths: false,
            cop_chapters_six_seven: false,
            cop_chapter_eight: false,
            cop_dawn: false,
            cop_bibiki: false,
            cop_teleports: false,
            cop_psoxja: false,
            cop_paradox: false,
            zilart_paradox: false,
            toau_available: false,
            toau_missions: false,
            toau_chapter_one: false,
            toau_chapter_two: false,
            toau_chapter_three: false,
            toau_chapter_four: false,
            toau_chapter_five: false,
            toau_chapter_six: false,
            toau_finale: false,
            puppetmaster_complete_available: false,
            puppetmaster_appearances: Default::default(),
            maat_transport_available: false,
            item_use_available: false,
            rank_seven_available: false,
            absorption_available: false,
            attributes_available: false,
            physical_available: false,
            progression_gear_available: false,
            combat_families_available: false,
            defenses_available: false,
            ranged_available: false,
            additional_available: false,
            field_magic_available: false,
            medicine_available: false,
            remedies_available: false,
            kazham_available: false,
            fountain_available: false,
            lightbringer_available: false,
            rank_ten_available: false,
            creatures: Default::default(),
            area,
            objective: None,
            presentation,
            loot: None,
            shop: None,
        };
        let mut authority = content.authority(&mesh, 71).unwrap();
        assert!(authority.state().area_objective_def.is_none());
        assert!(authority.state().area_loot_def.is_none());
        assert!(authority.state().area_shop_def.is_none());
        assert!(authority.state().wallet.enabled());
        assert_eq!(authority.state().wallet.gil(), 0);
        assert!(authority.state().loot.materials_enabled());
        assert_eq!(authority.state().loot.pending(), 0);
        let serviced = content
            .authority(&mesh, 71)
            .unwrap()
            .with_area_shop(Arc::new(
                world_core::area_shop::Definition::new(
                    &content.area,
                    0x106c249,
                    vec![world_core::area_shop::Offer {
                        item: world_core::inventory::Item::BatWing,
                        buy: 0,
                        sell: 10,
                    }],
                )
                .unwrap(),
            ))
            .unwrap();
        assert_eq!(serviced.state().wallet, authority.state().wallet);
        assert_eq!(serviced.state().loot, authority.state().loot);
        assert_eq!(
            authority
                .state()
                .npcs
                .iter()
                .filter(|n| authority.state().npc_visible(n.id))
                .count(),
            1
        );
        assert!(authority.state().rival.is_none());
        let mut checkpoint = authority.checkpoint();
        checkpoint.position = Vec3::new(2., 0., 3.);
        authority.restore(checkpoint.clone()).unwrap();
        let mut fresh = content.authority(&mesh, 71).unwrap();
        fresh.restore(authority.checkpoint()).unwrap();
        assert_eq!(fresh.checkpoint(), checkpoint);
        assert!(fresh.state().area_objective_def.is_none());
        let root = std::env::temp_dir().join(format!("ffxi-exploration-{}", std::process::id()));
        assert!(!root.exists());
        let store = world_host::save::SaveStore::new(&root, 71);
        let camera = world_host::save::Camera {
            yaw: 0.2,
            pitch: 0.35,
            distance: 6.,
        };
        let mut host = world_host::Host::diagnostic(authority);
        host.save(&store, camera).unwrap();
        let disk = std::fs::read(&store.path).unwrap();
        let mut restarted = world_host::Host::diagnostic(content.authority(&mesh, 71).unwrap());
        assert_eq!(restarted.load(&store).unwrap(), camera);
        assert_eq!(restarted.checkpoint(), checkpoint);
        assert!(restarted.state().area_objective_def.is_none());
        assert_eq!(std::fs::read(&store.path).unwrap(), disk);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn area_arguments_are_explicit_bounded_and_complete() {
        assert!(Paths::parse(vec![]).is_err());
        for count in [1, 3, 8] {
            assert!(Paths::parse(vec!["path".into(); count]).is_err());
        }
        for invalid in [String::new(), "line\nbreak".into(), "x".repeat(4097)] {
            let mut paths = vec!["path".into(); 4];
            paths[2] = invalid;
            assert!(Paths::parse(paths).is_err());
        }
        let paths = Paths::parse(
            ["bundle", "population", "objective", "presentation"]
                .map(String::from)
                .to_vec(),
        )
        .unwrap();
        assert_eq!(paths.objective.as_deref(), Some("objective"));
        assert_eq!(paths.presentation, "presentation");
        assert!(paths.loot.is_none());
        let extended = Paths::parse(vec!["path".into(); 5]).unwrap();
        assert_eq!(extended.loot.as_deref(), Some("path"));
        assert_eq!(
            Paths::parse(vec!["path".into(); 6])
                .unwrap()
                .shop
                .as_deref(),
            Some("path")
        );
    }
    #[test]
    fn authored_book_has_finite_non_degenerate_triangles_and_matching_surface() {
        let mesh = book();
        let surface = book_surface();
        assert!(!mesh.is_empty());
        assert_eq!(mesh.vertices.len(), surface.vertices.len());
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(|i| Vec3::from(mesh.vertices[i as usize].position));
            assert!((b - a).cross(c - a).length() > 0.000001);
        }
        for v in &mesh.vertices {
            assert!(Vec3::from(v.position).is_finite());
            assert!((Vec3::from(v.normal).length() - 1.).abs() < 0.00001);
        }
        assert!(mesh.bounds().unwrap().max[1] < 1.2);
        assert_eq!(surface.images[0].pixels.len(), 4);
        assert!(surface
            .vertices
            .iter()
            .all(|v| v.layer == 0 && v.alpha_mode == AlphaMode::OPAQUE));
    }
}

#[cfg(test)]
mod bard_hostile_policy_tests {
    use super::*;
    use std::{fs, path::PathBuf};

    struct Temporary(PathBuf);
    impl Temporary {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "ffxi-bard-hostile-policy-{}-{stamp}-{}",
                std::process::id(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Temporary {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn primitives() -> [(&'static str, &'static str); 7] {
        [
            ("bard-knowledge.rules", world_core::bard_knowledge::SOURCE),
            ("bard-music.rules", world_core::bard_music::SOURCE),
            ("bard-runtime.rules", world_core::bard_runtime::SOURCE),
            ("bard-effects.rules", world_core::bard_effects::SOURCE),
            ("bard-gear.rules", world_core::bard_gear::SOURCE),
            ("bard-items.rules", world_core::bard_items::SOURCE),
            ("bard-context.rules", world_core::bard_context::SOURCE),
        ]
    }
    #[test]
    fn bard_hostile_marker_is_optional_exact_seven_dependent_and_nonsymlink() {
        let root = Temporary::new();
        assert!(!crate::area_catalog::bard_hostile_markers(&root.0).unwrap());
        let hostile = root.0.join("bard-hostile.rules");
        fs::write(&hostile, world_core::bard_hostile::SOURCE).unwrap();
        assert!(crate::area_catalog::bard_hostile_markers(&root.0).is_err());
        for (index, (name, source)) in primitives().into_iter().enumerate() {
            fs::write(root.0.join(name), source).unwrap();
            if index < 6 {
                assert!(crate::area_catalog::bard_hostile_markers(&root.0).is_err());
            }
        }
        assert!(crate::area_catalog::bard_hostile_markers(&root.0).unwrap());
        assert!(
            !crate::area_catalog::bard_tempo_markers(&root.0).unwrap(),
            "hostile policy is independent of tempo adoption"
        );
        for malformed in [
            b"wrong".as_slice(),
            world_core::bard_hostile::SOURCE
                .as_bytes()
                .strip_suffix(b"\n")
                .unwrap(),
        ] {
            fs::write(&hostile, malformed).unwrap();
            assert!(crate::area_catalog::bard_hostile_markers(&root.0).is_err());
        }
        fs::write(&hostile, format!("{}\n", world_core::bard_hostile::SOURCE)).unwrap();
        assert!(crate::area_catalog::bard_hostile_markers(&root.0).is_err());
        fs::write(&hostile, world_core::bard_hostile::SOURCE).unwrap();
        fs::write(root.0.join("bard-music.rules"), b"changed").unwrap();
        assert!(crate::area_catalog::bard_hostile_markers(&root.0).is_err());
        fs::write(
            root.0.join("bard-music.rules"),
            world_core::bard_music::SOURCE,
        )
        .unwrap();
        fs::remove_file(&hostile).unwrap();
        fs::create_dir(&hostile).unwrap();
        assert!(crate::area_catalog::bard_hostile_markers(&root.0).is_err());
        fs::remove_dir(&hostile).unwrap();
        fs::write(&hostile, world_core::bard_hostile::SOURCE).unwrap();
        #[cfg(unix)]
        {
            let actual = root.0.join("actual-bard-hostile.rules");
            fs::rename(&hostile, &actual).unwrap();
            std::os::unix::fs::symlink(&actual, &hostile).unwrap();
            assert!(crate::area_catalog::bard_hostile_markers(&root.0).is_err());
            fs::remove_file(&hostile).unwrap();
            fs::rename(&actual, &hostile).unwrap();
        }
        assert!(crate::area_catalog::bard_hostile_markers(&root.0).unwrap());
        // The row, not this catalog marker, admits Bard.
        assert!(world_core::job_access::enabled(world_core::jobs::Job::Bard));
    }
    #[test]
    fn bard_hostile_content_capability_rechecks_selected_policy_before_authority_creation() {
        let root = Temporary::new();
        let mut paths = Paths::parse(vec![
            "bundle".into(),
            "population".into(),
            "-".into(),
            "presentation".into(),
        ])
        .unwrap();
        assert!(!paths.bard_hostile_available);
        assert!(!bard_hostile_capability(&paths, false).unwrap());
        paths.bard_hostile_available = true;
        assert!(bard_hostile_capability(&paths, true).is_err());
        paths.catalog_root = Some(root.0.to_str().unwrap().into());
        paths.bard_available = true;
        for (name, source) in primitives() {
            fs::write(root.0.join(name), source).unwrap();
        }
        let policy = root.0.join("bard-hostile.rules");
        fs::write(&policy, world_core::bard_hostile::SOURCE).unwrap();
        assert!(bard_hostile_capability(&paths, true).unwrap());
        assert!(bard_hostile_capability(&paths, false).is_err());
        fs::remove_file(&policy).unwrap();
        assert!(
            bard_hostile_capability(&paths, true).is_err(),
            "cached capability cannot survive removal"
        );
        fs::write(&policy, b"replaced after catalog selection").unwrap();
        assert!(bard_hostile_capability(&paths, true).is_err());
        fs::write(&policy, world_core::bard_hostile::SOURCE).unwrap();
        assert!(bard_hostile_capability(&paths, true).unwrap());
        paths.bard_hostile_available = false;
        fs::write(&policy, b"unselected direct input").unwrap();
        assert!(!bard_hostile_capability(&paths, true).unwrap());
    }
}

#[cfg(test)]
mod bard_enfeebling_policy_tests {
    use super::*;
    use std::{fs, path::PathBuf};

    struct Temporary(PathBuf);
    impl Temporary {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "ffxi-bard-enfeebling-policy-{}-{stamp}-{}",
                std::process::id(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Temporary {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn primitives() -> [(&'static str, &'static str); 8] {
        [
            ("bard-knowledge.rules", world_core::bard_knowledge::SOURCE),
            ("bard-music.rules", world_core::bard_music::SOURCE),
            ("bard-runtime.rules", world_core::bard_runtime::SOURCE),
            ("bard-effects.rules", world_core::bard_effects::SOURCE),
            ("bard-gear.rules", world_core::bard_gear::SOURCE),
            ("bard-items.rules", world_core::bard_items::SOURCE),
            ("bard-context.rules", world_core::bard_context::SOURCE),
            ("bard-hostile.rules", world_core::bard_hostile::SOURCE),
        ]
    }
    #[test]
    fn bard_enfeebling_marker_is_optional_exact_eight_dependent_and_nonsymlink() {
        let root = Temporary::new();
        assert!(!crate::area_catalog::bard_enfeebling_markers(&root.0).unwrap());
        let hostile = root.0.join("bard-enfeebling.rules");
        fs::write(&hostile, world_core::bard_enfeebling::SOURCE).unwrap();
        assert!(crate::area_catalog::bard_enfeebling_markers(&root.0).is_err());
        for (index, (name, source)) in primitives().into_iter().enumerate() {
            fs::write(root.0.join(name), source).unwrap();
            if index < 7 {
                assert!(crate::area_catalog::bard_enfeebling_markers(&root.0).is_err());
            }
        }
        assert!(crate::area_catalog::bard_enfeebling_markers(&root.0).unwrap());
        fs::write(root.0.join("bard-hostile.rules"), b"changed frozen v1").unwrap();
        assert!(crate::area_catalog::bard_enfeebling_markers(&root.0).is_err());
        fs::write(
            root.0.join("bard-hostile.rules"),
            world_core::bard_hostile::SOURCE,
        )
        .unwrap();
        assert!(
            !crate::area_catalog::bard_tempo_markers(&root.0).unwrap(),
            "enfeebling policy is independent of tempo adoption"
        );
        for malformed in [
            b"wrong".as_slice(),
            world_core::bard_enfeebling::SOURCE
                .as_bytes()
                .strip_suffix(b"\n")
                .unwrap(),
        ] {
            fs::write(&hostile, malformed).unwrap();
            assert!(crate::area_catalog::bard_enfeebling_markers(&root.0).is_err());
        }
        fs::write(
            &hostile,
            format!("{}\n", world_core::bard_enfeebling::SOURCE),
        )
        .unwrap();
        assert!(crate::area_catalog::bard_enfeebling_markers(&root.0).is_err());
        fs::write(&hostile, world_core::bard_enfeebling::SOURCE).unwrap();
        fs::write(root.0.join("bard-music.rules"), b"changed").unwrap();
        assert!(crate::area_catalog::bard_enfeebling_markers(&root.0).is_err());
        fs::write(
            root.0.join("bard-music.rules"),
            world_core::bard_music::SOURCE,
        )
        .unwrap();
        fs::remove_file(&hostile).unwrap();
        fs::create_dir(&hostile).unwrap();
        assert!(crate::area_catalog::bard_enfeebling_markers(&root.0).is_err());
        fs::remove_dir(&hostile).unwrap();
        fs::write(&hostile, world_core::bard_enfeebling::SOURCE).unwrap();
        #[cfg(unix)]
        {
            let actual = root.0.join("actual-bard-enfeebling.rules");
            fs::rename(&hostile, &actual).unwrap();
            std::os::unix::fs::symlink(&actual, &hostile).unwrap();
            assert!(crate::area_catalog::bard_enfeebling_markers(&root.0).is_err());
            fs::remove_file(&hostile).unwrap();
            fs::rename(&actual, &hostile).unwrap();
        }
        assert!(crate::area_catalog::bard_enfeebling_markers(&root.0).unwrap());
        // The row, not this catalog marker, admits Bard.
        assert!(world_core::job_access::enabled(world_core::jobs::Job::Bard));
    }
    #[test]
    fn bard_enfeebling_content_capability_rechecks_selected_policy_before_authority_creation() {
        let root = Temporary::new();
        let mut paths = Paths::parse(vec![
            "bundle".into(),
            "population".into(),
            "-".into(),
            "presentation".into(),
        ])
        .unwrap();
        assert!(!paths.bard_enfeebling_available);
        assert!(!bard_enfeebling_capability(&paths, false).unwrap());
        paths.bard_enfeebling_available = true;
        assert!(bard_enfeebling_capability(&paths, true).is_err());
        paths.catalog_root = Some(root.0.to_str().unwrap().into());
        paths.bard_available = true;
        for (name, source) in primitives() {
            fs::write(root.0.join(name), source).unwrap();
        }
        let policy = root.0.join("bard-enfeebling.rules");
        fs::write(&policy, world_core::bard_enfeebling::SOURCE).unwrap();
        assert!(bard_enfeebling_capability(&paths, true).is_err());
        paths.bard_hostile_available = true;
        assert!(bard_enfeebling_capability(&paths, true).unwrap());
        assert!(bard_enfeebling_capability(&paths, false).is_err());
        fs::remove_file(&policy).unwrap();
        assert!(
            bard_enfeebling_capability(&paths, true).is_err(),
            "cached capability cannot survive removal"
        );
        fs::write(&policy, b"replaced after catalog selection").unwrap();
        assert!(bard_enfeebling_capability(&paths, true).is_err());
        fs::write(&policy, world_core::bard_enfeebling::SOURCE).unwrap();
        assert!(bard_enfeebling_capability(&paths, true).unwrap());
        paths.bard_enfeebling_available = false;
        fs::write(&policy, b"unselected direct input").unwrap();
        assert!(!bard_enfeebling_capability(&paths, true).unwrap());
    }
}

#[cfg(test)]
mod bard_sleep_policy_tests {
    use super::*;
    use std::{fs, path::PathBuf};

    struct Temporary(PathBuf);
    impl Temporary {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "ffxi-bard-sleep-policy-{}-{stamp}-{}",
                std::process::id(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Temporary {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn primitives() -> [(&'static str, &'static str); 8] {
        [
            ("bard-knowledge.rules", world_core::bard_knowledge::SOURCE),
            ("bard-music.rules", world_core::bard_music::SOURCE),
            ("bard-runtime.rules", world_core::bard_runtime::SOURCE),
            ("bard-effects.rules", world_core::bard_effects::SOURCE),
            ("bard-gear.rules", world_core::bard_gear::SOURCE),
            ("bard-items.rules", world_core::bard_items::SOURCE),
            ("bard-context.rules", world_core::bard_context::SOURCE),
            ("bard-hostile.rules", world_core::bard_hostile::SOURCE),
        ]
    }
    #[test]
    fn bard_sleep_marker_is_optional_exact_eight_dependent_and_nonsymlink() {
        let root = Temporary::new();
        assert!(!crate::area_catalog::bard_sleep_markers(&root.0).unwrap());
        let hostile = root.0.join("bard-sleep.rules");
        fs::write(&hostile, world_core::bard_sleep::SOURCE).unwrap();
        assert!(crate::area_catalog::bard_sleep_markers(&root.0).is_err());
        for (index, (name, source)) in primitives().into_iter().enumerate() {
            fs::write(root.0.join(name), source).unwrap();
            if index < 7 {
                assert!(crate::area_catalog::bard_sleep_markers(&root.0).is_err());
            }
        }
        assert!(crate::area_catalog::bard_sleep_markers(&root.0).unwrap());
        fs::write(root.0.join("bard-hostile.rules"), b"changed frozen v1").unwrap();
        assert!(crate::area_catalog::bard_sleep_markers(&root.0).is_err());
        fs::write(
            root.0.join("bard-hostile.rules"),
            world_core::bard_hostile::SOURCE,
        )
        .unwrap();
        assert!(
            !crate::area_catalog::bard_tempo_markers(&root.0).unwrap(),
            "sleep policy is independent of tempo adoption"
        );
        assert!(
            !crate::area_catalog::bard_enfeebling_markers(&root.0).unwrap(),
            "sleep does not require the independent enfeebling policy"
        );
        for malformed in [
            b"wrong".as_slice(),
            world_core::bard_sleep::SOURCE
                .as_bytes()
                .strip_suffix(b"\n")
                .unwrap(),
        ] {
            fs::write(&hostile, malformed).unwrap();
            assert!(crate::area_catalog::bard_sleep_markers(&root.0).is_err());
        }
        fs::write(&hostile, format!("{}\n", world_core::bard_sleep::SOURCE)).unwrap();
        assert!(crate::area_catalog::bard_sleep_markers(&root.0).is_err());
        fs::write(&hostile, world_core::bard_sleep::SOURCE).unwrap();
        fs::write(root.0.join("bard-music.rules"), b"changed").unwrap();
        assert!(crate::area_catalog::bard_sleep_markers(&root.0).is_err());
        fs::write(
            root.0.join("bard-music.rules"),
            world_core::bard_music::SOURCE,
        )
        .unwrap();
        fs::remove_file(&hostile).unwrap();
        fs::create_dir(&hostile).unwrap();
        assert!(crate::area_catalog::bard_sleep_markers(&root.0).is_err());
        fs::remove_dir(&hostile).unwrap();
        fs::write(&hostile, world_core::bard_sleep::SOURCE).unwrap();
        #[cfg(unix)]
        {
            let actual = root.0.join("actual-bard-sleep.rules");
            fs::rename(&hostile, &actual).unwrap();
            std::os::unix::fs::symlink(&actual, &hostile).unwrap();
            assert!(crate::area_catalog::bard_sleep_markers(&root.0).is_err());
            fs::remove_file(&hostile).unwrap();
            fs::rename(&actual, &hostile).unwrap();
        }
        assert!(crate::area_catalog::bard_sleep_markers(&root.0).unwrap());
        // The row, not this catalog marker, admits Bard.
        assert!(world_core::job_access::enabled(world_core::jobs::Job::Bard));
    }
    #[test]
    fn bard_sleep_content_capability_rechecks_selected_policy_before_authority_creation() {
        let root = Temporary::new();
        let mut paths = Paths::parse(vec![
            "bundle".into(),
            "population".into(),
            "-".into(),
            "presentation".into(),
        ])
        .unwrap();
        assert!(!paths.bard_sleep_available);
        assert!(!bard_sleep_capability(&paths, false).unwrap());
        paths.bard_sleep_available = true;
        assert!(bard_sleep_capability(&paths, true).is_err());
        paths.catalog_root = Some(root.0.to_str().unwrap().into());
        paths.bard_available = true;
        for (name, source) in primitives() {
            fs::write(root.0.join(name), source).unwrap();
        }
        let policy = root.0.join("bard-sleep.rules");
        fs::write(&policy, world_core::bard_sleep::SOURCE).unwrap();
        assert!(bard_sleep_capability(&paths, true).is_err());
        paths.bard_hostile_available = true;
        assert!(bard_sleep_capability(&paths, true).unwrap());
        assert!(bard_sleep_capability(&paths, false).is_err());
        fs::remove_file(&policy).unwrap();
        assert!(
            bard_sleep_capability(&paths, true).is_err(),
            "cached capability cannot survive removal"
        );
        fs::write(&policy, b"replaced after catalog selection").unwrap();
        assert!(bard_sleep_capability(&paths, true).is_err());
        fs::write(&policy, world_core::bard_sleep::SOURCE).unwrap();
        assert!(bard_sleep_capability(&paths, true).unwrap());
        paths.bard_sleep_available = false;
        fs::write(&policy, b"unselected direct input").unwrap();
        assert!(!bard_sleep_capability(&paths, true).unwrap());
    }
}

#[cfg(test)]
mod ambient_policy_tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };
    struct Temporary(PathBuf);
    impl Temporary {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "ffxi-ambient-policy-{}-{stamp}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Temporary {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn ambient_marker_optional_exact_dependent_and_ordinary() {
        let root = Temporary::new();
        assert!(!crate::area_catalog::ambient_markers(&root.0, false, false).unwrap());
        let path = root.0.join("ambient-combat.rules");
        fs::write(&path, world_core::ambient_combat::SOURCE).unwrap();
        for (physical, control) in [(false, false), (true, false), (false, true)] {
            assert!(crate::area_catalog::ambient_markers(&root.0, physical, control).is_err());
        }
        assert!(crate::area_catalog::ambient_markers(&root.0, true, true).unwrap());
        for bytes in [
            b"unknown".as_slice(),
            &world_core::ambient_combat::SOURCE.as_bytes()
                [..world_core::ambient_combat::SOURCE.len() - 1],
        ] {
            fs::write(&path, bytes).unwrap();
            assert!(crate::area_catalog::ambient_markers(&root.0, true, true).is_err());
        }
        fs::write(
            &path,
            format!("{}extra", world_core::ambient_combat::SOURCE),
        )
        .unwrap();
        assert!(crate::area_catalog::ambient_markers(&root.0, true, true).is_err());
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(crate::area_catalog::ambient_markers(&root.0, true, true).is_err());
        fs::remove_dir(&path).unwrap();
        fs::write(&path, world_core::ambient_combat::SOURCE).unwrap();
        #[cfg(unix)]
        {
            let actual = root.0.join("actual-ambient.rules");
            fs::rename(&path, &actual).unwrap();
            std::os::unix::fs::symlink(&actual, &path).unwrap();
            assert!(crate::area_catalog::ambient_markers(&root.0, true, true).is_err());
            fs::remove_file(&path).unwrap();
            fs::rename(&actual, &path).unwrap();
        }
        assert!(crate::area_catalog::ambient_markers(&root.0, true, true).unwrap());
        // The row, not this catalog marker, admits Bard.
        assert!(world_core::job_access::enabled(world_core::jobs::Job::Bard));
    }
    #[test]
    fn ambient_selected_policy_rechecked_before_authority_and_restore() {
        let root = Temporary::new();
        let mut paths = Paths::parse(vec![
            "bundle".into(),
            "population".into(),
            "-".into(),
            "presentation".into(),
        ])
        .unwrap();
        assert!(!paths.ambient_available);
        assert!(!ambient_capability(&paths).unwrap());
        paths.ambient_available = true;
        assert!(ambient_capability(&paths).is_err());
        paths.catalog_root = Some(root.0.to_str().unwrap().into());
        paths.physical_available = true;
        paths.control_available = true;
        let marker = root.0.join("ambient-combat.rules");
        fs::write(&marker, world_core::ambient_combat::SOURCE).unwrap();
        assert!(ambient_capability(&paths).unwrap());
        paths.control_available = false;
        assert!(ambient_capability(&paths).is_err());
        paths.control_available = true;
        fs::remove_file(&marker).unwrap();
        assert!(ambient_capability(&paths).is_err());
        fs::write(&marker, b"changed after catalog selection").unwrap();
        assert!(ambient_capability(&paths).is_err());
        fs::write(&marker, world_core::ambient_combat::SOURCE).unwrap();
        assert!(ambient_capability(&paths).unwrap());
        paths.ambient_available = false;
        fs::write(&marker, b"unselected direct input").unwrap();
        assert!(!ambient_capability(&paths).unwrap());
    }
}

#[cfg(test)]
mod admission_policy_capability_tests {
    use super::*;
    use world_core::content_policies as policy;
    #[test]
    fn selected_policies_are_rechecked_against_their_exact_files() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-admission-capability-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let mut paths = Paths::parse(vec![
            "bundle".into(),
            "population".into(),
            "-".into(),
            "presentation".into(),
        ])
        .unwrap();
        assert_eq!(
            policy_capabilities(&paths, false, false).unwrap(),
            policy::Selected::default(),
            "a predecessor catalog selects nothing"
        );
        paths.ninja_available = true;
        assert!(
            policy_capabilities(&paths, false, false).is_err(),
            "no root"
        );
        paths.catalog_root = Some(root.to_str().unwrap().into());
        assert!(
            policy_capabilities(&paths, false, false).is_err(),
            "no file"
        );
        std::fs::write(root.join(policy::NINJA.name), policy::NINJA.source).unwrap();
        assert!(
            policy_capabilities(&paths, false, false).is_err(),
            "no Stars/physical/control"
        );
        paths.stars_available = true;
        paths.physical_available = true;
        paths.control_available = true;
        assert!(policy_capabilities(&paths, false, false).unwrap().ninja);
        std::fs::write(root.join(policy::NINJA.name), b"replaced after selection").unwrap();
        assert!(policy_capabilities(&paths, false, false).is_err());
        std::fs::write(root.join(policy::NINJA.name), policy::NINJA.source).unwrap();
        paths.bard_horde_available = true;
        std::fs::write(
            root.join(policy::BARD_HORDE.name),
            policy::BARD_HORDE.source,
        )
        .unwrap();
        assert!(
            policy_capabilities(&paths, false, false).is_err(),
            "Horde needs sleep"
        );
        assert!(policy_capabilities(&paths, true, false).unwrap().bard_horde);
        paths.zilart_available = true;
        std::fs::write(root.join(policy::ZILART.name), policy::ZILART.source).unwrap();
        assert!(
            policy_capabilities(&paths, true, false).is_err(),
            "Zilart needs Kazham"
        );
        paths.kazham_available = true;
        let selected = policy_capabilities(&paths, true, false).unwrap();
        assert!(selected.ninja && selected.bard_horde && selected.zilart);
        assert!(!selected.blue && !selected.bard_elegy && !selected.cop);
        // Chains of Promathia: the exact file and the Zilart selection.
        paths.cop_available = true;
        assert!(
            policy_capabilities(&paths, true, false).is_err(),
            "cop.rules missing after selection"
        );
        std::fs::write(root.join(policy::COP.name), policy::COP.source).unwrap();
        assert!(policy_capabilities(&paths, true, false).unwrap().cop);
        paths.zilart_available = false;
        assert!(
            policy_capabilities(&paths, true, false).is_err(),
            "Promathia needs Zilart"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    /// No person the area plans place is drawn as the plan's book or in
    /// somebody else's rig: each has an owned model or wears a retail look.
    #[test]
    fn no_plan_draws_a_person_as_a_book() {
        use asset_cache::area_presentation::Kind;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/game-recipe/world");
        let mut people = 0;
        for file in std::fs::read_dir(dir).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|e| e != "presentation-plan") {
                continue;
            }
            for line in std::fs::read_to_string(&path).unwrap().lines() {
                let mut f = line.split_whitespace();
                let (Some(id), Some(kind)) = (f.next(), f.next()) else {
                    continue;
                };
                let kind = match kind {
                    "authored-book" => Kind::AuthoredBook,
                    k if k.starts_with("npc-creature:") => Kind::RegisteredCreatureNpc,
                    _ => continue,
                };
                let id = u32::from_str_radix(id.trim_start_matches("0x"), 16).unwrap();
                if world_core::lsb_npcs::drawn_model(id).is_some() || wears_own_look(kind, id) {
                    people += 1;
                } else {
                    // What is left is a door, a lever, a circle, a manual or
                    // a "???" (or a person no retail look is known for).
                    assert!(
                        world_core::lsb_npcs::row(id).is_none_or(|r| {
                            !matches!(r.look, world_core::lsb_npcs::LookKind::Equipped { .. })
                        }),
                        "{path:?} {id:#010x}"
                    );
                }
            }
        }
        assert!(people >= 41, "{people}");
        // Norg's Jaucribaix and Comitiolus, the report.
        assert!(wears_own_look(Kind::AuthoredBook, 0x010f_c010));
        assert!(wears_own_look(Kind::AuthoredBook, 0x010f_c011));
        // A hostile keeps the rig its plan names.
        assert!(!wears_own_look(Kind::RegisteredCreature, 0x010f_c010));
    }
}
