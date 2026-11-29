//! re689: bake every race's face clips (`eye3`/`mou4`, SPEC-event-actor-flags
//! §6.1) from the owned install into a NEW private sidecar.
//!
//! `bake_face_clips <NEW out>` writes the file (place it beside the avatar
//! registry as `face.clips`); each race's skeleton and face records are
//! copied unchanged from its movement file and proven to decode to the same
//! face as the whole file.
use asset_cache::original_face::FaceBank;
use std::io::Write;

fn main() {
    let root = std::path::PathBuf::from(std::env::var_os("FFXI_DATA_DIR").expect("FFXI_DATA_DIR"));
    let out = std::env::args_os()
        .nth(1)
        .expect("bake_face_clips <NEW out>");
    let bytes = FaceBank::bake(&root).unwrap();
    let bank = FaceBank::decode(&bytes).unwrap();
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&out)
        .expect("the output must be NEW");
    file.write_all(&bytes).unwrap();
    for face in &bank.races {
        let clips: Vec<String> = face
            .clips
            .iter()
            .map(|c| {
                format!(
                    "{} ({} bones, {} frames)",
                    String::from_utf8_lossy(&c.tag),
                    c.bones.len(),
                    c.frame_count
                )
            })
            .collect();
        println!(
            "{:?}: skeleton {} bones; {}",
            face.race,
            face.skeleton.bones.len(),
            clips.join(", ")
        );
    }
    println!(
        "wrote {} bytes, sha256 {}",
        bytes.len(),
        asset_cache::external_decode::sha256(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
}
