//! Explicit provider plans for actual selected player appearances. Selection
//! comes from the real avatar; no default player body/gear is manufactured.
use super::*;
use formats::pc_tables::{ModelSlot, MotionCategory};
impl ProviderCache {
    pub fn add_player(&mut self, root: &std::path::Path, key: &ActorKey) -> Result<(), String> {
        self.add_selected_pc(root, formats::event::PLAYER_ACTOR, key)
    }
    pub fn add_selected_pc(
        &mut self,
        root: &std::path::Path,
        actor: u32,
        key: &ActorKey,
    ) -> Result<(), String> {
        if !(1..=8).contains(&key.race) || actor == 0 {
            return Err("Invalid explicit PC provider plan".into());
        }
        if self
            .bindings
            .iter()
            .any(|b| b.actor == actor && b.key == *key)
        {
            return Ok(());
        }
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
        let gear = formats::pc_tables::gear_tables(&self.calibration).map_err(|e| e.to_string())?;
        let movement = u32::from(
            formats::pc_tables::motion_table(&self.calibration, MotionCategory::Movement)
                .map_err(|e| e.to_string())?
                .bases[usize::from(key.race - 1)],
        );
        let mut next = self.clone();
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
                    .map_or(0, |(_, model)| *model),
            };
            let file = gear[usize::from(key.race - 1)]
                .client_resolve(slot, model)
                .ok_or("Selected actual PC model lacks provider slot")?;
            next.add_source(&root, &tables, file)?;
            if !providers.contains(&file) {
                providers.push(file);
            }
        }
        providers.reverse();
        let (garment, parts) =
            super::cache::selected_motion_parts(key, &gear, &next.sources, movement)?;
        for file in parts {
            next.add_source(&root, &tables, file)?;
            providers.push(file);
        }
        for file in [movement, 0] {
            next.add_source(&root, &tables, file)?;
            providers.push(file);
        }
        // Eligible race companions use the same Body metadata as this key.
        if garment != 0 {
            let bases = next
                .events
                .keys()
                .copied()
                .filter(|file| {
                    (0..280).any(|id| formats::event::race_motion_file(id) == Some(*file))
                })
                .collect::<Vec<_>>();
            for base in bases {
                let file = base + if garment == 1 { 70 } else { 140 };
                next.add_source(&root, &tables, file)?;
                let source = next.sources.iter().find(|s| s.file == file).unwrap();
                next.events.insert(file, source.hash);
            }
        }
        next.bindings.push(super::cache::Binding {
            actor,
            key: key.clone(),
            movement,
            providers,
        });
        next.bindings
            .sort_by(|a, b| (a.actor, &a.key).cmp(&(b.actor, &b.key)));
        next.sources.sort_by_key(|s| s.file);
        // This re-derives the actual MOVE skeleton and compares full rig hash.
        next.validate()?;
        *self = next;
        Ok(())
    }
}
