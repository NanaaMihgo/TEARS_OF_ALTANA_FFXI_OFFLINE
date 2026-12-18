//! A body's appearing routine `pop0` (the client names it when an actor
//! comes into being; a PC body's is in its movement file, a monster's in its
//! model file). In the owned bodies it is a colour timeline only: actor
//! colour drives (op 0x29: a delay, a span in ticks and a packed colour
//! whose top byte is the opacity, 0x80 = whole), a pause (op 0x28) and the
//! hand-off to `init` (op 0x03), which sets the weapon visibility; some
//! monsters add a sound or effect hook (op 0x57) or weapon visibility
//! (op 0x75). No clip plays: the body stands in its own idle and fades in.
//!
//! The engine presents the fade for actors that come back after a defeat
//! (a field monster's respawn). The timeline is not baked: [`Appear::standard`]
//! is the shape every owned body's `pop0` has (fully clear, then a linear
//! fade to whole), and [`Appear::read`] reads one body's own routine so the
//! owned contract test can check that the bodies keep that shape.
use formats::effect::Type7Program;

type Result<T> = std::result::Result<T, String>;

/// The routine name.
pub const ROUTINE: [u8; 4] = *b"pop0";

/// One colour drive: from routine tick `at`, the opacity moves from where it
/// is toward `alpha`, linearly over `ticks` (0 = at once).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drive {
    pub at: u16,
    pub ticks: u16,
    pub alpha: f32,
}

/// The opacity timeline of one `pop0`.
#[derive(Clone, Debug, PartialEq)]
pub struct Appear {
    drives: Vec<Drive>,
    /// The routine tick of its last command (where it hands off to `init`).
    length: u16,
    /// The opcodes of the commands that are not colour drives, pauses or
    /// the `init` hand-off (the engine does not present them here).
    others: Vec<u8>,
}

impl Appear {
    /// The timeline of the owned bodies' `pop0`: clear at once, two pauses
    /// of 2 ticks, then whole over 86 ticks (checked against every body of
    /// an install by the owned contract test `pop0_timelines`).
    pub fn standard() -> Self {
        Self {
            drives: vec![
                Drive {
                    at: 0,
                    ticks: 0,
                    alpha: 0.,
                },
                Drive {
                    at: 4,
                    ticks: 86,
                    alpha: 1.,
                },
            ],
            length: 90,
            others: Vec::new(),
        }
    }
    pub fn others(&self) -> &[u8] {
        &self.others
    }
    pub fn drives(&self) -> &[Drive] {
        &self.drives
    }
    /// The routine tick it ends at (the body is whole from here on).
    pub fn length(&self) -> u16 {
        self.length
    }
    /// The opacity `ticks` into the routine (1 before the first drive and
    /// after the routine has ended).
    pub fn alpha(&self, ticks: f32) -> f32 {
        if !(ticks.is_finite() && ticks < f32::from(self.length)) {
            return 1.;
        }
        let mut value = 1.;
        for (i, drive) in self.drives.iter().enumerate() {
            let at = f32::from(drive.at);
            if ticks < at {
                break;
            }
            let until = self
                .drives
                .get(i + 1)
                .map_or(ticks, |n| ticks.min(f32::from(n.at)));
            let progress = if drive.ticks == 0 {
                1.
            } else {
                ((until - at) / f32::from(drive.ticks)).clamp(0., 1.)
            };
            value += (drive.alpha - value) * progress;
        }
        value.clamp(0., 1.)
    }
    /// The colour timeline of one `pop0` program; other commands are
    /// listed in [`Self::others`].
    pub fn parse(program: &Type7Program<'_>) -> Result<Self> {
        let section = program
            .sections
            .get(1)
            .ok_or("pop0 without a command section")?;
        let mut time = 0u16;
        let mut drives = Vec::new();
        let mut others = Vec::new();
        for c in &section.commands {
            let delay = c
                .data
                .get(..2)
                .map_or(0, |d| u16::from_le_bytes([d[0], d[1]]));
            match c.opcode() {
                0 | 1 => continue,
                0x29 => {
                    let d = c.data;
                    if d.len() < 8 {
                        return Err("short pop0 colour drive".into());
                    }
                    let ticks = u16::from_le_bytes([d[2], d[3]]);
                    let colour = u32::from_le_bytes([d[4], d[5], d[6], d[7]]);
                    drives.push(Drive {
                        at: time,
                        ticks,
                        alpha: ((colour >> 24) as f32 / 128.).min(1.),
                    });
                }
                // A pause, and the `init` hand-off (weapon visibility).
                0x28 | 0x03 => (),
                op => others.push(op),
            }
            time = time.checked_add(delay).ok_or("pop0 timeline overflow")?;
        }
        if drives.is_empty() {
            return Err("pop0 without a colour drive".into());
        }
        Ok(Self {
            drives,
            length: time,
            others,
        })
    }
    /// The `pop0` of one body file, `None` when it holds none.
    pub fn read(bytes: &[u8]) -> Result<Option<Self>> {
        Self::read_named(bytes, ROUTINE)
    }
    /// The colour timeline of the routine `tag` of one file, `None` when it
    /// holds none (also used for the system file's `kesu`, crate
    /// `body_vanish`).
    pub fn read_named(bytes: &[u8], tag: [u8; 4]) -> Result<Option<Self>> {
        let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
        let programs =
            formats::effect::collect_type7_programs(bytes, &records).map_err(|e| e.to_string())?;
        let mut found = programs.iter().filter(|(_, t, _)| *t == tag);
        match (found.next(), found.next()) {
            (None, _) => Ok(None),
            (Some((_, _, p)), None) => Self::parse(p).map(Some),
            _ => Err(format!("duplicate {}", String::from_utf8_lossy(&tag))),
        }
    }
    /// Whether this timeline has the standard shape: clear, then whole by
    /// a linear drive that ends within the routine.
    pub fn is_standard_shape(&self) -> bool {
        matches!(
            self.drives[..],
            [first, last] if first.alpha == 0.
                && last.alpha == 1.
                && last.ticks > 0
                && last.at > first.at
                && last.at + last.ticks <= self.length
        )
    }
    /// Whether two timelines fade the same way (their drives agree; the
    /// routine may run on past the fade).
    pub fn same_fade(&self, other: &Self) -> bool {
        self.drives == other.drives
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_fades_from_clear_to_whole() {
        let a = Appear::standard();
        assert!(a.is_standard_shape());
        assert_eq!(a.alpha(0.), 0.);
        assert_eq!(a.alpha(3.9), 0.);
        assert!((a.alpha(4. + 43.) - 0.5).abs() < 1e-6);
        assert!(a.alpha(89.) < 1.);
        assert_eq!(a.alpha(90.), 1.);
        assert_eq!(a.alpha(1e6), 1.);
        assert_eq!(a.alpha(f32::NAN), 1.);
        // Monotonic.
        let mut last = 0.;
        for t in 0..=90 {
            let v = a.alpha(t as f32);
            assert!(v >= last);
            last = v;
        }
    }

    #[test]
    fn other_shapes_are_not_standard() {
        let a = Appear {
            drives: vec![Drive {
                at: 0,
                ticks: 10,
                alpha: 1.,
            }],
            length: 10,
            others: Vec::new(),
        };
        assert!(!a.is_standard_shape());
        // A lone drive from the default whole stays whole.
        assert_eq!(a.alpha(5.), 1.);
    }

    /// Owned contract: every PC body's movement file holds the standard
    /// `pop0`, and most owned monster models of the engine's table that hold
    /// one fade as it does. Prints the monster timelines that differ (a few
    /// appear through their own effect hooks, op 0x57, or start their fade
    /// otherwise; the engine presents the standard fade for every body).
    #[test]
    fn pop0_timelines() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = crate::pc_geometry::Tables::open(root).unwrap();
        let standard = Appear::standard();
        for race in formats::pc_tables::LookRace::ALL {
            let path = tables.movement_path(race, 0).unwrap();
            let bytes = std::fs::read(root.join(&path)).unwrap();
            let appear = Appear::read(&bytes)
                .unwrap()
                .unwrap_or_else(|| panic!("{race:?} movement file has no pop0"));
            assert_eq!(appear, standard, "{race:?}");
        }
        let rows = crate::monster_models::table().unwrap();
        let (mut same, mut without, mut other) = (0, 0, Vec::new());
        let mut seen = std::collections::BTreeSet::new();
        for row in &rows {
            if row.model.is_none() || !seen.insert(row.source.clone()) {
                continue;
            }
            let Ok(bytes) = std::fs::read(root.join(&row.source)) else {
                continue;
            };
            match Appear::read(&bytes) {
                Ok(Some(a)) if a.same_fade(&standard) => same += 1,
                Ok(Some(a)) => other.push(format!(
                    "{} {}: {:?}, other commands {:02x?}",
                    row.name, row.source, a.drives, a.others
                )),
                Ok(None) => without += 1,
                Err(e) => other.push(format!("{} {}: {e}", row.name, row.source)),
            }
        }
        eprintln!(
            "pop0: {same} monster files fade as the standard, {without} hold none, {} other",
            other.len()
        );
        for line in &other {
            eprintln!("  {line}");
        }
        assert!(same > other.len());
    }
}
