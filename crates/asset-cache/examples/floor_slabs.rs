//! Private, read-only probe (re747): a zone's closed floor slabs (field
//! door cache v4) against its bundle's collision.
//!
//! `floor_slabs <field.doors> <zone> <bundle.bin>`
//!
//! For each slab, at its centre and four inner points (a quarter of each
//! side in), the highest collision floor under the slab's top plus a step
//! (0.5 m): `flush` within 5 cm of the top, `plate` 5–50 cm under it (the
//! slab is a step up), `hole` deeper or no floor (the slab is the floor over
//! a hole), and whether any collision floor lies over the top within 2 m
//! (a slab under a walkway).
use asset_cache::bundle::ExplorationBundle;
use asset_cache::field_doors::FieldDoors;
use glam::Vec2;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() != 3 {
        return Err("floor_slabs <field.doors> <zone> <bundle.bin>".into());
    }
    let doors = FieldDoors::read(std::path::Path::new(&a[0]))?;
    let zone: u16 = a[1].parse().map_err(|_| "zone")?;
    let bundle = ExplorationBundle::read(std::path::Path::new(&a[2]))?;
    let world = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    )
    .for_scene(bundle.zone);
    for b in doors.floors(zone) {
        let top = b.centre[1] + b.extent[1] * 0.5;
        let (s, c) = b.yaw.sin_cos();
        let at =
            |x: f32, z: f32| Vec2::new(b.centre[0] + x * c + z * s, b.centre[2] - x * s + z * c);
        let (qx, qz) = (b.extent[0] * 0.25, b.extent[2] * 0.25);
        let mut kinds = Vec::new();
        for p in [
            at(0., 0.),
            at(-qx, -qz),
            at(qx, -qz),
            at(qx, qz),
            at(-qx, qz),
        ] {
            let below = world.ground(p, top + 0.5).map(|g| top - g.height);
            let kind = match below {
                Some(d) if d.abs() <= 0.05 => "flush".to_string(),
                Some(d) if d < 0. => format!("under {:.2}", -d),
                Some(d) if d <= 0.5 => format!("plate {d:.2}"),
                Some(d) => format!("hole {d:.1}"),
                None => "hole none".to_string(),
            };
            let over = world
                .ground(p, top + 2.)
                .filter(|g| g.height > top + 0.5)
                .map(|g| format!(" walkway {:.1} over", g.height - top))
                .unwrap_or_default();
            kinds.push(format!("{kind}{over}"));
        }
        println!(
            "zone {zone} {} top {:.2} at ({:.1}, {:.1}) {:.2}x{:.2}: {}",
            String::from_utf8_lossy(&b.tag),
            top,
            b.centre[0],
            b.centre[2],
            b.extent[0],
            b.extent[2],
            kinds.join("; ")
        );
    }
    Ok(())
}
