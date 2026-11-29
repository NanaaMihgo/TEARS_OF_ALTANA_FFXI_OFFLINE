//! Offscreen proof of the creation heads and sizes read from a version-4
//! avatar registry: every race × 8 faces × hair A/B at medium size (head
//! close-ups, one montage), and small/medium/large of each race's own head
//! under one camera per race (full bodies, one montage).
//!
//! `preview_creation_heads <owned-root> <avatars.registry> <new-output-directory>`
use asset_cache::{
    avatar,
    character::{AnimatedCharacter, HumeHead, Locomotion},
    proof_output::Output,
};
use engine::{mesh::MeshData, surface::MeshSurface};
use glam::Vec3;
use renderer::{mesh::MeshRenderer, offscreen::OffscreenFrame, Headless};
use std::{fmt::Write, path::PathBuf, sync::Arc};
use world_core::appearance::{Appearance, Hair, Look, Size};

const BODIES: [(Appearance, &str); 8] = [
    (Appearance::Default, "hume-male"),
    (Appearance::HumeFemale, "hume-female"),
    (Appearance::ElvaanMale, "elvaan-male"),
    (Appearance::ElvaanFemale, "elvaan-female"),
    (Appearance::TarutaruMale, "tarutaru-male"),
    (Appearance::TarutaruFemale, "tarutaru-female"),
    (Appearance::Mithra, "mithra"),
    (Appearance::Galka, "galka"),
];
const TILE: u32 = 160;
const SIZE_TILE: u32 = 256;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// The body and surface of one appearance wearing a look, as the viewer
/// presents it (frozen Hume male heads as surfaces, others swapped).
fn present(
    registry: &avatar::Registry,
    hume: &Arc<AnimatedCharacter>,
    body: Appearance,
    look: Look,
) -> Result<(MeshData, MeshSurface)> {
    let appearance = body.body().appearance(look);
    let base = if appearance.is_legacy() {
        hume.clone()
    } else {
        registry.character(appearance)?
    };
    let (character, head) = if look.same_head(appearance.implied_look()) {
        let head = if appearance == Appearance::Alternate {
            HumeHead::Alternate
        } else {
            HumeHead::Default
        };
        (base, head)
    } else {
        (
            Arc::new(registry.present(&base, appearance, look)?),
            HumeHead::Default,
        )
    };
    let mesh = character.mesh(Locomotion::Idle, 0.)?;
    let surface = character.surface_for_head(head)?;
    if mesh.vertices.len() != surface.vertices.len() {
        return Err("Presented mesh/surface mismatch".into());
    }
    Ok((mesh, surface))
}

fn draw(
    gpu: &Headless,
    mesh: &MeshData,
    surface: &MeshSurface,
    center: Vec3,
    radius: f32,
    direction: Vec3,
    size: u32,
) -> std::result::Result<OffscreenFrame, String> {
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut scene = MeshRenderer::new(&gpu.device, format);
    let mut actor = MeshRenderer::new(&gpu.device, format);
    actor.upload_dynamic(&gpu.device, &gpu.queue, mesh);
    actor.attach_surface(&gpu.device, &gpu.queue, mesh, surface)?;
    let fov = std::f32::consts::FRAC_PI_4;
    let eye = center + direction.normalize() * (radius / (fov * 0.5).sin());
    let vp = glam::Mat4::perspective_rh(fov, 1., radius * 0.01, radius * 12.)
        * glam::Mat4::look_at_rh(eye, center, Vec3::Y);
    Ok(scene.render_offscreen_with_actors(
        &gpu.device,
        &gpu.queue,
        (vp, eye),
        (size, size),
        &mut [&mut actor],
        None,
    ))
}

fn blit(target: &mut OffscreenFrame, tile: &OffscreenFrame, x0: u32, y0: u32) {
    for y in 0..tile.height {
        for x in 0..tile.width {
            let p = tile.pixel(x, y);
            let at = ((y0 + y) * target.bytes_per_row + (x0 + x) * 4) as usize;
            target.pixels[at..at + 4].copy_from_slice(&p);
        }
    }
}

fn canvas(width: u32, height: u32) -> OffscreenFrame {
    OffscreenFrame {
        width,
        height,
        bytes_per_row: width * 4,
        pixels: vec![255; (width * height * 4) as usize],
    }
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 3 {
        return Err("preview_creation_heads <owned-root> <avatars.registry> <new-output>".into());
    }
    let owned = PathBuf::from(&args[0]);
    let registry = avatar::Registry::read(&PathBuf::from(&args[1]))?;
    let target = PathBuf::from(&args[2]);
    let allowed = target.parent().ok_or("Output needs a parent")?;
    let output = Output::create(&target, allowed, &owned)?;
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    let hume = Arc::new(AnimatedCharacter::load_hume_appearances(&owned)?);
    let mut observations =
        "body\tface\thair\tface_model\tfile_id\tvertices\thead_pixels\ttop\n".to_owned();
    let mut heads = canvas(16 * TILE, BODIES.len() as u32 * TILE);
    let mut sizes = canvas(3 * SIZE_TILE, BODIES.len() as u32 * SIZE_TILE);
    for (row, (body, key)) in BODIES.into_iter().enumerate() {
        let set = registry
            .heads(body.body())
            .ok_or("Registry lacks this race's heads")?;
        // One head camera per race, framed on its own medium head.
        let (own, _) = present(&registry, &hume, body, body.implied_look())?;
        let bounds = own.bounds().ok_or("Empty body")?;
        let height = bounds.max[1] - bounds.min[1];
        let center = Vec3::new(
            0.5 * (bounds.min[0] + bounds.max[0]),
            bounds.max[1] - 0.11 * height,
            0.5 * (bounds.min[2] + bounds.max[2]),
        );
        for face in 0..8u8 {
            for hair in [Hair::A, Hair::B] {
                let look = Look::new(face, hair, Size::Medium)?;
                let (mesh, surface) = present(&registry, &hume, body, look)?;
                let top = mesh.bounds().ok_or("Empty body")?.max[1];
                // The head parts lead the posed mesh (both copies per part).
                let n: usize = set
                    .head(look)
                    .parts()
                    .iter()
                    .map(|p| p.faces.len() * 3 * if p.header_words[2] & 1 == 1 { 2 } else { 1 })
                    .sum();
                let (lo, hi) = mesh.vertices[..n].iter().fold(
                    (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                    |(lo, hi), v| (lo.min(v.position.into()), hi.max(v.position.into())),
                );
                let _ = center;
                let tile = draw(
                    &gpu,
                    &mesh,
                    &surface,
                    0.5 * (lo + hi) - Vec3::Y * 0.1 * (hi.y - lo.y),
                    0.75 * (hi - lo).max_element(),
                    Vec3::new(0.35, 0.12, 1.),
                    TILE,
                )?;
                let pixels = tile.non_background_count();
                if pixels < 2000 {
                    return Err(
                        format!("{key} face {} {hair:?}: head not visible", face + 1).into(),
                    );
                }
                writeln!(
                    observations,
                    "{key}\t{}\t{hair:?}\t{}\t{}\t{}\t{pixels}\t{top:.3}",
                    face + 1,
                    look.face_model(),
                    set.head(look).file_id(),
                    set.head(look).vertex_count(),
                )
                .unwrap();
                let column = 2 * u32::from(face) + hair as u32;
                blit(&mut heads, &tile, column * TILE, row as u32 * TILE);
            }
        }
        // Sizes: the race's own head, one camera framed on the large body.
        let large = body.presented_scale(Size::Large);
        let center = Vec3::from(bounds.center()) * Vec3::new(1., large, 1.);
        let radius = 0.55 * height * large;
        for (column, size) in Size::ALL.into_iter().enumerate() {
            let look = body.implied_look().with_size(size);
            let (mut mesh, surface) = present(&registry, &hume, body, look)?;
            let scale = body.presented_scale(size);
            for v in &mut mesh.vertices {
                v.position = (Vec3::from(v.position) * scale).into();
            }
            let tile = draw(
                &gpu,
                &mesh,
                &surface,
                center,
                radius,
                Vec3::new(0.55, 0.2, 1.),
                SIZE_TILE,
            )?;
            writeln!(
                observations,
                "{key}\tsize-{}\t-\t-\t-\t{}\t{}\t{:.3}",
                size.label(),
                mesh.vertices.len(),
                tile.non_background_count(),
                height * scale
            )
            .unwrap();
            blit(
                &mut sizes,
                &tile,
                column as u32 * SIZE_TILE,
                row as u32 * SIZE_TILE,
            );
        }
    }
    output.write("heads-montage.png", &heads.png_bytes())?;
    output.write("sizes-montage.png", &sizes.png_bytes())?;
    output.write("observations.tsv", observations.as_bytes())?;
    output.verify()?;
    println!("PASS creation heads proof: {}", output.path().display());
    Ok(())
}
