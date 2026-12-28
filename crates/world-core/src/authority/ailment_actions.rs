//! The ailments a monster's TP move puts on the player beyond the older
//! ones (`monster_skills::Status`): Slow, Weight, Plague, Curse, Terror,
//! Amnesia, Charm and Max HP Down. What each does, what resists it and what
//! ends it; `monster_skill_actions` puts them on and announces them.
//!
//! LandSandBoat's effects: Slow lengthens the swing by its percent; Weight
//! slows the run by its percent; Plague takes ten times its power in TP and
//! half of it in MP every three seconds; Curse takes its percent off maximum
//! HP and MP and off the run; Max HP Down takes its percent off maximum HP;
//! Terror holds its victim still; Amnesia forbids job abilities and weapon
//! skills. Erase removes what LandSandBoat marks erasable, Viruna Disease
//! and Plague, Cursna and Holy Water Curse. Terror, Amnesia and Charm end
//! by themselves.
//!
//! ENGINE-AUTHORED: retail turns a charmed adventurer on their party, which
//! means nothing to who plays alone. Charm here holds its victim still, for
//! at most [`CHARM_MOST`]. Alter egos take Slow, Terror and Charm only: they
//! have no use of their own for the others.
use super::State;
use crate::additional_magic::RecoveryEffect;
use crate::gear_mods::Mod;
use crate::monster_skills::{Holder, Status};

/// The longest a Charm holds, in ticks (15 seconds).
pub(super) const CHARM_MOST: u16 = 900;

/// What Erase looks for, in this order.
const ERASED: [Status; 14] = [
    Status::Slow,
    Status::Weight,
    Status::Bind,
    Status::MaxHpDown,
    Status::AttackDown,
    Status::DefenseDown,
    Status::EvasionDown,
    Status::StrDown,
    Status::DexDown,
    Status::VitDown,
    Status::AgiDown,
    Status::IntDown,
    Status::MndDown,
    Status::ChrDown,
];

/// The worn modifier that resists `status`.
pub(super) fn resisted_by(status: Status) -> Option<Mod> {
    Some(match status {
        Status::Slow => Mod::SlowResist,
        Status::Weight => Mod::GravityResist,
        Status::Plague => Mod::VirusResist,
        Status::Curse => Mod::CurseResist,
        Status::Amnesia => Mod::AmnesiaResist,
        Status::Charm => Mod::CharmResist,
        _ => return None,
    })
}

/// How long `status` holds friendly `actor` (0: it does not take it).
pub(super) fn length(actor: u8, status: Status, ticks: u16) -> u16 {
    match status {
        Status::Charm => ticks.min(CHARM_MOST),
        Status::Weight | Status::Plague | Status::Curse | Status::Amnesia | Status::MaxHpDown
            if actor > 0 =>
        {
            0
        }
        _ => ticks,
    }
}

impl State {
    fn ailment(&self, status: Status) -> u16 {
        self.monster_statuses.down(0, status, self.clock.ticks())
    }
    /// Amnesia holds the player.
    pub fn amnesiac(&self) -> bool {
        self.monster_statuses
            .has(0, Status::Amnesia, self.clock.ticks())
    }
    /// Why the player's job abilities and weapon skills are refused.
    pub(super) fn ability_blocker(&self) -> Option<&'static str> {
        self.amnesiac().then_some("You have amnesia")
    }
    /// Terror or Charm holds friendly `actor` still.
    pub(super) fn ailment_holds(&self, actor: u8) -> bool {
        let now = self.clock.ticks();
        [Status::Terror, Status::Charm]
            .into_iter()
            .any(|s| self.monster_statuses.has(actor, s, now))
    }
    /// The word for what holds the player still.
    pub(super) fn held_word(&self) -> &'static str {
        let now = self.clock.ticks();
        let has = |s| self.monster_statuses.has(0, s, now);
        if has(Status::Charm) {
            "You are charmed"
        } else if has(Status::Terror) {
            "You are terrified"
        } else {
            "Stunned"
        }
    }
    /// The percent points `m` loses to the player's ailments.
    pub(super) fn ailment_caps(&self, m: Mod) -> i32 {
        let curse = i32::from(self.ailment(Status::Curse));
        match m {
            Mod::HpPercent => curse + i32::from(self.ailment(Status::MaxHpDown)),
            Mod::MpPercent => curse,
            _ => 0,
        }
    }
    /// The share of the run left under Weight and Curse.
    pub(super) fn ailment_stride(&self) -> f32 {
        let off = self
            .ailment(Status::Weight)
            .saturating_add(self.ailment(Status::Curse));
        1. - f32::from(off.min(90)) / 100.
    }
    /// A swing's delay under Slow for friendly `actor`.
    pub(super) fn ailment_delay(&self, actor: u8, base: u16) -> u16 {
        let slow = self
            .monster_statuses
            .down(actor, Status::Slow, self.clock.ticks());
        (u32::from(base) * (100 + u32::from(slow)) / 100).min(u32::from(u16::MAX)) as u16
    }
    /// Plague's TP and MP of one three-second pulse.
    pub(super) fn plague_pulse(&mut self) {
        let power = self.ailment(Status::Plague);
        let tp = power.saturating_mul(10).min(self.tactical.amount());
        self.tactical.spend(tp);
        self.magic.mana = self.magic.mana.saturating_sub(power.div_ceil(2));
    }
    /// The ailment of this kind that `magic` would end on friendly `actor`.
    pub(super) fn ailment_cured(&self, actor: u8, magic: RecoveryEffect) -> Option<Status> {
        let now = self.clock.ticks();
        let order: &[Status] = match magic {
            RecoveryEffect::Virus => &[Status::Disease, Status::Plague],
            RecoveryEffect::Curse => &[Status::Curse],
            RecoveryEffect::Erase => &ERASED,
            _ => &[],
        };
        order
            .iter()
            .copied()
            .find(|s| self.monster_statuses.has(actor, *s, now))
    }
    /// End it, with its wear-off line.
    pub(super) fn cure_ailment(&mut self, actor: u8, magic: RecoveryEffect) -> bool {
        let Some(status) = self.ailment_cured(actor, magic) else {
            return false;
        };
        let holder = Holder::Friendly(actor);
        self.monster_statuses.end(holder, status);
        self.battle.push(
            self.clock.ticks(),
            crate::battle::Kind::MonsterStatus {
                holder,
                status,
                gained: false,
            },
        );
        true
    }
    /// HP and MP come down with their maximum.
    pub(super) fn settle_ailment(&mut self, actor: u8, status: Status) {
        if actor == 0 && matches!(status, Status::Curse | Status::MaxHpDown) {
            super::crafting_actions::settle_meal(self);
        }
    }
}

/// Whether `command` is a job ability or a weapon skill (Amnesia forbids
/// both).
pub(super) fn is_ability(command: &super::Command) -> bool {
    use super::Command as C;
    matches!(
        command,
        C::UseWeaponSkill(_)
            | C::UseJobAbility(_)
            | C::UseSpecial(_)
            | C::UseMeritAbility(_)
            | C::UsePartyAbility { .. }
            | C::UseThfAbility(_)
            | C::UseSupportAbility(_)
            | C::UseMnkToolkitAbility(_)
            | C::UseBardAbility(_)
            | C::UsePuppetmasterAbility(_)
            | C::UseBloodPact(_)
            | C::UseSummonerAbility(_)
            | C::UseMijinGakure
            | C::UseNinjaStance(_)
            | C::UseBlueAbility(_)
            | C::PhantomRoll(_)
            | C::DoubleUp
            | C::QuickDraw(_)
            | C::UseTabulaRasa
            | C::RandomDeal
            | C::SnakeEye
            | C::Fold
            | C::WildCard
            | C::UseWaltz(_)
            | C::UseSamba(_)
            | C::UseStep(_)
            | C::UseFlourish(_)
            | C::UseScholarAbility(_)
            | C::UseTrance
            | C::UseChocoboJig
            | C::UseArts(_)
            | C::UseStratagem(_)
            | C::UsePaladinAbility(_)
            | C::UseRangerAbility(_)
            | C::PetOrder(_)
            | C::UseBeastmasterAbility(_)
            | C::UseBeastmasterReady(_)
            | C::UseDragoonAbility(_)
            | C::UseSamuraiAbility(_)
            | C::UseDarkKnightAbility(_)
            | C::Post75Ability(_)
            | C::JobKit(_)
            | C::Steal
            | C::HeavySwing
            | C::WaspSting
            | C::Combo
            | C::FastBlade
            | C::Benediction
            | C::Manafont
    )
}
