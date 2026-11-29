//! Native PCM playback of explicitly selected owned BGW v0 music and authored cues.
pub mod cues;
pub mod playback;
pub mod voices;

/// High-level mix buses, matching the client's own volume concepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioBus {
    /// Background music (track-level).
    Bgm,
    /// Background sound (zone ambience).
    Bgs,
    /// Menus/UI feedback.
    Se,
    /// World effects (spells, WS, mob skills).
    Fx,
}

impl AudioBus {
    pub const ALL: [Self; 4] = [Self::Bgm, Self::Bgs, Self::Se, Self::Fx];
}
