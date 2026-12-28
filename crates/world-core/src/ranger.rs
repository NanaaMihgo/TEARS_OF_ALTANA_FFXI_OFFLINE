//! Authored offline pre-2010 Ranger, with one paid snapshot over the unchanged
//! projectile and ranged-WS records. The authority owns inventory, geometry,
//! final damage and saved random draws. No completion ever debits again.
use crate::post75_traits::{self, id};
use crate::{
    inventory::Item,
    jobs::{Career, Job},
    ranged_gear::{Class, Shot},
    weapon_skills::Id,
};
pub const SOURCE: &str = include_str!("../content/campaign/ranger.txt");
pub const RECORD_SIZE: usize = 128;
pub const SPECIAL_RECAST: u32 = 7200 * 60;
pub const SCAVENGE_CAP: u8 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ability {
    EagleEyeShot = 1,
    Sharpshot,
    Scavenge,
    Camouflage,
    Barrage,
    Shadowbind,
    UnlimitedShot,
    VelocityShot,
    FlashyShot,
    StealthShot,
}
impl Ability {
    pub const EVERY: [Self; 10] = [
        Self::EagleEyeShot,
        Self::Sharpshot,
        Self::Scavenge,
        Self::Camouflage,
        Self::Barrage,
        Self::Shadowbind,
        Self::UnlimitedShot,
        Self::VelocityShot,
        Self::FlashyShot,
        Self::StealthShot,
    ];
    pub fn decode(id: u8) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|a| *a as u8 == id)
            .ok_or_else(|| "Unknown Ranger ability; preserve save".into())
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
        329 + self as u16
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
pub const DEFINITIONS: [Definition; 10] = [
    def(Ability::EagleEyeShot, "Eagle Eye Shot", 1, 0, 7200),
    def(Ability::Sharpshot, "Sharpshot", 1, 60, 300),
    def(Ability::Scavenge, "Scavenge", 10, 0, 300),
    def(Ability::Camouflage, "Camouflage", 20, 300, 300),
    def(Ability::Barrage, "Barrage", 30, 60, 300),
    def(Ability::Shadowbind, "Shadowbind", 40, 30, 300),
    def(Ability::UnlimitedShot, "Unlimited Shot", 51, 60, 180),
    def(Ability::VelocityShot, "Velocity Shot", 45, 7200, 300),
    def(Ability::FlashyShot, "Flashy Shot", 75, 60, 1200),
    def(Ability::StealthShot, "Stealth Shot", 75, 60, 300),
];
/// re788: the trait line as it read before re788 (the RNG1 record binds
/// this identity; see `retail_traits::frozen_source`).
const RE788_FROZEN: [(&str, &str); 1] = [(
    "trait resistpoison 20 40 60 percent20-per-tier strongest-once",
    "trait resistpoison 5 25 50 75 percent20-per-tier strongest-once",
)];
pub fn identity() -> u64 {
    crate::area::fingerprint(&crate::retail_traits::frozen_source(SOURCE, &RE788_FROZEN))
}
pub fn validate_definition() -> Result<(), String> {
    let mut lines = SOURCE
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'));
    if lines.next() != Some("FFXI_RANGER 1")
        || lines.next() != Some("record RNG1 revision1 fixed128 no-RCH1-RWS1-prefix-change")
    {
        return Err("Unknown Ranger definition".into());
    }
    for d in DEFINITIONS {
        let expected = format!(
            "ability {} {} {} {} {}",
            d.ability as u8,
            d.label.replace(' ', "_"),
            d.level,
            d.duration / 60,
            d.recast / 60
        );
        if lines.next() != Some(expected.as_str()) {
            return Err("Ranger ability identity/timing mismatch".into());
        }
    }
    if !lines.eq([
        "policy main-or-earned-support SP-and-merits-main-only paid-start host60 pause-freeze death-job-change-clear-effects retain-recasts",
        "policy eagleeye-one-paid-launcher-shot damage500percent shared-twohour no-free-ammo-or-immune-impact",
        "policy sharpshot-accuracy40 ignore-distance-accuracy-penalty damage-distance-retained",
        "policy scavenging-one-current-ammo-source cap12 actual-paid-released-only travel-clears-source owed-unlimited-return-retained",
        "policy camouflage-sight-conceal ranged-enmity50percent retention50percent-per-release actual-hurt-melee-and-magic-clear",
        "policy barrage-next-ordinary-launcher-channel shots4-at30-5-at50-6-at75 each-ammo-paid-at-admission discard-unused-reservations stop-on-miss no-overkill-refund",
        "policy shadowbind-loaded-hostile25metres-and-LOS movement-only always-breaks-positive-damage travel-clears-target",
        "policy unlimited-next-successful-ranged-hit restores-one-actually-paid-ammo no-extra-refund-with-recycle cancellation-spends-paid-ammo",
        "policy velocity-ranged-attack115percent aim85percent aftershot85percent melee-attack85percent melee-cycle115percent",
        "policy stealth-next-channel enmity-minus20percent-per-rank flashy-ignore-positive-level-correction enmity150percent paid-snapshots-no-retarget",
        "policy merits-ranks0-5 total10 main75-only stealth-recast-minus60seconds-per-extra-rank flashy-minus150seconds",
        "trait accuracybonus 10:10 30:22 50:35 70:48 flat-strongest-once",
        "trait rapidshot 1:5 15:10 30:15 45:20 60:25 75:30 saved-roll-half-aim",
        "trait resistpoison 20 40 60 percent20-per-tier strongest-once",
        "trait widescan 1:75 20:100 40:125 60:150 metres living-loaded-hostile-targets",
        "trait snapshot merit2percent-per-rank aim-only recycle-merit5percent-per-rank per-arrow saved-roll",
    ]){return Err("Unknown Ranger policy; preserve save".into());}
    Ok(())
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Merits {
    pub stealth_shot: u8,
    pub flashy_shot: u8,
    pub snapshot: u8,
    pub recycle: u8,
}
impl Merits {
    pub fn validate(self) -> Result<(), String> {
        let ranks = [
            self.stealth_shot,
            self.flashy_shot,
            self.snapshot,
            self.recycle,
        ];
        if ranks.into_iter().any(|n| n > 5) || ranks.into_iter().map(u16::from).sum::<u16>() > 10 {
            Err("Invalid Ranger merit ranks".into())
        } else {
            Ok(())
        }
    }
}
fn level(c: Career, main_only: bool) -> u8 {
    let Ok(rules) = crate::job_content::rules_for(c) else {
        return 0;
    };
    if c.main() == Some(Job::Ranger) {
        return c.progress(Job::Ranger, rules).map_or(0, |p| p.level);
    }
    if main_only {
        return 0;
    }
    c.support_level_for_selected(rules)
        .ok()
        .flatten()
        .filter(|(job, _)| *job == Job::Ranger)
        .map_or(0, |(_, level)| level)
}
pub fn eligible(c: Career, a: Ability, m: Merits) -> bool {
    if m.validate().is_err() {
        return false;
    }
    let main = matches!(
        a,
        Ability::EagleEyeShot | Ability::FlashyShot | Ability::StealthShot
    );
    level(c, main) >= a.definition().level
        && match a {
            Ability::FlashyShot => m.flashy_shot > 0,
            Ability::StealthShot => m.stealth_shot > 0,
            _ => true,
        }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UseContext {
    pub ready: bool,
    pub enemy: Option<u32>,
    pub launcher: bool,
    pub ammunition: bool,
    pub scavenge_space: bool,
    pub shared_special_recast: u32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub target: Option<u32>,
    pub ammunition: Option<(Item, u16)>,
}

const SHARP: u8 = 1;
const BARRAGE: u8 = 2;
const STEALTH: u8 = 4;
const FLASHY: u8 = 8;
const VELOCITY: u8 = 16;
const CAMO: u8 = 32;
const UNLIMITED: u8 = 64;
const RECYCLED: u8 = 128;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Channel {
    pub scene: u64,
    pub target: u32,
    pub kind: u8,
    pub ws: u16,
    pub shots: u8,
    pub paid_mask: u8,
    pub aim: u16,
    flags: u8,
    stealth_rank: u8,
}
impl Channel {
    pub fn eagle(self) -> bool {
        self.kind == 3
    }
    pub fn sharp(self) -> bool {
        self.flags & SHARP != 0
    }
    pub fn barrage(self) -> bool {
        self.flags & BARRAGE != 0
    }
    pub fn flashy(self) -> bool {
        self.flags & FLASHY != 0
    }
    pub fn camouflage(self) -> bool {
        self.flags & CAMO != 0
    }
    pub fn unlimited(self) -> bool {
        self.flags & UNLIMITED != 0
    }
    pub fn ranged_attack(self, base: u16) -> u16 {
        scale(base, if self.flags & VELOCITY != 0 { 115 } else { 100 })
    }
    pub fn accuracy(self, base: u16) -> u16 {
        base.saturating_add(if self.sharp() { 40 } else { 0 })
    }
    pub fn aftershot(self, base: u16) -> u16 {
        scale(base, if self.flags & VELOCITY != 0 { 85 } else { 100 }).max(1)
    }
    pub fn enmity(self, base: u16) -> u16 {
        let n = scale(base, if self.camouflage() { 50 } else { 100 });
        let n = scale(n, 100 - u16::from(self.stealth_rank.min(5)) * 20);
        scale(n, if self.flashy() { 150 } else { 100 })
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    recasts: [u32; 10],
    remaining: [u32; 10],
    bind_target: u32,
    ammo_item: u32,
    scavenge_count: u8,
    refund_count: u8,
    channel: Channel,
}
impl State {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn recast(self, a: Ability) -> u32 {
        self.recasts[a.index()]
    }
    /// A job point type's longer effect (`ability_wait::hold`).
    pub(crate) fn hold(&mut self, a: Ability, more: u32, now: u64) {
        let full = a.definition().duration;
        crate::ability_wait::hold(&mut self.remaining[a.index()], full, more, now);
    }
    pub fn remaining(self, a: Ability) -> u32 {
        self.remaining[a.index()]
    }
    pub fn active(self, a: Ability) -> bool {
        self.remaining(a) > 0
    }
    pub fn hidden(self) -> bool {
        self.active(Ability::Camouflage)
    }
    pub fn bound(self, target: u32) -> bool {
        target != 0 && self.bind_target == target && self.active(Ability::Shadowbind)
    }
    pub fn bind_target(self) -> Option<u32> {
        (self.bind_target != 0 && self.active(Ability::Shadowbind)).then_some(self.bind_target)
    }
    pub fn channel(self) -> Option<Channel> {
        (self.channel.kind != 0).then_some(self.channel)
    }
    pub fn scavenge_loot(self) -> Option<(Item, u16)> {
        (self.scavenge_count > 0).then(|| {
            (
                Item::decode(self.ammo_item).expect("validated ammo ledger"),
                u16::from(self.scavenge_count),
            )
        })
    }
    pub fn ammo_credit(self) -> Option<Item> {
        (self.refund_count > 0)
            .then(|| Item::decode(self.ammo_item).expect("validated ammo refund"))
    }
    pub fn clear_ammo_credit(&mut self) {
        self.refund_count = 0;
        self.trim_ammo();
    }
    pub fn commit_scavenge(&mut self) {
        self.scavenge_count = 0;
        self.trim_ammo();
    }
    fn trim_ammo(&mut self) {
        if self.refund_count == 0 && self.scavenge_count == 0 {
            self.ammo_item = 0;
        }
    }
    /// Actual released, paid ammunition only. One bounded source replaces older
    /// salvage, but may never overwrite an undelivered Unlimited Shot return.
    pub fn remember_spent(&mut self, c: Career, item: Item, count: u8) {
        if level(c, false) < 10 || count == 0 || !recoverable(item) {
            return;
        }
        if self.ammo_item != item as u32 {
            if self.refund_count > 0 {
                return;
            }
            self.scavenge_count = 0;
            self.ammo_item = item as u32;
        }
        self.scavenge_count = self.scavenge_count.saturating_add(count).min(SCAVENGE_CAP);
    }
    pub fn owe_ammo(&mut self, item: Item) -> bool {
        if !recoverable(item) || self.refund_count > 0 {
            return false;
        }
        if self.ammo_item != item as u32 {
            self.scavenge_count = 0;
            self.ammo_item = item as u32;
        }
        self.refund_count = 1;
        true
    }
    pub fn blocker(
        self,
        c: Career,
        a: Ability,
        ctx: UseContext,
        m: Merits,
    ) -> Option<&'static str> {
        if !eligible(c, a, m) {
            Some("Ranger level or earned merit required")
        } else if !ctx.ready {
            Some("Cannot use Ranger ability now")
        } else if self.recast(a) > 0 {
            Some("Ranger ability is recovering")
        } else if a == Ability::EagleEyeShot && ctx.shared_special_recast > 0 {
            Some("Shared special ability is recovering")
        } else if matches!(a, Ability::EagleEyeShot | Ability::Shadowbind)
            && ctx.enemy.is_none_or(|id| id == 0)
        {
            Some("Select a loaded hostile target")
        } else if a == Ability::EagleEyeShot && (!ctx.launcher || !ctx.ammunition) {
            Some("Equip a launcher and compatible ammunition")
        } else if a == Ability::Scavenge && self.scavenge_count > 0 && !ctx.scavenge_space {
            Some("Make room for recovered ammunition")
        } else {
            None
        }
    }
    pub fn begin(&mut self, c: Career, a: Ability, ctx: UseContext, m: Merits) -> Option<Outcome> {
        if self.blocker(c, a, ctx, m).is_some() {
            return None;
        }
        let mut out = Outcome::default();
        let d = a.definition();
        let reduction = match a {
            Ability::StealthShot => u32::from(m.stealth_shot.saturating_sub(1)) * 60 * 60,
            Ability::FlashyShot => u32::from(m.flashy_shot.saturating_sub(1)) * 150 * 60,
            _ => 0,
        };
        self.recasts[a.index()] = d.recast.saturating_sub(reduction);
        self.remaining[a.index()] = d.duration;
        if a == Ability::Shadowbind {
            self.bind_target = ctx.enemy.unwrap();
            out.target = ctx.enemy;
        }
        if a == Ability::Scavenge {
            out.ammunition = self.scavenge_loot();
        }
        Some(out)
    }
    pub fn retain_shared_special_recast(&mut self, n: u32) {
        self.recasts[0] = self.recasts[0].max(n.min(SPECIAL_RECAST));
    }
    pub fn cancel_effect(&mut self, a: Ability) {
        self.remaining[a.index()] = 0;
        if a == Ability::Shadowbind {
            self.bind_target = 0;
        }
    }
    pub fn clear_effects(&mut self) {
        self.remaining = [0; 10];
        self.bind_target = 0;
        self.clear_channel();
    }
    pub fn clear_channel(&mut self) {
        self.channel = Channel::default();
    }
    pub fn arrive(&mut self) {
        self.cancel_effect(Ability::Shadowbind);
        self.clear_channel();
        self.scavenge_count = 0;
        self.trim_ammo();
    }
    pub fn reconcile(&mut self, c: Career, alive: bool, m: Merits) {
        for a in Ability::EVERY {
            if !alive || !eligible(c, a, m) {
                self.cancel_effect(a);
            }
        }
        if !alive {
            self.clear_channel();
        }
    }
    pub fn tick(&mut self, c: Career, alive: bool) {
        for a in Ability::EVERY {
            let retained = self.channel().is_some_and(|ch| match a {
                Ability::Sharpshot => ch.sharp(),
                Ability::Barrage => ch.barrage(),
                Ability::Camouflage => ch.camouflage(),
                Ability::UnlimitedShot => ch.unlimited(),
                Ability::StealthShot => ch.stealth_rank > 0,
                Ability::FlashyShot => ch.flashy(),
                _ => false,
            });
            let n = &mut self.recasts[a.index()];
            *n = n.saturating_sub(1).max(u32::from(retained && *n > 0));
        }
        for n in &mut self.remaining {
            *n = n.saturating_sub(1);
        }
        if !self.active(Ability::Shadowbind) {
            self.bind_target = 0;
        }
        for a in Ability::EVERY {
            let main = matches!(
                a,
                Ability::EagleEyeShot | Ability::FlashyShot | Ability::StealthShot
            );
            if !alive || level(c, main) < a.definition().level {
                self.cancel_effect(a);
            }
        }
        if !alive {
            self.clear_channel();
        }
    }
    pub fn hurt_target(&mut self, target: u32, positive: bool) {
        if positive && self.bind_target == target {
            self.cancel_effect(Ability::Shadowbind);
        }
    }
    pub fn break_camouflage(&mut self) {
        self.cancel_effect(Ability::Camouflage);
    }
    pub fn melee_attack(self, base: u16) -> u16 {
        scale(
            base,
            if self.active(Ability::VelocityShot) {
                85
            } else {
                100
            },
        )
    }
    pub fn melee_cycle(self, base: u16) -> u16 {
        scale(
            base,
            if self.active(Ability::VelocityShot) {
                115
            } else {
                100
            },
        )
        .max(30)
    }
    pub fn aim(self, c: Career, base: u16, m: Merits, rapid: bool) -> u16 {
        let n = scale(base, 100 - u16::from(snapshot_percent(c, m)));
        let n = scale(
            n,
            if self.active(Ability::VelocityShot) {
                85
            } else {
                100
            },
        );
        if rapid {
            (n / 2).max(1)
        } else {
            n.max(1)
        }
    }
    pub fn aftershot(self, base: u16) -> u16 {
        scale(
            base,
            if self.active(Ability::VelocityShot) {
                85
            } else {
                100
            },
        )
        .max(1)
    }
    pub fn shot_count(self, c: Career, shot: Shot, ws: bool, eagle: bool, available: u16) -> u8 {
        if !ws && !eagle && self.active(Ability::Barrage) && launcher(shot) {
            let n = if level(c, false) >= 75 {
                6
            } else if level(c, false) >= 50 {
                5
            } else {
                4
            };
            n.min(available.min(u16::from(u8::MAX)) as u8)
        } else {
            1
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn begin_channel(
        &mut self,
        c: Career,
        scene: u64,
        target: u32,
        shot: Shot,
        ws: Option<Id>,
        eagle: bool,
        shots: u8,
        paid_mask: u8,
        aim: u16,
        m: Merits,
    ) -> bool {
        if self.channel().is_some()
            || self.ammo_credit().is_some()
            || scene == 0
            || target == 0
            || shots == 0
            || shots > 6
            || paid_mask & !((1u8 << shots) - 1) != 0
            || aim == 0
            || m.validate().is_err()
            || ws.is_some_and(|id| !crate::ranged_weapon_skills::is_ranged(id))
            || eagle && (!launcher(shot) || ws.is_some() || self.recast(Ability::EagleEyeShot) == 0)
            || shots > 1
                && (ws.is_some() || eagle || !self.active(Ability::Barrage) || !launcher(shot))
        {
            return false;
        }
        let mut flags = 0;
        for (a, flag) in [
            (Ability::Sharpshot, SHARP),
            (Ability::Barrage, BARRAGE),
            (Ability::StealthShot, STEALTH),
            (Ability::FlashyShot, FLASHY),
            (Ability::VelocityShot, VELOCITY),
            (Ability::Camouflage, CAMO),
            (Ability::UnlimitedShot, UNLIMITED),
        ] {
            if self.active(a)
                && eligible(c, a, m)
                && (a != Ability::Barrage || ws.is_none() && !eagle && launcher(shot))
                && (a != Ability::UnlimitedShot || shot.consume.is_some())
            {
                flags |= flag;
            }
        }
        if shot.consume.is_some() && paid_mask.count_ones() < u32::from(shots) {
            flags |= RECYCLED;
        }
        self.channel = Channel {
            scene,
            target,
            kind: if shot.consume.is_none() {
                4
            } else if eagle {
                3
            } else if ws.is_some() {
                2
            } else {
                1
            },
            ws: ws.map_or(0, Id::id),
            shots,
            paid_mask,
            aim,
            flags,
            stealth_rank: if flags & STEALTH != 0 {
                m.stealth_shot
            } else {
                0
            },
        };
        if flags & BARRAGE != 0 {
            self.cancel_effect(Ability::Barrage);
        }
        self.cancel_effect(Ability::StealthShot);
        self.cancel_effect(Ability::FlashyShot);
        true
    }
    /// Resolve/cancel consumes the exact snapshot once. Return one real paid
    /// unit only for Unlimited's successful hit; recycled units cannot double it.
    pub fn complete_channel(
        &mut self,
        ch: Channel,
        landed: bool,
        camo_kept: bool,
        successful_paid: bool,
    ) -> u8 {
        if self.channel() != Some(ch) {
            return 0;
        }
        self.clear_channel();
        if ch.camouflage() && !camo_kept {
            self.break_camouflage();
        }
        if landed && ch.unlimited() {
            self.cancel_effect(Ability::UnlimitedShot);
            u8::from(successful_paid && ch.paid_mask != 0)
        } else {
            0
        }
    }
    pub fn validate_projectile(
        self,
        pending: Option<crate::ranged_combat::Pending>,
        phase: crate::ranged_combat::Phase,
        remaining: u16,
        ws: Option<(Id, u16)>,
    ) -> Result<(), String> {
        let Some(ch) = self.channel() else {
            return Ok(());
        };
        let Some(p) = pending else {
            return Err("Ranger paid snapshot lacks its projectile".into());
        };
        if phase != crate::ranged_combat::Phase::Windup
            || p.scene != ch.scene
            || p.target != ch.target
            || remaining > ch.aim
            || ws.map(|(id, _)| id.id()) != ((ch.ws != 0).then_some(ch.ws))
            || (ch.kind == 2) != (ch.ws != 0)
            || ch.shots > 1 && !launcher(p.shot)
            || ch.kind == 3 && !launcher(p.shot)
            || (ch.kind == 4) != (p.shot.consume.is_none())
        {
            return Err("Ranger paid channel differs from its exact projectile".into());
        }
        Ok(())
    }
    pub fn validate(self, c: Career, alive: bool, m: Merits) -> Result<(), String> {
        self.validate_record()?;
        m.validate()?;
        for a in Ability::EVERY {
            if self.active(a) && (!alive || !eligible(c, a, m)) {
                return Err("Ranger effect lacks its living eligible owner".into());
            }
        }
        if self.channel().is_some() && !alive {
            return Err("Downed Ranger retains a paid projectile".into());
        }
        if let Some(ch) = self.channel() {
            for (flag, a) in [
                (SHARP, Ability::Sharpshot),
                (BARRAGE, Ability::Barrage),
                (CAMO, Ability::Camouflage),
                (UNLIMITED, Ability::UnlimitedShot),
                (STEALTH, Ability::StealthShot),
                (FLASHY, Ability::FlashyShot),
                (VELOCITY, Ability::VelocityShot),
            ] {
                if ch.flags & flag != 0
                    && (!eligible(c, a, m) || a != Ability::VelocityShot && self.recast(a) == 0)
                {
                    return Err("Ranger snapshot lacks its earned paid effect".into());
                }
            }
            if ch.eagle() && !eligible(c, Ability::EagleEyeShot, m)
                || ch.stealth_rank > m.stealth_shot
                || ch.barrage()
                    && ch.shots
                        > if level(c, false) >= 75 {
                            6
                        } else if level(c, false) >= 50 {
                            5
                        } else {
                            4
                        }
            {
                return Err("Ranger paid snapshot lacks its career/merit ownership".into());
            }
        }
        Ok(())
    }
    /// The special ability's shorter wait (`crate::ability_wait::rest`).
    pub(crate) fn rest_special(&mut self, less: u32) {
        crate::ability_wait::rest(
            &mut self.recasts[Ability::EagleEyeShot.index()],
            SPECIAL_RECAST,
            less,
        );
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        let before = *self;
        for a in Ability::EVERY {
            if a == Ability::EagleEyeShot || self.active(a) || self.channel().is_some() {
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
            let d = a.definition();
            let recast = self.recast(a);
            let remaining = self.remaining(a);
            if recast > d.recast
                || remaining > d.duration
                || a != Ability::VelocityShot && remaining > recast
                || a == Ability::VelocityShot
                    && remaining > d.duration.saturating_sub(d.recast.saturating_sub(recast))
            {
                return Err("Invalid paid Ranger timer".into());
            }
        }
        if self.active(Ability::Shadowbind) != (self.bind_target != 0)
            || self.scavenge_count > SCAVENGE_CAP
            || self.refund_count > 1
            || (self.ammo_item == 0) != (self.scavenge_count == 0 && self.refund_count == 0)
            || self.ammo_item != 0 && !Item::decode(self.ammo_item).is_ok_and(recoverable)
        {
            return Err("Invalid Ranger target/ammo ledger".into());
        }
        let ch = self.channel;
        if ch.kind == 0 {
            if ch != Channel::default() {
                return Err("Noncanonical empty Ranger channel".into());
            }
        } else if !(1..=4).contains(&ch.kind)
            || ch.scene == 0
            || ch.target == 0
            || ch.shots == 0
            || ch.shots > 6
            || ch.paid_mask & !((1u8 << ch.shots) - 1) != 0
            || ch.aim == 0
            || ch.stealth_rank > 5
            || (ch.flags & STEALTH != 0) != (ch.stealth_rank > 0)
            || (ch.flags & RECYCLED != 0)
                != (ch.kind != 4 && ch.paid_mask.count_ones() < u32::from(ch.shots))
            || ch.shots > 1 && ch.flags & BARRAGE == 0
            || ch.flags & BARRAGE != 0 && ch.kind != 1
            || (ch.kind == 2) != (ch.ws != 0)
            || ch.ws != 0 && crate::ranged_weapon_skills::from_id(ch.ws).is_none()
            || ch.kind == 3 && (ch.shots != 1 || self.recast(Ability::EagleEyeShot) == 0)
            || ch.kind == 4 && (ch.ws != 0 || ch.shots != 1 || ch.paid_mask != 0)
        {
            return Err("Invalid paid Ranger channel".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return b;
        }
        b[..4].copy_from_slice(b"RNG1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        for (i, n) in self.recasts.into_iter().enumerate() {
            b[16 + i * 4..20 + i * 4].copy_from_slice(&n.to_le_bytes());
        }
        for (i, n) in self.remaining.into_iter().enumerate() {
            b[56 + i * 4..60 + i * 4].copy_from_slice(&n.to_le_bytes());
        }
        b[96..100].copy_from_slice(&self.bind_target.to_le_bytes());
        b[100..104].copy_from_slice(&self.ammo_item.to_le_bytes());
        b[104] = self.scavenge_count;
        b[105] = self.refund_count;
        let ch = self.channel;
        b[106] = ch.flags;
        b[107] = ch.shots;
        b[108..112].copy_from_slice(&ch.target.to_le_bytes());
        b[112..120].copy_from_slice(&ch.scene.to_le_bytes());
        b[120..122].copy_from_slice(&ch.ws.to_le_bytes());
        b[122] = ch.kind;
        b[123] = ch.stealth_rank;
        b[124] = ch.paid_mask;
        b[125..127].copy_from_slice(&ch.aim.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid Ranger record extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"RNG1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[127] != 0
        {
            return Err("Unknown Ranger record; preserve save".into());
        }
        let s = Self {
            recasts: std::array::from_fn(|i| {
                u32::from_le_bytes(b[16 + i * 4..20 + i * 4].try_into().unwrap())
            }),
            remaining: std::array::from_fn(|i| {
                u32::from_le_bytes(b[56 + i * 4..60 + i * 4].try_into().unwrap())
            }),
            bind_target: u32::from_le_bytes(b[96..100].try_into().unwrap()),
            ammo_item: u32::from_le_bytes(b[100..104].try_into().unwrap()),
            scavenge_count: b[104],
            refund_count: b[105],
            channel: Channel {
                flags: b[106],
                shots: b[107],
                target: u32::from_le_bytes(b[108..112].try_into().unwrap()),
                scene: u64::from_le_bytes(b[112..120].try_into().unwrap()),
                ws: u16::from_le_bytes(b[120..122].try_into().unwrap()),
                kind: b[122],
                stealth_rank: b[123],
                paid_mask: b[124],
                aim: u16::from_le_bytes(b[125..127].try_into().unwrap()),
            },
        };
        s.validate_record()?;
        Ok(s)
    }
}
pub fn launcher(shot: Shot) -> bool {
    matches!(shot.class, Class::Bow | Class::Crossbow | Class::Gun) && shot.consume.is_some()
}
fn recoverable(item: Item) -> bool {
    crate::ranged_gear::definition(item).is_some_and(|gear| {
        matches!(
            gear.kind,
            crate::ranged_gear::Kind::Arrow
                | crate::ranged_gear::Kind::Bolt
                | crate::ranged_gear::Kind::Bullet
                | crate::ranged_gear::Kind::Shell
                | crate::ranged_gear::Kind::Thrown
        )
    })
}
fn scale(n: u16, percent: u16) -> u16 {
    (u32::from(n) * u32::from(percent) / 100).min(u32::from(u16::MAX)) as u16
}
/// LandSandBoat's values to 75; above 75 its tiers' own values.
pub fn accuracy_bonus(c: Career) -> u16 {
    let level = level(c, false);
    let to_75 = [(10, 10), (30, 22), (50, 35), (70, 48)]
        .into_iter()
        .filter(|(l, _)| level >= *l)
        .map(|(_, n)| n)
        .max()
        .unwrap_or(0);
    post75_traits::retail_or(id::ACCURACY_BONUS, Job::Ranger, level, to_75)
}
pub fn rapid_shot(c: Career) -> u8 {
    [(1, 5), (15, 10), (30, 15), (45, 20), (60, 25), (75, 30)]
        .into_iter()
        .filter(|(l, _)| level(c, false) >= *l)
        .map(|(_, n)| n)
        .max()
        .unwrap_or(0)
}
/// re788: retail levels (LandSandBoat 20/40/60), the authored 20% per tier;
/// above 75 continued by the retail rise.
pub fn resist_poison(c: Career) -> u8 {
    let level = level(c, false);
    let base = crate::retail_traits::levels(Job::Ranger, crate::retail_traits::Trait::ResistPoison)
        .into_iter()
        .filter(|l| level >= *l)
        .count() as u8
        * 20;
    post75_traits::scaled_percent(id::RESIST_POISON, Job::Ranger, level, base)
}
pub fn wide_scan_radius(c: Career) -> u16 {
    [(1, 75), (20, 100), (40, 125), (60, 150)]
        .into_iter()
        .filter(|(l, _)| level(c, false) >= *l)
        .map(|(_, n)| n)
        .max()
        .unwrap_or(0)
}
pub fn snapshot_percent(c: Career, m: Merits) -> u8 {
    if level(c, true) >= 75 && m.validate().is_ok() {
        m.snapshot * 2
    } else {
        0
    }
}
pub fn recycle_chance(c: Career, m: Merits) -> u8 {
    if level(c, true) >= 75 && m.validate().is_ok() {
        m.recycle * 5
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Levels 76-99: the retail tiers continue the families (75 holds).
    #[test]
    fn trait_tiers_continue_above_seventy_five() {
        let rng = |l| post75_traits::career_at(Job::Ranger, l);
        let acc = |l| accuracy_bonus(rng(l));
        assert_eq!(
            [acc(75), acc(85), acc(86), acc(95), acc(96)],
            [48, 48, 60, 60, 73]
        );
        // Resist Poison: the authored 60% x25/20 at 81.
        assert_eq!(resist_poison(rng(80)), 60);
        assert_eq!(resist_poison(rng(81)), 75);
    }
    fn career(job: Job, n: u8) -> Career {
        let mut c =
            Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
        if n > 50 {
            c.unlock_first_limit_break().unwrap();
            c.unlock_mountains().unwrap();
            c.unlock_crests().unwrap();
            c.unlock_clouds().unwrap();
            c.unlock_stars().unwrap();
        }
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(n)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c
    }
    fn ready() -> UseContext {
        UseContext {
            ready: true,
            enemy: Some(88),
            launcher: true,
            ammunition: true,
            scavenge_space: true,
            ..Default::default()
        }
    }
    fn shot(c: Career) -> Shot {
        crate::ranged_gear::shot(
            Some(Item::decode(17152).unwrap()),
            Some(Item::decode(17330).unwrap()),
            c,
        )
        .unwrap()
    }
    #[test]
    fn catalog_and_native_tiers_exclude_unearned_merits() {
        validate_definition().unwrap();
        let c = career(Job::Ranger, 75);
        assert_eq!(Ability::EagleEyeShot.menu_id(), 330);
        assert_eq!(Ability::StealthShot.menu_id(), 339);
        assert!(Ability::decode(11).is_err());
        assert_eq!(accuracy_bonus(c), 48);
        assert_eq!(rapid_shot(c), 30);
        // re788: retail tiers 20/40/60.
        assert_eq!(resist_poison(c), 60);
        assert_eq!(wide_scan_radius(c), 150);
        assert_eq!(accuracy_bonus(career(Job::Warrior, 75)), 0);
        assert!(!eligible(c, Ability::FlashyShot, Merits::default()));
        assert_eq!(
            snapshot_percent(
                career(Job::Ranger, 74),
                Merits {
                    snapshot: 5,
                    ..Default::default()
                }
            ),
            0
        );
        assert!(Merits {
            stealth_shot: 5,
            flashy_shot: 5,
            recycle: 1,
            ..Default::default()
        }
        .validate()
        .is_err());
    }
    #[test]
    fn refused_cost_and_paid_lifecycle_are_distinct() {
        let c = career(Job::Ranger, 75);
        let mut s = State::default();
        let initial = s;
        assert!(s
            .begin(
                c,
                Ability::EagleEyeShot,
                UseContext {
                    ammunition: false,
                    ..ready()
                },
                Merits::default()
            )
            .is_none());
        assert_eq!(s, initial);
        assert!(s
            .begin(
                c,
                Ability::EagleEyeShot,
                UseContext {
                    shared_special_recast: 1,
                    ..ready()
                },
                Merits::default()
            )
            .is_none());
        assert_eq!(s, initial);
        s.begin(c, Ability::EagleEyeShot, ready(), Merits::default())
            .unwrap();
        s.begin(c, Ability::Camouflage, ready(), Merits::default())
            .unwrap();
        s.begin(c, Ability::Shadowbind, ready(), Merits::default())
            .unwrap();
        let paid = s.recast(Ability::EagleEyeShot);
        s.arrive();
        assert!(!s.bound(88));
        assert!(s.hidden());
        assert_eq!(s.recast(Ability::EagleEyeShot), paid);
        s.reconcile(career(Job::Warrior, 75), true, Merits::default());
        assert!(!s.hidden());
        assert_eq!(s.recast(Ability::EagleEyeShot), paid);
        s.tick(career(Job::Warrior, 75), true);
        assert_eq!(s.recast(Ability::EagleEyeShot), paid - 1);
        s.reconcile(c, false, Merits::default());
        s.validate(c, false, Merits::default()).unwrap();
    }
    #[test]
    fn two_hour_velocity_survives_its_recast_and_roundtrips_without_u16_truncation() {
        let c = career(Job::Ranger, 75);
        let mut s = State::default();
        s.begin(c, Ability::VelocityShot, ready(), Merits::default())
            .unwrap();
        for _ in 0..300 * 60 {
            s.tick(c, true);
        }
        assert_eq!(s.recast(Ability::VelocityShot), 0);
        assert_eq!(s.remaining(Ability::VelocityShot), 6900 * 60);
        assert!(s.remaining(Ability::VelocityShot) > u32::from(u16::MAX));
        s.validate(c, true, Merits::default()).unwrap();
        assert_eq!(State::decode(&s.encode()).unwrap(), s);
        assert_eq!(s.melee_cycle(u16::MAX), u16::MAX);
        assert_eq!(s.melee_attack(u16::MAX), 55704);
        let mut bad = s.encode();
        bad[84..88].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(State::decode(&bad).is_err());
        let mut bad = s.encode();
        bad[127] = 1;
        assert!(State::decode(&bad).is_err());
        let mut bad = s.encode();
        bad[8] ^= 1;
        assert!(State::decode(&bad).is_err());
    }
    #[test]
    fn unlimited_misses_and_recycled_hits_cannot_fabricate_refunds() {
        let c = career(Job::Ranger, 75);
        let m = Merits {
            recycle: 5,
            ..Default::default()
        };
        let shot = shot(c);
        let mut s = State::default();
        s.begin(c, Ability::UnlimitedShot, ready(), m).unwrap();
        assert!(s.begin_channel(c, 77, 88, shot, None, false, 1, 1, 100, m));
        let miss = s.channel().unwrap();
        assert_eq!(s.complete_channel(miss, false, true, false), 0);
        assert!(s.active(Ability::UnlimitedShot));
        assert!(s.begin_channel(c, 77, 88, shot, None, false, 1, 0, 100, m));
        let recycled = s.channel().unwrap();
        s.validate(c, true, m).unwrap();
        assert_eq!(s.complete_channel(recycled, true, true, false), 0);
        assert!(!s.active(Ability::UnlimitedShot));
        assert_eq!(s.complete_channel(recycled, true, true, true), 0);
        let mut paid = State::default();
        paid.begin(c, Ability::UnlimitedShot, ready(), m).unwrap();
        assert!(paid.begin_channel(c, 77, 88, shot, None, false, 1, 1, 100, m));
        let ch = paid.channel().unwrap();
        assert_eq!(paid.complete_channel(ch, true, true, true), 1);
        assert_eq!(paid.complete_channel(ch, true, true, true), 0);
        assert!(paid.recast(Ability::UnlimitedShot) > 0);
    }
    #[test]
    fn accepted_snapshot_keeps_paid_proof_after_effect_expiry_but_rejects_forged_ownership() {
        let c = career(Job::Ranger, 50);
        let mut s = State::default();
        s.begin(c, Ability::Camouflage, ready(), Merits::default())
            .unwrap();
        s.remaining[Ability::Camouflage.index()] = 1;
        s.recasts[Ability::Camouflage.index()] = 1;
        assert!(s.begin_channel(
            c,
            77,
            88,
            shot(c),
            None,
            false,
            1,
            1,
            100,
            Merits::default()
        ));
        s.tick(c, true);
        assert!(!s.hidden());
        assert_eq!(s.recast(Ability::Camouflage), 1);
        s.validate(c, true, Merits::default()).unwrap();
        assert_eq!(State::decode(&s.encode()).unwrap(), s);
        assert!(s
            .validate(career(Job::Ranger, 1), true, Merits::default())
            .is_err());
        let c = career(Job::Ranger, 75);
        let m = Merits {
            stealth_shot: 1,
            ..Default::default()
        };
        let mut earned = State::default();
        earned.begin(c, Ability::StealthShot, ready(), m).unwrap();
        assert!(earned.begin_channel(c, 77, 88, shot(c), None, false, 1, 1, 100, m));
        assert!(earned.validate(c, true, Merits::default()).is_err());
        earned.recasts[Ability::StealthShot.index()] = 0;
        assert!(earned.validate(c, true, m).is_err());
        let mut recycled = State::default();
        let m = Merits {
            recycle: 1,
            ..Default::default()
        };
        assert!(recycled.begin_channel(c, 77, 88, shot(c), None, false, 1, 0, 100, m));
        // Worn gear recycles without the merit, so the proof stands alone.
        recycled.validate(c, true, Merits::default()).unwrap();
    }
    #[test]
    fn exact_projectile_binding_and_cancel_never_repay() {
        let c = career(Job::Ranger, 50);
        let mut s = State::default();
        let shot = shot(c);
        assert!(s.begin_channel(c, 77, 88, shot, None, false, 1, 1, 100, Merits::default()));
        let mut p = crate::ranged_combat::State::default();
        p.begin_with_aim(77, 88, shot, glam::Vec3::ZERO, 0., 100)
            .unwrap();
        s.validate_projectile(p.pending(), p.phase(), p.remaining(), None)
            .unwrap();
        let mut forged = p.pending().unwrap();
        forged.target = 89;
        assert!(s
            .validate_projectile(Some(forged), p.phase(), p.remaining(), None)
            .is_err());
        assert!(s
            .validate_projectile(p.pending(), crate::ranged_combat::Phase::Aftershot, 1, None)
            .is_err());
        let ch = s.channel().unwrap();
        s.clear_channel();
        assert_eq!(s.complete_channel(ch, true, true, true), 0);
        assert_eq!(State::decode(&[0; RECORD_SIZE]).unwrap(), State::default());
    }
    #[test]
    fn scavenge_is_bounded_actual_ammo_and_travel_retains_only_an_owed_return() {
        let c = career(Job::Ranger, 75);
        let item = Item::decode(17330).unwrap();
        let mut s = State::default();
        s.remember_spent(c, item, u8::MAX);
        assert_eq!(s.scavenge_loot(), Some((item, 12)));
        let before = s;
        assert!(s
            .begin(
                c,
                Ability::Scavenge,
                UseContext {
                    scavenge_space: false,
                    ..ready()
                },
                Merits::default()
            )
            .is_none());
        assert_eq!(s, before);
        let out = s
            .begin(c, Ability::Scavenge, ready(), Merits::default())
            .unwrap();
        assert_eq!(out.ammunition, Some((item, 12)));
        assert_eq!(s.scavenge_loot(), Some((item, 12)));
        s.commit_scavenge();
        assert_eq!(s.scavenge_loot(), None);
        assert!(s
            .begin(c, Ability::Scavenge, ready(), Merits::default())
            .is_none());
        s.remember_spent(c, item, 2);
        assert!(s.owe_ammo(item));
        s.arrive();
        assert_eq!(s.scavenge_loot(), None);
        assert_eq!(s.ammo_credit(), Some(item));
        assert_eq!(State::decode(&s.encode()).unwrap(), s);
        s.clear_ammo_credit();
        assert_eq!(s.ammo_credit(), None);
    }
}
