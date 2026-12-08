//! Read-only original weapon model/rig evidence, separate from item joins and
//! gameplay admission. An owned model is not proof of a retail item's look.
use crate::{character, original_body, original_gear, rig_probe};
use engine::{mesh::MeshData, surface::MeshSurface};
use formats::{
    equipment_info::{self, EquipmentInfo},
    ftable::FileTables,
    joint_reference::{self, References},
    pc_tables::{self, LookRace, ModelSlot},
    skinned::CharacterMesh,
};
use std::{collections::BTreeSet, fmt::Write, path::Path, sync::Arc};

type Result<T> = std::result::Result<T, String>;
const SOURCES: &str = include_str!("original_weapon_sources.tsv");

/// Engine-authored visuals for the six existing authored artifact rewards.
/// These model choices are not retail item joins or gameplay admission. A
/// paired model occupies both visual hands while retaining one inventory item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtifactModels {
    pub main: u16,
    pub paired: Option<u16>,
}

pub fn artifact_weapon_models(item: world_core::inventory::Item) -> Option<ArtifactModels> {
    use world_core::artifact_chains::{self, Chain, Piece};
    let step = artifact_chains::tables().iter().find(|s| s.item == item)?;
    if step.piece != Piece::Weapon {
        return None;
    }
    let (main, paired) = match step.chain {
        Chain::Warrior => (79, None),
        Chain::Monk => (130, Some(130)),
        Chain::WhiteMage => (112, None),
        Chain::BlackMage => (220, None),
        Chain::RedMage => (251, None),
        Chain::Thief => (161, None),
    };
    Some(ArtifactModels { main, paired })
}

/// Engine-authored ranged visual of the authored ranged-weapon reward (the
/// wardrobe's closed choice). Not a retail item join or gameplay admission.
pub const AUTHORED_RANGED_MODEL: u16 = 33;

pub fn authored_ranged_model(item: world_core::inventory::Item) -> Option<u16> {
    use world_core::equipment_mods;
    let row = equipment_mods::tables().iter().find(|r| r.item == item)?;
    (row.kind == equipment_mods::Kind::RangedWeapon).then_some(AUTHORED_RANGED_MODEL)
}

/// Closed research model scope, including every nonempty main-model candidate
/// for the current retail wardrobe. These are never item assignments.
pub fn proof_models(race: LookRace) -> Result<Vec<(ModelSlot, u16)>> {
    let mut result = Vec::new();
    for line in SOURCES.lines().filter(|l| !l.starts_with('#')) {
        let fields: Vec<_> = line.split('\t').collect();
        if fields.len() != 6 {
            return Err("Invalid closed weapon manifest".into());
        }
        if fields[0].parse::<u8>().ok() != Some(race as u8) {
            continue;
        }
        let slot = match fields[1] {
            "6" => ModelSlot::Main,
            "7" => ModelSlot::Sub,
            "8" => ModelSlot::Ranged,
            _ => return Err("Invalid closed weapon slot".into()),
        };
        let model = fields[2]
            .parse()
            .map_err(|_| "Invalid closed weapon ordinal")?;
        source(race, slot, model)?;
        result.push((slot, model));
    }
    if result.is_empty() {
        return Err("No closed weapon models for body".into());
    }
    Ok(result)
}

/// The model files the closed weapon manifest names.
pub(crate) fn manifest_paths() -> impl Iterator<Item = &'static str> {
    SOURCES
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split('\t').nth(5))
}

pub(crate) fn source(race: LookRace, slot: ModelSlot, model: u16) -> Result<rig_probe::SourceFile> {
    let mut found = None;
    for row in SOURCES.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<_> = row.split('\t').collect();
        if fields.len() != 6 {
            return Err("Invalid closed weapon manifest".into());
        }
        if fields[0].parse::<u8>().ok() == Some(race as u8)
            && fields[1].parse::<u8>().ok() == Some(slot as u8)
            && fields[2].parse::<u16>().ok() == Some(model)
        {
            if found.is_some() {
                return Err("Duplicate closed weapon source".into());
            }
            found = Some(rig_probe::SourceFile {
                path: fields[5],
                sha256: fields[4],
                bytes: fields[3]
                    .parse()
                    .map_err(|_| "Invalid weapon source size")?,
            });
        }
    }
    found
        .or_else(|| crate::original_outfit::source(race, slot as u8, model))
        .ok_or("Weapon outside closed source proof scope".into())
}

/// Manually selected proof state, not an original schedule interpreter.
#[derive(Clone, Copy, Debug)]
pub enum DrawState {
    Stowed,
    Drawn,
}
pub enum Pose<'a> {
    Locomotion(character::Locomotion),
    Action(&'a crate::original_action::Stage),
    Combat(&'a crate::original_combat::Stage),
}

/// An immutable original-model proof. Cannot grant an item, body capability or
/// verified retail join. Decoded pieces share the armor cache across worlds.
pub struct Weapon {
    race: LookRace,
    slot: ModelSlot,
    model: u16,
    source: rig_probe::SourceFile,
    piece: Arc<original_gear::Piece>,
    refs: References,
    surface: MeshSurface,
}
impl Weapon {
    pub fn combat_animation(&self) -> Option<(u8, u8)> {
        self.piece
            .info
            .as_ref()
            .and_then(EquipmentInfo::weapon_animation)
    }
    /// Original metadata byte, without inventing a draw/visibility rule.
    pub fn ranged_type(&self) -> Option<u8> {
        self.piece
            .info
            .as_ref()
            .and_then(EquipmentInfo::ranged_type)
    }
    pub fn load(
        cache: &mut original_gear::Cache,
        body: &original_gear::Prepared,
        slot: ModelSlot,
        model: u16,
    ) -> Result<Self> {
        if !matches!(slot, ModelSlot::Main | ModelSlot::Sub | ModelSlot::Ranged) {
            return Err("Not an original weapon model slot".into());
        }
        let race = body.race();
        let source = source(race, slot, model)?;
        let refs = references(cache.root(), race)?;
        let piece = cache.verified_piece(race, slot, model, source)?;
        used_bones(&piece.parts, body.skeleton().bones.len())?;
        if piece.parts.iter().all(|p| p.faces.is_empty()) {
            return Err("Empty weapon geometry is not a visibility proof".into());
        }
        let character = character::AnimatedCharacter {
            skeleton: body.skeleton().clone(),
            parts: piece.parts.clone(),
            images: piece.images.clone(),
            clips: Vec::new(),
            alternate_surface: None,
            original: None,
        };
        let mut surface = character.surface().map_err(|e| e.to_string())?;
        let mut at = 0;
        for part in &piece.parts {
            for mirrored in [false, true] {
                if mirrored && part.header_words[2] == 0 {
                    continue;
                }
                for face in &part.faces {
                    let vertices = surface
                        .vertices
                        .get_mut(at..at + 3)
                        .ok_or("Weapon material extent")?;
                    for vertex in vertices {
                        vertex.alpha_cutoff = original_gear::alpha_cutoff(face)?;
                    }
                    at += 3;
                }
            }
        }
        if at != surface.vertices.len() {
            return Err("Weapon material topology mismatch".into());
        }
        Ok(Self {
            race,
            slot,
            model,
            source,
            piece,
            refs,
            surface,
        })
    }
    pub fn source(&self) -> rig_probe::SourceFile {
        self.source
    }
    pub fn model(&self) -> u16 {
        self.model
    }
    pub fn slot(&self) -> ModelSlot {
        self.slot
    }

    fn mesh(
        &self,
        body: &original_gear::Prepared,
        local: &character::LocalPose,
        draw: DrawState,
    ) -> Result<MeshData> {
        if self.race != body.race() {
            return Err("Weapon belongs to another body".into());
        }
        let skeleton = body.skeleton();
        let mut grips = Vec::new();
        if matches!(draw, DrawState::Drawn) {
            let info = self
                .piece
                .info
                .as_ref()
                .ok_or("Weapon lacks original info")?;
            if let Some(index) = info.grip_reference() {
                let grip = self
                    .refs
                    .entries
                    .get(usize::from(index))
                    .ok_or("Invalid grip reference")?;
                if grip.unknown != [0.; 3] || grip.offset != [0.; 3] {
                    return Err("Unresolved original grip reference transform".into());
                }
                let anchor = usize::from(grip.bone);
                let hand = match self.slot {
                    ModelSlot::Main => 127,
                    ModelSlot::Sub => 126,
                    _ => return Err("Unresolved ranged grip semantics".into()),
                };
                let hand_ref = &self.refs.entries[hand];
                if hand_ref.unknown != [0.; 3] || hand_ref.offset != [0.; 3] {
                    return Err("Unresolved original hand reference transform".into());
                }
                if anchor == 0 || is_descendant(skeleton, usize::from(hand_ref.bone), anchor) {
                    return Err("Self-referential original grip frame".into());
                }
                // The client copies the declared grip regardless of which
                // joints the mesh uses. Some staff geometry follows a separate
                // animated joint: preserve those source tracks rather than
                // inventing a second grip or rejecting the original binding.
                grips.push((anchor, usize::from(hand_ref.bone)));
            } else if self.slot != ModelSlot::Sub || info.raw[5] != 1 {
                // Observed shields bind directly to the animated arm, without
                // a grip override. Ranged mounts have no verified draw rule yet.
                return Err("Unresolved original weapon draw attachment".into());
            }
        }
        let pose =
            character::original_global_pose(skeleton, local, &grips).map_err(|e| e.to_string())?;
        let mesh = character::pose_mesh(&self.piece.parts, &pose).map_err(|e| e.to_string())?;
        if matches!(draw, DrawState::Drawn)
            && !mesh.indices.as_chunks::<3>().0.iter().any(|ids| {
                let a = glam::Vec3::from_array(mesh.vertices[ids[0] as usize].position);
                let b = glam::Vec3::from_array(mesh.vertices[ids[1] as usize].position);
                let c = glam::Vec3::from_array(mesh.vertices[ids[2] as usize].position);
                (b - a).cross(c - a).length_squared() > 1e-12
            })
        {
            return Err("Drawn original weapon has no nondegenerate triangles".into());
        }
        Ok(mesh)
    }
}

fn is_descendant(skeleton: &formats::skeleton::Skeleton, mut bone: usize, ancestor: usize) -> bool {
    if bone >= skeleton.bones.len() || ancestor >= skeleton.bones.len() {
        return false;
    }
    loop {
        if bone == ancestor {
            return true;
        }
        if bone == 0 {
            return false;
        }
        let parent = usize::from(skeleton.bones[bone].parent);
        if parent >= bone {
            return false;
        }
        bone = parent;
    }
}

/// Fully prepare geometry and materials before the caller replaces a render.
/// Each weapon uses a separate pose: grip changes cannot deform armor, another
/// equipped weapon, companions or NPCs. No retail item mapping is inferred.
pub fn compose(
    body: &original_gear::Prepared,
    weapons: &[(&Weapon, DrawState)],
    request: Pose<'_>,
    phase: f32,
) -> Result<(MeshData, MeshSurface)> {
    if weapons.len() > 3 {
        return Err("Too many weapon proof slots".into());
    }
    let local = match request {
        Pose::Locomotion(state) => body.locomotion_local(state, phase)?,
        Pose::Action(stage) => body.action_local(stage, phase)?,
        Pose::Combat(stage) => {
            if weapons.iter().any(|(w, _)| {
                w.slot == ModelSlot::Main && w.combat_animation() != Some(stage.animation())
            }) {
                return Err("Weapon/combat source mismatch".into());
            }
            body.combat_local(stage, phase)?
        }
    };
    let mut slots = BTreeSet::new();
    let mut mesh = body.mesh_local(&local)?;
    let mut surface = body.surface().clone();
    for (weapon, draw) in weapons {
        if !slots.insert(weapon.slot as u8) {
            return Err("Duplicate weapon proof slot".into());
        }
        let next = weapon.mesh(body, &local, *draw)?;
        if next.vertices.len() != weapon.surface.vertices.len()
            || surface.repeat != weapon.surface.repeat
        {
            return Err("Weapon surface/geometry mismatch".into());
        }
        let vertices = u32::try_from(mesh.vertices.len()).map_err(|_| "Weapon vertex overflow")?;
        let images = u32::try_from(surface.images.len()).map_err(|_| "Weapon texture overflow")?;
        for i in next.indices {
            mesh.indices
                .push(i.checked_add(vertices).ok_or("Weapon index overflow")?);
        }
        mesh.vertices.extend(next.vertices);
        for mut v in weapon.surface.vertices.iter().copied() {
            v.layer = v
                .layer
                .checked_add(images)
                .ok_or("Weapon texture layer overflow")?;
            surface.vertices.push(v);
        }
        surface.images.extend(weapon.surface.images.iter().cloned());
    }
    Ok((mesh, surface))
}

pub struct Evidence {
    pub models: String,
    pub bindings: String,
    pub sources: String,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn safe(value: impl std::fmt::Display) -> String {
    value.to_string().replace(['\t', '\r', '\n'], " ")
}

pub(crate) fn references(root: &Path, race: LookRace) -> Result<References> {
    let skeleton = match original_body::CANDIDATES.iter().find(|(r, _)| *r == race) {
        Some((_, candidate)) => rig_probe::files(*candidate)[0],
        None => crate::original_presentation::SKELETONS
            .iter()
            .find(|(r, _)| *r == race)
            .map(|(_, s)| *s)
            .ok_or("Body outside original weapon research scope")?,
    };
    let bytes = rig_probe::read_source(root, skeleton)?;
    let records = formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())?;
    let records: Vec<_> = records
        .iter()
        .filter(|r| r.declared & 127 == 0x29)
        .collect();
    if records.len() != 1 {
        return Err("Ambiguous original weapon skeleton".into());
    }
    let result = joint_reference::parse_record(&bytes, records[0]).map_err(|e| e.to_string())?;
    if result.entries.len() != 128 {
        return Err("Unsupported original weapon reference count".into());
    }
    Ok(result)
}

/// All influences, including mirrored geometry, resolved by the same decoder
/// as the renderer. A palette entry alone does not establish a used joint.
fn used_bones(parts: &[CharacterMesh], count: usize) -> Result<BTreeSet<usize>> {
    let mut result = BTreeSet::new();
    for part in parts {
        if part.header_words[2] > 1 {
            return Err("Unsupported weapon symmetry".into());
        }
        for mirrored in [false, true] {
            if mirrored && part.header_words[2] == 0 {
                continue;
            }
            for vertex in &part.vertices {
                if !(1..=2).contains(&vertex.influence_count) {
                    return Err("Unsupported weapon influence count".into());
                }
                for raw in vertex
                    .bindings
                    .iter()
                    .take(usize::from(vertex.influence_count))
                {
                    let (bone, _) =
                        character::binding(part, *raw, mirrored).map_err(|e| e.to_string())?;
                    if bone >= count {
                        return Err("Weapon influence outside body skeleton".into());
                    }
                    result.insert(bone);
                }
            }
        }
    }
    Ok(result)
}

fn grip(info: Option<&EquipmentInfo>, refs: &References) -> Result<Option<usize>> {
    info.and_then(EquipmentInfo::grip_reference)
        .map(|index| {
            refs.entries
                .get(usize::from(index))
                .map(|r| usize::from(r.bone))
                .ok_or("Weapon grip reference outside table".into())
        })
        .transpose()
}

/// Enumerates every mapped main/sub/ranged ordinal of the four new bodies.
/// Records missing files, empty stubs and invalid layouts without admitting
/// them or silently turning them into invisible equipment.
pub fn audit(root: &Path) -> Result<Evidence> {
    let (dll, dll_hash) = original_body::read_client(root)?;
    let tables = pc_tables::gear_tables(&dll).map_err(|e| e.to_string())?;
    let files = FileTables::open(root).map_err(|e| e.to_string())?;
    let mut out = Evidence {
        models: "body\tslot\tmodel\tfile_id\tpath\tinfo_hex\tgrip_reference\tgrip_bone\tused_bones\tvertices\tfaces\tstate\n".into(),
        bindings: "body\tslot\tmodel\tbone\tparent\treferences\tmovement_tracks\n".into(),
        sources: format!("path\tbytes\tsha256\n{}\t{}\t{}\n", original_body::CLIENT.path, dll.len(), dll_hash),
    };
    let mut observed = BTreeSet::new();
    for (race, candidate) in original_body::CANDIDATES {
        let rig = rig_probe::load_owned(root, candidate)?;
        let refs = references(root, race)?;
        for source in rig_probe::files(candidate) {
            if observed.insert(source.path.to_owned()) {
                writeln!(
                    out.sources,
                    "{}\t{}\t{}",
                    source.path, source.bytes, source.sha256
                )
                .unwrap();
            }
        }
        let table = &tables[race as usize - 1];
        for slot in [ModelSlot::Main, ModelSlot::Sub, ModelSlot::Ranged] {
            let end: u32 = table.groups(slot).iter().map(|g| g.count).sum();
            if end > 4096 {
                return Err("Weapon model extent exceeds encoded ordinal".into());
            }
            for model in 0..end as u16 {
                let Some(id) = table.resolve(slot, model) else {
                    continue;
                };
                let prefix = format!("{}\t{}\t{model}\t{id}", race as u8, slot as u8);
                let Some(file) = files.resolve(id as usize) else {
                    writeln!(out.models, "{prefix}\t-\t-\t-\t-\t-\t0\t0\tunowned").unwrap();
                    continue;
                };
                let path = file.relative_path();
                let mut inspect = || -> Result<_> {
                    let (bytes, sha) = rig_probe::observe_source(root, &path)?;
                    if observed.insert(path.clone()) {
                        writeln!(out.sources, "{path}\t{}\t{sha}", bytes.len()).unwrap();
                    }
                    let info = equipment_info::collect(&bytes).map_err(|e| e.to_string())?;
                    let parts = formats::skinned::collect(&bytes).map_err(|e| e.to_string())?;
                    let used = used_bones(&parts, rig.skeleton.bones.len())?;
                    let grip = grip(info.as_ref(), &refs)?;
                    character::pose_mesh(
                        &parts,
                        &character::bind_pose(&rig.skeleton).map_err(|e| e.to_string())?,
                    )
                    .map_err(|e| e.to_string())?;
                    Ok((info, parts, used, grip))
                };
                match inspect() {
                    Err(e) => writeln!(
                        out.models,
                        "{prefix}\t{path}\t-\t-\t-\t-\t0\t0\terror:{}",
                        safe(e)
                    )
                    .unwrap(),
                    Ok((info, parts, used, grip)) => {
                        let vertices: usize = parts.iter().map(|p| p.vertices.len()).sum();
                        let faces: usize = parts.iter().map(|p| p.faces.len()).sum();
                        let state = if faces == 0 {
                            "no-faces-not-invisibility-proof"
                        } else if grip.is_some_and(|g| used.len() == 1 && used.contains(&g)) {
                            "single-grip-source-binding"
                        } else {
                            "requires-attachment-analysis"
                        };
                        writeln!(
                            out.models,
                            "{prefix}\t{path}\t{}\t{}\t{}\t{}\t{vertices}\t{faces}\t{state}",
                            info.as_ref().map_or("-".into(), |i| hex(&i.raw)),
                            info.as_ref()
                                .and_then(EquipmentInfo::grip_reference)
                                .map_or("-".into(), |v| v.to_string()),
                            grip.map_or("-".into(), |v| v.to_string()),
                            used.iter()
                                .map(usize::to_string)
                                .collect::<Vec<_>>()
                                .join(",")
                        )
                        .unwrap();
                        for bone in used {
                            let indices = refs
                                .entries
                                .iter()
                                .enumerate()
                                .filter(|(_, r)| usize::from(r.bone) == bone)
                                .map(|(i, _)| i.to_string())
                                .collect::<Vec<_>>()
                                .join(",");
                            let clips = rig
                                .clips
                                .iter()
                                .filter(|m| m.bones.iter().any(|b| b.bone_index as usize == bone))
                                .map(|m| hex(&m.tag))
                                .collect::<Vec<_>>()
                                .join(",");
                            writeln!(
                                out.bindings,
                                "{}\t{}\t{model}\t{bone}\t{}\t{indices}\t{clips}",
                                race as u8, slot as u8, rig.skeleton.bones[bone].parent
                            )
                            .unwrap();
                        }
                    }
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn artifact_policy_covers_only_six_authored_weapons_and_pins_both_cesti() {
        use world_core::artifact_chains::{self, Chain, Piece};
        let mut count = 0;
        for step in artifact_chains::tables() {
            let assignment = artifact_weapon_models(step.item);
            assert_eq!(assignment.is_some(), step.piece == Piece::Weapon);
            let Some(models) = assignment else { continue };
            count += 1;
            assert_eq!(models.paired.is_some(), step.chain == Chain::Monk);
            for (race, _) in original_body::CANDIDATES {
                source(race, ModelSlot::Main, models.main).unwrap();
                if let Some(model) = models.paired {
                    source(race, ModelSlot::Sub, model).unwrap();
                }
            }
        }
        assert_eq!(count, 6);
        for row in world_core::wardrobe::requirements().unwrap() {
            if !row.authored {
                assert!(artifact_weapon_models(row.item).is_none());
            }
        }
    }
    #[test]
    fn closed_manifest_has_distinct_body_slot_ordinals_and_no_item_ids() {
        let mut keys = BTreeSet::new();
        for line in SOURCES.lines().filter(|l| !l.starts_with('#')) {
            let fields: Vec<_> = line.split('\t').collect();
            assert_eq!(fields.len(), 6);
            let body = fields[0].parse::<usize>().unwrap();
            let slot = fields[1].parse::<usize>().unwrap();
            let model = fields[2].parse::<u16>().unwrap();
            assert!((1..=8).contains(&body) && (6..=8).contains(&slot));
            assert!(keys.insert((body, slot, model)));
            let s = source(LookRace::ALL[body - 1], ModelSlot::ALL[slot], model).unwrap();
            assert!(s.bytes > 32 && s.bytes < 8 * 1024 * 1024);
            assert!(s.sha256.len() == 64 && s.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
            assert!(s.path.starts_with("ROM/") && s.path.ends_with(".DAT"));
        }
        assert_eq!(keys.len(), 416 + 4 * 8);
        // re756: 249 is a town resident's weapon now; 4095 is no model.
        assert!(source(LookRace::HumeMale, ModelSlot::Main, 4095).is_err());
        assert!(source(LookRace::TarutaruMale, ModelSlot::Main, 0).is_err());
    }
}
