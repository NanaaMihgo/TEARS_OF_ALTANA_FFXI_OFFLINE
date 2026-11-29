//! Small authored objective sidecar. No quest rules are inferred from names.
use std::{fs::File, io::Read, path::Path};
use world_core::{area::Definition as Area, area_objective::Definition};

pub fn read(path: &Path, area: &Area) -> Result<Definition, String> {
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|e| format!("Open objective definition: {e}"))?
        .take(world_core::area_objective::MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Read bounded objective definition: {e}"))?;
    Definition::decode(&bytes, area)
}

/// Publish exclusively, using the same private temporary-file path as areas.
pub fn write(path: &Path, definition: &Definition) -> Result<(), String> {
    crate::area::write_payload(path, &definition.encode())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_read_and_exclusive_publication_preserve_checked_definition() {
        use world_core::area::{Actor, Binding, Role};
        let area = Area::new(
            Binding {
                scene: 71,
                area_ordinal: 110,
                entity_slot: 6830,
                entity_source: 91,
                area_source: 92,
            },
            [(0x106e00b, Role::Hostile), (0x106e25a, Role::Interactable)]
                .into_iter()
                .enumerate()
                .map(|(row, (id, role))| Actor {
                    id,
                    source_row: row as u32 + 1,
                    name: format!("Fixture {row}"),
                    home: glam::Vec3::new(row as f32 * 4., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role,
                })
                .collect(),
        )
        .unwrap();
        let def = Definition::new(&area, 0x106e25a, vec![0x106e00b], 2, 75).unwrap();
        let dir = std::env::temp_dir().join(format!(
            "ffxi-objective-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("plan.objective");
        write(&path, &def).unwrap();
        assert_eq!(read(&path, &area).unwrap(), def);
        let bytes = std::fs::read(&path).unwrap();
        assert!(write(&path, &def).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        std::fs::write(&path, vec![0; world_core::area_objective::MAX_BYTES + 1]).unwrap();
        assert!(read(&path, &area).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
