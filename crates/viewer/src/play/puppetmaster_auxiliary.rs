//! Actual auxiliary policy, TP quotes and recipient resources; no query grants.
use super::*;
use world_core::{
    puppetmaster_auxiliary::{self as auxiliary, Kind, StatusKind},
    weapon_skills::Id,
};

pub(super) fn menu_command(id: u16) -> Option<Command> {
    (id == 1515).then_some(Command::AdoptPuppetmasterAuxiliary)
}

impl PlayState {
    pub(super) fn puppetmaster_auxiliary_rows(&self) -> Vec<ui::game::AbilityChoice> {
        if !self.puppetmaster_auxiliary_available && !self.puppetmaster_auxiliary.adopted() {
            return Vec::new();
        }
        vec![ui::game::AbilityChoice {
            id: 1515,
            label: "Adopt PUP Dagger / Club weapon skills".into(),
            blocker: if self.online() {
                self.puppetmaster_auxiliary_adoption_blocker()
                    .map(str::to_owned)
            } else {
                Some("Connection unavailable".into())
            },
            cancel_blocker: Some("Earned adoption and paid recovery are preserved".into()),
            details: vec![
                "Quiet Endracion | Earned starter and adopted Puppetmaster toolkit".into(),
                if self.puppetmaster_auxiliary.adopted() {
                    "Auxiliary policy adopted; train and equip each required family".into()
                } else {
                    "Free explicit adoption; grants no skills, weapons, TP or MP".into()
                },
                "Thirteen actual main-PUP rows; EX rows require earned eligible support".into(),
                "Dagger / Club caps remain 225 / 210 at 75; each actual skill threshold applies"
                    .into(),
                format!(
                    "Weapon-skill recovery: {} ticks; retained through travel and Continue",
                    self.puppetmaster_auxiliary.recovery()
                ),
                "Every accepted WS starts 60 recovery ticks; all WS and ordinary Strike wait"
                    .into(),
                "Authored numerical combat policy; generic Awakening grants no named unlock".into(),
            ],
        }]
    }

    pub(super) fn puppetmaster_auxiliary_weapon_skill_row(
        &self,
        id: Id,
    ) -> Option<ui::game::WeaponSkillChoice> {
        let row = auxiliary::row(id)?;
        let effective = self.tactical.skills.effective(self.career, row.family);
        let raw = self.tactical.skills.raw(row.family);
        let payment = self.samurai.weapon_skill_payment(self.tactical.amount());
        let tp = payment.map_or(self.tactical.amount(), |p| p.effective_tp);
        let permission = if row.support_mask == auxiliary::DAGGER_EX {
            "Main PUP | Earned THF / RDM / BRD / RNG / NIN / DNC support"
        } else if row.support_mask == auxiliary::CLUB_EX {
            "Main PUP | Earned WAR / WHM / PLD / DRK / BLU / SAM support"
        } else {
            "Main PUP | Native family permission"
        };
        let target = match row.kind {
            Kind::SelfMp => "Self target; no enemy or encounter required",
            Kind::PartyMp => "Self-centered10m; actual living, placed party in sight; no PETs",
            Kind::WindArea => {
                "Engaged enemy / original hostile PET within 2.5m; Wind area 3.5m around primary"
            }
            _ => "Engaged enemy / original hostile PET within 2.5m and sight",
        };
        let behavior = match row.kind {
            Kind::Physical => {
                "One actual physical contact with the equipped weapon and real defenses"
            }
            Kind::Wind | Kind::WindArea => {
                "Actual Wind magical damage; TP damage scaling; no player TP return"
            }
            Kind::Light => "Actual Light magical damage; TP damage scaling; no player TP return",
            Kind::Drain => {
                "Finite target MP transfer into actual player MP room; no HP hit or chain"
            }
            Kind::SelfMp => "Restore actual user MP; no hostile HP hit or chain",
            Kind::PartyMp => {
                "Restore actual nearby party MP with each recipient's real cap; no HP hit or chain"
            }
        };
        let mut details = vec![
            format!(
                "{} skill{} required | Effective{} | Earned{}.{}",
                row.family.label(),
                row.threshold,
                effective,
                raw / 10,
                raw % 10
            ),
            permission.into(),
            "Solo-trial suppression removes EX support permission".into(),
            target.into(),
            behavior.into(),
            payment.map_or_else(
                || {
                    format!(
                        "TP{} / 3000 | At least 1000 required",
                        self.tactical.amount()
                    )
                },
                |p| {
                    format!(
                        "TP{} / 3000 | Actual cost{}; effective TP{}",
                        self.tactical.amount(),
                        p.cost,
                        p.effective_tp
                    )
                },
            ),
            format!(
                "Global WS recovery{} / {} ticks; live unpaused time only",
                self.puppetmaster_auxiliary.recovery(),
                auxiliary::RECOVERY
            ),
        ];
        if let Some(status) = auxiliary::status(id, tp) {
            details.push(match status.kind {
                StatusKind::Poison => format!("Actual PoisonII strength{}; duration{}s before resistance; one Poison/Wasp family", status.power, status.ticks.div_ceil(60)),
                StatusKind::Bind => format!("Bind proc{}% after positive contact | {}s; later hits can break it", status.chance, status.ticks.div_ceil(60)),
                StatusKind::Stun => format!("Stun proc{}% after positive contact | {}s; interrupts actual actions", status.chance, status.ticks.div_ceil(60)),
                StatusKind::IntelligenceDown => format!("INT-down proc{}% after positive contact | Power{} for{}s; no caster bonus", status.chance, status.power, status.ticks.div_ceil(60)),
            });
        }
        if matches!(row.kind, Kind::Wind | Kind::WindArea | Kind::Light) {
            details.push(self.puppetmaster_auxiliary_magic_quote(id).map_or_else(
                || "Select a real recipient to preview the magical quote".into(),
                |n| {
                    format!(
                        "Primary raw magical quote{} before actual resistance, Shell and pools",
                        n
                    )
                },
            ));
            details.push(
                "Aero / Banish resistance profiles are an authored WS adaptation; no spell is cast"
                    .into(),
            );
        }
        if let Some(quote) = self.puppetmaster_auxiliary_mp_quote(id) {
            details.push(format!(
                "MP quote{} | Your MP{} / {} | Actual room{}",
                quote,
                self.mana(),
                self.resource_caps().mp,
                self.puppetmaster_auxiliary_mp_room()
            ));
            if row.kind == Kind::Drain {
                details.push(self.puppetmaster_auxiliary_target_mp().map_or_else(
                    || "No current target MP pool; otherwise-valid use can resolve for 0".into(),
                    |n| {
                        format!(
                            "Actual target MP remaining{}; withdrawal also respects your room",
                            n
                        )
                    },
                ));
            }
            if row.kind == Kind::PartyMp {
                let recipients = self
                    .puppetmaster_auxiliary_mp_recipients()
                    .into_iter()
                    .map(|(actor, mp, cap)| {
                        if actor == 0 {
                            format!("You {mp}/{cap}")
                        } else {
                            format!("Companion{actor} {mp}/{cap}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" | ");
                details.push(format!("Actual eligible recipients: {}", recipients));
            }
            details.push("Valid uses pay TP even at cap0/full/exhausted pools; no HP/window or player TP return".into());
        }
        details.push("Explicit authored coefficients; no new gil, item or scroll fee".into());
        Some(ui::game::WeaponSkillChoice {
            id: id.id(),
            label: row.name.into(),
            blocker: if self.online() {
                self.weapon_skill_blocker(id).map(str::to_owned)
            } else {
                Some("Connection unavailable".into())
            },
            details,
        })
    }
}
