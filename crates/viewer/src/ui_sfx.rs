//! Stage G1: the owned interface sounds (`FFXI_UI_SFX`, an
//! `asset_cache::ui_sounds` cache), decoded once and played at full volume,
//! unpositioned, on whichever audio stream is active. Stage S3k: the
//! level-up / level-down jingle on the player's own level change.
use asset_cache::ui_sounds::{self, UiSound};
use formats::bgw::Music;

pub struct UiSfx {
    pcm: Vec<(UiSound, Music)>,
    /// Last battle-feed sequence observed for level sounds (`None` until
    /// the first observation, which never replays old events).
    level_seen: Option<Option<u64>>,
}
impl UiSfx {
    /// Without the variable (or with a bad cache) the interface stays silent.
    pub fn from_environment() -> Option<Self> {
        let path = std::env::var_os("FFXI_UI_SFX")?;
        let loaded = ui_sounds::read(std::path::Path::new(&path)).and_then(|sounds| {
            UiSound::ALL
                .into_iter()
                .map(|s| sounds.pcm(s).map(|m| (s, m)))
                .collect::<Result<Vec<_>, _>>()
        });
        match loaded {
            Ok(pcm) => {
                log::info!("owned interface sounds loaded; source file reads disabled");
                Some(Self {
                    pcm,
                    level_seen: None,
                })
            }
            Err(error) => {
                log::warn!("owned interface sounds unavailable ({error}); silent interface");
                None
            }
        }
    }
    /// Plays the level sound for level changes new since the last call.
    pub fn observe_level(
        &mut self,
        entries: &std::collections::VecDeque<world_core::battle::Entry>,
        stream: &crate::music::Bgm,
    ) {
        let last = entries.back().map(|e| e.sequence);
        let Some(since) = self.level_seen.replace(last) else {
            return;
        };
        // A feed that went backwards (a new session) is re-based silently.
        if since.is_some_and(|s| last < Some(s)) {
            return;
        }
        if let Some(sound) = level_sound(entries, since) {
            self.play(sound, stream);
        }
    }
    pub fn play(&self, sound: UiSound, stream: &crate::music::Bgm) -> bool {
        self.pcm
            .iter()
            .find(|(s, _)| *s == sound)
            .is_some_and(|(_, m)| m.channels == 1 && stream.play_pcm(&m.samples, m.rate, 1.))
    }
}

/// Stage S3k: the level-up (`0007`) or level-down (`0022`) sound for the
/// newest level change among `entries` after sequence `since`.
pub fn level_sound(
    entries: &std::collections::VecDeque<world_core::battle::Entry>,
    since: Option<u64>,
) -> Option<UiSound> {
    entries
        .iter()
        .rev()
        .take_while(|e| since.is_none_or(|s| e.sequence > s))
        .find_map(|e| match e.kind {
            world_core::battle::Kind::Level { up, .. } => Some(if up {
                UiSound::LevelUp
            } else {
                UiSound::LevelDown
            }),
            _ => None,
        })
}

/// The original's target sound for a selection change: acquiring from none
/// (`0009`) or switching to another target (`0010`); clearing is silent.
pub fn target_sound(before: Option<u32>, after: Option<u32>) -> Option<UiSound> {
    match (before, after) {
        (None, Some(_)) => Some(UiSound::TargetAcquired),
        (Some(a), Some(b)) if a != b => Some(UiSound::TargetChanged),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn level_changes_pick_the_level_sound() {
        use world_core::battle::{Entry, Kind};
        let entry = |sequence, kind| Entry {
            presentation: None,
            sequence,
            tick: sequence,
            kind,
        };
        let level = |up| Kind::Level {
            job: None,
            level: 3,
            up,
        };
        let o = world_core::practice::Opponent::Rival;
        let feed: std::collections::VecDeque<_> = [
            entry(1, Kind::Started(o)),
            entry(2, level(true)),
            entry(3, Kind::Stopped(o)),
        ]
        .into();
        assert_eq!(level_sound(&feed, None), Some(UiSound::LevelUp));
        assert_eq!(level_sound(&feed, Some(1)), Some(UiSound::LevelUp));
        assert_eq!(level_sound(&feed, Some(2)), None);
        let down: std::collections::VecDeque<_> = [entry(4, level(false))].into();
        assert_eq!(level_sound(&down, Some(3)), Some(UiSound::LevelDown));
    }

    #[test]
    fn target_sounds_mark_acquire_and_switch_only() {
        assert_eq!(target_sound(None, Some(4)), Some(UiSound::TargetAcquired));
        assert_eq!(target_sound(Some(4), Some(5)), Some(UiSound::TargetChanged));
        assert_eq!(target_sound(Some(4), Some(4)), None);
        assert_eq!(target_sound(Some(4), None), None);
        assert_eq!(target_sound(None, None), None);
    }
}
