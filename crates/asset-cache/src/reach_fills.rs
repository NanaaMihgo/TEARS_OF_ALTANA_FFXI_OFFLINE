//! A cache on disk of the character's reach fills
//! (`world_core::navigation::Reach`) for the owned reach tests: a fill of a
//! large area takes seconds to a minute, and a test run fills the same
//! floor from the same spots as the run before it. Each fill is kept under
//! a key of everything it is filled from: the reach code's source
//! (`navigation::REACH_CODE`), the collision world's fingerprint (the
//! install's floor under the scene's rule), the kind of fill and its
//! arguments. Any change to one of them is a different key, so a kept fill
//! is only ever the fill those inputs give.
//!
//! The fills live in the build's `target` folder (`target/reach-fills`,
//! or under `CARGO_TARGET_DIR` when the build set it), never in the tree
//! or beside a player's saves; `cargo clean` or deleting the folder clears
//! them. They hold floor heights read from the install, so they are not
//! shared. A fill that cannot be read is filled again and a failed write
//! is left out: the cache only saves time.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use world_core::collision::{BodyObstacle, CollisionWorld};
use world_core::navigation::{Reach, REACH_CODE};

/// What a kept fill's file opens with; a new layout is a new tag.
const TAG: &[u8] = b"toao reach fill 1\0";

/// The folder fills are kept in by default: the source tree's `target`
/// in a development build, and the temporary folder where there is no
/// source tree (a released tool on a player's machine).
pub(crate) fn default_dir() -> PathBuf {
    let target = match option_env!("CARGO_TARGET_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => match crate::local_path::source_tree() {
            Some(tree) => tree.join("target"),
            None => std::env::temp_dir().join("tears-of-altana-offline"),
        },
    };
    target.join("reach-fills")
}

fn fnv(h: u64, bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(h, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3))
}

const FNV: u64 = 0xcbf29ce484222325;

/// The fills over one collision world, kept in one folder.
pub(crate) struct Fills<'w> {
    world: &'w CollisionWorld,
    dir: PathBuf,
    /// The key's start: the code and the world.
    prefix: Vec<u8>,
    /// Fills read from the folder, and fills made (and written).
    pub hits: AtomicUsize,
    pub misses: AtomicUsize,
}

impl<'w> Fills<'w> {
    /// The fills over `world`, kept in [`default_dir`].
    pub fn new(world: &'w CollisionWorld) -> Self {
        Self::in_dir(world, default_dir())
    }

    /// The fills over `world`, kept in `dir` (made when first written).
    pub fn in_dir(world: &'w CollisionWorld, dir: PathBuf) -> Self {
        let mut prefix = TAG.to_vec();
        for source in REACH_CODE {
            prefix.extend_from_slice(&fnv(FNV, source.as_bytes()).to_le_bytes());
            prefix.extend_from_slice(&(source.len() as u64).to_le_bytes());
        }
        prefix.extend_from_slice(&world.fingerprint().to_le_bytes());
        Self {
            world,
            dir,
            prefix,
            hits: AtomicUsize::new(0),
            misses: AtomicUsize::new(0),
        }
    }

    /// `Reach::around`, kept.
    pub fn around(
        &self,
        from: glam::Vec3,
        bodies: &[BodyObstacle],
        goals: &[glam::Vec3],
        limit: f32,
        budget: usize,
    ) -> Reach {
        let key = self.key(b'a', from, bodies, goals, None, &[limit], budget);
        self.kept(&key, || {
            Reach::around(self.world, from, bodies, goals, limit, budget)
        })
    }

    /// `Reach::by_player`, kept.
    pub fn by_player(
        &self,
        from: glam::Vec3,
        bodies: &[BodyObstacle],
        goals: &[glam::Vec3],
        cell: f32,
        (limit, budget): (f32, usize),
    ) -> Reach {
        let key = self.key(b'p', from, bodies, goals, None, &[cell, limit], budget);
        self.kept(&key, || {
            Reach::by_player(self.world, from, bodies, goals, cell, (limit, budget))
        })
    }

    /// `Reach::by_player_toward`, kept.
    pub fn by_player_toward(
        &self,
        from: glam::Vec3,
        to: glam::Vec3,
        bodies: &[BodyObstacle],
        cell: f32,
        (limit, budget): (f32, usize),
    ) -> Reach {
        let key = self.key(b't', from, bodies, &[], Some(to), &[cell, limit], budget);
        self.kept(&key, || {
            Reach::by_player_toward(self.world, from, to, bodies, cell, (limit, budget))
        })
    }

    /// The whole key of a fill: the prefix, the kind, then its arguments
    /// as their bits.
    #[allow(clippy::too_many_arguments)]
    fn key(
        &self,
        kind: u8,
        from: glam::Vec3,
        bodies: &[BodyObstacle],
        goals: &[glam::Vec3],
        toward: Option<glam::Vec3>,
        numbers: &[f32],
        budget: usize,
    ) -> Vec<u8> {
        let mut key = self.prefix.clone();
        key.push(kind);
        let floats = |key: &mut Vec<u8>, v: &[f32]| {
            for f in v {
                key.extend_from_slice(&f.to_bits().to_le_bytes());
            }
        };
        floats(&mut key, &from.to_array());
        key.extend_from_slice(&(bodies.len() as u64).to_le_bytes());
        for b in bodies {
            floats(&mut key, &b.feet.to_array());
            floats(&mut key, &[b.radius, b.height]);
        }
        key.extend_from_slice(&(goals.len() as u64).to_le_bytes());
        for g in goals {
            floats(&mut key, &g.to_array());
        }
        if let Some(t) = toward {
            floats(&mut key, &t.to_array());
        }
        floats(&mut key, numbers);
        key.extend_from_slice(&(budget as u64).to_le_bytes());
        key
    }

    /// The fill kept under `key`, else `fill()` made now and written.
    fn kept(&self, key: &[u8], fill: impl FnOnce() -> Reach) -> Reach {
        let path = self.dir.join(format!("{:016x}.fill", fnv(FNV, key)));
        if let Some(r) = std::fs::read(&path).ok().and_then(|b| read(&b, key)) {
            self.hits.fetch_add(1, Ordering::Relaxed);
            return r;
        }
        let r = fill();
        self.misses.fetch_add(1, Ordering::Relaxed);
        let _ = write(&self.dir, &path, key, &r);
        r
    }
}

/// The fill in `bytes` when they were written under `key`.
fn read(bytes: &[u8], key: &[u8]) -> Option<Reach> {
    let (len, rest) = bytes.split_first_chunk::<8>()?;
    let len = usize::try_from(u64::from_le_bytes(*len)).ok()?;
    let (kept, rest) = rest.split_at_checked(len)?;
    (kept == key).then(|| Reach::from_bytes(rest)).flatten()
}

/// Writes the fill beside its place and renames it there, so a test
/// running beside this one reads a whole file or none.
fn write(dir: &Path, path: &Path, key: &[u8], r: &Reach) -> std::io::Result<()> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    std::fs::create_dir_all(dir)?;
    let mut bytes = (key.len() as u64).to_le_bytes().to_vec();
    bytes.extend_from_slice(key);
    bytes.extend_from_slice(&r.to_bytes());
    let part = dir.join(format!(
        ".{}-{}.part",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "toao-reach-fills-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        assert!(!path.exists());
        path
    }

    fn floor() -> CollisionWorld {
        let (a, b) = (0., 40.);
        CollisionWorld::new([
            [[a, 0., a], [a, 0., b], [b, 0., b]],
            [[a, 0., a], [b, 0., b], [b, 0., a]],
        ])
    }

    /// A fill is made once and read back after; a fill with another
    /// argument, another world or another file under its name is made
    /// again; a kept fill answers as the fill made.
    #[test]
    fn a_kept_fill_is_read_back_only_under_its_whole_key() {
        let dir = temp_dir();
        let world = floor();
        let from = glam::Vec3::new(2., 0., 2.);
        let goal = glam::Vec3::new(30., 0., 30.);
        let fills = Fills::in_dir(&world, dir.clone());
        let made = fills.by_player(from, &[], &[goal], 1., (200., 20_000));
        let kept = fills.by_player(from, &[], &[goal], 1., (200., 20_000));
        assert_eq!(fills.misses.load(Ordering::Relaxed), 1);
        assert_eq!(fills.hits.load(Ordering::Relaxed), 1);
        assert_eq!(kept.to_bytes(), made.to_bytes());
        assert_eq!(kept.distance_to(goal), made.distance_to(goal));
        // Another goal, another kind, another budget: each made again.
        fills.by_player(from, &[], &[], 1., (200., 20_000));
        fills.around(from, &[], &[goal], 200., 20_000);
        fills.by_player_toward(from, goal, &[], 1., (200., 20_000));
        fills.by_player(from, &[], &[goal], 1., (200., 20_001));
        assert_eq!(fills.misses.load(Ordering::Relaxed), 5);
        // Another world: not this world's fill.
        let other = CollisionWorld::new([[[0., 0., 0.], [0., 0., 40.], [40., 0., 40.]]]);
        let elsewhere = Fills::in_dir(&other, dir.clone());
        elsewhere.by_player(from, &[], &[goal], 1., (200., 20_000));
        assert_eq!(elsewhere.misses.load(Ordering::Relaxed), 1);
        // A file that is not a fill is filled again and written over.
        let files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(files.len(), 6, "{files:?}");
        assert!(files.iter().all(|f| f.extension().unwrap() == "fill"));
        for f in &files {
            std::fs::write(f, b"not a fill").unwrap();
        }
        let again = Fills::in_dir(&world, dir.clone());
        let refilled = again.by_player(from, &[], &[goal], 1., (200., 20_000));
        assert_eq!(again.misses.load(Ordering::Relaxed), 1);
        assert_eq!(refilled.to_bytes(), made.to_bytes());
        again.by_player(from, &[], &[goal], 1., (200., 20_000));
        assert_eq!(again.hits.load(Ordering::Relaxed), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_default_folder_is_in_the_build_target() {
        let dir = default_dir();
        assert_eq!(dir.file_name().unwrap(), "reach-fills");
        assert!(
            dir.parent().unwrap().ends_with("target") || option_env!("CARGO_TARGET_DIR").is_some()
        );
    }
}
