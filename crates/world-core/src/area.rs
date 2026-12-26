//! Scene-bound population definitions, independent of the training story.
//! Names/IDs/source rows are ingested identities. Role, placement and body size
//! are explicitly authored policies; this format does not assert retail spawns,
//! model mappings, encounter stats, drops or quests. No source files are needed
//! by the runtime reader.
use crate::collision::CollisionWorld;
use glam::{Vec3, Vec3Swizzles};
use std::collections::{BTreeMap, BTreeSet};

/// re772: the most actors one area holds (was 128). Saves keep the first
/// [`LEGACY_ACTORS`] rows of each per-actor record inline, at their frozen
/// extents; the rest go to the actor extension record (AXT1, save155,
/// `crate::actor_extension`), written only for a population above the old
/// bound, so every save of a smaller population keeps its exact bytes.
///
/// Field spawn revision 28: 512 (was 384), so the Sea's areas hold every
/// LandSandBoat spawn of theirs the survey places (Al'Taieu's and The Garden
/// of Ru'Hmet's populations pass 420 actors). The rows beyond
/// [`EXTENSION_ACTORS`] go to a second actor extension record (AXT2,
/// save167), written only for a population above 384, so every save of a
/// smaller population keeps its exact version and bytes.
pub const MAX_ACTORS: usize = 512;
/// The end (exclusive) of the area ordinals a binding may name: an
/// area-name row of the install. The minimum client holds 298 rows and later
/// clients append rows for new areas, so the bound is the area-name table's
/// tolerant maximum, not the minimum client's row count. A validation bound
/// only: no identity or encoding depends on it. Equal to
/// `formats::entity_names::MAX_AREA_ROWS` (a test holds them together).
pub const MAX_AREA_ORDINAL_END: u16 = 1024;
/// The frozen inline row count of the per-actor save records (APC, AMO,
/// SCL) and of the Fire witness (FWI1) — the area bound before re772.
pub const LEGACY_ACTORS: usize = 128;
/// The rows the first actor extension record (AXT1, save155) carries up to:
/// the area bound from re772 until field spawn revision 28. AXT1's extent is
/// frozen at it; AXT2 (save167) carries the rows beyond.
pub const EXTENSION_ACTORS: usize = 384;
/// re772: 64 KiB (was 32; 384 rows of 64 bytes plus their source rows).
/// Revision 28's 512 rows and source rows fit too (about 45 KiB).
pub const MAX_BYTES: usize = 64 * 1024;
const HEADER: usize = 48;
const ROW: usize = 64;
const MAGIC: &[u8; 8] = b"FFXIAREA";

/// This choice is authored by the population plan, never inferred from a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Role {
    Hostile = 1,
    Interactable = 2,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Actor {
    pub id: u32,
    pub source_row: u32,
    pub name: String,
    /// Engine coordinates, grounded during conversion without moving X/Z.
    pub home: Vec3,
    pub radius: f32,
    pub height: f32,
    pub role: Role,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    /// Existing terrain/coordinate identity, not the inferred area ordinal.
    pub scene: u64,
    pub area_ordinal: u16,
    pub entity_slot: u32,
    /// Fingerprints of the complete checked owned resources.
    pub entity_source: u64,
    pub area_source: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Definition {
    binding: Binding,
    actors: Vec<Actor>,
    spawn: Option<Vec3>,
    /// New actors may use another owned client revision without rewriting
    /// the historical source binding of actors already in saved populations.
    actor_sources: BTreeMap<u32, Binding>,
    identity: u64,
    /// Where people stand instead of their authored home
    /// ([`Self::at_retail_spots`]); not part of the identity or the encoding,
    /// so records bound to this population keep reading.
    posts: BTreeMap<u32, Vec3>,
}

/// Consistency fingerprint, not a signature or proof of source provenance.
pub fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}

/// Training-story/encounter records cannot masquerade as actual area content.
/// Area encounters and objectives have separate typed persistence records.
pub fn validate_story_context(
    identity: u64,
    journey: crate::journey::Journey,
    rival: bool,
    practice: bool,
) -> Result<(), String> {
    if identity != 0 && (journey != crate::journey::Journey::Available || rival || practice) {
        return Err("Area population retains an incompatible training story/encounter.".into());
    }
    Ok(())
}

impl Definition {
    /// An explicit population extension keeps every existing identity, source,
    /// placement and entry exact. It cannot remove or revise existing actors.
    pub fn validate_extension(&self, after: &Self) -> Result<(), String> {
        if self.binding != after.binding
            || self.spawn != after.spawn
            || self.actors.len() >= after.actors.len()
            || self.actors.iter().any(|a| after.actor(a.id) != Some(a))
            || self
                .actors
                .iter()
                .any(|a| after.actor_binding(a.id) != self.actor_binding(a.id))
        {
            return Err(
                "Population extension requires unchanged sources, spawn and existing actors."
                    .into(),
            );
        }
        Ok(())
    }

    pub fn new(binding: Binding, actors: Vec<Actor>) -> Result<Self, String> {
        Self::build(binding, actors, None)
    }

    /// Add selected source-checked actors; never remap existing ones.
    pub fn extend_source(&self, checked: &Self, ids: &[u32]) -> Result<Self, String> {
        if self.spawn.is_none()
            || ids.is_empty()
            || ids.len() > MAX_ACTORS
            || checked.binding.scene != self.binding.scene
            || checked.binding.area_ordinal != self.binding.area_ordinal
            || checked.binding.entity_slot != self.binding.entity_slot
        {
            return Err("Source extension requires matching scene/area/slot and an explicit historical spawn".into());
        }
        let mut actors = self.actors.clone();
        let mut sources = self.actor_sources.clone();
        let mut added = BTreeSet::new();
        for id in ids {
            if self.actor(*id).is_some() || !added.insert(*id) {
                return Err("Source extension cannot replace or duplicate an actor".into());
            }
            actors.push(
                checked
                    .actor(*id)
                    .ok_or("Checked source is missing a requested actor")?
                    .clone(),
            );
            let source = checked.actor_binding(*id);
            if source != self.binding {
                sources.insert(*id, source);
            }
        }
        let mut value = Self::build(self.binding, actors, self.spawn)?;
        value.actor_sources = sources;
        value.identity = fingerprint(&value.payload());
        self.validate_extension(&value)?;
        Ok(value)
    }

    /// re749: add new actors of this population's own source binding
    /// (field spawns); never remaps or revises an existing actor, source or
    /// entry (`validate_extension`).
    pub fn extend_actors(&self, added: Vec<Actor>) -> Result<Self, String> {
        if added.is_empty() || added.iter().any(|a| self.actor(a.id).is_some()) {
            return Err("Actor extension cannot replace or omit actors".into());
        }
        let mut actors = self.actors.clone();
        actors.extend(added);
        let mut value = Self::build(self.binding, actors, self.spawn)?;
        value.actor_sources = self.actor_sources.clone();
        value.identity = fingerprint(&value.payload());
        self.validate_extension(&value)?;
        Ok(value)
    }

    /// This population with its people at their retail spots (`lsb_npcs`)
    /// where those stand on `world`, and its mission doors, points and
    /// manuals at theirs (`lsb_npcs::area_post`). The area plans placed them by hand
    /// around each area's entry, before the engine had the spots. A person
    /// keeps the authored home when the retail spot is the area's entry or
    /// another body's place.
    pub fn at_retail_spots(&self, world: &CollisionWorld) -> Self {
        let body = |a: &Actor, feet| crate::collision::BodyObstacle {
            feet,
            radius: a.radius,
            height: a.height,
        };
        let mut moved = self.clone();
        for actor in self.actors.iter().filter(|a| a.role == Role::Interactable) {
            let Some(at) = (crate::lsb_npcs::is_person(actor.id)
                && !crate::lsb_npcs::OUT_OF_REACH.contains(&actor.id))
            .then(|| crate::lsb_npcs::stand(world, actor.id))
            .flatten()
            .or_else(|| crate::lsb_npcs::stand_post(world, actor.id)) else {
                continue;
            };
            let taken = self
                .spawn
                .is_some_and(|spawn| body(actor, at).blocks(spawn))
                || self.actors.iter().any(|other| {
                    let there = moved.standing(other);
                    other.id != actor.id
                        && (there.y - at.y).abs() < actor.height
                        && there.xz().distance(at.xz()) < actor.radius + other.radius
                });
            if !taken {
                moved.posts.insert(actor.id, at);
            }
        }
        moved
    }
    /// Where `actor` stands when nothing moves it: its retail spot, else its
    /// authored home.
    pub fn standing(&self, actor: &Actor) -> Vec3 {
        self.posts.get(&actor.id).copied().unwrap_or(actor.home)
    }
    /// Whether `id` stands at its retail spot rather than its authored home.
    pub fn moved(&self, id: u32) -> bool {
        self.posts.contains_key(&id)
    }

    pub fn actor_binding(&self, id: u32) -> Binding {
        self.actor_sources.get(&id).copied().unwrap_or(self.binding)
    }

    /// Explicit campaign entry, independent of the scene's geometric center.
    /// Empty populations are permitted for a declared exploration/town entry.
    /// Coordinates must pass validate_scene before creating an authority.
    pub fn new_with_spawn(
        binding: Binding,
        actors: Vec<Actor>,
        spawn: Vec3,
    ) -> Result<Self, String> {
        Self::build(binding, actors, Some(spawn))
    }

    /// A population whose listed actors keep their own source revision (the
    /// form `extend_source` writes and `decode` reads), built in one step from
    /// its parts: the same checks `decode` applies. An empty `sources` is
    /// `new_with_spawn` (or `new` without a spawn).
    pub fn with_actor_sources(
        binding: Binding,
        actors: Vec<Actor>,
        spawn: Option<Vec3>,
        sources: BTreeMap<u32, Binding>,
    ) -> Result<Self, String> {
        let mut value = Self::build(binding, actors, spawn)?;
        if sources.is_empty() {
            return Ok(value);
        }
        if spawn.is_none() || sources.len() > value.actors.len() {
            return Err("Actor source revisions need an explicit spawn.".into());
        }
        for (id, source) in &sources {
            if value.actor(*id).is_none()
                || source.scene != binding.scene
                || source.area_ordinal != binding.area_ordinal
                || source.entity_slot != binding.entity_slot
                || source.entity_source == 0
                || source.area_source == 0
                || *source == binding
            {
                return Err("Invalid actor source revision.".into());
            }
        }
        value.actor_sources = sources;
        value.identity = fingerprint(&value.payload());
        Ok(value)
    }

    fn build(binding: Binding, actors: Vec<Actor>, spawn: Option<Vec3>) -> Result<Self, String> {
        if binding.scene == 0
            || !(1..MAX_AREA_ORDINAL_END).contains(&binding.area_ordinal)
            || binding.entity_slot == 0
            || binding.entity_source == 0
            || binding.area_source == 0
            || (actors.is_empty() && spawn.is_none())
            || actors.len() > MAX_ACTORS
            || spawn.is_some_and(|p| !p.is_finite() || p.abs().max_element() > 1_000_000.)
        {
            return Err("Invalid area binding or actor count.".into());
        }
        let mut ids = BTreeSet::new();
        let mut rows = BTreeSet::new();
        for actor in &actors {
            if actor.id <= 3
                || actor.source_row == 0
                || actor.source_row >= 1024
                || !ids.insert(actor.id)
                || !rows.insert(actor.source_row)
                || actor.name.trim().is_empty()
                || actor.name == "none"
                || actor.name.len() > 27
                || !actor.name.bytes().all(|b| (32..=126).contains(&b))
                || !actor.home.is_finite()
                || actor.home.abs().max_element() > 1_000_000.
                || !actor.radius.is_finite()
                || !(0.1..=2.).contains(&actor.radius)
                || !actor.height.is_finite()
                || !(0.2..=8.).contains(&actor.height)
                || actor.height <= 2. * actor.radius + 0.11
            {
                return Err("Invalid/duplicate area actor identity, label or body.".into());
            }
        }
        let mut value = Self {
            binding,
            actors,
            spawn,
            actor_sources: BTreeMap::new(),
            identity: 0,
            posts: BTreeMap::new(),
        };
        value.identity = fingerprint(&value.payload());
        if value.identity == 0 {
            return Err("Reserved zero area identity.".into());
        }
        Ok(value)
    }

    pub fn binding(&self) -> Binding {
        self.binding
    }
    pub fn identity(&self) -> u64 {
        self.identity
    }
    pub fn spawn(&self) -> Option<Vec3> {
        self.spawn
    }
    pub fn actors(&self) -> &[Actor] {
        &self.actors
    }
    pub fn actor(&self, id: u32) -> Option<&Actor> {
        self.actors.iter().find(|actor| actor.id == id)
    }

    /// Validate before publishing any actor. Source/catalog correctness is the
    /// converter's responsibility; runtime binding checks the selected scene.
    pub fn validate_scene(&self, scene: u64, world: &CollisionWorld) -> Result<(), String> {
        if scene != self.binding.scene {
            return Err("Area definition belongs to a different scene.".into());
        }
        if let Some(spawn) = self.spawn {
            if world
                .ground(spawn.xz(), spawn.y + 0.1)
                .is_none_or(|hit| (hit.height - spawn.y).abs() > 0.01)
                || !world.can_stand(spawn, 0.3)
                || self.actors.iter().any(|a| {
                    crate::collision::BodyObstacle {
                        feet: a.home,
                        radius: a.radius,
                        height: a.height,
                    }
                    .blocks(spawn)
                })
            {
                return Err("Area entry is unsupported, obstructed or occupied.".into());
            }
        }
        for (index, actor) in self.actors.iter().enumerate() {
            // Existing standing collision is calibrated for a 1.8m body. Use
            // sphere sweeps for other authored heights, rather than silently
            // applying that fixed body to every actor.
            for offset in [
                Vec3::ZERO,
                Vec3::X * actor.radius,
                Vec3::NEG_X * actor.radius,
                Vec3::Z * actor.radius,
                Vec3::NEG_Z * actor.radius,
            ] {
                let feet = actor.home + offset;
                if world
                    .ground(feet.xz(), actor.home.y + 0.1)
                    .is_none_or(|hit| (hit.height - actor.home.y).abs() > 0.1)
                {
                    return Err(format!("Area actor {:#x} has unsupported feet.", actor.id));
                }
            }
            // Keep a small foot clearance, avoiding contact with support floor.
            let body_radius = actor.radius;
            let bottom = actor.home + Vec3::Y * (body_radius + 0.11);
            let top = actor.home + Vec3::Y * (actor.height - body_radius);
            if world.swept_sphere_hit(bottom, top, body_radius).is_some() {
                return Err(format!("Area actor {:#x} intersects terrain.", actor.id));
            }
            for other in &self.actors[..index] {
                let vertical = actor.home.y < other.home.y + other.height
                    && other.home.y < actor.home.y + actor.height;
                if vertical
                    && actor.home.xz().distance_squared(other.home.xz())
                        < (actor.radius + other.radius).powi(2)
                {
                    return Err("Area actor bodies overlap.".into());
                }
            }
        }
        Ok(())
    }

    fn payload(&self) -> Vec<u8> {
        let header = HEADER + if self.spawn.is_some() { 16 } else { 0 };
        let mut bytes = vec![0; header + self.actors.len() * ROW];
        bytes[..8].copy_from_slice(MAGIC);
        let version = if !self.actor_sources.is_empty() {
            3u32
        } else if self.spawn.is_some() {
            2
        } else {
            1
        };
        bytes[8..12].copy_from_slice(&version.to_le_bytes());
        bytes[12..14].copy_from_slice(&self.binding.area_ordinal.to_le_bytes());
        bytes[14..16].copy_from_slice(&(self.actors.len() as u16).to_le_bytes());
        bytes[16..24].copy_from_slice(&self.binding.scene.to_le_bytes());
        bytes[24..32].copy_from_slice(&self.binding.entity_source.to_le_bytes());
        bytes[32..40].copy_from_slice(&self.binding.area_source.to_le_bytes());
        bytes[40..44].copy_from_slice(&self.binding.entity_slot.to_le_bytes());
        bytes[44..46].copy_from_slice(&(self.actor_sources.len() as u16).to_le_bytes());
        if let Some(spawn) = self.spawn {
            for (value, at) in spawn.to_array().into_iter().zip([48, 52, 56]) {
                bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
            }
        }
        for (actor, row) in self
            .actors
            .iter()
            .zip(bytes[header..].as_chunks_mut::<ROW>().0)
        {
            row[..4].copy_from_slice(&actor.id.to_le_bytes());
            row[4..8].copy_from_slice(&actor.source_row.to_le_bytes());
            row[8] = actor.role as u8;
            row[9] = 1; // Explicit authored placement/role/body policy.
            for (value, at) in actor.home.to_array().into_iter().zip([12, 16, 20]) {
                row[at..at + 4].copy_from_slice(&value.to_le_bytes());
            }
            row[24..28].copy_from_slice(&actor.radius.to_le_bytes());
            row[28..32].copy_from_slice(&actor.height.to_le_bytes());
            row[32..32 + actor.name.len()].copy_from_slice(actor.name.as_bytes());
        }
        for (id, binding) in &self.actor_sources {
            bytes.extend(id.to_le_bytes());
            bytes.extend(binding.entity_slot.to_le_bytes());
            bytes.extend(binding.entity_source.to_le_bytes());
            bytes.extend(binding.area_source.to_le_bytes());
        }
        bytes
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = self.payload();
        bytes.extend(self.identity.to_le_bytes());
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let invalid = || "Malformed area definition.".to_owned();
        if bytes.len() < HEADER + 8
            || bytes.len() > MAX_BYTES
            || &bytes[..8] != MAGIC
            || bytes[46..48] != [0; 2]
        {
            return Err(invalid());
        }
        let version = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        let header = match version {
            1 => HEADER,
            2 | 3 => HEADER + 16,
            _ => return Err(invalid()),
        };
        let count = u16::from_le_bytes(bytes[14..16].try_into().unwrap()) as usize;
        let source_count = u16::from_le_bytes(bytes[44..46].try_into().unwrap()) as usize;
        if (count == 0 && version == 1)
            || count > MAX_ACTORS
            || source_count > count
            || (version < 3 && source_count != 0)
            || (version == 3 && source_count == 0)
            || bytes.len() != header + ROW * count + source_count * 24 + 8
        {
            return Err(invalid());
        }
        let payload = &bytes[..bytes.len() - 8];
        let identity = u64::from_le_bytes(bytes[bytes.len() - 8..].try_into().unwrap());
        if identity != fingerprint(payload) {
            return Err(invalid());
        }
        let binding = Binding {
            scene: u64::from_le_bytes(bytes[16..24].try_into().unwrap()),
            area_ordinal: u16::from_le_bytes(bytes[12..14].try_into().unwrap()),
            entity_source: u64::from_le_bytes(bytes[24..32].try_into().unwrap()),
            area_source: u64::from_le_bytes(bytes[32..40].try_into().unwrap()),
            entity_slot: u32::from_le_bytes(bytes[40..44].try_into().unwrap()),
        };
        let mut actors = Vec::with_capacity(count);
        let actor_end = header + count * ROW;
        for row in payload[header..actor_end].as_chunks::<ROW>().0 {
            let role = match row[8] {
                1 => Role::Hostile,
                2 => Role::Interactable,
                _ => return Err(invalid()),
            };
            if row[9] != 1 || row[10..12] != [0; 2] || row[60..64] != [0; 4] {
                return Err(invalid());
            }
            let name = &row[32..60];
            let end = name.iter().position(|b| *b == 0).ok_or_else(invalid)?;
            if name[end..].iter().any(|b| *b != 0) {
                return Err(invalid());
            }
            let float = |at| f32::from_le_bytes(row[at..at + 4].try_into().unwrap());
            actors.push(Actor {
                id: u32::from_le_bytes(row[..4].try_into().unwrap()),
                source_row: u32::from_le_bytes(row[4..8].try_into().unwrap()),
                name: String::from_utf8(name[..end].to_vec()).map_err(|_| invalid())?,
                home: Vec3::new(float(12), float(16), float(20)),
                radius: float(24),
                height: float(28),
                role,
            });
        }
        let mut definition = if version >= 2 {
            if bytes[60..64] != [0; 4] {
                return Err(invalid());
            }
            let float = |at| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
            Self::new_with_spawn(binding, actors, Vec3::new(float(48), float(52), float(56)))?
        } else {
            Self::new(binding, actors)?
        };
        for row in payload[actor_end..].as_chunks::<24>().0 {
            let id = u32::from_le_bytes(row[..4].try_into().unwrap());
            let source = Binding {
                entity_slot: u32::from_le_bytes(row[4..8].try_into().unwrap()),
                entity_source: u64::from_le_bytes(row[8..16].try_into().unwrap()),
                area_source: u64::from_le_bytes(row[16..24].try_into().unwrap()),
                ..binding
            };
            if definition.actor(id).is_none()
                || source.entity_slot != binding.entity_slot
                || source.entity_source == 0
                || source.area_source == 0
                || source == binding
                || definition.actor_sources.insert(id, source).is_some()
            {
                return Err(invalid());
            }
        }
        definition.identity = fingerprint(&definition.payload());
        if definition.identity != identity {
            return Err(invalid());
        }
        Ok(definition)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn fixture() -> Definition {
        Definition::new(
            Binding {
                scene: 71,
                area_ordinal: 9,
                entity_slot: 81,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: 0x01009001,
                source_row: 1,
                name: "Fixture creature".into(),
                home: Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
        )
        .unwrap()
    }
    fn floor() -> CollisionWorld {
        CollisionWorld::new([
            [[-10., 0., -10.], [-10., 0., 10.], [10., 0., 10.]],
            [[-10., 0., -10.], [10., 0., 10.], [10., 0., -10.]],
        ])
    }
    #[test]
    fn a_later_clients_appended_area_ordinal_binds_and_the_bound_holds() {
        assert_eq!(
            usize::from(MAX_AREA_ORDINAL_END),
            formats::entity_names::MAX_AREA_ROWS
        );
        let old = fixture();
        // An area-name row a later client appends (beyond the minimum
        // client's 298) is a valid binding; the identity covers it.
        let later = Binding {
            area_ordinal: 300,
            ..old.binding()
        };
        let d = Definition::new(later, old.actors().to_vec()).unwrap();
        assert_eq!(Definition::decode(&d.encode()).unwrap(), d);
        assert_ne!(d.identity(), old.identity());
        for ordinal in [0, MAX_AREA_ORDINAL_END] {
            let bad = Binding {
                area_ordinal: ordinal,
                ..old.binding()
            };
            assert!(Definition::new(bad, old.actors().to_vec()).is_err());
        }
    }

    #[test]
    fn explicit_entry_roundtrips_without_changing_legacy_bytes() {
        let old = fixture();
        let original = old.encode();
        assert_eq!(old.spawn(), None);
        assert_eq!(Definition::decode(&original).unwrap().encode(), original);
        for actors in [old.actors.clone(), Vec::new()] {
            let d = Definition::new_with_spawn(old.binding, actors, Vec3::new(5., 0., 5.)).unwrap();
            let bytes = d.encode();
            assert_eq!(bytes[8..12], 2u32.to_le_bytes());
            assert_eq!(Definition::decode(&bytes).unwrap(), d);
            d.validate_scene(71, &floor()).unwrap();
            assert_ne!(d.identity(), old.identity());
            for n in 0..bytes.len() {
                assert!(Definition::decode(&bytes[..n]).is_err());
            }
            for (at, value) in [(8, 1), (60, 1)] {
                let mut corrupt = bytes.clone();
                corrupt[at] = value;
                let n = corrupt.len() - 8;
                let hash = fingerprint(&corrupt[..n]);
                corrupt[n..].copy_from_slice(&hash.to_le_bytes());
                assert!(Definition::decode(&corrupt).is_err());
            }
        }
    }

    #[test]
    fn source_revision_extension_keeps_historical_actors_and_records_new_provenance() {
        let original = fixture();
        let before = Definition::new_with_spawn(
            original.binding(),
            original.actors().to_vec(),
            Vec3::new(-4., 0., 0.),
        )
        .unwrap();
        let checked = Definition::new_with_spawn(
            Binding {
                entity_source: 93,
                area_source: 94,
                ..before.binding()
            },
            vec![Actor {
                id: 0x01009002,
                source_row: 2,
                name: "New mission actor".into(),
                home: Vec3::new(4., 0., 0.),
                ..before.actors()[0].clone()
            }],
            Vec3::new(-8., 0., 0.),
        )
        .unwrap();
        let next = before.extend_source(&checked, &[0x01009002]).unwrap();
        assert_eq!(next.binding(), before.binding());
        assert_eq!(next.spawn(), before.spawn());
        assert_eq!(next.actor(before.actors()[0].id), Some(&before.actors()[0]));
        assert_eq!(next.actor_binding(before.actors()[0].id), before.binding());
        assert_eq!(next.actor_binding(0x01009002), checked.binding());
        assert_eq!(&next.encode()[8..12], &3u32.to_le_bytes());
        assert_eq!(Definition::decode(&next.encode()).unwrap(), next);
        before.validate_extension(&next).unwrap();
        assert!(before
            .extend_source(&checked, &[before.actors()[0].id])
            .is_err());
        assert!(before
            .extend_source(&checked, &[0x01009002, 0x01009002])
            .is_err());
        // The same population from its parts, as a plan bake builds it.
        let sources: BTreeMap<u32, Binding> = [(0x01009002, checked.binding())].into();
        let parts = Definition::with_actor_sources(
            before.binding(),
            next.actors().to_vec(),
            before.spawn(),
            sources.clone(),
        )
        .unwrap();
        assert_eq!(parts.encode(), next.encode());
        assert!(Definition::with_actor_sources(
            before.binding(),
            next.actors().to_vec(),
            None,
            sources.clone()
        )
        .is_err());
        for bad in [
            Binding {
                entity_slot: 1,
                ..checked.binding()
            },
            before.binding(),
            Binding {
                scene: 1,
                ..checked.binding()
            },
        ] {
            assert!(Definition::with_actor_sources(
                before.binding(),
                next.actors().to_vec(),
                before.spawn(),
                [(0x01009002, bad)].into(),
            )
            .is_err());
        }
        assert!(Definition::with_actor_sources(
            before.binding(),
            next.actors().to_vec(),
            before.spawn(),
            [(0x01009999, checked.binding())].into(),
        )
        .is_err());
        let mut rebound = next.clone();
        rebound
            .actor_sources
            .insert(before.actors()[0].id, checked.binding());
        assert!(before.validate_extension(&rebound).is_err());
        let mut invalid = next.encode();
        let end = invalid.len() - 8;
        invalid[end - 24..end - 20].copy_from_slice(&0x01009999u32.to_le_bytes());
        let check = fingerprint(&invalid[..end]);
        invalid[end..].copy_from_slice(&check.to_le_bytes());
        assert!(Definition::decode(&invalid).is_err());
    }

    #[test]
    fn explicit_entry_rejects_void_wrong_floor_occupancy_and_nonfinite() {
        let old = fixture();
        for spawn in [Vec3::ZERO, Vec3::new(5., 2., 5.), Vec3::new(100., 0., 100.)] {
            let d = Definition::new_with_spawn(old.binding, old.actors.clone(), spawn).unwrap();
            assert!(d.validate_scene(71, &floor()).is_err());
        }
        for spawn in [
            Vec3::splat(f32::NAN),
            Vec3::splat(f32::INFINITY),
            Vec3::splat(1_000_001.),
        ] {
            assert!(Definition::new_with_spawn(old.binding, Vec::new(), spawn).is_err());
        }
    }

    #[test]
    fn empty_town_entry_constructs_and_restores_authority() {
        use std::sync::Arc;
        let d = Definition::new_with_spawn(fixture().binding, Vec::new(), Vec3::new(5., 0., 5.))
            .unwrap();
        let mut authority =
            crate::authority::Authority::new_area(floor(), glam::Vec2::ZERO, 71, Arc::new(d))
                .unwrap();
        assert_eq!(authority.state().spawn, Vec3::new(5., 0., 5.));
        assert!(authority.state().npcs.is_empty());
        let before = authority.checkpoint();
        authority.restore(before.clone()).unwrap();
        assert_eq!(authority.checkpoint(), before);
    }

    #[test]
    fn roundtrip_and_every_actor_policy_changes_identity() {
        let original = fixture();
        assert_eq!(Definition::decode(&original.encode()).unwrap(), original);
        for change in 0..8 {
            let mut actors = original.actors.clone();
            let a = &mut actors[0];
            match change {
                0 => a.id += 1,
                1 => a.source_row += 1,
                2 => a.name.push('2'),
                3 => a.home.x += 1.,
                4 => a.radius += 0.1,
                5 => a.height += 0.1,
                6 => a.role = Role::Interactable,
                _ => a.home.z += 1.,
            }
            assert_ne!(
                Definition::new(original.binding, actors)
                    .unwrap()
                    .identity(),
                original.identity()
            );
        }
        for change in 0..5 {
            let mut b = original.binding;
            match change {
                0 => b.scene += 1,
                1 => b.area_ordinal += 1,
                2 => b.entity_slot += 1,
                3 => b.entity_source += 1,
                _ => b.area_source += 1,
            }
            assert_ne!(
                Definition::new(b, original.actors.clone())
                    .unwrap()
                    .identity(),
                original.identity()
            );
        }
    }
    #[test]
    fn resealed_invalid_fields_and_extents_reject() {
        let original = fixture().encode();
        for (at, value) in [
            (8, 2),
            (14, 129),
            (44, 1),
            (HEADER + 8, 3),
            (HEADER + 9, 0),
            (HEADER + 10, 1),
            (HEADER + 60, 1),
            (HEADER + 32, 0),
            (HEADER + 59, 1),
        ] {
            let mut bytes = original.clone();
            bytes[at] = value;
            let n = bytes.len();
            let check = fingerprint(&bytes[..n - 8]);
            bytes[n - 8..].copy_from_slice(&check.to_le_bytes());
            assert!(Definition::decode(&bytes).is_err(), "offset {at}");
        }
        for n in 0..original.len() {
            assert!(Definition::decode(&original[..n]).is_err());
        }
        let mut extra = original.clone();
        extra.push(0);
        assert!(Definition::decode(&extra).is_err());
        let mut corrupt = original;
        corrupt[HEADER] ^= 1;
        assert!(Definition::decode(&corrupt).is_err());
    }
    #[test]
    fn invalid_ids_names_bodies_and_duplicate_rows_reject() {
        let d = fixture();
        for change in 0..11 {
            let mut actors = d.actors.clone();
            let a = &mut actors[0];
            match change {
                0 => a.id = 0,
                1 => a.id = 3,
                2 => a.source_row = 0,
                3 => a.source_row = 1024,
                4 => a.name.clear(),
                5 => a.name = "none".into(),
                6 => a.name = "\n".into(),
                7 => a.name = "x".repeat(28),
                8 => a.home.x = f32::NAN,
                9 => a.radius = 0.,
                _ => a.height = f32::INFINITY,
            }
            assert!(Definition::new(d.binding, actors).is_err());
        }
        let mut duplicate = d.actors.clone();
        duplicate.push(duplicate[0].clone());
        assert!(Definition::new(d.binding, duplicate.clone()).is_err());
        duplicate[1].id += 1;
        assert!(Definition::new(d.binding, duplicate).is_err());
    }
    #[test]
    fn wrong_scene_void_wall_ceiling_and_overlaps_reject() {
        let d = fixture();
        let world = floor();
        d.validate_scene(71, &world).unwrap();
        assert!(d.validate_scene(72, &world).is_err());
        assert!(d.validate_scene(71, &CollisionWorld::new([])).is_err());
        let mut actors = d.actors.clone();
        actors[0].home.x = 9.9;
        assert!(Definition::new(d.binding, actors)
            .unwrap()
            .validate_scene(71, &world)
            .is_err());
        for obstacle in [
            [[0., 0.2, -1.], [0., 3., -1.], [0., 3., 1.]],
            [[-1., 1., -1.], [-1., 1., 1.], [1., 1., 1.]],
        ] {
            let blocked = CollisionWorld::new([
                [[-10., 0., -10.], [-10., 0., 10.], [10., 0., 10.]],
                [[-10., 0., -10.], [10., 0., 10.], [10., 0., -10.]],
                obstacle,
            ]);
            assert!(d.validate_scene(71, &blocked).is_err());
        }
        let mut actors = d.actors.clone();
        actors.push(actors[0].clone());
        actors[1].id += 1;
        actors[1].source_row += 1;
        actors[1].home.x = 0.5;
        assert!(Definition::new(d.binding, actors)
            .unwrap()
            .validate_scene(71, &world)
            .is_err());
    }
}
