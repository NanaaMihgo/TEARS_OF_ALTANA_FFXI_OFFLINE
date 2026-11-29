//! Small explicit area shop sidecar; no shop policy is inferred from client names.
use std::{fs::File, io::Read, path::Path};
use world_core::{area::Definition as Area, area_shop::Definition};
pub fn read(path: &Path, area: &Area) -> Result<Definition, String> {
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|e| format!("Open area shop definition: {e}"))?
        .take(world_core::area_shop::MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Read bounded area shop definition: {e}"))?;
    Definition::decode(&bytes, area)
}
pub fn write(path: &Path, definition: &Definition) -> Result<(), String> {
    crate::area::write_payload(path, &definition.encode())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checked_shop_is_private_exclusive_and_bounded() {
        use world_core::{
            area::{Actor, Binding, Role},
            area_shop::Offer,
        };
        let area = Area::new(
            Binding {
                scene: 71,
                area_ordinal: 110,
                entity_slot: 6830,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: 0x106e00b,
                source_row: 1,
                name: "Fixture".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
        )
        .unwrap();
        let def = Definition::new(
            &area,
            0x106e00b,
            vec![Offer {
                item: world_core::inventory::Item::TrainingSalve,
                buy: 5,
                sell: 0,
            }],
        )
        .unwrap();
        let directory = std::env::temp_dir().join(format!(
            "ffxi-area-shop-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join("area.shop");
        write(&path, &def).unwrap();
        assert_eq!(read(&path, &area).unwrap(), def);
        assert!(write(&path, &def).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), def.encode());
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        std::fs::write(&path, vec![0; world_core::area_shop::MAX_BYTES + 1]).unwrap();
        assert!(read(&path, &area).is_err());
        std::fs::remove_dir_all(directory).unwrap();
    }
}
