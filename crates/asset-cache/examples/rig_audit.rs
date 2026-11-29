//! Inspect an independently decoded owned skeleton's bind joints in engine axes.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("rig_audit <owned skeleton DAT>")?;
    for skeleton in formats::skeleton::collect(&std::fs::read(path)?)? {
        let pose = asset_cache::character::bind_pose(&skeleton)?;
        for (i, (bone, matrix)) in skeleton.bones.iter().zip(pose).enumerate() {
            let p = matrix.transform_point3(glam::Vec3::ZERO);
            println!(
                "{i:3} parent={:3} engine=({:.3}, {:.3}, {:.3})",
                bone.parent, p.z, -p.y, p.x
            );
        }
    }
    Ok(())
}
