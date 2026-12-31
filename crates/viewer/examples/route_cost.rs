//! Cost of the routes monsters, Trusts and pets look for on an area's map,
//! without a window: from standing points spread over its floor to places
//! about them, the route graph's first and later answers
//! (`navigation::Navigator`, made anew as a companion moves on) and the
//! search for a way round what blocks a walker (`navigation::detour`).
//!
//! `route_cost BUNDLE [POINTS]`
//!
//! Prints the median, 95th percentile and longest time of each, and a
//! fingerprint of every answer: a change that only makes the searches faster
//! keeps it. Nothing is written. Development only: it measures, it does not
//! check.
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use world_core::{collision::CollisionWorld, navigation};

struct Times(&'static str, Vec<f64>, u64);
impl Times {
    fn time<T>(&mut self, ask: impl FnOnce() -> T, points: impl FnOnce(&T) -> Vec<Vec3>) {
        let now = Instant::now();
        let answer = ask();
        self.1.push(now.elapsed().as_secs_f64() * 1e3);
        for v in points(&answer)
            .iter()
            .flat_map(|p| p.to_array())
            .chain([0.5])
        {
            self.2 = (self.2 ^ u64::from(v.to_bits())).wrapping_mul(0x100_0000_01b3);
        }
    }
    fn print(&mut self) {
        self.1.sort_by(f64::total_cmp);
        let n = self.1.len();
        if n > 0 {
            println!(
                "{}_ms p50 {:.3} p95 {:.3} max {:.1} | {n} asked, {:016x}",
                self.0,
                self.1[n / 2],
                self.1[n * 95 / 100],
                self.1[n - 1],
                self.2
            );
        }
    }
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = "route_cost BUNDLE [POINTS]";
    let path = args.first().ok_or(usage)?;
    let points: usize = args
        .get(1)
        .map_or(Ok(10), |v| v.parse().map_err(|_| usage))?;
    let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(path))?;
    let mesh = &bundle.terrain;
    let world = Arc::new(CollisionWorld::new(
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize].position)),
    ));
    let spots: Vec<Vec3> = (0..points * 40)
        .filter_map(|p| {
            let at = mesh.vertices[mesh.vertices.len() * (2 * p + 1) / (80 * points)].position;
            world.spawn_near(Vec2::new(at[0], at[2]))
        })
        .collect();
    let [mut first, mut later, mut way] =
        ["first", "later", "way"].map(|name| Times(name, Vec::new(), 0xcbf2_9ce4_8422_2325));
    for from in spots.iter().step_by(40) {
        let mut graph = navigation::Navigator::new(world.clone(), *from, vec![]);
        for i in 0..12 {
            // Around the walker, 3 to 11 m off, on the floor of its level.
            let angle = i as f32 * 2.4;
            let to = from.xz() + Vec2::new(angle.cos(), angle.sin()) * (3. + i as f32 * 0.7);
            let Some(ground) = world.ground(to, from.y + 2.) else {
                continue;
            };
            let to = Vec3::new(to.x, ground.height, to.y);
            let times = if i == 0 { &mut first } else { &mut later };
            times.time(
                || graph.waypoint(*from, to),
                |w| w.iter().copied().collect(),
            );
        }
        let near = |to: &&Vec3| (10. ..35.).contains(&from.distance(**to));
        for to in spots.iter().filter(near).take(4) {
            way.time(
                || navigation::detour(&world, *from, *to, &[]),
                |w| w.clone().unwrap_or_default(),
            );
        }
    }
    for times in [&mut first, &mut later, &mut way] {
        times.print();
    }
    Ok(())
}
