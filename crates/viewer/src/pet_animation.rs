//! Resource-neutral owned PET pose selection. Raw clip choices and scheduling
//! below are explicit authored visual policy, not named native action ordinals.
use asset_cache::puppetmaster_appearance::Registry;
use glam::{Mat4, Quat, Vec3};
use world_core::{
    pets::{self, Kind, Order},
    puppetmaster::{self as pup, Action, Frame},
    puppetmaster_circuits::Clock,
    puppetmaster_circuits_catalog as timed, puppetmaster_feedback_catalog as feedback,
    puppetmaster_toolkit::NativeSpell,
    puppetmaster_trial::boss,
};

// Authored clock policy:60 game ticks/s,30 common source units/s, multiplied
// by the stored raw clip rate. Neither constant certifies native scheduling.
const TICKS_PER_SECOND: f64 = 60.;
const SOURCE_FRAMES_PER_TICK: f64 = 0.5;
const RUN_METERS_PER_SECOND: f64 = 2.;
const MOVEMENT_DEADBAND: f64 = 0.0001;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Player,
    Hostile,
}
impl Slot {
    fn pet(self, field: &pets::Field) -> pets::State {
        match self {
            Self::Player => field.player(),
            Self::Hostile => field.hostile(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub profile: u16,
    pub generation: u32,
    pub tag: [u8; 4],
    pub frame: f32,
    pub transform: Mat4,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Movement {
    Still,
    Walk,
    Run,
}
#[derive(Clone, Copy, Debug)]
struct Sample {
    profile: u16,
    generation: u32,
    scene: u64,
    population: u64,
    tick: u64,
    position: Vec3,
    movement: Movement,
}
#[derive(Debug)]
pub struct Playback {
    slot: Slot,
    sample: Option<Sample>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PaidVisual {
    Raw([u8; 4]),
    Cast,
    Ranged,
}
fn paid_visual(action: u16, frame: Frame) -> Result<PaidVisual, String> {
    // Ordinary PTK stays its selected51. Boss exceptions below retain their
    // separate domain namespace; no eligibility is inferred from damage/text.
    if NativeSpell::from_action(action)
        .is_ok_and(|spell| world_core::puppetmaster_toolkit_catalog::row(spell).is_some())
    {
        return Ok(PaidVisual::Cast);
    }
    // Actual PPR exceptions have their own paid C000 receipt namespace. Only
    // those explicit domain spells qualify; owner WS/maneuvers are not PET casts.
    if [
        boss::Action::ExceptionalStun,
        boss::Action::ExceptionalShockSpikes,
    ]
    .into_iter()
    .chain(
        boss::ENFEEBLES
            .into_iter()
            .map(boss::Action::ExceptionalEnfeeble),
    )
    .any(|known| known.action_id() == action && known.spell().is_some())
    {
        return Ok(PaidVisual::Cast);
    }
    if let Some(old) = Action::decode(action) {
        if old.spell() {
            return Ok(PaidVisual::Cast);
        }
        if old.ranged() {
            return if frame == Frame::Sharpshot {
                Ok(PaidVisual::Ranged)
            } else {
                Err(format!(
                    "No raw ranged pose for automaton frame {frame:?}, action{action}"
                ))
            };
        }
        if old == Action::Melee {
            return Ok(PaidVisual::Raw(*b"at00"));
        }
    }
    if let Some(ws) = feedback::ws(action) {
        if ws.magical {
            return Ok(PaidVisual::Cast);
        }
        // Authored reuse of observed distinct extension/overhead gestures.
        return match action {
            402 | 403 | 405 | 406 => Ok(PaidVisual::Raw(*b"at10")),
            407 | feedback::BONE_CRUSHER => Ok(PaidVisual::Raw(*b"at20")),
            _ => Err(format!(
                "Unmapped automaton physical WS visual action{action}"
            )),
        };
    }
    if let Some(row) = timed::timed(action) {
        return Ok(match row.clock {
            Clock::Strobe => PaidVisual::Raw(*b"btl0"),
            Clock::Bash => PaidVisual::Raw(*b"at10"),
            Clock::Flash | Clock::Shield | Clock::Converter | Clock::Erase | Clock::Economizer => {
                PaidVisual::Cast
            }
        });
    }
    if [
        world_core::puppetmaster_effects::REPLICATOR,
        world_core::puppetmaster_triggers::REACTIVE_SHIELD,
    ]
    .contains(&action)
    {
        return Ok(PaidVisual::Cast);
    }
    Err(format!("Unknown automaton paid visual action{action:#06x}"))
}
fn native(pet: pets::State) -> Option<(u16, Frame)> {
    if !pet.present() || !pet.alive() || !pet.placed() || pet.kind() != Some(Kind::Automaton) {
        return None;
    }
    let profile = pet.profile_reference()?.id;
    let (_, frame) = pup::assembly_from_profile(profile)?;
    Some((profile, frame))
}
fn quote(
    tag: [u8; 4],
    lookup: &impl Fn([u8; 4]) -> Result<(f32, f32), String>,
) -> Result<(f32, f32), String> {
    let (period, rate) = lookup(tag)?;
    if !period.is_finite() || period <= 0. || !rate.is_finite() || rate <= 0. {
        return Err("Invalid declared automaton raw clip period/rate".into());
    }
    Ok((period, rate))
}
impl Playback {
    pub fn new(slot: Slot) -> Self {
        Self { slot, sample: None }
    }
    pub fn pose(
        &mut self,
        field: &pets::Field,
        tick: u64,
        registry: &Registry,
    ) -> Result<Option<Pose>, String> {
        let pet = self.slot.pet(field);
        let Some((profile, _)) = native(pet) else {
            self.sample = None;
            return Ok(None);
        };
        let Some(rig) = registry.get(profile) else {
            self.sample = None;
            return Ok(None);
        };
        if rig.profile() != profile {
            self.sample = None;
            return Err("Automaton renderer profile binding mismatch".into());
        }
        self.project(pet, tick, &|tag| Ok((rig.period(tag)?, rig.rate(tag)?)))
    }
    fn project(
        &mut self,
        pet: pets::State,
        tick: u64,
        lookup: &impl Fn([u8; 4]) -> Result<(f32, f32), String>,
    ) -> Result<Option<Pose>, String> {
        let Some((profile, frame)) = native(pet) else {
            self.sample = None;
            return Ok(None);
        };
        let previous = self.sample.filter(|s| {
            s.profile == profile
                && s.generation == pet.generation()
                && s.scene == pet.scene()
                && s.population == pet.population()
        });
        let position = pet.position();
        let movement = if let Some(old) = previous {
            if tick == old.tick && position == old.position {
                old.movement
            } else if tick < old.tick {
                Movement::Still
            } else {
                let distance = position.as_dvec3().distance(old.position.as_dvec3());
                if distance <= MOVEMENT_DEADBAND {
                    Movement::Still
                } else if tick == old.tick {
                    Movement::Walk
                } else if distance * TICKS_PER_SECOND / (tick - old.tick) as f64
                    >= RUN_METERS_PER_SECOND
                {
                    Movement::Run
                } else {
                    Movement::Walk
                }
            }
        } else {
            Movement::Still
        };
        let result = (|| {
            let (tag, source_frame) = if let Some(paid) = pet.pending() {
                if paid.generation != pet.generation()
                    || paid.scene != pet.scene()
                    || paid.windup == 0
                    || paid.remaining > paid.windup
                {
                    return Err("Automaton visual paid context is inconsistent".into());
                }
                let elapsed = u32::from(paid.windup - paid.remaining);
                let duration = u32::from(paid.windup);
                let (tag, fraction) = match paid_visual(paid.action, frame)? {
                    PaidVisual::Raw(tag) => (tag, elapsed as f32 / duration as f32),
                    // Fit ma10 to the first two thirds, then hold ma20. This
                    // schedule is authored and uses only saved paid progress.
                    PaidVisual::Cast => {
                        if elapsed * 3 < duration * 2 {
                            (*b"ma10", (elapsed * 3) as f32 / (duration * 2) as f32)
                        } else {
                            (*b"ma20", 0.)
                        }
                    }
                    PaidVisual::Ranged => {
                        let scaled = elapsed * 3;
                        let part = (scaled / duration).min(2);
                        let fraction = if elapsed == duration {
                            1.
                        } else {
                            (scaled - part * duration) as f32 / duration as f32
                        };
                        ([*b"wz00", *b"wz10", *b"wz20"][part as usize], fraction)
                    }
                };
                let (period, _) = quote(tag, lookup)?;
                (tag, period * fraction.clamp(0., 1.))
            } else {
                let tag = match movement {
                    Movement::Walk => *b"wlk0",
                    Movement::Run => *b"run0",
                    Movement::Still if pet.order() == Order::Attack && pet.target().is_some() => {
                        *b"btl0"
                    }
                    Movement::Still => *b"idl0",
                };
                let (period, rate) = quote(tag, lookup)?;
                let phase =
                    (tick as f64 * SOURCE_FRAMES_PER_TICK * f64::from(rate)) % f64::from(period);
                (tag, phase as f32)
            };
            let transform =
                Mat4::from_rotation_translation(Quat::from_rotation_y(pet.heading()), position);
            if !transform.is_finite() || !source_frame.is_finite() {
                return Err("Nonfinite automaton visual pose".into());
            }
            Ok(Pose {
                profile,
                generation: pet.generation(),
                tag,
                frame: source_frame,
                transform,
            })
        })();
        match result {
            Ok(pose) => {
                self.sample = Some(Sample {
                    profile,
                    generation: pet.generation(),
                    scene: pet.scene(),
                    population: pet.population(),
                    tick,
                    position,
                    movement,
                });
                Ok(Some(pose))
            }
            Err(error) => {
                self.sample = None;
                Err(error)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::{
        pets::{Admission, Owner, Target},
        puppetmaster::Head,
        spellbook::Spell,
    };
    // Analytical prior eligibility/pose inputs, not job admission or native
    // cache proof. The real domain creates/pays/ticks all PET pending contexts.
    fn field(profile: u16) -> pets::Field {
        let mut field = pets::Field::default();
        field
            .player_mut()
            .admit(Admission::called(Owner::Player, profile, 70, 31, 41).unwrap())
            .unwrap();
        field.player_mut().place(31, 41, Vec3::ZERO, 0.);
        field
    }
    fn info(_tag: [u8; 4]) -> Result<(f32, f32), String> {
        Ok((30., 1.))
    }
    fn project(play: &mut Playback, field: &pets::Field, tick: u64) -> Option<Pose> {
        play.project(play.slot.pet(field), tick, &info).unwrap()
    }
    fn begin(field: &mut pets::Field, action: u16, windup: u16) {
        assert!(field.player_mut().begin_action(
            action,
            Target::Enemy(1),
            windup,
            windup + 120,
            0,
            0
        ));
    }
    fn ticks(field: &mut pets::Field, count: u16) {
        for _ in 0..count {
            field.player_mut().tick();
            field.hostile_mut().tick();
        }
    }
    #[test]
    fn puppetmaster_pet_playback_all24_bindings_and_optional_foundation() {
        for slot in [Slot::Player, Slot::Hostile] {
            assert_eq!(
                project(&mut Playback::new(slot), &pets::Field::default(), 0),
                None
            );
        }
        for head in Head::ALL {
            for frame in Frame::ALL {
                let f = field(pup::profile(head, frame));
                let before = f.encode();
                let mut play = Playback::new(Slot::Player);
                let pose = project(&mut play, &f, 13).unwrap();
                assert_eq!(
                    (pose.profile, pose.generation, pose.tag, pose.frame),
                    (
                        pup::profile(head, frame),
                        f.player().generation(),
                        *b"idl0",
                        6.5
                    )
                );
                assert_eq!(pose.transform, Mat4::IDENTITY);
                assert_eq!(f.encode(), before);
                assert_eq!(play.pose(&f, 13, &Registry::default()).unwrap(), None);
            }
        }
        let generic = field(5);
        assert_eq!(project(&mut Playback::new(Slot::Player), &generic, 0), None);
        let other = field(2);
        assert_eq!(project(&mut Playback::new(Slot::Player), &other, 0), None);
    }
    #[test]
    fn puppetmaster_pet_playback_paid_phases_restore_interruption_and_no_replay() {
        let mut f = field(38);
        f.player_mut().set_target(Some(Target::Enemy(1)));
        f.player_mut().set_order(Order::Attack);
        begin(&mut f, Action::Melee as u16, 15);
        ticks(&mut f, 6);
        let before = f.encode();
        let mut play = Playback::new(Slot::Player);
        let pose = project(&mut play, &f, 900).unwrap();
        assert_eq!((pose.tag, pose.frame), (*b"at00", 12.));
        assert_eq!(project(&mut play, &f, 900), Some(pose));
        assert_eq!(
            project(&mut play, &f, 9999),
            Some(pose),
            "paid phase ignores wall/global time"
        );
        let restored = pets::Field::decode(&before).unwrap();
        assert_eq!(
            project(&mut Playback::new(Slot::Player), &restored, 900),
            Some(pose)
        );
        assert_eq!(f.encode(), before);
        f.player_mut().cancel_action();
        assert!(f.player().recovery() > 0);
        assert_eq!(project(&mut play, &f, 900).unwrap().tag, *b"btl0");
        ticks(&mut f, 200);
        assert_eq!(project(&mut play, &f, 1100).unwrap().tag, *b"btl0");
        f.player_mut().set_target(None);
        f.player_mut().set_order(Order::Follow);
        assert_eq!(project(&mut play, &f, 1100).unwrap().tag, *b"idl0");
    }
    #[test]
    fn puppetmaster_pet_playback_known_domain_actions_and_explicit_classes() {
        for action in Action::ALL {
            assert!(
                paid_visual(*action as u16, Frame::Sharpshot).is_ok(),
                "{action:?}"
            );
        }
        for row in world_core::puppetmaster_toolkit_catalog::SPELLS {
            assert_eq!(
                paid_visual(row.spell.action(), Frame::Stormwaker).unwrap(),
                PaidVisual::Cast
            );
        }
        for row in feedback::WEAPON_SKILLS {
            assert!(paid_visual(row.action, Frame::Sharpshot).is_ok());
        }
        for row in timed::TIMED {
            assert!(paid_visual(row.action, Frame::Harlequin).is_ok());
        }
        assert_eq!(
            paid_visual(NativeSpell::AbsorbInt.action(), Frame::Harlequin).unwrap(),
            PaidVisual::Cast
        );
        assert_eq!(
            paid_visual(Action::CannibalBlade as u16, Frame::Valoredge).unwrap(),
            PaidVisual::Raw(*b"at20")
        );
        assert_eq!(
            paid_visual(Action::MagicMortar as u16, Frame::Stormwaker).unwrap(),
            PaidVisual::Cast
        );
        assert!(paid_visual(401, Frame::Harlequin).is_err());
        assert!(paid_visual(65000, Frame::Harlequin).is_err());
        assert!(
            paid_visual(NativeSpell::Common(Spell::Stun).action(), Frame::Harlequin).is_err(),
            "exceptionalStun never extends ordinaryPTK51"
        );
        for action in [
            world_core::puppetmaster_effects::REPLICATOR,
            world_core::puppetmaster_triggers::REACTIVE_SHIELD,
        ] {
            assert_eq!(
                paid_visual(action, Frame::Harlequin).unwrap(),
                PaidVisual::Cast
            );
        }
        for action in [
            boss::Action::ExceptionalStun,
            boss::Action::ExceptionalShockSpikes,
        ]
        .into_iter()
        .chain(
            boss::ENFEEBLES
                .into_iter()
                .map(boss::Action::ExceptionalEnfeeble),
        ) {
            assert_eq!(
                paid_visual(action.action_id(), Frame::Harlequin).unwrap(),
                PaidVisual::Cast
            );
        }
        assert!(paid_visual(boss::Action::Maneuver(0).action_id(), Frame::Harlequin).is_err());
    }
    #[test]
    fn puppetmaster_pet_playback_cast_and_ranged_thirds_use_actual_saved_progress() {
        let mut f = field(pup::profile(Head::Stormwaker, Frame::Stormwaker));
        begin(&mut f, NativeSpell::Common(Spell::Fire).action(), 120);
        let mut play = Playback::new(Slot::Player);
        assert_eq!(project(&mut play, &f, 0).unwrap().tag, *b"ma10");
        ticks(&mut f, 40);
        assert_eq!(project(&mut play, &f, 40).unwrap().frame, 15.);
        ticks(&mut f, 40);
        let late = project(&mut play, &f, 80).unwrap();
        assert_eq!((late.tag, late.frame), (*b"ma20", 0.));
        let mut f = field(pup::profile(Head::Sharpshot, Frame::Sharpshot));
        begin(&mut f, Action::Ranged as u16, 60);
        let mut play = Playback::new(Slot::Player);
        assert_eq!(
            (
                project(&mut play, &f, 0).unwrap().tag,
                project(&mut play, &f, 0).unwrap().frame
            ),
            (*b"wz00", 0.)
        );
        ticks(&mut f, 10);
        assert_eq!(project(&mut play, &f, 10).unwrap().frame, 15.);
        ticks(&mut f, 10);
        assert_eq!(
            (
                project(&mut play, &f, 20).unwrap().tag,
                project(&mut play, &f, 20).unwrap().frame
            ),
            (*b"wz10", 0.)
        );
        ticks(&mut f, 20);
        assert_eq!(project(&mut play, &f, 40).unwrap().tag, *b"wz20");
        ticks(&mut f, 20);
        assert_eq!(project(&mut play, &f, 60).unwrap().frame, 30.);
        f.player_mut().take_ready_action().unwrap();
        assert_eq!(project(&mut play, &f, 60).unwrap().tag, *b"idl0");
    }
    #[test]
    fn puppetmaster_pet_playback_movement_pause_transform_and_lifetime_independence() {
        let mut f = field(38);
        let mut player = Playback::new(Slot::Player);
        let mut hostile = Playback::new(Slot::Hostile);
        assert_eq!(project(&mut player, &f, 0).unwrap().tag, *b"idl0");
        f.player_mut().set_position(Vec3::X * 0.1, 0.4);
        let walk = project(&mut player, &f, 6).unwrap();
        assert_eq!(walk.tag, *b"wlk0");
        assert_eq!(
            walk.transform,
            Mat4::from_rotation_translation(Quat::from_rotation_y(0.4), Vec3::X * 0.1)
        );
        assert_eq!(project(&mut player, &f, 6), Some(walk));
        f.player_mut().set_position(Vec3::X, 0.4);
        let run = project(&mut player, &f, 12).unwrap();
        assert_eq!(run.tag, *b"run0");
        assert_eq!(project(&mut player, &f, 12), Some(run));
        f.hostile_mut()
            .admit(Admission::called(Owner::Hostile(1), 45, 70, 31, 41).unwrap())
            .unwrap();
        f.hostile_mut().place(31, 41, Vec3::Z, 1.);
        let hp = project(&mut hostile, &f, 12).unwrap();
        assert_eq!((hp.profile, hp.tag), (45, *b"idl0"));
        assert_eq!(project(&mut player, &f, 13).unwrap().tag, *b"idl0");
        f.player_mut().arrive_local();
        assert_eq!(project(&mut player, &f, 14), None);
        assert_eq!(project(&mut hostile, &f, 14).unwrap().profile, 45);
        f.player_mut().place(32, 42, Vec3::X * 20., 0.);
        assert_eq!(project(&mut player, &f, 15).unwrap().tag, *b"idl0");
        let old = f.player().generation();
        f.player_mut().retire();
        f.player_mut()
            .admit(Admission::called(Owner::Player, 39, 70, 32, 42).unwrap())
            .unwrap();
        f.player_mut().place(32, 42, Vec3::X * 100., 0.);
        let replacement = project(&mut player, &f, 16).unwrap();
        assert_ne!(replacement.generation, old);
        assert_eq!((replacement.profile, replacement.tag), (39, *b"idl0"));
        let hp = f.player().hp();
        f.player_mut().receive_damage(hp);
        assert_eq!(
            project(&mut player, &f, 17),
            None,
            "no invented corpse or death event"
        );
    }
    #[test]
    fn puppetmaster_pet_playback_unknown_action_is_reported_without_state_mutation() {
        let mut f = field(38);
        begin(&mut f, 65000, 15);
        let before = f.encode();
        let mut play = Playback::new(Slot::Player);
        assert!(play
            .project(f.player(), 0, &info)
            .unwrap_err()
            .contains("Unknown automaton paid visual"));
        assert_eq!(f.encode(), before);
        assert!(play.sample.is_none());
    }
    #[test]
    fn puppetmaster_pet_playback_exact_hostile_trial_spell_context_is_resource_neutral() {
        let mut f = field(38);
        let owner = world_core::puppetmaster_trial::MENTOR_ACTOR;
        assert!(f
            .hostile_mut()
            .admit(Admission::called(Owner::Hostile(owner), 38, 70, 31, 41).unwrap())
            .unwrap());
        assert!(f.hostile_mut().place(31, 41, Vec3::X, 0.5));
        let action = boss::Action::ExceptionalStun;
        let (windup, recovery) = action.timing();
        let before_mp = f.hostile().mp();
        assert!(f.hostile_mut().begin_action(
            action.action_id(),
            Target::Friendly(pets::Recipient::Player),
            windup,
            recovery,
            action.mp(),
            0
        ));
        assert_eq!(f.hostile().mp(), before_mp - action.mp());
        ticks(&mut f, 80);
        let before = f.encode();
        let pose = project(&mut Playback::new(Slot::Hostile), &f, 80).unwrap();
        assert_eq!((pose.profile, pose.tag, pose.frame), (38, *b"ma20", 0.));
        assert_eq!(f.encode(), before);
        assert!(f.player().pending().is_none());
    }
    #[test]
    fn puppetmaster_pet_playback_stored_rate_and_same_generation_profile_change() {
        let f = field(38);
        let mut play = Playback::new(Slot::Player);
        let pose = play
            .project(f.player(), 20, &|_| Ok((30., 0.5)))
            .unwrap()
            .unwrap();
        assert_eq!(pose.frame, 5.);
        let mut changed = field(41);
        assert_eq!(changed.player().generation(), f.player().generation());
        assert!(changed.player_mut().set_position(Vec3::X * 100., 0.));
        let before = changed.encode();
        let next = project(&mut play, &changed, 21).unwrap();
        assert_eq!(
            (next.profile, next.tag),
            (41, *b"idl0"),
            "new profile retires old velocity tracking"
        );
        assert_eq!(changed.encode(), before);
        assert!(play
            .project(changed.player(), 21, &|_| Ok((0., 1.)))
            .is_err());
    }
}
