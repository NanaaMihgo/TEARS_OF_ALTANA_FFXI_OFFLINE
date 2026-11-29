use super::*;
use crate::{
    original_blend::{cycle_ticks, Stack},
    original_playback::{Advance, Clock, Playback},
};
#[derive(Clone, Debug)]
struct Layer {
    motion: Arc<formats::motion::Motion>,
    clock: Clock,
    blend_out: u16,
    taru_core: bool,
    rig: [u8; 32],
}
/// Actor-owned base-part controllers. Named scheduler stop does not mutate
/// these stacks. Finite newest controllers return through the existing stack
/// supersession kernel; infinite loops persist until a legitimate replacement.
#[derive(Clone, Debug)]
pub struct BodyControllers {
    parts: [Stack<Option<Layer>>; 3],
    remembered: Option<OrdinarySelection>,
}
impl Default for BodyControllers {
    fn default() -> Self {
        Self {
            parts: std::array::from_fn(|_| Stack::new(None)),
            remembered: None,
        }
    }
}
pub struct BodySample<'a> {
    pub motion: Option<&'a formats::motion::Motion>,
    pub frame: f32,
    pub weight: f32,
    pub taru_core: bool,
    pub rig: [u8; 32],
}
impl BodyControllers {
    pub fn is_empty(&self) -> bool {
        self.parts
            .iter()
            .all(|s| s.snapshot().iter().all(|(l, _)| l.is_none()))
    }
    pub fn install(&mut self, program: &Program, index: usize) -> Result<(), String> {
        let step = *program
            .routine
            .steps()
            .get(index)
            .ok_or("Named body step absent")?;
        let clips = program
            .routine
            .layers(index)
            .ok_or("Named body clips absent")?;
        let selector = *program
            .routine
            .selectors()
            .get(index)
            .ok_or("Named selector absent")?;
        if selector[3] != b'?' && (clips.len() != 1 || clips[0].tag != selector) {
            return Err("Literal named body selector changed destination".into());
        }
        // A bound PC wildcard fills each part slot its scopes held
        // (SPEC-horutoto-pc-event-motion-parts), so a single part0 family is
        // legitimate; destinations stay distinct and within parts0..2 below.
        if program.body == BodyPolicy::Pc && selector[3] == b'?' && clips.is_empty() {
            return Err("Named PC wildcard body has no resolved part".into());
        }
        let mut occupied = [false; 3];
        for motion in clips {
            if !(b'0'..=b'2').contains(&motion.tag[3]) {
                return Err("Non-PC event destination outside admitted base parts0..2".into());
            }
            if std::mem::replace(&mut occupied[usize::from(motion.tag[3] - b'0')], true) {
                return Err("Duplicate event destination part".into());
            }
        }
        let mut next = self.clone();
        for motion in clips {
            let part = usize::from(motion.tag[3] - b'0');
            let speed = if step.command().duration == 0 {
                1.
            } else {
                cycle_ticks(motion) / f32::from(step.command().duration)
            };
            let clock = Clock::new(
                motion,
                Playback {
                    frame: 0.,
                    speed,
                    loops: step.loops() as i8,
                    length_override: 0.,
                },
            )
            .map_err(str::to_string)?;
            next.parts[part].start(
                Some(Layer {
                    motion: Arc::new(motion.clone()),
                    clock,
                    blend_out: step.command().blend_out,
                    taru_core: program.routine.taru_core_only(),
                    rig: program.rig,
                }),
                step.command().blend_in,
            );
        }
        *self = next;
        Ok(())
    }
    /// New ordinary family controllers start at frame0 and live on the
    /// actor independently of the scheduler which requested them.
    pub fn install_ordinary(
        &mut self,
        family: &OrdinaryFamily,
        blend_in: f32,
    ) -> Result<(), String> {
        crate::original_playback::Blend::new(blend_in).map_err(str::to_string)?;
        if !family.selection.rate.is_finite()
            || family.selection.rate <= 0.
            || !matches!(&family.selection.family, b"idl" | b"wlk" | b"run")
            || family.clips.len() > 3
        {
            return Err("Invalid ordinary family request".into());
        }
        let mut occupied = [false; 3];
        for motion in &family.clips {
            if !(b'0'..=b'2').contains(&motion.tag[3]) || motion.tag[..3] != family.selection.family
            {
                return Err("Ordinary family suffix routing differs".into());
            }
            let part = usize::from(motion.tag[3] - b'0');
            if std::mem::replace(&mut occupied[part], true) {
                return Err("Duplicate ordinary destination slot".into());
            }
        }
        let mut next = self.clone();
        for motion in &family.clips {
            let part = usize::from(motion.tag[3] - b'0');
            let clock = Clock::new(
                motion,
                Playback {
                    frame: 0.,
                    speed: family.selection.rate,
                    loops: 0,
                    length_override: 0.,
                },
            )
            .map_err(str::to_string)?;
            next.parts
                .get_mut(part)
                .ok_or("Ordinary destination outside0..2")?
                .start_float(
                    Some(Layer {
                        motion: Arc::new(motion.clone()),
                        clock,
                        blend_out: 1,
                        taru_core: family.taru_core,
                        rig: family.rig,
                    }),
                    blend_in,
                )
                .map_err(str::to_string)?;
        }
        // A genuine empty ready lookup still remembers the requested family.
        next.remembered = Some(family.selection);
        *self = next;
        Ok(())
    }
    pub fn remembered_ordinary(&self) -> Option<OrdinarySelection> {
        self.remembered
    }
    pub fn advance(&mut self, delta: f32) -> Result<(), String> {
        if !delta.is_finite() || !(0. ..=4.).contains(&delta) {
            return Err("Invalid body controller service delta".into());
        }
        if delta == 0. {
            return Ok(());
        }
        let mut next = self.clone();
        for part in &mut next.parts {
            part.advance(delta);
            for old in part.older_mut().flatten() {
                old.clock.advance(delta).map_err(str::to_string)?;
            }
            let finished = if let Some(newest) = part.newest_mut() {
                (newest.clock.advance(delta).map_err(str::to_string)? == Advance::Finished)
                    .then_some(newest.blend_out)
            } else {
                None
            };
            if let Some(out) = finished {
                part.start(None, out);
            }
        }
        *self = next;
        Ok(())
    }
    pub fn samples(&self, part: usize) -> Result<Vec<BodySample<'_>>, String> {
        let stack = self.parts.get(part).ok_or("Body part outside0..2")?;
        Ok(stack
            .active()
            .into_iter()
            .map(|(layer, weight)| match layer {
                Some(layer) => BodySample {
                    motion: Some(&layer.motion),
                    frame: layer.clock.frame(),
                    weight,
                    taru_core: layer.taru_core,
                    rig: layer.rig,
                },
                None => BodySample {
                    motion: None,
                    frame: 0.,
                    weight,
                    taru_core: false,
                    rig: [0; 32],
                },
            })
            .collect())
    }
    pub fn diagnostic(&self) -> Vec<BodyDiagnostic> {
        self.parts
            .iter()
            .enumerate()
            .flat_map(|(part, stack)| {
                stack
                    .snapshot()
                    .into_iter()
                    .filter_map(move |(layer, blend)| {
                        layer.as_ref().map(|l| {
                            (
                                part,
                                l.motion.tag,
                                l.clock.frame(),
                                l.clock.loops(),
                                blend.weight,
                            )
                        })
                    })
            })
            .collect()
    }
}
