//! Own local spell presentation assets. Phase mapping, attachment and timing
//! belong to the host/viewer policy, not a decoded source effect program.
use crate::world_effect::{BillboardMode, WorldEffectLayer};

#[derive(Debug, Clone, PartialEq)]
pub struct CureVisuals {
    pub casting: WorldEffectLayer,
    pub healing: WorldEffectLayer,
}
impl CureVisuals {
    pub fn validate(&self) -> Result<(), String> {
        for layer in [&self.casting, &self.healing] {
            layer.validate()?;
            let facing = layer
                .billboard
                .ok_or("Cure visual needs local spherical facing")?;
            if facing.pivot != [0.; 3] || facing.mode != BillboardMode::Spherical {
                return Err("Cure visual must face around its local origin".into());
            }
        }
        Ok(())
    }
}

/// Explicit local Stone casting plane and three-dimensional impact geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct StoneVisuals {
    pub casting: WorldEffectLayer,
    pub impact: WorldEffectLayer,
}
impl StoneVisuals {
    pub fn validate(&self) -> Result<(), String> {
        self.casting.validate()?;
        self.impact.validate()?;
        let facing = self
            .casting
            .billboard
            .ok_or("Stone casting needs spherical facing")?;
        if facing.pivot != [0.; 3] || facing.mode != BillboardMode::Spherical {
            return Err("Stone casting must face around its local origin".into());
        }
        if self.impact.billboard.is_some() {
            return Err("Stone impact must retain its three-dimensional orientation".into());
        }
        Ok(())
    }
}
