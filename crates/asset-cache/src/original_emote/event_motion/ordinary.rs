//! Clean SPEC-event-motion-reset28: bounded normal-state selector and a
//! family lookup in the actual actor's complete ready provider closure.
use super::*;
use formats::motion::Motion;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OrdinaryState {
    /// Host explicitly declares normal/nonbattle/nonalternate/nonjump state,
    /// unchanged family, multiplier1. Speed is the retained locomotion meter.
    Normal {
        speed: f32,
    },
    Unsupported,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrdinarySelection {
    pub family: [u8; 3],
    pub rate: f32,
}
impl OrdinarySelection {
    pub fn select(state: OrdinaryState) -> Result<Self, String> {
        let OrdinaryState::Normal { speed } = state else {
            return Err("Ordinary reset status branch unsupported".into());
        };
        if !speed.is_finite() || speed < 0. {
            return Err("Ordinary retained speed invalid".into());
        }
        let (family, rate) = if speed <= f32::from_bits(0x38d1b717) {
            (*b"idl", 1.)
        } else if speed <= f32::from_bits(0x3eaaaaab) || 3. * speed <= 1.5 {
            // The retained walk test is checked at the f32 boundary first,
            // then by the scaled rate; both select the same walk.
            (*b"wlk", 3. * speed)
        } else {
            (*b"run", speed)
        };
        Ok(Self { family, rate })
    }
}
#[derive(Clone, Debug)]
pub struct OrdinaryFamily {
    pub selection: OrdinarySelection,
    pub providers: Vec<ProviderIdentity>,
    pub clips: Vec<Motion>,
    pub(super) rig: [u8; 32],
    pub(super) taru_core: bool,
}
pub(super) fn validate_clip(clip: &Motion, bones: usize) -> Result<(), String> {
    if clip.frame_count < 2
        || !clip.timing.is_finite()
        || clip.timing <= 0.
        || clip.bones.iter().any(|b| b.bone_index as usize >= bones)
        || clip
            .bones
            .iter()
            .map(|b| b.bone_index)
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != clip.bones.len()
    {
        return Err("Ordinary/garment clip does not fit bound rig".into());
    }
    Ok(())
}
impl ActorProviders {
    /// The28 request gives no preferred event file. Resolve each suffix in
    /// newest actor-attached order, then its full selected model/MOVE closure.
    pub fn ordinary(
        &self,
        state: OrdinaryState,
        character: &AnimatedCharacter,
    ) -> Result<OrdinaryFamily, String> {
        let selection = OrdinarySelection::select(state)?;
        if !self.ready {
            return Err("Ordinary providers pending".into());
        }
        if character.semantic_rig_identity() != self.key.rig() {
            return Err("Ordinary provider rig changed".into());
        }
        if self.key.body_policy() != BodyPolicy::Pc {
            return Err(
                "Non-PC ordinary status/family selector requires its own admitted policy".into(),
            );
        }
        let taru_core = character.canonical_taru_event_rig().is_ok();
        let mut result = OrdinaryFamily {
            selection,
            providers: vec![],
            clips: vec![],
            rig: self.key.rig(),
            taru_core,
        };
        let sources = self
            .attached
            .iter()
            .chain(&self.base)
            .map(|(id, bytes)| Ok((*id, sha256(bytes), Scoped::new(bytes)?)))
            .collect::<Result<Vec<_>, String>>()?;
        if sources.is_empty() {
            return Err("Ordinary provider closure absent".into());
        }
        for part in 0..if self.garment == 0 { 2 } else { 3 } {
            let tag = [
                selection.family[0],
                selection.family[1],
                selection.family[2],
                b'0' + part,
            ];
            for (file, hash, source) in &sources {
                let Some(index) = source.find(0x2b, tag, &[]) else {
                    continue;
                };
                let clip = formats::motion::parse_record(source.bytes, &source.records[index])
                    .map_err(|e| e.to_string())?;
                validate_clip(&clip, character.bone_count())?;
                if taru_core {
                    let expected = match part {
                        0 => [0, 1, 2]
                            .into_iter()
                            .chain(72..83)
                            .collect::<std::collections::BTreeSet<_>>(),
                        1 => (3..72).collect(),
                        _ => (83..93).collect(),
                    };
                    if clip
                        .bones
                        .iter()
                        .map(|b| b.bone_index)
                        .collect::<std::collections::BTreeSet<_>>()
                        != expected
                    {
                        return Err("Ordinary canonical Tarutaru part partition differs".into());
                    }
                }
                result.providers.push((*file, *hash));
                result.clips.push(clip);
                break;
            }
        }
        Ok(result)
    }
    /// Base attachment precedes its actual Body-selected companion. Both are
    /// validated atomically; a missing companion never selects another bank.
    pub fn load_event(
        &mut self,
        file: u32,
        race: bool,
        bytes: Option<Arc<[u8]>>,
    ) -> Result<(), String> {
        let mut next = self.clone();
        next.load(file, bytes)?;
        if race && self.garment != 0 {
            let companion = file
                .checked_add(if self.garment == 1 { 70 } else { 140 })
                .ok_or("Companion file overflow")?;
            next.load(companion, self.companions.get(&companion).cloned())?;
        }
        *self = next;
        Ok(())
    }
}
