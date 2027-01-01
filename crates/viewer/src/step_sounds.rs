//! The player's footsteps (`FFXI_FOOTSTEPS`, `asset_cache::footsteps`): the
//! owned sound for the ground underfoot, the feet armour worn, the body size
//! and the weather, played as each foot of the drawn body comes down
//! (`crate::avatar::Playback::footfalls`).
//!
//! Every body built on a character's skeleton (the player, party members,
//! residents) is heard within [`RANGE`] of the camera, as in the client.
//! ENGINE: monsters and the Trusts drawn with their own models walk silently
//! (the baked shoes are those of the character bodies).
use asset_cache::footsteps::{Footsteps, Ground, Step};
use std::collections::HashMap;

/// How far from the camera a step is heard (yalms).
pub const RANGE: f32 = 30.;

/// The weathers whose steps sound wet (rain, squall, thunderstorm).
fn wet(weather: Option<u8>) -> bool {
    weather
        .and_then(|w| formats::weather::TAGS.get(usize::from(w)))
        .is_some_and(|t| [b"rain", b"squl", b"bolt"].contains(&t))
}

pub struct StepSounds {
    set: Footsteps,
    /// The ground of the area last walked in.
    ground: Option<(u16, Ground)>,
    decoded: HashMap<u32, Option<formats::bgw::Music>>,
}

impl StepSounds {
    /// Without the variable (or with a bad cache) steps stay silent.
    pub fn from_environment() -> Option<Self> {
        let path = std::env::var_os("FFXI_FOOTSTEPS")?;
        match asset_cache::footsteps::read(std::path::Path::new(&path)) {
            Ok(set) => {
                log::info!(
                    "owned footsteps: {} areas, {} sounds",
                    set.areas(),
                    set.waves.len()
                );
                Some(Self {
                    set,
                    ground: None,
                    decoded: HashMap::new(),
                })
            }
            Err(error) => {
                log::warn!("footsteps unavailable ({error}); silent steps");
                None
            }
        }
    }
    /// The foot points of `body` (its look race's number).
    pub fn feet(&self, body: u8) -> Option<[asset_cache::footsteps::Foot; 2]> {
        self.set.feet.get(&body).copied()
    }
    /// The sound of a step of `body` (its look race's number) wearing feet
    /// model `feet`, at `at` in `area`. A shoe the install has no sound for
    /// sounds as the body's own.
    pub fn step(
        &mut self,
        area: u16,
        at: glam::Vec3,
        (body, feet): (u8, u16),
        weather: Option<u8>,
    ) -> Option<&formats::bgw::Music> {
        if self.ground.as_ref().is_none_or(|(a, _)| *a != area) {
            let ground = match self.set.ground(area)? {
                Ok(ground) => ground,
                Err(error) => {
                    log::warn!("footstep ground of area {area}: {error}");
                    Ground::default()
                }
            };
            self.ground = Some((area, ground));
        }
        let ground = self.ground.as_ref()?.1.at(at).filter(|k| *k != 0)?;
        log::trace!("step of body {body} in feet {feet} on ground {ground} of area {area}");
        let wave = [feet, 0].into_iter().find_map(|model| {
            let (shoe, size) = *self.set.shoes.get(&(body, model))?;
            self.set.wave(
                area,
                Step {
                    ground,
                    shoe,
                    size,
                    wet: wet(weather),
                },
            )
        })?;
        let set = &self.set;
        self.decoded
            .entry(wave)
            .or_insert_with(|| match set.pcm(wave) {
                Ok(pcm) => Some(pcm).filter(|p| p.channels == 1),
                Err(error) => {
                    log::warn!("{error}");
                    None
                }
            })
            .as_ref()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn rain_makes_steps_wet() {
        let id = |tag: &[u8; 4]| {
            formats::weather::TAGS
                .iter()
                .position(|t| t == tag)
                .map(|i| i as u8)
        };
        assert!(super::wet(id(b"rain")));
        assert!(super::wet(id(b"squl")));
        assert!(!super::wet(id(b"suny")));
        assert!(!super::wet(None));
    }
}
