//! The fade-out routine `kesu` ("erase"), a system routine of the client's
//! system file (`ROM/0/0.DAT`, group `syst/acti`). A server starts it on an
//! actor by name with the scheduler-play packet when the actor despawns
//! (LandSandBoat sends it as the despawn begins and removes the actor
//! three seconds later); the client's code never names it. In the owned
//! system file it is one actor colour drive (op 0x29) from the actor's
//! colour to clear over 90 ticks; no clip plays.
//!
//! The engine presents it on a defeated field monster's corpse when the
//! corpse leaves the scene ([`Vanish::standard`]; the moment is the
//! engine's, see the viewer's `npc_animation`). The timeline is not baked;
//! the owned contract test checks the system file keeps that shape.
use crate::body_appear::Appear;

/// The routine name.
pub const ROUTINE: [u8; 4] = *b"kesu";

/// A fade from whole to clear over a number of ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vanish {
    ticks: u16,
}

impl Vanish {
    /// The owned `kesu`: clear over 90 ticks from its first tick.
    pub const STANDARD: Self = Self { ticks: 90 };
    pub fn standard() -> Self {
        Self::STANDARD
    }
    /// How long the fade takes, in ticks.
    pub const fn ticks(self) -> u16 {
        self.ticks
    }
    /// The opacity `ticks` into the fade (1 before it, 0 once it is over).
    pub fn alpha(self, ticks: f32) -> f32 {
        if ticks.is_nan() {
            return 1.;
        }
        (1. - ticks / f32::from(self.ticks.max(1))).clamp(0., 1.)
    }
    /// Whether the fade has ended (the body is clear).
    pub fn ended(self, ticks: f32) -> bool {
        ticks >= f32::from(self.ticks)
    }
    /// The `kesu` of the system file's bytes as a fade: `None` when the file
    /// holds no `kesu`, an error when it is not one linear drive to clear
    /// from tick 0.
    pub fn read(system: &[u8]) -> Result<Option<Self>, String> {
        let Some(timeline) = Appear::read_named(system, ROUTINE)? else {
            return Ok(None);
        };
        match timeline.drives() {
            [drive] if drive.at == 0 && drive.alpha == 0. && drive.ticks > 0 => {
                Ok(Some(Self { ticks: drive.ticks }))
            }
            other => Err(format!("kesu is not one fade to clear: {other:?}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vanish_fades_from_whole_to_clear() {
        let v = Vanish::standard();
        assert_eq!(v.alpha(-5.), 1.);
        assert_eq!(v.alpha(0.), 1.);
        assert!((v.alpha(45.) - 0.5).abs() < 1e-6);
        assert_eq!(v.alpha(90.), 0.);
        assert_eq!(v.alpha(1e6), 0.);
        assert_eq!(v.alpha(f32::NAN), 1.);
        assert!(!v.ended(89.9) && v.ended(90.));
        let mut last = 1.;
        for t in 0..=90 {
            let a = v.alpha(t as f32);
            assert!(a <= last);
            last = a;
        }
    }

    /// Owned contract: the system file holds `kesu`, one fade to clear,
    /// and it is the engine's standard.
    #[test]
    fn system_kesu_is_the_standard_fade() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let bytes =
            std::fs::read(std::path::Path::new(&root).join(crate::ui_sounds::BANK)).unwrap();
        let vanish = Vanish::read(&bytes).unwrap().expect("system file has kesu");
        assert_eq!(vanish, Vanish::standard());
    }
}
