//! Live PGE summaries and explicit source adoption; display grants nothing.
use super::*;
use world_core::{inventory::Item, puppetmaster_gear_effects as gear, weapon_skills::Id};

pub(super) fn menu_command(id: u16) -> Option<Command> {
    (id == 1516).then_some(Command::AdoptPuppetmasterGearEffects)
}

impl PlayState {
    pub(super) fn puppetmaster_gear_effects_summary(&self) -> Vec<String> {
        let f = self.puppetmaster_gear_effects;
        let master = gear::master(f, self.career, self.inventory);
        let names = ["STR", "DEX", "VIT", "AGI", "INT", "MND", "CHR"];
        let attributes = names
            .iter()
            .zip(master.attributes)
            .filter(|(_, n)| *n != 0)
            .map(|(name, n)| format!("{name}{n:+}"))
            .collect::<Vec<_>>()
            .join(" ");
        let captures = f.captures().into_iter().filter(|c| c.bonus > 0).count();
        let mut out = vec![
            if f.adopted() {
                "Gear effects adopted; eligible equipped gear supplies its real effects".into()
            } else {
                "Gear effects not adopted; existing earned items and resources are retained".into()
            },
            format!(
                "Active master gear: HP+{} ACC+{} Lightning resistance+{} | {}",
                master.hp, master.accuracy, master.lightning, attributes
            ),
            format!("Enhanced maneuvers active: {}", captures),
            if f.rest_remaining() == 0 {
                "Automaton rest timer inactive | First20s, then10s".into()
            } else {
                format!(
                    "Automaton rest: {} ticks until recovery | First20s, then10s",
                    f.rest_remaining()
                )
            },
            "Rest needs your accepted Rest and living nearby Follow automaton in sight".into(),
        ];
        if self.pets.player().alive() {
            let p = self.pets.player();
            let caps = gear::pet_caps(
                f,
                self.career,
                self.inventory,
                self.puppetmaster,
                p.level(),
                self.puppetmaster_effects.adopted(),
            );
            let bonuses = f.maneuver_bonuses(
                p.generation(),
                self.puppetmaster.player.maneuvers,
                p.level(),
            );
            out.push(format!(
                "Current automaton HP{} / {} MP{} / {}",
                p.hp(),
                caps.hp,
                p.mp(),
                caps.mp
            ));
            out.push(format!(
                "Actual maneuver attributes: {}",
                names
                    .iter()
                    .zip(bonuses)
                    .filter(|(_, n)| *n > 0)
                    .map(|(name, n)| format!("{name}+{n}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            ));
        }
        out
    }

    pub(super) fn puppetmaster_gear_effects_rows(&self) -> Vec<ui::game::AbilityChoice> {
        if !self.puppetmaster_gear_effects_available && !self.puppetmaster_gear_effects.adopted() {
            return Vec::new();
        }
        let mut details = self.puppetmaster_gear_effects_summary();
        details.extend([
            "Quiet Endracion | Earned starter and adopted Puppetmaster toolkit".into(),
            "Free explicit adoption; grants no equipment, HP, MP, TP or learned actions".into(),
            "Owned artifact stats and named effects; qualified hidden animator stats".into(),
            "Authored combat numbers and live equipment caps; command speed stays unchanged".into(),
            "Maneuver captures and rest phase survive Continue; travel resets rest only".into(),
        ]);
        vec![ui::game::AbilityChoice {
            id: 1516,
            label: "Adopt PUP artifact / animator effects".into(),
            blocker: if self.online() {
                self.puppetmaster_gear_effects_adoption_blocker()
                    .map(str::to_owned)
            } else {
                Some("Connection unavailable".into())
            },
            cancel_blocker: Some("Earned adoption and real action costs are preserved".into()),
            details,
        }]
    }

    pub(super) fn puppetmaster_gear_effects_help(&self, item: Item) -> Vec<String> {
        let lines: &[&str] = match item {
            Item::PuppetryTaj => &[
                "PGE | DEF15 HP+10 DEX+3 MND+3 | Main PUP60",
                "Own automaton resting HP/MP+3 per actual rest pulse",
                "First20s, then10s; needs accepted Rest, nearby Follow pet and sight",
            ],
            Item::PuppetryTobe => &[
                "PGE | DEF36 HP+12 Accuracy+5 | Main PUP58",
                "Own automaton flat HP/MP: Harlequin20/20, Valoredge24/0, Sharpshot18/0, Stormwaker16/24",
                "Live equipped cap bonus before attachments; equipping never restores current HP/MP",
            ],
            Item::PuppetryDastanas => &[
                "PGE | DEF12 HP+13 AGI+3 | Main PUP56",
                "Actual admitted maneuver captures+1 matching attribute; Dark has no attribute",
                "Captured bonus survives unequip until its real maneuver expires or is consumed",
                "Equipped overload threshold105; real burden, Water prevention and shared recast apply",
            ],
            Item::PuppetryChuridars => &[
                "PGE | DEF25 HP+11 CHR+3 | Main PUP52",
                "Own automaton actual CureI–V HP+5% before recipient cap and actual healing hate",
                "Physical injury spell interruption25% becomes15%; paid recovery and MP remain consumed",
                "Hard Sleep / Stun / Petrify still interrupt; no Regen / Repair / Drain bonus",
            ],
            Item::PuppetryBabouches => &[
                "PGE | DEF11 HP+9 STR+3 Lightning resistance+10 | Main PUP54",
                "Successful paid Repair removes one actual eligible ailment in fixed priority",
                "Petrify, Curse, Plague, Virus, Silence, Paralyze, Blind, Poison, Bind, Slow",
                "Equipped oil is still consumed once; original Regen power and phase stay unchanged",
            ],
            Item::Animator => &[
                "Animator1 | Existing actual command eligibility; no extra stats",
                "Nonprojectile Range equipment; no command or recast speed bonus",
            ],
            Item::TurboAnimator => &[
                "PGE | Turbo Animator40 | Live master DEX+2",
                "Qualified hidden-stat policy; no command / channel / recast speed bonus",
            ],
            Item::AnimatorPlusOne => &[
                "PGE | Animator+1,71 | Live master DEX+4",
                "Own automaton flat HP/MP: Harlequin50/50, Valoredge60/0, Sharpshot45/0, Stormwaker40/60",
                "Authored live cap timing before attachments; no resource refill on equip",
                "Qualified hidden stats; no command / channel / recast speed bonus",
            ],
            _ if world_core::puppetmaster_gear::oil(item).is_some() => &[
                "Equipped nonprojectile Ammo; actual Repair consumes one eligible oil",
                "Original finite Regen only; no immediate HP recovery",
                "PGE Babouches can remove one eligible ailment when actual Repair is paid",
            ],
            _ => return Vec::new(),
        };
        let mut out = vec![if self.puppetmaster_gear_effects.adopted() {
            "PGE adopted; eligible owned equipped copies supply these effects".into()
        } else {
            "Adopt the gear effect policy at Endracion to activate PGE effects".into()
        }];
        out.extend(lines.iter().map(|s| (*s).into()));
        out
    }

    pub(super) fn puppetmaster_gear_effects_ws_help(&self, id: Id) -> Vec<String> {
        if gear::contextual_axis(self.puppetmaster_gear_effects, id).is_none() {
            return Vec::new();
        }
        let tp = self
            .samurai
            .weapon_skill_payment(self.tactical.amount())
            .map_or(self.tactical.amount(), |p| p.effective_tp);
        vec![
            format!(
                "PGE TP axis: Stun effect chance | Current quote{}%",
                gear::shoulder_chance(tp)
            ),
            "Stun chance30/60/90% at effective TP1000/2000/3000".into(),
            "One real positive contact on a still-living primary; real120-tick Stun on proc".into(),
            "One saved proc draw; miss / zero / lethal / stale target gives no draw".into(),
        ]
    }
}
