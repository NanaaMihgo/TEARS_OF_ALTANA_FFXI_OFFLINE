//! A resident who answers in the talk window turns to the player and plays
//! its talk gesture.
//!
//! `Cutscene::plain_talk` uses the gesture too, for an owned event of the
//! player and one speaker whose script turns the speaker and names no
//! gesture (ENGINE: the original shows none there).
//!
//! In an owned event the event's own script turns and moves its speakers.
//! A plain line has no script here. The gesture is the owned one: routine
//! `tlk0` of the file the zone scripts name for that body (a player race's
//! motion bank, or for a model the file its own event blocks use most).
//! The clip loops until a script ends it. ENGINE: a plain line plays it once
//! a page for as long as the mouth moves (`field_speech`), and the turn takes
//! a quarter of a second there and back.
use crate::npc_animation::Playback;
use asset_cache::original_emote::{EventRoutine, TaruEventRig};
use glam::Vec3;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, OnceLock};
use world_core::appearance::BodyKey;

const TALK: [u8; 4] = *b"tlk0";
/// Ticks the gesture eases out over.
const EASE: u16 = 16;
/// Seconds of a turn to the player or back.
const TURN: f32 = 0.25;

/// The talk bank a race's own scripts name (op 0x66).
fn race_file(body: BodyKey) -> Option<u32> {
    formats::event::race_motion_file(match body {
        BodyKey::HumeMale => 0,
        BodyKey::HumeFemale => 10,
        BodyKey::ElvaanMale => 20,
        BodyKey::ElvaanFemale => 30,
        BodyKey::TarutaruMale | BodyKey::TarutaruFemale => 40,
        BodyKey::Mithra => 50,
        BodyKey::Galka => 60,
    })
}

/// The file each model's own event blocks name most for its talk (op 0x5B
/// on the block's own actor).
fn model_files(events: &asset_cache::events::Events) -> HashMap<u16, u32> {
    let mut uses: BTreeMap<u16, BTreeMap<u32, usize>> = BTreeMap::new();
    for zone in events.zones.values() {
        for block in &zone.data.script.blocks {
            let Some(model) = world_core::lsb_npcs::drawn_model(block.actor) else {
                continue;
            };
            for op in block.code.windows(15).filter(|c| c[0] == 0x5B) {
                let word = u16::from_le_bytes([op[1], op[2]]);
                let actor = u32::from_le_bytes([op[3], op[4], op[5], op[6]]);
                // Its own id, or a special id (itself among them).
                if op[11..15] != TALK
                    || word & 0x8000 == 0
                    || (actor != block.actor && actor < 0x7FFF_FFF1)
                {
                    continue;
                }
                let id = block.constants.get(usize::from(word & 0x7FFF));
                if let Some(id) = id.and_then(|id| u32::try_from(*id).ok()) {
                    let file = formats::event::event_motion_file(id);
                    if events.motions.contains_key(&file) {
                        *uses.entry(model).or_default().entry(file).or_default() += 1;
                    }
                }
            }
        }
    }
    uses.into_iter()
        .filter_map(|(model, files)| {
            let best = files
                .into_iter()
                .max_by_key(|(file, n)| (*n, std::cmp::Reverse(*file)))?;
            Some((model, best.0))
        })
        .collect()
}

#[derive(Default)]
pub struct ResidentTalk {
    routines: HashMap<(u32, usize, bool), Option<Arc<EventRoutine>>>,
    /// The page last shown.
    page: Option<(u32, usize)>,
    /// The gesture playing: whose, and its age in ticks.
    gesture: Option<(u32, Arc<EventRoutine>, f32)>,
    /// Who faces the player, how far it has turned (0 to 1), and where to.
    turn: Option<(u32, f32, Vec3)>,
}

impl ResidentTalk {
    /// The open page this frame (`None`: no talk window). `body` finds the
    /// speaker's body.
    pub fn observe<'a>(
        &mut self,
        page: Option<(u32, usize, &str)>,
        player: Vec3,
        dt: f32,
        events: Option<&asset_cache::events::Events>,
        body: impl FnOnce(u32) -> Option<&'a Playback>,
    ) {
        let dt = if dt.is_finite() {
            dt.clamp(0., 0.1)
        } else {
            0.
        };
        if let Some((_, _, age)) = &mut self.gesture {
            *age += dt * 60.;
        }
        let page = page.filter(|(id, ..)| world_core::lsb_npcs::is_person(*id));
        // One mouth movement per 20 characters, 142 ticks apart.
        let spoken = page.map_or(0, |(_, _, text)| text.chars().count().div_ceil(20)) * 142;
        let page = page.map(|(id, page, _)| (id, page));
        if page != self.page {
            self.page = page;
            if let (Some((id, _)), Some(events)) = (page, events) {
                if let Some(routine) = body(id).and_then(|b| self.routine(id, b, events)) {
                    let routine = Arc::new(routine.lasting(spoken as f32, EASE));
                    self.gesture = Some((id, routine, 0.));
                }
            }
        }
        if self
            .gesture
            .as_ref()
            .is_some_and(|(_, r, age)| r.window().is_none_or(|w| *age >= w))
        {
            self.gesture = None;
        }
        match (page, &mut self.turn) {
            (Some((id, _)), Some((who, by, at))) if *who == id => {
                *by = (*by + dt / TURN).min(1.);
                *at = player;
            }
            (Some((id, _)), turn) => *turn = Some((id, (dt / TURN).min(1.), player)),
            (None, Some((_, by, _))) if *by > 0. => *by -= dt / TURN,
            (None, turn) => *turn = None,
        }
    }

    fn routine(
        &mut self,
        id: u32,
        body: &Playback,
        events: &asset_cache::events::Events,
    ) -> Option<Arc<EventRoutine>> {
        let (file, bones, rig) = match body {
            Playback::Hume(p) | Playback::BoundHume(p) => (
                race_file(p.appearance().body())?,
                p.bone_count(),
                p.character().canonical_taru_event_rig().ok(),
            ),
            Playback::Creature { rig, .. } => {
                let model = world_core::lsb_npcs::drawn_model(id)?;
                // One events cache a run.
                static MODELS: OnceLock<HashMap<u16, u32>> = OnceLock::new();
                let models = MODELS.get_or_init(|| model_files(events));
                (*models.get(&model)?, rig.bone_count(), None)
            }
            _ => return None,
        };
        let creature = matches!(body, Playback::Creature { .. });
        let rig = rig.filter(|_| TaruEventRig::certified_file(file));
        self.routines
            .entry((file, bones, creature))
            .or_insert_with(|| {
                let bytes = events.motions.get(&file)?;
                let found = match rig {
                    Some(rig) => EventRoutine::resolve_taru_pc_core(bytes, file, TALK, &rig),
                    None if creature => EventRoutine::resolve_creature(bytes, TALK, bones),
                    None => EventRoutine::resolve(bytes, TALK, bones),
                };
                match found {
                    Ok(r) => Some(Arc::new(r)),
                    Err(error) => {
                        log::warn!("talk gesture {file}, {bones} bones: {error}");
                        None
                    }
                }
            })
            .clone()
    }

    /// The gesture `id` plays now and its age in ticks.
    pub fn gesture(&self, id: u32) -> Option<(Arc<EventRoutine>, f32)> {
        self.gesture
            .as_ref()
            .filter(|(who, ..)| *who == id)
            .map(|(_, r, age)| (r.clone(), *age))
    }

    /// `heading` of `id` standing at `at`, turned toward the player while it
    /// talks.
    pub fn heading(&self, id: u32, at: Vec3, heading: f32) -> f32 {
        let Some((_, by, player)) = self.turn.filter(|(who, ..)| *who == id) else {
            return heading;
        };
        let to = player - at;
        if to.x.hypot(to.z) < 0.05 {
            return heading;
        }
        let turn = (to.x.atan2(to.z) - heading + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        let by = by.clamp(0., 1.);
        heading + turn * by * by * (3. - 2. * by)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_speaker_turns_to_the_player_and_back() {
        let id = world_core::lsb_npcs::area_npcs(235).next().unwrap().id;
        let mut talk = ResidentTalk::default();
        let east = Vec3::new(3., 0., 0.);
        let mut step = |page: Option<(u32, usize)>, n| {
            for _ in 0..n {
                talk.observe(
                    page.map(|(id, n)| (id, n, "Hm.")),
                    east,
                    1. / 60.,
                    None,
                    |_| None,
                );
            }
            (
                talk.heading(id, Vec3::ZERO, 0.),
                talk.heading(id + 1, Vec3::ZERO, 0.),
            )
        };
        let quarter = std::f32::consts::FRAC_PI_2;
        let (part, other) = step(Some((id, 0)), 5);
        assert!(part > 0. && part < quarter, "{part}");
        assert_eq!(other, 0.);
        assert!((step(Some((id, 1)), 20).0 - quarter).abs() < 1e-4);
        assert!(step(None, 5).0 < quarter);
        assert_eq!(step(None, 20).0, 0.);
    }

    /// Every race's talk bank holds the gesture, and it fits a body.
    #[test]
    fn owned_every_race_has_its_talk_gesture() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let tables = formats::ftable::FileTables::open(&root).unwrap();
        for (body, bones) in [
            (BodyKey::HumeMale, 94),
            (BodyKey::HumeFemale, 97),
            (BodyKey::ElvaanMale, 99),
            (BodyKey::ElvaanFemale, 99),
            (BodyKey::TarutaruMale, 83),
            (BodyKey::Mithra, 108),
            (BodyKey::Galka, 107),
        ] {
            let at = tables.resolve(race_file(body).unwrap() as usize).unwrap();
            let bytes = std::fs::read(formats::ftable::FileTables::path_for(&root, &at)).unwrap();
            let r = EventRoutine::resolve(&bytes, TALK, bones);
            assert!(
                matches!(&r, Ok(r) if r.lasting(300., EASE).window().is_some_and(|w| w < 900.)),
                "{body:?}: {:?}",
                r.map(|r| r.window())
            );
        }
    }
}
