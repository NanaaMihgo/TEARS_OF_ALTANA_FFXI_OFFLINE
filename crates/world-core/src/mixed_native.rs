//! Runtime ownership of the independently checked mixed-native extensions.
//! No envelope, content admission or second domain authority is introduced here.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Extensions {
    pub owners: crate::native_owners::Owners,
    pub control: crate::control_magic::expanded::Overflow,
    pub bard: crate::bard_effects::expanded::Overflow,
    pub enmity: crate::enmity::expanded::Overflow,
    pub casters: crate::field_magic::expanded::Overflow,
    pub pets: crate::pets::expanded::Overflow,
    pub feedback: crate::puppetmaster_feedback::expanded::Overflow,
    pub circuits: crate::puppetmaster_circuits::expanded::Overflow,
    pub toolkit: crate::puppetmaster_toolkit::expanded::Overflow,
    pub weapon_skills: crate::weapon_skill_effects::expanded::Overflow,
    pub complete_magic: crate::complete_magic::expanded::Overflow,
    pub tp: crate::native_tp::Book,
    /// CRX1 Elegy-captured spell recovery (world-local, like owner history).
    pub captured: crate::captured_recovery::Book,
}

impl Extensions {
    /// Empty live tables do not erase durable domain history.
    pub fn used(&self) -> bool {
        self.owners.used()
            || self.control.used()
            || self.bard.used()
            || self.enmity.used()
            || self.casters.used()
            || self.pets.used()
            || self.feedback.used()
            || self.circuits.used()
            || self.toolkit.used()
            || self.weapon_skills.used()
            || self.complete_magic.used()
            || self.tp.used()
            || self.captured.used()
    }

    /// Temporary admission boundary while full runtime and persistence are built.
    /// Never silently serialize used extensions into a predecessor envelope.
    pub fn require_predecessor(&self) -> Result<(), String> {
        if self.used() {
            Err(
                "Mixed native history requires complete runtime and save support; preserve state"
                    .into(),
            )
        } else {
            Ok(())
        }
    }
}
