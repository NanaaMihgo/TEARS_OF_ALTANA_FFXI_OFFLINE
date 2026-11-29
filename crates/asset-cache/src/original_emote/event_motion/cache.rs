//! Complete actual-host PC provider closure in a separate bounded private
//! sidecar. Raw source namespaces survive conversion; a geometry cache alone
//! cannot prove absence. Hashes are consistency, not publisher authentication.
use super::*;
use formats::pc_tables::{LookRace, ModelSlot, MotionCategory};
use std::{io::Read, path::Path};
use world_core::{
    appearance::{BodyKey, Look},
    inventory::Item,
};
const MAGIC: &[u8; 8] = b"FFXIEMP4";
const MAX_FILE: usize = 32 * 1024 * 1024;
const MAX_CACHE: usize = 128 * 1024 * 1024;
/// Distinct owned provider files one cache may carry. The nine nation openings
/// bake more PC banks and gear files than one Windurst route did.
const MAX_SOURCES: usize = 1024;
/// Distinct event motion files one cache may name (re816: 4096; the
/// events cache's 114 zones with Adoulin name 2,076, past the old 2048).
const MAX_EVENT_MOTIONS: usize = 4096;
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ActorKey {
    pub race: u8,
    pub face: u16,
    pub size: u8,
    pub armor: [u16; 5],
    pub weapons: Vec<(u8, u16)>,
    pub rig: [u8; 32],
}
fn race(body: BodyKey) -> LookRace {
    match body {
        BodyKey::HumeMale => LookRace::HumeMale,
        BodyKey::HumeFemale => LookRace::HumeFemale,
        BodyKey::ElvaanMale => LookRace::ElvaanMale,
        BodyKey::ElvaanFemale => LookRace::ElvaanFemale,
        BodyKey::TarutaruMale => LookRace::TarutaruMale,
        BodyKey::TarutaruFemale => LookRace::TarutaruFemale,
        BodyKey::Mithra => LookRace::Mithra,
        BodyKey::Galka => LookRace::Galka,
    }
}
impl ActorKey {
    pub fn selected(
        character: &AnimatedCharacter,
        body: BodyKey,
        look: Look,
        items: [Option<Item>; 8],
        weapons: &[(u8, u16)],
    ) -> Result<Self, String> {
        if !character.is_original() {
            return Err("Named-provider cache requires actual original PC body".into());
        }
        Self::plan(
            body,
            look,
            items,
            weapons,
            character.semantic_rig_identity(),
        )
    }
    fn plan(
        body: BodyKey,
        look: Look,
        items: [Option<Item>; 8],
        weapons: &[(u8, u16)],
        rig: [u8; 32],
    ) -> Result<Self, String> {
        let mut armor = [0; 5];
        for (i, slot) in world_core::item_models::ARMOR.into_iter().enumerate() {
            if let Some(item) = items[i] {
                armor[i] = match world_core::item_models::visual(item, slot, body) {
                    world_core::item_models::Visual::Model(model) => model,
                    _ => return Err("Actual armor has no complete owned provider join".into()),
                };
            }
        }
        let mut weapons = weapons.to_vec();
        weapons.sort();
        weapons.dedup();
        if weapons.len() > 3
            || weapons.iter().any(|(slot, _)| !(6..=8).contains(slot))
            || weapons.windows(2).any(|p| p[0].0 == p[1].0)
        {
            return Err("Unsupported actual weapon provider assembly".into());
        }
        Ok(Self {
            race: race(body) as u8,
            face: look.face_model(),
            size: look.size() as u8,
            armor,
            weapons,
            rig,
        })
    }
}
#[derive(Clone, Debug)]
pub(super) struct Source {
    pub(super) file: u32,
    pub(super) hash: [u8; 32],
    pub(super) bytes: Arc<[u8]>,
}
#[derive(Clone, Debug)]
pub(super) struct Binding {
    pub(super) actor: u32,
    pub(super) key: ActorKey,
    pub(super) movement: u32,
    pub(super) providers: Vec<u32>,
}
#[derive(Clone, Debug, Default)]
pub struct ProviderCache {
    pub(super) sources: Vec<Source>,
    pub(super) bindings: Vec<Binding>,
    pub(super) events: BTreeMap<u32, [u8; 32]>,
    pub(super) creatures: Vec<super::creature::CreatureBinding>,
    /// Area files (SPEC-event-area-task file rule) baked for scenes that reach
    /// an area task; each is also a source.
    pub(super) areas: std::collections::BTreeSet<u32>,
    inert_script: Vec<u8>,
    pub(super) calibration: Vec<u8>,
}
fn read(root: &Path, relative: &str) -> Result<Vec<u8>, String> {
    let path = root
        .join(relative)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !path.starts_with(root) {
        return Err("Provider path escapes owned root".into());
    }
    let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > MAX_FILE as u64 {
        return Err("Provider file exceeds bound".into());
    }
    let mut bytes = vec![];
    std::fs::File::open(&path)
        .map_err(|e| e.to_string())?
        .take(MAX_FILE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() != meta.len() as usize {
        return Err("Provider source changed/grew while read".into());
    }
    Ok(bytes)
}
pub(super) fn selected_motion_parts(
    key: &ActorKey,
    gear: &[formats::pc_tables::GearTable],
    sources: &[Source],
    movement: u32,
) -> Result<(u8, Vec<u32>), String> {
    let table = &gear[usize::from(key.race - 1)];
    let info = |slot, model| -> Result<formats::equipment_info::EquipmentInfo, String> {
        let file = table
            .client_resolve(slot, model)
            .ok_or("Selected metadata model missing")?;
        let bytes = &sources
            .iter()
            .find(|s| s.file == file)
            .ok_or("Selected metadata provider missing")?
            .bytes;
        formats::equipment_info::collect(bytes)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Selected model info absent".to_string())
    };
    let body = info(ModelSlot::Body, key.armor[1])?;
    let garment = match body.raw[9] {
        n @ 0..=2 => n,
        _ => return Err("Unsupported signed Body garment metadata".into()),
    };
    let sub = key
        .weapons
        .iter()
        .find(|(slot, _)| *slot == 7)
        .map_or(0, |(_, model)| *model);
    let shield = info(ModelSlot::Sub, sub)?.raw[5] == 1;
    let mut parts = vec![];
    if garment != 0 {
        parts.push(movement + 2 + u32::from(garment));
    }
    if shield {
        parts.push(movement + 2);
    }
    parts.push(movement + 1);
    Ok((garment, parts))
}
impl ProviderCache {
    /// Only explicit actual appearance rows are selected. No unrelated event
    /// bank is searched; event bytes are separately bound by their full hashes.
    pub fn bake(
        root: &Path,
        events: &crate::events::Events,
        actors: &[u32],
    ) -> Result<Self, String> {
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        let dll = crate::rig_probe::read_source(&root, crate::original_body::CLIENT)?;
        let gear = formats::pc_tables::gear_tables(&dll).map_err(|e| e.to_string())?;
        let movement = formats::pc_tables::motion_table(&dll, MotionCategory::Movement)
            .map_err(|e| e.to_string())?;
        let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
        if actors.len() > 1024 || events.motions.len() > MAX_EVENT_MOTIONS {
            return Err("Provider actor/event census exceeds bound".into());
        }
        let mut result = Self::default();
        let path = tables
            .resolve(formats::event::script_file_id(241) as usize)
            .ok_or("Owned241 script absent")?
            .relative_path();
        result.inert_script = read(&root, &path)?;
        let parsed = formats::event::script::ScriptFile::parse(&result.inert_script)
            .map_err(|e| e.to_string())?;
        if events
            .zone(241)
            .is_none_or(|zone| *zone.data.script != parsed)
        {
            return Err("Event cache241 differs from owned script proof".into());
        }
        for (id, bytes) in &events.motions {
            Scoped::new(bytes)?;
            result.events.insert(*id, sha256(bytes));
        }
        let source = |file: u32, result: &mut Self| -> Result<(), String> {
            if result.sources.iter().any(|s| s.file == file) {
                return Ok(());
            }
            if result.sources.len() >= MAX_SOURCES {
                return Err("Provider source count exceeds bound".into());
            }
            let path = tables
                .resolve(file as usize)
                .ok_or("Owned provider file absent from FTABLE")?
                .relative_path();
            let bytes = read(&root, &path)?;
            Scoped::new(&bytes)?;
            if result.sources.iter().map(|s| s.bytes.len()).sum::<usize>() + bytes.len() > MAX_CACHE
            {
                return Err("Provider sources exceed cache bound".into());
            }
            result.sources.push(Source {
                file,
                hash: sha256(&bytes),
                bytes: bytes.into(),
            });
            Ok(())
        };
        source(0, &mut result)?;
        for &actor in actors {
            if result.bindings.iter().any(|b| b.actor == actor) {
                return Err("Duplicate actor provider binding".into());
            }
            let row = world_core::npc_look::look(actor).ok_or("Actor appearance row absent")?;
            let world_core::npc_look::Appearance::Body { body, look, outfit } = row.appearance
            else {
                return Err("Actor does not have an owned PC appearance".into());
            };
            let race = race(body);
            let index = race as usize - 1;
            let move_file = u32::from(movement.bases[index]);
            source(move_file, &mut result)?;
            let bytes = &result
                .sources
                .iter()
                .find(|s| s.file == move_file)
                .unwrap()
                .bytes;
            let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
            let skeletons = records
                .iter()
                .filter(|r| r.declared & 0x7f == 0x29)
                .collect::<Vec<_>>();
            let [record] = skeletons.as_slice() else {
                return Err("Movement provider needs one actual skeleton".into());
            };
            let skeleton =
                formats::skeleton::parse_record(bytes, record).map_err(|e| e.to_string())?;
            // NPC playback uses the full authored item table, including
            // ordinary weapons. An artifact-only join omits real providers
            // such as Rakoh's spear and cannot certify a ready lookup miss.
            use world_core::{item_models, loadout::Slot};
            let mut weapons = vec![];
            let model = |item, slot| match item_models::visual(item, slot, body) {
                item_models::Visual::Model(model) => Ok(Some(model)),
                item_models::Visual::Invisible => Ok(None),
                item_models::Visual::Fallback => {
                    Err("Selected weapon has no complete owned provider join")
                }
            };
            if let Some(item) = outfit[5] {
                if let Some(main) = model(item, Slot::Main)? {
                    weapons.push((6, main));
                    if let Some(paired) = item_models::paired(item, body) {
                        weapons.push((7, paired));
                    }
                }
            }
            let paired = outfit[5].is_some_and(|item| item_models::paired(item, body).is_some());
            if let Some(item) = outfit[6].filter(|_| !paired) {
                if let Some(sub) = model(item, Slot::Sub)? {
                    weapons.push((7, sub));
                }
            }
            if let Some(item) = outfit[7] {
                if let Some(ranged) = model(item, Slot::Range)? {
                    weapons.push((8, ranged));
                }
            }
            let key = ActorKey::plan(
                body,
                look,
                outfit,
                &weapons,
                crate::creature_semantics::rig_digest(&skeleton),
            )?;
            let mut providers = vec![];
            for slot in ModelSlot::ALL {
                let model = match slot {
                    ModelSlot::Face => key.face,
                    ModelSlot::Head => key.armor[0],
                    ModelSlot::Body => key.armor[1],
                    ModelSlot::Hands => key.armor[2],
                    ModelSlot::Legs => key.armor[3],
                    ModelSlot::Feet => key.armor[4],
                    _ => key
                        .weapons
                        .iter()
                        .find(|(s, _)| *s == slot as u8)
                        .map_or(0, |(_, m)| *m),
                };
                let file = gear[index]
                    .client_resolve(slot, model)
                    .ok_or("Actual model provider ordinal is reserved/unavailable")?;
                source(file, &mut result)?;
                if !providers.contains(&file) {
                    providers.push(file);
                }
            }
            // Explicit host attachment policy: install the actual selected
            // models in ascending slot order, so the latest attachment has
            // lookup priority; then canonical MOVE and resident fallback.
            // This is not an inferred original server appearance packet.
            providers.reverse();
            let (_, parts) = selected_motion_parts(&key, &gear, &result.sources, move_file)?;
            for file in parts {
                source(file, &mut result)?;
                providers.push(file);
            }
            providers.push(move_file);
            providers.push(0);
            result.bindings.push(Binding {
                actor,
                key,
                movement: move_file,
                providers,
            });
        }
        // Cache the selected garment companions beside the provider closure,
        // because the older event cache stores only requested base banks.
        let variants = result
            .bindings
            .iter()
            .map(|b| {
                selected_motion_parts(&b.key, &gear, &result.sources, b.movement).map(|(v, _)| v)
            })
            .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
        let bases = events
            .motions
            .keys()
            .copied()
            .filter(|file| (0..280).any(|id| formats::event::race_motion_file(id) == Some(*file)))
            .collect::<Vec<_>>();
        for base in bases {
            for variant in variants.iter().copied().filter(|v| *v != 0) {
                let file = base + if variant == 1 { 70 } else { 140 };
                source(file, &mut result)?;
                let bytes = &result
                    .sources
                    .iter()
                    .find(|s| s.file == file)
                    .unwrap()
                    .bytes;
                result.events.insert(file, sha256(bytes));
            }
        }
        result.calibration = dll;
        result.sources.sort_by_key(|s| s.file);
        result
            .bindings
            .sort_by(|a, b| (a.actor, &a.key).cmp(&(b.actor, &b.key)));
        result.validate()?;
        Ok(result)
    }
    pub(super) fn validate(&self) -> Result<(), String> {
        let calibration = crate::original_body::CLIENT;
        if self.calibration.len() as u64 != calibration.bytes
            || sha256(&self.calibration) != super::super::sha256_bytes(calibration.sha256)?
        {
            return Err(
                "Provider calibration differs from the exact owned client table source".into(),
            );
        }
        let gear = formats::pc_tables::gear_tables(&self.calibration).map_err(|e| e.to_string())?;
        let movement =
            formats::pc_tables::motion_table(&self.calibration, MotionCategory::Movement)
                .map_err(|e| e.to_string())?;
        const SCRIPT_SHA: [u8; 32] = [
            0x44, 0xe2, 0xe0, 0xff, 0x5a, 0xf4, 0x4a, 0x60, 0x2f, 0xec, 0x00, 0xef, 0x16, 0x44,
            0x69, 0x38, 0xd1, 0x62, 0xb2, 0x65, 0x98, 0xee, 0x7f, 0xb4, 0xe2, 0xce, 0x60, 0xbd,
            0x49, 0xd9, 0x88, 0x38,
        ];
        if self.inert_script.len() != 639640 || sha256(&self.inert_script) != SCRIPT_SHA {
            return Err("Inert participant241 source proof differs".into());
        }
        formats::event::script::ScriptFile::parse(&self.inert_script).map_err(|e| e.to_string())?;
        if self.sources.is_empty()
            || self.sources.len() > MAX_SOURCES
            || self.bindings.len() > 1024
            || self.events.len() > MAX_EVENT_MOTIONS
            || self.sources.iter().map(|s| s.bytes.len()).sum::<usize>() > MAX_CACHE
            || self.sources.windows(2).any(|p| p[0].file >= p[1].file)
            || self
                .bindings
                .windows(2)
                .any(|p| (p[0].actor, &p[0].key) >= (p[1].actor, &p[1].key))
        {
            return Err(format!(
                "Invalid provider cache census/order ({} sources, {} bindings, {} events, {} bytes)",
                self.sources.len(),
                self.bindings.len(),
                self.events.len(),
                self.sources.iter().map(|s| s.bytes.len()).sum::<usize>()
            ));
        }
        for s in &self.sources {
            if s.bytes.is_empty() || s.bytes.len() > MAX_FILE || sha256(&s.bytes) != s.hash {
                return Err("Provider source digest/extent differs".into());
            }
            Scoped::new(&s.bytes)?;
        }
        for b in &self.bindings {
            if b.actor == 0
                || !(1..=8).contains(&b.key.race)
                || b.key.size > 2
                || b.key.face >= 32
                || b.key.rig == [0; 32]
                || b.key.weapons.len() > 3
                || b.key
                    .weapons
                    .iter()
                    .any(|(slot, _)| !(6..=8).contains(slot))
                || b.key.weapons.windows(2).any(|p| p[0].0 >= p[1].0)
                || b.providers.len() < 3
                || b.providers.len() > 16
                || b.providers.last() != Some(&0)
                || b.providers[b.providers.len() - 2] != b.movement
                || b.providers
                    .iter()
                    .any(|id| !self.sources.iter().any(|s| s.file == *id))
            {
                return Err("Incomplete actor provider closure".into());
            }
            let index = usize::from(b.key.race - 1);
            if b.movement != u32::from(movement.bases[index]) {
                return Err(
                    "Provider movement identity differs from calibrated selected race".into(),
                );
            }
            let mut expected = vec![];
            for slot in ModelSlot::ALL {
                let model = match slot {
                    ModelSlot::Face => b.key.face,
                    ModelSlot::Head => b.key.armor[0],
                    ModelSlot::Body => b.key.armor[1],
                    ModelSlot::Hands => b.key.armor[2],
                    ModelSlot::Legs => b.key.armor[3],
                    ModelSlot::Feet => b.key.armor[4],
                    _ => b
                        .key
                        .weapons
                        .iter()
                        .find(|(s, _)| *s == slot as u8)
                        .map_or(0, |(_, m)| *m),
                };
                let file = gear[index]
                    .client_resolve(slot, model)
                    .ok_or("Selected calibrated model ordinal unavailable")?;
                if !expected.contains(&file) {
                    expected.push(file);
                }
            }
            expected.reverse();
            expected.extend(selected_motion_parts(&b.key, &gear, &self.sources, b.movement)?.1);
            expected.push(b.movement);
            expected.push(0);
            if b.providers != expected {
                return Err(
                    "Provider list omits/reorders the actual calibrated appearance closure".into(),
                );
            }
            let source = &self
                .sources
                .iter()
                .find(|s| s.file == b.movement)
                .unwrap()
                .bytes;
            let records = formats::rom::walk_chunks(source).map_err(|e| e.to_string())?;
            let records = records
                .iter()
                .filter(|r| r.declared & 0x7f == 0x29)
                .collect::<Vec<_>>();
            let [record] = records.as_slice() else {
                return Err("Provider skeleton census differs".into());
            };
            let rig = formats::skeleton::parse_record(source, record).map_err(|e| e.to_string())?;
            if crate::creature_semantics::rig_digest(&rig) != b.key.rig {
                return Err("Provider movement rig digest differs".into());
            }
        }
        self.validate_creatures()?;
        if self.areas.len() > 16
            || self
                .areas
                .iter()
                .any(|f| !self.sources.iter().any(|s| s.file == *f))
        {
            return Err("Area provider files exceed bound or lack their source".into());
        }
        Ok(())
    }
    /// Add the area files of `areas` (area ids) as sources.
    pub fn add_areas(&mut self, root: &Path, areas: &[u32]) -> Result<(), String> {
        if areas.is_empty() {
            return Ok(());
        }
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
        let mut next = self.clone();
        for &area in areas {
            let file = super::catalog::area_file(area);
            next.add_source(&root, &tables, file)?;
            next.add_source(&root, &tables, 0)?;
            next.areas.insert(file);
        }
        next.sources.sort_by_key(|s| s.file);
        next.validate()?;
        *self = next;
        Ok(())
    }
    /// The baked file of `area`, or an error when this cache was not baked
    /// for it (an area task in an unplanned area is never silently skipped).
    pub fn area_source(&self, area: u32) -> Result<&[u8], String> {
        let file = super::catalog::area_file(area);
        if !self.areas.contains(&file) {
            return Err(format!(
                "Area {area} file {file} is not in the provider cache"
            ));
        }
        self.sources
            .iter()
            .find(|s| s.file == file)
            .map(|s| &s.bytes[..])
            .ok_or_else(|| "Area provider source absent".into())
    }
    /// The skeleton source of a bound actor: a PC binding's MOVE file or a
    /// creature's model file.
    pub fn skeleton_source(&self, actor: u32) -> Option<&[u8]> {
        let file = self
            .bindings
            .iter()
            .find(|b| b.actor == actor)
            .map(|b| b.movement)
            .or_else(|| {
                self.creatures
                    .iter()
                    .find(|b| b.actor == actor)
                    .map(|b| b.file)
            })?;
        self.sources
            .iter()
            .find(|s| s.file == file)
            .map(|s| &s.bytes[..])
    }
    /// The selected race (1-8) of a bound PC actor.
    pub fn actor_race(&self, actor: u32) -> Option<u8> {
        self.bindings
            .iter()
            .find(|b| b.actor == actor)
            .map(|b| b.key.race)
    }
    /// The resident system bank (file 0), when baked.
    pub fn resident(&self) -> Option<&[u8]> {
        self.sources
            .iter()
            .find(|s| s.file == 0)
            .map(|s| &s.bytes[..])
    }
    pub fn validate_event_source(&self, data: &engine::event::ZoneData) -> Result<(), String> {
        if data.zone == 241 {
            let parsed = formats::event::script::ScriptFile::parse(&self.inert_script)
                .map_err(|e| e.to_string())?;
            if *data.script != parsed {
                return Err("Event241 differs from source-bound provider/inert scope".into());
            }
        }
        Ok(())
    }
    pub fn inert_participant(
        &self,
        data: &engine::event::ZoneData,
        event: u16,
        actor: u32,
    ) -> Result<bool, String> {
        if data.zone != 241
            || !matches!(event, 137 | 145)
            || !(0x010f1019..=0x010f1021).contains(&actor)
        {
            return Ok(false);
        }
        self.validate()?;
        let parsed = formats::event::script::ScriptFile::parse(&self.inert_script)
            .map_err(|e| e.to_string())?;
        if *data.script != parsed {
            return Err("Inert participant source is not the certified241 script".into());
        }
        let block = parsed
            .block(actor)
            .ok_or("Inert participant block missing")?;
        let entry = block
            .entry_for(event)
            .and_then(|index| block.entries.get(index))
            .ok_or("Inert participant joining entry missing")?;
        if block.code.get(usize::from(entry.offset)) != Some(&0) {
            return Err("Inert participant entry has active work".into());
        }
        Ok(true)
    }
    /// Every actor (PC and creature) this cache binds, for coverage checks.
    pub fn actors(&self) -> std::collections::BTreeSet<u32> {
        self.bindings
            .iter()
            .map(|b| b.actor)
            .chain(self.creatures.iter().map(|b| b.actor))
            .collect()
    }
    pub fn bind(&self, actor: u32, key: &ActorKey) -> Result<ActorProviders, String> {
        self.validate()?;
        let binding = self
            .bindings
            .iter()
            .find(|b| b.actor == actor && b.key == *key)
            .ok_or_else(|| {
                format!("Actual actor{actor:08x} selected key omitted from provider cache: {key:?}")
            })?;
        let base = binding
            .providers
            .iter()
            .map(|file| {
                let s = self.sources.iter().find(|s| s.file == *file).unwrap();
                (*file, s.bytes.clone())
            })
            .collect();
        Ok(ActorProviders {
            key: ProviderKey::Pc(key.clone()),
            base,
            attached: vec![],
            allowed: self.events.clone(),
            garment: selected_motion_parts(
                key,
                &formats::pc_tables::gear_tables(&self.calibration).map_err(|e| e.to_string())?,
                &self.sources,
                binding.movement,
            )?
            .0,
            companions: self
                .sources
                .iter()
                .filter(|s| self.events.get(&s.file) == Some(&s.hash))
                .map(|s| (s.file, s.bytes.clone()))
                .collect(),
            ready: true,
            // Actor-owned action children resolve in the resident system bank.
            resident: self
                .sources
                .iter()
                .find(|s| s.file == 0)
                .map(|s| s.bytes.clone()),
        })
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut w = W(MAGIC.to_vec());
        w.n(self.sources.len())?;
        for s in &self.sources {
            w.u(s.file);
            w.raw(&s.hash);
            w.bytes(&s.bytes)?;
        }
        w.n(self.bindings.len())?;
        for b in &self.bindings {
            w.u(b.actor);
            w.key(&b.key)?;
            w.u(b.movement);
            w.n(b.providers.len())?;
            for f in &b.providers {
                w.u(*f);
            }
        }
        w.n(self.creatures.len())?;
        for b in &self.creatures {
            w.u(b.actor);
            w.bytes(b.name.as_bytes())?;
            w.u(u32::from(b.key.model));
            w.raw(&b.key.presentation.to_le_bytes());
            w.raw(&b.key.rig);
            w.u(b.file);
        }
        w.n(self.events.len())?;
        for (f, h) in &self.events {
            w.u(*f);
            w.raw(h);
        }
        w.n(self.areas.len())?;
        for f in &self.areas {
            w.u(*f);
        }
        w.bytes(&self.inert_script)?;
        w.bytes(&self.calibration)?;
        if w.0.len() > MAX_CACHE {
            return Err("Encoded provider cache exceeds bound".into());
        }
        let digest = sha256(&w.0);
        w.raw(&digest);
        Ok(w.0)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 40
            || bytes.len() > MAX_CACHE + 32
            || ![&MAGIC[..], b"FFXIEMP3", b"FFXIEMP2"].contains(&&bytes[..8])
            || sha256(&bytes[..bytes.len() - 32]) != bytes[bytes.len() - 32..]
        {
            return Err("Provider cache framing/checksum differs".into());
        }
        let version4 = &bytes[..8] == MAGIC;
        let version3 = version4 || &bytes[..8] == b"FFXIEMP3";
        let mut r = R {
            b: &bytes[..bytes.len() - 32],
            at: 8,
        };
        let mut result = Self::default();
        for _ in 0..r.n(MAX_SOURCES)? {
            let file = r.u()?;
            let hash = r.array()?;
            let data = r.bytes(MAX_FILE)?;
            result.sources.push(Source {
                file,
                hash,
                bytes: data.into(),
            });
        }
        for _ in 0..r.n(1024)? {
            let actor = r.u()?;
            let key = r.key()?;
            let movement = r.u()?;
            let mut providers = vec![];
            for _ in 0..r.n(16)? {
                providers.push(r.u()?);
            }
            result.bindings.push(Binding {
                actor,
                key,
                movement,
                providers,
            });
        }
        // Existing complete PC-only caches remain readable; their original
        // validation still proves only those selected actors, never non-PC or
        // the whole catalog. New writes use the explicit v3 binding section.
        for _ in 0..if version3 { r.n(1024)? } else { 0 } {
            let actor = r.u()?;
            let name = std::str::from_utf8(r.bytes(256)?)
                .map_err(|_| "Non-PC name encoding")?
                .to_string();
            let model = u16::try_from(r.u()?).map_err(|_| "Non-PC model range")?;
            let presentation = u64::from_le_bytes(r.take(8)?.try_into().unwrap());
            let rig = r.array()?;
            let file = r.u()?;
            result.creatures.push(super::creature::CreatureBinding {
                actor,
                name,
                key: CreatureKey {
                    model,
                    presentation,
                    rig,
                },
                file,
            });
        }
        for _ in 0..r.n(MAX_EVENT_MOTIONS)? {
            let f = r.u()?;
            if result.events.insert(f, r.array()?).is_some() {
                return Err("Duplicate event-provider hash".into());
            }
        }
        // v4 adds the area-file section; earlier caches have no areas.
        for _ in 0..if version4 { r.n(16)? } else { 0 } {
            if !result.areas.insert(r.u()?) {
                return Err("Duplicate area provider".into());
            }
        }
        result.inert_script = r.bytes(16 * 1024 * 1024)?.to_vec();
        result.calibration = r.bytes(4 * 1024 * 1024)?.to_vec();
        if r.at != r.b.len() {
            return Err("Trailing provider data".into());
        }
        result.validate()?;
        Ok(result)
    }
    pub(super) fn add_source(
        &mut self,
        root: &Path,
        tables: &formats::ftable::FileTables,
        file: u32,
    ) -> Result<(), String> {
        if self.sources.iter().any(|s| s.file == file) {
            return Ok(());
        }
        if self.sources.len() >= MAX_SOURCES {
            return Err("Provider source count exceeds bound".into());
        }
        let relative = tables
            .resolve(file as usize)
            .ok_or("Provider file absent")?
            .relative_path();
        let bytes = read(root, &relative)?;
        Scoped::new(&bytes)?;
        if self.sources.iter().map(|s| s.bytes.len()).sum::<usize>() + bytes.len() > MAX_CACHE {
            return Err("Provider sources exceed cache bound".into());
        }
        self.sources.push(Source {
            file,
            hash: sha256(&bytes),
            bytes: bytes.into(),
        });
        Ok(())
    }
    pub fn read(path: &Path) -> Result<Self, String> {
        let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
        if !meta.is_file() || meta.len() > MAX_CACHE as u64 + 32 {
            return Err("Provider sidecar exceeds bound".into());
        }
        let mut b = vec![];
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(MAX_CACHE as u64 + 33)
            .read_to_end(&mut b)
            .map_err(|e| e.to_string())?;
        Self::decode(&b)
    }
    pub fn report(&self) -> Result<String, String> {
        self.validate()?;
        let hex = |hash: [u8; 32]| {
            hash.iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        };
        let mut out=format!("FFXIEMP4 complete actual-host selected provider closure. Integrity, not publisher authentication. Model ordering is explicit engine attachment policy; original server appearance/extra attachments are not inferred.\ncalibration={} script241={}\n",hex(sha256(&self.calibration)),hex(sha256(&self.inert_script)));
        for binding in &self.bindings {
            out.push_str(&format!(
                "actor{:08x} selected={:?} MOVE={}\n",
                binding.actor, binding.key, binding.movement
            ));
            for file in &binding.providers {
                let source = self.sources.iter().find(|s| s.file == *file).unwrap();
                out.push_str(&format!(
                    " provider={} bytes={} SHA256={}\n",
                    file,
                    source.bytes.len(),
                    hex(source.hash)
                ));
            }
        }
        for binding in &self.creatures {
            out.push_str(&format!(
                "nonpc actor{:08x} name={:?} model={} presentation={:016x} source={} rig={}\n",
                binding.actor,
                binding.name,
                binding.key.model,
                binding.key.presentation,
                binding.file,
                hex(binding.key.rig)
            ));
        }
        for (file, hash) in &self.events {
            out.push_str(&format!(
                "allowed event bank={} SHA256={}\n",
                file,
                hex(*hash)
            ));
        }
        Ok(out)
    }
    pub fn write_new(&self, path: &Path) -> Result<(), String> {
        use std::io::Write;
        let b = self.encode()?;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        f.write_all(&b)
            .and_then(|_| f.sync_all())
            .map_err(|e| e.to_string())
    }
}
struct W(Vec<u8>);
impl W {
    fn raw(&mut self, b: &[u8]) {
        self.0.extend(b)
    }
    fn u(&mut self, v: u32) {
        self.raw(&v.to_le_bytes())
    }
    fn n(&mut self, n: usize) -> Result<(), String> {
        self.u(u32::try_from(n).map_err(|_| "Provider length overflow")?);
        Ok(())
    }
    fn bytes(&mut self, b: &[u8]) -> Result<(), String> {
        self.n(b.len())?;
        self.raw(b);
        Ok(())
    }
    fn key(&mut self, k: &ActorKey) -> Result<(), String> {
        self.u(k.race.into());
        self.u(k.face.into());
        self.u(k.size.into());
        for a in k.armor {
            self.u(a.into());
        }
        self.n(k.weapons.len())?;
        for (s, m) in &k.weapons {
            self.u((*s).into());
            self.u((*m).into());
        }
        self.raw(&k.rig);
        Ok(())
    }
}
struct R<'a> {
    b: &'a [u8],
    at: usize,
}
impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).ok_or("Provider offset overflow")?;
        let b = self.b.get(self.at..end).ok_or("Truncated provider cache")?;
        self.at = end;
        Ok(b)
    }
    fn u(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn n(&mut self, max: usize) -> Result<usize, String> {
        let n = self.u()? as usize;
        if n > max {
            return Err("Provider count exceeds bound".into());
        }
        Ok(n)
    }
    fn array(&mut self) -> Result<[u8; 32], String> {
        Ok(self.take(32)?.try_into().unwrap())
    }
    fn bytes(&mut self, max: usize) -> Result<&'a [u8], String> {
        let n = self.n(max)?;
        self.take(n)
    }
    fn key(&mut self) -> Result<ActorKey, String> {
        let race = u8::try_from(self.u()?).map_err(|_| "Race overflow")?;
        let face = u16::try_from(self.u()?).map_err(|_| "Face overflow")?;
        let size = u8::try_from(self.u()?).map_err(|_| "Size overflow")?;
        let mut armor = [0; 5];
        for a in &mut armor {
            *a = u16::try_from(self.u()?).map_err(|_| "Armor overflow")?;
        }
        let mut weapons = vec![];
        for _ in 0..self.n(3)? {
            weapons.push((
                u8::try_from(self.u()?).map_err(|_| "Slot overflow")?,
                u16::try_from(self.u()?).map_err(|_| "Model overflow")?,
            ));
        }
        let rig = self.array()?;
        Ok(ActorKey {
            race,
            face,
            size,
            armor,
            weapons,
            rig,
        })
    }
}
