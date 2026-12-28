//! Authored offline pre-2010 Samurai. Authority owns real TP, accepted costs,
//! geometry, actual impacts and saved randomness; decoding never grants TP.
use crate::post75_traits::{self, id};
use crate::{
    jobs::{Career, Job},
    party::Member,
    weapon_skills::Id,
};
pub const SOURCE: &str = include_str!("../content/campaign/samurai.txt");
pub const RECORD_SIZE: usize = 128;
pub const SPECIAL_RECAST: u32 = 7200 * 60;
pub const MEDITATE_PULSE: u16 = 180;
const MEDITATE_PULSE_TICKS: u32 = MEDITATE_PULSE as u32;
pub const BASH_STUN: u16 = 120;
pub const PLAGUE_DURATION: u16 = 1800;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ability {
    MeikyoShisui = 1,
    WardingCircle,
    ThirdEye,
    Hasso,
    Meditate,
    Seigan,
    Sekkanoki,
    Shikikoyo,
    BladeBash,
}
impl Ability {
    pub const EVERY: [Self; 9] = [
        Self::MeikyoShisui,
        Self::WardingCircle,
        Self::ThirdEye,
        Self::Hasso,
        Self::Meditate,
        Self::Seigan,
        Self::Sekkanoki,
        Self::Shikikoyo,
        Self::BladeBash,
    ];
    pub fn decode(v: u8) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|a| *a as u8 == v)
            .ok_or_else(|| "Unknown Samurai ability; preserve save".into())
    }
    fn index(self) -> usize {
        self as usize - 1
    }
    pub fn definition(self) -> &'static Definition {
        &DEFINITIONS[self.index()]
    }
    pub fn label(self) -> &'static str {
        self.definition().label
    }
    pub fn menu_id(self) -> u16 {
        349 + self as u16
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Definition {
    pub ability: Ability,
    pub label: &'static str,
    pub level: u8,
    pub duration: u32,
    pub recast: u32,
}
const fn def(
    ability: Ability,
    label: &'static str,
    level: u8,
    duration: u32,
    recast: u32,
) -> Definition {
    Definition {
        ability,
        label,
        level,
        duration: duration * 60,
        recast: recast * 60,
    }
}
pub const DEFINITIONS: [Definition; 9] = [
    def(Ability::MeikyoShisui, "Meikyo Shisui", 1, 30, 7200),
    def(Ability::WardingCircle, "Warding Circle", 5, 180, 600),
    def(Ability::ThirdEye, "Third Eye", 15, 30, 60),
    def(Ability::Hasso, "Hasso", 25, 300, 60),
    def(Ability::Meditate, "Meditate", 30, 15, 180),
    def(Ability::Seigan, "Seigan", 35, 300, 60),
    def(Ability::Sekkanoki, "Sekkanoki", 60, 60, 300),
    def(Ability::Shikikoyo, "Shikikoyo", 75, 0, 600),
    def(Ability::BladeBash, "Blade Bash", 75, 0, 180),
];
const DEMONS: [(u32, u32); 8] = [
    (93, 1),
    (94, 1),
    (95, 1),
    (96, 1),
    (93, 2),
    (94, 2),
    (95, 2),
    (96, 2),
];
/// re788: the trait line as it read before re788 (the SAM1 record binds
/// this identity; see `retail_traits::frozen_source`).
const RE788_FROZEN: [(&str, &str); 1] = [(
    "trait resistblind 5 25 45 65 percent20-per-tier strongest-once",
    "trait resistblind 5 25 50 75 percent20-per-tier strongest-once",
)];
pub fn identity() -> u64 {
    crate::area::fingerprint(&crate::retail_traits::frozen_source(SOURCE, &RE788_FROZEN))
}
pub fn validate_definition() -> Result<(), String> {
    let mut lines = SOURCE
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'));
    if lines.next() != Some("FFXI_SAMURAI 1")
        || lines.next() != Some("record SAM1 revision1 fixed128 no-frozen-prefix-changes")
    {
        return Err("Unknown Samurai source".into());
    }
    for d in DEFINITIONS {
        let row = format!(
            "ability {} {} {} {} {}",
            d.ability as u8,
            d.label.replace(' ', "_"),
            d.level,
            d.duration / 60,
            d.recast / 60
        );
        if lines.next() != Some(row.as_str()) {
            return Err("Samurai ability row differs from runtime".into());
        }
    }
    for row in POLICIES {
        if lines.next() != Some(row) {
            return Err("Unknown Samurai policy".into());
        }
    }
    let catalog = crate::enemies::builtin()?;
    let _ = catalog;
    let declared: Vec<_> = include_str!("../content/campaign/enemies.txt")
        .lines()
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            if f.next()? != "enemy" {
                return None;
            }
            Some((
                f.next()?.parse::<u32>().ok()?,
                f.next()?.parse::<u32>().ok()?,
            ))
        })
        .collect();
    for (id, rev) in DEMONS {
        if lines.next() != Some(format!("demon {id} {rev}").as_str())
            || !declared.contains(&(id, rev))
        {
            return Err("Samurai demon identity lacks its canonical enemy".into());
        }
    }
    if lines.next().is_some() {
        return Err("Unexpected Samurai source rows".into());
    }
    Ok(())
}
const POLICIES:[&str;15]=[
 "policy paid-start host60 pause-freeze death-job-change-clear-effects retain-paid-recasts travel-clears-world-bindings",
 "policy meikyo-main-only realTP3000 duration30seconds shared-twohour cost1000 effective-currentTP no-ordinary-or-WS-hit-TP explicit-grants-only",
 "policy sekkanoki-native60 next-accepted-WS cost1000 effective1000 priority-over-meikyo no-cancel-refund exact-paid-ranged-snapshot",
 "policy hasso25 seigan35 mutually-exclusive duration300seconds recast60seconds twohand-effects-only",
 "policy hasso-cycle90percent base-TP-delay-unchanged accuracy10 strength3-at25-plus1-per10levels",
 "policy stance-magic-cast-and-recast-clock two-of-three-saved-ticks dynamic-twohand-policy effects-and-world-time-unchanged",
 "policy thirdeye-next-positive-melee avoids-once seigan-half-recast retention80-minus15-per-avoid-minus5-per3seconds minimum5 maximum8avoids counter25percent no-recursion",
 "policy meditate-finite5pulses every180ticks main200TP support120TP no-immediate-grant no-party-grant no-offline-grant",
 "policy shikikoyo-selected-active-placed-living-ally20metres-LOS real-surplus-above1000 actual-capacity-only recast-minus60seconds-per-extra-rank",
 "policy bladebash-greatkatana-twohand-target3metres-LOS paid-recast stun120ticks plague20percent-per-rank duration1800ticks pulse180 drains-real5MP-and100TP",
 "trait storetp 10:10 30:15 50:20 70:25 percent actual-outgoing-incoming-and-WS-hit-return strongest-once",
 "trait zanshin 20:20 35:30 50:40 75:50 missed-normal-twohand-only independent-hit no-WS-or-proc-recursion ikishoten30TP-per-earned-rank-before-storeTP",
 "trait overwhelm main75-only frontal-melee-WS percent5-first3ranks-plus2-last2",
 "trait demonkiller 25 percent10 wardingcircle25 living-player-and-party explicit-original-demon-identities",
    "trait resistblind 5 25 45 65 percent20-per-tier strongest-once",
];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Merits {
    pub shikikoyo: u8,
    pub blade_bash: u8,
    pub ikishoten: u8,
    pub overwhelm: u8,
}
impl Merits {
    pub fn validate(self) -> Result<(), String> {
        let r = [
            self.shikikoyo,
            self.blade_bash,
            self.ikishoten,
            self.overwhelm,
        ];
        if r.iter().any(|n| *n > 5) || r.into_iter().map(u16::from).sum::<u16>() > 10 {
            Err("Invalid Samurai merit allocation".into())
        } else {
            Ok(())
        }
    }
}
fn level(c: Career, main: bool) -> u8 {
    let primary = if c.main() == Some(Job::Samurai) {
        crate::melee_skills::career_level(c)
    } else {
        0
    };
    if main {
        return primary;
    }
    let sub = crate::job_content::rules_for(c)
        .ok()
        .and_then(|r| c.support_level_for_selected(r).ok())
        .flatten()
        .filter(|(j, _)| *j == Job::Samurai)
        .map_or(0, |(_, n)| n);
    primary.max(sub)
}
pub fn eligible(c: Career, a: Ability, m: Merits) -> bool {
    level(
        c,
        matches!(
            a,
            Ability::MeikyoShisui | Ability::Shikikoyo | Ability::BladeBash
        ),
    ) >= a.definition().level
        && match a {
            Ability::Shikikoyo => m.shikikoyo > 0,
            Ability::BladeBash => m.blade_bash > 0,
            _ => true,
        }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UseContext {
    pub ready: bool,
    pub two_handed: bool,
    pub great_katana: bool,
    pub tp: u16,
    pub enemy: Option<u32>,
    pub ally_space: u16,
    pub scene: u64,
    pub shared_special_recast: u32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub tp_grant: u16,
    pub transfer: u16,
    pub bash: Option<u32>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Payment {
    pub cost: u16,
    pub effective_tp: u16,
    pub mode: u8,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Avoid {
    pub avoided: bool,
    pub counter: bool,
    pub retained: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    recasts: [u32; 9],
    remaining: [u32; 9],
    meditate_left: u8,
    meditate_kind: u8,
    meditate_next: u16,
    eye_uses: u8,
    mode: u8,
    enemy_tp: u16,
    target: u32,
    stun: u16,
    plague: u16,
    plague_next: u16,
    ally: u8,
    magic_phase: u8,
    paid_target: u32,
    scene: u64,
    ws: u16,
    cost: u16,
    effective_tp: u16,
    hasso_grace: u8,
}
impl State {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn hasso_pending_proof(self) -> bool {
        self.active(Ability::Hasso) || self.hasso_grace > 0
    }
    pub fn recast(self, a: Ability) -> u32 {
        self.recasts[a.index()]
    }
    pub fn remaining(self, a: Ability) -> u32 {
        self.remaining[a.index()]
    }
    pub fn active(self, a: Ability) -> bool {
        self.remaining(a) > 0
    }
    pub fn ally(self) -> Option<Member> {
        Member::decode(self.ally).ok()
    }
    pub fn select_ally(&mut self, m: Option<Member>) -> bool {
        let v = m.map_or(0, |m| m as u8);
        if self.ally == v {
            return false;
        }
        self.ally = v;
        true
    }
    pub fn bound_target(self) -> Option<(u64, u32)> {
        (self.target != 0).then_some((self.scene, self.target))
    }
    pub fn bash_stunned(self, target: u32) -> bool {
        self.target == target && self.stun > 0
    }
    pub fn plagued(self, target: u32) -> bool {
        self.target == target && self.plague > 0
    }
    pub fn enemy_tp(self, scene: u64, target: u32) -> u16 {
        if self.scene == scene && self.target == target {
            self.enemy_tp
        } else {
            0
        }
    }
    pub fn record_enemy_tp(&mut self, c: Career, scene: u64, target: u32, amount: u16) {
        if !tracks_enemy_tp(c) || scene == 0 || target == 0 || amount == 0 {
            return;
        }
        if self.target != target || self.scene != scene {
            if self.stun > 0 || self.plague > 0 || self.mode != 0 {
                return;
            }
            self.target = target;
            self.scene = scene;
            self.enemy_tp = 0;
        }
        self.enemy_tp = self.enemy_tp.saturating_add(amount).min(3000);
    }
    pub fn drain_enemy_tp(&mut self, amount: u16) -> u16 {
        let n = amount.min(self.enemy_tp);
        self.enemy_tp -= n;
        self.trim();
        n
    }
    pub fn clear_target(&mut self) {
        self.target = 0;
        self.enemy_tp = 0;
        self.stun = 0;
        self.plague = 0;
        self.plague_next = 0;
        self.trim();
    }
    pub fn apply_bash(&mut self, scene: u64, target: u32, plague: bool) {
        if self.scene != scene || self.target != target {
            self.enemy_tp = 0;
        }
        self.scene = scene;
        self.target = target;
        self.stun = BASH_STUN;
        self.plague = if plague { PLAGUE_DURATION } else { 0 };
        self.plague_next = if plague { MEDITATE_PULSE } else { 0 };
    }
    pub fn blocker(
        self,
        c: Career,
        a: Ability,
        ctx: UseContext,
        m: Merits,
    ) -> Option<&'static str> {
        if m.validate().is_err() || !eligible(c, a, m) {
            Some("Samurai level or earned merit required")
        } else if !ctx.ready || ctx.tp > 3000 {
            Some("Cannot use Samurai ability now")
        } else if self.recast(a) > 0 {
            Some("Samurai ability cooldown")
        } else if a == Ability::MeikyoShisui && ctx.shared_special_recast > 0 {
            Some("Shared special ability cooldown")
        } else if matches!(a, Ability::Hasso | Ability::Seigan) && !ctx.two_handed {
            Some("Equip a two-handed weapon")
        } else if a == Ability::BladeBash
            && (!ctx.two_handed
                || !ctx.great_katana
                || ctx.enemy.is_none_or(|id| id == 0)
                || ctx.scene == 0)
        {
            Some("Blade Bash needs a great katana and loaded enemy")
        } else if a == Ability::Shikikoyo
            && (ctx.tp <= 1000 || ctx.ally_space == 0 || self.ally().is_none())
        {
            Some("Select a living ally with TP capacity and keep more than1000TP")
        } else {
            None
        }
    }
    pub fn begin(&mut self, c: Career, a: Ability, ctx: UseContext, m: Merits) -> Option<Outcome> {
        if self.blocker(c, a, ctx, m).is_some() {
            return None;
        }
        let d = a.definition();
        self.recasts[a.index()] = d.recast;
        self.remaining[a.index()] = d.duration;
        let mut out = Outcome::default();
        match a {
            Ability::MeikyoShisui => out.tp_grant = 3000 - ctx.tp,
            Ability::Hasso => self.cancel_effect(Ability::Seigan),
            Ability::Seigan => self.cancel_effect(Ability::Hasso),
            Ability::ThirdEye => {
                self.eye_uses = 0;
                if self.stance(c, Ability::Seigan, ctx.two_handed) {
                    self.recasts[a.index()] /= 2;
                }
            }
            Ability::Meditate => {
                self.meditate_left = 5;
                self.meditate_kind = if c.main() == Some(Job::Samurai) { 1 } else { 2 };
                self.meditate_next = MEDITATE_PULSE;
            }
            Ability::Shikikoyo => {
                self.recasts[a.index()] -= u32::from(m.shikikoyo.saturating_sub(1)) * 3600;
                out.transfer = (ctx.tp - 1000).min(ctx.ally_space);
            }
            Ability::BladeBash => out.bash = ctx.enemy,
            _ => {}
        }
        Some(out)
    }
    /// Worn gear's longer Meditate, just begun: `pulses` more, one at most.
    pub fn lengthen_meditate(&mut self, pulses: u8) {
        if self.meditate_left == 5 && pulses > 0 {
            self.meditate_left += 1;
            self.remaining[Ability::Meditate.index()] += MEDITATE_PULSE_TICKS;
        }
    }
    pub fn cancel_effect(&mut self, a: Ability) {
        if a == Ability::Hasso && self.active(a) {
            self.hasso_grace = 30;
        }
        self.remaining[a.index()] = 0;
        if a == Ability::ThirdEye {
            self.eye_uses = 0;
        }
        if a == Ability::Meditate {
            self.meditate_left = 0;
            self.meditate_kind = 0;
            self.meditate_next = 0;
        }
    }
    pub fn clear_effects(&mut self) {
        for a in Ability::EVERY {
            self.cancel_effect(a);
        }
        self.clear_target();
        self.clear_payment();
        self.magic_phase = 0;
        self.hasso_grace = 0;
    }
    pub fn arrive(&mut self) {
        self.clear_target();
        self.clear_payment();
        self.ally = 0;
    }
    pub fn reconcile(&mut self, c: Career, alive: bool, m: Merits) {
        for a in Ability::EVERY {
            if !alive || !eligible(c, a, m) {
                self.cancel_effect(a);
            }
        }
        if !alive || !eligible(c, Ability::Hasso, m) {
            self.hasso_grace = 0;
        }
        if !alive || !eligible(c, Ability::BladeBash, m) {
            self.stun = 0;
            self.plague = 0;
            self.plague_next = 0;
            self.trim();
        }
        if !alive || native_level(c) == 0 {
            if !alive || !tracks_enemy_tp(c) {
                self.clear_target();
            }
            self.clear_payment();
        } else if (self.mode == 1 && !eligible(c, Ability::Sekkanoki, m))
            || (self.mode == 2 && !eligible(c, Ability::MeikyoShisui, m))
        {
            self.clear_payment();
        }
        if self
            .ally()
            .is_some_and(|a| !c.party().is_active(a) || !eligible(c, Ability::Shikikoyo, m))
        {
            self.ally = 0;
        }
        if !self.active(Ability::Hasso) && !self.active(Ability::Seigan) {
            self.magic_phase = 0;
        }
    }
    pub fn tick(&mut self, c: Career, alive: bool) -> u16 {
        self.hasso_grace = self.hasso_grace.saturating_sub(1);
        let hasso_was_active = self.active(Ability::Hasso);
        for a in Ability::EVERY {
            let hold = match self.mode {
                1 => a == Ability::Sekkanoki,
                2 => a == Ability::MeikyoShisui,
                _ => false,
            };
            let n = &mut self.recasts[a.index()];
            *n = n.saturating_sub(1).max(u32::from(hold && *n > 0));
        }
        let mut tp = 0;
        if alive && self.meditate_left > 0 {
            self.meditate_next = self.meditate_next.saturating_sub(1);
            if self.meditate_next == 0 {
                tp = if self.meditate_kind == 1 { 200 } else { 120 };
                self.meditate_left -= 1;
                self.meditate_next = if self.meditate_left > 0 {
                    MEDITATE_PULSE
                } else {
                    0
                };
                if self.meditate_left == 0 {
                    self.meditate_kind = 0;
                }
            }
        }
        for n in &mut self.remaining {
            *n = n.saturating_sub(1);
        }
        if !self.active(Ability::ThirdEye) {
            self.eye_uses = 0;
        }
        if hasso_was_active && !self.active(Ability::Hasso) {
            self.hasso_grace = 30;
        }
        self.stun = self.stun.saturating_sub(1);
        self.plague = self.plague.saturating_sub(1);
        if self.plague == 0 {
            self.plague_next = 0;
        }
        self.reconcile(
            c,
            alive,
            Merits {
                shikikoyo: 1,
                blade_bash: 1,
                ..Default::default()
            },
        );
        self.trim();
        tp
    }
    /// One world tick; only spell casting/recast counters consume the returned
    /// clock. Status durations, recovery, buffs and Meditate never use this clock.
    pub fn magic_tick(&mut self, c: Career, two_handed: bool) -> bool {
        if self.magic_percent(c, two_handed) == 100 {
            self.magic_phase = 0;
            true
        } else {
            self.magic_phase = (self.magic_phase + 1) % 3;
            self.magic_phase != 0
        }
    }
    pub fn plague_pulse(&mut self) -> bool {
        if self.plague == 0 {
            return false;
        }
        self.plague_next = self.plague_next.saturating_sub(1);
        if self.plague_next == 0 {
            self.plague_next = MEDITATE_PULSE;
            true
        } else {
            false
        }
    }
    fn stance(self, c: Career, a: Ability, two_handed: bool) -> bool {
        two_handed && self.active(a) && eligible(c, a, Merits::default())
    }
    pub fn melee_cycle(self, c: Career, base: u16, two_handed: bool) -> u16 {
        scale(
            base,
            if self.stance(c, Ability::Hasso, two_handed) {
                90
            } else {
                100
            },
        )
        .max(30)
    }
    pub fn magic_percent(self, c: Career, two_handed: bool) -> u16 {
        if self.stance(c, Ability::Hasso, two_handed) || self.stance(c, Ability::Seigan, two_handed)
        {
            150
        } else {
            100
        }
    }
    pub fn strength(self, c: Career, two_handed: bool) -> u16 {
        if self.stance(c, Ability::Hasso, two_handed) {
            3 + u16::from(level(c, false).saturating_sub(25) / 10)
        } else {
            0
        }
    }
    pub fn accuracy(self, c: Career, base: u16, two_handed: bool) -> u16 {
        base.saturating_add(if self.stance(c, Ability::Hasso, two_handed) {
            10
        } else {
            0
        })
    }
    pub fn demon_intimidation(self, c: Career, demon: bool) -> u8 {
        if !demon {
            0
        } else if self.active(Ability::WardingCircle) {
            25
        } else {
            demon_killer(c)
        }
    }
    pub fn anticipate(
        &mut self,
        c: Career,
        two_handed: bool,
        positive_melee: bool,
        allow_counter: bool,
        keep_roll: u8,
        counter_roll: u8,
    ) -> Avoid {
        if !positive_melee
            || !self.active(Ability::ThirdEye)
            || !eligible(c, Ability::ThirdEye, Merits::default())
        {
            return Avoid::default();
        }
        let seigan = self.stance(c, Ability::Seigan, two_handed);
        let age = 1800 - self.remaining(Ability::ThirdEye).min(1800);
        let chance = 80u32
            .saturating_sub(u32::from(self.eye_uses) * 15 + age / 180 * 5)
            .max(5) as u8;
        self.eye_uses = self.eye_uses.saturating_add(1);
        let retained = seigan && self.eye_uses < 8 && keep_roll < chance;
        if !retained {
            self.cancel_effect(Ability::ThirdEye);
        }
        Avoid {
            avoided: true,
            counter: seigan && allow_counter && counter_roll < 25,
            retained,
        }
    }
    pub fn paid_payment(self) -> Option<Payment> {
        (self.mode > 0).then_some(Payment {
            cost: self.cost,
            effective_tp: self.effective_tp,
            mode: self.mode,
        })
    }
    pub fn weapon_skill_payment(self, tp: u16) -> Option<Payment> {
        if !(1000..=3000).contains(&tp) {
            return None;
        }
        let mode = if self.active(Ability::Sekkanoki) {
            1
        } else if self.active(Ability::MeikyoShisui) {
            2
        } else {
            0
        };
        Some(Payment {
            cost: if mode == 0 { tp } else { 1000 },
            effective_tp: if mode == 1 { 1000 } else { tp },
            mode,
        })
    }
    pub fn accept_weapon_skill(
        &mut self,
        p: Payment,
        id: Id,
        target: u32,
        scene: u64,
        aimed: bool,
    ) -> bool {
        if p != self
            .weapon_skill_payment(if p.mode == 1 {
                p.cost.max(1000)
            } else {
                p.effective_tp
            })
            .unwrap_or_default()
            || p.cost < 1000
            || aimed && (target == 0 || scene == 0)
            || self.mode != 0
        {
            return false;
        }
        if p.mode == 1 {
            self.cancel_effect(Ability::Sekkanoki);
        }
        if aimed {
            self.mode = if p.mode == 0 { 3 } else { p.mode };
            self.ws = id.id();
            self.paid_target = target;
            self.scene = scene;
            self.cost = p.cost;
            self.effective_tp = p.effective_tp;
        }
        true
    }
    pub fn clear_payment(&mut self) {
        self.mode = 0;
        self.ws = 0;
        self.paid_target = 0;
        self.cost = 0;
        self.effective_tp = 0;
        self.trim();
    }
    fn trim(&mut self) {
        if self.stun == 0 && self.plague == 0 && self.enemy_tp == 0 {
            self.target = 0;
        }
        if self.target == 0 && self.mode == 0 {
            self.scene = 0;
        }
    }
    pub fn validate_projectile(
        self,
        pending: Option<crate::ranged_combat::Pending>,
        phase: crate::ranged_combat::Phase,
        ws: Option<(Id, u16)>,
    ) -> Result<(), String> {
        if self.mode == 0 {
            return Ok(());
        }
        let p = pending.ok_or("Samurai payment lacks its projectile")?;
        if phase != crate::ranged_combat::Phase::Windup
            || p.target != self.paid_target
            || p.scene != self.scene
            || ws.map(|(id, tp)| (id.id(), tp)) != Some((self.ws, self.effective_tp))
        {
            return Err("Samurai paid WS snapshot differs from its exact projectile".into());
        }
        Ok(())
    }
    pub fn validate(self, c: Career, alive: bool, m: Merits) -> Result<(), String> {
        self.validate_record()?;
        m.validate()?;
        for a in Ability::EVERY {
            if self.active(a) && (!alive || !eligible(c, a, m)) {
                return Err("Samurai effect lacks its living earned owner".into());
            }
        }
        if self.hasso_grace > 0 && (!alive || !eligible(c, Ability::Hasso, m)) {
            return Err("Samurai Hasso recovery lacks its living earned owner".into());
        }
        if self.mode > 0
            && (!alive
                || if self.mode == 3 {
                    level(c, false) == 0
                } else {
                    !eligible(
                        c,
                        if self.mode == 1 {
                            Ability::Sekkanoki
                        } else {
                            Ability::MeikyoShisui
                        },
                        m,
                    )
                })
        {
            return Err("Samurai paid snapshot lacks its owner".into());
        }
        if self.target != 0 && (!alive || !tracks_enemy_tp(c)) {
            return Err("Samurai world cache lacks its living native owner".into());
        }
        if self.ally().is_some() && !eligible(c, Ability::Shikikoyo, m) {
            return Err("Samurai ally selection lacks earned Shikikoyo".into());
        }
        if (self.stun > 0 || self.plague > 0)
            && (!alive
                || !eligible(c, Ability::BladeBash, m)
                || self.recast(Ability::BladeBash) == 0)
        {
            return Err("Samurai Bash effect lacks its paid earned source".into());
        }
        Ok(())
    }
    /// The special ability's shorter wait (`crate::ability_wait::rest`).
    pub(crate) fn rest_special(&mut self, less: u32) {
        crate::ability_wait::rest(
            &mut self.recasts[Ability::MeikyoShisui.index()],
            SPECIAL_RECAST,
            less,
        );
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        let before = *self;
        for a in Ability::EVERY {
            if a == Ability::MeikyoShisui || self.active(a) || self.mode != 0 {
                continue;
            }
            crate::ability_wait::cut(&mut self.recasts[a.index()], extra);
        }
        // A recast that proves something else stays as it was.
        if self.validate_record().is_err() {
            *self = before;
        }
    }
    /// A merit's cut of a recast that has just begun
    /// (`crate::ability_wait::begin`).
    pub(crate) fn shorten(&mut self, a: Ability, less: u32) {
        crate::ability_wait::begin(&mut self.recasts[a.index()], a.definition().recast, less);
    }
    fn validate_record(self) -> Result<(), String> {
        for a in Ability::EVERY {
            if self.recast(a) > a.definition().recast
                || self.remaining(a)
                    > a.definition().duration
                        + if a == Ability::Meditate {
                            MEDITATE_PULSE_TICKS
                        } else {
                            0
                        }
                || !matches!(a, Ability::Hasso | Ability::Seigan)
                    && self.remaining(a) > self.recast(a)
            {
                return Err("Invalid Samurai timer".into());
            }
        }
        for a in [Ability::Hasso, Ability::Seigan] {
            let d = a.definition();
            if self.remaining(a)
                > d.duration
                    .saturating_sub(d.recast.saturating_sub(self.recast(a)))
            {
                return Err("Samurai stance duration lacks its paid elapsed clock".into());
            }
        }
        if self.active(Ability::Hasso) && self.active(Ability::Seigan)
            || self.hasso_grace > 30
            || self.eye_uses > 7
            || !self.active(Ability::ThirdEye) && self.eye_uses != 0
            || self.magic_phase > 2
            || self.magic_phase > 0 && !self.active(Ability::Hasso) && !self.active(Ability::Seigan)
            || self.ally > 6
            || self.enemy_tp > 3000
            || self.stun > BASH_STUN
            || self.plague > PLAGUE_DURATION
            || self.plague_next > MEDITATE_PULSE
            || self.plague == 0 && self.plague_next != 0
            || self.plague > 0 && self.plague_next == 0
        {
            return Err("Invalid Samurai stance/target clocks".into());
        }
        if self.meditate_left == 0 {
            if self.meditate_kind != 0 || self.meditate_next != 0 || self.active(Ability::Meditate)
            {
                return Err("Invalid completed Meditate".into());
            }
        } else if self.meditate_left > 6
            || !(1..=2).contains(&self.meditate_kind)
            || !(1..=MEDITATE_PULSE).contains(&self.meditate_next)
            || self.remaining(Ability::Meditate)
                != u32::from(self.meditate_left - 1) * 180 + u32::from(self.meditate_next)
        {
            return Err("Invalid finite Meditate payment".into());
        }
        if (self.target == 0) != (self.stun == 0 && self.plague == 0 && self.enemy_tp == 0)
            || (self.scene == 0) != (self.target == 0 && self.mode == 0)
        {
            return Err("Invalid Samurai world binding".into());
        }
        if self.mode == 0 {
            if self.ws != 0 || self.paid_target != 0 || self.cost != 0 || self.effective_tp != 0 {
                return Err("Noncanonical empty Samurai payment".into());
            }
        } else if self.mode > 3
            || self.paid_target == 0
            || if self.mode == 3 {
                self.cost != self.effective_tp
            } else {
                self.cost != 1000
            }
            || !(1000..=3000).contains(&self.effective_tp)
            || self.mode == 1 && self.effective_tp != 1000
            || Id::from_id(self.ws).is_err()
            || self.mode != 3
                && self.recast(if self.mode == 1 {
                    Ability::Sekkanoki
                } else {
                    Ability::MeikyoShisui
                }) == 0
        {
            return Err("Invalid paid Samurai WS".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return b;
        }
        b[..4].copy_from_slice(b"SAM1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        for i in 0..9 {
            b[16 + i * 4..20 + i * 4].copy_from_slice(&self.recasts[i].to_le_bytes());
            b[52 + i * 4..56 + i * 4].copy_from_slice(&self.remaining[i].to_le_bytes());
        }
        b[88] = self.meditate_left;
        b[89] = self.meditate_kind;
        b[90..92].copy_from_slice(&self.meditate_next.to_le_bytes());
        b[92] = self.eye_uses;
        b[93] = self.mode;
        b[94..96].copy_from_slice(&self.enemy_tp.to_le_bytes());
        b[96..100].copy_from_slice(&self.target.to_le_bytes());
        b[100..102].copy_from_slice(&self.stun.to_le_bytes());
        b[102..104].copy_from_slice(&self.plague.to_le_bytes());
        b[104..106].copy_from_slice(&self.plague_next.to_le_bytes());
        b[106] = self.ally;
        b[107] = self.magic_phase;
        b[108..112].copy_from_slice(&self.paid_target.to_le_bytes());
        b[112..120].copy_from_slice(&self.scene.to_le_bytes());
        b[120..122].copy_from_slice(&self.ws.to_le_bytes());
        b[122..124].copy_from_slice(&self.cost.to_le_bytes());
        b[124..126].copy_from_slice(&self.effective_tp.to_le_bytes());
        b[126] = self.hasso_grace;
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid SAM1 extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"SAM1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[127] != 0
        {
            return Err("Unknown Samurai record; preserve save".into());
        }
        let word = |i| u16::from_le_bytes(b[i..i + 2].try_into().unwrap());
        let mut s = Self::default();
        for i in 0..9 {
            s.recasts[i] = u32::from_le_bytes(b[16 + i * 4..20 + i * 4].try_into().unwrap());
            s.remaining[i] = u32::from_le_bytes(b[52 + i * 4..56 + i * 4].try_into().unwrap());
        }
        s.meditate_left = b[88];
        s.meditate_kind = b[89];
        s.meditate_next = word(90);
        s.eye_uses = b[92];
        s.mode = b[93];
        s.enemy_tp = word(94);
        s.target = u32::from_le_bytes(b[96..100].try_into().unwrap());
        s.stun = word(100);
        s.plague = word(102);
        s.plague_next = word(104);
        s.ally = b[106];
        s.magic_phase = b[107];
        s.paid_target = u32::from_le_bytes(b[108..112].try_into().unwrap());
        s.scene = u64::from_le_bytes(b[112..120].try_into().unwrap());
        s.ws = word(120);
        s.cost = word(122);
        s.effective_tp = word(124);
        s.hasso_grace = b[126];
        s.validate_record()?;
        if !s.used() {
            return Err("Noncanonical empty SAM1".into());
        }
        Ok(s)
    }
}
fn scale(n: u16, p: u16) -> u16 {
    (u32::from(n) * u32::from(p) / 100).min(u32::from(u16::MAX)) as u16
}
/// Above 75 every family here continues its level-75 magnitude by the retail
/// rise (`post75_traits::scaled`; Store TP's is LandSandBoat's own 25).
pub fn store_tp(c: Career) -> u8 {
    let level = level(c, false);
    let base = [(10, 10), (30, 15), (50, 20), (70, 25)]
        .into_iter()
        .filter(|(l, _)| level >= *l)
        .map(|(_, v)| v)
        .max()
        .unwrap_or(0);
    post75_traits::scaled_percent(id::STORE_TP, Job::Samurai, level, base)
}
pub fn zanshin(c: Career) -> u8 {
    let level = level(c, false);
    let base = [(20, 20), (35, 30), (50, 40), (75, 50)]
        .into_iter()
        .filter(|(l, _)| level >= *l)
        .map(|(_, v)| v)
        .max()
        .unwrap_or(0);
    post75_traits::scaled_percent(id::ZANSHIN, Job::Samurai, level, base)
}
pub fn demon_killer(c: Career) -> u8 {
    let level = level(c, false);
    if level >= 25 {
        post75_traits::scaled_percent(id::DEMON_KILLER, Job::Samurai, level, 10)
    } else {
        0
    }
}
/// re788: retail levels (LandSandBoat 5/25/45/65), the authored 20% per tier.
pub fn blind_resistance(c: Career) -> u8 {
    let level = level(c, false);
    let base = crate::retail_traits::levels(Job::Samurai, crate::retail_traits::Trait::ResistBlind)
        .into_iter()
        .filter(|l| level >= *l)
        .count() as u8
        * 20;
    post75_traits::scaled_percent(id::RESIST_BLIND, Job::Samurai, level, base)
}
pub fn ikishoten(c: Career, m: Merits) -> u16 {
    if level(c, true) >= 75 && m.validate().is_ok() {
        u16::from(m.ikishoten) * 30
    } else {
        0
    }
}
pub fn overwhelm(c: Career, m: Merits, damage: u16, frontal: bool) -> u16 {
    if !frontal || level(c, true) < 75 || m.validate().is_err() {
        return damage;
    }
    let n = m.overwhelm;
    scale(
        damage,
        100 + u16::from(n.min(3)) * 5 + u16::from(n.saturating_sub(3)) * 2,
    )
}
pub fn is_demon(r: Option<crate::enemies::Reference>) -> bool {
    r.is_some_and(|r| {
        DEMONS.contains(&(r.id, r.revision))
            && crate::enemies::builtin().is_ok_and(|c| c.resolve(r).is_ok())
    })
}

/// The existing bound enemy-TP cache also serves a main Dragoon. This grants
/// no Samurai abilities, payments or effects and keeps the encoded layout exact.
pub fn tracks_enemy_tp(c: Career) -> bool {
    // Gated Blue Mage tracks the mirror for Feather Tickle (authored).
    native_level(c) > 0 || matches!(c.main(), Some(Job::Dragoon | Job::BlueMage))
}
pub fn native_level(c: Career) -> u8 {
    level(c, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Levels 76-99: the retail tiers continue the families (75 holds).
    #[test]
    fn trait_tiers_continue_above_seventy_five() {
        let sam = |l| post75_traits::career_at(Job::Samurai, l);
        // Resist Blind 80% x30/25 at 81; Demon Killer 10% x10/8 at 86.
        assert_eq!(
            [blind_resistance(sam(80)), blind_resistance(sam(81))],
            [80, 96]
        );
        assert_eq!([demon_killer(sam(85)), demon_killer(sam(86))], [10, 12]);
        // Store TP 25 -> the table's 30 at 90; Zanshin 50% x50/45 at 95.
        assert_eq!(
            [store_tp(sam(75)), store_tp(sam(89)), store_tp(sam(90))],
            [25, 25, 30]
        );
        assert_eq!(
            [zanshin(sam(75)), zanshin(sam(94)), zanshin(sam(95))],
            [50, 50, 55]
        );
    }
    fn career(level: u8) -> Career {
        let mut c =
            Career::start_campaign_encounters(Job::Samurai, crate::campaign::Campaign::SanDoria)
                .unwrap();
        if level > 50 {
            c.unlock_first_limit_break().unwrap();
            c.unlock_mountains().unwrap();
            c.unlock_crests().unwrap();
            c.unlock_clouds().unwrap();
            c.unlock_stars().unwrap();
        }
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c
    }
    fn ready() -> UseContext {
        UseContext {
            ready: true,
            two_handed: true,
            great_katana: true,
            scene: 77,
            enemy: Some(88),
            ..Default::default()
        }
    }
    #[test]
    fn samurai_source_binds_original_era_and_real_demons() {
        validate_definition().unwrap();
        let c = career(75);
        assert_eq!(Ability::MeikyoShisui.menu_id(), 350);
        assert_eq!(Ability::BladeBash.menu_id(), 358);
        assert_eq!(Ability::Sekkanoki.definition().level, 60);
        assert!(!eligible(
            career(59),
            Ability::Sekkanoki,
            Default::default()
        ));
        assert!(!eligible(c, Ability::Shikikoyo, Default::default()));
        let cat = crate::enemies::builtin().unwrap();
        let r = cat.actor(0x010a2007).unwrap().reference;
        assert_eq!((r.id, r.revision), (95, 2));
        assert!(is_demon(Some(r)));
        assert!(!is_demon(Some(crate::enemies::Reference {
            fingerprint: 0,
            ..r
        })));
        assert!(!is_demon(Some(cat.actor(0x010650bd).unwrap().reference)));
        assert_eq!(store_tp(c), 25);
        assert_eq!(zanshin(c), 50);
        assert_eq!(blind_resistance(c), 80);
        assert!(Merits {
            ikishoten: 5,
            overwhelm: 5,
            blade_bash: 1,
            ..Default::default()
        }
        .validate()
        .is_err());
    }
    #[test]
    fn samurai_paid_meikyo_separates_real_cost_effective_tp_and_rejected_payment() {
        let c = career(75);
        let mut s = State::default();
        let before = s;
        assert!(s
            .begin(
                c,
                Ability::MeikyoShisui,
                UseContext {
                    shared_special_recast: 1,
                    ..ready()
                },
                Default::default()
            )
            .is_none());
        assert_eq!(s, before);
        let out = s
            .begin(
                c,
                Ability::MeikyoShisui,
                UseContext { tp: 500, ..ready() },
                Default::default(),
            )
            .unwrap();
        assert_eq!(out.tp_grant, 2500);
        let mut tp = 3000;
        for effective in [3000, 2000, 1000] {
            let p = s.weapon_skill_payment(tp).unwrap();
            assert_eq!((p.cost, p.effective_tp, p.mode), (1000, effective, 2));
            assert!(s.accept_weapon_skill(p, Id::GreatKatanaInitiate, 88, 77, false));
            tp -= p.cost;
        }
        assert_eq!(tp, 0);
        assert!(s.weapon_skill_payment(tp).is_none());
        assert_eq!(State::decode(&s.encode()).unwrap(), s);
        s.clear_effects();
        assert_eq!(s.recast(Ability::MeikyoShisui), SPECIAL_RECAST);
    }
    #[test]
    fn samurai_meditate_five_pulses_resume_without_immediate_or_offline_grant() {
        let c = career(75);
        let mut s = State::default();
        let out = s
            .begin(c, Ability::Meditate, ready(), Default::default())
            .unwrap();
        assert_eq!(out.tp_grant, 0);
        for _ in 0..179 {
            assert_eq!(s.tick(c, true), 0);
        }
        let mut resumed = State::decode(&s.encode()).unwrap();
        assert_eq!(resumed.tick(c, true), 200);
        let mut total = 200;
        for _ in 0..720 {
            total += resumed.tick(c, true);
        }
        assert_eq!(total, 1000);
        assert!(!resumed.active(Ability::Meditate));
        for _ in 0..360 {
            assert_eq!(resumed.tick(c, true), 0);
        }
        resumed.validate(c, true, Default::default()).unwrap();
        let mut dying = s;
        assert_eq!(dying.tick(c, false), 0);
        assert!(!dying.active(Ability::Meditate));
        assert!(dying.recast(Ability::Meditate) > 0);
    }
    #[test]
    fn samurai_hasso_magic_clock_does_not_freeze_effects_and_expiry_has_bounded_paid_grace() {
        let c = career(75);
        let mut s = State::default();
        s.begin(c, Ability::Hasso, ready(), Default::default())
            .unwrap();
        assert_eq!(s.melee_cycle(c, 200, true), 180);
        assert_eq!(s.melee_cycle(c, 200, false), 200);
        assert_eq!(s.magic_percent(c, false), 100);
        let ticks = (0..300).filter(|_| s.magic_tick(c, true)).count();
        assert_eq!(ticks, 200);
        let initial = s.remaining(Ability::Hasso);
        for _ in 0..300 {
            s.tick(c, true);
        }
        assert_eq!(s.remaining(Ability::Hasso), initial - 300);
        for _ in 0..17700 {
            s.tick(c, true);
        }
        assert_eq!(s.recast(Ability::Hasso), 0);
        assert_eq!(s.remaining(Ability::Hasso), 0);
        assert!(s.hasso_pending_proof());
        assert_eq!(State::decode(&s.encode()).unwrap(), s);
        for _ in 0..30 {
            s.tick(c, true);
        }
        assert!(!s.hasso_pending_proof());
        s.begin(c, Ability::Seigan, ready(), Default::default())
            .unwrap();
        assert!(!s.active(Ability::Hasso));
        s.begin(c, Ability::ThirdEye, ready(), Default::default())
            .unwrap();
        assert_eq!(s.recast(Ability::ThirdEye), 1800);
    }
    #[test]
    fn samurai_third_eye_is_finite_and_only_real_positive_impacts_consume_it() {
        let c = career(75);
        let mut s = State::default();
        s.begin(c, Ability::ThirdEye, ready(), Default::default())
            .unwrap();
        let before = s;
        assert!(!s.anticipate(c, true, false, true, 0, 0).avoided);
        assert_eq!(s, before);
        assert!(s.anticipate(c, true, true, true, 0, 0).avoided);
        assert!(!s.active(Ability::ThirdEye));
        let mut seigan = State::default();
        seigan
            .begin(c, Ability::Seigan, ready(), Default::default())
            .unwrap();
        seigan
            .begin(c, Ability::ThirdEye, ready(), Default::default())
            .unwrap();
        let mut count = 0;
        while seigan.active(Ability::ThirdEye) {
            let a = seigan.anticipate(c, true, true, true, 0, 0);
            assert!(a.avoided);
            assert!(a.counter);
            count += 1;
        }
        assert_eq!(count, 8);
    }
    #[test]
    fn samurai_sekkanoki_priority_exact_paid_aim_and_cancel_never_refund() {
        let c = career(75);
        let mut s = State::default();
        s.begin(c, Ability::MeikyoShisui, ready(), Default::default())
            .unwrap();
        s.begin(c, Ability::Sekkanoki, ready(), Default::default())
            .unwrap();
        let p = s.weapon_skill_payment(2500).unwrap();
        assert_eq!((p.cost, p.effective_tp, p.mode), (1000, 1000, 1));
        let id = crate::ranged_weapon_skills::EVERY[0];
        assert!(s.accept_weapon_skill(p, id, 88, 77, true));
        assert!(!s.active(Ability::Sekkanoki));
        let shot = crate::ranged_gear::shot(
            Some(crate::inventory::Item::decode(17152).unwrap()),
            Some(crate::inventory::Item::decode(17330).unwrap()),
            c,
        )
        .unwrap();
        let mut projectile = crate::ranged_combat::State::default();
        projectile
            .begin(77, 88, shot, glam::Vec3::ZERO, 0.)
            .unwrap();
        s.validate_projectile(projectile.pending(), projectile.phase(), Some((id, 1000)))
            .unwrap();
        assert!(s
            .validate_projectile(projectile.pending(), projectile.phase(), Some((id, 2000)))
            .is_err());
        s.validate(c, true, Default::default()).unwrap();
        assert_eq!(State::decode(&s.encode()).unwrap(), s);
        s.clear_payment();
        assert!(s.paid_payment().is_none());
        assert_eq!(s.recast(Ability::Sekkanoki), 18000);
        assert_eq!(s.weapon_skill_payment(1500).unwrap().mode, 2);
        let mut b = s.encode();
        b[127] = 1;
        assert!(State::decode(&b).is_err());
        let mut b = s.encode();
        b[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(State::decode(&b).is_err());
    }
    #[test]
    fn samurai_owner_loss_clears_bound_resources_and_payment_but_preserves_paid_sp() {
        let mut c = career(75);
        let mut s = State::default();
        s.begin(c, Ability::MeikyoShisui, ready(), Merits::default())
            .unwrap();
        s.record_enemy_tp(c, 77, 88, 100);
        let p = s.weapon_skill_payment(3000).unwrap();
        assert!(s.accept_weapon_skill(p, Id::GreatKatanaInitiate, 88, 77, true));
        let paid = s.recast(Ability::MeikyoShisui);
        c.change_main(
            Job::Warrior,
            crate::jobs::ChangeContext {
                at_job_change_location: true,
                alive: true,
                ..Default::default()
            },
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        s.reconcile(c, true, Merits::default());
        assert!(s.bound_target().is_none());
        assert!(s.paid_payment().is_none());
        assert!(!s.active(Ability::MeikyoShisui));
        assert_eq!(s.recast(Ability::MeikyoShisui), paid);
        s.validate(c, true, Merits::default()).unwrap();
    }
    #[test]
    fn samurai_bound_tp_and_plague_costs_are_finite_and_earned() {
        let c = career(75);
        let mut s = State::default();
        s.record_enemy_tp(c, 77, 88, u16::MAX);
        assert_eq!(s.enemy_tp(77, 88), 3000);
        assert_eq!(s.drain_enemy_tp(3100), 3000);
        assert_eq!(s.drain_enemy_tp(1), 0);
        let m = Merits {
            blade_bash: 1,
            ..Default::default()
        };
        s.begin(c, Ability::BladeBash, ready(), m).unwrap();
        s.apply_bash(77, 88, true);
        assert!(s.validate(c, true, Default::default()).is_err());
        s.validate(c, true, m).unwrap();
        let mut pulses = 0;
        for _ in 0..1800 {
            pulses += u16::from(s.plague_pulse());
            s.tick(c, true);
        }
        assert_eq!(pulses, 10);
        assert!(!s.plagued(88));
        assert_eq!(State::decode(&s.encode()).unwrap(), s);
        s.arrive();
        assert!(s.bound_target().is_none());
        assert!(s.recast(Ability::BladeBash) > 0);
    }
}
