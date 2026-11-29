//! Read-only comparison of the two observed Hume head candidates.
//! Counts alone do not establish interchangeable geometry or texture mapping.
fn main() {
    let root = std::path::PathBuf::from(std::env::var_os("FFXI_DATA_DIR").expect("FFXI_DATA_DIR"))
        .canonicalize()
        .unwrap();
    let read = |relative: &str| {
        let path = root.join(relative).canonicalize().unwrap();
        assert!(path.starts_with(&root));
        std::fs::read(path).unwrap()
    };
    let base = read("ROM/27/100.DAT");
    let alternate = read("ROM/27/99.DAT");
    let a = formats::skinned::collect(&base).unwrap();
    let b = formats::skinned::collect(&alternate).unwrap();
    assert_eq!(a.len(), b.len(), "different part counts");
    for (index, (a, b)) in a.iter().zip(&b).enumerate() {
        println!(
            "part {index}: tag={} header={} palette={} vertices={} face_count={} tail={}",
            a.tag == b.tag,
            a.header_words == b.header_words,
            a.bone_palette == b.bone_palette,
            a.vertices == b.vertices,
            a.faces.len() == b.faces.len(),
            a.trailing_bytes == b.trailing_bytes,
        );
        let mut geometry_a = a.clone();
        let mut geometry_b = b.clone();
        // File offsets are container locations, not mesh properties.
        geometry_a.record_offset = 0;
        geometry_b.record_offset = 0;
        for face in &mut geometry_a.faces {
            face.texture = None;
        }
        for face in &mut geometry_b.faces {
            face.texture = None;
        }
        println!(
            "  equal_except_texture_and_file_offset={}",
            geometry_a == geometry_b
        );
        for (index, (a, b)) in a.faces.iter().zip(&b.faces).enumerate() {
            if a.indices != b.indices
                || a.uv != b.uv
                || a.material != b.material
                || a.color != b.color
            {
                println!(
                    "  first differing face {index}: indices={} uv={} material={} color={}",
                    a.indices == b.indices,
                    a.uv == b.uv,
                    a.material == b.material,
                    a.color == b.color
                );
                break;
            }
        }
    }
    for (label, bytes) in [("base", base), ("alternate", alternate)] {
        for texture in formats::texture::textures(&bytes).unwrap() {
            println!(
                "{label} image {:?} {}x{}",
                String::from_utf8_lossy(&texture.name),
                texture.width,
                texture.height
            );
        }
    }
}
