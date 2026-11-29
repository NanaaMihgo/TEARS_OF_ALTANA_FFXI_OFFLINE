//! Print a summary of one race's character-creation preview set:
//! `cargo run -p formats --example dancer_summary -- <FFXIDIR> [race 0-7]`.
use formats::dancer::{self, PreviewIds, Source};
use formats::dmp;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let root = args
        .next()
        .ok_or("usage: dancer_summary <FFXIDIR> [race 0-7]")?;
    let race: usize = args.next().map_or(Ok(0), |r| r.parse())?;
    let ids = PreviewIds::new(race).ok_or("race must be 0-7")?;
    let src = Source::open(std::path::Path::new(&root))?;
    let rel = |id: u32| -> String {
        src.path(id)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|e| e.to_string())
    };
    println!("race {race} ({})", dancer::RACES[race]);

    let pack = src.pack(ids.body())?;
    let dmb = src.dmb(ids.body())?;
    println!(
        "body {} + DMP: {} shapes, {} bones, {} channels, {} textures, {} shaders, name walk delta {}",
        rel(ids.body()),
        pack.shapes.len(),
        pack.skeleton.bones.len(),
        pack.skeleton.channel_count(),
        dmb.textures.len(),
        dmb.shaders.len(),
        dmb.name_walk_delta
    );
    for (i, s) in pack.shapes.iter().enumerate() {
        let material = dmb.shader_indices.get(i).copied();
        println!(
            "  shape {i}: {} verts, {} tris ({} stored), material {:?} {}",
            s.vertex_count(),
            s.triangles().len(),
            s.stored_triangle_count(),
            material,
            material.and_then(|m| dmb.shader_name(m)).unwrap_or("?")
        );
    }

    for cam in 0..2 {
        let fov = src.track(ids.camera_fov(cam))?;
        let path = src.track(ids.camera_path(cam))?;
        println!(
            "camera {cam}: fov {:.2}°, path {} frames over {:.2} s",
            fov.value(0, 0).unwrap_or(f32::NAN),
            path.frame_count,
            path.time_span
        );
    }
    let perf = src.track(ids.body_performance())?;
    let idle = src.track(ids.body_idle())?;
    println!(
        "body performance {}: {} channels, {} frames, {:.2} s; idle {} frames",
        rel(ids.body_performance()),
        perf.channel_count,
        perf.frame_count,
        perf.time_span,
        idle.frame_count
    );
    let skinned = dancer::skin_pack(&pack, Some(perf.frame(0)))?;
    let all: Vec<_> = skinned.iter().flat_map(|s| s.positions.clone()).collect();
    if let Some((lo, hi)) = dmp::bounds(&all) {
        println!("  frame 0 skinned bounds {lo:.1?} .. {hi:.1?}");
    }
    for face in 0..dancer::FACES {
        let head = src.pack(ids.head(face))?;
        let face_track = src.track(ids.face_performance(face))?;
        println!(
            "face {face}: {} bones, {} channels, track {} channels",
            head.skeleton.bones.len(),
            head.skeleton.channel_count(),
            face_track.channel_count
        );
    }
    let tl = src.timeline(ids.sound_timeline())?;
    for (i, t) in tl.tracks.iter().enumerate() {
        if let (Some(a), Some(b)) = (t.events.first(), t.events.last()) {
            println!(
                "sound track {i}: {} events, frames {}..{}",
                t.events.len(),
                a.frame,
                b.frame
            );
        }
    }
    Ok(())
}
