//! Read-only typed census of candidate actor families from an owned install.
//! Prefixes are discovery labels, not asserted creature identities or mappings.
fn main() {
    let root = std::path::PathBuf::from(std::env::var_os("FFXI_DATA_DIR").expect("FFXI_DATA_DIR"))
        .canonicalize()
        .unwrap();
    let census = formats::families::classify_install(&root).unwrap();
    for argument in std::env::args().skip(1) {
        let prefix = formats::families::FamilyPrefix(
            argument
                .as_bytes()
                .try_into()
                .expect("four-byte family prefix"),
        );
        let Some(entries) = census.index.family(&prefix) else {
            println!("{prefix}: absent");
            continue;
        };
        println!("family={prefix} files={}", entries.len());
        for entry in entries.iter().take(12) {
            let path = root.join(entry.relative_path()).canonicalize().unwrap();
            assert!(path.starts_with(&root));
            let bytes = std::fs::read(path).unwrap();
            println!(
                "slot={} path={} bytes={}",
                entry.slot,
                entry.relative_path(),
                bytes.len()
            );
            match formats::skeleton::collect(&bytes) {
                Ok(skeletons) => {
                    for skeleton in skeletons {
                        println!(
                            "  skeleton {:?} bones={}",
                            String::from_utf8_lossy(&skeleton.tag),
                            skeleton.bones.len()
                        );
                    }
                }
                Err(error) => println!("  skeleton error: {error}"),
            }
            match formats::skinned::collect(&bytes) {
                Ok(parts) => {
                    for part in parts {
                        println!(
                            "  part {:?} vertices={} faces={} headers={:?} palette={}",
                            String::from_utf8_lossy(&part.tag),
                            part.vertices.len(),
                            part.faces.len(),
                            part.header_words,
                            part.bone_palette.len()
                        );
                    }
                }
                Err(error) => println!("  mesh error: {error}"),
            }
            match formats::motion::collect(&bytes) {
                Ok(clips) => {
                    for clip in clips {
                        println!(
                            "  clip {:?} frames={} bones={}",
                            String::from_utf8_lossy(&clip.tag),
                            clip.frame_count,
                            clip.bones.len()
                        );
                    }
                }
                Err(error) => println!("  motion error: {error}"),
            }
            match formats::texture::textures(&bytes) {
                Ok(images) => {
                    for image in images {
                        println!(
                            "  image {:?} {}x{}",
                            String::from_utf8_lossy(&image.name),
                            image.width,
                            image.height
                        );
                    }
                }
                Err(error) => println!("  image error: {error}"),
            }
        }
    }
}
