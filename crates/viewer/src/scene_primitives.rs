//! Shared authored prop primitive; extraction preserves the original vertices.
use engine::mesh::MeshData;
use glam::Vec3;

pub fn add_box(mesh: &mut MeshData, center: Vec3, half: Vec3, color: [f32; 3]) {
    for normal in [
        Vec3::X,
        Vec3::NEG_X,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::Z,
        Vec3::NEG_Z,
    ] {
        let a = if normal.x.abs() > 0.5 {
            Vec3::Y.cross(normal)
        } else {
            Vec3::X
        };
        let b = normal.cross(a);
        let p = |sa: f32, sb: f32| ((normal + a * sa + b * sb) * half + center).to_array();
        mesh.push_triangle(
            p(-1.0, -1.0),
            p(1.0, -1.0),
            p(1.0, 1.0),
            normal.to_array(),
            color,
        );
        mesh.push_triangle(
            p(-1.0, -1.0),
            p(1.0, 1.0),
            p(-1.0, 1.0),
            normal.to_array(),
            color,
        );
    }
}
