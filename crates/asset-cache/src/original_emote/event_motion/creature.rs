//! Explicit non-PC source-model joins. The bind topology is checked
//! against the selected source model, never inferred from a track extent.
use super::*;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreatureKey {
    pub model: u16,
    pub presentation: u64,
    pub rig: [u8; 32],
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProviderKey {
    Pc(ActorKey),
    Creature(CreatureKey),
}
impl ProviderKey {
    pub fn rig(&self) -> [u8; 32] {
        match self {
            Self::Pc(key) => key.rig,
            Self::Creature(key) => key.rig,
        }
    }
    pub fn body_policy(&self) -> BodyPolicy {
        match self {
            Self::Pc(_) => BodyPolicy::Pc,
            Self::Creature(_) => BodyPolicy::NonPc,
        }
    }
}
impl CreatureKey {
    pub fn selected(
        entity: u32,
        name: &str,
        rig: &crate::creature::Creature,
    ) -> Result<Self, String> {
        let rows = crate::monster_models::table()?;
        let exact = format!("entity:{entity:08x}");
        let row = crate::monster_models::lookup(&rows, &exact)
            .or_else(|| crate::monster_models::lookup(&rows, name))
            .ok_or("Actual non-PC actor has no explicit source model mapping")?;
        let model = row
            .model
            .ok_or("Converted-only non-PC model lacks source provider binding")?;
        // The key names the rig by the fingerprint the table records (the
        // reference install's). A model file a patch changed converts to
        // another (the rig is rebuilt from the install, its registry row
        // keeps the recorded one); the bind topology below, read from the
        // same install's source model, is what binds the routines.
        let _ = rig.identity()?;
        Ok(Self {
            model,
            presentation: row.identity,
            rig: rig.event_character().semantic_rig_identity(),
        })
    }
}

/// The monster table's row of non-PC event actor `actor` (`entity:` row,
/// else its name's), converted from the install without the recorded
/// fingerprint check (`monster_models::Row::load_any`): `Err` when the
/// install cannot give the rig at all.
pub fn event_creature_rig(
    root: &std::path::Path,
    events: &crate::events::Events,
    actor: u32,
) -> Result<crate::creature::Creature, String> {
    let rows = crate::monster_models::table()?;
    let zone = (actor >> 12) & 0xfff;
    let name = events
        .zone(zone)
        .and_then(|z| z.names.get(&actor))
        .cloned()
        .unwrap_or_default();
    let row = crate::monster_models::lookup(&rows, &format!("entity:{actor:08x}"))
        .or_else(|| crate::monster_models::lookup(&rows, &name))
        .ok_or("Non-PC catalog entity has no explicit model row")?;
    row.load_any(root, std::path::Path::new("."))
}
#[derive(Clone, Debug)]
pub(super) struct CreatureBinding {
    pub actor: u32,
    pub name: String,
    pub key: CreatureKey,
    pub file: u32,
}
impl ProviderCache {
    pub fn selected_creature(
        &self,
        actor: u32,
        rig: &crate::creature::Creature,
    ) -> Result<CreatureKey, String> {
        let binding = self
            .creatures
            .iter()
            .find(|b| b.actor == actor)
            .ok_or("Non-PC entity omitted from provider cache")?;
        let key = CreatureKey::selected(actor, &binding.name, rig)?;
        if key != binding.key {
            return Err("Actual non-PC rig differs from source provider binding".into());
        }
        Ok(key)
    }

    pub fn bind_creature(&self, actor: u32, key: &CreatureKey) -> Result<ActorProviders, String> {
        self.validate()?;
        let binding = self
            .creatures
            .iter()
            .find(|b| b.actor == actor && b.key == *key)
            .ok_or("Actual non-PC actor/source model omitted from provider cache")?;
        let source = self
            .sources
            .iter()
            .find(|s| s.file == binding.file)
            .ok_or("Non-PC source provider unavailable")?;
        Ok(ActorProviders {
            key: ProviderKey::Creature(key.clone()),
            base: vec![(source.file, source.bytes.clone())],
            attached: vec![],
            allowed: self.events.clone(),
            garment: 0,
            companions: Default::default(),
            ready: true,
            // Actor-owned action children resolve in the resident system bank.
            resident: self
                .sources
                .iter()
                .find(|s| s.file == 0)
                .map(|s| s.bytes.clone()),
        })
    }
    /// Offline only. Source-model rows and converted identity are checked
    /// together before the complete original model namespace is cached.
    pub fn add_creatures(
        &mut self,
        root: &std::path::Path,
        events: &crate::events::Events,
        actors: &[u32],
    ) -> Result<(), String> {
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
        let rows = crate::monster_models::table()?;
        let mut next = self.clone();
        for &actor in actors {
            if next.creatures.iter().any(|b| b.actor == actor) {
                continue;
            }
            let zone = (actor >> 12) & 0xfff;
            let name = events
                .zone(zone)
                .and_then(|z| z.names.get(&actor))
                .cloned()
                .unwrap_or_default();
            let exact = format!("entity:{actor:08x}");
            let row = crate::monster_models::lookup(&rows, &exact)
                .or_else(|| crate::monster_models::lookup(&rows, &name))
                .ok_or("Non-PC catalog entity has no explicit model row")?;
            let model = row
                .model
                .ok_or("Non-PC cached-only row needs a source provider manifest")?;
            let file = 1300 + u32::from(model);
            let relative = tables
                .resolve(file as usize)
                .ok_or("Non-PC source file absent")?
                .relative_path();
            if relative != row.source {
                return Err("Selected non-PC source slot/path differs".into());
            }
            // A changed model file is rebuilt (`CreatureKey::selected`).
            let rig = row.load_any(&root, std::path::Path::new("."))?;
            let key = CreatureKey::selected(actor, &name, &rig)?;
            next.add_source(&root, &tables, file)?;
            next.add_source(&root, &tables, 0)?;
            next.creatures.push(CreatureBinding {
                actor,
                name,
                key,
                file,
            });
        }
        next.creatures.sort_by_key(|b| b.actor);
        next.sources.sort_by_key(|s| s.file);
        next.validate()?;
        *self = next;
        Ok(())
    }
    pub(super) fn validate_creatures(&self) -> Result<(), String> {
        if self.creatures.len() > 1024
            || self.creatures.windows(2).any(|p| p[0].actor >= p[1].actor)
        {
            return Err("Non-PC provider bindings exceed bound/order".into());
        }
        let rows = crate::monster_models::table()?;
        for binding in &self.creatures {
            let exact = format!("entity:{:08x}", binding.actor);
            let row = crate::monster_models::lookup(&rows, &exact)
                .or_else(|| crate::monster_models::lookup(&rows, &binding.name))
                .ok_or("Non-PC binding lost its explicit source row")?;
            if row.model != Some(binding.key.model)
                || row.identity != binding.key.presentation
                || binding.file != 1300 + u32::from(binding.key.model)
            {
                return Err("Non-PC source/presentation binding differs".into());
            }
            let source = self
                .sources
                .iter()
                .find(|s| s.file == binding.file)
                .ok_or("Non-PC source closure incomplete")?;
            let records = formats::rom::walk_chunks(&source.bytes).map_err(|e| e.to_string())?;
            let skeletons = records
                .iter()
                .filter(|r| r.declared & 0x7f == 0x29)
                .collect::<Vec<_>>();
            let [record] = skeletons.as_slice() else {
                return Err("Non-PC source skeleton ambiguous/absent".into());
            };
            let skeleton = formats::skeleton::parse_record(&source.bytes, record)
                .map_err(|e| e.to_string())?;
            if crate::creature_semantics::rig_digest(&skeleton) != binding.key.rig {
                return Err("Non-PC converted bind topology differs from source model".into());
            }
        }
        Ok(())
    }
}
