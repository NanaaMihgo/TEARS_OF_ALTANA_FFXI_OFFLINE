//! Pre-June2010 Dragoon contracts. Runtime owns geometry, actual resource
//! debits, combat draws and completion tokens. These records grant no wyvern.
use crate::post75_traits::{self, id};
use crate::{
    jobs::{Career, Job},
    pets::{self, Kind, Owner, Recipient, Target},
};
pub const SOURCE: &str = include_str!("../content/campaign/dragoon.txt");
pub const WYVERN_SOURCE: &str = include_str!("../content/campaign/dragoon-wyvern.txt");
pub const RECORD_SIZE: usize = 256;
pub const SPECIAL_RECAST: u32 = 432000;
pub const BREATH_WINDUP: u16 = 90;
pub const BREATH_RECOVERY: u16 = 360;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ability {
    SpiritSurge = 1,
    CallWyvern,
    Dismiss,
    AncientCircle,
    Jump,
    SpiritLink,
    HighJump,
    SuperJump,
    DeepBreathing,
    Angon,
}
impl Ability {
    pub const EVERY: [Self; 10] = [
        Self::SpiritSurge,
        Self::CallWyvern,
        Self::Dismiss,
        Self::AncientCircle,
        Self::Jump,
        Self::SpiritLink,
        Self::HighJump,
        Self::SuperJump,
        Self::DeepBreathing,
        Self::Angon,
    ];
    pub const ALL: [Self; 10] = Self::EVERY;
    pub fn decode(n: u8) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|a| *a as u8 == n)
            .ok_or("Unknown Dragoon ability".into())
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
    def(Ability::SpiritSurge, "Spirit Surge", 1, 60, 7200),
    def(Ability::CallWyvern, "Call Wyvern", 1, 0, 1200),
    def(Ability::Dismiss, "Dismiss", 1, 0, 0),
    def(Ability::AncientCircle, "Ancient Circle", 5, 60, 600),
    def(Ability::Jump, "Jump", 10, 0, 90),
    def(Ability::SpiritLink, "Spirit Link", 25, 0, 180),
    def(Ability::HighJump, "High Jump", 35, 0, 180),
    def(Ability::SuperJump, "Super Jump", 50, 3, 180),
    def(Ability::DeepBreathing, "Deep Breathing", 75, 180, 900),
    def(Ability::Angon, "Angon", 75, 30, 180),
];
const POLICIES:[&str;13]=[
 "policy main-only-CallWyvern-SpiritSurge-Dismiss one-slot profile3 no-grants decode-no-spawn shared-SP7200seconds",
 "policy old-recasts AncientCircle600 Jump90 HighJump180 SuperJump180 SpiritLink180 Surge60seconds dated-handoff-inference",
 "policy authored-Link max30percent-currentHP leave1 actualheal-twice-paidHP cleanse-no-TP-transfer Empathy-fullHP-copy-no-heal",
 "policy authored-Surge cap-plus20percent-consumed-wyvern-cap strength25percent-consumed-STR haste25-nonstacking actualHP-TP-only reset-three-jump-clocks",
 "policy fullHP-voluntary-Dismiss-check-before-growth-reset other-retirement-never-clears-CallWyvern-clock",
 "policy completed-master-only WS-including-miss spell-including-resist no-refusal-interruption-counter-DOT-breath-recursion source-generation-sequence",
 "policy authored-breath windup90 recovery360 all-current-wyvernTP-paid no-minimumTP potency-currentHP-div6-plus15 heal-currentHP-div3-plus30 Deep-double Strafe-plus5accuracy-rank",
 "policy authored-traits AttackBonus10-at10 AccuracyBonus10-at30 DragonKiller10percent-at25 Circle25percent no-postcutoff-ConserveTP",
 "policy authored-Angon20percent-DEF thirty-seconds-plus15-extra-rank Deep-recast900-minus150-extra Empathy-Protect-Shell-Haste-Stoneskin-Regen-priority",
 "policy authored-jumps Jump125percent High100percent High-hate-half Super-hate-zero SurgeJump-DEF20percent-max30seconds SurgeHigh-drain-beforeTP-times-actualDamage-div-targetMaxHP SurgeSuper-nearest-rear-ally-hate-half wyvern-hate-unchanged",
 "policy authored-master-stats native-Attack10-melee-strongest-family native-Accuracy10-strongest-RNG-family Surge-STR-once-derived-melee-ranged-ATK-and-WSC SurgeAccuracy25 no-later25percent-ATK-DEF ranged-flatAttack-policy-retained Surge-cadence75percent-better-of-Hasso grace30ticks-exact-paid-expiry",
 "policy authored-rest living-bound-wyvern peace-in20metres fivepercent-currentcap-min1 existing-master120tick-rest-pulse even-full-master no-independent-clock no-offline-heal",
 "policy authored-Empathy-fifth-Regen actual-Regen123-source-duration-potency independent-recipient180tickphase preserve-refresh-phase no-immediate-heal no-TP no-revive expiry-clear",
];
pub fn identity() -> u64 {
    crate::area::fingerprint(&[SOURCE.as_bytes(), WYVERN_SOURCE.as_bytes()].concat())
}
pub fn validate_definition() -> Result<(), String> {
    let mut lines = SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some("FFXI_DRAGOON 1")
        || lines.next() != Some("record DRG1 revision1 fixed256 no-frozen-prefix-changes")
    {
        return Err("Unknown Dragoon source".into());
    }
    for d in DEFINITIONS {
        if lines.next()
            != Some(
                format!(
                    "ability {} {} {} {} {}",
                    d.ability as u8,
                    d.label.replace(' ', "_"),
                    d.level,
                    d.duration / 60,
                    d.recast / 60
                )
                .as_str(),
            )
        {
            return Err("Dragoon ability/source mismatch".into());
        }
    }
    if !lines.eq(POLICIES) {
        return Err("Unknown Dragoon policy".into());
    }
    let mut lines = WYVERN_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some("FFXI_DRAGOON_WYVERN 1") {
        return Err("Unknown wyvern policy".into());
    }
    if lines.next()
        != Some("profile 3 revision1 growthXP1000 five-tiers200 HP-ATK-DEF5percent ACC2 gearHP0")
    {
        return Err("Unknown wyvern growth policy".into());
    }
    if lines.next() != Some("mode none offensive") {
        return Err("Missing no-support wyvern mode".into());
    }
    // re795: the frozen source (hashed into DRG1) lists the twenty jobs of
    // the 1-75 era; Geomancer (healing) and Rune Fencer (hybrid) follow
    // retail's support-job rule in `mode_for_support` alone.
    for job in Job::ROSTER.into_iter().filter(|j| j.expansion().is_none()) {
        if lines.next()
            != Some(
                format!(
                    "mode {} {} authored",
                    job as u8,
                    mode_for_support(Some(job)).key()
                )
                .as_str(),
            )
        {
            return Err("Wyvern mode/source mismatch".into());
        }
    }
    if !lines.eq(["policy healing-threshold-third all-living-party hybrid-threshold-quarter master-only offensive-WS hybrid-WS offensive-breath healing-WS-master-cleanse", "policy authored-cleanse-Poison-Blind-Paralyze priority-one pre2012 no-new-ailments", "policy pre2010-breath-burst-accuracy-only no-damage-multiplier", "policy actual-player-growth ordinary-combat-award-including-merit-diversion excludes-Maat-training-noncombat reset-KO-dismiss-area-change no-heal"]) {return Err("Unknown wyvern behavior policy".into());}
    if pets::profile(3)?.kind != Kind::Wyvern {
        return Err("Dragoon profile3 is not a wyvern".into());
    }
    Ok(())
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Merits {
    pub ancient_circle: u8,
    pub jump: u8,
    pub high_jump: u8,
    pub super_jump: u8,
    pub spirit_link: u8,
    pub deep_breathing: u8,
    pub angon: u8,
    pub empathy: u8,
    pub strafe: u8,
}
impl Merits {
    pub fn validate(self) -> Result<(), String> {
        let g1 = [
            self.ancient_circle,
            self.jump,
            self.high_jump,
            self.super_jump,
            self.spirit_link,
        ];
        let g2 = [self.deep_breathing, self.angon, self.empathy, self.strafe];
        if g1.into_iter().chain(g2).any(|n| n > 5)
            || g1.into_iter().map(u16::from).sum::<u16>() > 10
            || g2.into_iter().map(u16::from).sum::<u16>() > 10
        {
            Err("Invalid independent Dragoon merit groups".into())
        } else {
            Ok(())
        }
    }
}
pub fn native_level(c: Career) -> u8 {
    if c.main() == Some(Job::Dragoon) {
        return crate::melee_skills::career_level(c);
    }
    crate::job_content::rules_for(c)
        .ok()
        .and_then(|r| c.support_level_for_selected(r).ok())
        .flatten()
        .filter(|(j, _)| *j == Job::Dragoon)
        .map_or(0, |(_, n)| n)
}
pub fn earned_merits(c: Career, m: Merits) -> Merits {
    if c.main() == Some(Job::Dragoon) && native_level(c) >= 75 {
        m
    } else {
        Merits::default()
    }
}
pub fn eligible(c: Career, a: Ability, m: Merits) -> bool {
    if native_level(c) < a.definition().level {
        return false;
    }
    if matches!(
        a,
        Ability::SpiritSurge | Ability::CallWyvern | Ability::Dismiss
    ) && c.main() != Some(Job::Dragoon)
    {
        return false;
    }
    let m = earned_merits(c, m);
    (!matches!(a, Ability::DeepBreathing) || m.deep_breathing > 0)
        && (!matches!(a, Ability::Angon) || m.angon > 0)
}
pub fn recast(c: Career, a: Ability, m: Merits) -> u32 {
    let m = earned_merits(c, m);
    let cut = match a {
        Ability::AncientCircle => 20 * u32::from(m.ancient_circle),
        Ability::Jump => 3 * u32::from(m.jump),
        Ability::HighJump => 6 * u32::from(m.high_jump),
        Ability::SuperJump => 6 * u32::from(m.super_jump),
        Ability::SpiritLink => 6 * u32::from(m.spirit_link),
        Ability::DeepBreathing => 150 * u32::from(m.deep_breathing.saturating_sub(1)),
        _ => 0,
    };
    a.definition().recast.saturating_sub(cut * 60)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Offensive,
    Healing,
    Hybrid,
}
impl Mode {
    pub fn key(self) -> &'static str {
        match self {
            Self::Offensive => "offensive",
            Self::Healing => "healing",
            Self::Hybrid => "hybrid",
        }
    }
}
/// Explicit authored table, including future jobs. MP is never a mode test.
pub fn mode_for_support(job: Option<Job>) -> Mode {
    match job {
        Some(
            Job::WhiteMage
            | Job::BlackMage
            | Job::RedMage
            | Job::Summoner
            | Job::BlueMage
            | Job::Scholar
            | Job::Geomancer,
        ) => Mode::Healing,
        Some(Job::Paladin | Job::DarkKnight | Job::Bard | Job::Ninja | Job::RuneFencer) => {
            Mode::Hybrid
        }
        None
        | Some(
            Job::Warrior
            | Job::Monk
            | Job::Thief
            | Job::Beastmaster
            | Job::Ranger
            | Job::Samurai
            | Job::Dragoon
            | Job::Corsair
            | Job::Puppetmaster
            | Job::Dancer,
        ) => Mode::Offensive,
    }
}
pub fn mode(c: Career) -> Mode {
    mode_for_support(
        crate::job_content::rules_for(c)
            .ok()
            .and_then(|r| c.support_level_for_selected(r).ok())
            .flatten()
            .map(|(j, _)| j),
    )
}
pub fn attack_bonus(c: Career) -> u16 {
    attack_bonus_for(native_level(c))
}
/// LandSandBoat's +10 at 10; above 75 its tier's own value (+22 at 91).
pub fn attack_bonus_for(level: u8) -> u16 {
    if level >= 10 {
        post75_traits::retail_or(id::ATTACK_BONUS, crate::jobs::Job::Dragoon, level, 10)
    } else {
        0
    }
}
pub fn accuracy_bonus(c: Career) -> u16 {
    accuracy_bonus_for(native_level(c))
}
/// re788: Accuracy Bonus I at 30 and II at 60 (LandSandBoat's `traits`:
/// +10 and +22).
pub fn accuracy_bonus_for(level: u8) -> u16 {
    crate::retail_traits::value_at(
        crate::jobs::Job::Dragoon,
        level,
        crate::retail_traits::Trait::AccuracyBonus,
    )
}
pub fn dragon_killer(c: Career) -> u8 {
    let level = native_level(c);
    if level >= 25 {
        // The authored 10% continued above 75 by the retail rise.
        post75_traits::scaled_percent(id::DRAGON_KILLER, crate::jobs::Job::Dragoon, level, 10)
    } else {
        0
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UseContext {
    pub scene: u64,
    pub population: u64,
    pub pet: pets::State,
    pub player_hp: u16,
    pub player_max_hp: u16,
    pub shared_special: u32,
    pub target: Option<Target>,
    pub empathy_available: bool,
    pub angon_equipped: bool,
    pub pet_strength: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JumpPayment {
    pub ability: Ability,
    pub target: Target,
    pub scene: u64,
    pub population: u64,
    pub surge: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub ability: Ability,
    pub pet_generation: u32,
    pub hp_cost: u16,
    pub hp_heal: u16,
    pub tp_grant: u16,
    pub pet_heal: u16,
    pub empathy_limit: u8,
    pub full_hp_dismiss: bool,
    pub consume_angon: bool,
    pub jump: Option<JumpPayment>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MasterAction {
    WeaponSkill {
        id: crate::weapon_skills::Id,
        target: Target,
        paid_tp: u16,
        effective_tp: u16,
    },
    Spell {
        spell: crate::spellbook::Spell,
        original_target: Option<Target>,
    },
    DarkSpell {
        spell: crate::dark_magic::Spell,
        original_target: Option<Target>,
    },
    PrototypeSpell {
        spell: crate::magic::Spell,
        original_target: Option<Target>,
    },
}
impl MasterAction {
    pub fn target(self) -> Option<Target> {
        match self {
            Self::WeaponSkill { target, .. } => Some(target),
            Self::Spell {
                original_target, ..
            }
            | Self::DarkSpell {
                original_target, ..
            }
            | Self::PrototypeSpell {
                original_target, ..
            } => original_target,
        }
    }
    pub fn is_weapon_skill(self) -> bool {
        matches!(self, Self::WeaponSkill { .. })
    }
    fn valid(self) -> bool {
        self.target().is_none_or(valid_target)
            && match self {
                Self::WeaponSkill {
                    paid_tp,
                    effective_tp,
                    ..
                } => (1..=3000).contains(&paid_tp) && (1000..=3000).contains(&effective_tp),
                _ => true,
            }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MasterReceipt {
    pub action: MasterAction,
    pub sequence: u32,
    pub generation: u32,
    pub scene: u64,
    pub population: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BreathKind {
    Flame = 1,
    Frost,
    Gust,
    Sand,
    Lightning,
    Hydro,
    Healing,
    Cleanse,
}
impl BreathKind {
    pub const ALL: [Self; 8] = [
        Self::Flame,
        Self::Frost,
        Self::Gust,
        Self::Sand,
        Self::Lightning,
        Self::Hydro,
        Self::Healing,
        Self::Cleanse,
    ];
    pub fn decode(n: u8) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|k| *k as u8 == n)
            .ok_or("Unknown wyvern breath".into())
    }
    pub fn action(self) -> u16 {
        200 + self as u16
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Flame => "Flame Breath",
            Self::Frost => "Frost Breath",
            Self::Gust => "Gust Breath",
            Self::Sand => "Sand Breath",
            Self::Lightning => "Lightning Breath",
            Self::Hydro => "Hydro Breath",
            Self::Healing => "Healing Breath",
            Self::Cleanse => "Remove Breath",
        }
    }
    pub fn element(self) -> Option<crate::skillchains::Element> {
        use crate::skillchains::Element;
        match self {
            Self::Flame => Some(Element::Fire),
            Self::Frost => Some(Element::Ice),
            Self::Gust => Some(Element::Wind),
            Self::Sand => Some(Element::Earth),
            Self::Lightning => Some(Element::Lightning),
            Self::Hydro => Some(Element::Water),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BreathPayment {
    pub action: u16,
    pub kind: BreathKind,
    pub target: Target,
    pub generation: u32,
    pub scene: u64,
    pub population: u64,
    pub paid_tp: u16,
    pub windup: u16,
    pub recovery: u16,
    pub power: u16,
    pub accuracy_bonus: u16,
    pub deep_reserved: bool,
    pub master_sequence: u32,
    pub source_hp: u16,
    pub started: bool,
}
impl BreathPayment {
    pub fn healing(self) -> bool {
        self.kind == BreathKind::Healing
    }
    pub fn cleanse(self) -> bool {
        self.kind == BreathKind::Cleanse
    }
    pub fn cleanse_status(self) -> Option<pets::Status> {
        if !self.cleanse() {
            return None;
        }
        [
            pets::Status::Poison,
            pets::Status::Blind,
            pets::Status::Paralyze,
        ]
        .into_iter()
        .find(|s| *s as u16 + 1 == self.power)
    }
    pub fn element(self) -> Option<crate::skillchains::Element> {
        self.kind.element()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AngonEffect {
    pub source: Ability,
    pub scene: u64,
    pub target: Target,
    pub remaining: u32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    clocks: [u32; 10],
    circle: u32,
    surge: u32,
    surge_hp: u16,
    surge_str: u16,
    deep: u32,
    airborne: u16,
    surge_level: u8,
    surge_tier: u8,
    surge_grace: u8,
    generation: u32,
    sequence: u32,
    consumed_sequence: u32,
    master: Option<MasterReceipt>,
    payment: Option<BreathPayment>,
    angon: Option<AngonEffect>,
}
impl State {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn recast(self, a: Ability) -> u32 {
        self.clocks[a.index()]
    }
    pub fn shared_special_recast(self) -> u32 {
        self.recast(Ability::SpiritSurge)
    }
    pub fn circle_remaining(self) -> u32 {
        self.circle
    }
    pub fn surge_remaining(self) -> u32 {
        self.surge
    }
    pub fn surge_pending_proof(self) -> bool {
        self.surge > 0 || self.surge_grace > 0
    }
    pub fn surge_grace(self) -> u8 {
        self.surge_grace
    }
    pub fn surge_hp_bonus(self) -> u16 {
        self.surge_hp
    }
    pub fn surge_strength_bonus(self) -> u16 {
        self.surge_str
    }
    pub fn surge_haste_percent(self) -> u16 {
        if self.surge > 0 {
            25
        } else {
            0
        }
    }
    pub fn deep_breathing_remaining(self) -> u32 {
        self.deep
    }
    pub fn airborne_remaining(self) -> u16 {
        self.airborne
    }
    pub fn super_jumping(self) -> bool {
        self.airborne > 0
    }
    pub fn generation(self) -> u32 {
        self.generation
    }
    pub fn master(self) -> Option<MasterReceipt> {
        self.master
    }
    pub fn payment(self) -> Option<BreathPayment> {
        self.payment
    }
    pub fn angon(self) -> Option<AngonEffect> {
        self.angon
    }
    pub fn bind_wyvern(&mut self, pet: pets::State) -> bool {
        if !player_wyvern(pet) || self.surge > 0 || self.recast(Ability::CallWyvern) == 0 {
            return false;
        }
        self.generation = pet.generation();
        true
    }
    pub fn blocker(
        self,
        c: Career,
        a: Ability,
        ctx: UseContext,
        m: Merits,
    ) -> Option<&'static str> {
        if !eligible(c, a, m) || a == Ability::Angon && earned_merits(c, m).angon == 0 {
            return Some("Earn this Dragoon ability");
        }
        if ctx.player_hp == 0 {
            return Some("Recover before using an ability");
        }
        if ctx.player_hp > ctx.player_max_hp {
            return Some("Player HP cap binding changed");
        }
        if self.recast(a) > 0 {
            return Some("Ability recovering");
        }
        if self.airborne > 0 {
            return Some("Return from Super Jump first");
        }
        if a == Ability::SpiritSurge && ctx.shared_special > 0 {
            return Some("Shared special ability recovering");
        }
        if a == Ability::CallWyvern
            && (ctx.pet.present() || self.surge > 0 || ctx.scene == 0 || ctx.population == 0)
        {
            return Some("Call Wyvern requires an empty slot outside Spirit Surge");
        }
        if matches!(
            a,
            Ability::SpiritSurge | Ability::Dismiss | Ability::SpiritLink | Ability::DeepBreathing
        ) && (!player_wyvern(ctx.pet) || ctx.pet.generation() != self.generation)
        {
            return Some("No matching living wyvern");
        }
        if a == Ability::SpiritSurge && (ctx.pet_strength == 0 || ctx.pet_strength > 500) {
            return Some("Wyvern strength is not bound");
        }
        if a == Ability::SpiritLink {
            let missing = ctx.pet.caps().hp.saturating_sub(ctx.pet.hp());
            if missing == 0 && !(earned_merits(c, m).empathy > 0 && ctx.empathy_available) {
                return Some("Wyvern needs healing or a supported Empathy effect");
            }
            if missing > 0 && ctx.player_hp <= 1 {
                return Some("Spirit Link cannot spend the last HP");
            }
        }
        if matches!(
            a,
            Ability::Jump | Ability::HighJump | Ability::SuperJump | Ability::Angon
        ) && (ctx.scene == 0
            || ctx.population == 0
            || ctx.target.is_none_or(|t| !hostile_target(t)))
        {
            return Some("Select an actual hostile target");
        }
        if a == Ability::Angon && !ctx.angon_equipped {
            return Some("Equip an owned Angon");
        }
        if a == Ability::DeepBreathing && self.deep > 0 {
            return Some("Deep Breathing is already prepared");
        }
        None
    }
    pub fn begin(
        &mut self,
        c: Career,
        a: Ability,
        ctx: UseContext,
        m: Merits,
    ) -> Result<Outcome, String> {
        m.validate()?;
        if let Some(reason) = self.blocker(c, a, ctx, m) {
            return Err(reason.into());
        }
        let m = earned_merits(c, m);
        let mut next = *self;
        let mut out = Outcome {
            ability: a,
            pet_generation: ctx.pet.generation(),
            hp_cost: 0,
            hp_heal: 0,
            tp_grant: 0,
            pet_heal: 0,
            empathy_limit: 0,
            full_hp_dismiss: false,
            consume_angon: false,
            jump: None,
        };
        next.clocks[a.index()] = recast(c, a, m);
        match a {
            Ability::SpiritSurge => {
                next.surge = a.definition().duration;
                next.surge_grace = 0;
                next.surge_level = ctx.pet.level();
                next.surge_tier = ctx.pet.growth_tier();
                next.surge_hp = ctx.pet.caps().hp / 5;
                next.surge_str = (ctx.pet_strength / 4).max(1);
                out.hp_heal = ctx.pet.hp().min(
                    ctx.player_max_hp
                        .saturating_add(next.surge_hp)
                        .saturating_sub(ctx.player_hp),
                );
                out.tp_grant = ctx.pet.tp();
                for jump in [Ability::Jump, Ability::HighJump, Ability::SuperJump] {
                    next.clocks[jump.index()] = 0;
                }
                next.clear_pet();
            }
            Ability::Dismiss => {
                out.full_hp_dismiss = ctx.pet.hp() == ctx.pet.caps().hp;
                if out.full_hp_dismiss {
                    next.clocks[Ability::CallWyvern.index()] = 0;
                }
                next.clear_pet();
            }
            Ability::AncientCircle => next.circle = a.definition().duration,
            Ability::SpiritLink => {
                let missing = ctx.pet.caps().hp - ctx.pet.hp();
                out.hp_cost = missing
                    .div_ceil(2)
                    .min((u32::from(ctx.player_hp) * 30 / 100).max(1) as u16)
                    .min(ctx.player_hp - 1);
                out.pet_heal = missing.min(out.hp_cost.saturating_mul(2));
                out.empathy_limit = m.empathy;
            }
            Ability::Jump | Ability::HighJump | Ability::SuperJump => {
                out.jump = Some(JumpPayment {
                    ability: a,
                    target: ctx.target.unwrap(),
                    scene: ctx.scene,
                    population: ctx.population,
                    surge: next.surge > 0,
                });
                if a == Ability::SuperJump {
                    next.airborne = a.definition().duration as u16;
                }
            }
            Ability::DeepBreathing => next.deep = a.definition().duration,
            Ability::Angon => out.consume_angon = true,
            Ability::CallWyvern => {}
        }
        next.validate_record()?;
        *self = next;
        Ok(out)
    }
    /// Admission runs before payment in the actual master executor. A record is
    /// returned only for a live, source-bound wyvern and a canonical action.
    pub fn capture_master(
        &mut self,
        pet: pets::State,
        action: MasterAction,
    ) -> Option<MasterReceipt> {
        if self.master.is_some()
            || !player_wyvern(pet)
            || !pet.placed()
            || pet.generation() != self.generation
            || !action.valid()
        {
            return None;
        }
        let sequence = self.sequence.checked_add(1)?;
        let receipt = MasterReceipt {
            action,
            sequence,
            generation: pet.generation(),
            scene: pet.scene(),
            population: pet.population(),
        };
        self.sequence = sequence;
        self.master = Some(receipt);
        Some(receipt)
    }
    /// Only the actual authoritative completed-action branch calls this. An
    /// interruption must cancel instead; log/event labels are not evidence.
    pub fn complete_master(&mut self, pet: pets::State) -> Option<MasterReceipt> {
        let receipt = self.master.take()?;
        if !player_wyvern(pet)
            || receipt.generation != pet.generation()
            || receipt.scene != pet.scene()
            || receipt.population != pet.population()
        {
            return None;
        }
        Some(receipt)
    }
    pub fn cancel_master(&mut self) {
        self.master = None;
        self.consumed_sequence = self.sequence;
    }
    /// Reserve actual TP and Deep Breathing on the staged actor immediately.
    /// The queue survives melee recovery; cancellation never refunds payment.
    pub fn reserve_breath(
        &mut self,
        c: Career,
        m: Merits,
        pet: &mut pets::State,
        receipt: MasterReceipt,
        kind: BreathKind,
        target: Target,
    ) -> Option<BreathPayment> {
        if m.validate().is_err()
            || c.main() != Some(Job::Dragoon)
            || !player_wyvern(*pet)
            || !pet.placed()
            || pet.blocked()
            || self.payment.is_some()
            || self.master.is_some()
            || receipt.sequence != self.sequence
            || receipt.sequence <= self.consumed_sequence
            || receipt.generation != self.generation
            || receipt.generation != pet.generation()
            || receipt.scene != pet.scene()
            || receipt.population != pet.population()
            || !valid_target(target)
        {
            return None;
        }
        let mode = mode(c);
        if receipt.action.is_weapon_skill() {
            if mode == Mode::Healing {
                if kind != BreathKind::Cleanse || target != Target::Friendly(Recipient::Player) {
                    return None;
                }
            } else if kind.element().is_none() || Some(target) != receipt.action.target() {
                return None;
            }
        } else if kind != BreathKind::Healing
            || mode == Mode::Offensive
            || !matches!(
                target,
                Target::Friendly(Recipient::Player | Recipient::Companion(_))
            )
            || mode == Mode::Hybrid && target != Target::Friendly(Recipient::Player)
        {
            return None;
        }
        let deep = self.deep > 0 && kind != BreathKind::Cleanse;
        let base = if kind == BreathKind::Healing {
            pet.hp() / 3 + 30
        } else if kind == BreathKind::Cleanse {
            1
        } else {
            pet.hp() / 6 + 15
        };
        let payment = BreathPayment {
            action: kind.action(),
            kind,
            target,
            generation: pet.generation(),
            scene: pet.scene(),
            population: pet.population(),
            paid_tp: pet.tp(),
            windup: BREATH_WINDUP,
            recovery: BREATH_RECOVERY,
            power: if kind == BreathKind::Cleanse {
                pets::Status::Poison as u16 + 1
            } else if deep {
                base.saturating_mul(2)
            } else {
                base
            },
            accuracy_bonus: u16::from(earned_merits(c, m).strafe) * 5,
            deep_reserved: deep,
            master_sequence: receipt.sequence,
            source_hp: pet.hp(),
            started: false,
        };
        if !pet.spend_tp(payment.paid_tp) {
            return None;
        }
        self.consumed_sequence = receipt.sequence;
        if deep {
            self.deep = 0;
        }
        self.payment = Some(payment);
        Some(payment)
    }
    pub fn reserve_cleanse(
        &mut self,
        c: Career,
        m: Merits,
        pet: &mut pets::State,
        receipt: MasterReceipt,
        status: pets::Status,
    ) -> Option<BreathPayment> {
        if ![
            pets::Status::Poison,
            pets::Status::Blind,
            pets::Status::Paralyze,
        ]
        .contains(&status)
        {
            return None;
        }
        let mut payment = self.reserve_breath(
            c,
            m,
            pet,
            receipt,
            BreathKind::Cleanse,
            Target::Friendly(Recipient::Player),
        )?;
        payment.power = status as u16 + 1;
        self.payment = Some(payment);
        Some(payment)
    }
    pub fn start_breath(&mut self, pet: &mut pets::State) -> bool {
        let Some(p) = self.payment else {
            return false;
        };
        if p.started
            || !player_wyvern(*pet)
            || p.generation != pet.generation()
            || p.scene != pet.scene()
            || p.population != pet.population()
        {
            return false;
        }
        if !pet.begin_action(p.action, p.target, p.windup, p.recovery, 0, 0) {
            return false;
        }
        self.payment.as_mut().unwrap().started = true;
        true
    }
    pub fn clear_payment(&mut self) {
        self.payment = None;
    }
    pub fn clear_pet(&mut self) {
        self.generation = 0;
        self.cancel_master();
        self.payment = None;
        self.deep = 0;
    }
    pub fn clear_merit_effects(&mut self) {
        self.deep = 0;
        self.payment = None;
        if self.angon.is_some_and(|a| a.source == Ability::Angon) {
            self.angon = None;
        }
    }
    pub fn apply_angon(&mut self, c: Career, m: Merits, scene: u64, target: Target) -> bool {
        let rank = earned_merits(c, m).angon;
        if rank == 0 || scene == 0 || !hostile_target(target) || self.recast(Ability::Angon) == 0 {
            return false;
        }
        self.apply_defense_down(AngonEffect {
            source: Ability::Angon,
            scene,
            target,
            remaining: (30 + 15 * u32::from(rank - 1)) * 60,
        })
    }
    pub fn apply_jump_break(&mut self, scene: u64, target: Target) -> bool {
        if self.surge == 0
            || self.recast(Ability::Jump) == 0
            || scene == 0
            || !hostile_target(target)
        {
            return false;
        }
        self.apply_defense_down(AngonEffect {
            source: Ability::Jump,
            scene,
            target,
            remaining: self.surge.min(1800),
        })
    }
    fn apply_defense_down(&mut self, effect: AngonEffect) -> bool {
        if self.angon.is_some_and(|a| {
            a.scene == effect.scene && a.target == effect.target && a.remaining >= effect.remaining
        }) {
            return false;
        }
        self.angon = Some(effect);
        true
    }
    pub fn clear_target_effects(&mut self) {
        self.angon = None;
    }
    pub fn angon_defense_percent(self, scene: u64, target: Target) -> u16 {
        if self
            .angon
            .is_some_and(|a| a.scene == scene && a.target == target)
        {
            20
        } else {
            0
        }
    }
    pub fn dragon_intimidation(self, c: Career, dragon: bool) -> u8 {
        if !dragon {
            0
        } else if self.circle > 0 {
            25
        } else {
            dragon_killer(c)
        }
    }
    pub fn healing_eligible(c: Career, target: Recipient, hp: u16, cap: u16) -> bool {
        if hp == 0 || cap == 0 || hp >= cap {
            return false;
        }
        match mode(c) {
            Mode::Offensive => false,
            Mode::Healing => {
                matches!(target, Recipient::Player | Recipient::Companion(_))
                    && u32::from(hp) * 3 <= u32::from(cap)
            }
            Mode::Hybrid => target == Recipient::Player && u32::from(hp) * 4 <= u32::from(cap),
        }
    }
    pub fn clear_surge(&mut self) {
        self.surge_grace = 0;
        self.surge = 0;
        self.surge_hp = 0;
        self.surge_str = 0;
        self.surge_level = 0;
        self.surge_tier = 0;
        if self.angon.is_some_and(|a| a.source == Ability::Jump) {
            self.angon = None;
        }
    }
    pub fn arrive(&mut self) {
        self.cancel_master();
        self.payment = None;
        self.airborne = 0;
        self.angon = None;
        self.circle = 0;
        self.deep = 0;
        self.clear_surge();
    }
    pub fn reconcile(&mut self, c: Career, alive: bool, m: Merits, pet: pets::State) {
        if !alive || native_level(c) == 0 {
            self.circle = 0;
            self.airborne = 0;
            self.angon = None;
        }
        if !alive || c.main() != Some(Job::Dragoon) {
            self.clear_surge();
            self.clear_pet();
        }
        if !player_wyvern(pet) || pet.generation() != self.generation {
            self.clear_pet();
        }
        if earned_merits(c, m).deep_breathing == 0 {
            self.deep = 0;
        }
        if earned_merits(c, m).angon == 0 && self.angon.is_some_and(|a| a.source == Ability::Angon)
        {
            self.angon = None;
        }
        if self.payment.is_some_and(|p| {
            p.started
                && pet.pending().is_none_or(|pending| {
                    pending.action != p.action
                        || pending.generation != p.generation
                        || pending.target != p.target
                })
        }) {
            self.clear_payment();
        }
    }
    pub fn tick(&mut self, c: Career, alive: bool, m: Merits, pet: pets::State) {
        for n in &mut self.clocks {
            *n = n.saturating_sub(1);
        }
        self.circle = self.circle.saturating_sub(1);
        self.deep = self.deep.saturating_sub(1);
        self.airborne = self.airborne.saturating_sub(1);
        self.surge_grace = self.surge_grace.saturating_sub(1);
        let surge_was_active = self.surge > 0;
        self.surge = self.surge.saturating_sub(1);
        if surge_was_active && self.surge == 0 {
            self.clear_surge();
            self.surge_grace = 30;
        }
        if let Some(a) = &mut self.angon {
            a.remaining = a.remaining.saturating_sub(1);
            if a.remaining == 0 {
                self.angon = None;
            }
        }
        self.reconcile(c, alive, m, pet);
    }
    /// The special ability's shorter wait (`crate::ability_wait::rest`).
    pub(crate) fn rest_special(&mut self, less: u32) {
        crate::ability_wait::rest(
            &mut self.clocks[Ability::SpiritSurge.index()],
            SPECIAL_RECAST,
            less,
        );
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        let before = *self;
        for a in Ability::EVERY {
            if a == Ability::SpiritSurge
                || a == Ability::AncientCircle && self.circle > 0
                || a == Ability::DeepBreathing && self.deep > 0
                || a == Ability::SuperJump && self.airborne > 0
            {
                continue;
            }
            crate::ability_wait::cut(&mut self.clocks[a.index()], extra);
        }
        // A recast that proves something else stays as it was.
        if self.validate_record().is_err() {
            *self = before;
        }
    }
    fn validate_record(self) -> Result<(), String> {
        if self.clocks.iter().any(|n| *n > SPECIAL_RECAST)
            || self.circle > 3600
            || self.deep > 10800
            || self.airborne > 180
            || self.consumed_sequence > self.sequence
            || self.deep > 0 && self.generation == 0
            || self.surge_grace > 30
            || self.surge_grace > 0
                && (self.surge > 0
                    || self.shared_special_recast()
                        != SPECIAL_RECAST - 3600 - u32::from(30 - self.surge_grace))
            || self.surge > 3600
            || self.surge_tier > 5
            || self.surge_str > 125
            || self.surge == 0
                && (self.surge_hp != 0
                    || self.surge_str != 0
                    || self.surge_level != 0
                    || self.surge_tier != 0)
            || self.surge > 0
                && (!(1..=crate::post75::MAX_LEVEL).contains(&self.surge_level)
                    || self.surge_str == 0
                    || self.surge_hp != surge_cap(self.surge_level, self.surge_tier)
                    || self.recast(Ability::SpiritSurge) != SPECIAL_RECAST - 3600 + self.surge)
        {
            return Err("Invalid Dragoon clock or Surge provenance".into());
        }
        for a in Ability::EVERY {
            if self.recast(a) > a.definition().recast {
                return Err("Dragoon paid recast exceeds its base".into());
            }
        }
        if self.circle > self.recast(Ability::AncientCircle)
            || self.deep > self.recast(Ability::DeepBreathing)
            || u32::from(self.airborne) > self.recast(Ability::SuperJump)
        {
            return Err("Dragoon effect lacks paid recast".into());
        }
        if let Some(r) = self.master {
            if r.sequence != self.sequence
                || r.sequence == 0
                || r.sequence <= self.consumed_sequence
                || r.generation == 0
                || r.generation != self.generation
                || r.scene == 0
                || r.population == 0
                || !r.action.valid()
            {
                return Err("Invalid master completion receipt".into());
            }
        }
        if let Some(p) = self.payment {
            if p.action != p.kind.action()
                || p.generation == 0
                || p.generation != self.generation
                || p.scene == 0
                || p.population == 0
                || p.paid_tp > 3000
                || p.windup != BREATH_WINDUP
                || p.recovery != BREATH_RECOVERY
                || p.source_hp == 0
                || p.source_hp > 760
                || if p.kind == BreathKind::Cleanse {
                    p.cleanse_status().is_none() || p.deep_reserved
                } else {
                    p.power
                        != (if p.kind == BreathKind::Healing {
                            p.source_hp / 3 + 30
                        } else {
                            p.source_hp / 6 + 15
                        }) * if p.deep_reserved { 2 } else { 1 }
                }
                || p.accuracy_bonus > 25
                || !p.accuracy_bonus.is_multiple_of(5)
                || p.master_sequence != self.consumed_sequence
                || p.master_sequence == 0
                || !valid_target(p.target)
            {
                return Err("Invalid paid breath receipt".into());
            }
        }
        if let Some(a) = self.angon {
            if a.scene == 0
                || !hostile_target(a.target)
                || a.remaining == 0
                || a.remaining > 5400
                || match a.source {
                    Ability::Angon => self.recast(Ability::Angon) == 0,
                    Ability::Jump => {
                        self.surge == 0
                            || self.recast(Ability::Jump) == 0
                            || a.remaining > self.surge
                            || a.remaining > 1800
                    }
                    _ => true,
                }
            {
                return Err("Invalid paid Angon target".into());
            }
        }
        Ok(())
    }
    pub fn validate(
        self,
        c: Career,
        alive: bool,
        m: Merits,
        pet: pets::State,
    ) -> Result<(), String> {
        self.validate_record()?;
        m.validate()?;
        if player_wyvern(pet) && self.generation != pet.generation() {
            return Err("Living wyvern lacks its paid Dragoon receipt".into());
        }
        if self.generation != 0
            && (!alive
                || c.main() != Some(Job::Dragoon)
                || !player_wyvern(pet)
                || pet.generation() != self.generation)
        {
            return Err("Dragoon receipt lost its actual wyvern".into());
        }
        if self.surge_pending_proof() && (!alive || c.main() != Some(Job::Dragoon))
            || self.surge > 0 && pet.kind() == Some(Kind::Wyvern)
        {
            return Err("Spirit Surge retains an invalid role or wyvern".into());
        }
        if self.deep > 0 && earned_merits(c, m).deep_breathing == 0
            || self.angon.is_some_and(|a| a.source == Ability::Angon)
                && earned_merits(c, m).angon == 0
        {
            return Err("Dragoon effect lacks earned merits".into());
        }
        if !alive
            && (self.circle > 0
                || self.airborne > 0
                || self.master.is_some()
                || self.payment.is_some())
            || native_level(c) == 0
                && (self.circle > 0 || self.airborne > 0 || self.angon.is_some())
        {
            return Err("Ineligible actor retains Dragoon effects".into());
        }
        if let Some(r) = self.master {
            if r.scene != pet.scene() || r.population != pet.population() {
                return Err("Master receipt left its source scene".into());
            }
        }
        if let Some(p) = self.payment {
            if p.source_hp > pet.caps().hp
                || p.scene != pet.scene()
                || p.population != pet.population()
                || p.started
                    && pet.pending().is_none_or(|a| {
                        a.action != p.action
                            || a.generation != p.generation
                            || a.scene != p.scene
                            || a.target != p.target
                            || a.paid_tp != 0
                            || a.paid_mp != 0
                            || a.windup != p.windup
                    })
                || !p.started
                    && pet
                        .pending()
                        .is_some_and(|a| (200..220).contains(&a.action))
            {
                return Err("Breath payment differs from actual prepaid pet action".into());
            }
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return b;
        }
        b[..4].copy_from_slice(b"DRG1");
        put32(&mut b, 4, 1);
        put64(&mut b, 8, identity());
        for (i, n) in self.clocks.into_iter().enumerate() {
            put32(&mut b, 16 + i * 4, n);
        }
        put32(&mut b, 56, self.circle);
        put32(&mut b, 60, self.surge);
        put16(&mut b, 64, self.surge_hp);
        put16(&mut b, 66, self.surge_str);
        put32(&mut b, 68, self.deep);
        put16(&mut b, 72, self.airborne);
        b[74] = self.surge_level;
        b[75] = self.surge_tier;
        b[245] = self.surge_grace;
        put32(&mut b, 76, self.generation);
        put32(&mut b, 80, self.sequence);
        put32(&mut b, 84, self.consumed_sequence);
        if let Some(r) = self.master {
            encode_master(r, &mut b[88..152]);
        }
        if let Some(p) = self.payment {
            let b = &mut b[152..216];
            b[0] = p.kind as u8;
            b[1] = u8::from(p.deep_reserved);
            b[50] = u8::from(p.started);
            put16(b, 2, p.action);
            put32(b, 4, p.generation);
            put64(b, 8, p.scene);
            put64(b, 16, p.population);
            encode_target(Some(p.target), &mut b[24..40]);
            put16(b, 40, p.paid_tp);
            put16(b, 42, p.windup);
            put16(b, 44, p.recovery);
            put16(b, 46, p.power);
            put16(b, 48, p.accuracy_bonus);
            put32(b, 52, p.master_sequence);
            put16(b, 56, p.source_hp);
        }
        if let Some(a) = self.angon {
            put64(&mut b, 216, a.scene);
            encode_target(Some(a.target), &mut b[224..240]);
            put32(&mut b, 240, a.remaining);
            b[244] = a.source as u8;
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown DRG1 extent".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"DRG1" || get32(b, 4) != 1 || get64(b, 8) != identity() {
            return Err("Unknown DRG1 source or revision".into());
        }
        let mut s = Self {
            circle: get32(b, 56),
            surge: get32(b, 60),
            surge_hp: get16(b, 64),
            surge_str: get16(b, 66),
            deep: get32(b, 68),
            airborne: get16(b, 72),
            surge_level: b[74],
            surge_tier: b[75],
            surge_grace: b[245],
            generation: get32(b, 76),
            sequence: get32(b, 80),
            consumed_sequence: get32(b, 84),
            ..Self::default()
        };
        for (i, n) in s.clocks.iter_mut().enumerate() {
            *n = get32(b, 16 + i * 4);
        }
        if b[88] != 0 {
            s.master = Some(decode_master(&b[88..152])?);
        }
        if b[152] != 0 {
            let b = &b[152..216];
            s.payment = Some(BreathPayment {
                kind: BreathKind::decode(b[0])?,
                deep_reserved: b[1] == 1,
                started: b[50] == 1,
                action: get16(b, 2),
                generation: get32(b, 4),
                scene: get64(b, 8),
                population: get64(b, 16),
                target: decode_target(&b[24..40])?.ok_or("Breath lacks target")?,
                paid_tp: get16(b, 40),
                windup: get16(b, 42),
                recovery: get16(b, 44),
                power: get16(b, 46),
                accuracy_bonus: get16(b, 48),
                master_sequence: get32(b, 52),
                source_hp: get16(b, 56),
            });
        }
        if get64(b, 216) != 0 {
            s.angon = Some(AngonEffect {
                source: Ability::decode(b[244])?,
                scene: get64(b, 216),
                target: decode_target(&b[224..240])?.ok_or("Angon lacks target")?,
                remaining: get32(b, 240),
            });
        }
        s.validate_record()?;
        if s.encode() != b {
            return Err("Noncanonical DRG1 padding or flags".into());
        }
        Ok(s)
    }
}
fn player_wyvern(p: pets::State) -> bool {
    p.alive()
        && p.owner() == Some(Owner::Player)
        && p.kind() == Some(Kind::Wyvern)
        && p.profile_reference().is_some_and(|r| r.id == 3)
}
fn surge_cap(level: u8, tier: u8) -> u16 {
    ((90 + 7 * u32::from(level.saturating_sub(1))) * (100 + 5 * u32::from(tier)) / 100 / 5) as u16
}
fn hostile_target(t: Target) -> bool {
    matches!(t,Target::Enemy(n)if n!=0)
        || matches!(t,Target::Friendly(Recipient::HostilePet{owner,generation})if owner!=0&&generation!=0)
}
fn valid_target(t: Target) -> bool {
    match t {
        Target::Enemy(n) => n != 0,
        Target::Friendly(Recipient::Player | Recipient::Companion(_)) => true,
        Target::Friendly(Recipient::PlayerPet { generation }) => generation != 0,
        Target::Friendly(Recipient::HostilePet { owner, generation }) => {
            owner != 0 && generation != 0
        }
    }
}
fn encode_target(t: Option<Target>, b: &mut [u8]) {
    let Some(t) = t else {
        return;
    };
    match t {
        Target::Enemy(n) => {
            b[0] = 1;
            put32(b, 4, n);
        }
        Target::Friendly(r) => match r {
            Recipient::Player => b[0] = 2,
            Recipient::Companion(m) => {
                b[0] = 3;
                b[1] = m as u8;
            }
            Recipient::PlayerPet { generation } => {
                b[0] = 4;
                put32(b, 8, generation);
            }
            Recipient::HostilePet { owner, generation } => {
                b[0] = 5;
                put32(b, 4, owner);
                put32(b, 8, generation);
            }
        },
    }
}
fn decode_target(b: &[u8]) -> Result<Option<Target>, String> {
    Ok(match b[0] {
        0 => None,
        1 => Some(Target::Enemy(get32(b, 4))),
        2 => Some(Target::Friendly(Recipient::Player)),
        3 => Some(Target::Friendly(Recipient::Companion(
            crate::party::Member::ALL
                .into_iter()
                .find(|m| *m as u8 == b[1])
                .ok_or("Unknown breath companion")?,
        ))),
        4 => Some(Target::Friendly(Recipient::PlayerPet {
            generation: get32(b, 8),
        })),
        5 => Some(Target::Friendly(Recipient::HostilePet {
            owner: get32(b, 4),
            generation: get32(b, 8),
        })),
        _ => return Err("Unknown Dragoon target".into()),
    })
}
fn encode_master(r: MasterReceipt, b: &mut [u8]) {
    match r.action {
        MasterAction::WeaponSkill {
            id,
            paid_tp,
            effective_tp,
            ..
        } => {
            b[0] = 1;
            put16(b, 2, id.id());
            put16(b, 12, paid_tp);
            put16(b, 14, effective_tp);
        }
        MasterAction::Spell { spell, .. } => {
            b[0] = 2;
            put16(b, 2, spell as u16);
        }
        MasterAction::DarkSpell { spell, .. } => {
            b[0] = 3;
            put16(b, 2, spell as u16);
        }
        MasterAction::PrototypeSpell { spell, .. } => {
            b[0] = 4;
            put16(b, 2, spell as u16);
        }
    }
    put32(b, 4, r.sequence);
    put32(b, 8, r.generation);
    put64(b, 16, r.scene);
    put64(b, 24, r.population);
    encode_target(r.action.target(), &mut b[32..48]);
}
fn decode_master(b: &[u8]) -> Result<MasterReceipt, String> {
    let target = decode_target(&b[32..48])?;
    let id = get16(b, 2);
    let action = match b[0] {
        1 => MasterAction::WeaponSkill {
            id: crate::weapon_skills::Id::from_id(id)?,
            target: target.ok_or("Master WS lacks target")?,
            paid_tp: get16(b, 12),
            effective_tp: get16(b, 14),
        },
        2 => MasterAction::Spell {
            spell: crate::spellbook::Spell::decode(id)?,
            original_target: target,
        },
        3 => MasterAction::DarkSpell {
            spell: crate::dark_magic::Spell::decode(
                u8::try_from(id).map_err(|_| "Invalid dark spell ID")?,
            )?,
            original_target: target,
        },
        4 => MasterAction::PrototypeSpell {
            spell: match id {
                0 => crate::magic::Spell::Restore,
                1 => crate::magic::Spell::Spark,
                100 => crate::magic::Spell::Mend,
                101 => crate::magic::Spell::Ember,
                _ => return Err("Unknown prototype spell".into()),
            },
            original_target: target,
        },
        _ => return Err("Unknown master action channel".into()),
    };
    Ok(MasterReceipt {
        action,
        sequence: get32(b, 4),
        generation: get32(b, 8),
        scene: get64(b, 16),
        population: get64(b, 24),
    })
}
fn put16(b: &mut [u8], i: usize, n: u16) {
    b[i..i + 2].copy_from_slice(&n.to_le_bytes());
}
fn put32(b: &mut [u8], i: usize, n: u32) {
    b[i..i + 4].copy_from_slice(&n.to_le_bytes());
}
fn put64(b: &mut [u8], i: usize, n: u64) {
    b[i..i + 8].copy_from_slice(&n.to_le_bytes());
}
fn get16(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes(b[i..i + 2].try_into().unwrap())
}
fn get32(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn get64(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Levels 76-99: the retail tiers continue the families (75 holds).
    #[test]
    fn trait_tiers_continue_above_seventy_five() {
        let drg = |l| post75_traits::career_at(crate::jobs::Job::Dragoon, l);
        let atk = |l| attack_bonus(drg(l));
        assert_eq!([atk(75), atk(90), atk(91)], [10, 10, 22]);
        let acc = |l| accuracy_bonus(drg(l));
        assert_eq!([acc(75), acc(76)], [22, 35]);
        assert_eq!([dragon_killer(drg(85)), dragon_killer(drg(86))], [10, 12]);
    }
    fn career(level: u8) -> Career {
        let mut c =
            Career::start_campaign_encounters(Job::Dragoon, crate::campaign::Campaign::SanDoria)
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
    fn context(pet: pets::State) -> UseContext {
        UseContext {
            scene: 10,
            population: 20,
            pet,
            player_hp: 500,
            player_max_hp: 500,
            pet_strength: 80,
            ..UseContext::default()
        }
    }
    fn called() -> (Career, State, pets::State) {
        let c = career(75);
        let mut s = State::default();
        let out = s
            .begin(
                c,
                Ability::CallWyvern,
                context(pets::State::default()),
                Merits::default(),
            )
            .unwrap();
        assert_eq!(out.tp_grant, 0);
        let mut pet = pets::State::default();
        pet.admit(pets::Admission::called(Owner::Player, 3, 75, 10, 20).unwrap())
            .unwrap();
        pet.place(10, 20, glam::Vec3::ZERO, 0.);
        assert!(s.bind_wyvern(pet));
        (c, s, pet)
    }
    fn ws() -> MasterAction {
        MasterAction::WeaponSkill {
            id: crate::weapon_skills::Id::DoubleThrust,
            target: Target::Enemy(17),
            paid_tp: 1000,
            effective_tp: 1700,
        }
    }
    #[test]
    fn dragoon_sources_cover_every_mode_and_old_recasts_with_authored_traits() {
        validate_definition().unwrap();
        crate::dragoon_rewards::validate_definition().unwrap();
        pets::validate_definition().unwrap();
        assert_eq!(
            Job::ROSTER
                .into_iter()
                .map(|j| mode_for_support(Some(j)))
                .collect::<Vec<_>>()
                .len(),
            22
        );
        assert_eq!(mode_for_support(Some(Job::Geomancer)), Mode::Healing);
        assert_eq!(mode_for_support(Some(Job::RuneFencer)), Mode::Hybrid);
        assert_eq!(mode_for_support(None), Mode::Offensive);
        assert_eq!(mode_for_support(Some(Job::Dancer)), Mode::Offensive);
        assert_eq!(mode_for_support(Some(Job::Scholar)), Mode::Healing);
        assert_eq!(mode_for_support(Some(Job::Ninja)), Mode::Hybrid);
        let c = career(75);
        let m = Merits {
            ancient_circle: 5,
            jump: 5,
            high_jump: 5,
            super_jump: 5,
            spirit_link: 5,
            ..Merits::default()
        };
        assert!(m.validate().is_err());
        for (a, n) in [
            (Ability::Jump, 4500),
            (Ability::HighJump, 9000),
            (Ability::SuperJump, 9000),
            (Ability::AncientCircle, 30000),
            (Ability::SpiritLink, 9000),
        ] {
            let mut earned = Merits::default();
            match a {
                Ability::AncientCircle => earned.ancient_circle = 5,
                Ability::Jump => earned.jump = 5,
                Ability::HighJump => earned.high_jump = 5,
                Ability::SuperJump => earned.super_jump = 5,
                Ability::SpiritLink => earned.spirit_link = 5,
                _ => unreachable!(),
            }
            earned.validate().unwrap();
            assert_eq!(recast(c, a, earned), n);
        }
        assert_eq!(
            (
                attack_bonus(career(9)),
                attack_bonus(career(10)),
                accuracy_bonus(career(30)),
                dragon_killer(career(25))
            ),
            (0, 10, 10, 10)
        );
    }
    #[test]
    fn dragoon_call_refusal_is_atomic_and_codec_grants_neither_actor_nor_resources() {
        let (c, s, pet) = called();
        let mut attempted = s;
        let before = attempted;
        assert!(attempted
            .begin(c, Ability::CallWyvern, context(pet), Merits::default())
            .is_err());
        assert_eq!(attempted, before);
        assert_eq!(s.recast(Ability::CallWyvern), 72000);
        assert_eq!(pet.tp(), 0);
        s.validate(c, true, Merits::default(), pet).unwrap();
        assert_eq!(State::default().encode(), [0; RECORD_SIZE]);
        assert_eq!(State::decode(&[0; RECORD_SIZE]).unwrap(), State::default());
        assert_eq!(State::decode(&s.encode()).unwrap(), s);
        assert!(State::default()
            .validate(c, true, Merits::default(), pet)
            .is_err());
        let bytes = s.encode();
        for i in [4, 8, 74, 75, 88, 151, 152, 215, 244, 255] {
            let mut bad = bytes;
            bad[i] ^= 0x80;
            assert!(State::decode(&bad).is_err(), "accepted DRG corruption{i}");
        }
    }
    #[test]
    fn dragoon_full_hp_dismiss_uses_growth_cap_before_retirement_and_never_fakes_a_refill() {
        let (c, mut s, mut pet) = called();
        let original = s;
        let hp = pet.hp();
        assert_eq!(pet.award_wyvern_xp(200), 200);
        assert_eq!(pet.hp(), hp);
        assert!(pet.hp() < pet.caps().hp);
        let out = s
            .begin(c, Ability::Dismiss, context(pet), Merits::default())
            .unwrap();
        assert!(!out.full_hp_dismiss);
        assert_eq!(s.recast(Ability::CallWyvern), 72000);
        let mut full = original;
        pet.heal(u16::MAX);
        let out = full
            .begin(c, Ability::Dismiss, context(pet), Merits::default())
            .unwrap();
        assert!(out.full_hp_dismiss);
        assert_eq!(full.recast(Ability::CallWyvern), 0);
        assert_eq!(pet.hp(), pet.caps().hp);
        pet.retire();
        assert_eq!(pet.hp(), 0);
        assert_eq!(pet.wyvern_xp(), 0);
    }
    #[test]
    fn dragoon_link_pays_actual_hp_only_and_empathy_full_hp_has_no_healing_or_tp_gift() {
        let (c, mut s, mut pet) = called();
        let m = Merits {
            empathy: 2,
            ..Merits::default()
        };
        pet.grant_tp(1500);
        pet.receive_damage(121);
        let out = s.begin(c, Ability::SpiritLink, context(pet), m).unwrap();
        assert_eq!(
            (out.hp_cost, out.pet_heal, out.tp_grant, out.empathy_limit),
            (61, 121, 0, 2)
        );
        assert_eq!(pet.tp(), 1500);
        assert_eq!(pet.heal(out.pet_heal), 121);
        let mut ready = State {
            clocks: [0; 10],
            ..s
        };
        let mut ctx = context(pet);
        ctx.empathy_available = true;
        let out = ready.begin(c, Ability::SpiritLink, ctx, m).unwrap();
        assert_eq!((out.hp_cost, out.pet_heal, out.tp_grant), (0, 0, 0));
        let mut no_copy = State {
            clocks: [0; 10],
            ..s
        };
        let before = no_copy;
        assert!(no_copy
            .begin(c, Ability::SpiritLink, context(pet), m)
            .is_err());
        assert_eq!(no_copy, before);
    }
    #[test]
    fn dragoon_surge_preserves_actual_consumed_resources_and_fixed_clock_provenance() {
        let (c, mut s, mut pet) = called();
        pet.award_wyvern_xp(1000);
        pet.heal(u16::MAX);
        pet.receive_damage(70);
        pet.grant_tp(1789);
        let mut ctx = context(pet);
        ctx.target = Some(Target::Enemy(17));
        s.begin(c, Ability::Jump, ctx, Merits::default()).unwrap();
        assert!(s.recast(Ability::Jump) > 0);
        let out = s
            .begin(c, Ability::SpiritSurge, ctx, Merits::default())
            .unwrap();
        assert_eq!(
            (
                s.surge_hp_bonus(),
                s.surge_strength_bonus(),
                s.surge_haste_percent()
            ),
            (152, 20, 25)
        );
        assert_eq!(out.hp_heal, 152);
        assert_eq!(out.tp_grant, 1789);
        assert_eq!(s.recast(Ability::Jump), 0);
        assert_eq!(pet.hp(), 690);
        pet.retire();
        s.validate(c, true, Merits::default(), pet).unwrap();
        let mut continued = State::decode(&s.encode()).unwrap();
        s.tick(c, true, Merits::default(), pet);
        continued.tick(c, true, Merits::default(), pet);
        assert_eq!(s, continued);
        let mut forged = s.encode();
        put32(&mut forged, 60, 3600);
        assert!(State::decode(&forged).is_err());
        let paid = s.shared_special_recast();
        s.arrive();
        assert_eq!(s.surge_hp_bonus(), 0);
        assert_eq!(s.shared_special_recast(), paid);
    }
    #[test]
    fn dragoon_queued_breath_pays_once_survives_continue_and_waits_for_real_melee_recovery() {
        let (c, mut s, mut pet) = called();
        let m = Merits {
            deep_breathing: 1,
            strafe: 5,
            ..Merits::default()
        };
        s.begin(c, Ability::DeepBreathing, context(pet), m).unwrap();
        pet.grant_tp(2134);
        assert!(pet.begin_action(1, Target::Enemy(17), 2, 4, 0, 0));
        let receipt = s.capture_master(pet, ws()).unwrap();
        assert_eq!(s.complete_master(pet), Some(receipt));
        let p = s
            .reserve_breath(
                c,
                m,
                &mut pet,
                receipt,
                BreathKind::Flame,
                Target::Enemy(17),
            )
            .unwrap();
        assert_eq!(
            (p.paid_tp, pet.tp(), p.deep_reserved, p.accuracy_bonus),
            (2134, 0, true, 25)
        );
        assert_eq!(p.power, (608 / 6 + 15) * 2);
        assert!(!s.start_breath(&mut pet));
        s.validate(c, true, m, pet).unwrap();
        let mut restored = State::decode(&s.encode()).unwrap();
        let mut saved_pet = pets::State::decode(&pet.encode()).unwrap();
        for _ in 0..4 {
            pet.tick();
            saved_pet.tick();
        }
        assert_eq!(pet.take_ready_action(), saved_pet.take_ready_action());
        assert!(s.start_breath(&mut pet));
        assert!(restored.start_breath(&mut saved_pet));
        assert_eq!((s, pet), (restored, saved_pet));
        assert_eq!(pet.pending().unwrap().paid_tp, 0);
        s.validate(c, true, m, pet).unwrap();
        assert!(!s.start_breath(&mut pet));
        assert_eq!(pet.tp(), 0);
        let before = (s, pet);
        assert!(s
            .reserve_breath(
                c,
                m,
                &mut pet,
                receipt,
                BreathKind::Flame,
                Target::Enemy(17)
            )
            .is_none());
        assert_eq!((s, pet), before);
        let mut forged = s.encode();
        put16(&mut forged, 152 + 46, p.power + 1);
        assert!(State::decode(&forged).is_err());
        pet.cancel_action();
        s.clear_payment();
        assert!(s
            .reserve_breath(
                c,
                m,
                &mut pet,
                receipt,
                BreathKind::Flame,
                Target::Enemy(17)
            )
            .is_none());
        assert_eq!(pet.tp(), 0);
        assert_eq!(s.deep_breathing_remaining(), 0);
        assert!(s.recast(Ability::DeepBreathing) > 0);
    }
    #[test]
    fn dragoon_cancelled_master_and_stale_generation_never_reserve_tp_or_deep() {
        let (c, mut s, mut pet) = called();
        pet.grant_tp(1300);
        let receipt = s.capture_master(pet, ws()).unwrap();
        s.cancel_master();
        assert!(s.complete_master(pet).is_none());
        assert!(s
            .reserve_breath(
                c,
                Merits::default(),
                &mut pet,
                receipt,
                BreathKind::Flame,
                Target::Enemy(17)
            )
            .is_none());
        assert_eq!(pet.tp(), 1300);
        let receipt = s.capture_master(pet, ws()).unwrap();
        pet.retire();
        pet.admit(pets::Admission::called(Owner::Player, 3, 75, 10, 20).unwrap())
            .unwrap();
        pet.place(10, 20, glam::Vec3::ZERO, 0.);
        assert_ne!(pet.generation(), receipt.generation);
        assert!(s.complete_master(pet).is_none());
        assert_eq!(pet.tp(), 0);
    }
    #[test]
    fn dragoon_travel_and_merit_reset_preserve_paid_clocks_and_remove_only_scoped_effects() {
        let (c, mut s, pet) = called();
        let m = Merits {
            deep_breathing: 1,
            angon: 1,
            ..Merits::default()
        };
        s.begin(c, Ability::AncientCircle, context(pet), m).unwrap();
        s.begin(c, Ability::DeepBreathing, context(pet), m).unwrap();
        let mut ctx = context(pet);
        ctx.angon_equipped = true;
        ctx.target = Some(Target::Enemy(17));
        s.begin(c, Ability::Angon, ctx, m).unwrap();
        assert!(s.apply_angon(c, m, 10, Target::Enemy(17)));
        let paid = s.clocks;
        s.clear_merit_effects();
        assert_eq!(s.circle_remaining(), 3600);
        assert_eq!(s.deep_breathing_remaining(), 0);
        assert!(s.angon().is_none());
        assert_eq!(s.clocks, paid);
        s.arrive();
        assert_eq!(s.circle_remaining(), 0);
        assert_eq!(s.clocks, paid);
    }
    #[test]
    fn dragoon_surge_jump_defense_source_is_distinct_from_earned_angon_and_has_exact_codec() {
        let (c, mut s, mut pet) = called();
        assert!(!s.apply_jump_break(10, Target::Enemy(17)));
        s.begin(c, Ability::SpiritSurge, context(pet), Merits::default())
            .unwrap();
        pet.retire();
        let mut ctx = context(pet);
        ctx.target = Some(Target::Enemy(17));
        s.begin(c, Ability::Jump, ctx, Merits::default()).unwrap();
        assert!(s.apply_jump_break(10, Target::Enemy(17)));
        assert_eq!(s.angon().unwrap().source, Ability::Jump);
        assert_eq!(s.angon().unwrap().remaining, 1800);
        assert_eq!(s.angon_defense_percent(10, Target::Enemy(17)), 20);
        s.clear_merit_effects();
        assert!(s.angon().is_some());
        s.validate(c, true, Merits::default(), pet).unwrap();
        let good = s.encode();
        assert_eq!(State::decode(&good).unwrap(), s);
        let mut forged = good;
        forged[244] = Ability::HighJump as u8;
        assert!(State::decode(&forged).is_err());
        s.clear_surge();
        assert!(s.angon().is_none());
        assert_eq!(s.recast(Ability::Jump), 5400);
    }
    #[test]
    fn dragoon_surge_grace_has_exact_paid_expiry_clock_and_never_survives_forced_clear() {
        let (c, mut s, mut pet) = called();
        s.begin(c, Ability::SpiritSurge, context(pet), Merits::default())
            .unwrap();
        pet.retire();
        for _ in 0..3600 {
            s.tick(c, true, Merits::default(), pet);
        }
        assert_eq!(
            (
                s.surge_remaining(),
                s.surge_grace(),
                s.shared_special_recast()
            ),
            (0, 30, SPECIAL_RECAST - 3600)
        );
        let good = s.encode();
        assert_eq!(good[245], 30);
        assert_eq!(State::decode(&good).unwrap(), s);
        for (at, n) in [(245, 31), (16, 1)] {
            let mut forged = good;
            forged[at] = n;
            assert!(State::decode(&forged).is_err());
        }
        let mut old = s;
        old.surge_grace = 0;
        let mut forged = old.encode();
        put32(&mut forged, 16, 100);
        forged[245] = 30;
        assert!(State::decode(&forged).is_err());
        let paid = s.shared_special_recast();
        s.arrive();
        assert!(!s.surge_pending_proof());
        assert_eq!(s.shared_special_recast(), paid);
        let mut dead = State::decode(&good).unwrap();
        dead.reconcile(c, false, Merits::default(), pet);
        assert!(!dead.surge_pending_proof());
    }
}
