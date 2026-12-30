//! Gate E2: NPC bodies from the engine's NPC look table
//! (`world_core::npc_look`), the one source for area population NPCs and
//! event cutscene actors. A look is the player body's registry presenting
//! the NPC's race, creation face and hair, dressed in its outfit through the
//! wardrobe (`avatar::Playback::select_presentation` / `dress`). Bodies are
//! built once per distinct look and cloned (the drawn character is shared).
//! An entity without a row, or a non-humanoid row, keeps the caller's
//! generic body.
use std::collections::HashMap;

use crate::avatar::Playback;
use viewer::session_cache::SessionCache;
use world_core::npc_look::{self, Appearance};

type SkillMotions = asset_cache::monster_skill_motions::MonsterSkillMotions;
/// re856: the monster and Trust TP-move clips, session caches released on
/// Return to Title ([`release`]).
static MONSTER_MOTIONS: SessionCache<SkillMotions> = SessionCache::new();
static TRUST_MOTIONS: SessionCache<SkillMotions> = SessionCache::new();
static TRUST_CASTS: SessionCache<asset_cache::trust_cast_motions::TrustCastMotions> =
    SessionCache::new();

/// Optional PC semantic tables, indexed by the complete converted hierarchy.
fn pc_semantic_banks() -> &'static [std::sync::Arc<asset_cache::pc_semantics::Sidecar>] {
    use asset_cache::pc_semantics::Sidecar;
    static BANKS: std::sync::OnceLock<Vec<std::sync::Arc<Sidecar>>> = std::sync::OnceLock::new();
    BANKS.get_or_init(|| {
        let Some(paths) = std::env::var_os("FFXI_PC_SEMANTICS") else {
            return Vec::new();
        };
        let paths: Vec<_> = std::env::split_paths(&paths).collect();
        if paths.len() > 64 {
            log::warn!("too many PC semantic sidecars");
            return Vec::new();
        }
        let mut banks: Vec<std::sync::Arc<Sidecar>> = Vec::new();
        for path in paths {
            match Sidecar::read(&path) {
                Ok(bank)
                    if !banks
                        .iter()
                        .any(|other| other.identity() == bank.identity()) =>
                {
                    banks.push(std::sync::Arc::new(bank))
                }
                Ok(_) => {
                    log::warn!("duplicate PC semantic identity");
                    return Vec::new();
                }
                Err(error) => log::warn!("PC semantic sidecar unavailable: {error}"),
            }
        }
        banks
    })
}
pub fn pc_semantic_bank(
    identity: [u8; 32],
) -> Option<std::sync::Arc<asset_cache::pc_semantics::Sidecar>> {
    pc_semantic_banks()
        .iter()
        .find(|bank| bank.identity() == identity)
        .cloned()
}

/// Optional selected private semantic sidecars, matched to converted rig identity.
fn semantic_banks() -> &'static [std::sync::Arc<asset_cache::creature_semantics::Sidecar>] {
    use asset_cache::creature_semantics::Sidecar;
    static BANKS: std::sync::OnceLock<Vec<std::sync::Arc<Sidecar>>> = std::sync::OnceLock::new();
    BANKS.get_or_init(|| {
        let Some(paths) = std::env::var_os("FFXI_CREATURE_SEMANTICS") else {
            return Vec::new();
        };
        let paths: Vec<_> = std::env::split_paths(&paths).collect();
        if paths.len() > 64 {
            log::warn!("too many creature semantic sidecars");
            return Vec::new();
        }
        let mut banks: Vec<std::sync::Arc<Sidecar>> = Vec::new();
        for path in paths {
            match Sidecar::read(&path) {
                Ok(bank)
                    if !banks
                        .iter()
                        .any(|other| other.identity() == bank.identity()) =>
                {
                    banks.push(std::sync::Arc::new(bank))
                }
                Ok(_) => {
                    log::warn!("duplicate creature semantic identity");
                    return Vec::new();
                }
                Err(error) => log::warn!("creature semantic sidecar unavailable: {error}"),
            }
        }
        banks
    })
}
pub fn semantic_banks_available() -> bool {
    !semantic_banks().is_empty()
}
pub fn semantic_bank(
    identity: u64,
) -> Option<std::sync::Arc<asset_cache::creature_semantics::Sidecar>> {
    semantic_banks()
        .iter()
        .find(|bank| bank.identity() == identity)
        .cloned()
}

/// Optional sidecars, explicitly supplied as a platform path list. Every
/// bank is matched by the already selected actor's exact cache identity.
fn reaction_banks() -> &'static [std::sync::Arc<asset_cache::creature_reactions::Bank>] {
    use asset_cache::creature_reactions::Bank;
    static BANKS: std::sync::OnceLock<Vec<std::sync::Arc<Bank>>> = std::sync::OnceLock::new();
    BANKS.get_or_init(|| {
        let Some(paths) = std::env::var_os("FFXI_CREATURE_REACTIONS") else {
            return Vec::new();
        };
        let paths: Vec<_> = std::env::split_paths(&paths).collect();
        if paths.len() > 32 {
            log::warn!("too many non-PC reaction sidecars");
            return Vec::new();
        }
        let mut result: Vec<std::sync::Arc<Bank>> = Vec::new();
        for path in paths {
            // re708: a battle flinch set holds one bank per field monster
            // identity; an identity already loaded keeps its first bank.
            if std::fs::File::open(&path)
                .and_then(|mut f| {
                    let mut magic = [0; 8];
                    std::io::Read::read_exact(&mut f, &mut magic).map(|_| magic)
                })
                .is_ok_and(|magic| Bank::is_set(&magic))
            {
                match Bank::read_set(&path) {
                    Ok(banks) => {
                        for bank in banks {
                            if !result
                                .iter()
                                .any(|other| other.matches(bank.owner(), bank.identity()))
                            {
                                result.push(std::sync::Arc::new(bank));
                            }
                        }
                    }
                    Err(error) => log::warn!("battle reaction set unavailable: {error}"),
                }
                continue;
            }
            match Bank::read(&path) {
                Ok(bank)
                    if !result
                        .iter()
                        .any(|other| other.matches(bank.owner(), bank.identity())) =>
                {
                    result.push(std::sync::Arc::new(bank))
                }
                Ok(_) => {
                    log::warn!("duplicate non-PC reaction sidecar identity");
                    return Vec::new();
                }
                Err(error) => log::warn!("non-PC reaction sidecar unavailable: {error}"),
            }
        }
        result
    })
}
pub fn reaction_banks_available() -> bool {
    !reaction_banks().is_empty()
}
pub fn reaction_bank(
    owner: asset_cache::creature_reactions::Owner,
    identity: u64,
) -> Option<std::sync::Arc<asset_cache::creature_reactions::Bank>> {
    reaction_banks()
        .iter()
        .find(|bank| bank.matches(owner, identity))
        .cloned()
}

/// re717: the optional monster TP move body clips (`FFXI_MONSTER_SKILL_MOTIONS`,
/// an `FFXIMSMO` cache), read once; a creature's clips are found by its
/// converted identity.
pub fn monster_skill_motions(
) -> Option<std::sync::Arc<asset_cache::monster_skill_motions::MonsterSkillMotions>> {
    MONSTER_MOTIONS.get_or_load(|| {
        let path = std::env::var_os("FFXI_MONSTER_SKILL_MOTIONS")?;
        match asset_cache::monster_skill_motions::read(std::path::Path::new(&path)) {
            Ok(set) => {
                log::info!("monster skill motions loaded: {} models", set.models.len());
                Some(set)
            }
            Err(error) => {
                log::warn!("monster skill motions: {error}");
                None
            }
        }
    })
}

/// re830: the optional Trust TP-move body clips (`FFXI_TRUST_SKILL_MOTIONS`,
/// an `FFXIMSMO` cache baked by `monster_skill_motions --trusts`), read
/// once; an alter ego's clips are found by its rig's converted identity.
pub fn trust_skill_motions(
) -> Option<std::sync::Arc<asset_cache::monster_skill_motions::MonsterSkillMotions>> {
    TRUST_MOTIONS.get_or_load(|| {
        let path = std::env::var_os("FFXI_TRUST_SKILL_MOTIONS")?;
        match asset_cache::monster_skill_motions::read(std::path::Path::new(&path)) {
            Ok(set) => {
                log::info!("trust skill motions loaded: {} models", set.models.len());
                Some(set)
            }
            Err(error) => {
                log::warn!("trust skill motions: {error}");
                None
            }
        }
    })
}

/// The optional casting motions of the alter egos' own models
/// (`FFXI_TRUST_CAST_MOTIONS`, baked by `trust_cast_motions`), read once.
pub fn trust_cast_motions(
) -> Option<std::sync::Arc<asset_cache::trust_cast_motions::TrustCastMotions>> {
    TRUST_CASTS.get_or_load(|| {
        let path = std::env::var_os("FFXI_TRUST_CAST_MOTIONS")?;
        match asset_cache::trust_cast_motions::read(std::path::Path::new(&path)) {
            Ok(set) => {
                log::info!("trust cast motions loaded: {} models", set.models.len());
                Some(set)
            }
            Err(error) => {
                log::warn!("trust cast motions: {error}; their races' motions are used");
                None
            }
        }
    })
}

/// Optional, privately baked Mammet body/companion asset. The two encounter
/// associations are explicitly authored; missing/invalid assets retain the
/// catalog's ordinary creature presentation.
pub fn mammet(name: &str) -> Option<std::sync::Arc<asset_cache::mammet::Mammet>> {
    if !matches!(name, "Mammet-19 Epsilon" | "Mammet-22 Zeta") {
        return None;
    }
    static RIG: std::sync::OnceLock<Option<std::sync::Arc<asset_cache::mammet::Mammet>>> =
        std::sync::OnceLock::new();
    RIG.get_or_init(|| {
        let path = std::env::var_os("FFXI_MAMMET")?;
        match asset_cache::mammet::Mammet::read(std::path::Path::new(&path)) {
            Ok(rig) => Some(std::sync::Arc::new(rig)),
            Err(error) => {
                log::warn!("Mammet presentation cache: {error}");
                None
            }
        }
    })
    .clone()
}

pub(crate) fn model_rows() -> &'static [asset_cache::monster_models::Row] {
    static ROWS: std::sync::OnceLock<Vec<asset_cache::monster_models::Row>> =
        std::sync::OnceLock::new();
    ROWS.get_or_init(|| asset_cache::monster_models::table().unwrap_or_default())
}

/// re856: the event creature registry, a session cache released on Return
/// to Title. Read on demand (a [`asset_cache::creature_registry::Shelf`],
/// like the NPC model shelf): the session opens only its manifest, and a
/// rig is decoded when an actor that draws it is presented; rigs past the
/// shelf's budget that no actor draws are freed. (Before, the session
/// decoded every rig, about 230 MB, at its start.)
static CREATURES: SessionCache<asset_cache::creature_registry::Shelf> = SessionCache::new();

/// `FFXI_EVENT_CREATURES`, opened once per session (re856: [`release`]
/// forgets it; the lobby opens it again on another thread).
pub fn creatures() -> Option<std::sync::Arc<asset_cache::creature_registry::Shelf>> {
    CREATURES.get_or_load(|| {
        let path = std::env::var_os("FFXI_EVENT_CREATURES")?;
        match asset_cache::creature_registry::Shelf::open_event(std::path::Path::new(&path)) {
            Ok(registry) => Some(registry),
            Err(error) => {
                log::warn!("event creature registry: {error}");
                None
            }
        }
    })
}

/// re856: release the session caches of this module (the event creature
/// registry and the monster and Trust skill motions; the next world reads
/// them again when it needs them). The shelves stay: they decode on demand
/// and hold little. Returns how many were cached.
pub fn release() -> usize {
    [
        CREATURES.release(),
        MONSTER_MOTIONS.release(),
        TRUST_MOTIONS.release(),
        TRUST_CASTS.release(),
    ]
    .into_iter()
    .filter(|r| *r)
    .count()
}

/// The event creature registry's model row of `entity` (`name`).
fn creature_row(entity: u32, name: &str) -> Option<&'static asset_cache::monster_models::Row> {
    let key = format!("entity:{entity:08x}");
    asset_cache::monster_models::lookup(model_rows(), &key)
        .or_else(|| asset_cache::monster_models::lookup(model_rows(), name))
}

type Rig = (std::sync::Arc<asset_cache::creature::Creature>, f32);

/// Exact engine-authored name mapping into a bounded private rig registry.
/// The rig is decoded the first time it is asked for this session.
pub fn creature(entity: u32, name: &str) -> Option<Rig> {
    event_rig(creature_row(entity, name)?)
}

fn event_rig(row: &asset_cache::monster_models::Row) -> Option<Rig> {
    match creatures()?.get(row.identity) {
        Ok(rig) => Some((rig?, row.scale)),
        Err(error) => {
            log::warn!("event creature {}: {error}", row.name);
            None
        }
    }
}

/// The row that replaces what the area's plan draws `entity` with: its own
/// `entity:` row, or its name's when the plan binds no rig (`bound`). One
/// species name covers several models (LandSandBoat's Zu is 445 in Buburimu
/// and 336 elsewhere), so a name never replaces the rig the plan names for
/// this very monster: 2,584 field monsters wore a relative's body.
fn area_row(
    entity: u32,
    name: &str,
    bound: bool,
) -> Option<&'static asset_cache::monster_models::Row> {
    let own = format!("entity:{entity:08x}");
    creature_row(entity, name).filter(|row| !bound || row.name == own)
}

/// The rig an area actor is drawn with instead of what the plan binds
/// (`bound`: the plan names a registered rig for it).
pub fn area_creature(entity: u32, name: &str, bound: bool) -> Option<Rig> {
    event_rig(area_row(entity, name, bound)?).or_else(|| {
        // A build older than the actor's own row still holds its name's rig.
        let named = asset_cache::monster_models::lookup(model_rows(), name);
        named.filter(|_| !bound).and_then(event_rig)
    })
}

/// The rig an actor of an event is drawn with (`asset_cache::cast_models`):
/// its own model's (Iroha, the Cardians, a town's Moogle), from whichever
/// shelf of this build holds it. `None` for a dressed body
/// ([`Bodies::body`]) and for one nothing is known of.
pub fn cast_creature(entity: u32, name: &str) -> Option<Rig> {
    use asset_cache::cast_models::{Cast, Shelf, Tables};
    static TABLES: std::sync::OnceLock<Option<Tables>> = std::sync::OnceLock::new();
    let tables = TABLES
        .get_or_init(|| {
            Tables::load()
                .map_err(|e| log::warn!("cast models: {e}"))
                .ok()
        })
        .as_ref()?;
    let Cast::Rig(rows) = tables.cast(entity, name) else {
        return None;
    };
    let rig = rows.iter().find_map(|(shelf, row)| match shelf {
        Shelf::Event => event_rig(row),
        Shelf::Npc => npc_look(row.model?),
        Shelf::Trust => Some((trust_model(row.model?)?, row.scale)),
    });
    if rig.is_none() {
        log::info!(
            "event actor {entity:#010x} {name:?}: this build does not hold its rig (model {:?})",
            rows.first().and_then(|(_, r)| r.model)
        );
    }
    rig
}

/// Whether the event creature registry holds a rig for `entity` (`name`),
/// without decoding it.
pub fn has_creature(entity: u32, name: &str) -> bool {
    creatures()
        .zip(creature_row(entity, name))
        .is_some_and(|(registry, row)| registry.contains(row.identity))
}

/// re756: a town NPC whose LandSandBoat look is an owned model of the NPC
/// model table (`world_core::lsb_npcs::drawn_model`: moogles, chocobos,
/// the named NPCs' own models), drawn with that rig from the shelf
/// `FFXI_NPC_MODELS` (`asset_cache::npc_models`; read on first use, one rig
/// shared by every NPC of that model). Field play only: an event spawns its
/// own actors.
pub fn npc_model(entity: u32) -> Option<Rig> {
    let model = world_core::lsb_npcs::drawn_model(entity)?;
    npc_look(model)
}

/// The rig and scale of NPC model `model` of the shelf `FFXI_NPC_MODELS`
/// (`asset_cache::npc_models`), when the shelf holds it.
pub fn npc_look(model: u16) -> Option<Rig> {
    type Shelf = (
        asset_cache::creature_registry::Shelf,
        Vec<asset_cache::monster_models::Row>,
    );
    static SHELF: std::sync::OnceLock<Option<Shelf>> = std::sync::OnceLock::new();
    let (shelf, rows) = SHELF
        .get_or_init(|| {
            let path = std::env::var_os("FFXI_NPC_MODELS")?;
            let opened = asset_cache::creature_registry::Shelf::open(std::path::Path::new(&path))
                .and_then(|shelf| Ok((shelf, asset_cache::npc_models::table()?)));
            match opened {
                Ok(shelf) => Some(shelf),
                Err(error) => {
                    log::warn!("NPC model shelf: {error}");
                    None
                }
            }
        })
        .as_ref()?;
    let row = asset_cache::npc_models::lookup(rows, model)?;
    match shelf.get(row.identity) {
        Ok(rig) => rig.map(|rig| (rig, row.scale)),
        Err(error) => {
            log::warn!("NPC model {model}: {error}");
            None
        }
    }
}

/// re823: a Trust alter ego's own owned model (`asset_cache::trust_models`),
/// from the shelf `FFXI_TRUST_MODELS` (read on first use; one rig shared by
/// every seat drawing that model).
pub fn trust_model(model: u16) -> Option<std::sync::Arc<asset_cache::creature::Creature>> {
    type Shelf = (
        asset_cache::creature_registry::Shelf,
        Vec<asset_cache::monster_models::Row>,
    );
    static SHELF: std::sync::OnceLock<Option<Shelf>> = std::sync::OnceLock::new();
    let (shelf, rows) = SHELF
        .get_or_init(|| {
            let path = std::env::var_os("FFXI_TRUST_MODELS")?;
            let opened = asset_cache::creature_registry::Shelf::open(std::path::Path::new(&path))
                .and_then(|shelf| Ok((shelf, asset_cache::trust_models::table()?)));
            match opened {
                Ok(shelf) => Some(shelf),
                Err(error) => {
                    log::warn!("Trust model shelf: {error}");
                    None
                }
            }
        })
        .as_ref()?;
    let row = asset_cache::trust_models::lookup(rows, model)?;
    match shelf.get(row.identity) {
        Ok(rig) => rig,
        Err(error) => {
            log::warn!("Trust model {model}: {error}");
            None
        }
    }
}

pub fn hide_defeated(id: u32, name: &str) -> bool {
    asset_cache::monster_models::lookup_actor(model_rows(), id, name)
        .is_some_and(|r| r.export.hidden_defeat())
}

/// Optional bounded motion/primary-alpha sidecar. Missing or invalid data
/// preserves the existing hidden-defeat fallback.
pub fn fenrir_defeat_bank() -> Option<std::sync::Arc<asset_cache::creature_defeat::Bank>> {
    static BANK: std::sync::OnceLock<Option<std::sync::Arc<asset_cache::creature_defeat::Bank>>> =
        std::sync::OnceLock::new();
    BANK.get_or_init(|| {
        let path = std::env::var_os("FFXI_FENRIR_DEFEAT")?;
        match asset_cache::creature_defeat::Bank::read(std::path::Path::new(&path)) {
            Ok(bank) => {
                log::info!("Fenrir motion/primary-alpha only; omitted consumers {:?}; fixed idle lower pose, not full native dissolve", bank.omitted());
                Some(std::sync::Arc::new(bank))
            }
            Err(error) => { log::warn!("Fenrir defeat sidecar unavailable: {error}"); None }
        }
    }).clone()
}

/// Upload the same NPC playback type for ordinary scenes and event captures.
pub fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    id: u32,
    animation: crate::npc_animation::Playback,
    scale: f32,
) -> Result<crate::SceneNpc, String> {
    let mesh = animation.mesh().map_err(|e| e.to_string())?;
    let surface = animation.surface().map_err(|e| e.to_string())?;
    let mut renderer = renderer::mesh::MeshRenderer::new(device, format);
    renderer.upload_dynamic(device, queue, &mesh);
    renderer.attach_surface(device, queue, &mesh, &surface)?;
    Ok(crate::SceneNpc {
        pose: Default::default(),
        id,
        renderer,
        animation,
        local: glam::Mat4::from_scale(glam::Vec3::splat(scale)),
        weapon: None,
        arms: Vec::new(),
    })
}

/// Builds NPC bodies over one player body (its registry decides what can
/// be presented).
pub struct Bodies {
    base: Playback,
    built: HashMap<u32, Result<Playback, String>>,
    by_look: HashMap<String, Result<Playback, String>>,
    /// re763: the look key each built entity uses ([`Self::retain`]).
    keys: HashMap<u32, String>,
}

/// Why an entity is not drawn with an authored look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Generic {
    /// The table has no row for the entity.
    NoRow,
    /// A non-humanoid row (no rig).
    NonHumanoid(&'static str),
    /// The body could not be presented in this world.
    Failed(String),
}

impl Bodies {
    pub fn new(base: &Playback) -> Self {
        Self {
            base: base.clone(),
            built: HashMap::new(),
            by_look: HashMap::new(),
            keys: HashMap::new(),
        }
    }

    /// re763: keep only the bodies of `entities` and the looks they use
    /// (streamed residents let go free their dressed bodies).
    pub fn retain(&mut self, entities: &std::collections::HashSet<u32>) {
        self.built.retain(|id, _| entities.contains(id));
        self.keys.retain(|id, _| entities.contains(id));
        let used: std::collections::HashSet<&String> = self.keys.values().collect();
        self.by_look.retain(|key, _| used.contains(key));
    }

    /// The authored body of `entity`, or why it stays generic.
    pub fn body(&mut self, entity: u32) -> Result<Playback, Generic> {
        if let Some(built) = self.built.get(&entity) {
            return built.clone().map_err(Generic::Failed);
        }
        // re750: a person wears their retail look (`lsb_npcs`: race, face and
        // armor models); the engine's own look row only dresses those who
        // have none there.
        if let Some((body, look, armor)) = world_core::lsb_npcs::appearance(entity) {
            let weapons = world_core::lsb_npcs::weapons(entity);
            let key = format!("lsb/{body:?}/{look:?}/{armor:?}/{weapons:?}");
            let built = match self.by_look.get(&key) {
                Some(b) => b.clone(),
                None => {
                    let b = self.build_models(body, look, armor, &weapons);
                    if let Err(error) = &b {
                        log::warn!("NPC look {entity:#010x} ({key}) not presented: {error}");
                    }
                    self.by_look.insert(key.clone(), b.clone());
                    b
                }
            };
            self.built.insert(entity, built.clone());
            self.keys.insert(entity, key);
            return built.map_err(Generic::Failed);
        }
        let entry = npc_look::look(entity).ok_or(Generic::NoRow)?;
        let (body, look, outfit) = match entry.appearance {
            Appearance::Generic(reason) => return Err(Generic::NonHumanoid(reason)),
            Appearance::Body { body, look, outfit } => (body, look, outfit),
        };
        let key = format!("{body:?}/{look:?}/{outfit:?}");
        let built = match self.by_look.get(&key) {
            Some(b) => b.clone(),
            None => {
                let b = self.build(body, look, outfit);
                if let Err(error) = &b {
                    log::warn!(
                        "NPC look {} ({entity:#010x}, {key}) not presented: {error}",
                        entry.name
                    );
                }
                self.by_look.insert(key.clone(), b.clone());
                b
            }
        };
        self.built.insert(entity, built.clone());
        self.keys.insert(entity, key);
        built.map_err(Generic::Failed)
    }

    /// re750: a retail look (`lsb_npcs::appearance`): the body's creation
    /// head, dressed in the armor models its wardrobe holds; re756: and its
    /// weapons (`lsb_npcs::weapons`) the wardrobe holds, sheathed.
    fn build_models(
        &self,
        body: world_core::appearance::BodyKey,
        look: world_core::appearance::Look,
        armor: [u16; 5],
        weapons: &[(u8, u16)],
    ) -> Result<Playback, String> {
        let mut p = self.base.clone();
        let appearance = body.appearance(look);
        if p.select_presentation(appearance, look).is_err() {
            let plain = appearance.implied_look();
            p.select_presentation(body.appearance(plain), plain)?;
        }
        p.present_npc_head()?;
        p.set_dialogue(false);
        p.set_event_motion(None);
        p.dress_models(armor, weapons)?;
        p.set_weapon_models(weapons);
        Ok(p)
    }

    fn build(
        &self,
        body: world_core::appearance::BodyKey,
        look: world_core::appearance::Look,
        outfit: [Option<world_core::inventory::Item>; 8],
    ) -> Result<Playback, String> {
        let mut p = self.base.clone();
        let appearance = body.appearance(look);
        if p.select_presentation(appearance, look).is_err() {
            // A face this world cannot present: the body's own head.
            let plain = appearance.implied_look();
            p.select_presentation(body.appearance(plain), plain)?;
        }
        // Gate N1: the body's own head must still be the dressable
        // original-clip presentation, not the world's frozen legacy body.
        p.present_npc_head()?;
        p.set_dialogue(false);
        p.set_event_motion(None);
        if outfit != [None; 8] {
            if !p.needs_dress(&outfit) && p.dressed_items() != outfit {
                return Err(format!("{body:?} has no wardrobe in this world"));
            }
            if p.needs_dress(&outfit) {
                p.dress(outfit)?;
            }
        }
        p.set_equipment([outfit[5], outfit[6], outfit[7]], false);
        Ok(p)
    }
}

/// Gate N1: build every humanoid look of the table over one world's player
/// body (each distinct race/face/hair/outfit once). Returns the number of
/// distinct looks built and one line per failed row.
pub fn check_world(base: &Playback) -> (usize, Vec<String>) {
    let mut bodies = Bodies::new(base);
    let mut failed = Vec::new();
    for entry in npc_look::entries() {
        if let Appearance::Body { body, look, .. } = entry.appearance {
            if let Err(Generic::Failed(error)) = bodies.body(entry.entity()) {
                failed.push(format!(
                    "{} ({:#010x}) {body:?} face {} hair {:?} {}: {error}",
                    entry.name,
                    entry.entity(),
                    look.face(),
                    look.hair(),
                    entry.preset
                ));
            }
        }
    }
    (bodies.by_look.len(), failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Testers saw Akbaba and Zu as big black roc-like birds: the row of the
    /// species name replaced the rig the area's plan names for each of them.
    #[test]
    fn a_species_name_never_replaces_the_rig_a_plan_binds() {
        let named = area_row(0x0106_6001, "Akbaba", false).expect("a species row");
        assert_eq!(named.model, Some(336));
        assert!(area_row(0x0106_6001, "Akbaba", true).is_none());
        assert!(area_row(0x0106_6001, "Zu", true).is_none());
        // An actor's own row still does.
        let own = model_rows()
            .iter()
            .find_map(|r| r.name.strip_prefix("entity:"))
            .and_then(|id| u32::from_str_radix(id, 16).ok())
            .unwrap();
        assert!(area_row(own, "Akbaba", true).is_some());
    }
}
