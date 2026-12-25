//! What the worn kept gear gives now (`crate::gear_mods`): the static
//! modifiers and the latent bonuses whose condition holds, judged here.
use super::*;
use crate::{
    gear_mods::{self, Condition, Latent, Mod},
    party::Member,
};

impl State {
    /// The worn kept gear's sum of a modifier, latent bonuses included.
    pub fn gear(&self, m: Mod) -> i32 {
        gear_mods::total(self.career, self.inventory, m)
            + gear_mods::worn_latents(self.career, self.inventory, m)
                .filter(|l| self.latent_holds(l))
                .map(|l| l.value)
                .sum::<i32>()
    }
    /// A chance in percent the worn gear gives.
    pub(super) fn gear_chance(&self, m: Mod) -> u8 {
        self.gear(m).clamp(0, 100) as u8
    }
    /// The equipped gear's enmity percent on `amount` (threat of the
    /// player's own hits and heals).
    pub fn scale_enmity(&self, amount: u16) -> u16 {
        let latent: i32 = gear_mods::worn_latents(self.career, self.inventory, Mod::Enmity)
            .filter(|l| self.latent_holds(l))
            .map(|l| l.value)
            .sum();
        crate::equipment_mods::scale_enmity_with(amount, self.inventory, latent)
    }
    /// What the worn gear takes off (or adds to) a hit on the player.
    pub fn gear_taken(&self, damage: u16, kind: Mod) -> u16 {
        gear_mods::taken(damage, self.gear(Mod::DamageTaken) + self.gear(kind))
    }

    /// A swing's interval under the worn gear's Dual Wield, Martial Arts and
    /// Haste, before every other change of it.
    pub(super) fn gear_cycle(&self, cycle: u16) -> u16 {
        if !crate::campaign_timing::enabled(self.career) || !gear_mods::wears_haste(self.inventory)
        {
            return cycle;
        }
        let mut n = cycle;
        if crate::dual_wield::paired(self.career, self.inventory).is_some() {
            // The gear's percent joins the trait's on the summed delays.
            let left = 100 - i32::from(crate::dual_wield::reduction(self.career)).min(99);
            let geared = (left - self.gear(Mod::DualWield)).max(1);
            n = (i32::from(n) * geared / left) as u16;
        } else if self.weapon_hands() == 2 {
            n = gear_mods::add(n, -self.gear(Mod::MartialArts));
        }
        gear_mods::hasted(n, self.gear(Mod::Haste))
    }
    /// The chance in percent that the worn gear's killer effect holds a monster
    /// back.
    pub(super) fn gear_killer(&self, id: u32) -> u8 {
        let m = match crate::roe::ecosystem(id) {
            Some("beast") => Mod::BeastKiller,
            Some("plantoid") => Mod::PlantoidKiller,
            Some("aquan") => Mod::AquanKiller,
            Some("bird") => Mod::BirdKiller,
            Some("undead") => Mod::UndeadKiller,
            Some("arcana") => Mod::ArcanaKiller,
            Some("dragon") => Mod::DragonKiller,
            _ => return 0,
        };
        self.gear_chance(m)
    }
    /// The run speed's factor by the worn gear: every slowing piece counts
    /// (of the base 50), of the quickening ones the best, to 25 percent.
    pub(super) fn gear_stride(&self) -> f32 {
        let best = crate::kept_gear::worn(self.career, self.inventory)
            .map(|r| {
                let latent: i32 = gear_mods::latents(r)
                    .iter()
                    .filter(|l| l.modifier == Some(Mod::MoveSpeed) && self.latent_holds(l))
                    .map(|l| l.value)
                    .sum();
                r.modifier(Mod::MoveSpeed) + latent
            })
            .max()
            .unwrap_or(0)
            .clamp(0, 25);
        let base = (50 + self.gear(Mod::MoveSpeedStacking)).clamp(0, 100);
        base as f32 / 50. * (100 + best) as f32 / 100.
    }
    /// The Summoning skill with what the worn gear adds to it.
    pub(super) fn gear_summoning(&self) -> u16 {
        gear_mods::add(self.summoner.summoning_skill(), self.gear(Mod::Summoning))
    }
    /// A magic skill with what the worn gear adds to it.
    pub fn magic_skill(&self, skill: crate::magic_skills::Skill) -> u16 {
        let own = self.magic_skills.effective(self.career, skill);
        Mod::magic_skill(skill).map_or(own, |m| gear_mods::add(own, self.gear(m)))
    }
    /// The Cure Potency percent, at most LandSandBoat's 50.
    pub(super) fn gear_cure_potency(&self) -> u16 {
        self.gear(Mod::CurePotency).clamp(0, 50) as u16
    }
    /// The Magic Burst damage percent: LandSandBoat's kinds, one capped at 40.
    pub(super) fn gear_burst_bonus(&self) -> i32 {
        (self.gear(Mod::BurstBonus) + self.gear(Mod::KeptBurstBonus)).min(40)
            + self.gear(Mod::BurstBonusUncapped)
    }
    /// How the worn gear's magic evasion moves the chance to land (in
    /// percent) of an enemy's spell of an element on the player.
    pub(super) fn gear_evasion_shift(&self, native: u16, caster: u8) -> i16 {
        let element = crate::magic_hit::spell(native).map(|row| row.element);
        let evasion = self.gear(Mod::MagicEvasion)
            + element
                .and_then(Mod::element_evasion)
                .map_or(0, |m| self.gear(m));
        let threshold = crate::control_magic::resist_threshold(
            caster,
            crate::melee_skills::career_level(self.career),
        );
        i16::from(gear_mods::evaded(threshold, evasion)) - i16::from(threshold)
    }
    /// Whether the worn gear refuses a status on the player: a roll of the
    /// saved stream only while a piece resists it.
    pub(super) fn gear_resists(&mut self, m: Mod) -> bool {
        let chance = self.gear_chance(m);
        chance > 0 && self.tactical.skills.roll(chance)
    }
    /// The HP the worn gear gives and takes, and its MP, on the three-second
    /// pulse of Regen and Refresh; Regain Down takes TP on the same pulse.
    pub(super) fn gear_pulse(&mut self) -> (u16, u16, u16) {
        if !self.clock.ticks().is_multiple_of(180) || self.health.hp == 0 {
            return (0, 0, 0);
        }
        let regain = self.gear(Mod::RegainDown).clamp(0, 3000) as u16;
        self.tactical.spend(regain.min(self.tactical.amount()));
        let least = |n: i32| n.clamp(0, 9999) as u16;
        (
            least(self.gear(Mod::Regen)),
            least(self.gear(Mod::RegenDown)),
            least(self.gear(Mod::Refresh)),
        )
    }

    /// The Fast Cast of the traits, their gifts and Caster's Roll, in percent.
    pub(super) fn fast_cast_traits(&self) -> u16 {
        crate::job_traits_extra::fast_cast_percent(self.career)
            .saturating_add(
                self.merits
                    .job_points
                    .gift_bonus(crate::job_points::modifier::FAST_CAST, self.career),
            )
            .saturating_add(u16::from(
                self.corsair_roll
                    .strength(crate::corsair_rolls::Effect::FastCast),
            ))
    }
    /// The percent of a spell's recast left under worn haste and Fast Cast:
    /// half the Fast Cast, at most 40 %, then gear haste, at most 25 %
    /// (LandSandBoat's order). Haste magic and March shorten recasts through
    /// `crate::bard_tempo`. ENGINE: gear that slows does not lengthen it.
    pub(crate) fn spell_wait(&self) -> u8 {
        let traits = if self.party_battle.traits_extra.enabled() {
            i32::from(self.fast_cast_traits())
        } else {
            0
        };
        let fast = ((traits + self.gear(Mod::FastCast)) / 2).clamp(0, 40);
        let haste = self.gear(Mod::Haste).clamp(0, gear_mods::MOST_HASTE);
        ((100 - fast) * (10_000 - haste) / 10_000) as u8
    }

    /// The caps with what the worn gear adds while a condition of the world
    /// holds (a day, the moon, a region, a companion's job).
    pub(super) fn conditional_caps(
        &self,
        mut caps: crate::resources::Caps,
    ) -> crate::resources::Caps {
        let sum = |m: Mod| -> i32 {
            gear_mods::worn_latents(self.career, self.inventory, m)
                .filter(|l| self.latent_holds(l))
                .map(|l| l.value)
                .sum()
        };
        let most = i32::from(crate::resources::MAX_RESOURCE);
        let mut hp = (i32::from(caps.hp) + sum(Mod::Hp)).clamp(1, most);
        let mut mp = i32::from(caps.mp);
        if mp > 0 {
            mp = (mp + sum(Mod::Mp)).clamp(0, most);
            let to_mp = sum(Mod::HpToMp).clamp(0, hp - 1);
            hp -= to_mp;
            mp += to_mp;
        }
        let to_hp = sum(Mod::MpToHp).clamp(0, mp);
        hp += to_hp;
        mp -= to_hp;
        let percent = |n: i32, m: Mod, least| (n * (100 + sum(m)).max(0) / 100).clamp(least, most);
        caps.hp = percent(hp, Mod::HpPercent, 1) as u16;
        caps.mp = percent(mp, Mod::MpPercent, 0) as u16;
        caps
    }
    /// Whether a worn piece's most HP or MP hangs on the world.
    pub(super) fn wears_conditional_caps(&self) -> bool {
        gear_mods::MAXIMUM.into_iter().any(|m| {
            gear_mods::worn_latents(self.career, self.inventory, m)
                .next()
                .is_some()
        })
    }
    /// HP and MP come down when the condition ends.
    pub(super) fn settle_conditional_caps(&mut self) {
        if !self.wears_conditional_caps() {
            return;
        }
        let caps = self.resource_caps();
        self.health.hp = self.health.hp.min(caps.hp);
        self.magic.mana = self.magic.mana.min(caps.mp);
        if let Some(round) = &mut self.practice {
            round.player_hp = round.player_hp.min(caps.hp);
        }
    }

    /// The additional effect of the ammunition or the launcher of a shot that
    /// did damage: elemental damage, of any kind or a bane of one monster.
    pub(super) fn shot_effect(
        &mut self,
        shot: crate::ranged_gear::Shot,
        round: &mut crate::practice::Round,
    ) -> Option<crate::battle::AddedKind> {
        let id = round.opponent.npc_id();
        let (chance, effect) = [shot.ammo, shot.range]
            .into_iter()
            .flatten()
            .filter_map(crate::kept_gear::row)
            .find_map(HitEffect::of)?;
        let amount = match effect {
            HitEffect::Damage(_, n) => n,
            HitEffect::Bane(foe, _, n) if foe == id => n,
            _ => return None,
        };
        if !round.active() || !self.tactical.skills.roll(chance) {
            return None;
        }
        let spell = effect.spell();
        let divisor = effect_divisor(self, *round, spell);
        let amount = round.apply_extra_damage(amount.checked_div(divisor).unwrap_or(0));
        (amount > 0).then_some(crate::battle::AddedKind::Damage { spell, amount })
    }

    fn placed_members(&self) -> impl Iterator<Item = Member> + '_ {
        Member::ALL
            .into_iter()
            .filter(|m| self.career.party().is_active(*m) && self.party_battle.actor(*m).placed)
    }
    /// The weather over the area, by its id.
    fn weather_here(&self) -> Option<u8> {
        self.area.as_ref().and_then(|a| {
            crate::zone_weather::table().id_at(a.binding().area_ordinal, self.clock.ticks())
        })
    }

    fn latent_holds(&self, l: &Latent) -> bool {
        let n = l.parameter;
        let percent = |now: u16, most: u16| i32::from(now) * 100 / i32::from(most.max(1));
        let day = || self.clock.ticks() / (crate::clock::TICKS_PER_MINUTE * 1440) % 8;
        match l.condition {
            Condition::HpUnderPercent => percent(self.health.hp, self.resource_caps().hp) <= n,
            Condition::HpOverPercent => percent(self.health.hp, self.resource_caps().hp) >= n,
            Condition::MpUnderPercent => {
                let most = self.resource_caps().mp;
                most > 0 && percent(self.magic.mana, most) <= n
            }
            Condition::MpOver => i32::from(self.magic.mana) >= n,
            Condition::TpUnder => i32::from(self.tactical.amount()) < n,
            Condition::TpOver => i32::from(self.tactical.amount()) > n,
            Condition::WeaponDrawn => self.auto_attack.is_some(),
            Condition::WeaponSheathed => self.auto_attack.is_none(),
            Condition::Status => self.has_latent_status(n),
            // A party of one is no party.
            Condition::PartyMembers | Condition::PartyMembersInZone => {
                let others = self.placed_members().count() as i32;
                others > 0 && others + 1 >= n
            }
            Condition::JobInParty => self
                .placed_members()
                .any(|m| self.party_battle.seat_job(m) as i32 == n),
            Condition::SongOrRoll => {
                self.corsair_roll.active().is_some()
                    || self.bard_effects.player_songs().next().is_some()
                    || {
                        use crate::trust_combat::SongFamily as F;
                        let fx = &self.party_battle.trust_fx;
                        [F::Minuet, F::Madrigal, F::March, F::Ballad]
                            .into_iter()
                            .any(|f| fx.song_power(0, f) > 0)
                    }
            }
            Condition::TimeOfDay => {
                let hour = self.clock.calendar().game_minute / 60;
                match n {
                    0 => (6..18).contains(&hour),
                    1 => !(6..18).contains(&hour),
                    _ => !(7..17).contains(&hour),
                }
            }
            Condition::Firesday => day() == 0,
            Condition::Darksday => day() == 7,
            Condition::MoonPhase => {
                i32::from(crate::fishing::Sky::from_clock(self.clock).phase()) == n
            }
            Condition::Weather => self.weather_here().is_some_and(|w| i32::from(w) == n),
            Condition::WeatherElement => self
                .weather_here()
                .and_then(crate::zone_weather::element)
                .is_some_and(|e| i32::from(e) + 1 == n),
            Condition::Food => self.meal.item().is_some_and(|i| i32::from(i) == n),
            Condition::Pet => self
                .pets
                .player()
                .profile_reference()
                .and_then(|p| crate::summoner::Summon::from_profile(p.id))
                .is_some_and(|s| self.pets.player().alive() && s as i32 == n),
            Condition::NationControl => {
                let region = self.area.as_ref().map_or(u8::MAX, |a| {
                    crate::field_drops::region(a.binding().area_ordinal)
                });
                let own =
                    crate::conquest::owner(region) == Some(field_drop_actions::nation_rank(self).0);
                // Regions 28 and on are beyond the conquest.
                region < 28 && field_drop_actions::signet(self) && own == (n == 0)
            }
            Condition::Ecosystem => self.practice.is_some_and(|r| {
                r.active()
                    && crate::roe::ecosystem_id(r.opponent.npc_id())
                        .is_some_and(|e| i32::from(e) == n)
            }),
            // Whole levels and the support job are the career's
            // (`gear_mods::total`); no modifier some rule reads hangs on a
            // slot.
            Condition::JobLevel | Condition::Subjob | Condition::EquippedInSlot => false,
        }
    }
    /// The statuses the latents ask for, by the client's numbers.
    fn has_latent_status(&self, id: i32) -> bool {
        use crate::special_abilities::Ability as Special;
        let special = |a: Special| self.special.actor(0).active() == Some(a);
        match id {
            2..=4 => self.friendly_status_ids(0).contains(&(id as u16)),
            44 => special(Special::MightyStrikes),
            48 => special(Special::Chainspell),
            49 => special(Special::PerfectDodge),
            50 => self.paladin.active(crate::paladin::Ability::Invincible),
            51 => self
                .dark_knight
                .active(crate::dark_knight::Ability::BloodWeapon),
            52 => {
                self.bard_runtime.ability_remaining(
                    crate::bard_music::Source::Player,
                    crate::bard_music::Ability::SoulVoice,
                ) > 0
            }
            53 => self.ranger.active(crate::ranger::Ability::EagleEyeShot),
            54 => self.samurai.active(crate::samurai::Ability::MeikyoShisui),
            56 | 58 => {
                let a = if id == 56 {
                    crate::job_abilities::Ability::Berserk
                } else {
                    crate::job_abilities::Ability::Aggressor
                };
                self.tactical.abilities.remaining(0, a) > 0
            }
            163 => self.blue_book.azure(),
            64 => self
                .dark_knight
                .active(crate::dark_knight::Ability::LastResort),
            75 => self
                .dark_knight
                .active(crate::dark_knight::Ability::ArcaneCircle),
            94..=99 | 277..=282 => {
                use crate::spellbook::Spell as S;
                let spell = match id {
                    94 => S::Enfire,
                    95 => S::Enblizzard,
                    96 => S::Enaero,
                    97 => S::Enstone,
                    98 => S::Enthunder,
                    99 => S::Enwater,
                    277 => S::EnfireII,
                    278 => S::EnblizzardII,
                    279 => S::EnaeroII,
                    280 => S::EnstoneII,
                    281 => S::EnthunderII,
                    _ => S::EnwaterII,
                };
                self.real_magic.effects.enspell_spell(0) == Some(spell)
            }
            114 => self.paladin.active(crate::paladin::Ability::Cover),
            126 => self.dragoon.surge_remaining() > 0,
            368..=370 => {
                use crate::dancer::Samba;
                // Drain Samba, Aspir Samba, Haste Samba (which no one has).
                match self.dancer_state.samba() {
                    Some(Samba::AspirSambaII) => id == 369,
                    Some(_) => id == 368,
                    None => false,
                }
            }
            376 => self.dancer_state.trance_remaining() > 0,
            406 => self.mnk_toolkit.footwork_ticks() > 0,
            _ => false,
        }
    }
}

/// What a weapon does at some of its landed hits (LandSandBoat's additional
/// effect types; the kinds the engine has a rule for).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HitEffect {
    /// Damage of an element (1 fire .. 8 dark).
    Damage(u8, u16),
    DrainHp(u16),
    DrainMp(u16),
    DrainTp(u16),
    /// ENGINE: the engine's own Poison, for the weapon's seconds.
    Poison(u16),
    /// Evasion points down, for the seconds.
    EvasionDown(u16, u16),
    /// ENGINE: the engine's own Flash, for the weapon's seconds.
    Flash(u16),
    /// One of the monster's boosts off.
    Dispel,
    /// Damage of an element to one monster only.
    Bane(u32, u8, u16),
    /// Dainslaif's HP drain, by INT against the foe's.
    EnDrain,
}
/// The winds of the Sky and the god each one hurts (LandSandBoat's
/// `additional_effects.lua`).
const BANES: [(u32, u32); 4] = [
    (18161, crate::sky::SUZAKU),
    (18162, crate::sky::BYAKKO),
    (18163, crate::sky::SEIRYU),
    (18164, crate::sky::GENBU),
];
/// How much of an effect a foe resists: 1 none of it, 0 all.
pub(super) fn effect_divisor(
    state: &State,
    round: crate::practice::Round,
    spell: crate::spellbook::Spell,
) -> u16 {
    let id = round.opponent.npc_id();
    u16::from(crate::campaign_magic::resistance_divisor_with_adjustment(
        state.clock.ticks(),
        spell,
        id,
        crate::melee_skills::career_level(state.career),
        crate::melee_skills::foe_level(round),
        crate::complete_magic::resistance_adjustment(
            state.real_magic.complete_effects(),
            id,
            spell,
        ),
    ))
}
/// What Dainslaif drains at an INT difference (LandSandBoat's formula).
pub(super) fn en_drain(difference: i32) -> u16 {
    (if difference > 15 {
        (56 + (difference - 16) / 2).min(72)
    } else {
        (40 + difference).max(37)
    }) as u16
}
impl HitEffect {
    pub(super) fn of(row: &crate::kept_gear::Row) -> Option<(u8, Self)> {
        let n = |m| row.modifier(m).clamp(0, i32::from(u16::MAX)) as u16;
        let power = n(Mod::EffectDamage);
        let id = row.item as u32;
        // LandSandBoat's scripts of Balmung and Dainslaif.
        match id {
            16942 => return Some((10, Self::Dispel)),
            17651 => return Some((22, Self::EnDrain)),
            _ => {}
        }
        let effect = match n(Mod::EffectType) {
            1 if power > 0 => Self::Damage(n(Mod::EffectElement) as u8, power),
            2 => match n(Mod::EffectStatus) {
                3 => Self::Poison(n(Mod::EffectDuration)),
                148 => Self::EvasionDown(n(Mod::EffectPower), n(Mod::EffectDuration)),
                // LandSandBoat's row says 155 (Medicine) beside the Blind
                // group's burst; the mace's effect is Flash, 156.
                155 | 156 => Self::Flash(n(Mod::EffectDuration)),
                _ => return None,
            },
            5 => Self::DrainHp(power),
            6 => Self::DrainMp(power),
            7 => Self::DrainTp(power),
            10 => Self::Dispel,
            14 => {
                let (_, foe) = BANES.into_iter().find(|(item, _)| *item == id)?;
                Self::Bane(foe, n(Mod::EffectElement) as u8, power)
            }
            _ => return None,
        };
        let chance = n(Mod::EffectChance).min(100) as u8;
        (chance > 0).then_some((chance, effect))
    }
    /// The spell its element resists as (and the battle log names).
    pub(super) fn spell(self) -> crate::spellbook::Spell {
        use crate::spellbook::Spell as S;
        match self {
            Self::Damage(1, _) => S::Enfire,
            Self::Damage(2, _) | Self::Bane(_, 2, _) => S::Enblizzard,
            Self::Damage(3, _) | Self::Bane(..) => S::Enaero,
            Self::Damage(4, _) => S::Enstone,
            Self::Damage(5, _) => S::Enthunder,
            Self::Damage(6, _) => S::Enwater,
            Self::Damage(7, _) => S::Auspice,
            Self::Damage(..) | Self::DrainHp(_) | Self::DrainTp(_) | Self::EnDrain => S::Drain,
            Self::EvasionDown(..) => S::Gravity,
            Self::Flash(_) => S::Flash,
            Self::Dispel => S::Dispel,
            Self::DrainMp(_) => S::Aspir,
            Self::Poison(_) => S::Poison,
        }
    }
}

/// How many times a swing of a weapon that may land `most` hits lands, by a
/// draw of 0..100 (LandSandBoat's odds).
pub(super) fn swing_hits(most: u8, draw: u32) -> u8 {
    let within: &[u32] = match most {
        0 | 1 => &[],
        2 => &[55],
        3 => &[30, 80],
        4 => &[20, 50, 80],
        5 => &[10, 30, 60, 90],
        6 => &[10, 30, 50, 70, 90],
        7 => &[5, 20, 45, 70, 85, 95],
        _ => &[5, 20, 45, 70, 85, 95, 98],
    };
    1 + within.iter().filter(|n| draw >= **n).count() as u8
}

/// The worn gear's part in one tick of the player's melee, read before the
/// round is borrowed.
pub(super) struct Melee {
    pub store_tp: i32,
    pub physical_taken: i32,
    pub double: u8,
    pub triple: u8,
    pub counter: u8,
    pub zanshin: i32,
    /// The most hits the striking weapon's swing lands.
    pub most_hits: u8,
    pub effect: Option<(u8, HitEffect)>,
    /// Armour that burns who hits its wearer: chance and fire damage.
    pub spikes: Option<(u8, u16)>,
    /// What Dainslaif drains from this foe.
    pub en_drain: u16,
}
impl Melee {
    pub(super) fn of(state: &State, offhand: bool) -> Self {
        let paired = crate::dual_wield::paired(state.career, state.inventory);
        let striking = match paired {
            Some((_, sub)) if offhand => Some(sub),
            _ => state.inventory.weapon,
        };
        let row = striking.and_then(|item| {
            // As every worn row: the job and the level must hold.
            crate::kept_gear::worn(state.career, state.inventory).find(|r| r.item == item)
        });
        Self {
            store_tp: store_tp_bonus(state),
            physical_taken: state.gear(Mod::DamageTaken) + state.gear(Mod::PhysicalTaken),
            double: state.gear_chance(Mod::DoubleAttack),
            triple: state.gear_chance(Mod::TripleAttack),
            counter: state.gear_chance(Mod::Counter),
            zanshin: state.gear(Mod::Zanshin),
            most_hits: row
                .and_then(|r| crate::kept_gear::weapon(r.item))
                .map_or(1, |w| w.hit),
            effect: row.and_then(HitEffect::of),
            spikes: crate::kept_gear::worn(state.career, state.inventory)
                .filter(|r| {
                    crate::kept_gear::weapon(r.item).is_none() && r.modifier(Mod::EffectType) == 0
                })
                .map(|r| {
                    (
                        r.modifier(Mod::EffectChance).clamp(0, 100) as u8,
                        r.modifier(Mod::EffectDamage).clamp(0, 999) as u16,
                    )
                })
                .find(|(chance, n)| *chance > 0 && *n > 0),
            en_drain: match (row.and_then(HitEffect::of), state.practice) {
                (Some((_, HitEffect::EnDrain)), Some(round)) => {
                    let int = crate::attributes::Attribute::Intelligence;
                    let foe = crate::physical::enemy(state, round).stats.get(int);
                    en_drain(i32::from(state.player_attributes().get(int)) - i32::from(foe))
                }
                _ => 0,
            },
        }
    }
    /// The gear's chances of extra hits: the traits' block runs for them too.
    pub(super) fn strikes(&self) -> bool {
        self.double > 0 || self.triple > 0 || self.counter > 0
    }
}
