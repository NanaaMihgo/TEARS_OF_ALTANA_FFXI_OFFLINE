//! Original-clip presentations of the authored-calibration bodies.
//!
//! `bake_original_presentations --sources <owned-root>` prints the owned
//! source rows (research; nothing written).
//!
//! `bake_original_presentations --identities <owned-root> <registry>` prints
//! each presentation's parameters and clip digest without writing anything.
use asset_cache::{avatar, character::AnimatedCharacter, original_presentation};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use world_core::appearance::Appearance;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const USAGE: &str =
    "bake_original_presentations --sources <owned-root> | --identities <owned-root> <registry>";

/// The frozen body each presentation is built over: Hume male's Default-head
/// assembly from the owned install, the others from the registry's caches.
fn base(
    owned: &Path,
    registry: &avatar::Registry,
    appearance: Appearance,
) -> Result<Arc<AnimatedCharacter>> {
    Ok(if appearance.is_legacy() {
        Arc::new(AnimatedCharacter::load_hume(owned)?)
    } else {
        registry.character(appearance)?
    })
}

fn identities(owned: &Path, registry: &Path) -> Result<()> {
    let registry = avatar::Registry::read(registry)?;
    for appearance in original_presentation::BODIES {
        let base = base(owned, &registry, appearance)?;
        let body = original_presentation::load(owned, appearance.body(), &base)?;
        let (scale, bone, class) = body.original_parameters().ok_or("Not original")?;
        println!(
            "{appearance:?} assembly={:016x} clips={:016x} scale={scale} weapon_bone={bone} strike_animation={class} motion={:?}",
            body.identity()?,
            body.original_clip_digest()?,
            body.calibration_identity().map(|v| format!("{v:016x}"))
        );
    }
    Ok(())
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    match args.next() {
        Some(a) if a == "--sources" => {
            let owned = PathBuf::from(args.next().ok_or(USAGE)?);
            print!("{}", original_presentation::source_manifest(&owned)?);
            Ok(())
        }
        Some(a) if a == "--identities" => {
            let owned = PathBuf::from(args.next().ok_or(USAGE)?);
            let registry = PathBuf::from(args.next().ok_or(USAGE)?);
            identities(&owned, &registry)
        }
        _ => Err(USAGE.into()),
    }
}
