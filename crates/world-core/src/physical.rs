//! Shared ordinary melee terms. Selected era bounds and authored distributions
//! remain explicit; old contexts never acquire these rules implicitly.
use crate::{
    attributes::{Attribute as A, Values},
    authority::State,
    inventory::Bag,
    jobs::{Career, Job},
    melee_skills::{self, Skill},
    party::Member,
    practice::Round,
};
pub const SOURCE: &str = include_str!("../content/campaign/physical-melee.txt");
pub const RECORD_SIZE: usize = 64;
pub fn validate_definition() -> Result<(), String> {
    crate::attributes::validate_definition()?;
    if !SOURCE.lines().eq(["FFXI_PHYSICAL_MELEE 1","record MEL1 revision1 fixed64 requires-ATS1-SKL1 no-resource-or-skill-grants old-rules-retained-until-home-adoption","policy shared-player-companion-enemy-primary-secondary-Maat-Trion-recipient ordinary-and-existing-weaponskill-hits","policy attack8-plus-effective-weapon-skill-plus-floor-STR-half staff-three-quarters defense8-plus-level-plus-floor-VIT-half-plus-armor-and-Protect","policy accuracy-skill200-then-nine-tenths-plus-floor-DEX-half staff-three-quarters evasion-effective-skill-plus-floor-AGI-half","policy hit75 difference-half positive-level-penalty2 clamp20-95 per-hand saved-SKL1-stream no-damage-random-roll-on-miss-range-immunity-or-cancel","policy weapon-owned-DMG H2H-floor-skill11-div100-plus3-plus-owned-bonus H2H-rank-bonus-plus3-div9 no-free-level-damage","policy fSTR-piecewise-dSTR truncate4 offsets4-6-7-8-9-10-12-13 bounds-rank-negative-rank0-minus1-through-rank-plus8","policy cRatio-attack-div-defense positive-defender-level-penalty50-per1000 cap2000 staff2250","policy pDIF-bounds-classic-piecewise uniform-integer-sampling-authored distribution-not-certified fuzz1000-through1050","policy critical-base5 dDEX0-through6-zero 7-through13-one 14-through19-two 20-through29-three 30-through39-four 40-through50-diff-minus35 cap20 pDIF-plus1000-cap3000 MightyStrikes-guaranteed","policy abilities-adjust-attack-defense-accuracy-evasion stats-before-ratio Dia-defense-down Bio-attack-down Blind-Slow-saved-controls no-double-defense-multipliers","policy bracing-after-damage absorption-after-bracing-before-hp-clamp actual-hp-damage-interrupts-and-TP pause-freeze travel-retain","policy companion-starting-weapon-profile retained-cadence capped-skill enemy-Hume-job-profile-and-authored-weapon-damage Trion-authored-stats","policy existing-four-weaponskills-shared-fSTR-pDIF-and-hit-checks authored-TP-scaling-retained exact-WSC-fTP-remaining","policy base-attributes-above50-approximate npc-profiles-distribution-H2H-rank-negative-fSTR-rounding-and-level-correction-adaptations full-traits-ranged-guards-and-merits-remaining"]) {return Err("Unknown physical melee policy".into());}
    Ok(())
}
pub fn identity() -> u64 {
    crate::area::fingerprint(
        &[
            SOURCE.as_bytes(),
            &crate::attributes::identity().to_le_bytes(),
            &melee_skills::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Context {
    enabled: bool,
}
impl Context {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn adopt(
        &mut self,
        c: Career,
        attrs: crate::attributes::Context,
        skills: melee_skills::State,
        ready: bool,
    ) -> Result<bool, String> {
        validate_definition()?;
        if !ready
            || !attrs.enabled()
            || !skills.enabled()
            || !crate::campaign::nation_play(c.campaign())
        {
            return Err("Physical melee requires its complete attribute/skill pack".into());
        }
        let changed = !self.enabled;
        self.enabled = true;
        Ok(changed)
    }
    pub fn validate(
        self,
        c: Career,
        attrs: crate::attributes::Context,
        skills: melee_skills::State,
        statuses: bool,
    ) -> Result<(), String> {
        if self.enabled {
            let mut check = Self::default();
            check.adopt(c, attrs, skills, statuses)?;
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if self.enabled {
            b[..4].copy_from_slice(b"MEL1");
            b[4..8].copy_from_slice(&1u32.to_le_bytes());
            b[8..16].copy_from_slice(&identity().to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        validate_definition()?;
        if b.len() != RECORD_SIZE {
            return Err("Unknown melee context extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"MEL1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[16..].iter().any(|v| *v != 0)
        {
            return Err("Unknown melee revision/padding; preserve save".into());
        }
        Ok(Self { enabled: true })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fighter {
    pub level: u8,
    pub stats: Values,
    pub damage: u16,
    pub rank: u16,
    pub attack: u16,
    pub defense: u16,
    pub accuracy: u16,
    pub evasion: u16,
    /// Original staff coefficient class; SKX1 additionally selects this class
    /// for its four new two-handed families. Old MEL1 keeps staff-only rules.
    pub staff: bool,
    pub critical: bool,
    pub critical_bonus: u8,
    /// Percent points taken off the attacker's critical hit chance.
    pub critical_evasion: i8,
    /// Percent added to a critical hit's damage.
    pub critical_damage: u8,
    /// Percent taken off a critical hit's added damage (negative: more).
    pub critical_defense: i8,
    pub immune: bool,
}
pub fn skill_accuracy(skill: u16) -> u16 {
    (u32::from(skill.min(200)) + u32::from(skill.saturating_sub(200)) * 9 / 10) as u16
}
pub fn fstr(strength: u16, vitality: u16, rank: u16) -> i32 {
    let d = i32::from(strength) - i32::from(vitality);
    let offset = match d {
        12.. => 4,
        6..=11 => 6,
        1..=5 => 7,
        -2..=0 => 8,
        -7..=-3 => 9,
        -15..=-8 => 10,
        -21..=-16 => 12,
        _ => 13,
    };
    // Selected negative rounding keeps this empirical piecewise approximation
    // monotone. Historical exact negative fSTR remains unaudited.
    ((d + offset) / 4).clamp(-i32::from(rank.max(1)), i32::from(rank) + 8)
}
pub fn ratio(attack: u16, defense: u16, attacker: u8, defender: u8, staff: bool) -> u32 {
    (i64::from(attack) * 1000 / i64::from(defense.max(1))
        - 50 * (i64::from(defender) - i64::from(attacker)).max(0))
    .clamp(0, if staff { 2250 } else { 2000 }) as u32
}
pub fn pdif_bounds(r: u32) -> (u32, u32) {
    // Combat ratios are at most 2250; wider intermediates also keep this public
    // helper defined for caller-supplied values outside that gameplay domain.
    let r = u64::from(r);
    let low = if r < 1250 {
        (r * 12 / 10).saturating_sub(500)
    } else if r < 1500 {
        1000
    } else {
        r * 12 / 10 - 800
    };
    let high = if r < 500 {
        r * 12 / 10 + 400
    } else if r < 834 {
        1000
    } else {
        r * 12 / 10
    };
    (
        low.min(u64::from(u32::MAX)) as u32,
        high.max(low).min(u64::from(u32::MAX)) as u32,
    )
}
pub fn critical_chance(dex: u16, agi: u16) -> u8 {
    let d = i32::from(dex) - i32::from(agi);
    let extra = match d {
        ..=6 => 0,
        7..=13 => 1,
        14..=19 => 2,
        20..=29 => 3,
        30..=39 => 4,
        _ => (d - 35).min(15),
    };
    (5 + extra) as u8
}
/// Pure calculation with explicitly supplied draws supports independent boundary
/// fixtures. Uniform pDIF/fuzz sampling is selected offline policy, not a claim
/// that every historical server distribution was uniform.
pub fn damage_with_draws(a: Fighter, d: Fighter, critical: bool, pdif_draw: u32, fuzz: u32) -> u16 {
    damage_with_guard_draws(a, d, critical, pdif_draw, fuzz, false)
}
fn damage_with_guard_draws(
    a: Fighter,
    d: Fighter,
    critical: bool,
    pdif_draw: u32,
    fuzz: u32,
    guard: bool,
) -> u16 {
    if d.immune {
        return 0;
    }
    let base = (i32::from(a.damage)
        + fstr(a.stats.get(A::Strength), d.stats.get(A::Vitality), a.rank))
    .max(0) as u64;
    let (low, high) = pdif_bounds(ratio(a.attack, d.defense, a.level, d.level, a.staff));
    let p = low + pdif_draw.min(1_000_000) * (high - low) / 1_000_000;
    let p = if critical { (p + 1000).min(3000) } else { p };
    let p = if guard { p.saturating_sub(1000) } else { p };
    let damage = (base * u64::from(p) / 1000) * u64::from(1000 + fuzz.min(50)) / 1000;
    let more = if critical {
        (i32::from(a.critical_damage) - i32::from(d.critical_defense)).clamp(0, 100) as u64
    } else {
        0
    };
    (damage * (100 + more) / 100).min(u64::from(u16::MAX)) as u16
}
pub fn resolve(a: Fighter, d: Fighter, rng: &mut melee_skills::State) -> u16 {
    if d.immune {
        return 0;
    }
    let critical = a.critical
        || rng.roll(
            critical_chance(a.stats.get(A::Dexterity), d.stats.get(A::Agility))
                .saturating_add(a.critical_bonus)
                .min(100)
                .saturating_add_signed(-d.critical_evasion)
                .min(100),
        );
    damage_with_draws(
        a,
        d,
        critical,
        rng.sample_below(1_000_001),
        rng.sample_below(51),
    )
}
#[allow(clippy::too_many_arguments)]
fn fighter(
    level: u8,
    stats: Values,
    skill: u16,
    evasion: u16,
    damage: u16,
    rank: u16,
    staff: bool,
    armor: u16,
) -> Fighter {
    let scaled = |v: u16| {
        if staff {
            u32::from(v) * 3 / 4
        } else {
            u32::from(v) / 2
        }
    };
    let bounded = |v: u32| v.min(u32::from(u16::MAX)) as u16;
    Fighter {
        level,
        stats,
        damage,
        rank,
        staff,
        attack: bounded(8 + u32::from(skill) + scaled(stats.get(A::Strength))),
        defense: bounded(
            8 + u32::from(level) + u32::from(stats.get(A::Vitality)) / 2 + u32::from(armor),
        ),
        accuracy: bounded(u32::from(skill_accuracy(skill)) + scaled(stats.get(A::Dexterity))),
        evasion: bounded(u32::from(evasion) + u32::from(stats.get(A::Agility)) / 2),
        critical: false,
        critical_bonus: 0,
        critical_evasion: 0,
        critical_damage: 0,
        critical_defense: 0,
        immune: false,
    }
}
pub fn weapon_damage(bag: Bag, skill: u16) -> (u16, u16, bool) {
    let bonus = bag
        .weapon
        .and_then(crate::equipment::definition)
        .map_or(0, |w| w.damage);
    let h2h = melee_skills::weapon(bag) == Skill::HandToHand;
    let damage = if h2h {
        (3 + u32::from(skill) * 11 / 100 + u32::from(bonus)).min(u32::from(u16::MAX)) as u16
    } else {
        bonus
    };
    let rank = if h2h { (bonus + 3) / 9 } else { damage / 9 };
    (damage, rank, bag.weapon.is_some_and(crate::midgame::staff))
}
pub fn player(s: &State) -> Fighter {
    let skill = s
        .tactical
        .skills
        .effective(s.career, melee_skills::weapon(s.inventory))
        // re794: the retail combat-skill merit of the weapon's skill.
        .saturating_add(
            s.merits
                .retail
                .skill_bonus(melee_skills::weapon(s.inventory) as u8, s.career),
        );
    let skill = gear_skill(s, melee_skills::weapon(s.inventory), skill);
    let (damage, rank, staff) = weapon_damage(s.inventory, skill);
    let staff = staff
        || s.tactical.skills.extension_enabled()
            && crate::extra_skills::two_handed(melee_skills::weapon(s.inventory))
        || s.tactical.skills.blades_enabled()
            && melee_skills::weapon(s.inventory) == melee_skills::Skill::GreatKatana;
    let mut f = fighter(
        melee_skills::career_level(s.career),
        s.player_attributes(),
        skill,
        gear_skill(
            s,
            Skill::Evasion,
            s.tactical
                .skills
                .effective(s.career, Skill::Evasion)
                .saturating_add(s.group1_merits.evasion_bonus())
                .saturating_add(s.merits.retail.skill_bonus(Skill::Evasion as u8, s.career))
                // re788: DNC Evasion Bonus (LandSandBoat's `traits`).
                .saturating_add(crate::retail_traits::dancer_evasion(s.career)),
        ),
        damage,
        rank,
        staff,
        s.inventory
            .loadout
            .defense()
            .saturating_add(s.real_magic.effects.power(0, 0)),
    );
    let gear = crate::puppetmaster_gear_effects::master(
        s.puppetmaster_gear_effects,
        s.career,
        s.inventory,
    );
    f.defense = (i32::from(f.defense) + i32::from(gear.defense_delta)).clamp(0, 65535) as u16;
    f.accuracy = f.accuracy.saturating_add(gear.accuracy);
    // The kept gear's Accuracy, Attack, Evasion and what its latent bonuses
    // add to the weapon's damage and to DEF (`gear_mods`).
    {
        use crate::gear_mods::{add, Mod};
        f.accuracy = add(f.accuracy, s.gear(Mod::Accuracy));
        f.attack = add(f.attack, s.gear(Mod::Attack));
        f.attack = crate::job_traits::scale_up(f.attack, s.side_run.valor.attack());
        f.evasion = add(f.evasion, s.gear(Mod::Evasion));
        f.damage = add(f.damage, s.gear(Mod::Damage) + s.gear(Mod::MainDamage));
        f.defense = add(f.defense, s.gear(Mod::Defense));
        let percent = s.gear(Mod::DefensePercent).max(0) as u16;
        f.defense = crate::job_traits::scale_up(f.defense, percent);
    }
    // The meal (`crate::meals`): attack, defense and accuracy by percent up
    // to a cap, then the flat amounts.
    if let Some(meal) = s.meal.effects() {
        use crate::meals::Effects;
        f.attack = Effects::flat(Effects::percent(f.attack, meal.attack_percent), meal.attack);
        f.defense = Effects::flat(
            Effects::percent(f.defense, meal.defense_percent),
            meal.defense,
        );
        f.accuracy = Effects::flat(
            Effects::percent(f.accuracy, meal.accuracy_percent),
            meal.accuracy,
        );
        f.evasion = Effects::flat(f.evasion, meal.evasion);
    }
    // re810: infused atma (Abyssea only, `abyssea_atma`).
    let atma = s.atma_effects();
    if atma != crate::abyssea_atma::Effects::default() {
        use crate::abyssea_atma::Effects;
        f.attack = Effects::apply(f.attack, atma.attack, 0, u16::MAX);
        f.accuracy = Effects::apply(f.accuracy, atma.accuracy, 0, u16::MAX);
        f.evasion = Effects::apply(f.evasion, atma.evasion, 0, u16::MAX);
        f.defense = Effects::apply(f.defense, atma.defense, 0, u16::MAX);
        f.critical_bonus = Effects::apply(u16::from(f.critical_bonus), atma.critical, 0, 100) as u8;
    }
    friendly_modifiers(s, 0, &mut f);
    if s.real_magic
        .complete_effects()
        .has(0, crate::spellbook::Spell::Auspice)
        && s.support_abilities.stance() == Some(crate::support_abilities::Stance::Misery)
    {
        f.accuracy = f.accuracy.saturating_add(10);
    }
    f.accuracy = s.circuits_accuracy(
        crate::pets::Target::Friendly(crate::pets::Recipient::Player),
        f.accuracy,
    );
    let mut f = s.puppetmaster_toolkit_fighter(
        crate::pets::Target::Friendly(crate::pets::Recipient::Player),
        f,
    );
    if s.puppetmaster_trial_runtime.adopted() && s.puppetmaster_trial.progress.running() {
        s.puppetmaster_trial_effects
            .apply_player_fighter_modifiers(&mut f);
    }
    f
}
/// A combat skill with what the worn gear adds to it.
fn gear_skill(s: &State, skill: Skill, base: u16) -> u16 {
    crate::gear_mods::Mod::weapon_skill(skill)
        .map_or(base, |m| crate::gear_mods::add(base, s.gear(m)))
}
fn friendly_modifiers(s: &State, id: u8, f: &mut Fighter) {
    let recipient = if id == 0 {
        Some(crate::pets::Recipient::Player)
    } else {
        crate::party::Member::decode(id)
            .ok()
            .map(crate::pets::Recipient::Companion)
    };
    if let Some(recipient) = recipient {
        let music = s.bard_modifiers(recipient);
        f.attack = f.attack.saturating_add(music.attack);
        f.defense = f.defense.saturating_add(music.defense);
        f.accuracy = f.accuracy.saturating_add(music.accuracy);
        f.evasion = f.evasion.saturating_add(music.evasion);
    }
    if id == 0 {
        f.evasion = f.evasion.saturating_add(
            crate::bard_equipment::master(s.bard_knowledge.adopted(), s.career, s.inventory)
                .evasion,
        );
    }

    // re796: Indi-/Geo- auras and Swordplay.
    s.expansion_friendly_fighter(id, f);
    f.attack = s.tactical.abilities.physical(id, f.attack);
    f.attack = s.party_abilities.attack(id, f.attack);
    f.defense = s.tactical.abilities.defense(id, f.defense);
    f.accuracy = s
        .afflictions
        .accuracy(id, s.tactical.abilities.accuracy(id, f.accuracy));
    f.evasion = s.tactical.abilities.evasion(id, f.evasion);
    f.attack = crate::job_traits::scale_up(f.attack, s.summoner_wards.attack_percent(id));
    f.defense = crate::job_traits::scale_up(f.defense, s.summoner_wards.defense_percent(id))
        .saturating_add(s.summoner_favor_bonus(id, crate::summoner::Summon::Titan));
    f.accuracy = f.accuracy.saturating_add(s.summoner_wards.accuracy(id));
    f.evasion = f
        .evasion
        .saturating_add(s.summoner_wards.evasion(id))
        .saturating_add(s.summoner_favor_bonus(id, crate::summoner::Summon::Garuda));
    // re768: a monster TP move's Attack Down and Defense Down (percent off)
    // and Evasion Down (points off).
    {
        use crate::monster_skills::Status;
        let now = s.clock.ticks();
        let down = |v: u16, status: Status| {
            crate::job_traits::reduce(v, s.monster_statuses.down(id, status, now))
        };
        f.attack = down(f.attack, Status::AttackDown);
        f.defense = down(f.defense, Status::DefenseDown);
        f.evasion = f
            .evasion
            .saturating_sub(s.monster_statuses.down(id, Status::EvasionDown, now));
    }
    f.critical_bonus = s
        .summoner_favor_bonus(id, crate::summoner::Summon::Ramuh)
        .min(100) as u8;
    if id == 0 {
        // re794: the retail Critical Hit Rate merit (+1% per upgrade).
        f.critical_bonus = f
            .critical_bonus
            .saturating_add(s.merits.retail.value_of("crit_hit_rate", s.career) as u8)
            .min(100);
        // re799: the job point gifts' physical bonuses (main job at 99).
        use crate::job_points::modifier as m;
        let gift = |modifier| s.merits.job_points.gift_bonus(modifier, s.career);
        f.critical_bonus = f
            .critical_bonus
            .saturating_add(gift(m::CRITICAL_HIT_RATE).min(100) as u8)
            // Blood Rage (`crate::post75_abilities`, LandSandBoat's +20 %).
            .saturating_add(s.post75_abilities.blood_rage_percent())
            .min(100);
        {
            use crate::gear_mods::{chance, Mod};
            let fencer = if s.gear_fences() {
                s.gear(Mod::FencerCritical)
            } else {
                0
            };
            f.critical_bonus = chance(f.critical_bonus, s.gear(Mod::Critical) + fencer);
            f.critical_evasion = s.gear(Mod::CriticalEvasion).clamp(-100, 100) as i8;
            f.critical_damage = s.gear(Mod::CriticalDamage).clamp(0, 100) as u8;
            f.critical_defense = s.gear(Mod::CriticalDefense).clamp(-100, 100) as i8;
        }
        f.attack = f.attack.saturating_add(gift(m::ATTACK));
        f.defense = f.defense.saturating_add(gift(m::DEFENSE));
        f.accuracy = f.accuracy.saturating_add(gift(m::ACCURACY));
        f.evasion = f.evasion.saturating_add(gift(m::EVASION));
    }
    f.critical =
        s.special.actor(id).active() == Some(crate::special_abilities::Ability::MightyStrikes);
    // Earned traits belong to the player character only; companions are authored
    // NPCs with their own profiles and no earned career levels.
    if id == 0 {
        let before_evasion = f.evasion;
        trait_modifiers(
            s.career,
            s.party_battle.traits.enabled(),
            s.party_battle.traits_extra.enabled(),
            f,
        );
        let legacy = f.evasion.saturating_sub(before_evasion);
        f.evasion =
            before_evasion.saturating_add(crate::puppetmaster_toolkit_master::evasion_bonus(
                s.puppetmaster_toolkit.adopted(),
                s.career,
                legacy,
            ));
        // Rampart is a separate timed effect; the ordinary Defense Bonus family
        // was combined across main/support jobs once in trait_modifiers.
        f.defense = s.paladin.defense(f.defense);
        f.attack = s
            .dark_knight
            .attack(f.attack, s.merit("last_resort_effect"));
        f.attack = s.ranger.melee_attack(f.attack);
        f.accuracy = s.samurai.accuracy(
            s.career,
            f.accuracy,
            crate::loadout::two_handed_weapon(s.inventory.weapon),
        );
        f.defense = s
            .dark_knight
            .defense(f.defense, s.merit("last_resort_effect"));
        f.accuracy = s
            .dark_knight
            .accuracy(s.career, f.accuracy, s.dark_knight_rewards.merits());
        f.accuracy = f
            .accuracy
            .saturating_add(s.dark_magic.stat_bonus(crate::dark_magic::Stat::Accuracy))
            .saturating_add(dragoon_surge_accuracy(s.career, s.dragoon));
        // Gated Phantom Roll (authored: evasion/accuracy +2 per strength,
        // attack/defense +strength percent, critical +strength/2).
        {
            use crate::corsair_rolls::Effect;
            let rolls = s.corsair_roll;
            f.evasion = f
                .evasion
                .saturating_add(2 * u16::from(rolls.strength(Effect::Evasion)));
            f.accuracy = f
                .accuracy
                .saturating_add(2 * u16::from(rolls.strength(Effect::Accuracy)));
            f.attack =
                crate::job_traits::scale_up(f.attack, u16::from(rolls.strength(Effect::Attack)));
            f.defense =
                crate::job_traits::scale_up(f.defense, u16::from(rolls.strength(Effect::Defense)));
            f.critical_bonus = f
                .critical_bonus
                .saturating_add(rolls.strength(Effect::Critical) / 2)
                .min(100);
        }
        // Gated Blue Magic self-buffs (authored).
        {
            use crate::blue_set::Buff;
            let book = s.blue_book;
            if book.buff_active(Buff::Cocoon) {
                f.defense = crate::job_traits::scale_up(f.defense, 50);
            }
            if book.buff_active(Buff::FeatherBarrier) {
                f.evasion = f.evasion.saturating_add(10);
            }
            if book.buff_active(Buff::WarmUp) {
                f.accuracy = f.accuracy.saturating_add(15);
                f.evasion = f.evasion.saturating_add(10);
            }
            if book.buff_active(Buff::TriumphantRoar) {
                f.attack = crate::job_traits::scale_up(f.attack, 15);
            }
            if book.buff_active(Buff::ReactorCool) {
                f.defense = crate::job_traits::scale_up(f.defense, 25);
            }
            // Spell-set job traits (authored magnitudes per tier).
            if s.blue_available && s.career.main() == Some(crate::jobs::Job::BlueMage) {
                let t = book.traits();
                f.attack = crate::job_traits::scale_up(f.attack, t.attack_percent());
                f.defense = crate::job_traits::scale_up(f.defense, t.defense_percent());
                f.evasion = f.evasion.saturating_add(t.evasion());
                f.accuracy = f.accuracy.saturating_add(t.accuracy());
            }
        }
        // Gated Ninja stance (authored offline modifiers).
        if let Some(stance) = s.ninja_runtime.stance() {
            let (evasion, critical) = stance.modifiers();
            f.evasion = f.evasion.saturating_add_signed(evasion);
            f.critical_bonus = f.critical_bonus.saturating_add(critical).min(100);
        }
        let closed = crate::authority::closed_position(s);
        f.accuracy = f.accuracy.saturating_add(closed);
        f.evasion = f.evasion.saturating_add(closed);
    } else if let Ok(member) = Member::decode(id) {
        f.defense = crate::job_traits::scale_up(
            f.defense,
            crate::paladin::defense_bonus_for(
                crate::party_battle::job(member),
                s.party_battle.level(),
            ),
        );
    }
}
/// Applies the strongest earned Attack/Defense Bonus once and the extension's
/// Evasion Bonus. Dark Knight/Dragoon flat attack and the frozen Warrior
/// percent compete on their resulting increase, rather than stacking a family.
/// Frozen six-job adoption stays gated.
/// Kept separate so the combination is testable without a live authority state.
pub(crate) fn trait_modifiers(career: Career, enabled: bool, extra_enabled: bool, f: &mut Fighter) {
    let frozen_attack = if enabled {
        crate::job_traits::scale_up(
            f.attack,
            crate::job_traits::percent(career, crate::job_traits::Trait::AttackBonus),
        )
    } else {
        f.attack
    };
    f.attack = frozen_attack.max(f.attack.saturating_add(
        crate::dark_knight::attack_bonus(career).max(crate::dragoon::attack_bonus(career)),
    ));
    // The new DRG family competes with an earned RNG family. Characters with
    // no DRG tier retain their previous melee-trait policy exactly.
    // re788: DNC Accuracy Bonus (LandSandBoat's `traits`) is the same family.
    let dragoon_accuracy =
        crate::dragoon::accuracy_bonus(career).max(crate::retail_traits::dancer_accuracy(career));
    if dragoon_accuracy > 0 {
        f.accuracy = f
            .accuracy
            .saturating_add(dragoon_accuracy.max(crate::ranger::accuracy_bonus(career)));
    }
    let frozen_defense = if enabled {
        crate::job_traits::percent(career, crate::job_traits::Trait::DefenseBonus)
    } else {
        0
    };
    f.defense = crate::job_traits::scale_up(
        f.defense,
        frozen_defense.max(crate::paladin::defense_bonus(career)),
    );
    if extra_enabled {
        f.evasion = crate::job_traits_extra::scale_up(
            f.evasion,
            crate::job_traits_extra::evasion_bonus_percent(career),
        );
    }
}
/// Authored pre-cutoff approximation; this is not the later 25% ATK/DEF buff.
/// STR is inherited by the canonical attribute calculation, raising derived
/// attack/fSTR; the independent timed accuracy effect is a fixed +25.
pub(crate) fn dragoon_surge_accuracy(career: Career, state: crate::dragoon::State) -> u16 {
    if career.main() == Some(Job::Dragoon) && state.surge_remaining() > 0 {
        25
    } else {
        0
    }
}
pub fn companion(s: &State, m: Member) -> Fighter {
    let level = s.party_battle.level();
    let job = crate::party_battle::job(m);
    let skill = melee_skills::cap(job, level, melee_skills::npc_weapon(job));
    let mut b = Bag::default();
    // re875: a character companion swings its own (level-synced) weapon and
    // wears its own armor.
    let gear = s.party_battle.seat_gear(m);
    // Gate N4: the companion's level weapon (was always the creation kit).
    b.weapon = gear.map_or_else(
        || crate::party_battle::companion_weapon(m, level),
        |g| g.weapon,
    );
    let (damage, rank, staff) = weapon_damage(b, skill);
    let mut f = fighter(
        level,
        s.companion_attributes(m, level),
        skill,
        melee_skills::cap(job, level, Skill::Evasion),
        damage,
        rank,
        staff,
        s.real_magic
            .effects
            .power(m as u8, 0)
            .saturating_add(gear.map_or(0, |g| g.defense)),
    );
    friendly_modifiers(s, m as u8, &mut f);
    f.accuracy = s.circuits_accuracy(
        crate::pets::Target::Friendly(crate::pets::Recipient::Companion(m)),
        f.accuracy,
    );
    s.puppetmaster_toolkit_fighter(
        crate::pets::Target::Friendly(crate::pets::Recipient::Companion(m)),
        f,
    )
}
pub fn enemy(s: &State, r: Round) -> Fighter {
    let id = r.opponent.npc_id();
    let job = if s.puppetmaster_trial_owner(id) {
        Job::Puppetmaster
    } else if s.maat_opponent(id) {
        s.maat.job().unwrap()
    } else {
        Job::Warrior
    };
    let level = melee_skills::foe_level(r);
    let mut stats = crate::attributes::base(crate::attributes::Race::Hume, job, level, None);
    let dragoon_maat = s.maat_opponent(id) && job == Job::Dragoon;
    let dragoon_surge = dragoon_maat && s.maat.dragoon_surge_remaining() > 0;
    if dragoon_surge {
        stats.0[A::Strength as usize] = stats
            .get(A::Strength)
            .saturating_add(s.maat.dragoon_surge_strength())
            .min(999);
    }
    let scene = s.area.as_ref().map_or(0, |area| area.binding().scene);
    // Absorb debuffs lower the source's actual attributes before attack,
    // defense, accuracy, evasion and fSTR are derived. Scene plus actor keeps
    // transfers bound to the real loaded source across travel and restoration.
    for (attribute, stat) in A::ALL.into_iter().zip(crate::dark_magic::Stat::EVERY) {
        stats.0[attribute as usize] = stats
            .get(attribute)
            .saturating_sub(s.dark_magic.stat_penalty(scene, id, stat))
            .max(1);
    }
    let skill = melee_skills::cap(job, level, melee_skills::npc_weapon(job));
    // Gate B1: an ordinary catalog creature's authored per-hit number becomes
    // its weapon DMG here (Maat and the trial owner keep their own profiles).
    let ordinary = !s.maat_opponent(id) && !s.puppetmaster_trial_owner(id);
    let damage = if ordinary {
        creature_weapon_damage(r.enemy_base_damage(), level)
    } else {
        r.enemy_base_damage()
    };
    let armor = if s.maat_opponent(id) {
        s.maat.defense()
    } else {
        s.secret_weapon.physical_defense(id)
    };
    let mut f = fighter(
        level,
        stats,
        skill,
        melee_skills::cap(job, level, Skill::Evasion),
        damage,
        damage / 9,
        false,
        armor,
    );
    if ordinary {
        f.defense = f.defense.saturating_add(creature_hide(f));
    }
    if dragoon_maat {
        f.attack = f
            .attack
            .saturating_add(crate::dragoon::attack_bonus_for(level));
        f.accuracy = f
            .accuracy
            .saturating_add(crate::dragoon::accuracy_bonus_for(level))
            .saturating_add(if dragoon_surge { 25 } else { 0 });
    }
    let magic = s.real_magic.complete_effects();
    f.accuracy = f.accuracy.saturating_sub(s.dark_magic.stat_penalty(
        scene,
        id,
        crate::dark_magic::Stat::Accuracy,
    ));
    if magic.has(id, crate::spellbook::Spell::Drown) {
        f.attack = f.attack.saturating_sub(15);
    }
    if magic.has(id, crate::spellbook::Spell::BioIII) {
        f.attack = (u32::from(f.attack) * 85 / 100) as u16;
    }
    if magic.has(id, crate::spellbook::Spell::Frost) {
        f.accuracy = f.accuracy.saturating_sub(10);
    }
    if magic.has(id, crate::spellbook::Spell::BlindII) {
        f.accuracy = f.accuracy.saturating_sub(30);
    }
    if magic.has(id, crate::spellbook::Spell::Choke) {
        f.evasion = f.evasion.saturating_sub(10);
    }
    if magic.has(id, crate::spellbook::Spell::Rasp) {
        f.defense = f.defense.saturating_sub(15);
    }
    // re765: the monster's own TP move buffs (Defense Boost, Warcry).
    let now = s.clock.ticks();
    let raise = |v: u16, percent: u16| {
        (u32::from(v) * (100 + u32::from(percent)) / 100).min(u32::from(u16::MAX)) as u16
    };
    f.defense = raise(f.defense, s.monster_statuses.defense_percent(id, now));
    f.attack = raise(f.attack, s.monster_statuses.attack_percent(id, now));
    // The downs a weapon or an arrow of the player put on it, in percent.
    {
        use crate::monster_skills::Status;
        let down = |v: u16, status| {
            crate::job_traits::reduce(v, s.monster_statuses.monster_down(id, status, now))
        };
        f.defense = down(f.defense, Status::DefenseDown);
        f.attack = down(f.attack, Status::AttackDown);
    }
    // re768: Evasion Boost (points).
    f.evasion = f
        .evasion
        .saturating_add(s.monster_statuses.evasion_points(id, now))
        .saturating_sub(s.monster_statuses.monster_down(
            id,
            crate::monster_skills::Status::EvasionDown,
            now,
        ));
    f.attack = s
        .mixed
        .control
        .outgoing(&s.battle_group.controls, id, f.attack);
    let down = s
        .mixed
        .control
        .incoming(&s.battle_group.controls, id, 100)
        .saturating_sub(100)
        .min(100);
    f.defense = (u32::from(f.defense) * u32::from(100 - down) / 100) as u16;
    f.accuracy = s
        .mixed
        .control
        .accuracy(&s.battle_group.controls, id, f.accuracy);
    f.evasion = s
        .mixed
        .control
        .evasion(&s.battle_group.controls, id, f.evasion);
    f.evasion = f.evasion.saturating_sub(
        s.mixed
            .weapon_skills
            .evasion_down(&s.weapon_skill_effects, id),
    );
    let dragoon_down = s
        .dragoon
        .angon_defense_percent(scene, crate::pets::Target::Enemy(id));
    f.defense =
        (u32::from(f.defense) * u32::from(100u16.saturating_sub(dragoon_down)) / 100) as u16;
    f.critical = if s.maat_opponent(id) {
        s.maat.special().active() == Some(crate::special_abilities::Ability::MightyStrikes)
    } else {
        s.lightbringer.melee(id, 100) > 100
    };
    f.immune = s.secret_weapon.physical_immune(id)
        || s.maat_opponent(id) && (s.maat.special().dodges_melee() || s.maat.invincible());
    let mut f = s.summoner_wards.enemy_fighter(id, f);
    f.accuracy = s.circuits_accuracy(crate::pets::Target::Enemy(id), f.accuracy);
    // Gated Dancer Step on this target (authored: -5 evasion or -5% defense
    // per level).
    let (mut evasion_down, mut defense_down) = s.dancer_state.step_penalty(id);
    // Gated Blue Magic stat-down mark (authored: -15 evasion, -15% defense
    // or -15% attack).
    match s.blue_book.down_on(id) {
        Some(crate::blue_set::Down::Defense) => defense_down += 15,
        Some(crate::blue_set::Down::Evasion) => evasion_down += 15,
        Some(crate::blue_set::Down::Attack) => {
            f.attack = (u32::from(f.attack) * 85 / 100) as u16;
        }
        Some(crate::blue_set::Down::MagicDefense | crate::blue_set::Down::Plague) | None => {}
    }
    f.evasion = f.evasion.saturating_sub(evasion_down);
    f.defense = (u32::from(f.defense) * u32::from(100 - defense_down.min(100)) / 100) as u16;
    // re796: the hostile Indi-/Geo- auras.
    s.expansion_enemy_fighter(id, &mut f);
    s.puppetmaster_toolkit_fighter(crate::pets::Target::Enemy(id), f)
}
/// Gate B1 (engine-authored balance, see docs/CAMPAIGN.md "Creature melee
/// balance"). A catalog creature's authored per-hit `damage` (about twice its
/// level) was first authored for the flat pre-physical strike and is used here
/// as weapon DMG, which the attack/defense ratio then multiplied (up to 2x
/// against an unarmored defender): a same-level creature hit a geared
/// character three to seven times harder than the character hit it. The
/// physical DMG is now a level-scaled share of the authored figure:
/// `CREATURE_DAMAGE_BASE - CREATURE_DAMAGE_SLOPE * level` tenths of a
/// percent, clamped to `CREATURE_DAMAGE_MIN..=CREATURE_DAMAGE_MAX` percent
/// (60% at level 6 and below, 56% at 8, 45% at 16, 35% at 23, 28% from 28).
/// The fall with level matches the catalog's own curve: creature HP grows
/// about 25 per level while a character's grows about 9, so an even match
/// needs a softer hitter as levels rise. Probed (`viewer --probe-fights`,
/// shop gear): a same-level Warrior wins ~94% with ~1/3 of its HP left, 3
/// levels below ~5%, 3+ above 100%.
pub const CREATURE_DAMAGE_BASE: i32 = 680;
pub const CREATURE_DAMAGE_SLOPE: i32 = 14;
pub const CREATURE_DAMAGE_MIN: i32 = 28;
pub const CREATURE_DAMAGE_MAX: i32 = 60;
/// Gate B1: a creature's natural hide brings its defense up to this percent
/// of its own attack (it was 8 + level + VIT/2 with no armor, so every
/// character at its skill cap struck at the 2.0 ratio cap and level
/// differences never changed melee damage). 67% gives a same-level,
/// skill-capped attacker a ratio near 1.5, below the cap, so the existing
/// level corrections (-0.05 ratio and -2% hit per level the defender is
/// higher) and skill growth move damage with the level gap.
pub const CREATURE_HIDE_PERCENT: u32 = 67;
/// A catalog creature's physical weapon DMG from its authored `damage`.
pub fn creature_weapon_damage(authored: u16, level: u8) -> u16 {
    let pct = ((CREATURE_DAMAGE_BASE - CREATURE_DAMAGE_SLOPE * i32::from(level)) / 10)
        .clamp(CREATURE_DAMAGE_MIN, CREATURE_DAMAGE_MAX) as u32;
    ((u32::from(authored) * pct + 50) / 100).max(1) as u16
}
/// The natural armor that brings a creature's defense to
/// `CREATURE_HIDE_PERCENT` of its attack (none when already above).
pub fn creature_hide(f: Fighter) -> u16 {
    (u32::from(f.attack) * CREATURE_HIDE_PERCENT / 100)
        .saturating_sub(u32::from(f.defense))
        .min(u32::from(u16::MAX)) as u16
}
#[cfg(test)]
mod creature_balance_tests {
    #[test]
    fn creature_damage_share_falls_with_level_and_is_bounded() {
        use super::creature_weapon_damage as d;
        assert_eq!(d(18, 1), 11); // 60%
        assert_eq!(d(18, 8), 10); // 56%
        assert_eq!(d(46, 23), 16); // 35%
        assert_eq!(d(55, 30), 15); // 28%
        assert_eq!(d(85, 70), 24); // 28%
        assert_eq!(d(1, 70), 1);
    }
}
fn trion() -> Fighter {
    fighter(
        75,
        Values([75, 65, 80, 60, 50, 65, 65]),
        250,
        225,
        45,
        5,
        false,
        crate::nation_mission::finale::TRION_DEFENSE,
    )
}
/// All fields describe the actual defender. Disabled profiles consume no draws.
#[derive(Clone, Copy, Debug, Default)]
pub struct DefenseProfile {
    pub recipient: u32,
    pub skills: [u16; 3],
    pub eligible: [bool; 3],
    pub shield: Option<(u8, u16)>,
    /// Percent added to the parry rate after its own bounds (Battuta).
    pub parry_bonus: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DefenseOutcome {
    pub damage: u16,
    pub defense: Option<Skill>,
    /// Damage removed by an actual Shield block, before later mitigation or
    /// absorption. Guard, parry, immunity and misses always report zero.
    pub shield_blocked: u16,
}
/// The authored cone has a60-degree half-angle in the horizontal plane.
pub fn defense_facing(position: glam::Vec3, heading: f32, attacker: glam::Vec3) -> bool {
    let delta = glam::Vec2::new(attacker.x - position.x, attacker.z - position.z);
    delta.length_squared() > 0.000001
        && delta
            .normalize()
            .dot(glam::Vec2::new(heading.sin(), heading.cos()))
            >= 0.5
}
pub fn resolve_defended(
    a: Fighter,
    d: Fighter,
    p: DefenseProfile,
    rng: &mut melee_skills::State,
) -> DefenseOutcome {
    resolve_defended_reported(a, d, p, rng).0
}
/// re721: [`resolve_defended`] with whether its (already rolled) critical
/// landed, for the battle feed's critical-hit report. The draws, their order
/// and the outcome are exactly [`resolve_defended`]'s; immunity and a parry
/// draw no critical and report none.
pub fn resolve_defended_reported(
    a: Fighter,
    d: Fighter,
    p: DefenseProfile,
    rng: &mut melee_skills::State,
) -> (DefenseOutcome, bool) {
    if d.immune {
        return (
            DefenseOutcome {
                damage: 0,
                defense: None,
                shield_blocked: 0,
            },
            false,
        );
    }
    let skill_index = |s| Skill::DEFENSIVE.iter().position(|v| *v == s).unwrap();
    let parry = skill_index(Skill::Parry);
    if p.eligible[parry]
        && rng.roll(
            crate::defensive_skills::chance(p.skills[parry], a.accuracy, None)
                .saturating_add(p.parry_bonus)
                .min(95),
        )
    {
        return (
            DefenseOutcome {
                damage: 0,
                defense: Some(Skill::Parry),
                shield_blocked: 0,
            },
            false,
        );
    }
    let guard = skill_index(Skill::Guard);
    let shield = skill_index(Skill::Shield);
    let defense = if p.eligible[guard]
        && rng.roll(crate::defensive_skills::chance(
            p.skills[guard],
            a.accuracy,
            None,
        )) {
        Some(Skill::Guard)
    } else if p.eligible[shield]
        && p.shield.is_some_and(|(kind, _)| {
            rng.roll(crate::defensive_skills::chance(
                p.skills[shield],
                a.accuracy,
                Some(kind),
            ))
        })
    {
        Some(Skill::Shield)
    } else {
        None
    };
    let critical = a.critical
        || rng.roll(
            critical_chance(a.stats.get(A::Dexterity), d.stats.get(A::Agility))
                .saturating_add(a.critical_bonus)
                .min(100)
                .saturating_add_signed(-d.critical_evasion)
                .min(100),
        );
    let mut damage = damage_with_guard_draws(
        a,
        d,
        critical,
        rng.sample_below(1_000_001),
        rng.sample_below(51),
        defense == Some(Skill::Guard),
    );
    let shield_blocked = if defense == Some(Skill::Shield) {
        let raw = damage;
        let (kind, def) = p.shield.unwrap();
        damage = (u32::from(damage)
            * u32::from(100 - crate::defensive_skills::shield_reduction(kind, def))
            / 100) as u16;
        raw - damage
    } else {
        0
    };
    (
        DefenseOutcome {
            damage,
            defense,
            shield_blocked,
        },
        critical,
    )
}
/// New WS policy supplies the complete base after WSC/first-hit fTP. Frozen
/// normal/legacy damage helpers above retain their exact operation order.
pub fn weapon_skill_damage_with_draws(
    a: Fighter,
    d: Fighter,
    base: u32,
    critical: bool,
    pdif_draw: u32,
    fuzz: u32,
    guard: bool,
) -> u16 {
    if d.immune {
        return 0;
    }
    let (low, high) = pdif_bounds(ratio(a.attack, d.defense, a.level, d.level, a.staff));
    let p = low + pdif_draw.min(1_000_000) * (high - low) / 1_000_000;
    let p = if critical { (p + 1000).min(3000) } else { p };
    let p = if guard { p.saturating_sub(1000) } else { p };
    ((u64::from(base) * u64::from(p) / 1000) * u64::from(1000 + fuzz.min(50)) / 1000)
        .min(u64::from(u16::MAX)) as u16
}
/// DEF1 cancellation/reduction at the actual recipient; this helper is used
/// only by the new catalog and draws no ordinary random critical roll.
pub fn resolve_weapon_skill(
    a: Fighter,
    d: Fighter,
    p: DefenseProfile,
    base: u32,
    critical: bool,
    rng: &mut melee_skills::State,
) -> DefenseOutcome {
    if d.immune {
        return DefenseOutcome {
            damage: 0,
            defense: None,
            shield_blocked: 0,
        };
    }
    let index = |skill| Skill::DEFENSIVE.iter().position(|s| *s == skill).unwrap();
    let parry = index(Skill::Parry);
    if p.eligible[parry]
        && rng.roll(
            crate::defensive_skills::chance(p.skills[parry], a.accuracy, None)
                .saturating_add(p.parry_bonus)
                .min(95),
        )
    {
        return DefenseOutcome {
            damage: 0,
            defense: Some(Skill::Parry),
            shield_blocked: 0,
        };
    }
    let guard = index(Skill::Guard);
    let shield = index(Skill::Shield);
    let defense = if p.eligible[guard]
        && rng.roll(crate::defensive_skills::chance(
            p.skills[guard],
            a.accuracy,
            None,
        )) {
        Some(Skill::Guard)
    } else if p.eligible[shield]
        && p.shield.is_some_and(|(kind, _)| {
            rng.roll(crate::defensive_skills::chance(
                p.skills[shield],
                a.accuracy,
                Some(kind),
            ))
        })
    {
        Some(Skill::Shield)
    } else {
        None
    };
    let mut damage = weapon_skill_damage_with_draws(
        a,
        d,
        base,
        critical,
        rng.sample_below(1_000_001),
        rng.sample_below(51),
        defense == Some(Skill::Guard),
    );
    let shield_blocked = if defense == Some(Skill::Shield) {
        let raw = damage;
        let (kind, def) = p.shield.unwrap();
        damage = (u32::from(damage)
            * u32::from(100 - crate::defensive_skills::shield_reduction(kind, def))
            / 100) as u16;
        raw - damage
    } else {
        0
    };
    DefenseOutcome {
        damage,
        defense,
        shield_blocked,
    }
}
#[allow(clippy::too_many_arguments)]
fn profile(
    s: &State,
    job: Job,
    level: u8,
    weapon: Skill,
    recipient: u32,
    facing: bool,
    engaged: bool,
    shield: Option<(u8, u16)>,
    player: bool,
) -> DefenseProfile {
    if !s.tactical.skills.defense_enabled() {
        return DefenseProfile::default();
    }
    let skills = Skill::DEFENSIVE.map(|skill| {
        if player {
            // re794: the retail Guarding/Parrying/Shield Skill merits.
            let base = s
                .tactical
                .skills
                .effective(s.career, skill)
                .saturating_add(s.merits.retail.skill_bonus(skill as u8, s.career))
                // The Guarding Skill gifts (MNK; main job at 99).
                .saturating_add(if skill == Skill::Guard {
                    s.merits
                        .job_points
                        .gift_bonus(crate::job_points::modifier::GUARD, s.career)
                } else {
                    0
                });
            let base = if melee_skills::active_cap(s.career, skill) > 0 {
                gear_skill(s, skill, base)
            } else {
                base
            };
            if skill == Skill::Parry && melee_skills::active_cap(s.career, skill) > 0 {
                base.saturating_add(
                    crate::bard_equipment::master(
                        s.bard_knowledge.adopted(),
                        s.career,
                        s.inventory,
                    )
                    .parry_skill,
                )
            } else {
                base
            }
        } else {
            crate::defensive_skills::cap(job, level, skill)
        }
    });
    let native = Skill::DEFENSIVE.map(|skill| {
        if player {
            melee_skills::active_cap(s.career, skill) > 0
        } else {
            crate::defensive_skills::cap(job, level, skill) > 0
        }
    });
    let eligible = std::array::from_fn(|i| {
        facing
            && native[i]
            && match Skill::DEFENSIVE[i] {
                Skill::Guard => engaged && weapon == Skill::HandToHand,
                Skill::Parry => engaged && weapon != Skill::HandToHand,
                Skill::Shield => shield.is_some(),
                _ => false,
            }
    });
    DefenseProfile {
        recipient,
        skills,
        eligible,
        shield,
        parry_bonus: if player { s.battuta_parry() } else { 0 },
    }
}
fn opponent_pose(s: &State, id: u32) -> Option<(glam::Vec3, f32)> {
    s.area_motion
        .pose(id)
        .map(|p| (p.position, p.heading))
        .or_else(|| s.npcs.iter().find(|n| n.id == id).map(|n| (n.position, 0.)))
}
/// The defensive profile of the creature the party strikes.
///
/// Maat fights as a job, with that job's ranks and NPC weapon. A monster
/// has no guard or shield skill, and parries only when LandSandBoat gives
/// its pool a parry rank (`crate::monster_parry`: the Dynamis Vanguard
/// beastmen); every other monster (beasts, vermin, the field beastmen) has
/// an empty profile and its attackers' swings consume no defensive draws.
/// A parrying monster is taken as armed and must face its attacker and be
/// in its fight, as any defender.
fn enemy_defense(s: &State, r: Round, attacker: glam::Vec3) -> DefenseProfile {
    let id = r.opponent.npc_id();
    let facing = || opponent_pose(s, id).is_some_and(|(pos, h)| defense_facing(pos, h, attacker));
    let level = melee_skills::foe_level(r);
    let Some(job) = s.maat_opponent(id).then(|| s.maat.job()).flatten() else {
        return monster_defense(
            id,
            level,
            s.tactical.skills.defense_enabled(),
            r.active() && facing(),
        );
    };
    profile(
        s,
        job,
        level,
        melee_skills::npc_weapon(job),
        id,
        facing(),
        r.active(),
        None,
        false,
    )
}
/// A monster's defensive profile: a parry only when its pool holds a parry
/// rank (`crate::monster_parry`), eligible when it faces its attacker in its
/// fight (`ready`); no guard or shield.
fn monster_defense(id: u32, level: u8, enabled: bool, ready: bool) -> DefenseProfile {
    let mut p = DefenseProfile {
        recipient: id,
        ..Default::default()
    };
    if !enabled {
        return p;
    }
    let parry = Skill::DEFENSIVE
        .iter()
        .position(|v| *v == Skill::Parry)
        .unwrap();
    p.skills[parry] = crate::monster_parry::skill(id, level);
    p.eligible[parry] = p.skills[parry] > 0 && ready;
    p
}
fn incoming_defense(s: &State, r: Round, defender: Option<Member>) -> DefenseProfile {
    incoming_profile(s, r, defender, true)
}
fn incoming_profile(
    s: &State,
    r: Round,
    defender: Option<Member>,
    route_trion: bool,
) -> DefenseProfile {
    if route_trion && s.finale.trion_target(r.opponent.npc_id()) {
        // Trion has no acquired shield or earned six-job defensive profile.
        return DefenseProfile {
            recipient: crate::nation_mission::finale::TRION,
            ..Default::default()
        };
    }
    let attacker = opponent_pose(s, r.opponent.npc_id()).map(|p| p.0);
    if let Some(m) = defender {
        let a = s.party_battle.actor(m);
        let job = crate::party_battle::job(m);
        return profile(
            s,
            job,
            s.party_battle.level(),
            melee_skills::npc_weapon(job),
            u32::from(m as u8),
            attacker.is_some_and(|p| defense_facing(a.position, a.heading, p)),
            r.active() && a.placed && s.party_battle.order() == crate::party_battle::Order::Assist,
            None,
            false,
        );
    }
    let shield = s
        .inventory
        .loadout
        .get(crate::loadout::Slot::Sub)
        .filter(|i| s.inventory.count(*i) > 0)
        .and_then(|i| {
            crate::shield_gear::kind(i).zip(crate::loadout::definition(i).map(|a| a.defense))
        });
    profile(
        s,
        s.career.main().unwrap(),
        melee_skills::career_level(s.career),
        melee_skills::weapon(s.inventory),
        0,
        attacker.is_some_and(|p| defense_facing(s.player.position, s.player.heading, p)),
        s.auto_attack.is_some()
            || s.practice
                .is_some_and(|round| round.active() && round.player_swing.is_some()),
        shield,
        true,
    )
}

/// Physical TP/cone adapter: cancellation is not parryable. Its old authored
/// fixed amount has no sampled pDIF, so Guard uses an explicit50% fallback.
/// Ranged, magic and true damage never enter this adapter.
pub fn resolve_fixed_defended(
    damage: u16,
    accuracy: u16,
    p: DefenseProfile,
    rng: &mut melee_skills::State,
) -> DefenseOutcome {
    if damage == 0 {
        return DefenseOutcome {
            damage,
            defense: None,
            shield_blocked: 0,
        };
    }
    let guard = 0;
    let shield = 1;
    let defense = if p.eligible[guard]
        && rng.roll(crate::defensive_skills::chance(
            p.skills[guard],
            accuracy,
            None,
        )) {
        Some(Skill::Guard)
    } else if p.eligible[shield]
        && p.shield.is_some_and(|(kind, _)| {
            rng.roll(crate::defensive_skills::chance(
                p.skills[shield],
                accuracy,
                Some(kind),
            ))
        })
    {
        Some(Skill::Shield)
    } else {
        None
    };
    let raw = damage;
    let damage = match defense {
        Some(Skill::Guard) => damage / 2,
        Some(Skill::Shield) => {
            let (k, d) = p.shield.unwrap();
            (u32::from(damage) * u32::from(100 - crate::defensive_skills::shield_reduction(k, d))
                / 100) as u16
        }
        _ => damage,
    };
    let shield_blocked = if defense == Some(Skill::Shield) {
        raw - damage
    } else {
        0
    };
    DefenseOutcome {
        damage,
        defense,
        shield_blocked,
    }
}
pub fn special_defense(s: &State, source: u32, defender: Option<Member>) -> DefenseProfile {
    s.round_for_actor(source)
        .map_or(DefenseProfile::default(), |r| {
            incoming_profile(s, r, defender, false)
        })
}

/// New ranged policy admits Shield only. DEF1 alone retains its old exclusions.
pub fn ranged_defense(
    s: &State,
    r: Round,
    defender: Option<Member>,
    route_trion: bool,
) -> DefenseProfile {
    if !s.tactical.skills.ranged_enabled() {
        return DefenseProfile::default();
    }
    let mut p = incoming_profile(s, r, defender, route_trion);
    p.eligible[0] = false;
    p.eligible[2] = false;
    p
}
pub fn ranged_enemy(s: &State, r: Round) -> Fighter {
    let mut f = enemy(s, r);
    let id = r.opponent.npc_id();
    // Perfect Dodge remains melee-only; Invincible blocks all physical hits.
    f.immune = s.secret_weapon.physical_immune(id) || s.maat_opponent(id) && s.maat.invincible();
    f
}

#[derive(Clone, Copy)]
pub struct Duel {
    pub friendly: Fighter,
    pub enemy: Fighter,
    pub recipient: Fighter,
    pub enemy_defense: DefenseProfile,
    pub recipient_defense: DefenseProfile,
}
impl Duel {
    pub fn defense_profile(self, outgoing: bool) -> DefenseProfile {
        if outgoing {
            self.enemy_defense
        } else {
            self.recipient_defense
        }
    }
    pub fn resolve_defended(self, outgoing: bool, rng: &mut melee_skills::State) -> DefenseOutcome {
        self.resolve_defended_reported(outgoing, rng).0
    }
    /// re721: the same resolution and draws, with whether it was critical.
    pub fn resolve_defended_reported(
        self,
        outgoing: bool,
        rng: &mut melee_skills::State,
    ) -> (DefenseOutcome, bool) {
        if outgoing {
            resolve_defended_reported(self.friendly, self.enemy, self.enemy_defense, rng)
        } else {
            resolve_defended_reported(self.enemy, self.recipient, self.recipient_defense, rng)
        }
    }
    pub fn resolve(self, outgoing: bool, rng: &mut melee_skills::State) -> u16 {
        if outgoing {
            resolve(self.friendly, self.enemy, rng)
        } else {
            resolve(self.enemy, self.recipient, rng)
        }
    }
}
pub fn duel(s: &State, r: Round, defender: Option<Member>) -> Option<Duel> {
    s.party_battle.physical.enabled().then(|| Duel {
        friendly: player(s),
        enemy: enemy(s, r),
        enemy_defense: enemy_defense(s, r, s.player.position),
        recipient_defense: incoming_defense(s, r, defender),
        recipient: if s.finale.trion_target(r.opponent.npc_id()) {
            trion()
        } else {
            defender.map_or_else(|| player(s), |m| companion(s, m))
        },
    })
}
/// What an examination tells of a monster beyond its difficulty: how its
/// defense stands against the player's attack and its evasion against the
/// player's accuracy. `Greater` is high, `Less` low and `Equal` nothing to
/// remark. The margins follow the behaviour of LandSandBoat's check command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Examined {
    pub evasion: std::cmp::Ordering,
    pub defense: std::cmp::Ordering,
}
impl Examined {
    pub fn of(player: Fighter, monster: Fighter) -> Self {
        use std::cmp::Ordering::{Equal, Greater, Less};
        let (attack, defense) = (u32::from(player.attack), u32::from(monster.defense));
        let (accuracy, evasion) = (u32::from(player.accuracy), u32::from(monster.evasion));
        Self {
            // High past the player's accuracy by more than 30; low at 10
            // or more under it.
            evasion: if evasion > accuracy + 30 {
                Greater
            } else if accuracy >= evasion + 10 {
                Less
            } else {
                Equal
            },
            // High over the player's attack; low when the attack is at
            // least a quarter more.
            defense: if defense > attack {
                Greater
            } else if attack * 4 >= defense * 5 {
                Less
            } else {
                Equal
            },
        }
    }
    /// "high evasion, low defense"; empty when nothing stands out.
    pub fn label(self) -> String {
        use std::cmp::Ordering::{Equal, Greater, Less};
        [(self.evasion, "evasion"), (self.defense, "defense")]
            .into_iter()
            .filter_map(|(mark, stat)| match mark {
                Greater => Some(format!("high {stat}")),
                Less => Some(format!("low {stat}")),
                Equal => None,
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}
pub fn player_hit_rate(s: &State, r: Round) -> u8 {
    let a = player(s);
    let d = enemy(s, r);
    melee_skills::hit_rate(a.accuracy, d.evasion, a.level, d.level)
}

#[derive(Clone, Copy)]
pub struct CompanionResolution {
    pub attackers: [Fighter; 6],
    pub target: Fighter,
    pub defenses: [DefenseProfile; 6],
}
impl CompanionResolution {
    pub fn resolve_defended(self, m: Member, rng: &mut melee_skills::State) -> DefenseOutcome {
        resolve_defended(
            self.attackers[m as usize - 1],
            self.target,
            self.defenses[m as usize - 1],
            rng,
        )
    }
    pub fn resolve(self, m: Member, rng: &mut melee_skills::State) -> u16 {
        resolve(self.attackers[m as usize - 1], self.target, rng)
    }
}
pub fn party(s: &State) -> Option<CompanionResolution> {
    s.practice
        .filter(|r| r.active())
        .filter(|_| s.party_battle.physical.enabled())
        .map(|r| CompanionResolution {
            attackers: Member::ALL.map(|m| companion(s, m)),
            target: enemy(s, r),
            defenses: Member::ALL.map(|m| enemy_defense(s, r, s.party_battle.actor(m).position)),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{campaign::Campaign, inventory::Item, journey::Journey, loadout::Slot};

    fn career(job: Job, level: u8) -> Career {
        let mut c = Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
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

    fn pair() -> (Fighter, Fighter) {
        // Equal STR/VIT contributes +2 fSTR. The damage base is exactly 100;
        // equal attack/defense gives the frozen 700..1200 pDIF interval.
        let a = fighter(1, Values([30; 7]), 0, 0, 98, 10, false, 0);
        (Fighter { attack: 100, ..a }, Fighter { defense: 100, ..a })
    }

    #[test]
    fn weapon_skills_evasion_down_uses_actual_enemy_once_for_melee_ranged_and_party() {
        let world = crate::collision::CollisionWorld::new([
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
        ]);
        let h = crate::authority::Authority::new(world, glam::Vec2::ZERO).unwrap();
        let mut s = h.state().clone();
        s.career = career(Job::Warrior, 75);
        for member in Member::ALL {
            s.career.recruit_companion(member).unwrap();
        }
        s.party_battle = crate::party_battle::State::adopt(s.career).unwrap();
        s.inventory
            .enable_loadout(s.career, Journey::Available)
            .unwrap();
        s.tactical.skills.adopt(s.career, [0; 4]).unwrap();
        s.tactical.skills.adopt_extension(s.career, true).unwrap();
        s.party_battle
            .attributes
            .adopt(s.career, s.inventory, true)
            .unwrap();
        s.party_battle
            .physical
            .adopt(s.career, s.party_battle.attributes, s.tactical.skills, true)
            .unwrap();
        s.weapon_skills
            .adopt(s.career, s.party_battle.physical, s.tactical.skills, true)
            .unwrap();
        let scout = Round::for_opponent(crate::practice::Opponent::Scout, 100);
        let rival = Round::for_opponent(crate::practice::Opponent::Rival, 100);
        let before = enemy(&s, scout);
        let other = enemy(&s, rival);
        let player_before = player(&s);
        let ally = companion(&s, Member::SanDoriaGuardian);
        s.weapon_skill_effects
            .apply(scout.opponent.npc_id(), 10800, 0, 0)
            .unwrap();
        let debuffed = enemy(&s, scout);
        assert_eq!(debuffed.evasion, before.evasion.saturating_sub(40));
        assert_eq!(debuffed.attack, before.attack);
        assert_eq!(debuffed.defense, before.defense);
        assert_eq!(ranged_enemy(&s, scout).evasion, debuffed.evasion);
        assert_eq!(enemy(&s, rival), other);
        assert_eq!(player(&s), player_before);
        assert_eq!(companion(&s, Member::SanDoriaGuardian), ally);
        s.practice = Some(scout);
        assert_eq!(party(&s).unwrap().target.evasion, debuffed.evasion);
        s.weapon_skill_effects.clear();
        assert_eq!(enemy(&s, scout), before);
    }
    #[test]
    fn physical_fstr_frozen_piecewise_edges_and_rank_caps() {
        // Explicit policy fixtures including the monotone negative-rounding edge.
        // These freeze the selected rule; they do not certify retail history.
        for (difference, expected) in [
            (-25, -3),
            (-22, -2),
            (-21, -2),
            (-20, -2),
            (-17, -1),
            (-16, -1),
            (-15, -1),
            (-12, 0),
            (-8, 0),
            (-7, 0),
            (-3, 1),
            (-2, 1),
            (0, 2),
            (1, 2),
            (5, 3),
            (6, 3),
            (11, 4),
            (12, 4),
            (15, 4),
            (16, 5),
        ] {
            assert_eq!(
                fstr((100 + difference) as u16, 100, 100),
                expected,
                "dSTR={difference}"
            );
        }
        for (rank, lower, upper) in [(0, -1, 8), (1, -1, 9), (5, -5, 13), (100, -100, 108)] {
            assert_eq!(fstr(0, u16::MAX, rank), lower);
            assert_eq!(fstr(u16::MAX, 0, rank), upper);
        }
        assert_eq!(fstr(u16::MAX, 0, u16::MAX), 16384);
        assert_eq!(fstr(0, u16::MAX, u16::MAX), -16380);
    }

    #[test]
    fn physical_fstr_more_strength_never_reduces_damage() {
        for rank in [0, 1, 2, 5, 10, 22, 100] {
            let values = (0..=400)
                .map(|strength| fstr(strength, 200, rank))
                .collect::<Vec<_>>();
            assert!(values.windows(2).all(|v| v[0] <= v[1]), "rank={rank}");
            assert_eq!(fstr(184, 200, rank), fstr(185, 200, rank));
        }
    }
    #[test]
    fn physical_ratio_and_pdif_frozen_boundaries() {
        for (attack, defense, al, dl, staff, expected) in [
            (1, 3, 1, 1, false, 333),
            (999, 1000, 30, 30, false, 999),
            (100, 100, 30, 31, false, 950),
            (100, 100, 31, 30, false, 1000),
            (100, 100, 1, 75, false, 0),
            (300, 100, 1, 2, false, 2000),
            (300, 100, 1, 2, true, 2250),
            (0, 0, 1, 1, false, 0),
            (1, 0, 1, 1, false, 1000),
            (u16::MAX, 1, 255, 1, true, 2250),
        ] {
            assert_eq!(ratio(attack, defense, al, dl, staff), expected);
        }
        for (r, expected) in [
            (0, (0, 400)),
            (416, (0, 899)),
            (417, (0, 900)),
            (499, (98, 998)),
            (500, (100, 1000)),
            (833, (499, 1000)),
            (834, (500, 1000)),
            (1249, (998, 1498)),
            (1250, (1000, 1500)),
            (1499, (1000, 1798)),
            (1500, (1000, 1800)),
            (2000, (1600, 2400)),
            (2250, (1900, 2700)),
        ] {
            assert_eq!(pdif_bounds(r), expected, "ratio={r}");
        }
        for r in 0..=2250 {
            let (low, high) = pdif_bounds(r);
            assert!(low <= high && high <= 2700);
        }
        assert_eq!(pdif_bounds(u32::MAX), (u32::MAX, u32::MAX));
    }

    #[test]
    fn physical_damage_draw_endpoints_fuzz_and_sequential_flooring() {
        let (a, d) = pair();
        assert_eq!(damage_with_draws(a, d, false, 0, 0), 70);
        assert_eq!(damage_with_draws(a, d, false, 1_000_000, 0), 120);
        assert_eq!(damage_with_draws(a, d, false, 1_000_000, 50), 126);
        assert_eq!(damage_with_draws(a, d, false, u32::MAX, u32::MAX), 126);
        assert_eq!(damage_with_draws(a, d, true, 0, 0), 170);
        assert_eq!(damage_with_draws(a, d, true, 1_000_000, 50), 231);
        // Base4 * 1.199 floors to4 before fuzz: combining floors would give5.
        assert_eq!(
            damage_with_draws(Fighter { damage: 2, ..a }, d, false, 999_999, 50),
            4
        );
        let staff = Fighter {
            attack: 225,
            staff: true,
            ..a
        };
        assert_eq!(damage_with_draws(staff, d, true, 0, 0), 290);
        assert_eq!(damage_with_draws(staff, d, true, 1_000_000, 50), 315);
        assert_eq!(
            damage_with_draws(
                Fighter {
                    damage: 1,
                    stats: Values([0; 7]),
                    ..a
                },
                Fighter {
                    stats: Values([u16::MAX; 7]),
                    ..d
                },
                false,
                u32::MAX,
                50
            ),
            0
        );
        assert_eq!(
            damage_with_draws(
                Fighter {
                    damage: u16::MAX,
                    attack: u16::MAX,
                    ..a
                },
                Fighter { defense: 1, ..d },
                true,
                u32::MAX,
                50
            ),
            u16::MAX
        );
    }

    #[test]
    fn physical_critical_chance_all_frozen_edges_and_saved_draw_schedule() {
        for (difference, expected) in [
            (-100, 5),
            (0, 5),
            (6, 5),
            (7, 6),
            (13, 6),
            (14, 7),
            (19, 7),
            (20, 8),
            (29, 8),
            (30, 9),
            (39, 9),
            (40, 10),
            (41, 11),
            (49, 19),
            (50, 20),
            (51, 20),
        ] {
            assert_eq!(critical_chance((100 + difference) as u16, 100), expected);
        }
        assert_eq!(critical_chance(u16::MAX, 0), 20);
        assert_eq!(critical_chance(0, u16::MAX), 5);
        let c = career(Job::Warrior, 1);
        let mut rng = melee_skills::State::default();
        rng.adopt(c, [0; 4]).unwrap();
        let (a, d) = pair();
        let mut normal = rng;
        assert_eq!(resolve(a, d, &mut normal), 90);
        assert_eq!(
            &normal.encode()[16..24],
            &0xa8bc_e937_e407_1d6cu64.to_le_bytes()
        );
        let mut forced = rng;
        assert_eq!(
            resolve(
                Fighter {
                    critical: true,
                    critical_bonus: 0,
                    critical_evasion: 0,
                    critical_damage: 0,
                    critical_defense: 0,
                    ..a
                },
                d,
                &mut forced
            ),
            200
        );
        assert_eq!(
            &forced.encode()[16..24],
            &0xae5d_7f8b_98db_3fd3u64.to_le_bytes()
        );
        // Seed1 rolls zero on its first percentile: natural critical at base5%.
        let mut bytes = rng.encode();
        bytes[16..24].copy_from_slice(&1u64.to_le_bytes());
        let mut natural = melee_skills::State::decode(&bytes, c).unwrap();
        assert_eq!(resolve(a, d, &mut natural), 193);
        assert_eq!(
            &natural.encode()[16..24],
            &0x9b1e_842f_6e86_2629u64.to_le_bytes()
        );
    }

    #[test]
    fn physical_immunity_retains_skl1_bytes_and_next_damage_after_continue() {
        let c = career(Job::Warrior, 1);
        let mut rng = melee_skills::State::default();
        rng.adopt(c, [0; 4]).unwrap();
        let saved = rng.encode();
        let (a, d) = pair();
        for forced in [false, true] {
            assert_eq!(
                resolve(
                    Fighter {
                        critical: forced,
                        ..a
                    },
                    Fighter { immune: true, ..d },
                    &mut rng
                ),
                0
            );
            assert_eq!(rng.encode(), saved);
        }
        let mut continued = melee_skills::State::decode(&saved, c).unwrap();
        assert_eq!(resolve(a, d, &mut rng), 90);
        assert_eq!(resolve(a, d, &mut continued), 90);
        assert_eq!(rng.encode(), continued.encode());
    }

    #[test]
    fn an_examination_marks_evasion_and_defense_at_their_margins() {
        let base = Fighter {
            level: 1,
            stats: Values([10; 7]),
            damage: 1,
            rank: 1,
            attack: 1,
            defense: 1,
            accuracy: 1,
            evasion: 1,
            staff: false,
            critical: false,
            critical_bonus: 0,
            critical_evasion: 0,
            critical_damage: 0,
            critical_defense: 0,
            immune: false,
        };
        let label = |evasion, defense| {
            Examined::of(
                Fighter {
                    attack: 100,
                    accuracy: 100,
                    ..base
                },
                Fighter {
                    evasion,
                    defense,
                    ..base
                },
            )
            .label()
        };
        assert_eq!(label(130, 100), "");
        assert_eq!(label(91, 81), "");
        assert_eq!(label(131, 100), "high evasion");
        assert_eq!(label(90, 100), "low evasion");
        assert_eq!(label(100, 101), "high defense");
        assert_eq!(label(100, 80), "low defense");
        assert_eq!(label(131, 80), "high evasion, low defense");
    }
    #[test]
    fn physical_skill_accuracy_weapon_bases_and_wide_arithmetic() {
        for (skill, expected) in [
            (0, 0),
            (199, 199),
            (200, 200),
            (201, 200),
            (209, 208),
            (210, 209),
            (276, 268),
            (u16::MAX, 59001),
        ] {
            assert_eq!(skill_accuracy(skill), expected);
        }
        for (weapon, skill, expected) in [
            (None, 0, (3, 0, false)),
            (None, 9, (3, 0, false)),
            (None, 10, (4, 0, false)),
            (None, 276, (33, 0, false)),
            (Some(Item::Cesti), 276, (34, 0, false)),
            (Some(Item::MetalKnuckles), 100, (20, 1, false)),
            (Some(Item::Katars), 276, (41, 1, false)),
            (Some(Item::OnionSword), 0, (5, 0, false)),
            (Some(Item::OnionSword), 276, (5, 0, false)),
            (Some(Item::Longsword), 0, (16, 1, false)),
            (Some(Item::OakPole), 0, (37, 4, true)),
            (Some(Item::OnionRod), 276, (3, 0, false)),
            (None, u16::MAX, (7211, 0, false)),
        ] {
            let mut bag = Bag::default();
            bag.weapon = weapon;
            assert_eq!(weapon_damage(bag, skill), expected);
        }
        let f = fighter(
            255,
            Values([u16::MAX; 7]),
            u16::MAX,
            u16::MAX,
            1,
            0,
            true,
            u16::MAX,
        );
        assert_eq!(
            (f.attack, f.defense, f.accuracy, f.evasion),
            (u16::MAX, u16::MAX, u16::MAX, u16::MAX)
        );
    }

    #[test]
    fn physical_staff_attribute_coefficients_and_signed_equipped_player_stats() {
        let stats = Values([11, 7, 13, 9, 1, 1, 1]);
        let ordinary = fighter(10, stats, 201, 20, 1, 0, false, 3);
        let staff = fighter(10, stats, 201, 20, 1, 0, true, 3);
        assert_eq!(
            (
                ordinary.attack,
                ordinary.accuracy,
                ordinary.defense,
                ordinary.evasion
            ),
            (214, 203, 27, 24)
        );
        assert_eq!(
            (staff.attack, staff.accuracy, staff.defense, staff.evasion),
            (217, 205, 27, 24)
        );

        let world = crate::collision::CollisionWorld::new([
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
        ]);
        let authority = crate::authority::Authority::new(world, glam::Vec2::ZERO).unwrap();
        let mut state = authority.state().clone();
        state.career = career(Job::Warrior, 75);
        state.inventory = Bag::default();
        state
            .inventory
            .enable_loadout(state.career, Journey::Available)
            .unwrap();
        let naked = player(&state);
        // Two equipped copies: Aqua's DEX-2 each must lower accuracy, while
        // STR+2 each raises attack. Merely owning additional gear has no effect.
        assert!(state.inventory.add(Item::AquaRing, 2));
        assert_eq!(player(&state), naked);
        for slot in [Slot::RingLeft, Slot::RingRight] {
            assert!(state
                .inventory
                .equip_slot(slot, Some(Item::AquaRing), state.career));
        }
        let aqua = player(&state);
        assert_eq!(
            aqua.stats.get(A::Dexterity),
            naked.stats.get(A::Dexterity) - 4
        );
        assert_eq!(aqua.accuracy, naked.accuracy - 2);
        assert_eq!(aqua.attack, naked.attack + 2);
        assert_eq!(aqua.defense, naked.defense + 6);
        assert!(state.inventory.add(Item::SnowRing, 2));
        for slot in [Slot::RingLeft, Slot::RingRight] {
            assert!(state
                .inventory
                .equip_slot(slot, Some(Item::SnowRing), state.career));
        }
        let snow = player(&state);
        assert_eq!(snow.attack, naked.attack - 2);
        assert_eq!(snow.evasion, naked.evasion + 2);
        assert_eq!(snow.damage, naked.damage);
    }

    #[test]
    fn physical_mel1_strict_codec_adoption_dependencies_idempotence_and_no_grants() {
        let c = career(Job::Warrior, 1);
        let mut bag = Bag::default();
        bag.enable_loadout(c, Journey::Available).unwrap();
        let mut attrs = crate::attributes::Context::default();
        attrs.adopt(c, bag, true).unwrap();
        let mut skills = melee_skills::State::default();
        skills.adopt(c, [0; 4]).unwrap();
        let before = (c, bag, attrs.encode(), skills.encode());
        let mut context = Context::default();
        assert_eq!(context.encode(), [0; 64]);
        assert_eq!(Context::decode(&[0; 64]).unwrap(), context);
        assert!(context.adopt(c, attrs, skills, true).unwrap());
        let encoded = context.encode();
        assert_eq!(&encoded[..8], b"MEL1\x01\0\0\0");
        assert_eq!(&encoded[8..16], &identity().to_le_bytes());
        assert_eq!(&encoded[16..], &[0; 48]);
        assert_eq!(Context::decode(&encoded).unwrap(), context);
        assert!(!context.adopt(c, attrs, skills, true).unwrap());
        assert_eq!(context.encode(), encoded);
        assert_eq!((c, bag, attrs.encode(), skills.encode()), before);
        for i in 0..64 {
            let mut damaged = encoded;
            damaged[i] ^= 1;
            assert!(Context::decode(&damaged).is_err(), "enabled byte={i}");
            let mut disabled = [0; 64];
            disabled[i] = 1;
            assert!(Context::decode(&disabled).is_err(), "disabled byte={i}");
        }
        for len in 0..64 {
            assert!(Context::decode(&encoded[..len]).is_err());
        }
        assert!(Context::decode(&[0; 65]).is_err());
        let legacy = Career::start_real(Job::Warrior).unwrap();
        for bad_career in [false, true] {
            for have_attrs in [false, true] {
                for have_skills in [false, true] {
                    for ready in [false, true] {
                        if !bad_career && have_attrs && have_skills && ready {
                            continue;
                        }
                        let candidate = if bad_career { legacy } else { c };
                        let a = if have_attrs {
                            attrs
                        } else {
                            Default::default()
                        };
                        let s = if have_skills {
                            skills
                        } else {
                            Default::default()
                        };
                        let mut disabled = Context::default();
                        assert!(disabled.adopt(candidate, a, s, ready).is_err());
                        assert!(!disabled.enabled());
                        assert!(context.validate(candidate, a, s, ready).is_err());
                        assert!(context.adopt(candidate, a, s, ready).is_err());
                        assert_eq!(context.encode(), encoded);
                    }
                }
            }
        }
        context.validate(c, attrs, skills, true).unwrap();
        Context::default()
            .validate(legacy, Default::default(), Default::default(), false)
            .unwrap();
    }
}

#[cfg(test)]
mod defense_tests {
    use super::*;
    fn skills() -> melee_skills::State {
        let c = crate::jobs::Career::start_campaign_encounters(
            Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let mut s = melee_skills::State::default();
        s.adopt(c, [0; 4]).unwrap();
        s.adopt_extension(c, true).unwrap();
        s.adopt_defense(c, true).unwrap();
        s
    }
    fn pair() -> (Fighter, Fighter) {
        let a = fighter(1, Values([30; 7]), 0, 0, 98, 10, false, 0);
        (Fighter { attack: 100, ..a }, Fighter { defense: 100, ..a })
    }
    #[test]
    fn defenses_only_a_parry_ranked_monster_parries() {
        let vanguard = crate::field_spawns::table()
            .unwrap()
            .iter()
            .find(|s| crate::monster_parry::grade_of(s.id).is_some())
            .expect("a parry-ranked field spawn");
        let beast = crate::field_spawns::table()
            .unwrap()
            .iter()
            .find(|s| s.lsb.is_some() && crate::monster_parry::grade_of(s.id).is_none())
            .expect("a field spawn without a parry rank");
        let p = monster_defense(vanguard.id, 75, true, true);
        assert_eq!(p.recipient, vanguard.id);
        assert_eq!(p.eligible, [false, false, true]);
        assert_eq!(p.skills[2], crate::melee_skills::grade_cap("C", 75));
        assert!(p.shield.is_none());
        // Turned away or out of its fight, or defenses not adopted: none.
        assert_eq!(
            monster_defense(vanguard.id, 75, true, false).eligible,
            [false; 3]
        );
        assert_eq!(
            monster_defense(vanguard.id, 75, false, true).eligible,
            [false; 3]
        );
        // A monster with no parry rank never parries.
        let p = monster_defense(beast.id, 75, true, true);
        assert_eq!((p.eligible, p.skills), ([false; 3], [0; 3]));
    }
    #[test]
    fn defenses_actual_parry_cancels_before_damage_draw_and_guard_zero_floor() {
        let (a, d) = pair();
        let mut rng = skills();
        let p = DefenseProfile {
            skills: [200; 3],
            eligible: [false, false, true],
            ..Default::default()
        };
        let mut selected = None;
        for _ in 0..256 {
            let mut expected = rng;
            if expected.roll(crate::defensive_skills::chance(200, a.accuracy, None)) {
                selected = Some(expected);
                break;
            }
            rng.roll(100);
        }
        let expected = selected.unwrap();
        let out = resolve_defended(a, d, p, &mut rng);
        assert_eq!(
            out,
            DefenseOutcome {
                damage: 0,
                defense: Some(Skill::Parry),
                shield_blocked: 0,
            }
        );
        assert_eq!(rng, expected, "parry must not sample critical/pDIF/fuzz");
        assert_eq!(damage_with_guard_draws(a, d, false, 0, 50, true), 0);
        assert_eq!(damage_with_guard_draws(a, d, false, 1_000_000, 0, true), 20);
        assert_eq!(damage_with_draws(a, d, false, 1_000_000, 0), 120);
    }
    #[test]
    fn defenses_actual_guard_and_shield_reduce_damage_and_disabled_is_exact_old_rng() {
        let (a, d) = pair();
        for (skill, p) in [
            (
                Skill::Guard,
                DefenseProfile {
                    skills: [200; 3],
                    eligible: [true, false, false],
                    ..Default::default()
                },
            ),
            (
                Skill::Shield,
                DefenseProfile {
                    skills: [200; 3],
                    eligible: [false, true, false],
                    shield: Some((2, 8)),
                    ..Default::default()
                },
            ),
        ] {
            let mut rng = skills();
            let mut found = false;
            for _ in 0..1024 {
                let mut probe = rng;
                let chance =
                    crate::defensive_skills::chance(200, a.accuracy, p.shield.map(|s| s.0));
                if probe.roll(chance) {
                    let ordinary = resolve(a, d, &mut probe);
                    let outcome = resolve_defended(a, d, p, &mut rng);
                    assert_eq!(outcome.defense, Some(skill));
                    assert!(outcome.damage < ordinary);
                    assert_eq!(
                        outcome.shield_blocked,
                        if skill == Skill::Shield {
                            ordinary - outcome.damage
                        } else {
                            0
                        }
                    );
                    assert_eq!(rng, probe);
                    found = true;
                    break;
                }
                rng.roll(100);
            }
            assert!(found);
        }
        let mut old = skills();
        let mut new = old;
        assert_eq!(
            resolve_defended(a, d, DefenseProfile::default(), &mut new).damage,
            resolve(a, d, &mut old)
        );
        assert_eq!(old, new);
        let before = new;
        let outcome = resolve_defended(
            a,
            Fighter { immune: true, ..d },
            DefenseProfile {
                eligible: [true; 3],
                ..Default::default()
            },
            &mut new,
        );
        assert_eq!(outcome.damage, 0);
        assert_eq!(outcome.defense, None);
        assert_eq!(outcome.shield_blocked, 0);
        assert_eq!(new, before);
    }
    #[test]
    fn defenses_fixed_cone_is_guard_shield_only_without_damage_draw_and_no_zero_draw() {
        let mut rng = skills();
        let p = DefenseProfile {
            skills: [200; 3],
            eligible: [false, false, true],
            ..Default::default()
        };
        let before = rng;
        assert_eq!(
            resolve_fixed_defended(250, 50, p, &mut rng),
            DefenseOutcome {
                damage: 250,
                defense: None,
                shield_blocked: 0,
            }
        );
        assert_eq!(rng, before);
        let p = DefenseProfile {
            skills: [200; 3],
            eligible: [true, false, true],
            ..Default::default()
        };
        for _ in 0..256 {
            let mut expected = rng;
            if expected.roll(crate::defensive_skills::chance(200, 50, None)) {
                assert_eq!(
                    resolve_fixed_defended(250, 50, p, &mut rng),
                    DefenseOutcome {
                        damage: 125,
                        defense: Some(Skill::Guard),
                        shield_blocked: 0,
                    }
                );
                assert_eq!(rng, expected);
                break;
            }
            rng.roll(100);
        }
        let before = rng;
        assert_eq!(resolve_fixed_defended(0, 50, p, &mut rng).defense, None);
        assert_eq!(rng, before);
    }
    #[test]
    fn actual_shield_block_reports_exact_removed_damage_without_extra_random_draws() {
        let (a, d) = pair();
        let profile = DefenseProfile {
            skills: [200; 3],
            eligible: [false, true, false],
            shield: Some((2, 8)),
            ..Default::default()
        };
        let chance = crate::defensive_skills::chance(200, a.accuracy, Some(2));
        let mut rng = skills();
        let mut selected = None;
        for _ in 0..1024 {
            let mut expected = rng;
            if expected.roll(chance) {
                selected = Some(expected);
                break;
            }
            rng.roll(100);
        }
        let after_shield = selected.expect("deterministic stream contains a shield activation");

        let mut fixed_rng = rng;
        let fixed = resolve_fixed_defended(251, a.accuracy, profile, &mut fixed_rng);
        assert_eq!(fixed.defense, Some(Skill::Shield));
        assert_eq!(fixed.damage + fixed.shield_blocked, 251);
        assert_eq!(
            fixed.shield_blocked,
            251 - (251 * (100 - crate::defensive_skills::shield_reduction(2, 8)) / 100)
        );
        assert_eq!(fixed_rng, after_shield, "accounting draws no extra RNG");

        let mut expected = after_shield;
        let raw = weapon_skill_damage_with_draws(
            a,
            d,
            211,
            false,
            expected.sample_below(1_000_001),
            expected.sample_below(51),
            false,
        );
        let outcome = resolve_weapon_skill(a, d, profile, 211, false, &mut rng);
        assert_eq!(outcome.defense, Some(Skill::Shield));
        assert_eq!(outcome.damage + outcome.shield_blocked, raw);
        assert_eq!(
            rng, expected,
            "WS accounting preserves paid stream position"
        );
    }
    #[test]
    fn defenses_facing_weapon_job_and_engagement_are_recipient_properties() {
        let w = crate::collision::CollisionWorld::new([
            [[0., 0., 0.], [20., 0., 20.], [20., 0., 0.]],
            [[0., 0., 0.], [0., 0., 20.], [20., 0., 20.]],
        ]);
        let h = crate::authority::Authority::new(w, glam::Vec2::new(10., 10.)).unwrap();
        let mut s = h.state().clone();
        s.career = crate::jobs::Career::start_campaign_encounters(
            Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        s.tactical.skills = skills();
        let shield = Some((2, 1));
        let warrior = profile(
            &s,
            Job::Warrior,
            1,
            Skill::Sword,
            2,
            true,
            true,
            None,
            false,
        );
        assert_eq!(warrior.eligible, [false, false, true]);
        assert_eq!(warrior.recipient, 2);
        let monk = profile(
            &s,
            Job::Monk,
            1,
            Skill::HandToHand,
            1,
            true,
            true,
            None,
            false,
        );
        assert_eq!(monk.eligible, [true, false, false]);
        assert_eq!(monk.recipient, 1);
        assert_eq!(
            profile(&s, Job::Monk, 1, Skill::Staff, 1, true, true, None, false).eligible,
            [false, false, true]
        );
        assert_eq!(
            profile(
                &s,
                Job::BlackMage,
                1,
                Skill::Staff,
                4,
                true,
                true,
                shield,
                false
            )
            .eligible,
            [false; 3]
        );
        assert_eq!(
            profile(
                &s,
                Job::Warrior,
                1,
                Skill::Sword,
                2,
                false,
                true,
                shield,
                false
            )
            .eligible,
            [false; 3]
        );
        assert_eq!(
            profile(
                &s,
                Job::Warrior,
                1,
                Skill::Sword,
                2,
                true,
                false,
                shield,
                false
            )
            .eligible,
            [false, true, false]
        );
        assert!(defense_facing(glam::Vec3::ZERO, 0., glam::Vec3::Z));
        assert!(!defense_facing(glam::Vec3::ZERO, 0., -glam::Vec3::Z));
        assert!(!defense_facing(glam::Vec3::ZERO, 0., glam::Vec3::ZERO));
    }
}

#[cfg(test)]
mod trait_tests {
    use super::*;
    use crate::jobs::{Career, Job};

    fn career(job: Job) -> Career {
        let mut c =
            Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(50)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c
    }

    fn fighter() -> Fighter {
        Fighter {
            level: 50,
            stats: crate::attributes::Values([10; 7]),
            damage: 10,
            rank: 1,
            attack: 100,
            defense: 100,
            accuracy: 100,
            evasion: 100,
            staff: false,
            critical: false,
            critical_bonus: 0,
            critical_evasion: 0,
            critical_damage: 0,
            critical_defense: 0,
            immune: false,
        }
    }

    #[test]
    fn attack_and_defense_bonus_apply_only_when_the_pack_is_enabled() {
        let warrior = career(Job::Warrior);
        let mut f = fighter();
        trait_modifiers(warrior, false, false, &mut f);
        assert_eq!((f.attack, f.defense), (100, 100));
        trait_modifiers(warrior, true, false, &mut f);
        // Attack Bonus rank 1 at 30 is +10%; Defense Bonus rank 2 at 45 is +20%.
        assert_eq!(f.attack, crate::job_traits::scale_up(100, 10));
        assert_eq!(f.defense, crate::job_traits::scale_up(100, 20));
        // A job with neither family is unchanged even when enabled.
        let thief = career(Job::Thief);
        let mut g = fighter();
        trait_modifiers(thief, true, false, &mut g);
        assert_eq!((g.attack, g.defense), (100, 100));
    }

    #[test]
    fn evasion_bonus_applies_only_with_the_extension_pack() {
        let thief = career(Job::Thief);
        let mut f = fighter();
        trait_modifiers(thief, false, false, &mut f);
        assert_eq!(f.evasion, 100);
        // Thief at 50 has Evasion Bonus rank 3, an authored +20%.
        trait_modifiers(thief, false, true, &mut f);
        assert_eq!(f.evasion, crate::job_traits_extra::scale_up(100, 20));
        // A job without the family is unchanged even when the pack is enabled.
        let warrior = career(Job::Warrior);
        let mut g = fighter();
        trait_modifiers(warrior, false, true, &mut g);
        assert_eq!(g.evasion, 100);
    }

    #[test]
    fn trait_defense_lowers_incoming_damage_through_the_ratio() {
        let warrior = career(Job::Warrior);
        let mut defender = fighter();
        trait_modifiers(warrior, true, false, &mut defender);
        assert!(defender.defense > 100);
        let plain = damage_with_draws(fighter(), fighter(), false, 500_000, 0);
        let traited = damage_with_draws(fighter(), defender, false, 500_000, 0);
        assert!(
            traited < plain,
            "defense bonus did not reduce damage: {traited} vs {plain}"
        );
    }
    fn with_support(main: Job, support: Job) -> Career {
        let mut c = career(main);
        assert!(c.accept_elder_memories().unwrap());
        let mut bag = crate::inventory::Bag::default();
        for item in crate::support_job::ITEMS {
            assert!(bag.add(item, 1));
            assert_eq!(c.trade_elder_memories(&mut bag), Some(item));
        }
        assert!(c.observe_support_zone());
        let context = crate::jobs::ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        };
        c.change_main(support, context, crate::job_content::rules_for(c).unwrap())
            .unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(25)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c.change_main(main, context, crate::job_content::rules_for(c).unwrap())
            .unwrap();
        assert!(c.select_support(Some(support), context).unwrap());
        assert_eq!(
            c.support_level_for_selected(crate::job_content::rules_for(c).unwrap())
                .unwrap(),
            Some((support, 25))
        );
        c
    }
    #[test]
    fn paladin_and_warrior_defense_bonus_use_strongest_main_support_tier_once() {
        let paladin = with_support(Job::Paladin, Job::Warrior);
        assert_eq!(crate::paladin::defense_bonus(paladin), 15);
        assert_eq!(
            crate::job_traits::percent(paladin, crate::job_traits::Trait::DefenseBonus),
            10
        );
        let mut f = fighter();
        trait_modifiers(paladin, true, false, &mut f);
        assert_eq!(
            f.defense, 115,
            "PLD/WAR shares one family, not two multipliers"
        );

        let warrior = with_support(Job::Warrior, Job::Paladin);
        assert_eq!(crate::paladin::defense_bonus(warrior), 5);
        let mut f = fighter();
        trait_modifiers(warrior, true, false, &mut f);
        assert_eq!(f.defense, 120, "WAR/PLD retains the stronger Warrior tier");
        let mut f = fighter();
        trait_modifiers(warrior, false, false, &mut f);
        assert_eq!(
            f.defense, 105,
            "unadopted frozen traits do not suppress new PLD traits"
        );
    }
    #[test]
    fn dark_knight_and_warrior_attack_bonus_choose_one_earned_family() {
        let drk_war = with_support(Job::DarkKnight, Job::Warrior);
        let mut drk = fighter();
        trait_modifiers(drk_war, true, false, &mut drk);
        assert_eq!(drk.attack, 135, "level50 Dark Knight earns the flat35 tier");
        let war_drk = with_support(Job::Warrior, Job::DarkKnight);
        let mut war = fighter();
        war.attack = 200;
        trait_modifiers(war_drk, true, false, &mut war);
        assert_eq!(
            war.attack, 220,
            "Warrior percent wins; no extra support flat10"
        );
        let mut unadopted = fighter();
        unadopted.attack = 200;
        trait_modifiers(war_drk, false, false, &mut unadopted);
        assert_eq!(
            unadopted.attack, 210,
            "earned support25 contributes only its flat10"
        );
    }
}
