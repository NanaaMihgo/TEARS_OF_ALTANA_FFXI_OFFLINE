//! Independently authored six-job Maat controller. World adapters supply actual
//! HP, control, sight and range; only accepted unpaused ticks advance this state.
//! Reuses player spell definitions and original special-ability timers/effects.
//! Half-HP thresholds, rotation and think policy are offline approximations.
use crate::{
    jobs::Job,
    special_abilities::{Ability, Actor},
    spellbook::Spell,
};
pub const SOURCE: &str = include_str!("../content/campaign/maat.txt");
pub const RECORD_SIZE: usize = 160;
const AFTERCAST: u16 = crate::special_abilities::AFTERCAST;
const SPELLS: [Spell; 19] = [
    Spell::CureIV,
    Spell::FireIII,
    Spell::BlizzardIII,
    Spell::ThunderIII,
    Spell::AeroIII,
    Spell::StoneIII,
    Spell::WaterIII,
    Spell::ProtectIV,
    Spell::ShellIV,
    Spell::Sleep,
    Spell::Banish,
    Spell::BanishII,
    Spell::BanishIII,
    Spell::Holy,
    Spell::Repose,
    Spell::Aspir,
    Spell::Drain,
    Spell::SleepII,
    Spell::FireII,
];
const WHM: [Spell; 5] = [
    Spell::Banish,
    Spell::BanishII,
    Spell::BanishIII,
    Spell::Holy,
    Spell::Repose,
];
const BLM: [Spell; 6] = [
    Spell::Aspir,
    Spell::FireIII,
    Spell::BlizzardIII,
    Spell::ThunderIII,
    Spell::SleepII,
    Spell::Drain,
];
const DRK: [Spell; 3] = [Spell::Drain, Spell::Aspir, Spell::FireII];
const RDM: [Spell; 4] = [
    Spell::Aspir,
    Spell::AeroIII,
    Spell::StoneIII,
    Spell::WaterIII,
];
pub fn identity() -> u64 {
    policy_base_identity(SOURCE, crate::control_magic::identity())
        ^ crate::additional_magic::identity()
}
fn paladin_identity() -> u64 {
    identity() ^ crate::limit_break::stars::paladin_identity()
}
fn dark_knight_identity() -> u64 {
    identity() ^ crate::limit_break::stars::dark_knight_identity()
}
const INVINCIBLE_DURATION: u16 = 30 * 60;
const BLOOD_WEAPON_DURATION: u16 = 30 * 60;
fn bard_identity() -> u64 {
    identity() ^ crate::limit_break::stars::bard_identity()
}
fn ninja_identity() -> u64 {
    identity() ^ crate::limit_break::stars::ninja_identity()
}
fn blue_identity() -> u64 {
    identity() ^ crate::limit_break::stars::blue_identity()
}
fn corsair_identity() -> u64 {
    identity() ^ crate::limit_break::stars::corsair_identity()
}
fn dancer_identity() -> u64 {
    identity() ^ crate::limit_break::stars::dancer_identity()
}
fn scholar_identity() -> u64 {
    identity() ^ crate::limit_break::stars::scholar_identity()
}
fn summoner_identity() -> u64 {
    identity() ^ crate::limit_break::stars::summoner_identity()
}
fn dragoon_identity() -> u64 {
    identity() ^ crate::limit_break::stars::dragoon_identity()
}
fn beastmaster_identity() -> u64 {
    identity() ^ crate::limit_break::stars::beastmaster_identity()
}
fn samurai_identity() -> u64 {
    identity() ^ crate::limit_break::stars::samurai_identity()
}
pub const SAMURAI_AIM: u16 = 45;
pub const SAMURAI_CYCLE: u16 = 180;
pub fn samurai_strike_damage(strike: u8) -> u16 {
    match strike {
        1 => 160,
        2 => 180,
        3 => 210,
        _ => 0,
    }
}
fn ranger_identity() -> u64 {
    identity() ^ crate::limit_break::stars::ranger_identity()
}
pub const RANGER_QUIVER: u8 = 24;
pub const RANGER_AIM: u16 = 60;
pub const RANGER_SHOT_CYCLE: u16 = 180;
pub fn ranger_shot_damage(eagle_eye: bool) -> u16 {
    if eagle_eye {
        320
    } else {
        80
    }
}

fn policy_base_identity(source: &str, control_identity: u64) -> u64 {
    crate::area::fingerprint(source.as_bytes())
        ^ crate::campaign_magic::identity()
        ^ crate::support_magic::identity()
        ^ control_identity
        ^ crate::special_abilities::identity()
        ^ crate::limit_break::stars::identity()
        ^ crate::limit_break::stars::world::identity()
}
fn source_before_repose() -> String {
    source_before_aspir().replace(
        " Banish Banish_II Banish_III Holy Repose",
        " Banish Banish_II Banish_III Holy",
    )
    .replace(
        "policy melee-signatures telegraph-next-complete-round repeat480 WAR-heavy160 MNK-flurry130 THF-piercing145\n",
        "",
    )
}
fn source_before_aspir() -> String {
    source_before_blm_aspir().replace(
        "Aspir Aero_III Stone_III Water_III",
        "Aero_III Stone_III Water_III",
    )
}
fn source_before_blm_aspir() -> String {
    SOURCE
        .replace("Manafont Aspir Fire_III", "Manafont Fire_III")
        .replace(" Sleep_II Drain", " Sleep")
}
fn rdm_aspir_identity() -> u64 {
    policy_base_identity(&source_before_blm_aspir(), crate::control_magic::identity())
        ^ crate::additional_magic::identity()
}
fn blm_aspir_identity() -> u64 {
    let source = SOURCE.replace(" Sleep_II Drain", " Sleep");
    policy_base_identity(&source, crate::control_magic::identity())
        ^ crate::additional_magic::identity()
}
fn blm_drain_identity() -> u64 {
    let source = SOURCE.replace(" Sleep_II Drain", " Sleep Drain");
    policy_base_identity(&source, crate::control_magic::identity())
        ^ crate::additional_magic::identity()
}
fn holy_policy_identity() -> u64 {
    policy_base_identity(
        &source_before_repose(),
        crate::control_magic::previous_identity(),
    ) ^ crate::additional_magic::identity()
}
fn pre_holy_policy_identity() -> u64 {
    let source = source_before_repose().replace(
        " Banish Banish_II Banish_III Holy",
        " Banish Banish_II Banish_III",
    );
    policy_base_identity(&source, crate::control_magic::previous_identity())
        ^ crate::additional_magic::identity()
}
fn previous_identity() -> u64 {
    crate::area::fingerprint(source_before_aspir().as_bytes())
        ^ crate::campaign_magic::identity()
        ^ crate::support_magic::identity()
        ^ crate::control_magic::identity()
        ^ crate::special_abilities::identity()
        ^ crate::limit_break::stars::identity()
        ^ crate::limit_break::stars::world::identity()
}
fn pre_signature_identity() -> u64 {
    let source = source_before_aspir().replace(
        "policy melee-signatures telegraph-next-complete-round repeat480 WAR-heavy160 MNK-flurry130 THF-piercing145\n",
        "",
    );
    crate::area::fingerprint(source.as_bytes())
        ^ crate::campaign_magic::identity()
        ^ crate::support_magic::identity()
        ^ crate::control_magic::identity()
        ^ crate::special_abilities::identity()
        ^ crate::limit_break::stars::identity()
        ^ crate::limit_break::stars::world::identity()
        ^ crate::additional_magic::identity()
}
fn legacy_identity() -> u64 {
    let source = source_before_repose().replace(
        " Banish Banish_II Banish_III Holy",
        " Banish Banish_II Banish_III",
    );
    policy_base_identity(&source, crate::control_magic::legacy_identity())
}
pub fn validate_definition() -> Result<(), String> {
    let expected = [
        "FFXI_MAAT 1",
        "policy host60 paid-spell-start no-refund retain-prior-recasts shared-aftercast180 pause-freeze solo one-special-per-attempt",
        "policy special-half-hp casting-range20 melee-floor30 damage-interrupt-except-manafont",
        "policy melee-signatures telegraph-next-complete-round repeat480 WAR-heavy160 MNK-flurry130 THF-piercing145",
        "trial WAR Mighty_Strikes melee",
        "trial MNK Hundred_Fists melee",
        "trial WHM Benediction Cure_IV Protect_IV Shell_IV Banish Banish_II Banish_III Holy Repose",
        "trial BLM Manafont Aspir Fire_III Blizzard_III Thunder_III Sleep_II Drain",
        "trial RDM Chainspell Cure_IV Protect_IV Shell_IV Aspir Aero_III Stone_III Water_III",
        "trial THF Perfect_Dodge melee",
    ];
    if !SOURCE
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .eq(expected)
    {
        return Err("Unknown Maat policy; preserve save".into());
    }
    for s in SPELLS {
        let d = s.definition();
        if d.casting_ticks == 0 || d.mp == 0 {
            return Err("Missing Maat spell timing".into());
        }
    }
    Ok(())
}
fn index(s: Spell) -> usize {
    SPELLS.iter().position(|a| *a == s).expect("Maat spell")
}
fn permits(job: Job, s: Spell) -> bool {
    match job {
        Job::WhiteMage => {
            matches!(s, Spell::CureIV | Spell::ProtectIV | Spell::ShellIV) || WHM.contains(&s)
        }
        Job::BlackMage => BLM.contains(&s) || s == Spell::Sleep,
        Job::RedMage => {
            RDM.contains(&s) || matches!(s, Spell::CureIV | Spell::ProtectIV | Spell::ShellIV)
        }
        Job::DarkKnight => DRK.contains(&s),
        Job::Paladin => matches!(
            s,
            Spell::CureIV | Spell::ProtectIV | Spell::ShellIV | Spell::Holy
        ),
        _ => false,
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cast {
    pub spell: Spell,
    pub remaining: u16,
    pub quick: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Technique {
    WarriorHeavy = 1,
    MonkFlurry = 2,
    ThiefPiercing = 3,
}
impl Technique {
    fn for_job(job: Job) -> Option<Self> {
        match job {
            Job::Warrior => Some(Self::WarriorHeavy),
            Job::Monk => Some(Self::MonkFlurry),
            Job::Thief => Some(Self::ThiefPiercing),
            _ => None,
        }
    }
    fn job(self) -> Job {
        match self {
            Self::WarriorHeavy => Job::Warrior,
            Self::MonkFlurry => Job::Monk,
            Self::ThiefPiercing => Job::Thief,
        }
    }
    fn damage_percent(self) -> u16 {
        match self {
            Self::WarriorHeavy => 160,
            Self::MonkFlurry => 130,
            Self::ThiefPiercing => 145,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::WarriorHeavy => "Heavy Swing",
            Self::MonkFlurry => "Hand Flurry",
            Self::ThiefPiercing => "Piercing Strike",
        }
    }
    fn decode(v: u8) -> Result<Option<Self>, String> {
        match v {
            0 => Ok(None),
            1 => Ok(Some(Self::WarriorHeavy)),
            2 => Ok(Some(Self::MonkFlurry)),
            3 => Ok(Some(Self::ThiefPiercing)),
            _ => Err("Invalid saved Maat technique".into()),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Duel {
    enabled: bool,
    job: Option<Job>,
    attempt: u32,
    special: Actor,
    mp: u16,
    think: u16,
    cast: Option<Cast>,
    recasts: [u16; 19],
    buffs: [u32; 2],
    aftercast: u16,
    next: u8,
    hp: u16,
    sleep: u16,
    technique: Option<Technique>,
    paladin_special_used: bool,
    invincible: u16,
    dark_knight_special_used: bool,
    blood_weapon: u16,
    ranger_quiver: u8,
    ranger_aim_kind: u8,
    ranger_aim: u16,
    ranger_special_used: bool,
    samurai_special_used: bool,
    samurai_tp: u16,
    samurai_strike: u8,
    samurai_aim: u16,
    samurai_paid: u8,
    beastmaster_pet_generation: u32,
    beastmaster_familiar_used: bool,
    beastmaster_pet_defeated: bool,
    beastmaster_familiar_remaining: u32,
    dragoon_pet_generation: u32,
    dragoon_pet_defeated: bool,
    dragoon_surge_used: bool,
    dragoon_surge_remaining: u16,
    dragoon_jump: u16,
    dragoon_high_jump: u16,
    dragoon_super_jump: u16,
    dragoon_airborne: u16,
    dragoon_surge_strength: u16,
    summoner_pet_generation: u32,
    summoner_pet_defeated: bool,
    summoner_flow_used: bool,
    summoner_flow_remaining: u16,
    summoner_rage: u16,
    summoner_ward: u16,
    summoner_pact: u16,
    summoner_pact_mp: u16,
    ninja_shadows: u8,
    ninja_mijin_used: bool,
    ninja_utsusemi_recast: u16,
    blue_azure_used: bool,
    blue_azure: u16,
    corsair_wild_card_used: bool,
    dancer_trance_used: bool,
    scholar_tabula_used: bool,
}
/// Authored Blue Mage Maat: a 30 s Azure Lore window doubling its strikes.
pub const BLUE_AZURE_WINDOW: u16 = 30 * 60;
/// Authored Ninja Maat: three shadows, a 30 s Utsusemi recast.
pub const NINJA_SHADOWS: u8 = 3;
pub const NINJA_UTSUSEMI_RECAST: u16 = 30 * 60;
#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub job: Job,
    pub attempt: u32,
    pub engaged: bool,
    pub running: bool,
    pub hp: u16,
    pub max_hp: u16,
    pub asleep: bool,
    pub silenced: bool,
    pub stunned: bool,
    pub in_range: bool,
    pub player_asleep: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Special(Ability),
    Technique(Technique),
    Cast(Spell),
    Interrupted(Spell),
    Impact(Spell),
    Invincible,
    BloodWeapon,
    RangedAim {
        eagle_eye: bool,
    },
    RangedShot {
        eagle_eye: bool,
    },
    RangedInterrupted {
        eagle_eye: bool,
    },
    MeikyoShisui,
    Familiar,
    SpiritSurge,
    /// A request, not a paid pact. The adapter must validate the exact avatar
    /// and call begin_summoner_pact before admitting its independent action.
    SummonerPact {
        ward: bool,
        astral_flow: bool,
    },
    AstralFlow,
    /// A request, not a paid song. The adapter chooses an authored song from
    /// the shared enemy Bard runtime's own recasts and begins it there.
    BardSong,
    /// Ninja Maat casts Utsusemi on itself (instant, authored).
    NinjaUtsusemi,
    /// Blue Mage Maat's physical Blue Magic strike on the player; `azure`
    /// marks the doubled Azure Lore window.
    BlueStrike {
        azure: bool,
    },
    /// Blue Mage Maat opens its Azure Lore window (once, at half HP).
    AzureLore,
    /// Corsair Maat's Quick Draw on the player: a fixed authored debit
    /// through the shared player damage path.
    CorsairDraw,
    /// Corsair Maat uses Wild Card (once, at half HP; only a used bit).
    WildCard,
    /// Dancer Maat's Violent Flourish on the player: a fixed authored debit
    /// through the shared player damage path (a job ability; not silenced).
    DancerFlourish,
    /// Dancer Maat uses Trance (once, at half HP; only a used bit).
    Trance,
    /// Scholar Maat's Helix on the player: a fixed authored debit through
    /// the shared player damage path (a spell; silence blocks it).
    ScholarHelix,
    /// Scholar Maat uses Tabula Rasa (once, at half HP; only a used bit).
    TabulaRasa,
    /// Ninja Maat's Mijin Gakure (once, at half HP): the adapter deals a quarter
    /// of Maat's current HP to the player. Maat survives (authored).
    MijinGakure,
    DragoonJump {
        kind: u8,
    },
    SamuraiAim {
        strike: u8,
    },
    SamuraiStrike {
        strike: u8,
    },
    SamuraiInterrupted {
        strike: u8,
    },
}
impl Duel {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn job(self) -> Option<Job> {
        self.job
    }
    pub fn mp(self) -> u16 {
        self.mp
    }
    pub fn special(self) -> Actor {
        self.special
    }
    pub fn samurai_tp(self) -> u16 {
        self.samurai_tp
    }
    pub fn drain_samurai_tp(&mut self, requested: u16) -> u16 {
        if self.job != Some(Job::Samurai) {
            return 0;
        }
        let actual = self.samurai_tp.min(requested);
        self.samurai_tp -= actual;
        actual
    }
    pub fn samurai_aim(self) -> Option<(u8, u16)> {
        (self.samurai_strike != 0).then_some((self.samurai_strike, self.samurai_aim))
    }
    fn begin_samurai_aim(&mut self) -> Event {
        self.samurai_tp -= 1000;
        self.samurai_paid += 1;
        self.samurai_strike = self.samurai_paid;
        self.samurai_aim = SAMURAI_AIM;
        self.think = SAMURAI_CYCLE;
        Event::SamuraiAim {
            strike: self.samurai_strike,
        }
    }
    fn cancel_samurai_aim(&mut self) -> Option<Event> {
        let (strike, _) = self.samurai_aim()?;
        self.samurai_strike = 0;
        self.samurai_aim = 0;
        Some(Event::SamuraiInterrupted { strike })
    }
    pub fn ranger_quiver(self) -> u8 {
        self.ranger_quiver
    }
    /// The live telegraphed technique must be captured before its whole attack
    /// round consumes it; delayed recipient adapters cannot reconstruct it.
    pub fn technique(self) -> Option<Technique> {
        self.technique
    }
    /// Cancel the actual paid native aim without restoring quiver, TP, special
    /// use, or its already running think/after-action clocks.
    pub fn cancel_aim(&mut self) -> Option<Event> {
        self.cancel_ranger_aim()
            .or_else(|| self.cancel_samurai_aim())
    }
    pub fn ranger_aim(self) -> Option<(bool, u16)> {
        (self.ranger_aim_kind != 0).then_some((self.ranger_aim_kind == 2, self.ranger_aim))
    }
    fn begin_ranger_aim(&mut self, eagle_eye: bool) -> Event {
        self.ranger_quiver -= 1;
        self.ranger_aim_kind = if eagle_eye { 2 } else { 1 };
        self.ranger_aim = RANGER_AIM;
        self.ranger_special_used |= eagle_eye;
        self.think = RANGER_SHOT_CYCLE;
        Event::RangedAim { eagle_eye }
    }
    fn cancel_ranger_aim(&mut self) -> Option<Event> {
        let (eagle_eye, _) = self.ranger_aim()?;
        self.ranger_aim_kind = 0;
        self.ranger_aim = 0;
        Some(Event::RangedInterrupted { eagle_eye })
    }
    pub fn blood_weapon(self) -> bool {
        self.job == Some(Job::DarkKnight) && self.blood_weapon > 0
    }
    /// Host supplies final physical damage actually removed from the player and
    /// Maat's current missing HP. Immunity, a miss or zero loss cannot heal Maat.
    pub fn blood_weapon_heal(self, actual_damage: u16, missing_hp: u16) -> u16 {
        if self.blood_weapon() {
            actual_damage.min(missing_hp)
        } else {
            0
        }
    }
    pub fn invincible(self) -> bool {
        self.job == Some(Job::Paladin) && self.invincible > 0
    }
    pub fn invincible_ticks(self) -> u16 {
        self.invincible
    }
    /// Invincible blocks physical damage only. Protect retains its existing
    /// authored reduction, and magical damage keeps the ordinary Shell path.
    pub fn physical_damage(self, damage: u16) -> u16 {
        if self.invincible() || self.special.dodges_melee() {
            0
        } else {
            crate::loadout::physical_damage(damage, self.defense())
        }
    }
    pub fn melee_damage_percent(self, base: u16) -> u16 {
        self.technique.map_or(base, |t| {
            ((u32::from(base) * u32::from(t.damage_percent())) / 100).min(u32::from(u16::MAX))
                as u16
        })
    }
    /// Consume a telegraphed melee technique after the opponent's complete
    /// ordinary attack round resolves, including a miss or defended hit.
    pub fn consume_technique(&mut self) -> bool {
        self.technique.take().is_some()
    }
    pub fn casting(self) -> Option<Cast> {
        self.cast
    }
    /// Typed-recipient invalidation cancels the paid cast, retaining its MP and
    /// finite spell recast, including a Quick Magic cast's already paid state.
    pub fn cancel_cast(&mut self) -> Option<Spell> {
        let cast = self.cast.take()?;
        self.aftercast = AFTERCAST;
        Some(cast.spell)
    }
    pub fn asleep(self) -> bool {
        self.sleep > 0
    }
    pub fn sleep_ticks(self) -> u16 {
        self.sleep
    }
    #[cfg(test)]
    pub(crate) fn grant_test_protect_shell(&mut self) {
        self.buffs = [600, 600];
    }
    #[cfg(test)]
    pub(crate) fn sleep_player(&mut self) {
        self.sleep_player_for(Spell::Sleep);
    }
    pub(crate) fn sleep_player_for(&mut self, spell: Spell) {
        self.sleep = crate::control_magic::duration(spell);
    }
    pub(crate) fn reduce_sleep(&mut self, divisor: u16) {
        self.sleep /= divisor.max(1);
    }
    pub(crate) fn wake_player(&mut self) -> bool {
        let slept = self.sleep > 0;
        self.sleep = 0;
        slept
    }
    pub(crate) fn drain_mp(&mut self, requested: u16) -> u16 {
        let n = requested.min(self.mp);
        self.mp -= n;
        n
    }
    #[cfg(test)]
    pub(crate) fn prepare_drain_test_cast(&mut self) {
        self.next = (BLM.len() - 1) as u8;
        self.think = 0;
        self.aftercast = 0;
    }
    #[cfg(test)]
    pub(crate) fn prepare_sleep_ii_test_cast(&mut self) {
        self.next = BLM
            .iter()
            .position(|spell| *spell == Spell::SleepII)
            .unwrap() as u8;
        self.think = 0;
        self.aftercast = 0;
    }
    pub(crate) fn absorb_mp(&mut self, requested: u16) -> u16 {
        let Some(job) = self.job else { return 0 };
        let cap = crate::limit_break::stars::trial(job).mp;
        let n = requested.min(cap.saturating_sub(self.mp));
        self.mp += n;
        n
    }
    pub fn defense(self) -> u16 {
        if self.buffs[0] == 0 {
            0
        } else {
            crate::support_magic::entry(Spell::ProtectIV).potency
        }
    }
    pub fn magic_damage(self, damage: u16) -> u16 {
        let p = if self.buffs[1] == 0 {
            0
        } else {
            crate::support_magic::entry(Spell::ShellIV).potency
        };
        ((u32::from(damage) * (1024 - u32::from(p))) / 1024) as u16
    }
    /// Trusted admission only; an existing opponent cannot be reset/refilled.
    /// The completed prior attempt must have been retired by the checked exit.
    pub fn summoner_pet_generation(self) -> Option<u32> {
        (self.job == Some(Job::Summoner) && self.summoner_pet_generation > 0)
            .then_some(self.summoner_pet_generation)
    }
    pub fn blue_azure_used(self) -> bool {
        self.blue_azure_used
    }
    pub fn corsair_wild_card_used(self) -> bool {
        self.corsair_wild_card_used
    }
    pub fn dancer_trance_used(self) -> bool {
        self.dancer_trance_used
    }
    pub fn scholar_tabula_used(self) -> bool {
        self.scholar_tabula_used
    }
    pub fn ninja_shadows(self) -> u8 {
        self.ninja_shadows
    }
    pub fn ninja_mijin_used(self) -> bool {
        self.ninja_mijin_used
    }
    /// One of Ninja Maat's shadows takes a landed player melee hit.
    pub fn absorb_ninja_shadow(&mut self) -> bool {
        if self.job != Some(Job::Ninja) || self.ninja_shadows == 0 {
            return false;
        }
        self.ninja_shadows -= 1;
        true
    }
    pub fn summoner_pet_defeated(self) -> bool {
        self.summoner_pet_defeated
    }
    pub fn summoner_flow_used(self) -> bool {
        self.summoner_flow_used
    }
    pub fn summoner_flow_remaining(self) -> u16 {
        self.summoner_flow_remaining
    }
    pub fn summoner_pact_recast(self, ward: bool) -> u16 {
        if ward {
            self.summoner_ward
        } else {
            self.summoner_rage
        }
    }
    pub fn bind_summoner_pet(&mut self, generation: u32) -> bool {
        if self.job != Some(Job::Summoner) || generation == 0 || self.summoner_pet_generation != 0 {
            return false;
        }
        self.summoner_pet_generation = generation;
        true
    }
    pub fn defeat_summoner_pet(&mut self, generation: u32) -> bool {
        if self.summoner_pet_generation() != Some(generation) || self.summoner_pet_defeated {
            return false;
        }
        self.summoner_pet_defeated = true;
        self.summoner_pact = 0;
        self.summoner_pact_mp = 0;
        true
    }
    /// Authoritative NPC payment. Called only after the runtime validates the
    /// original living avatar, target and free independent PET action channel.
    pub fn begin_summoner_pact(
        &mut self,
        generation: u32,
        id: crate::summoner_pacts::Id,
        ward: bool,
        astral_flow: bool,
        mp: u16,
    ) -> bool {
        if self.job != Some(Job::Summoner)
            || self.summoner_pet_generation() != Some(generation)
            || self.summoner_pet_defeated
            || self.summoner_pact_recast(ward) > 0
            || self.summoner_pact != 0
            || crate::summoner_pacts::Id::decode(id.0).is_err()
            || id.definition().summon != crate::summoner::Summon::Garuda
            || (id.definition().group == crate::summoner_pacts::Group::Ward) != ward
            || id.definition().flow != astral_flow
            || mp == 0
            || self.mp < mp
            || id.definition().cost(66, self.mp) != Some(mp)
            || astral_flow && (ward || self.summoner_flow_remaining == 0)
        {
            return false;
        }
        self.mp -= mp;
        self.summoner_pact = id.0;
        self.summoner_pact_mp = mp;
        if ward {
            self.summoner_ward = 3600;
        } else {
            self.summoner_rage = 3600;
        }
        true
    }
    pub fn summoner_paid_pact(self) -> Option<(crate::summoner_pacts::Id, u16)> {
        crate::summoner_pacts::Id::decode(self.summoner_pact)
            .ok()
            .map(|id| (id, self.summoner_pact_mp))
    }
    pub fn clear_summoner_pact(&mut self) {
        self.summoner_pact = 0;
        self.summoner_pact_mp = 0;
    }
    pub fn dragoon_pet_generation(self) -> Option<u32> {
        (self.job == Some(Job::Dragoon) && self.dragoon_pet_generation > 0)
            .then_some(self.dragoon_pet_generation)
    }
    pub fn dragoon_pet_defeated(self) -> bool {
        self.dragoon_pet_defeated
    }
    pub fn dragoon_surge_used(self) -> bool {
        self.dragoon_surge_used
    }
    pub fn dragoon_surge_remaining(self) -> u16 {
        self.dragoon_surge_remaining
    }
    pub fn dragoon_airborne(self) -> u16 {
        self.dragoon_airborne
    }
    pub fn dragoon_surge_strength(self) -> u16 {
        self.dragoon_surge_strength
    }
    pub fn dragoon_surge_haste_percent(self) -> u16 {
        if self.dragoon_surge_remaining > 0 {
            25
        } else {
            0
        }
    }
    pub fn bind_dragoon_surge_strength(&mut self, strength: u16) -> bool {
        if self.job != Some(Job::Dragoon)
            || self.dragoon_surge_remaining == 0
            || self.dragoon_surge_strength != 0
            || !(1..=125).contains(&strength)
        {
            return false;
        }
        self.dragoon_surge_strength = strength;
        true
    }
    pub fn bind_dragoon_pet(&mut self, generation: u32) -> bool {
        if self.job != Some(Job::Dragoon) || generation == 0 || self.dragoon_pet_generation != 0 {
            return false;
        }
        self.dragoon_pet_generation = generation;
        true
    }
    pub fn defeat_dragoon_pet(&mut self, generation: u32) -> bool {
        if self.dragoon_pet_generation() != Some(generation) || self.dragoon_pet_defeated {
            return false;
        }
        self.dragoon_pet_defeated = true;
        true
    }
    pub fn beastmaster_pet_generation(self) -> Option<u32> {
        (self.job == Some(Job::Beastmaster) && self.beastmaster_pet_generation > 0)
            .then_some(self.beastmaster_pet_generation)
    }
    pub fn beastmaster_pet_defeated(self) -> bool {
        self.beastmaster_pet_defeated
    }
    pub fn beastmaster_familiar_used(self) -> bool {
        self.beastmaster_familiar_used
    }
    pub fn beastmaster_familiar_remaining(self) -> u32 {
        self.beastmaster_familiar_remaining
    }
    pub fn bind_beastmaster_pet(&mut self, generation: u32) -> bool {
        if self.job != Some(Job::Beastmaster)
            || generation == 0
            || self.beastmaster_pet_generation != 0
        {
            return false;
        }
        self.beastmaster_pet_generation = generation;
        true
    }
    pub fn defeat_beastmaster_pet(&mut self, generation: u32) -> bool {
        if self.beastmaster_pet_generation() != Some(generation) || self.beastmaster_pet_defeated {
            return false;
        }
        self.beastmaster_pet_defeated = true;
        self.beastmaster_familiar_remaining = 0;
        true
    }
    pub fn start(&mut self, job: Job, attempt: u32) -> Result<(), String> {
        validate_definition()?;
        if job == Job::Ranger {
            crate::limit_break::stars::validate_ranger_definition()?;
        }
        if job == Job::Samurai {
            crate::limit_break::stars::validate_samurai_definition()?;
        }
        if job == Job::Beastmaster {
            crate::limit_break::stars::validate_beastmaster_definition()?;
        }
        if job == Job::Dragoon {
            crate::limit_break::stars::validate_dragoon_definition()?;
        }
        if job == Job::Summoner {
            crate::limit_break::stars::validate_summoner_definition()?;
        }
        if job == Job::Bard {
            crate::limit_break::stars::validate_bard_definition()?;
        }
        if job == Job::Ninja {
            crate::limit_break::stars::validate_ninja_definition()?;
        }
        if job == Job::BlueMage {
            crate::limit_break::stars::validate_blue_definition()?;
        }
        if job == Job::Corsair {
            crate::limit_break::stars::validate_corsair_definition()?;
        }
        if job == Job::Dancer {
            crate::limit_break::stars::validate_dancer_definition()?;
        }
        if job == Job::Scholar {
            crate::limit_break::stars::validate_scholar_definition()?;
        }
        self.validate_record()?;
        if self.job.is_some()
            || attempt == 0
            || self.enabled && attempt <= self.attempt
            || crate::limit_break::stars::trial(job).hp == 0
        {
            return Err("Maat attempt is already active or stale; preserve save".into());
        }
        *self = Self {
            enabled: true,
            job: Some(job),
            attempt,
            mp: crate::limit_break::stars::trial(job).mp,
            think: 180,
            hp: crate::limit_break::stars::trial(job).hp,
            ranger_quiver: if job == Job::Ranger { RANGER_QUIVER } else { 0 },
            ..Default::default()
        };
        Ok(())
    }
    /// Retain adoption/attempt identity after a checked battlefield departure.
    pub fn retire(&mut self) {
        if self.enabled {
            *self = Self {
                enabled: true,
                attempt: self.attempt,
                ..Default::default()
            };
        }
    }
    pub fn validate(
        self,
        job: Option<Job>,
        attempt: u32,
        inside: bool,
        supported: bool,
    ) -> Result<(), String> {
        self.validate_record()?;
        if !self.enabled {
            return if inside && supported {
                Err("Missing paid Maat opponent; preserve save".into())
            } else {
                Ok(())
            };
        }
        if !supported
            || self.attempt > attempt
            || inside && (self.job != job || self.attempt != attempt)
            || !inside && self.job.is_some()
        {
            return Err("Maat opponent does not match solo attempt; preserve save".into());
        }
        Ok(())
    }
    fn validate_record(self) -> Result<(), String> {
        if !self.enabled {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Disabled Maat state has data".into())
            };
        }
        if self.attempt == 0 {
            return Err("Missing Maat attempt identity".into());
        }
        if let Some(j) = self.job {
            let t = crate::limit_break::stars::trial(j);
            if j == Job::Ranger {
                crate::limit_break::stars::validate_ranger_definition()?;
            }
            if j == Job::Samurai {
                crate::limit_break::stars::validate_samurai_definition()?;
            }
            if j == Job::Beastmaster {
                crate::limit_break::stars::validate_beastmaster_definition()?;
            }
            if j == Job::Dragoon {
                crate::limit_break::stars::validate_dragoon_definition()?;
            }
            if j == Job::Bard {
                crate::limit_break::stars::validate_bard_definition()?;
            }
            if j == Job::Ninja {
                crate::limit_break::stars::validate_ninja_definition()?;
            }
            if j == Job::BlueMage {
                crate::limit_break::stars::validate_blue_definition()?;
            }
            if j == Job::Corsair {
                crate::limit_break::stars::validate_corsair_definition()?;
            }
            if j != Job::Corsair && self.corsair_wild_card_used {
                return Err("Invalid Corsair Maat state; preserve save".into());
            }
            if j == Job::Dancer {
                crate::limit_break::stars::validate_dancer_definition()?;
            }
            if j != Job::Dancer && self.dancer_trance_used {
                return Err("Invalid Dancer Maat state; preserve save".into());
            }
            if j == Job::Scholar {
                crate::limit_break::stars::validate_scholar_definition()?;
            }
            if j != Job::Scholar && self.scholar_tabula_used {
                return Err("Invalid Scholar Maat state; preserve save".into());
            }
            if j != Job::BlueMage && (self.blue_azure_used || self.blue_azure != 0)
                || j == Job::BlueMage
                    && (self.blue_azure > BLUE_AZURE_WINDOW
                        || self.blue_azure > 0 && !self.blue_azure_used)
            {
                return Err("Invalid Blue Mage Maat state; preserve save".into());
            }
            if j != Job::Ninja
                && (self.ninja_shadows != 0
                    || self.ninja_mijin_used
                    || self.ninja_utsusemi_recast != 0)
                || j == Job::Ninja
                    && (self.ninja_shadows > NINJA_SHADOWS
                        || self.ninja_utsusemi_recast > NINJA_UTSUSEMI_RECAST)
            {
                return Err("Invalid Ninja Maat state; preserve save".into());
            }
            let summoner_used = self.summoner_pet_generation != 0
                || self.summoner_pet_defeated
                || self.summoner_flow_used
                || self.summoner_flow_remaining > 0
                || self.summoner_rage > 0
                || self.summoner_ward > 0
                || self.summoner_pact > 0
                || self.summoner_pact_mp > 0;
            if j != Job::Summoner && summoner_used
                || j == Job::Summoner
                    && (self.next != 0
                        || self.summoner_pet_generation == 0
                            && (self.summoner_pet_defeated
                                || self.summoner_flow_used
                                || self.summoner_rage > 0
                                || self.summoner_ward > 0)
                        || self.summoner_flow_remaining > 10800
                        || self.summoner_flow_remaining > 0 && !self.summoner_flow_used
                        || self.summoner_rage > 3600
                        || self.summoner_ward > 3600
                        || (self.summoner_pact == 0) != (self.summoner_pact_mp == 0)
                        || self.summoner_paid_pact().is_some_and(|(id, mp)| {
                            id.definition().summon != crate::summoner::Summon::Garuda
                                || mp > 800
                                || if id.definition().flow {
                                    mp < 132 || !self.summoner_flow_used
                                } else {
                                    mp != id.definition().mp
                                }
                                || self.summoner_pact_recast(
                                    id.definition().group == crate::summoner_pacts::Group::Ward,
                                ) == 0
                        })
                        || self.summoner_pact != 0 && self.summoner_paid_pact().is_none())
            {
                return Err("Invalid independent Summoner Maat receipt".into());
            }
            let dragoon_used = self.dragoon_pet_generation != 0
                || self.dragoon_pet_defeated
                || self.dragoon_surge_used
                || self.dragoon_surge_remaining > 0
                || self.dragoon_jump > 0
                || self.dragoon_high_jump > 0
                || self.dragoon_super_jump > 0
                || self.dragoon_airborne > 0
                || self.dragoon_surge_strength > 0;
            if j != Job::Dragoon && dragoon_used
                || j == Job::Dragoon
                    && (self.next != 0
                        || self.dragoon_pet_generation == 0
                            && (self.dragoon_pet_defeated || self.dragoon_surge_used)
                        || self.dragoon_surge_remaining > 3600
                        || self.dragoon_surge_remaining > 0 && !self.dragoon_surge_used
                        || self.dragoon_surge_remaining > 0 && self.dragoon_surge_strength == 0
                        || self.dragoon_surge_remaining == 0 && self.dragoon_surge_strength != 0
                        || self.dragoon_surge_strength > 125
                        || self.dragoon_surge_used && !self.dragoon_pet_defeated
                        || self.dragoon_jump > 90 * 60
                        || self.dragoon_high_jump > 180 * 60
                        || self.dragoon_super_jump > 180 * 60
                        || self.dragoon_airborne > 120)
            {
                return Err("Invalid independent Dragoon Maat controller receipt".into());
            }
            if j == Job::Beastmaster
                && (self.next != 0
                    || self.beastmaster_pet_generation == 0
                        && (self.beastmaster_familiar_used
                            || self.beastmaster_pet_defeated
                            || self.beastmaster_familiar_remaining > 0))
                || j != Job::Beastmaster
                    && (self.beastmaster_pet_generation != 0
                        || self.beastmaster_familiar_used
                        || self.beastmaster_pet_defeated
                        || self.beastmaster_familiar_remaining > 0)
            {
                return Err("Invalid independent Beastmaster Maat pet receipt".into());
            }
            if self.beastmaster_familiar_remaining > crate::pets::FAMILIAR_DURATION
                || self.beastmaster_familiar_remaining > 0
                    && (!self.beastmaster_familiar_used || self.beastmaster_pet_defeated)
            {
                return Err("Invalid Beastmaster Maat Familiar receipt".into());
            }
            if t.hp == 0
                || self.invincible > INVINCIBLE_DURATION
                || self.invincible > 0 && !self.paladin_special_used
                || j != Job::Paladin && (self.paladin_special_used || self.invincible != 0)
                || self.blood_weapon > BLOOD_WEAPON_DURATION
                || self.blood_weapon > 0 && !self.dark_knight_special_used
                || j != Job::DarkKnight && (self.dark_knight_special_used || self.blood_weapon != 0)
                || matches!(
                    j,
                    Job::Paladin
                        | Job::DarkKnight
                        | Job::Ranger
                        | Job::Samurai
                        | Job::Beastmaster
                        | Job::Dragoon
                        | Job::Summoner
                        | Job::Bard
                        | Job::Ninja
                        | Job::BlueMage
                        | Job::Corsair
                        | Job::Dancer
                        | Job::Scholar
                ) && self.special != Actor::default()
                || matches!(
                    j,
                    Job::Paladin
                        | Job::Bard
                        | Job::Ninja
                        | Job::BlueMage
                        | Job::Corsair
                        | Job::Dancer
                        | Job::Scholar
                ) && self.next != 0
                || self.sleep
                    > crate::control_magic::duration(Spell::Sleep)
                        .max(crate::control_magic::duration(Spell::SleepII))
                        .max(crate::control_magic::duration(Spell::Repose))
                || self.mp > t.mp
                || self.hp > t.hp
                || self.think > 480
                || self.aftercast > AFTERCAST
                || matches!(j, Job::WhiteMage | Job::RedMage) && self.next >= 5
                || matches!(j, Job::Warrior | Job::Monk | Job::Thief) && self.next >= 3
                || j == Job::BlackMage && self.next >= BLM.len() as u8
                || j == Job::DarkKnight && self.next >= DRK.len() as u8
                || j == Job::Samurai
                    && (self.next != 0
                        || self.samurai_tp > 3000
                        || self.samurai_paid > 3
                        || self.samurai_tp
                            > 3000u16.saturating_sub(u16::from(self.samurai_paid) * 1000)
                        || self.samurai_strike > 3
                        || self.samurai_aim > SAMURAI_AIM
                        || (self.samurai_strike == 0) != (self.samurai_aim == 0)
                        || !self.samurai_special_used
                            && (self.samurai_tp != 0
                                || self.samurai_strike != 0
                                || self.samurai_paid != 0)
                        || self.samurai_special_used && self.samurai_paid == 0
                        || self.samurai_strike != 0 && self.samurai_strike != self.samurai_paid)
                || j != Job::Samurai
                    && (self.samurai_special_used
                        || self.samurai_tp != 0
                        || self.samurai_strike != 0
                        || self.samurai_aim != 0
                        || self.samurai_paid != 0)
                || j == Job::Ranger
                    && (self.next != 0
                        || self.ranger_quiver > RANGER_QUIVER
                        || self.ranger_aim_kind > 2
                        || self.ranger_aim > RANGER_AIM
                        || (self.ranger_aim_kind == 0) != (self.ranger_aim == 0)
                        || self.ranger_aim_kind != 0 && self.ranger_quiver == RANGER_QUIVER
                        || self.ranger_aim_kind == 2 && !self.ranger_special_used
                        || self.ranger_special_used && self.ranger_quiver == RANGER_QUIVER)
                || j != Job::Ranger
                    && (self.ranger_quiver != 0
                        || self.ranger_aim_kind != 0
                        || self.ranger_aim != 0
                        || self.ranger_special_used)
                || j == Job::RedMage && self.next >= RDM.len() as u8
                || self.special.last().is_some_and(|a| a.job() != j)
                || self.technique.is_some_and(|t| t.job() != j)
                || self.technique.is_some() && !matches!(j, Job::Warrior | Job::Monk | Job::Thief)
                || self
                    .buffs
                    .iter()
                    .any(|b| *b > crate::support_magic::duration(Spell::ProtectIV))
                || !matches!(j, Job::WhiteMage | Job::RedMage | Job::Paladin)
                    && self.buffs != [0; 2]
                || SPELLS.into_iter().enumerate().any(|(i, s)| {
                    self.recasts[i] > s.definition().recast_bound()
                        || self.recasts[i] > 0 && !permits(j, s)
                })
            {
                return Err("Invalid Maat resource/cooldown/effect".into());
            }
            if let Some(c) = self.cast {
                let d = c.spell.definition();
                if !permits(j, c.spell)
                    || c.remaining == 0
                    || c.remaining > d.cast_bound()
                    || c.quick && (j != Job::RedMage || c.remaining != 1 || self.aftercast != 0)
                    || self.recasts[index(c.spell)] == 0
                {
                    return Err("Invalid paid Maat cast; preserve save".into());
                }
            }
            if self.special.encode()?[5] != 0 {
                return Err("Maat has a legacy player timer".into());
            }
        } else if self
            != (Self {
                enabled: true,
                attempt: self.attempt,
                ..Default::default()
            })
        {
            return Err("Maat state survived outside its battlefield".into());
        }
        Ok(())
    }
    /// No rewards or HP mutations occur here. Caller resolves Impact against the
    /// current living/visible target, applies actual healing and logs the event.
    pub fn tick(&mut self, c: Context) -> Result<Vec<Event>, String> {
        self.validate(Some(c.job), c.attempt, true, true)?;
        if self.job != Some(c.job)
            || c.max_hp != crate::limit_break::stars::trial(c.job).hp
            || c.hp > c.max_hp
        {
            return Err("Maat tick context changed".into());
        }
        let mut events = Vec::new();
        if !c.running || c.hp == 0 {
            if let Some(cast) = self.cast.take() {
                events.push(Event::Interrupted(cast.spell));
            }
            self.special.clear_effect();
            self.invincible = 0;
            self.blood_weapon = 0;
            self.beastmaster_familiar_remaining = 0;
            self.dragoon_surge_remaining = 0;
            self.dragoon_surge_strength = 0;
            self.dragoon_airborne = 0;
            self.summoner_flow_remaining = 0;
            self.ninja_shadows = 0;
            self.blue_azure = 0;
            if let Some(event) = self.cancel_ranger_aim() {
                events.push(event);
            }
            events.extend(self.cancel_samurai_aim());
            self.hp = c.hp;
            return Ok(events);
        }
        self.summoner_flow_remaining = self.summoner_flow_remaining.saturating_sub(1);
        self.ninja_utsusemi_recast = self.ninja_utsusemi_recast.saturating_sub(1);
        self.blue_azure = self.blue_azure.saturating_sub(1);
        self.summoner_rage = self.summoner_rage.saturating_sub(1);
        self.summoner_ward = self.summoner_ward.saturating_sub(1);
        self.dragoon_surge_remaining = self.dragoon_surge_remaining.saturating_sub(1);
        if self.dragoon_surge_remaining == 0 {
            self.dragoon_surge_strength = 0;
        }
        self.dragoon_airborne = self.dragoon_airborne.saturating_sub(1);
        self.dragoon_jump = self.dragoon_jump.saturating_sub(1);
        self.dragoon_high_jump = self.dragoon_high_jump.saturating_sub(1);
        self.dragoon_super_jump = self.dragoon_super_jump.saturating_sub(1);
        self.sleep = self.sleep.saturating_sub(1);
        self.special.tick();
        self.invincible = self.invincible.saturating_sub(1);
        self.blood_weapon = self.blood_weapon.saturating_sub(1);
        self.beastmaster_familiar_remaining = self.beastmaster_familiar_remaining.saturating_sub(1);
        self.think = self.think.saturating_sub(1);
        self.aftercast = self.aftercast.saturating_sub(1);
        for n in &mut self.recasts {
            *n = n.saturating_sub(1);
        }
        for n in &mut self.buffs {
            *n = n.saturating_sub(1);
        }
        let hurt = c.hp < self.hp;
        self.hp = c.hp;
        if let Some((eagle_eye, _)) = self.ranger_aim() {
            if c.asleep || c.stunned || !c.in_range {
                events.extend(self.cancel_ranger_aim());
                self.think = AFTERCAST;
            } else {
                self.ranger_aim -= 1;
                if self.ranger_aim == 0 {
                    self.ranger_aim_kind = 0;
                    events.push(Event::RangedShot { eagle_eye });
                }
            }
            return Ok(events);
        }
        if let Some((strike, _)) = self.samurai_aim() {
            if c.asleep || c.stunned || !c.in_range {
                events.extend(self.cancel_samurai_aim());
                self.think = SAMURAI_CYCLE;
            } else {
                self.samurai_aim -= 1;
                if self.samurai_aim == 0 {
                    self.samurai_strike = 0;
                    events.push(Event::SamuraiStrike { strike });
                }
            }
            return Ok(events);
        }
        if let Some(cast) = self.cast {
            if c.asleep || c.silenced || c.stunned || hurt && !self.special.manafont() {
                self.cast = None;
                if cast.quick {
                    self.recasts[index(cast.spell)] = 0;
                }
                self.aftercast = AFTERCAST;
                events.push(Event::Interrupted(cast.spell));
            } else {
                let remaining = cast.remaining - 1;
                if remaining == 0 {
                    self.cast = None;
                    if cast.quick {
                        self.recasts[index(cast.spell)] = 0;
                    }
                    self.aftercast = AFTERCAST;
                    events.push(Event::Impact(cast.spell));
                } else {
                    self.cast = Some(Cast { remaining, ..cast });
                }
            }
            return Ok(events);
        }
        if c.asleep || c.stunned {
            return Ok(events);
        }
        if c.job == Job::Paladin
            && c.engaged
            && u32::from(c.hp) * 2 <= u32::from(c.max_hp)
            && !self.paladin_special_used
        {
            self.paladin_special_used = true;
            self.invincible = INVINCIBLE_DURATION;
            self.think = AFTERCAST;
            events.push(Event::Invincible);
            return Ok(events);
        }
        if c.job == Job::DarkKnight
            && c.engaged
            && u32::from(c.hp) * 2 <= u32::from(c.max_hp)
            && !self.dark_knight_special_used
        {
            self.dark_knight_special_used = true;
            self.blood_weapon = BLOOD_WEAPON_DURATION;
            self.think = AFTERCAST;
            events.push(Event::BloodWeapon);
            return Ok(events);
        }
        if c.job == Job::Ranger
            && c.engaged
            && c.in_range
            && u32::from(c.hp) * 2 <= u32::from(c.max_hp)
            && !self.ranger_special_used
            && self.ranger_quiver > 0
        {
            events.push(self.begin_ranger_aim(true));
            return Ok(events);
        }
        if c.job == Job::Samurai
            && c.engaged
            && c.in_range
            && u32::from(c.hp) * 2 <= u32::from(c.max_hp)
            && !self.samurai_special_used
        {
            self.samurai_special_used = true;
            self.samurai_tp = 3000;
            events.push(Event::MeikyoShisui);
            events.push(self.begin_samurai_aim());
            return Ok(events);
        }
        if c.job == Job::Beastmaster
            && c.engaged
            && u32::from(c.hp) * 2 <= u32::from(c.max_hp)
            && !self.beastmaster_familiar_used
            && !self.beastmaster_pet_defeated
        {
            self.beastmaster_familiar_used = true;
            // This controller runs immediately before the pet's accepted tick.
            self.beastmaster_familiar_remaining = crate::pets::FAMILIAR_DURATION - 1;
            self.think = AFTERCAST;
            events.push(Event::Familiar);
            return Ok(events);
        }
        if c.job == Job::Dragoon
            && c.engaged
            && self.dragoon_airborne == 0
            && u32::from(c.hp) * 2 <= u32::from(c.max_hp)
            && !self.dragoon_surge_used
            && !self.dragoon_pet_defeated
            && self.dragoon_pet_generation > 0
        {
            self.dragoon_surge_used = true;
            self.dragoon_pet_defeated = true;
            self.dragoon_surge_remaining = 3600;
            self.dragoon_jump = 0;
            self.dragoon_high_jump = 0;
            self.dragoon_super_jump = 0;
            self.think = AFTERCAST;
            events.push(Event::SpiritSurge);
            return Ok(events);
        }
        if c.job == Job::Summoner
            && c.engaged
            && !self.summoner_pet_defeated
            && self.summoner_pet_generation > 0
            && !self.summoner_flow_used
            && u32::from(c.hp) * 2 <= u32::from(c.max_hp)
        {
            self.summoner_flow_used = true;
            self.summoner_flow_remaining = 10800;
            self.think = 0;
            events.push(Event::AstralFlow);
        }
        // Admission is passive; a player must provoke the duel before special use.
        if c.job.frozen().is_some()
            && c.engaged
            && u32::from(c.hp) * 2 <= u32::from(c.max_hp)
            && self.special.recast() == 0
        {
            let a = Ability::ALL[c.job as usize - 1];
            if self.special.begin(a, c.job, true) {
                events.push(Event::Special(a));
                self.think = 180;
            }
            return Ok(events);
        }
        if self.think > 0 || self.aftercast > 0 {
            return Ok(events);
        }
        if c.job == Job::BlueMage
            && c.engaged
            && !self.blue_azure_used
            && u32::from(c.hp) * 2 <= u32::from(c.max_hp)
        {
            self.blue_azure_used = true;
            self.blue_azure = BLUE_AZURE_WINDOW;
            events.push(Event::AzureLore);
        }
        if c.job == Job::BlueMage
            && c.engaged
            && c.in_range
            && !c.asleep
            && !c.silenced
            && !c.stunned
        {
            self.think = AFTERCAST;
            events.push(Event::BlueStrike {
                azure: self.blue_azure > 0,
            });
            return Ok(events);
        }
        if c.job == Job::Corsair
            && c.engaged
            && !self.corsair_wild_card_used
            && u32::from(c.hp) * 2 <= u32::from(c.max_hp)
        {
            self.corsair_wild_card_used = true;
            events.push(Event::WildCard);
        }
        if c.job == Job::Corsair && c.engaged && c.in_range && !c.asleep && !c.stunned {
            self.think = AFTERCAST;
            events.push(Event::CorsairDraw);
            return Ok(events);
        }
        if c.job == Job::Dancer
            && c.engaged
            && !self.dancer_trance_used
            && u32::from(c.hp) * 2 <= u32::from(c.max_hp)
        {
            self.dancer_trance_used = true;
            events.push(Event::Trance);
        }
        if c.job == Job::Dancer && c.engaged && c.in_range && !c.asleep && !c.stunned {
            self.think = AFTERCAST;
            events.push(Event::DancerFlourish);
            return Ok(events);
        }
        if c.job == Job::Scholar
            && c.engaged
            && !self.scholar_tabula_used
            && u32::from(c.hp) * 2 <= u32::from(c.max_hp)
        {
            self.scholar_tabula_used = true;
            events.push(Event::TabulaRasa);
        }
        if c.job == Job::Scholar
            && c.engaged
            && c.in_range
            && !c.asleep
            && !c.silenced
            && !c.stunned
        {
            self.think = AFTERCAST;
            events.push(Event::ScholarHelix);
            return Ok(events);
        }
        if c.job == Job::Ninja
            && c.engaged
            && !self.ninja_mijin_used
            && u32::from(c.hp) * 2 <= u32::from(c.max_hp)
        {
            self.ninja_mijin_used = true;
            self.think = AFTERCAST;
            events.push(Event::MijinGakure);
            return Ok(events);
        }
        if c.job == Job::Ninja
            && c.engaged
            && self.ninja_shadows == 0
            && self.ninja_utsusemi_recast == 0
            && !c.asleep
            && !c.silenced
            && !c.stunned
        {
            self.ninja_shadows = NINJA_SHADOWS;
            self.ninja_utsusemi_recast = NINJA_UTSUSEMI_RECAST;
            self.think = AFTERCAST;
            events.push(Event::NinjaUtsusemi);
            return Ok(events);
        }
        // Silence, sleep and stun keep a Bard from starting a song; its body
        // still fights through the ordinary round.
        if c.job == Job::Bard && c.engaged && c.in_range && !c.asleep && !c.silenced && !c.stunned {
            self.think = AFTERCAST;
            events.push(Event::BardSong);
            return Ok(events);
        }
        if c.job == Job::Summoner
            && c.engaged
            && c.in_range
            && !self.summoner_pet_defeated
            && self.summoner_pet_generation > 0
        {
            if self.summoner_ward == 0 && u32::from(c.hp) * 4 < u32::from(c.max_hp) * 3 {
                events.push(Event::SummonerPact {
                    ward: true,
                    astral_flow: false,
                });
            } else if self.summoner_rage == 0 {
                events.push(Event::SummonerPact {
                    ward: false,
                    astral_flow: self.summoner_flow_remaining > 0,
                });
            }
            self.think = AFTERCAST;
            return Ok(events);
        }
        if c.job == Job::Dragoon && c.engaged && c.in_range && self.dragoon_airborne == 0 {
            let kind = if self.dragoon_jump == 0 {
                1
            } else if self.dragoon_high_jump == 0 {
                2
            } else if self.dragoon_super_jump == 0 {
                3
            } else {
                0
            };
            if kind > 0 {
                match kind {
                    1 => self.dragoon_jump = 90 * 60,
                    2 => self.dragoon_high_jump = 180 * 60,
                    _ => {
                        self.dragoon_super_jump = 180 * 60;
                        self.dragoon_airborne = 120;
                    }
                }
                self.think = AFTERCAST;
                events.push(Event::DragoonJump { kind });
                return Ok(events);
            }
        }
        if c.engaged && c.in_range && self.technique.is_none() {
            if let Some(technique) = Technique::for_job(c.job) {
                self.technique = Some(technique);
                self.think = 480;
                events.push(Event::Technique(technique));
                return Ok(events);
            }
        }
        if c.job == Job::Ranger && c.engaged && c.in_range && self.ranger_quiver > 0 {
            events.push(self.begin_ranger_aim(false));
            return Ok(events);
        }
        if c.job == Job::Samurai && c.engaged && c.in_range && self.samurai_tp >= 1000 {
            events.push(self.begin_samurai_aim());
            return Ok(events);
        }
        if c.silenced {
            return Ok(events);
        }
        let choose = if matches!(c.job, Job::WhiteMage | Job::RedMage | Job::Paladin) {
            if c.engaged && u32::from(c.hp) * 2 <= u32::from(c.max_hp) {
                Some(Spell::CureIV)
            } else if self.buffs[0] == 0 {
                Some(Spell::ProtectIV)
            } else if self.buffs[1] == 0 {
                Some(Spell::ShellIV)
            } else if c.engaged && c.job == Job::WhiteMage {
                Some(WHM[self.next as usize % WHM.len()])
            } else if c.engaged && c.job == Job::RedMage {
                Some(RDM[self.next as usize % RDM.len()])
            } else if c.engaged && c.job == Job::Paladin {
                Some(Spell::Holy)
            } else {
                None
            }
        } else if c.engaged && c.job == Job::DarkKnight {
            Some(DRK[self.next as usize % DRK.len()])
        } else if c.engaged && c.job == Job::BlackMage {
            Some(BLM[self.next as usize % BLM.len()])
        } else {
            None
        };
        let Some(s) = choose else {
            self.think = 180;
            return Ok(events);
        };
        if matches!(s, Spell::Sleep | Spell::SleepII | Spell::Repose) && c.player_asleep {
            self.next = (self.next + 1) % 5;
            self.think = 180;
            return Ok(events);
        }
        let friendly = s.healing() || s.support();
        let d = s.definition();
        if !friendly && !c.in_range
            || self.recasts[index(s)] > 0
            || !self.special.manafont() && self.mp < d.mp
        {
            self.think = 180;
            return Ok(events);
        }
        if !self.special.manafont() {
            self.mp -= d.mp;
        }
        self.recasts[index(s)] = d.recast_ticks;
        self.cast = Some(Cast {
            spell: s,
            remaining: if self.special.chainspell() {
                1
            } else {
                d.casting_ticks
            },
            quick: self.special.chainspell(),
        });
        self.think = if self.special.chainspell() { 0 } else { 480 };
        if c.job == Job::DarkKnight {
            self.next = (self.next + 1) % DRK.len() as u8;
        }
        if c.job == Job::BlackMage {
            self.next = (self.next + 1) % BLM.len() as u8;
        }
        if c.job == Job::WhiteMage && WHM.contains(&s) {
            self.next = (self.next + 1) % WHM.len() as u8;
        }
        if c.job == Job::RedMage && RDM.contains(&s) {
            self.next = (self.next + 1) % RDM.len() as u8;
        }
        events.push(Event::Cast(s));
        Ok(events)
    }
    /// Called by host only after current range/line-of-sight/target checks pass.
    pub fn resolve_self(&mut self, s: Spell) -> bool {
        if !matches!(self.job, Some(Job::WhiteMage | Job::RedMage | Job::Paladin)) {
            return false;
        }
        match s {
            Spell::ProtectIV => self.buffs[0] = crate::support_magic::duration(s),
            Spell::ShellIV => self.buffs[1] = crate::support_magic::duration(s),
            _ => return false,
        }
        true
    }
    /// Dispel removes one saved Protect/Shell effect. When both are active the
    /// already-consumed control-magic roll chooses which effect is removed.
    pub fn dispel(&mut self, roll: u16) -> Option<Spell> {
        let protect = self.buffs[0] > 0;
        let shell = self.buffs[1] > 0;
        let slot = match (protect, shell) {
            (false, false) => return None,
            (true, false) => 0,
            (false, true) => 1,
            (true, true) => usize::from(roll % 2),
        };
        self.buffs[slot] = 0;
        Some(if slot == 0 {
            Spell::ProtectIV
        } else {
            Spell::ShellIV
        })
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate_record()?;
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            return Ok(b);
        }
        b[..8].copy_from_slice(b"FFXIMAAT");
        let paladin = self.job == Some(Job::Paladin);
        let dark_knight = self.job == Some(Job::DarkKnight);
        let ranger = self.job == Some(Job::Ranger);
        let samurai = self.job == Some(Job::Samurai);
        let beastmaster = self.job == Some(Job::Beastmaster);
        let dragoon = self.job == Some(Job::Dragoon);
        let summoner = self.job == Some(Job::Summoner);
        let bard = self.job == Some(Job::Bard);
        let ninja = self.job == Some(Job::Ninja);
        let blue = self.job == Some(Job::BlueMage);
        let corsair = self.job == Some(Job::Corsair);
        let dancer = self.job == Some(Job::Dancer);
        let scholar = self.job == Some(Job::Scholar);
        b[8..12].copy_from_slice(
            &(if scholar {
                14u32
            } else if dancer {
                13u32
            } else if corsair {
                12u32
            } else if blue {
                11u32
            } else if ninja {
                10u32
            } else if bard {
                9u32
            } else if summoner {
                8u32
            } else if dragoon {
                7u32
            } else if beastmaster {
                6u32
            } else if samurai {
                5u32
            } else if ranger {
                4u32
            } else if dark_knight {
                3u32
            } else if paladin {
                2u32
            } else {
                1u32
            })
            .to_le_bytes(),
        );
        b[12..20].copy_from_slice(
            &(if scholar {
                scholar_identity()
            } else if dancer {
                dancer_identity()
            } else if corsair {
                corsair_identity()
            } else if blue {
                blue_identity()
            } else if ninja {
                ninja_identity()
            } else if bard {
                bard_identity()
            } else if summoner {
                summoner_identity()
            } else if dragoon {
                dragoon_identity()
            } else if beastmaster {
                beastmaster_identity()
            } else if samurai {
                samurai_identity()
            } else if ranger {
                ranger_identity()
            } else if dark_knight {
                dark_knight_identity()
            } else if paladin {
                paladin_identity()
            } else {
                identity()
            })
            .to_le_bytes(),
        );
        b[20] = self.job.map_or(0, |j| j as u8);
        b[21] = self.next;
        b[22] = self.technique.map_or(0, |t| t as u8);
        b[24..28].copy_from_slice(&self.attempt.to_le_bytes());
        b[28..40].copy_from_slice(&self.special.encode()?);
        for (at, n) in [
            (40, self.mp),
            (42, self.think),
            (44, self.aftercast),
            (46, self.hp),
        ] {
            b[at..at + 2].copy_from_slice(&n.to_le_bytes());
        }
        if let Some(c) = self.cast {
            b[48..50].copy_from_slice(&(c.spell as u16).to_le_bytes());
            b[50..52].copy_from_slice(&c.remaining.to_le_bytes());
            b[52] = u8::from(c.quick);
        }
        for (i, n) in self.recasts[..10].iter().copied().enumerate() {
            b[56 + i * 2..58 + i * 2].copy_from_slice(&n.to_le_bytes());
        }
        for (i, n) in self.buffs.into_iter().enumerate() {
            b[76 + i * 4..80 + i * 4].copy_from_slice(&n.to_le_bytes());
        }
        b[84..86].copy_from_slice(&self.sleep.to_le_bytes());
        for (i, n) in self.recasts[10..15].iter().copied().enumerate() {
            b[86 + i * 2..88 + i * 2].copy_from_slice(&n.to_le_bytes());
        }
        b[96..98].copy_from_slice(&self.recasts[15].to_le_bytes());
        b[98..100].copy_from_slice(&self.recasts[16].to_le_bytes());
        b[100..102].copy_from_slice(&self.recasts[17].to_le_bytes());
        b[102] = u8::from(self.paladin_special_used);
        b[103..105].copy_from_slice(&self.invincible.to_le_bytes());
        b[105] = u8::from(self.dark_knight_special_used);
        b[106..108].copy_from_slice(&self.blood_weapon.to_le_bytes());
        b[108..110].copy_from_slice(&self.recasts[18].to_le_bytes());
        b[110] = self.ranger_quiver;
        b[111] = self.ranger_aim_kind;
        b[112..114].copy_from_slice(&self.ranger_aim.to_le_bytes());
        b[114] = u8::from(self.ranger_special_used);
        b[115] = u8::from(self.samurai_special_used);
        b[116..118].copy_from_slice(&self.samurai_tp.to_le_bytes());
        b[118] = self.samurai_strike;
        b[119..121].copy_from_slice(&self.samurai_aim.to_le_bytes());
        b[121] = self.samurai_paid;
        b[122..126].copy_from_slice(&self.beastmaster_pet_generation.to_le_bytes());
        b[126] = u8::from(self.beastmaster_familiar_used);
        b[127] = u8::from(self.beastmaster_pet_defeated);
        b[128..132].copy_from_slice(&self.beastmaster_familiar_remaining.to_le_bytes());
        b[132..136].copy_from_slice(&self.dragoon_pet_generation.to_le_bytes());
        b[136] = u8::from(self.dragoon_pet_defeated);
        b[137] = u8::from(self.dragoon_surge_used);
        for (at, value) in [
            (138, self.dragoon_surge_remaining),
            (140, self.dragoon_jump),
            (142, self.dragoon_high_jump),
            (144, self.dragoon_super_jump),
            (146, self.dragoon_airborne),
            (148, self.dragoon_surge_strength),
        ] {
            b[at..at + 2].copy_from_slice(&value.to_le_bytes());
        }
        if summoner {
            b[132..136].copy_from_slice(&self.summoner_pet_generation.to_le_bytes());
            b[136] = u8::from(self.summoner_pet_defeated);
            b[137] = u8::from(self.summoner_flow_used);
            b[138..140].copy_from_slice(&self.summoner_flow_remaining.to_le_bytes());
            b[140..142].copy_from_slice(&self.summoner_rage.to_le_bytes());
            b[142..144].copy_from_slice(&self.summoner_ward.to_le_bytes());
            b[144..146].copy_from_slice(&self.summoner_pact.to_le_bytes());
            b[146..148].copy_from_slice(&self.summoner_pact_mp.to_le_bytes());
        }
        if blue {
            b[136] = u8::from(self.blue_azure_used);
            b[138..140].copy_from_slice(&self.blue_azure.to_le_bytes());
        }
        if corsair {
            b[137] = u8::from(self.corsair_wild_card_used);
        }
        if dancer {
            b[150] = u8::from(self.dancer_trance_used);
        }
        if scholar {
            b[151] = u8::from(self.scholar_tabula_used);
        }
        if ninja {
            b[136] = self.ninja_shadows;
            b[137] = u8::from(self.ninja_mijin_used);
            b[138..140].copy_from_slice(&self.ninja_utsusemi_recast.to_le_bytes());
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid Maat record extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        let n = |at| u16::from_le_bytes(b[at..at + 2].try_into().unwrap());
        let u = |at| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        let record_identity = u64::from_le_bytes(b[12..20].try_into().unwrap());
        let revision = u(8);
        if &b[..8] != b"FFXIMAAT"
            || !matches!(revision, 1..=14)
            || revision == 2 && record_identity != paladin_identity()
            || revision == 3 && record_identity != dark_knight_identity()
            || revision == 4 && record_identity != ranger_identity()
            || revision == 5 && record_identity != samurai_identity()
            || revision == 6 && record_identity != beastmaster_identity()
            || revision == 7 && record_identity != dragoon_identity()
            || revision == 8 && record_identity != summoner_identity()
            || revision == 9 && record_identity != bard_identity()
            || revision == 10 && record_identity != ninja_identity()
            || revision == 11 && record_identity != blue_identity()
            || revision == 12 && record_identity != corsair_identity()
            || revision == 13 && record_identity != dancer_identity()
            || revision == 14 && record_identity != scholar_identity()
            || revision == 1
                && ![
                    identity(),
                    blm_drain_identity(),
                    blm_aspir_identity(),
                    rdm_aspir_identity(),
                    pre_signature_identity(),
                    holy_policy_identity(),
                    pre_holy_policy_identity(),
                    previous_identity(),
                    legacy_identity(),
                ]
                .contains(&record_identity)
            || b[52] > 1
            || b[102] > 1
            || b[105] > 1
            || b[114] > 1
            || b[115] > 1
            || b[126] > 1
            || b[127] > 1
            || revision != 10 && b[136] > 1
            || b[137] > 1
            || b[150] > 1
            || b[151] > 1
        {
            return Err("Unknown Maat record/revision; preserve save".into());
        }
        if revision == 1
            && record_identity != identity()
            && (record_identity != blm_drain_identity() && b[98..102] != [0, 0, 0, 0]
                || record_identity == blm_drain_identity() && b[100..102] != [0, 0])
        {
            return Err("Unexpected legacy Maat recast bytes; preserve save".into());
        }
        let mut s = Self {
            enabled: true,
            job: if b[20] == 0 {
                None
            } else {
                Some(Job::decode(b[20])?)
            },
            attempt: u(24),
            special: Actor::decode(&b[28..40])?,
            mp: n(40),
            think: n(42),
            aftercast: n(44),
            hp: n(46),
            next: b[21],
            technique: Technique::decode(b[22])?,
            paladin_special_used: b[102] != 0,
            invincible: n(103),
            dark_knight_special_used: b[105] != 0,
            blood_weapon: n(106),
            ranger_quiver: b[110],
            ranger_aim_kind: b[111],
            ranger_aim: n(112),
            ranger_special_used: b[114] != 0,
            samurai_special_used: b[115] != 0,
            samurai_tp: n(116),
            samurai_strike: b[118],
            samurai_aim: n(119),
            samurai_paid: b[121],
            beastmaster_pet_generation: u(122),
            beastmaster_familiar_used: b[126] != 0,
            beastmaster_pet_defeated: b[127] != 0,
            beastmaster_familiar_remaining: u(128),
            dragoon_pet_generation: if matches!(revision, 8 | 10 | 11 | 12 | 13 | 14) {
                0
            } else {
                u(132)
            },
            dragoon_pet_defeated: if matches!(revision, 8 | 10 | 11 | 12 | 13 | 14) {
                false
            } else {
                b[136] != 0
            },
            dragoon_surge_used: if matches!(revision, 8 | 10 | 11 | 12 | 13 | 14) {
                false
            } else {
                b[137] != 0
            },
            dragoon_surge_remaining: if matches!(revision, 8 | 10 | 11 | 12 | 13 | 14) {
                0
            } else {
                n(138)
            },
            dragoon_jump: if matches!(revision, 8 | 10 | 11 | 12 | 13 | 14) {
                0
            } else {
                n(140)
            },
            dragoon_high_jump: if matches!(revision, 8 | 10 | 11 | 12 | 13 | 14) {
                0
            } else {
                n(142)
            },
            dragoon_super_jump: if matches!(revision, 8 | 10 | 11 | 12 | 13 | 14) {
                0
            } else {
                n(144)
            },
            dragoon_airborne: if matches!(revision, 8 | 10 | 11 | 12 | 13 | 14) {
                0
            } else {
                n(146)
            },
            dragoon_surge_strength: if matches!(revision, 8 | 10 | 11 | 12 | 13 | 14) {
                0
            } else {
                n(148)
            },
            summoner_pet_generation: if revision == 8 { u(132) } else { 0 },
            summoner_pet_defeated: revision == 8 && b[136] != 0,
            summoner_flow_used: revision == 8 && b[137] != 0,
            summoner_flow_remaining: if revision == 8 { n(138) } else { 0 },
            summoner_rage: if revision == 8 { n(140) } else { 0 },
            summoner_ward: if revision == 8 { n(142) } else { 0 },
            summoner_pact: if revision == 8 { n(144) } else { 0 },
            summoner_pact_mp: if revision == 8 { n(146) } else { 0 },
            ninja_shadows: if revision == 10 { b[136] } else { 0 },
            ninja_mijin_used: revision == 10 && b[137] != 0,
            ninja_utsusemi_recast: if revision == 10 { n(138) } else { 0 },
            blue_azure_used: revision == 11 && b[136] != 0,
            blue_azure: if revision == 11 { n(138) } else { 0 },
            corsair_wild_card_used: revision == 12 && b[137] != 0,
            dancer_trance_used: revision == 13 && b[150] != 0,
            scholar_tabula_used: revision == 14 && b[151] != 0,
            cast: if n(48) == 0 {
                None
            } else {
                Some(Cast {
                    spell: Spell::decode(n(48))?,
                    remaining: n(50),
                    quick: b[52] != 0,
                })
            },
            recasts: std::array::from_fn(|i| {
                if i == 18 {
                    n(108)
                } else if i < 10 {
                    n(56 + i * 2)
                } else {
                    if i < 15 {
                        n(86 + (i - 10) * 2)
                    } else if i == 15 {
                        n(96)
                    } else if revision == 3
                        || record_identity == identity()
                        || record_identity == blm_drain_identity()
                    {
                        if i == 16 {
                            n(98)
                        } else {
                            n(100)
                        }
                    } else {
                        0
                    }
                }
            }),
            buffs: [u(76), u(80)],
            sleep: n(84),
        };
        s.validate_record()?;
        let mut canonical = s.encode()?;
        if revision == 1 && b[12..20] != identity().to_le_bytes() {
            canonical[12..20].copy_from_slice(&b[12..20]);
        }
        if canonical.as_slice() != b {
            return Err("Noncanonical Maat record/reserved bytes".into());
        }
        // v39's BLM rotation began at Fire III. Aspir was inserted before it
        // in v40, so advance that saved cursor once to preserve the next spell.
        if record_identity == rdm_aspir_identity() && s.job == Some(Job::BlackMage) {
            if s.next >= BLM.len() as u8 - 1 {
                return Err("Invalid legacy Black Mage Maat rotation cursor".into());
            }
            s.next += 1;
        }
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn samurai_maat_plague_drains_real_tp_and_cannot_create_extra_strikes() {
        let mut duel = Duel::default();
        duel.start(Job::Samurai, 1).unwrap();
        let mut c = context(Job::Samurai);
        c.hp = c.max_hp / 2;
        duel.tick(c).unwrap();
        assert_eq!(duel.drain_samurai_tp(700), 700);
        assert_eq!(duel.samurai_tp(), 1300);
        duel = Duel::decode(&duel.encode().unwrap()).unwrap();
        let mut strikes = Vec::new();
        for _ in 0..SAMURAI_CYCLE * 5 {
            for event in duel.tick(c).unwrap() {
                if let Event::SamuraiStrike { strike } = event {
                    strikes.push(strike);
                }
            }
        }
        assert_eq!(strikes, [1, 2]);
        assert_eq!(duel.samurai_tp(), 300);
        assert_eq!(duel.drain_samurai_tp(1000), 300);
        assert_eq!(duel.samurai_tp(), 0);
        assert_eq!(duel.drain_samurai_tp(100), 0);
        duel.validate_record().unwrap();
        let mut other = Duel::default();
        other.start(Job::Ranger, 1).unwrap();
        assert_eq!(other.drain_samurai_tp(100), 0);
    }
    #[test]
    fn samurai_maat_finite_meikyo_pays_each_aim_and_preserves_interrupted_cost() {
        let mut duel = Duel::default();
        duel.start(Job::Samurai, 1).unwrap();
        let mut c = context(Job::Samurai);
        c.hp = c.max_hp / 2;
        c.silenced = true;
        assert_eq!(
            duel.tick(c).unwrap(),
            vec![Event::MeikyoShisui, Event::SamuraiAim { strike: 1 }]
        );
        assert_eq!(duel.samurai_tp(), 2000);
        assert_eq!(duel.samurai_aim(), Some((1, SAMURAI_AIM)));
        let bytes = duel.encode().unwrap();
        assert_eq!(&bytes[8..12], &5u32.to_le_bytes());
        assert_eq!(&bytes[110..115], &[0; 5]);
        duel = Duel::decode(&bytes).unwrap();
        c.stunned = true;
        assert_eq!(
            duel.tick(c).unwrap(),
            vec![Event::SamuraiInterrupted { strike: 1 }]
        );
        assert_eq!(duel.samurai_tp(), 2000);
        c.stunned = false;
        let mut strikes = Vec::new();
        let mut starts = Vec::new();
        for _ in 0..SAMURAI_CYCLE * 4 {
            for event in duel.tick(c).unwrap() {
                match event {
                    Event::SamuraiAim { strike } => starts.push(strike),
                    Event::SamuraiStrike { strike } => strikes.push(strike),
                    other => panic!("unexpected Samurai action {other:?}"),
                }
            }
            duel = Duel::decode(&duel.encode().unwrap()).unwrap();
        }
        assert_eq!(starts, [2, 3]);
        assert_eq!(strikes, [2, 3]);
        assert_eq!(duel.samurai_tp(), 0);
        assert!(duel.samurai_aim().is_none());
        assert!(duel.casting().is_none());
        assert_eq!(duel.mp(), 0);
        assert_eq!(
            (
                samurai_strike_damage(1),
                samurai_strike_damage(2),
                samurai_strike_damage(3)
            ),
            (160, 180, 210)
        );
        for byte in [115, 116, 118, 119, 121] {
            let mut forged = bytes;
            forged[byte] = 255;
            assert!(Duel::decode(&forged).is_err(), "Samurai byte{byte}");
        }
        let mut forged = bytes;
        forged[8..12].copy_from_slice(&4u32.to_le_bytes());
        forged[12..20].copy_from_slice(&ranger_identity().to_le_bytes());
        assert!(Duel::decode(&forged).is_err());
        duel.retire();
        duel.start(Job::Samurai, 2).unwrap();
        c.attempt = 2;
        assert_eq!(
            duel.tick(c).unwrap(),
            vec![Event::MeikyoShisui, Event::SamuraiAim { strike: 1 }]
        );
    }
    #[test]
    fn samurai_maat_pending_strike_restores_and_loses_range_without_refund() {
        let mut duel = Duel::default();
        duel.start(Job::Samurai, 1).unwrap();
        let mut c = context(Job::Samurai);
        c.hp = c.max_hp / 2;
        duel.tick(c).unwrap();
        for _ in 0..7 {
            assert!(duel.tick(c).unwrap().is_empty());
        }
        let bytes = duel.encode().unwrap();
        duel = Duel::decode(&bytes).unwrap();
        let remaining = duel.samurai_aim().unwrap().1;
        for _ in 0..remaining - 1 {
            assert!(duel.tick(c).unwrap().is_empty());
            assert_eq!(duel.samurai_tp(), 2000);
        }
        assert_eq!(
            duel.tick(c).unwrap(),
            vec![Event::SamuraiStrike { strike: 1 }]
        );
        assert_eq!(duel.samurai_tp(), 2000);
        for _ in 0..SAMURAI_CYCLE {
            if duel.samurai_aim().is_some() {
                break;
            }
            duel.tick(c).unwrap();
        }
        assert_eq!(duel.samurai_tp(), 1000);
        c.in_range = false;
        assert_eq!(
            duel.tick(c).unwrap(),
            vec![Event::SamuraiInterrupted { strike: 2 }]
        );
        assert_eq!(duel.samurai_tp(), 1000);
        for job in [Job::Warrior, Job::Paladin, Job::DarkKnight, Job::Ranger] {
            let mut old = Duel::default();
            old.start(job, 1).unwrap();
            let b = old.encode().unwrap();
            assert_eq!(&b[115..], &[0; RECORD_SIZE - 115]);
            assert_eq!(Duel::decode(&b).unwrap().encode().unwrap(), b);
        }
    }
    #[test]
    fn ranger_maat_paid_aim_continues_once_and_interruption_never_refunds() {
        let mut duel = Duel::default();
        duel.start(Job::Ranger, 1).unwrap();
        let mut c = context(Job::Ranger);
        c.silenced = true;
        for _ in 0..179 {
            assert!(duel.tick(c).unwrap().is_empty());
        }
        assert_eq!(
            duel.tick(c).unwrap(),
            vec![Event::RangedAim { eagle_eye: false }]
        );
        assert_eq!(duel.ranger_quiver(), 23);
        let saved = duel.encode().unwrap();
        assert_eq!(&saved[8..12], &4u32.to_le_bytes());
        duel = Duel::decode(&saved).unwrap();
        for _ in 0..RANGER_AIM - 1 {
            assert!(duel.tick(c).unwrap().is_empty());
        }
        assert_eq!(
            duel.tick(c).unwrap(),
            vec![Event::RangedShot { eagle_eye: false }]
        );
        assert_eq!(duel.ranger_quiver(), 23);
        assert!(duel.ranger_aim().is_none());
        for _ in 0..RANGER_SHOT_CYCLE {
            if duel.ranger_aim().is_some() {
                break;
            }
            duel.tick(c).unwrap();
        }
        assert_eq!(duel.ranger_quiver(), 22);
        c.stunned = true;
        assert_eq!(
            duel.tick(c).unwrap(),
            vec![Event::RangedInterrupted { eagle_eye: false }]
        );
        assert_eq!(duel.ranger_quiver(), 22);
        assert!(duel.ranger_aim().is_none());
        assert!(duel.casting().is_none());
        assert_eq!(duel.mp(), 0);
        let mut wrong_revision = saved;
        wrong_revision[8..12].copy_from_slice(&3u32.to_le_bytes());
        wrong_revision[12..20].copy_from_slice(&dark_knight_identity().to_le_bytes());
        assert!(Duel::decode(&wrong_revision).is_err());
        for byte in [110, 111, 112, 114, 115] {
            let mut forged = saved;
            forged[byte] = 255;
            assert!(Duel::decode(&forged).is_err(), "invalid Ranger byte {byte}");
        }
    }
    #[test]
    fn ranger_maat_eagle_eye_is_once_paid_and_ammunition_is_finite() {
        let mut duel = Duel::default();
        duel.start(Job::Ranger, 1).unwrap();
        let mut c = context(Job::Ranger);
        c.hp = c.max_hp / 2;
        assert_eq!(
            duel.tick(c).unwrap(),
            vec![Event::RangedAim { eagle_eye: true }]
        );
        assert_eq!(duel.ranger_quiver(), 23);
        c.in_range = false;
        assert_eq!(
            duel.tick(c).unwrap(),
            vec![Event::RangedInterrupted { eagle_eye: true }]
        );
        c.in_range = true;
        duel = Duel::decode(&duel.encode().unwrap()).unwrap();
        let mut normal_shots = 0;
        for _ in 0..(u32::from(RANGER_QUIVER) + 2) * u32::from(RANGER_SHOT_CYCLE + RANGER_AIM) {
            for event in duel.tick(c).unwrap() {
                match event {
                    Event::RangedShot { eagle_eye: false } => normal_shots += 1,
                    Event::RangedAim { eagle_eye: false } => {}
                    other => panic!("unexpected Ranger event: {other:?}"),
                }
            }
        }
        assert_eq!(normal_shots, 23);
        assert_eq!(duel.ranger_quiver(), 0);
        assert!(duel.ranger_aim().is_none());
        assert_eq!(ranger_shot_damage(false), 80);
        assert_eq!(ranger_shot_damage(true), 320);
        duel.retire();
        duel.start(Job::Ranger, 2).unwrap();
        c.attempt = 2;
        assert_eq!(
            duel.tick(c).unwrap(),
            vec![Event::RangedAim { eagle_eye: true }]
        );
    }

    #[test]
    fn paladin_invincible_is_once_per_attempt_physical_only_and_saved() {
        let mut duel = Duel::default();
        duel.start(Job::Paladin, 1).unwrap();
        let mut c = context(Job::Paladin);
        c.hp = c.max_hp / 2;
        c.silenced = true;
        assert_eq!(duel.tick(c).unwrap(), vec![Event::Invincible]);
        assert!(duel.invincible());
        assert_eq!(duel.physical_damage(100), 0);
        assert_eq!(duel.magic_damage(100), 100);
        let bytes = duel.encode().unwrap();
        assert_eq!(&bytes[8..12], &2u32.to_le_bytes());
        duel = Duel::decode(&bytes).unwrap();
        assert_eq!(duel.invincible_ticks(), INVINCIBLE_DURATION);
        for _ in 0..INVINCIBLE_DURATION {
            assert!(!duel.tick(c).unwrap().contains(&Event::Invincible));
        }
        assert!(!duel.invincible());
        assert_eq!(duel.physical_damage(100), 100);
        let mut forged = duel.encode().unwrap();
        forged[102] = 0;
        forged[103..105].copy_from_slice(&1u16.to_le_bytes());
        assert!(Duel::decode(&forged).is_err());
        duel.retire();
        duel.start(Job::Paladin, 2).unwrap();
        c.attempt = 2;
        assert_eq!(duel.tick(c).unwrap(), vec![Event::Invincible]);
    }

    #[test]
    fn paladin_maat_pays_for_support_cast_and_retains_interrupted_cost() {
        let mut duel = Duel::default();
        duel.start(Job::Paladin, 1).unwrap();
        let mut c = context(Job::Paladin);
        c.engaged = false;
        for _ in 0..180 {
            duel.tick(c).unwrap();
        }
        assert_eq!(duel.casting().unwrap().spell, Spell::ProtectIV);
        assert_eq!(
            duel.mp(),
            crate::limit_break::stars::PALADIN_TRIAL.mp - Spell::ProtectIV.definition().mp
        );
        let paid = duel.mp();
        duel = Duel::decode(&duel.encode().unwrap()).unwrap();
        c.stunned = true;
        assert_eq!(
            duel.tick(c).unwrap(),
            vec![Event::Interrupted(Spell::ProtectIV)]
        );
        assert_eq!(duel.mp(), paid);
        assert!(duel.casting().is_none());
        assert!(duel.recasts[index(Spell::ProtectIV)] > 0);
        let mut legacy = duel.encode().unwrap();
        legacy[8..12].copy_from_slice(&1u32.to_le_bytes());
        legacy[12..20].copy_from_slice(&identity().to_le_bytes());
        assert!(
            Duel::decode(&legacy).is_err(),
            "PLD cannot masquerade as MAAT1"
        );
    }

    #[test]
    fn paladin_extension_keeps_old_maat_records_and_rejects_unstaged_jobs() {
        let mut duel = Duel::default();
        assert!(duel.start(Job::Puppetmaster, 1).is_err());
        duel.start(Job::Warrior, 1).unwrap();
        let old = duel.encode().unwrap();
        assert_eq!(&old[8..12], &1u32.to_le_bytes());
        assert_eq!(&old[12..20], &identity().to_le_bytes());
        assert_eq!(&old[102..105], &[0; 3]);
        assert_eq!(Duel::decode(&old).unwrap().encode().unwrap(), old);
    }

    #[test]
    fn dark_knight_blood_weapon_heals_only_actual_damage_and_is_once_saved() {
        let mut duel = Duel::default();
        duel.start(Job::DarkKnight, 1).unwrap();
        let mut c = context(Job::DarkKnight);
        c.hp = c.max_hp / 2;
        c.silenced = true;
        assert_eq!(duel.tick(c).unwrap(), vec![Event::BloodWeapon]);
        assert!(duel.blood_weapon());
        assert_eq!(duel.blood_weapon_heal(0, 100), 0);
        assert_eq!(duel.blood_weapon_heal(90, 25), 25);
        let bytes = duel.encode().unwrap();
        assert_eq!(&bytes[8..12], &3u32.to_le_bytes());
        duel = Duel::decode(&bytes).unwrap();
        for _ in 0..BLOOD_WEAPON_DURATION {
            assert!(!duel.tick(c).unwrap().contains(&Event::BloodWeapon));
        }
        assert!(!duel.blood_weapon());
        assert_eq!(duel.blood_weapon_heal(90, 100), 0);
        let mut forged = duel.encode().unwrap();
        forged[105] = 0;
        forged[106..108].copy_from_slice(&1u16.to_le_bytes());
        assert!(Duel::decode(&forged).is_err());
        duel.retire();
        duel.start(Job::DarkKnight, 2).unwrap();
        c.attempt = 2;
        assert_eq!(duel.tick(c).unwrap(), vec![Event::BloodWeapon]);
    }

    #[test]
    fn dark_knight_maat_dark_cast_pays_once_and_interruption_retains_cost() {
        let mut duel = Duel::default();
        duel.start(Job::DarkKnight, 1).unwrap();
        let mut c = context(Job::DarkKnight);
        for _ in 0..180 {
            duel.tick(c).unwrap();
        }
        assert_eq!(duel.casting().unwrap().spell, Spell::Drain);
        let paid = duel.mp();
        assert_eq!(
            paid,
            crate::limit_break::stars::DARK_KNIGHT_TRIAL.mp - Spell::Drain.definition().mp
        );
        duel = Duel::decode(&duel.encode().unwrap()).unwrap();
        c.stunned = true;
        assert_eq!(
            duel.tick(c).unwrap(),
            vec![Event::Interrupted(Spell::Drain)]
        );
        assert_eq!(duel.mp(), paid);
        assert!(duel.casting().is_none());
        assert_eq!(Duel::decode(&duel.encode().unwrap()).unwrap(), duel);
    }

    fn context(job: Job) -> Context {
        let t = crate::limit_break::stars::trial(job);
        Context {
            job,
            attempt: 1,
            engaged: true,
            running: true,
            hp: t.hp,
            max_hp: t.hp,
            asleep: false,
            silenced: false,
            stunned: false,
            in_range: true,
            player_asleep: false,
        }
    }
    #[test]
    fn stun_interrupts_a_maat_spell_and_prevents_new_actions() {
        let (mut duel, mut ctx) = begin(Job::BlackMage);
        let mut started_cast = false;
        for _ in 0..2_000 {
            if duel
                .tick(ctx)
                .unwrap()
                .iter()
                .any(|event| matches!(event, Event::Cast(_)))
            {
                started_cast = true;
                break;
            }
        }
        assert!(started_cast);
        ctx.stunned = true;
        let interrupted = duel.tick(ctx).unwrap();
        assert!(interrupted
            .iter()
            .any(|event| matches!(event, Event::Interrupted(_))));
        assert!(duel.casting().is_none());
        for _ in 0..120 {
            assert!(duel.tick(ctx).unwrap().is_empty());
        }
        ctx.stunned = false;
        assert!(duel.tick(ctx).is_ok());
    }
    fn begin(job: Job) -> (Duel, Context) {
        let mut d = Duel::default();
        d.start(job, 1).unwrap();
        (d, context(job))
    }
    #[test]
    fn maat_dispel_removes_exactly_one_saved_beneficial_effect() {
        let (mut d, _) = begin(Job::RedMage);
        assert!(d.resolve_self(Spell::ProtectIV));
        assert!(d.resolve_self(Spell::ShellIV));
        let removed = d.dispel(1).unwrap();
        assert_eq!(removed, Spell::ShellIV);
        assert_eq!(
            d.buffs,
            [crate::support_magic::duration(Spell::ProtectIV), 0]
        );
        let bytes = d.encode().unwrap();
        assert_eq!(Duel::decode(&bytes).unwrap().buffs, d.buffs);
        let mut prior = bytes;
        prior[12..20].copy_from_slice(&legacy_identity().to_le_bytes());
        assert_eq!(Duel::decode(&prior).unwrap().buffs, d.buffs);
        assert_eq!(d.dispel(0), Some(Spell::ProtectIV));
        assert_eq!(d.dispel(0), None);
    }
    #[test]
    fn six_specials_use_shared_paid_timers_and_specific_effects_once() {
        validate_definition().unwrap();
        for j in Job::ALL {
            let (mut d, mut c) = begin(j);
            c.hp = c.max_hp / 2;
            let events = d.tick(c).unwrap();
            let a = Ability::ALL[j as usize - 1];
            assert_eq!(events, vec![Event::Special(a)]);
            assert_eq!(d.special().recast(), crate::special_abilities::RECAST);
            assert_eq!(d.special().remaining(), a.duration());
            let saved = d.encode().unwrap();
            assert_eq!(Duel::decode(&saved).unwrap(), d);
            assert!(!d
                .tick(c)
                .unwrap()
                .iter()
                .any(|e| matches!(e, Event::Special(_))));
            match j {
                Job::Warrior => assert_eq!(d.special().melee(100), 150),
                Job::Monk => assert_eq!(d.special().cycle(240), 60),
                Job::Thief => assert!(d.special().dodges_melee()),
                Job::BlackMage => assert!(d.special().manafont()),
                Job::RedMage => assert!(d.special().chainspell()),
                _ => {}
            }
            assert!(d.start(j, 1).is_err());
            c.running = false;
            d.tick(c).unwrap();
            assert_eq!(d.special().remaining(), 0);
            assert!(d.special().recast() > 0);
            d.retire();
            assert_eq!(d.job(), None);
            assert_eq!(Duel::decode(&d.encode().unwrap()).unwrap(), d);
            assert!(d.start(j, 1).is_err());
            d.start(j, 2).unwrap();
            assert!(d.validate(Some(j), 1, true, true).is_err());
        }
    }
    #[test]
    fn melee_signatures_telegraph_persist_and_boost_one_complete_attack_round() {
        validate_definition().unwrap();
        for (job, technique, percent) in [
            (Job::Warrior, Technique::WarriorHeavy, 160),
            (Job::Monk, Technique::MonkFlurry, 130),
            (Job::Thief, Technique::ThiefPiercing, 145),
        ] {
            let (mut duel, mut context) = begin(job);
            context.silenced = true;
            for _ in 0..179 {
                assert!(duel.tick(context).unwrap().is_empty());
            }
            assert_eq!(
                duel.tick(context).unwrap(),
                vec![Event::Technique(technique)]
            );
            assert_eq!(duel.melee_damage_percent(100), percent);
            let mut restored = Duel::decode(&duel.encode().unwrap()).unwrap();
            assert_eq!(restored, duel);
            assert!(restored.tick(context).unwrap().is_empty());
            assert!(restored.consume_technique());
            assert_eq!(restored.melee_damage_percent(100), 100);
            assert!(!restored.consume_technique());
            assert_eq!(Duel::decode(&restored.encode().unwrap()).unwrap(), restored);
        }
        let (mut passive, mut context) = begin(Job::Warrior);
        context.engaged = false;
        for _ in 0..900 {
            assert!(passive.tick(context).unwrap().is_empty());
        }
        assert_eq!(passive.melee_damage_percent(100), 100);
    }
    #[test]
    fn prior_maat_records_without_melee_signatures_remain_readable() {
        let (duel, _) = begin(Job::Thief);
        let mut old = duel.encode().unwrap();
        old[12..20].copy_from_slice(&pre_signature_identity().to_le_bytes());
        assert_eq!(Duel::decode(&old).unwrap(), duel);
    }
    #[test]
    fn prior_rdm_aspir_policy_records_remain_readable_after_bluemage_aspir() {
        let (duel, _) = begin(Job::RedMage);
        let mut old = duel.encode().unwrap();
        old[12..20].copy_from_slice(&rdm_aspir_identity().to_le_bytes());
        assert_eq!(Duel::decode(&old).unwrap(), duel);
    }
    #[test]
    fn prior_blm_rotation_cursor_keeps_its_next_spell_after_aspir_is_inserted() {
        let (duel, context) = begin(Job::BlackMage);
        let mut old = duel.encode().unwrap();
        old[12..20].copy_from_slice(&rdm_aspir_identity().to_le_bytes());
        let migrated = Duel::decode(&old).unwrap();
        assert_eq!(migrated.next, 1);
        assert_eq!(BLM[migrated.next as usize], Spell::FireIII);
        assert_eq!(context.job, Job::BlackMage);
        assert_eq!(migrated.job(), Some(Job::BlackMage));
        old[98] = 1;
        assert!(Duel::decode(&old).is_err());
    }
    #[test]
    fn v40_and_v41_maat_records_migrate_with_their_existing_blm_actions() {
        let (duel, _) = begin(Job::BlackMage);
        let mut v40 = duel.encode().unwrap();
        v40[12..20].copy_from_slice(&blm_aspir_identity().to_le_bytes());
        assert_eq!(Duel::decode(&v40).unwrap(), duel);

        let (mut drain, context) = begin(Job::BlackMage);
        drain.prepare_drain_test_cast();
        assert_eq!(
            drain.tick(context).unwrap(),
            vec![Event::Cast(Spell::Drain)]
        );
        let mut v41 = drain.encode().unwrap();
        v41[12..20].copy_from_slice(&blm_drain_identity().to_le_bytes());
        assert_eq!(Duel::decode(&v41).unwrap(), drain);
        v41[100] = 1;
        assert!(Duel::decode(&v41).is_err());

        let (mut sleep, _) = begin(Job::BlackMage);
        sleep.cast = Some(Cast {
            spell: Spell::Sleep,
            remaining: 30,
            quick: false,
        });
        sleep.recasts[index(Spell::Sleep)] = Spell::Sleep.definition().recast_ticks;
        let mut v41_sleep = sleep.encode().unwrap();
        v41_sleep[12..20].copy_from_slice(&blm_drain_identity().to_le_bytes());
        assert_eq!(Duel::decode(&v41_sleep).unwrap(), sleep);
    }
    #[test]
    fn mana_spells_pay_real_costs_and_restart_never_duplicates_an_impact() {
        let (mut d, mut c) = begin(Job::BlackMage);
        for _ in 0..180 {
            d.tick(c).unwrap();
        }
        assert_eq!(d.casting().unwrap().spell, Spell::Aspir);
        assert_eq!(
            d.mp(),
            crate::limit_break::stars::trial(c.job).mp - Spell::Aspir.definition().mp
        );
        let mut restored = Duel::decode(&d.encode().unwrap()).unwrap();
        let remaining = d.casting().unwrap().remaining;
        let mut hits = 0;
        for _ in 0..remaining {
            let e = d.tick(c).unwrap();
            assert_eq!(e, restored.tick(c).unwrap());
            hits += e.iter().filter(|e| matches!(e, Event::Impact(_))).count();
        }
        assert_eq!(hits, 1);
        assert!(d.casting().is_none());
        for _ in 0..30 {
            assert!(!d
                .tick(c)
                .unwrap()
                .iter()
                .any(|e| matches!(e, Event::Impact(_))));
        }
        // Admission/preparation is passive, not a source of unprovoked damage.
        let (mut passive, mut pc) = begin(Job::BlackMage);
        pc.engaged = false;
        for _ in 0..1200 {
            assert!(passive.tick(pc).unwrap().is_empty());
        }
        assert_eq!(passive.mp(), crate::limit_break::stars::trial(pc.job).mp);
        c.attempt = 2;
        assert!(d.tick(c).is_err());
    }
    #[test]
    fn red_mage_maat_aspir_restoration_stops_at_the_trial_mp_cap() {
        let (mut duel, _) = begin(Job::RedMage);
        let cap = crate::limit_break::stars::trial(Job::RedMage).mp;
        duel.mp = cap - 7;
        assert_eq!(duel.absorb_mp(30), 7);
        assert_eq!(duel.mp(), cap);
        assert_eq!(duel.absorb_mp(30), 0);
        assert_eq!(Duel::decode(&duel.encode().unwrap()).unwrap(), duel);
    }
    #[test]
    fn black_mage_drain_is_paid_rotated_and_resumes_with_its_reserved_recast() {
        let (mut duel, context) = begin(Job::BlackMage);
        duel.prepare_drain_test_cast();
        assert_eq!(duel.tick(context).unwrap(), vec![Event::Cast(Spell::Drain)]);
        assert_eq!(
            duel.mp(),
            crate::limit_break::stars::trial(Job::BlackMage).mp - Spell::Drain.definition().mp
        );
        let encoded = duel.encode().unwrap();
        assert_eq!(
            u16::from_le_bytes(encoded[98..100].try_into().unwrap()),
            3600
        );
        let mut restored = Duel::decode(&encoded).unwrap();
        let remaining = duel.casting().unwrap().remaining;
        let mut impacts = 0;
        for _ in 0..remaining {
            let events = duel.tick(context).unwrap();
            assert_eq!(events, restored.tick(context).unwrap());
            impacts += events
                .iter()
                .filter(|event| **event == Event::Impact(Spell::Drain))
                .count();
        }
        assert_eq!(impacts, 1);
        assert!(duel.tick(context).unwrap().is_empty());
        assert!(restored.tick(context).unwrap().is_empty());
        assert_eq!(duel, restored);
        assert_eq!(Duel::decode(&duel.encode().unwrap()).unwrap(), duel);
    }
    #[test]
    fn black_mage_sleep_ii_uses_its_paid_recast_and_long_sleep_record() {
        let (mut duel, context) = begin(Job::BlackMage);
        duel.prepare_sleep_ii_test_cast();
        assert_eq!(
            duel.tick(context).unwrap(),
            vec![Event::Cast(Spell::SleepII)]
        );
        assert_eq!(
            duel.mp(),
            crate::limit_break::stars::trial(Job::BlackMage).mp - Spell::SleepII.definition().mp
        );
        let encoded = duel.encode().unwrap();
        assert_eq!(
            u16::from_le_bytes(encoded[100..102].try_into().unwrap()),
            Spell::SleepII.definition().recast_ticks
        );
        let mut restored = Duel::decode(&encoded).unwrap();
        assert_eq!(restored, duel);
        duel.sleep_player_for(Spell::SleepII);
        let encoded = duel.encode().unwrap();
        assert_eq!(Duel::decode(&encoded).unwrap(), duel);
        assert_eq!(
            duel.sleep_ticks(),
            crate::control_magic::duration(Spell::SleepII)
        );
        assert_ne!(duel, restored);
        restored.sleep_player_for(Spell::SleepII);
        assert_eq!(Duel::decode(&restored.encode().unwrap()).unwrap(), restored);
    }
    #[test]
    fn sleep_silence_damage_and_range_preserve_paid_costs_without_free_retries() {
        let (mut d, mut c) = begin(Job::BlackMage);
        c.asleep = true;
        for _ in 0..200 {
            assert!(d.tick(c).unwrap().is_empty());
        }
        c.asleep = false;
        c.in_range = false;
        assert!(d.tick(c).unwrap().is_empty());
        assert!(d.casting().is_none());
        c.in_range = true;
        for _ in 0..180 {
            d.tick(c).unwrap();
        }
        let paid = d.mp();
        let cast = d.casting().unwrap();
        c.hp -= 1;
        assert_eq!(d.tick(c).unwrap(), vec![Event::Interrupted(cast.spell)]);
        assert_eq!(d.mp(), paid);
        assert!(d.recasts[index(cast.spell)] > 0);
        let mut font = Duel::default();
        font.start(Job::BlackMage, 1).unwrap();
        c.hp = c.max_hp / 2;
        assert!(font
            .tick(c)
            .unwrap()
            .contains(&Event::Special(Ability::Manafont)));
        let mp = font.mp();
        for _ in 0..180 {
            font.tick(c).unwrap();
        }
        assert!(font.casting().is_some());
        assert_eq!(font.mp(), mp);
        c.hp -= 1;
        assert!(!font
            .tick(c)
            .unwrap()
            .iter()
            .any(|e| matches!(e, Event::Interrupted(_))));
        c.silenced = true;
        assert!(font
            .tick(c)
            .unwrap()
            .iter()
            .any(|e| matches!(e, Event::Interrupted(_))));
        assert_eq!(font.mp(), mp);
    }
    #[test]
    fn chainspell_retains_prior_recasts_and_uses_paid_quick_cast_and_aftercast() {
        let (mut d, mut c) = begin(Job::RedMage);
        // A previously paid normal nuke must not be reset by Chainspell.
        d.recasts[index(Spell::AeroIII)] = 1000;
        d.buffs = [1000; 2];
        c.hp = c.max_hp / 2;
        assert_eq!(
            d.tick(c).unwrap(),
            vec![Event::Special(Ability::Chainspell)]
        );
        for _ in 0..180 {
            d.tick(c).unwrap();
        }
        let cast = d.casting().unwrap();
        assert_eq!(cast.spell, Spell::CureIV);
        assert_eq!(cast.remaining, 1);
        assert!(cast.quick);
        let paid = d.mp();
        assert_eq!(
            paid,
            crate::limit_break::stars::trial(c.job).mp - Spell::CureIV.definition().mp
        );
        let mut restarted = Duel::decode(&d.encode().unwrap()).unwrap();
        assert_eq!(
            restarted.tick(c).unwrap(),
            vec![Event::Impact(Spell::CureIV)]
        );
        assert_eq!(restarted.recasts[index(Spell::CureIV)], 0);
        assert!(restarted.recasts[index(Spell::AeroIII)] > 0);
        for _ in 0..AFTERCAST - 1 {
            assert!(!restarted
                .tick(c)
                .unwrap()
                .iter()
                .any(|e| matches!(e, Event::Cast(_))));
        }
        assert_eq!(restarted.mp(), paid);
        assert_eq!(restarted.tick(c).unwrap(), vec![Event::Cast(Spell::CureIV)]);
    }
    #[test]
    fn whm_and_rdm_prepare_defenses_then_cure_with_normal_resources() {
        for job in [Job::WhiteMage, Job::RedMage] {
            let (mut d, mut c) = begin(job);
            c.engaged = false;
            for _ in 0..180 {
                d.tick(c).unwrap();
            }
            assert_eq!(d.casting().unwrap().spell, Spell::ProtectIV);
            let amount = Spell::ProtectIV.definition().mp;
            assert_eq!(d.mp(), crate::limit_break::stars::trial(job).mp - amount);
            let n = d.casting().unwrap().remaining;
            for _ in 0..n {
                for e in d.tick(c).unwrap() {
                    if let Event::Impact(s) = e {
                        assert!(d.resolve_self(s));
                    }
                }
            }
            assert_eq!(
                d.defense(),
                crate::support_magic::entry(Spell::ProtectIV).potency
            );
            assert_eq!(Duel::decode(&d.encode().unwrap()).unwrap(), d);
        }
    }
    #[test]
    fn whm_maat_uses_banish_and_preserves_older_records_and_new_recasts() {
        let (mut d, c) = begin(Job::WhiteMage);
        d.buffs = [
            crate::support_magic::duration(Spell::ProtectIV),
            crate::support_magic::duration(Spell::ShellIV),
        ];
        d.think = 0;
        d.recasts[index(Spell::Banish)] = 321;
        let old = d.encode().unwrap();
        let mut prior = old;
        prior[12..20].copy_from_slice(&previous_identity().to_le_bytes());
        let decoded = Duel::decode(&prior).unwrap();
        assert_eq!(decoded, d);
        assert_eq!(
            &decoded.encode().unwrap()[12..20],
            &identity().to_le_bytes()
        );

        d.recasts[index(Spell::Banish)] = 0;
        assert_eq!(d.tick(c).unwrap(), vec![Event::Cast(Spell::Banish)]);
        assert_eq!(d.casting().unwrap().spell, Spell::Banish);
        assert_eq!(
            d.mp(),
            crate::limit_break::stars::trial(Job::WhiteMage).mp - Spell::Banish.definition().mp
        );
        let restarted = Duel::decode(&d.encode().unwrap()).unwrap();
        assert_eq!(restarted.casting(), d.casting());
        assert_eq!(
            restarted.recasts[index(Spell::Banish)],
            Spell::Banish.definition().recast_ticks
        );
    }
    #[test]
    fn whm_maat_uses_paid_holy_and_persists_its_new_recast_slot() {
        let (mut d, c) = begin(Job::WhiteMage);
        d.buffs = [
            crate::support_magic::duration(Spell::ProtectIV),
            crate::support_magic::duration(Spell::ShellIV),
        ];
        d.think = 0;
        d.next = 3;
        let mp = d.mp();
        assert_eq!(d.tick(c).unwrap(), vec![Event::Cast(Spell::Holy)]);
        assert_eq!(d.mp(), mp - Spell::Holy.definition().mp);
        assert_eq!(d.casting().unwrap().spell, Spell::Holy);

        let encoded = d.encode().unwrap();
        assert_eq!(
            u16::from_le_bytes(encoded[92..94].try_into().unwrap()),
            Spell::Holy.definition().recast_ticks
        );
        let restarted = Duel::decode(&encoded).unwrap();
        assert_eq!(restarted.casting(), d.casting());
        assert_eq!(
            restarted.recasts[index(Spell::Holy)],
            Spell::Holy.definition().recast_ticks
        );

        // Saves written with the prior source policy retain their state and are
        // adopted under the new policy on the next write.
        let mut old_identity = encoded;
        old_identity[12..20].copy_from_slice(&holy_policy_identity().to_le_bytes());
        let migrated = Duel::decode(&old_identity).unwrap();
        assert_eq!(migrated, d);
        assert_eq!(
            &migrated.encode().unwrap()[12..20],
            &identity().to_le_bytes()
        );
    }
    #[test]
    fn codecs_reject_unknown_versions_context_loss_and_noncanonical_state() {
        assert_eq!(Duel::decode(&[0; RECORD_SIZE]).unwrap(), Duel::default());
        let (d, c) = begin(Job::Monk);
        let saved = d.encode().unwrap();
        for at in [0, 8, 12, 22, 23, 52, 53, 92, 100, 159] {
            let mut b = saved;
            b[at] ^= 1;
            assert!(Duel::decode(&b).is_err(), "offset{at}");
        }
        assert!(d.validate(Some(c.job), c.attempt, true, false).is_err());
        assert!(d.validate(Some(Job::Thief), c.attempt, true, true).is_err());
        assert!(d.validate(None, c.attempt, false, true).is_err());
    }
}
