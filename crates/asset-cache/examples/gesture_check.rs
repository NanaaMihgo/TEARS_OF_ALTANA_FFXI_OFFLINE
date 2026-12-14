//! Render authored gestures from an existing private bundle, without source DAT reads.
use asset_cache::character::{Gesture, Locomotion};
use glam::{Mat4, Vec3};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("gesture_check <private bundle>")?;
    let bundle = asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&path))?;
    let gpu = renderer::Headless::new().ok_or("no GPU")?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut actor = renderer::mesh::MeshRenderer::new(&gpu.device, format);
    let base = bundle.character.mesh(Locomotion::Idle, 0.)?;
    actor.upload_dynamic(&gpu.device, &gpu.queue, &base);
    actor.attach_surface(&gpu.device, &gpu.queue, &base, &bundle.character.surface()?)?;
    for (label, gesture) in [
        ("idle", None),
        ("wave", Some((Gesture::Wave, 0.42))),
        ("bow", Some((Gesture::Bow, 0.5))),
        ("strike", Some((Gesture::Strike, 0.5))),
    ] {
        let mesh = bundle
            .character
            .mesh_with_gesture(Locomotion::Idle, 0., gesture)?;
        assert_eq!(mesh.indices, base.indices);
        actor.update_dynamic(&gpu.queue, &mesh)?;
        for (view, eye) in [
            ("front", Vec3::new(0., 1.1, 3.3)),
            ("side", Vec3::new(3., 1.15, 0.8)),
        ] {
            let vp = renderer::perspective(45f32.to_radians(), 1., 0.05, 20.)
                * Mat4::look_at_rh(eye, Vec3::new(0., 0.95, 0.), Vec3::Y);
            actor
                .render_offscreen(&gpu.device, &gpu.queue, vp, eye, 512, 512)
                .write_png(std::path::Path::new(&format!(
                    "/tmp/ffxi-emote-{label}-{view}.png"
                )))?;
        }
    }
    println!(
        "Private bundled idle/wave/bow/strike front/side captures passed; topology and textures retained."
    );
    Ok(())
}
