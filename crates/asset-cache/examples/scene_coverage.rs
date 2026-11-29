//! Private, read-only spatial coverage audit. Geometric coverage is independent
//! of texture alpha, culling, fog and source activation. No ground is invented.
use engine::mesh::MeshData;
use glam::{Vec2, Vec3};
use std::{collections::VecDeque, fmt::Write, path::Path};
use world_core::collision::CollisionWorld;

#[derive(Clone, Copy, Debug)]
struct Sample {
    visual: Option<f32>,
    terrain: Option<f32>,
    water: Option<f32>,
    ground: Option<f32>,
}

impl Sample {
    fn class(self) -> usize {
        match (
            self.visual.is_some(),
            self.terrain.is_some(),
            self.water.is_some(),
        ) {
            (true, true, _) if self.ground.is_some() => 0,
            (true, true, _) => 1,
            (false, true, _) => 2,
            (true, false, _) => 3,
            (false, false, true) => 4,
            (false, false, false) => 5,
        }
    }
}

const LABELS: [&str; 6] = [
    "visual+terrain+walkable",
    "visual+terrain+no walkable floor",
    "terrain without base visual",
    "base visual without terrain",
    "water without visual/terrain",
    "no vertical geometry",
];
const COLORS: [[u8; 3]; 6] = [
    [62, 145, 81],
    [181, 161, 79],
    [231, 99, 59],
    [166, 87, 189],
    [42, 170, 218],
    [27, 34, 44],
];

fn world(mesh: &MeshData) -> CollisionWorld {
    CollisionWorld::new(
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|tri| tri.map(|i| mesh.vertices[i as usize].position)),
    )
}

fn vertical(world: &CollisionWorld, xz: Vec2, range: [f32; 2]) -> Option<f32> {
    let (start, end) = (
        Vec3::new(xz.x, range[1], xz.y),
        Vec3::new(xz.x, range[0], xz.y),
    );
    world
        .segment_hit(start, end)
        .map(|t| start.y + (end.y - start.y) * t)
}

fn sample(
    visual: &CollisionWorld,
    terrain: &CollisionWorld,
    water: &CollisionWorld,
    xz: Vec2,
    range: [f32; 2],
) -> Sample {
    Sample {
        visual: vertical(visual, xz, range),
        terrain: vertical(terrain, xz, range),
        water: vertical(water, xz, range),
        ground: terrain.ground(xz, range[1]).map(|g| g.height),
    }
}

#[derive(Debug)]
struct Gap {
    cells: usize,
    border: bool,
    first: (usize, usize),
    min: (usize, usize),
    max: (usize, usize),
}

fn gaps(samples: &[Sample], width: usize, height: usize) -> Vec<Gap> {
    let mut visited = vec![false; samples.len()];
    let mut result = Vec::new();
    for first in 0..samples.len() {
        if visited[first] || samples[first].class() != 5 {
            continue;
        }
        let origin = (first % width, first / width);
        let mut gap = Gap {
            cells: 0,
            border: false,
            first: origin,
            min: origin,
            max: origin,
        };
        let mut queue = VecDeque::from([first]);
        visited[first] = true;
        while let Some(index) = queue.pop_front() {
            let (x, y) = (index % width, index / width);
            gap.cells += 1;
            gap.border |= x == 0 || y == 0 || x + 1 == width || y + 1 == height;
            gap.min = (gap.min.0.min(x), gap.min.1.min(y));
            gap.max = (gap.max.0.max(x), gap.max.1.max(y));
            for next in [
                x.checked_sub(1).map(|_| index - 1),
                (x + 1 < width).then_some(index + 1),
                y.checked_sub(1).map(|_| index - width),
                (y + 1 < height).then_some(index + width),
            ]
            .into_iter()
            .flatten()
            {
                if !visited[next] && samples[next].class() == 5 {
                    visited[next] = true;
                    queue.push_back(next);
                }
            }
        }
        result.push(gap);
    }
    result.sort_by_key(|gap| std::cmp::Reverse(gap.cells));
    result
}

fn identity(bytes: &[u8]) -> u64 {
    let hash = |bytes: &[u8]| {
        bytes.iter().fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
        })
    };
    hash(bytes) ^ hash(b"FFXI engine world: upward Y reflection v1")
}

fn svg(samples: &[Sample], size: (usize, usize), extent: (Vec2, Vec2), step: f32) -> String {
    let (width, height) = size;
    let (minimum, maximum) = extent;
    let scale = (720. / width as f32).min(720. / height as f32);
    let (map_width, map_height) = (width as f32 * scale, height as f32 * scale);
    let mut svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1120\" height=\"{}\" viewBox=\"0 0 1120 {}\"><rect width=\"100%\" height=\"100%\" fill=\"#f4f5f7\"/><g font-family=\"sans-serif\" font-size=\"14\" fill=\"#263342\"><text x=\"60\" y=\"22\">Geometric coverage — +Z north at top, +X east at right</text>", map_height+165.,map_height+165.);
    for y in 0..height {
        let mut x = 0;
        while x < width {
            let class = samples[y * width + x].class();
            let start = x;
            while x < width && samples[y * width + x].class() == class {
                x += 1;
            }
            let [r, g, b] = COLORS[class];
            write!(svg,"<rect data-class=\"{class}\" data-row=\"{y}\" data-start=\"{start}\" data-count=\"{}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{scale}\" fill=\"rgb({r},{g},{b})\"/>",x-start,60.+start as f32*scale,40.+y as f32*scale,(x-start) as f32*scale).unwrap();
        }
    }
    write!(svg,"<rect x=\"60\" y=\"40\" width=\"{map_width}\" height=\"{map_height}\" fill=\"none\" stroke=\"#263342\"/>").unwrap();
    let first_x = (minimum.x / 200.).ceil() as i32;
    let last_x = (maximum.x / 200.).floor() as i32;
    for tick in first_x..=last_x {
        let value = tick as f32 * 200.;
        let x = 60. + (value - minimum.x) / step * scale;
        write!(svg,"<path d=\"M{x} {} v5\" stroke=\"#263342\"/><text x=\"{x}\" y=\"{}\" text-anchor=\"middle\">{value:.0}</text>",40.+map_height,62.+map_height).unwrap();
    }
    let first_z = (minimum.y / 200.).ceil() as i32;
    let last_z = (maximum.y / 200.).floor() as i32;
    for tick in first_z..=last_z {
        let value = tick as f32 * 200.;
        let y = 40. + (maximum.y - value) / step * scale;
        write!(svg,"<path d=\"M55 {y} h5\" stroke=\"#263342\"/><text x=\"50\" y=\"{}\" text-anchor=\"end\">{value:.0}</text>",y+5.).unwrap();
    }
    for (i, label) in LABELS.iter().enumerate() {
        let [r, g, b] = COLORS[i];
        let y = 60 + i * 32;
        write!(svg,"<rect x=\"800\" y=\"{y}\" width=\"16\" height=\"16\" fill=\"rgb({r},{g},{b})\"/><text x=\"824\" y=\"{}\">{label}</text>",y+13).unwrap();
    }
    write!(svg,"<text x=\"800\" y=\"280\">Sample spacing: {step} metres</text><text x=\"800\" y=\"306\">CSV retains each sampled height.</text><text x=\"60\" y=\"{}\">X / Z coordinates in engine metres. Highest two-sided vertical hits; separate walkable-support query.</text><text x=\"60\" y=\"{}\">Sampled geometry does not establish retail material, visibility, activation or intended ground.</text></g></svg>",map_height+105.,map_height+135.).unwrap();
    svg
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 4 {
        return Err("scene_coverage <bundle> <relative owned DAT> <grid step 1..40m> <NEW private output directory>".into());
    }
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
    )
    .canonicalize()
    .map_err(|e| e.to_string())?;
    let load = |name: &str| -> Result<Vec<u8>, String> {
        let path = root.join(name).canonicalize().map_err(|e| e.to_string())?;
        if !path.starts_with(&root) {
            return Err("source must be inside owned root".into());
        }
        std::fs::read(path).map_err(|e| e.to_string())
    };
    let step = args[2].parse::<f32>().map_err(|e| e.to_string())?;
    if !step.is_finite() || !(1. ..=40.).contains(&step) {
        return Err("grid step must be finite and in 1..40m".into());
    }
    let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[0]))?;
    let bytes = load(&args[1])?;
    if identity(&bytes) != bundle.zone {
        return Err("owned source does not match bundle world identity".into());
    }
    let visual = bundle.visual.as_ref().ok_or("bundle has no base visual")?;
    let records = formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())?;
    let decoder = formats::mmb_encoded::Decoder::from_containers(
        &load("ROM/0/75.DAT")?,
        &load("ROM/0/126.DAT")?,
    )
    .map_err(|e| e.to_string())?;
    let models = decoder
        .collect(&bytes, &records)
        .map_err(|e| e.to_string())?;
    let source = formats::landscape::assemble_with_models(
        &bytes,
        &records,
        models.into_iter().map(|(_, _, model)| model).collect(),
    )
    .map_err(|e| e.to_string())?;
    if source.unmatched != 0 {
        return Err("source contains unresolved static placements".into());
    }
    // Check every static world-space triangle against the source placement
    // iterator, independently of textured conversion or GPU visibility.
    let source_mesh = asset_cache::zone::placed_mesh(&source);
    let positions = |mesh: &MeshData| {
        mesh.indices
            .iter()
            .map(|i| mesh.vertices[*i as usize].position)
            .collect::<Vec<_>>()
    };
    if positions(&source_mesh) != positions(&visual.0) {
        return Err("cached static triangle positions differ from owned placement geometry".into());
    }
    if asset_cache::zone::terrain_mesh(&bytes).map_err(|e| e.to_string())? != bundle.terrain {
        return Err("cached terrain differs from owned source conversion".into());
    }
    drop(source_mesh);
    let mut bounds = visual.0.bounds().ok_or("empty visual")?;
    let mut water_mesh = MeshData::new();
    for layer in &bundle.water {
        water_mesh.append(&layer.mesh);
    }
    if let Some(b) = water_mesh.bounds() {
        bounds.extend(b.min);
        bounds.extend(b.max);
    }
    if let Some(b) = bundle.terrain.bounds() {
        bounds.extend(b.min);
        bounds.extend(b.max);
    }
    let range = [bounds.min[1] - 10., bounds.max[1] + 10.];
    let minimum = Vec2::new(
        (bounds.min[0] / step).floor() * step - step,
        (bounds.min[2] / step).floor() * step - step,
    );
    let maximum = Vec2::new(
        (bounds.max[0] / step).ceil() * step + step,
        (bounds.max[2] / step).ceil() * step + step,
    );
    let width = ((maximum.x - minimum.x) / step).round() as usize;
    let height = ((maximum.y - minimum.y) / step).round() as usize;
    if width == 0 || height == 0 || width > 2048 || height > 2048 || width * height > 1_000_000 {
        return Err("coverage grid exceeds own sample bound".into());
    }
    let visual_world = world(&visual.0);
    let terrain_world = world(&bundle.terrain);
    let water_world = world(&water_mesh);
    let coordinate = |x: usize, y: usize| {
        Vec2::new(
            minimum.x + (x as f32 + 0.5) * step,
            maximum.y - (y as f32 + 0.5) * step,
        )
    };
    let mut samples = Vec::with_capacity(width * height);
    let mut counts = [0usize; 6];
    let mut csv = String::from("x,z,class,visual_y,terrain_y,water_y,walkable_y\n");
    let mut pixels = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let q = coordinate(x, y);
            let value = sample(&visual_world, &terrain_world, &water_world, q, range);
            let class = value.class();
            counts[class] += 1;
            let number = |value: Option<f32>| value.map_or(String::new(), |v| format!("{v:.6}"));
            writeln!(
                csv,
                "{},{},{class},{},{},{},{}",
                q.x,
                q.y,
                number(value.visual),
                number(value.terrain),
                number(value.water),
                number(value.ground)
            )
            .unwrap();
            pixels.extend_from_slice(&COLORS[class]);
            pixels.push(255);
            samples.push(value);
        }
    }
    let mut summary=format!("OWN geometric coverage; source/cache static positions and full terrain match.\nzone={:016x}; source={}\nplacements={} static_triangles={} terrain_triangles={} water_layers={} water_triangles={}\nstep={step}; grid={width}x{height}; extent X{}..{} Z{}..{}; north=+Z (top), east=+X (right)\nvertical_range={range:?}; highest two-sided geometry and separately authored walkable support.\n",bundle.zone,args[1],source.placements.len(),visual.0.triangle_count(),bundle.terrain.triangle_count(),bundle.water.len(),water_mesh.triangle_count(),minimum.x,maximum.x,minimum.y,maximum.y);
    for (i, label) in LABELS.iter().enumerate() {
        writeln!(
            summary,
            "class={i} RGB={:?} {label}: {} samples",
            COLORS[i], counts[i]
        )
        .unwrap();
    }
    for (i, gap) in gaps(&samples, width, height).iter().take(24).enumerate() {
        writeln!(
            summary,
            "empty_component={i} cells={} touches_grid_border={} first={:?} bounds={:?}..{:?}",
            gap.cells,
            gap.border,
            coordinate(gap.first.0, gap.first.1),
            coordinate(gap.min.0, gap.max.1),
            coordinate(gap.max.0, gap.min.1)
        )
        .unwrap();
    }
    summary.push_str("Coverage is sampled, not an exact union, retail collision/material/visibility or activation. Water remains presentation. Empty space is not proof of missing intended ground. No cache/source/save is changed.\n");
    let out = Path::new(&args[3]);
    let parent = out
        .parent()
        .ok_or("output needs parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&root) || parent.starts_with(&repo) {
        return Err("private coverage output must be outside repo and owned installation".into());
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    std::fs::write(out.join("coverage.csv"), csv).map_err(|e| e.to_string())?;
    std::fs::write(out.join("README.txt"), &summary).map_err(|e| e.to_string())?;
    std::fs::write(
        out.join("coverage.svg"),
        svg(&samples, (width, height), (minimum, maximum), step),
    )
    .map_err(|e| e.to_string())?;
    renderer::OffscreenFrame {
        width: width as u32,
        height: height as u32,
        bytes_per_row: width as u32 * 4,
        pixels,
    }
    .write_png(&out.join("coverage.png"))
    .map_err(|e| e.to_string())?;
    print!("{summary}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coverage_distinguishes_water_only_steep_visual_and_empty_connected_regions() {
        let empty = Sample {
            visual: None,
            terrain: None,
            water: None,
            ground: None,
        };
        let water = Sample {
            water: Some(2.),
            ..empty
        };
        assert_eq!(water.class(), 4);
        let both = Sample {
            visual: Some(1.),
            terrain: Some(1.),
            ..empty
        };
        assert_eq!(both.class(), 1);
        assert_eq!(
            Sample {
                ground: Some(1.),
                ..both
            }
            .class(),
            0
        );
        assert_eq!(
            Sample {
                terrain: Some(1.),
                ..empty
            }
            .class(),
            2
        );
        assert_eq!(
            Sample {
                visual: Some(1.),
                ..empty
            }
            .class(),
            3
        );
        let mut grid = vec![water; 25];
        grid[0] = empty;
        grid[12] = empty;
        grid[13] = empty;
        let gaps = gaps(&grid, 5, 5);
        assert_eq!(gaps.len(), 2);
        assert_eq!(gaps[0].cells, 2);
        assert!(!gaps[0].border);
        assert!(gaps[1].border);
        let mut mesh = MeshData::new();
        mesh.push_triangle(
            [0., 1., 0.],
            [1., 1., 0.],
            [0., 1., 1.],
            [0., 1., 0.],
            [1.; 3],
        );
        let geometry = world(&mesh);
        assert!(
            (vertical(&geometry, Vec2::splat(0.2), [-5., 5.]).unwrap() - 1.).abs() < 1e-5,
            "downward winding still has geometric coverage"
        );
        assert!(
            geometry.ground(Vec2::splat(0.2), 5.).is_none(),
            "geometry need not be walkable"
        );
        assert!(vertical(&geometry, Vec2::splat(2.), [-5., 5.]).is_none());
    }
}
