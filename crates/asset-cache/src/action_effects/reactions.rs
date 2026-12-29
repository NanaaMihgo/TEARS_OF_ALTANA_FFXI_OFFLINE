//! Strict bridge from retained 21/25 presentation requests to PC overlay poses.
//! This shares the already decoded original_states 21 playback layout. Actor
//! predicates and effectB must be resolved by the producer, never synthesized.
use super::scheduler::ResolvedReaction;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playback {
    pub family: [u8; 4],
    pub amplitude: f32,
    pub rate: f32,
    pub loops: u8,
    pub blend_in: f32,
    pub blend_out: f32,
}
impl Playback {
    pub fn decode(request: &ResolvedReaction) -> Result<Self, String> {
        if request.slot != 5
            || ![*b"dfi?", *b"dbi?", *b"dfm?", *b"dbm?"].contains(&request.family)
            || request.fields.len() < 6
        {
            return Err("unsupported native reaction slot/family/extent".into());
        }
        let fields = &request.fields;
        // Exact supported native original_states layout: scale, rate, loops,
        // blend-in and blend-out. D is scheduler ownership, not clip stretch.
        let rate = f32::from_bits(fields[1]);
        let loops = fields[2] as u8 as i8;
        if !rate.is_finite() || rate < 0. || loops <= 0 {
            return Err(
                "unsupported native reaction reverse rate/infinite or prefinished loop state"
                    .into(),
            );
        }
        let amplitude = f32::from_bits(fields[0]);
        if !amplitude.is_finite() || amplitude < 0. {
            return Err("invalid native reaction amplitude".into());
        }
        let ticks = |bits| {
            let v = f32::from_bits(bits);
            if v.is_finite() && (0. ..=1000.).contains(&v) {
                Ok(v)
            } else {
                Err("invalid native reaction float blend ticks".to_string())
            }
        };
        Ok(Self {
            family: request.family,
            amplitude,
            rate,
            loops: loops as u8,
            blend_in: ticks(fields[3])?,
            blend_out: ticks(fields[4])?,
        })
    }
    /// PC overlay part6 is already cached from the recipient's legitimate
    /// MOVE+3 or engaged BATTLE companion. No other body's bank is a fallback.
    pub fn pc_tag(self) -> [u8; 4] {
        [self.family[0], self.family[1], self.family[2], b'6']
    }
    /// Explicit engine reconstruction policy: one eligible motion update per
    /// saved60Hz tick. This does not recover native variable-update history.
    /// Uses the real prepared controller end and holds its preceding frame at
    /// finite completion; D never stretches the source clip.
    pub fn sample_fixed60(
        self,
        motion: &formats::motion::Motion,
        age: f32,
    ) -> Result<Option<(f32, f32)>, String> {
        if !age.is_finite() || !(0. ..=8192.).contains(&age) {
            return Err("native reaction reconstruction exceeds bounded fixed60 policy".into());
        }
        let owner = Owner {
            generation: 1,
            model: 1,
        };
        let mut slot = Slot::new(owner);
        slot.start(owner, motion, self, ())?;
        for step in 0..age.ceil() as usize {
            slot.advance((age - step as f32).min(1.))?;
        }
        Ok(slot
            .presentation()
            .map(|view| (view.layers[0].frame, view.amplitude)))
    }
}
/// Recipient allocation plus selected model identity. A new allocation or
/// model must create a new slot; late requests cannot rebind a living owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner {
    pub generation: u64,
    pub model: u64,
}
#[derive(Clone, Debug, PartialEq)]
struct Layer<T> {
    binding: T,
    command: Playback,
    clip: [u8; 4],
    clock: crate::original_playback::Clock,
    blend: crate::original_playback::Blend,
}
/// One already selected pose controller. Pose coefficients are independent
/// from the slot's recursively accumulated overlay amplitude.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample<T> {
    pub binding: T,
    pub command: Playback,
    pub clip: [u8; 4],
    pub frame: f32,
    pub pose_weight: f32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Presentation<T> {
    pub layers: Vec<Sample<T>>,
    pub amplitude: f32,
}
/// Slot5 retains normal controller resources and samples at most its newest
/// three layers. Older superseded tasks finish their bounded retirement rather
/// than being confused with action scheduler or gameplay ownership.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot<T> {
    owner: Owner,
    layers: Vec<Layer<T>>,
}
impl<T: Clone> Slot<T> {
    pub fn new(owner: Owner) -> Self {
        Self {
            owner,
            layers: Vec::new(),
        }
    }
    pub fn owner(&self) -> Owner {
        self.owner
    }
    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }
    pub fn start(
        &mut self,
        owner: Owner,
        motion: &formats::motion::Motion,
        command: Playback,
        binding: T,
    ) -> Result<(), String> {
        use crate::original_playback::{Blend, Clock, Playback as Controller};
        if owner.generation == 0 || owner.model == 0 || owner != self.owner {
            return Err("reaction slot recipient generation/model mismatch".into());
        }
        if self.layers.len() >= 64 {
            return Err("reaction slot same-pass task bound exceeded".into());
        }
        if motion.tag[..3] != command.family[..3]
            || command.family[3] != b'?'
            || !command.amplitude.is_finite()
            || command.amplitude < 0.
            || !command.rate.is_finite()
            || command.rate < 0.
            || !(1..=127).contains(&command.loops)
            || [command.blend_in, command.blend_out]
                .iter()
                .any(|v| !v.is_finite() || !(0. ..=1000.).contains(v))
        {
            return Err("unsupported reaction slot source/playback".into());
        }
        let clock = Clock::new(
            motion,
            Controller {
                frame: 0.,
                speed: command.rate,
                loops: command.loops as i8,
                length_override: 0.,
            },
        )
        .map_err(str::to_string)?;
        let blend = Blend::new(command.blend_in).map_err(str::to_string)?;
        let mut next = self.clone();
        let replacing = if command.blend_in == 0. {
            1.
        } else {
            command.blend_in
        };
        if let Some(old) = next.layers.last_mut() {
            old.blend.supersede(replacing).map_err(str::to_string)?;
        }
        next.layers.push(Layer {
            binding,
            command,
            clip: motion.tag,
            clock,
            blend,
        });
        let from = next.layers.len().saturating_sub(3);
        for old in &mut next.layers[..from] {
            old.blend.supersede(1.).map_err(str::to_string)?;
        }
        // Constructor rule, once only: force oldest of the last3 stored
        // weights full even when fading. Subsequent service keeps its slope.
        if let Some(base) = next.layers.get_mut(from) {
            base.blend.make_base();
        }
        *self = next;
        Ok(())
    }
    /// One actual eligible motion update. The Clock decrements loops once per
    /// update even across a large delta, retaining the preceding frame on its
    /// finite end. Paused owners must not call this, including with dt0.
    pub fn advance(&mut self, delta: f32) -> Result<(), String> {
        use crate::original_playback::Advance;
        if !delta.is_finite() || delta < 0. {
            return Err("invalid reaction slot update delta".into());
        }
        let mut next = self.clone();
        let mut live = Vec::with_capacity(next.layers.len());
        for mut layer in next.layers.drain(..) {
            if !layer.blend.advance(delta).map_err(str::to_string)? {
                continue;
            }
            if layer.clock.advance(delta).map_err(str::to_string)? == Advance::Finished {
                layer
                    .blend
                    .fade(layer.command.blend_out)
                    .map_err(str::to_string)?;
            }
            live.push(layer);
        }
        next.layers = live;
        *self = next;
        Ok(())
    }
    pub fn samples(&self) -> Vec<Sample<T>> {
        self.layers
            .iter()
            .enumerate()
            .filter(|(index, _)| {
                !self
                    .layers
                    .get(index + 1)
                    .is_some_and(|next| next.blend.weight() == 1.)
            })
            .map(|(index, l)| Sample {
                binding: l.binding.clone(),
                command: l.command,
                clip: l.clip,
                frame: l.clock.frame(),
                pose_weight: if index == 0 { 1. } else { l.blend.weight() },
            })
            .collect()
    }
    pub fn presentation(&self) -> Option<Presentation<T>> {
        if self.layers.is_empty() {
            return None;
        }
        let amplitude = self.layers.iter().fold(0., |prior, l| {
            let weight = l.blend.weight();
            l.command.amplitude * weight + (1. - weight) * prior
        });
        Some(Presentation {
            layers: self.samples(),
            amplitude,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn clip() -> formats::motion::Motion {
        formats::motion::Motion {
            tag: *b"dfi6",
            record_offset: 0,
            header_word: 0,
            frame_count: 2,
            timing: 1.,
            bones: Vec::new().into(),
        }
    }
    fn request() -> ResolvedReaction {
        ResolvedReaction {
            family: *b"dfi?",
            slot: 5,
            authored_duration: 27,
            fields: vec![
                0.2f32.to_bits(),
                1f32.to_bits(),
                2,
                1f32.to_bits(),
                36f32.to_bits(),
                1,
                0,
            ],
        }
    }
    fn owner() -> Owner {
        Owner {
            generation: 7,
            model: 11,
        }
    }
    #[test]
    fn owned_action_slot5_different_amplitudes_compose_pose_then_apply_one_slot_amplitude() {
        let mut a = Playback::decode(&request()).unwrap();
        a.rate = 0.;
        let mut b = a;
        b.amplitude = 0.8;
        b.blend_in = 2.;
        let mut slot = Slot::new(owner());
        slot.start(owner(), &clip(), a, 4f32).unwrap();
        slot.start(owner(), &clip(), b, 8f32).unwrap();
        slot.advance(1.).unwrap();
        let view = slot.presentation().unwrap();
        assert_eq!(
            view.layers
                .iter()
                .map(|l| l.pose_weight)
                .collect::<Vec<_>>(),
            [1., 0.5]
        );
        assert_eq!(view.amplitude, 0.5);
        let pose = view
            .layers
            .iter()
            .fold(0., |pose, l| pose + (l.binding - pose) * l.pose_weight);
        assert_eq!(pose, 6.);
        assert_eq!(
            pose * view.amplitude,
            3.,
            "native overlap applies amplitude once after pose composition"
        );
        assert_ne!(
            pose * view.amplitude,
            3.68,
            "sequential lower-pose mixing by amp*weight is incorrect"
        );
    }
    #[test]
    fn owned_action_slot5_fourth_start_retains_resource_until_service_and_samples_last_three() {
        use std::sync::Arc;
        let resources = (0..4).map(Arc::new).collect::<Vec<_>>();
        let mut slot = Slot::new(owner());
        let mut command = Playback::decode(&request()).unwrap();
        command.rate = 0.;
        command.blend_in = 4.;
        for (index, resource) in resources.iter().enumerate() {
            command.amplitude = (index + 1) as f32 / 10.;
            slot.start(owner(), &clip(), command, resource.clone())
                .unwrap();
        }
        assert_eq!(
            slot.layers.len(),
            4,
            "fourth construction must not destroy its predecessor resource"
        );
        assert_eq!(Arc::strong_count(&resources[0]), 2);
        let view = slot.presentation().unwrap();
        assert_eq!(view.layers.len(), 3);
        assert_eq!(
            *view.layers[0].binding, 1,
            "oldest of last3 receives stored weight1"
        );
        assert_eq!(view.amplitude, 0.2);
        drop(view);
        slot.advance(0.).unwrap();
        assert_eq!(
            slot.layers.len(),
            3,
            "pending time0 retirement needs service, not a compulsory positive tick"
        );
        assert_eq!(
            Arc::strong_count(&resources[0]),
            1,
            "retirement releases the exact retained resource"
        );
        assert_eq!(slot.presentation().unwrap().amplitude, 0.2);
        drop(slot);
        assert!(
            resources.iter().all(|r| Arc::strong_count(r) == 1),
            "actor slot teardown releases every remaining resource"
        );
    }
    #[test]
    fn owned_action_slot5_controller_finite_frame_hold_and_fade_are_actor_owned() {
        let command = Playback::decode(&request()).unwrap();
        let mut slot = Slot::new(owner());
        slot.start(owner(), &clip(), command, "waist").unwrap();
        assert_eq!(
            (
                slot.samples()[0].frame,
                slot.presentation().unwrap().amplitude
            ),
            (0., 0.2)
        );
        for expected in [0.5, 0., 0.5, 0.5] {
            slot.advance(1.).unwrap();
            assert_eq!(slot.samples()[0].frame, expected);
        }
        slot.advance(18.).unwrap();
        assert_eq!(
            slot.samples()[0].frame,
            0.5,
            "fade preserves preceding controller frame"
        );
        assert!((slot.presentation().unwrap().amplitude - 0.1).abs() < 1e-6);
        slot.advance(18.).unwrap();
        assert!(
            slot.is_empty(),
            "motion-slot retirement is independent of action scheduler D"
        );
        slot.start(owner(), &clip(), command, "waist").unwrap();
        let before = slot.samples();
        assert!(slot.advance(f32::NAN).is_err());
        assert_eq!(slot.samples(), before, "invalid updates must be atomic");
    }
    #[test]
    fn owned_action_slot5_replacement_keeps_captured_bank_and_crossfades_existing_pose() {
        let mut first = Playback::decode(&request()).unwrap();
        first.amplitude = 0.8;
        let mut slot = Slot::new(owner());
        slot.start(owner(), &clip(), first, "target-waist").unwrap();
        for _ in 0..30 {
            slot.advance(1.).unwrap();
        }
        let previous = slot.presentation().unwrap().amplitude;
        let mut replacement = first;
        replacement.blend_in = 4.;
        replacement.blend_out = 48.;
        let mut back = clip();
        back.tag = *b"dbi6";
        replacement.family = *b"dbi?";
        slot.start(owner(), &back, replacement, "target-battle-class3")
            .unwrap();
        let birth = slot.samples();
        assert_eq!(
            birth.len(),
            2,
            "new reaction must not flatten a fading predecessor"
        );
        assert!(previous < first.amplitude);
        assert_eq!(birth[0].pose_weight, 1.);
        assert_eq!(birth[1].pose_weight, 0.);
        assert_eq!(
            slot.presentation().unwrap().amplitude,
            first.amplitude,
            "constructor forces stored oldest-last3 weight once even if fading"
        );
        slot.advance(1.).unwrap();
        let mixed = slot.samples();
        assert_eq!(mixed[0].binding, "target-waist");
        assert_eq!(mixed[1].binding, "target-battle-class3");
        assert_eq!(
            mixed[0].pose_weight, 1.,
            "first physical pose coefficient stays1 while actual stored weight fades"
        );
        assert!((mixed[1].pose_weight - 0.25).abs() < 1e-6);
        assert!(
            (slot.layers[0].blend.weight() - (1. - 1. / 36.)).abs() < 1e-6,
            "append-time base weight write must preserve the old negative fade slope"
        );
        assert!(slot.presentation().unwrap().amplitude < first.amplitude);
        slot.advance(3.).unwrap();
        assert_eq!(
            slot.samples().len(),
            1,
            "full-weight newest replaces earlier sampled pose"
        );
        assert_eq!(slot.samples()[0].clip, *b"dbi6");
    }
    #[test]
    fn owned_action_slot5_generation_model_and_actual_update_boundaries_are_not_guessed() {
        let command = Playback::decode(&request()).unwrap();
        let mut slot = Slot::new(owner());
        slot.start(owner(), &clip(), command, 1u8).unwrap();
        let before = slot.samples();
        for wrong in [
            Owner {
                generation: 8,
                ..owner()
            },
            Owner {
                model: 12,
                ..owner()
            },
        ] {
            assert!(slot.start(wrong, &clip(), command, 2).is_err());
            assert_eq!(slot.samples(), before);
        }
        // Clock's prepared end is raw2-1. A single large update crosses once,
        // not a fabricated number of loops from elapsed host ticks.
        slot.advance(8.).unwrap();
        assert_eq!(slot.samples()[0].frame, 0.);
        assert!(!slot.layers[0].clock.finished());
        slot.advance(8.).unwrap();
        assert!(slot.layers[0].clock.finished());
        assert_eq!(slot.samples()[0].frame, 0.);
        let mut foreign = clip();
        foreign.tag = *b"gdi6";
        assert!(
            slot.start(owner(), &foreign, command, 2).is_err(),
            "legitimate selected family is mandatory"
        );
    }
    #[test]
    fn owned_action_native_reaction_uses_retained_fields_and_clip_cycle_not_scheduler_d() {
        let a = Playback::decode(&request()).unwrap();
        assert_eq!(a.pc_tag(), *b"dfi6");
        let clip = clip();
        assert_eq!(a.sample_fixed60(&clip, 0.).unwrap(), Some((0., 0.2)));
        assert_eq!(a.sample_fixed60(&clip, 1.).unwrap(), Some((0.5, 0.2)));
        assert_eq!(a.sample_fixed60(&clip, 2.).unwrap(), Some((0., 0.2)));
        assert_eq!(
            a.sample_fixed60(&clip, 4.).unwrap(),
            Some((0.5, 0.2)),
            "finite completion holds prior frame, not final raw key"
        );
        let (frame, weight) = a.sample_fixed60(&clip, 22.).unwrap().unwrap();
        assert_eq!(frame, 0.5);
        assert!((weight - 0.1).abs() < 1e-6);
        assert_eq!(a.sample_fixed60(&clip, 40.).unwrap(), None);
        let mut other = request();
        other.authored_duration = 999;
        assert_eq!(Playback::decode(&other).unwrap(), a);
        other.family = *b"dbm?";
        assert_eq!(Playback::decode(&other).unwrap().pc_tag(), *b"dbm6");
    }
    #[test]
    fn owned_action_native_reaction_float_blends_rate_and_low_signed_loop_byte_are_preserved() {
        let mut r = request();
        r.fields[1] = 0.5f32.to_bits();
        r.fields[2] = 0xaabb0002;
        r.fields[3] = 1.5f32.to_bits();
        r.fields[4] = 36.25f32.to_bits();
        let a = Playback::decode(&r).unwrap();
        assert_eq!(
            (a.rate, a.loops, a.blend_in, a.blend_out),
            (0.5, 2, 1.5, 36.25)
        );
        assert_eq!(a.sample_fixed60(&clip(), 1.).unwrap(), Some((0.25, 0.2)));
        assert_eq!(a.sample_fixed60(&clip(), 8.).unwrap(), Some((0.75, 0.2)));
        assert_eq!(a.sample_fixed60(&clip(), 45.).unwrap(), None);
        r.fields[2] = 0x000001ff;
        assert!(
            Playback::decode(&r).is_err(),
            "low signed -1 must not become255 loops"
        );
    }
    #[test]
    fn owned_action_native_reaction_rejects_unknown_fields_without_replacing_them() {
        for (index, value) in [
            (0, f32::NAN.to_bits()),
            (1, (-0.5f32).to_bits()),
            (2, 0),
            (2, 128),
            (3, f32::INFINITY.to_bits()),
            (4, (-1f32).to_bits()),
        ] {
            let mut r = request();
            r.fields[index] = value;
            assert!(Playback::decode(&r).is_err());
        }
        let mut r = request();
        r.slot = 0;
        assert!(Playback::decode(&r).is_err());
    }
}
