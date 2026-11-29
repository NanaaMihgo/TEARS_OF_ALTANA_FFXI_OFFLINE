//! A terrain scene plus its independently owned runtime instance/attempt.
//! Selection identifies prepared content; it never authorizes paid admission.
use crate::{puppetmaster_trial as trial, puppetmaster_trial_instance as instance};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldVariant {
    Ordinary,
    PuppetmasterTrial(trial::progress::Attempt),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldSelection {
    pub scene: u64,
    pub variant: WorldVariant,
}
impl WorldSelection {
    pub fn ordinary(scene: u64) -> Self {
        Self {
            scene,
            variant: WorldVariant::Ordinary,
        }
    }
    pub fn puppetmaster(attempt: trial::progress::Attempt) -> Result<Self, String> {
        let selected = Self {
            scene: attempt.scene,
            variant: WorldVariant::PuppetmasterTrial(attempt),
        };
        selected.validate()?;
        Ok(selected)
    }
    pub fn validate(self) -> Result<(), String> {
        if self.scene == 0 {
            return Err("A world selection requires a nonzero terrain scene".into());
        }
        if let WorldVariant::PuppetmasterTrial(attempt) = self.variant {
            attempt.validate()?;
            if self.scene != attempt.scene || attempt.population != instance::derived_population() {
                return Err(
                    "Selected PUP attempt differs from its exact derived terrain population".into(),
                );
            }
        }
        Ok(())
    }
    pub fn from_context(
        scene: u64,
        instance: instance::Field,
        trial: trial::Field,
        runtime: crate::puppetmaster_trial_runtime::Field,
    ) -> Result<Self, String> {
        instance.validate()?;
        trial.validate()?;
        runtime.validate()?;
        if instance.active() != trial.progress.inside() {
            return Err("World selection and instance inside state disagree".into());
        }
        let selected = if let Some(binding) = instance.binding() {
            if !runtime.adopted()
                || trial.progress.attempt() != Some(binding.attempt)
                || scene != binding.attempt.scene
            {
                return Err("Selected instance requires the exact adopted runtime attempt".into());
            }
            Self::puppetmaster(binding.attempt)?
        } else {
            Self::ordinary(scene)
        };
        selected.validate()?;
        Ok(selected)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_keeps_shared_terrain_and_distinguishes_attempts() {
        let first = trial::progress::Attempt {
            number: 1,
            scene: instance::SCENE,
            population: instance::derived_population(),
            owner: trial::MENTOR_ACTOR,
        };
        let second = trial::progress::Attempt { number: 2, ..first };
        let selected = WorldSelection::puppetmaster(first).unwrap();
        assert_eq!(
            selected.scene,
            WorldSelection::ordinary(instance::SCENE).scene
        );
        assert_ne!(selected, WorldSelection::ordinary(instance::SCENE));
        assert_ne!(selected, WorldSelection::puppetmaster(second).unwrap());
        assert!(WorldSelection::puppetmaster(trial::progress::Attempt {
            population: instance::BASE_POPULATION,
            ..first
        })
        .is_err());
        assert!(WorldSelection {
            scene: instance::RETURN_SCENE,
            ..selected
        }
        .validate()
        .is_err());
        assert!(WorldSelection::ordinary(0).validate().is_err());
    }
}
