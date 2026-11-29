//! re794: the engine's merit books under retail merits.
//!
//! The engine's merit consumers read their own books (the group-2 rows of
//! `crate::merits::Book`, the per-job merit books). Once retail merits are
//! active (`crate::retail_merits::Ledger::active`) those books *mirror* the
//! retail ranks ([`project`]) instead of being spent; the mirrored ranks are
//! derived data, stripped before the frozen records are written ([`strip`])
//! and projected again when a save is read, so every older record stays
//! valid and every effect keeps its consumer. [`retire`] is the save
//! upgrade's refund of the authored spends.
use crate::merits::Book;

/// Every merit book, borrowed from a state or a snapshot (their fields share
/// names; see [`crate::retail_books`]).
pub struct Books<'a> {
    pub merits: &'a mut Book,
    pub general: &'a mut crate::merits::GeneralBook,
    pub group1: &'a mut crate::merits::Group1Book,
    pub weapon_skills: &'a mut crate::merit_weapon_skills::Book,
    pub paladin: &'a mut crate::paladin_rewards::Book,
    pub dark_knight: &'a mut crate::dark_knight_rewards::Book,
    pub ranger: &'a mut crate::ranger_rewards::Book,
    pub samurai: &'a mut crate::samurai_rewards::Book,
    pub beastmaster: &'a mut crate::beastmaster_rewards::Book,
    pub dragoon: &'a mut crate::dragoon_rewards::Book,
    pub summoner: &'a mut crate::summoner_rewards::Book,
    pub puppetmaster: &'a mut crate::puppetmaster_rewards::Book,
    pub bard: &'a mut crate::bard_knowledge::Book,
    pub ninja: &'a mut crate::ninja_runtime::Runtime,
    pub blue: &'a mut crate::blue_set::Book,
    pub corsair: &'a mut crate::corsair_rolls::Runtime,
    pub dancer: &'a mut crate::dancer::State,
    pub scholar: &'a mut crate::scholar::State,
}

/// Borrow every merit book of a value whose fields carry the state's names
/// (`authority::State`, `authority::Checkpoint`, `world_host::save::Snapshot`).
#[macro_export]
macro_rules! retail_books {
    ($s:expr) => {{
        let s = &mut *$s;
        $crate::retail_merit_books::Books {
            merits: &mut s.merits,
            general: &mut s.general_merits,
            group1: &mut s.group1_merits,
            weapon_skills: &mut s.merit_weapon_skill_book,
            paladin: &mut s.paladin_rewards,
            dark_knight: &mut s.dark_knight_rewards,
            ranger: &mut s.ranger_rewards,
            samurai: &mut s.samurai_rewards,
            beastmaster: &mut s.beastmaster_rewards,
            dragoon: &mut s.dragoon_rewards,
            summoner: &mut s.summoner_rewards,
            puppetmaster: &mut s.puppetmaster_rewards,
            bard: &mut s.bard_knowledge,
            ninja: &mut s.ninja_runtime,
            blue: &mut s.blue_book,
            corsair: &mut s.corsair_roll,
            dancer: &mut s.dancer_state,
            scholar: &mut s.scholar_state,
        }
    }};
}

/// The save upgrade's refund: the authored pool and every authored spend,
/// one merit point per authored point; the books are cleared (the authored
/// spell rows stay learned). Returns (points, authored partial EXP).
pub fn retire(b: Books) -> (u32, u32) {
    let partial = b.merits.partial();
    let mut refunded = b.merits.retire_authored();
    refunded += b.general.spent() + b.group1.spent();
    *b.general = Default::default();
    *b.group1 = Default::default();
    refunded += b.weapon_skills.learned_count() * crate::merit_weapon_skills::COST;
    *b.weapon_skills = Default::default();
    refunded += u32::from(
        b.paladin.spent()
            + b.dark_knight.spent()
            + b.ranger.spent()
            + b.samurai.spent()
            + b.beastmaster.spent()
            + b.dragoon.spent()
            + b.summoner.spent()
            + b.puppetmaster.spent()
            + b.bard.spent_group(1)
            + b.bard.spent_group(2)
            + b.ninja.merits().spent()
            + b.blue.merits_spent()
            + b.corsair.merits_spent()
            + b.dancer.merits_spent()
            + b.scholar.merits_spent(),
    );
    set_ranks(b, |_| 0);
    (refunded, partial)
}

/// Mirror the retail ranks onto the books (no-op unless retail is active).
pub fn project(b: Books) {
    if !b.merits.retail.active() {
        return;
    }
    let r = b.merits.retail;
    b.merits.project_retail();
    set_ranks(b, |key| r.rank_of(key));
}

/// Strip the mirrored ranks before the frozen records are written.
pub fn strip(b: Books) {
    if !b.merits.retail.active() {
        return;
    }
    b.merits.strip_retail();
    set_ranks(b, |_| 0);
}

/// Write `rank(key)` into every per-job book row. A book whose own invariant
/// refuses ranks yet (Puppetmaster before its starter frame) keeps what it had.
fn set_ranks(b: Books, rank: impl Fn(&str) -> u8) {
    let mut pld = *b.paladin;
    for m in crate::paladin_rewards::Merit::ALL {
        pld.set_merit_rank(m, rank(paladin_key(m)));
    }
    if pld.validate().is_ok() {
        *b.paladin = pld;
    }
    let mut drk = *b.dark_knight;
    for m in crate::dark_knight_rewards::Merit::ALL {
        drk.set_merit_rank(m, rank(dark_knight_key(m)));
    }
    if drk.validate().is_ok() {
        *b.dark_knight = drk;
    }
    let mut rng = *b.ranger;
    for m in crate::ranger_rewards::Merit::ALL {
        rng.set_merit_rank(m, rank(ranger_key(m)));
    }
    if rng.validate().is_ok() {
        *b.ranger = rng;
    }
    let mut sam = *b.samurai;
    for m in crate::samurai_rewards::Merit::ALL {
        sam.set_merit_rank(m, rank(samurai_key(m)));
    }
    if sam.validate().is_ok() {
        *b.samurai = sam;
    }
    let mut bst = *b.beastmaster;
    for m in crate::beastmaster_rewards::Merit::ALL {
        bst.set_merit_rank(m, rank(beastmaster_key(m)));
    }
    if bst.validate().is_ok() {
        *b.beastmaster = bst;
    }
    let mut drg = *b.dragoon;
    for m in crate::dragoon_rewards::Merit::ALL {
        drg.set_merit_rank(m, rank(dragoon_key(m)));
    }
    if drg.validate().is_ok() {
        *b.dragoon = drg;
    }
    let mut smn = *b.summoner;
    for m in crate::summoner_rewards::Merit::ALL {
        smn.set_merit_rank(m, rank(summoner_key(m)));
    }
    if smn.validate().is_ok() {
        *b.summoner = smn;
    }
    // Automaton Skills is one retail merit for the three automaton skills;
    // the engine's group 1 holds ten, so the three share what fits.
    let mut pup = *b.puppetmaster;
    let mut room = 10u8;
    for m in crate::puppetmaster_rewards::Merit::ALL {
        if m.group() == 1 && puppetmaster_key(m) != "automaton_skills" {
            room = room.saturating_sub(rank(puppetmaster_key(m)));
        }
    }
    for m in crate::puppetmaster_rewards::Merit::ALL {
        let mut n = rank(puppetmaster_key(m));
        if puppetmaster_key(m) == "automaton_skills" {
            n = n.min(room);
            room -= n;
        }
        pup.set_merit_rank(m, n);
    }
    if pup.validate().is_ok() {
        *b.puppetmaster = pup;
    }
    let mut brd = *b.bard;
    for m in crate::bard_knowledge::Merit::ALL {
        brd.set_merit_rank(m, bard_key(m).map_or(0, &rank));
    }
    if brd.validate().is_ok() {
        *b.bard = brd;
    }
    for m in crate::ninja_merits::Merit::ALL {
        b.ninja.set_merit_rank(m, rank(ninja_key(m)));
    }
    for m in crate::blue_set::Merit::ALL {
        b.blue.set_merit_rank(m, rank(blue_key(m)));
    }
    for m in crate::corsair_rolls::Merit::ALL {
        b.corsair.set_merit_rank(m, rank(corsair_key(m)));
    }
    let mut dnc = *b.dancer;
    for m in crate::dancer::Merit::ALL {
        dnc.set_merit_rank(m, rank(dancer_key(m)));
    }
    if dnc.validate().is_ok() {
        *b.dancer = dnc;
    }
    for m in crate::scholar::Merit::ALL {
        b.scholar.set_merit_rank(m, rank(scholar_key(m)));
    }
}

/// The LandSandBoat merit each per-job book row is.
pub fn paladin_key(m: crate::paladin_rewards::Merit) -> &'static str {
    use crate::paladin_rewards::Merit::*;
    match m {
        Fealty => "fealty",
        Chivalry => "chivalry",
        IronWill => "iron_will",
        Guardian => "guardian",
    }
}
pub fn dark_knight_key(m: crate::dark_knight_rewards::Merit) -> &'static str {
    use crate::dark_knight_rewards::Merit::*;
    match m {
        DarkSeal => "dark_seal",
        DiabolicEye => "diabolic_eye",
        MutedSoul => "muted_soul",
        DesperateBlows => "desperate_blows",
    }
}
pub fn ranger_key(m: crate::ranger_rewards::Merit) -> &'static str {
    use crate::ranger_rewards::Merit::*;
    match m {
        StealthShot => "stealth_shot",
        FlashyShot => "flashy_shot",
        Snapshot => "snapshot",
        Recycle => "recycle",
    }
}
pub fn samurai_key(m: crate::samurai_rewards::Merit) -> &'static str {
    use crate::samurai_rewards::Merit::*;
    match m {
        Shikikoyo => "shikikoyo",
        BladeBash => "blade_bash",
        Ikishoten => "ikishoten",
        Overwhelm => "overwhelm",
    }
}
pub fn dragoon_key(m: crate::dragoon_rewards::Merit) -> &'static str {
    use crate::dragoon_rewards::Merit::*;
    match m {
        AncientCircleRecast => "ancient_circle_recast",
        JumpRecast => "jump_recast",
        HighJumpRecast => "high_jump_recast",
        SuperJumpRecast => "super_jump_recast",
        SpiritLinkRecast => "spirit_link_recast",
        DeepBreathing => "deep_breathing",
        Angon => "angon",
        Empathy => "empathy",
        Strafe => "strafe_effect",
    }
}
pub fn beastmaster_key(m: crate::beastmaster_rewards::Merit) -> &'static str {
    use crate::beastmaster_rewards::Merit::*;
    match m {
        KillerEffects => "killer_effects",
        RewardRecast => "reward_recast",
        CallBeastRecast => "call_beast_recast",
        SicRecast => "sic_recast",
        TameRecast => "tame_recast",
        FeralHowl => "feral_howl",
        KillerInstinct => "killer_instinct",
        BeastAffinity => "beast_affinity",
        BeastHealer => "beast_healer",
    }
}
pub fn summoner_key(m: crate::summoner_rewards::Merit) -> &'static str {
    use crate::summoner_rewards::Merit::*;
    match m {
        PhysicalAccuracy => "avatar_physical_accuracy",
        PhysicalAttack => "avatar_physical_attack",
        MagicAccuracy => "avatar_magical_accuracy",
        MagicAttack => "avatar_magical_attack",
        CastTime => "summoning_magic_cast_time",
        MeteorStrike => "meteor_strike",
        HeavenlyStrike => "heavenly_strike",
        WindBlade => "wind_blade",
        Geocrush => "geocrush",
        Thunderstorm => "thunderstorm",
        GrandFall => "grandfall",
    }
}
pub fn puppetmaster_key(m: crate::puppetmaster_rewards::Merit) -> &'static str {
    use crate::puppetmaster_rewards::Merit::*;
    match m {
        MeleeSkill | RangedSkill | MagicSkill => "automaton_skills",
        Activate => "activate_recast",
        Repair => "repair_recast",
        RoleReversal => "role_reversal",
        Ventriloquy => "ventriloquy",
        FineTuning => "fine_tuning",
        Optimization => "optimization",
    }
}
/// Foe Sirvente and Adventurer's Dirge are not LandSandBoat merits.
pub fn bard_key(m: crate::bard_knowledge::Merit) -> Option<&'static str> {
    use crate::bard_knowledge::Merit::*;
    Some(match m {
        LullabyRecast => "lullaby_recast",
        FinaleRecast => "finale_recast",
        MinneEffect => "minne_effect",
        MinuetEffect => "minuet_effect",
        MadrigalEffect => "madrigal_effect",
        Nightingale => "nightingale",
        Troubadour => "troubadour",
        FoeSirvente | AdventurersDirge => return None,
    })
}
pub fn ninja_key(m: crate::ninja_merits::Merit) -> &'static str {
    use crate::ninja_merits::Merit::*;
    match m {
        SubtleBlow => "subtle_blow_effect",
        Katon => "katon_effect",
        Hyoton => "hyoton_effect",
        Huton => "huton_effect",
        Doton => "doton_effect",
        Raiton => "raiton_effect",
        Suiton => "suiton_effect",
        NinjutsuAccuracy => "nin_magic_accuracy",
    }
}
pub fn blue_key(m: crate::blue_set::Merit) -> &'static str {
    use crate::blue_set::Merit::*;
    match m {
        ChainAffinityRecast => "chain_affinity_recast",
        BurstAffinityRecast => "burst_affinity_recast",
        PhysicalPotency => "physical_potency",
        MagicalAccuracy => "magical_accuracy",
        Assimilation => "assimilation",
    }
}
pub fn corsair_key(m: crate::corsair_rolls::Merit) -> &'static str {
    use crate::corsair_rolls::Merit::*;
    match m {
        PhantomRollRecast => "phantom_roll_recast",
        QuickDrawRecast => "quick_draw_recast",
        QuickDrawAccuracy => "quick_draw_accuracy",
        RandomDealRecast => "random_deal_recast",
        WinningStreak => "winning_streak",
    }
}
pub fn dancer_key(m: crate::dancer::Merit) -> &'static str {
    use crate::dancer::Merit::*;
    match m {
        StepAccuracy => "step_accuracy",
        SaberDance => "saber_dance",
        FanDance => "fan_dance",
    }
}
pub fn scholar_key(m: crate::scholar::Merit) -> &'static str {
    use crate::scholar::Merit::*;
    match m {
        GrimoireRecast => "grimoire_recast",
        HelixAccuracy => "helix_magic_acc_att",
    }
}
