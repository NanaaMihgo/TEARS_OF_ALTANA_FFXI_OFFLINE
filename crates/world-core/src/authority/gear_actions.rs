//! What the worn kept gear gives now (`crate::gear_mods`): the static
//! modifiers and the latent bonuses whose condition holds, judged here.
use super::*;
use crate::{
    gear_mods::{self, Condition, Latent, Mod},
    party::Member,
};

/// A cast the spell book does not hold ([`State::other_magic`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OtherMagic {
    /// The retail spell id.
    pub spell: u16,
    /// The ticks left of its casting time.
    pub left: u16,
    pub target: crate::pets::Target,
}

impl State {
    /// The worn kept gear's sum of a modifier, set and latent bonuses
    /// included, and what else gives it (`State::other_bonus`).
    pub fn gear(&self, m: Mod) -> i32 {
        #[cfg(test)]
        if let Some(n) = given::of(m) {
            return n;
        }
        gear_mods::total(self.career, self.inventory, m)
            + gear_mods::worn_latents(self.career, self.inventory, m)
                .filter(|l| self.latent_holds(l))
                .map(|l| l.value)
                .sum::<i32>()
            + self.other_bonus(m)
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
        // The sets' too, which `equipment_mods` knows nothing of.
        let more = latent
            + crate::gear_sets::bonus(self.career, self.inventory, Mod::Enmity)
            + self.other_bonus(Mod::Enmity);
        crate::equipment_mods::scale_enmity_with(amount, self.inventory, more)
    }
    /// What the worn gear takes off (or adds to) a hit on the player.
    pub fn gear_taken(&self, damage: u16, kind: Mod) -> u16 {
        let damage = gear_mods::taken(damage, self.gear(Mod::DamageTaken) + self.gear(kind));
        if matches!(kind, Mod::PhysicalTaken | Mod::RangedTaken) {
            gear_mods::sentinel(damage, self.gear_sentinel())
        } else {
            damage
        }
    }
    /// The points the worn gear adds to Sentinel's while it is up.
    pub(super) fn gear_sentinel(&self) -> i32 {
        if self.paladin.active(crate::paladin::Ability::Sentinel) {
            self.gear(Mod::SentinelEffect)
        } else {
            // Fan Dance takes its power in percent off the same way.
            i32::from(
                self.job_kit
                    .power(crate::job_kit::Effect::FanDance)
                    .unwrap_or(0),
            ) / 2
        }
    }
    /// Whether the worn gear makes nothing of a hit (`NullPhysical`,
    /// `NullRanged`, `NullMagic`): a roll only while a piece does so.
    pub(super) fn gear_nullifies(&mut self, m: Mod) -> bool {
        self.gear_resists(m)
    }
    /// Whether the worn gear takes a spell's damage as healing.
    pub(super) fn gear_absorbs(&mut self, native: u16) -> bool {
        crate::magic_hit::spell(native)
            .and_then(|row| Mod::element_absorb(row.element))
            .is_some_and(|m| self.gear_resists(m))
    }
    /// The MP the worn gear makes of damage the player took, `covered` for a
    /// companion under Cover.
    pub(super) fn gear_damage_to_mp(&mut self, damage: u16, covered: bool) {
        if damage > 0 && !covered {
            job_kit_actions::struck(self);
            kit_99::struck(self, damage);
        }
        let mut percent = self.gear(Mod::AbsorbToMp);
        if covered {
            percent += self.gear(Mod::CoverToMp);
        }
        let gain = u32::from(damage) * percent.clamp(0, 100) as u32 / 100;
        if gain > 0 && self.health.hp > 0 {
            let room = self.resource_caps().mp.saturating_sub(self.magic.mana);
            self.magic.mana += gain.min(u32::from(room)) as u16;
        }
    }
    /// The ticks a modifier in seconds adds, at most `most`.
    pub(super) fn gear_ticks(&self, m: Mod, most: u16) -> u16 {
        (self.gear(m).max(0) * 60).min(i32::from(most)) as u16
    }

    /// ENGINE: Gilfinder and Treasure Hunter as the percent their traits give
    /// here, of the trait and the gear together: the first level of Gilfinder is
    /// worth 25, each further one 3 (the average of LandSandBoat's 0 to 16 in
    /// 256); each level of Treasure Hunter 25, up to LandSandBoat's 8 levels.
    pub(super) fn gear_finder(&self) -> u16 {
        match self.gear(Mod::Gilfinder).clamp(0, 8) as u16 {
            0 => 0,
            n => 25 + 3 * (n - 1),
        }
    }
    pub(super) fn gear_hunter(&self) -> u16 {
        25 * self.gear(Mod::TreasureHunter).clamp(0, 8) as u16
    }
    /// What the worn gear takes off a summon's upkeep: its own, and more on
    /// the day and in the weather of the summon's element.
    pub(super) fn gear_perpetuation(&self, pet: crate::pets::State) -> i32 {
        let mut less = self.gear(Mod::Perpetuation);
        let element = pet
            .profile_reference()
            .and_then(|p| crate::summoner::Summon::from_profile(p.id))
            .map(|s| s.element() as u8 - 1);
        if element == Some(self.day_element()) {
            less += self.gear(Mod::DayPerpetuation);
        }
        let weather = self.weather_here().and_then(crate::zone_weather::element);
        if element.is_some() && element == weather {
            less += self.gear(Mod::WeatherPerpetuation);
        }
        if let Some(m) = element.and_then(Mod::element_upkeep) {
            less += self.gear(m);
        }
        less
    }
    /// The percent the worn gear takes off a cure's cast.
    pub(super) fn gear_cure_cast(&self, spell: crate::spellbook::Spell) -> i32 {
        if spell.healing() {
            self.gear(Mod::CureCast).max(0)
        } else {
            0
        }
    }
    /// Whether a bar-element spell is on the player.
    pub(super) fn barred(&self) -> bool {
        self.real_magic.complete_effects().at(0, 1).is_some()
    }
    /// The element (0 fire .. 7 dark) of the present day.
    pub(super) fn day_element(&self) -> u8 {
        let day = self.clock.ticks() / (crate::clock::TICKS_PER_MINUTE * 1440) % 8;
        [0, 3, 5, 2, 1, 4, 6, 7][day as usize]
    }
    /// The percent a damaging spell of `element` gains by the worn gear: the
    /// day's own, and a critical hit of the spell. LandSandBoat's critical
    /// adds 10 to 40 points to the magic attack; `key` is the cast's own roll.
    pub(super) fn gear_spell_percent(&self, element: u8, key: u64, attack: u16) -> u16 {
        let mut percent = 100;
        if element == self.day_element() {
            percent += self.gear(Mod::DayDamage).max(0);
        }
        if let Some(m) = Mod::element_staff(element) {
            percent = percent * (100 + 5 * self.gear(m)).clamp(50, 200) / 100;
        }
        if let Some(m) = Mod::element_attack(element) {
            let points = self.gear(m).max(0);
            percent = percent * (100 + i32::from(attack) + points) / (100 + i32::from(attack));
        }
        let chance = self.gear_chance(Mod::MagicCritical);
        if chance > 0 && crate::zone_weather::mix(key ^ 0x4352_4954) % 100 < u64::from(chance) {
            let points = (10 + self.gear(Mod::MagicCriticalDamage)).clamp(10, 40);
            percent = percent * (100 + i32::from(attack) + points) / (100 + i32::from(attack));
        }
        percent.min(999) as u16
    }
    /// ENGINE: Occult Acumen's TP for a damaging elemental or dark spell, its
    /// percent of the MP the spell costs.
    pub(super) fn gear_occult_acumen(&mut self, cost: u16, damage: u16) {
        let percent = self.gear(Mod::OccultAcumen).clamp(0, 200) as u32;
        if damage > 0 && percent > 0 {
            let tp = u32::from(cost) * percent * (100 + self.gear(Mod::StoreTp).max(0) as u32);
            self.tactical.weapon_skill_return((tp / 10_000) as u16);
        }
    }
    /// The power of Drain and Aspir with the worn gear.
    pub(super) fn gear_drain(&self, power: u16) -> u16 {
        let more = self.gear(Mod::DrainAspir).clamp(0, 100) as u16;
        crate::job_traits_extra::scale_up(power, more)
    }
    /// Whether the hands are as Fencer wants them: one weapon of one hand, and
    /// a shield or nothing beside it.
    pub(crate) fn gear_fences(&self) -> bool {
        self.weapon_hands() == 1
            && !crate::loadout::two_handed_weapon(self.inventory.weapon)
            && crate::dual_wield::paired(self.career, self.inventory).is_none()
    }
    /// The percent of a weapon skill's first hit the worn gear makes of it by
    /// its elements: LandSandBoat adds n in 256 to the hit's fTP (`ftp`, in
    /// 1000).
    pub(super) fn gear_element_ftp(&self, id: crate::weapon_skills::Id, ftp: u32) -> u32 {
        use crate::skillchains::Element as E;
        let has = |e: E| {
            crate::retail_weapon_skills::row(id).is_some_and(|row| {
                row.chains
                    .iter()
                    .any(|c| crate::retail_weapon_skills::burst_elements(*c).contains(&e))
            })
        };
        let more: i32 = [
            (E::Earth, Mod::EarthTp),
            (E::Fire, Mod::FireTp),
            (E::Lightning, Mod::ThunderTp),
        ]
        .into_iter()
        .map(|(e, m)| (e, self.gear(m)))
        .filter(|(e, n)| *n > 0 && has(*e))
        .map(|(_, n)| n)
        .sum();
        // Any weapon skill's, and one of the day's element.
        let day = [
            E::Fire,
            E::Ice,
            E::Wind,
            E::Earth,
            E::Lightning,
            E::Water,
            E::Light,
            E::Darkness,
        ][usize::from(self.day_element() % 8)];
        let more = more
            + self.gear(Mod::AnyTp).max(0)
            + if has(day) {
                self.gear(Mod::DayTp).max(0)
            } else {
                0
            };
        let whole = 100 + more as u32 * 100_000 / 256 / ftp.max(1);
        // The Grounds' prowess (`side_systems::valor`).
        whole * (100 + self.side_run.valor.weapon_skills()) / 100
    }
    /// The song skill the worn gear's family bonus is worth. ENGINE: a level
    /// of a song counts as 100 points of singing, what one step of the
    /// engine's song powers takes.
    pub(super) fn gear_song(&self, family: crate::bard_catalog::Family) -> u16 {
        use crate::bard_catalog::Family as F;
        let m = match family {
            F::Lullaby => Mod::Lullaby,
            F::Finale => Mod::Finale,
            F::Madrigal => Mod::Madrigal,
            F::Mambo => Mod::Mambo,
            F::March => Mod::March,
            F::Paeon => Mod::Paeon,
            F::Prelude => Mod::Prelude,
            F::Carol => Mod::Carol,
            F::Elegy => Mod::Elegy,
            F::Etude => Mod::Etude,
            F::Minne => Mod::Minne,
            F::Minuet => Mod::Minuet,
            F::Requiem => Mod::Requiem,
            F::Threnody => Mod::Threnody,
            F::Virelai => Mod::Virelai,
            _ => Mod::AllSongs,
        };
        let all = if m == Mod::AllSongs {
            0
        } else {
            self.gear(Mod::AllSongs)
        };
        (self.gear(m) + all).clamp(0, 6) as u16 * 100
    }
    /// The levels the worn gear adds to a craft.
    pub(super) fn gear_craft(&self, craft: crate::crafting::Craft) -> u8 {
        let worn = Mod::craft(craft).map_or(0, |m| self.gear(m).clamp(0, 20) as u8);
        if craft == crate::crafting::Craft::Cooking {
            worn.saturating_add(self.gear_cooking())
        } else {
            worn
        }
    }
    /// The levels the knife in the main hand adds to Cooking (its latent asks
    /// for that hand).
    fn gear_cooking(&self) -> u8 {
        let Some(row) = self
            .inventory
            .equipped(crate::loadout::Slot::Main)
            .and_then(crate::kept_gear::row)
        else {
            return 0;
        };
        gear_mods::latents(row)
            .iter()
            .filter(|l| {
                l.modifier == Some(Mod::Cooking)
                    && l.condition == Condition::EquippedInSlot
                    && l.parameter == 0
            })
            .map(|l| l.value)
            .sum::<i32>()
            .clamp(0, 20) as u8
    }
    /// The TP a weapon skill made with the weapon in `slot` counts more by
    /// that weapon's own bonus (the Martial weapons' 1,000).
    pub(super) fn weapon_tp(&self, tp: u16, slot: crate::loadout::Slot) -> u16 {
        let more = self
            .inventory
            .equipped(slot)
            .and_then(crate::kept_gear::row)
            .map_or(0, |r| r.modifier(Mod::WeaponTp));
        if more == 0 {
            tp
        } else {
            gear_mods::add(tp, more).min(3000)
        }
    }
    /// A swing's interval under the worn gear's Dual Wield, Martial Arts and
    /// Haste, before every other change of it.
    pub(super) fn gear_cycle(&self, cycle: u16) -> u16 {
        if !crate::campaign_timing::enabled(self.career)
            || !gear_mods::wears_haste(self.inventory)
                && self.other_bonus(Mod::Haste) == 0
                && self.other_bonus(Mod::MartialArts) == 0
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
        n = (i32::from(n) * (100 + self.gear(Mod::DelayPercent)).clamp(50, 150) / 100) as u16;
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
            Some("amorph") => Mod::AmorphKiller,
            Some("demon") => Mod::DemonKiller,
            Some("empty") => Mod::EmptyKiller,
            Some("humanoid") => Mod::HumanoidKiller,
            Some("lizard") => Mod::LizardKiller,
            Some("luminian") => Mod::LuminianKiller,
            Some("luminion") => Mod::LuminionKiller,
            Some("vermin") => Mod::VerminKiller,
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
        let majesty = self
            .job_kit
            .power(crate::job_kit::Effect::Majesty)
            .unwrap_or(0);
        self.gear(Mod::CurePotency).clamp(0, 50) as u16
            + self.gear(Mod::CurePotencyMore).clamp(0, 30) as u16
            + majesty
    }
    /// The Magic Burst damage percent: LandSandBoat's kinds, one capped at 40.
    pub(super) fn gear_burst_bonus(&self) -> i32 {
        (self.gear(Mod::BurstBonus) + self.gear(Mod::KeptBurstBonus)).min(40)
            + self.gear(Mod::BurstBonusUncapped)
    }
    /// The worn gear's (and the meal's) magic evasion against an element.
    pub(super) fn gear_element_evasion(&self, element: u8) -> i32 {
        // LandSandBoat's bar spells are evasion of their element; the gear's
        // part of one counts here.
        let bar = self
            .real_magic
            .complete_effects()
            .at(0, 1)
            .is_some_and(|b| element == ((b.spell - 60) % 6) as u8);
        let gear = Mod::element_evasion(element).map_or(0, |m| self.gear(m));
        gear + if bar {
            self.gear(Mod::BarspellEvasion)
        } else {
            0
        }
    }
    /// How the worn gear's magic evasion moves the chance to land (in
    /// percent) of an enemy's spell of an element on the player.
    pub(super) fn gear_evasion_shift(&self, native: u16, caster: u8) -> i16 {
        let element = crate::magic_hit::spell(native).map(|row| row.element);
        let evasion =
            self.gear(Mod::MagicEvasion) + element.map_or(0, |e| self.gear_element_evasion(e));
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
    /// [`Self::gear_resists`] for a status, with what resists every one.
    pub(super) fn gear_resists_status(&mut self, m: Mod) -> bool {
        let chance = (self.gear(m) + self.gear(Mod::StatusResist)).clamp(0, 100) as u8;
        chance > 0 && self.tactical.skills.roll(chance)
    }
    /// The HP the worn gear gives and takes, and its MP, on the three-second
    /// pulse of Regen and Refresh; Regain gives and Regain Down takes TP on
    /// the same pulse.
    pub(super) fn gear_pulse(&mut self) -> (u16, u16, u16) {
        if !self.clock.ticks().is_multiple_of(180) || self.health.hp == 0 {
            return (0, 0, 0);
        }
        let given = self.gear(Mod::Regain).clamp(0, 3000) as u16;
        if given > 0 {
            self.tactical.weapon_skill_return(given);
        }
        let regain = self.gear(Mod::RegainDown).clamp(0, 3000) as u16;
        self.tactical.spend(regain.min(self.tactical.amount()));
        self.plague_pulse();
        let least = |n: i32| n.clamp(0, 9999) as u16;
        (
            least(self.gear(Mod::Regen)),
            least(self.gear(Mod::RegenDown)),
            least(self.gear(Mod::Refresh)),
        )
    }

    /// The Fast Cast of the gifts and Caster's Roll, in percent.
    pub(super) fn fast_cast_gifts(&self) -> u16 {
        self.merits
            .job_points
            .gift_bonus(crate::job_points::modifier::FAST_CAST, self.career)
            .saturating_add(u16::from(
                self.corsair_roll
                    .strength(crate::corsair_rolls::Effect::FastCast),
            ))
    }
    /// The percent Fast Cast (traits, gear, gifts and Caster's Roll) takes off
    /// a cast, at most 80.
    pub(crate) fn fast_cast(&self) -> u32 {
        let gifts = if self.party_battle.traits_extra.enabled() {
            i32::from(self.fast_cast_gifts())
        } else {
            0
        };
        (gifts + self.gear(Mod::FastCast)).clamp(0, 80) as u32
    }
    /// The same for a song, whose own gear counts first.
    pub(crate) fn song_cast_off(&self) -> u32 {
        let own = self.gear(Mod::SongCast).clamp(0, 50) as u32;
        100 - (100 - own) * (100 - self.fast_cast()) / 100
    }
    /// The player's cast outside the spell book, as the presentation needs
    /// it: its retail spell id, the ticks left and whom it is cast on.
    pub fn other_magic(&self) -> Option<OtherMagic> {
        use crate::pets::{Recipient, Target};
        let own = Target::Friendly(Recipient::Player);
        let foe = || self.combat_target().map_or(own, Target::Enemy);
        let of = |spell, left, target| {
            Some(OtherMagic {
                spell,
                left,
                target,
            })
        };
        if let Some(c) = self.dark_magic.cast() {
            let target = c.target.map_or(own, Target::Enemy);
            return of(c.spell.native(), c.remaining, target);
        }
        if let Some(p) = self.summoner.summon() {
            return of(crate::spell_groups::SUMMON, p.remaining, own);
        }
        if let Some(p) = self.ninja_runtime.pending() {
            use crate::ninja_catalog::{by_native, Kind};
            let hostile = by_native(p.quote.native)
                .is_some_and(|n| matches!(n.family.kind(), Kind::Elemental | Kind::Enfeebling));
            let target = if hostile { foe() } else { own };
            return of(p.quote.native, p.remaining, target);
        }
        if let Some((native, left)) = self.blue_book.pending() {
            const ENEMY: u8 = 32;
            let hostile =
                crate::blue_catalog::by_native(native).is_some_and(|b| b.targets & ENEMY != 0);
            return of(native, left, if hostile { foe() } else { own });
        }
        if let Some((index, left)) = self.scholar_state.helix_pending() {
            return of(crate::scholar::HELIX[usize::from(index)].0, left, foe());
        }
        if let Some(p) = self.bard_runtime.pending(crate::bard_music::Source::Player) {
            use crate::bard_music::Aim;
            let target = match p.aim {
                Aim::Hostile(key) | Aim::BeneficialEnemy(key) => key.target,
                Aim::Friendly(r) => Target::Friendly(r),
                Aim::Party | Aim::EnemyParty => own,
            };
            return of(p.quote.song.native(), p.remaining, target);
        }
        let cast = self.expansion.casting?;
        let left = cast.ready_at.saturating_sub(self.clock.ticks());
        let left = left.min(u64::from(u16::MAX)) as u16;
        match cast.intent {
            crate::expansion_runtime::Intent::Cast(index) => {
                let spell = crate::geomancy::spell(index)?;
                let on_foe = spell.kind == crate::geomancy::Kind::Geo && spell.effect.hostile();
                let target = cast.target.filter(|_| on_foe).map_or(own, Target::Enemy);
                of(spell.id, left, target)
            }
            crate::expansion_runtime::Intent::Foil => of(crate::rune_fencer::FOIL_SPELL, left, own),
            _ => None,
        }
    }
    /// The player's cast outside the spell book (ninjutsu, blue and dark
    /// magic, a song, a summoning): its name, the ticks left and the ticks it
    /// takes in all, as the host counts them.
    pub fn other_cast_left(&self) -> Option<(&'static str, u16, u16)> {
        let of = |name, left: u16, whole: u16, percent| {
            (
                name,
                left,
                (whole - crate::real_magic::ahead(whole, percent)).max(left),
            )
        };
        if let Some(c) = self.dark_magic.cast() {
            let whole = c.spell.definition().cast_ticks;
            return Some(of(c.spell.label(), c.remaining, whole, self.fast_cast()));
        }
        if let Some(p) = self.summoner.summon() {
            return Some(of(
                p.summon.label(),
                p.remaining,
                p.windup,
                self.fast_cast(),
            ));
        }
        if let Some(p) = self.ninja_runtime.pending() {
            let name = crate::ninja_catalog::by_native(p.quote.native)?.name;
            return Some(of(name, p.remaining, p.quote.casting, self.fast_cast()));
        }
        if let Some((native, left)) = self.blue_book.pending() {
            let name = crate::blue_catalog::by_native(native)?.name;
            let whole = crate::blue_set::casting_ticks(native);
            return Some(of(name, left, whole, self.fast_cast()));
        }
        if let Some(p) = self.bard_runtime.pending(crate::bard_music::Source::Player) {
            let name = crate::bard_catalog::definition(p.quote.song).name;
            return Some(of(name, p.remaining, p.quote.casting, self.song_cast_off()));
        }
        let (name, whole, ready) = self.expansion_cast()?;
        let left = ready.saturating_sub(self.clock.ticks()) as u16;
        Some(of(name, left, whole, self.fast_cast()))
    }
    /// The percent of its casting time the spell being cast takes, under Fast
    /// Cast, Elemental Celerity, gear and the Scholar's arts.
    pub(crate) fn real_cast_percent(&self) -> u16 {
        let cast = self.real_magic.cast();
        let gear = cast.map_or(0, |cast| {
            super::scholar_actions::gear_grimoire(self, cast.spell)
                + self.gear_cure_cast(cast.spell)
        }) + self.gear(Mod::FastCast);
        let percent = if self.party_battle.traits_extra.enabled() {
            cast.map_or(100, |cast| {
                // The Fast Cast (RDM), Healing Magic Cast Time (WHM) and
                // Elemental Celerity (BLM) gifts add their percent to the
                // traits' (main job at 99).
                let gift = |m| self.merits.job_points.gift_bonus(m, self.career);
                let fast = self
                    .fast_cast_gifts()
                    .saturating_add(if cast.spell.healing() {
                        gift(crate::job_points::modifier::CURE_CAST_TIME)
                    } else {
                        0
                    });
                let celerity = if !cast.friendly() && !cast.spell.healing() {
                    self.trait_value(crate::trait_book::id::ELEMENTAL_CELERITY)
                        .saturating_add(gift(crate::job_points::modifier::ELEMENTAL_CELERITY))
                } else {
                    0
                };
                // Divine Benison: the status cures. ENGINE: its lower enmity
                // has no rule, for such a cast draws none here.
                let benison = if matches!(cast.spell as u16, 14..=20 | 143) {
                    self.trait_value(crate::trait_book::id::DIVINE_BENISON)
                } else {
                    0
                };
                let fast = gear_mods::add(fast.max(celerity).saturating_add(benison).min(80), gear);
                100u16.saturating_sub(fast).max(1)
            })
        } else {
            100u16.saturating_sub(gear.clamp(0, 99) as u16)
        };
        let percent = crate::equipment_mods::apply_cast_percent(percent, self.inventory);
        super::scholar_kit_actions::cast_percent(self, percent)
    }
    /// The ticks the spell being cast takes in all, as the host counts them:
    /// what a cast bar runs to.
    pub fn real_cast_ticks(&self) -> Option<u16> {
        let cast = self.real_magic.cast()?;
        Some(crate::real_magic::shortened(
            self.real_magic.definition(cast.spell).casting_ticks,
            self.real_cast_percent(),
        ))
    }
    /// The percent of a spell's recast left under worn haste and Fast Cast:
    /// half the Fast Cast, at most 40 %, then gear haste, at most 25 %
    /// (LandSandBoat's order). Haste magic and March shorten recasts through
    /// `crate::bard_tempo`. ENGINE: gear that slows does not lengthen it.
    pub(crate) fn spell_wait(&self) -> u8 {
        let gifts = if self.party_battle.traits_extra.enabled() {
            i32::from(self.fast_cast_gifts())
        } else {
            0
        };
        let fast = ((gifts + self.gear(Mod::FastCast)) / 2).clamp(0, 40);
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
                .sum::<i32>()
                + self.item_uses.modifier(m)
                + self.merit_bonus(m)
                - self.ailment_caps(m)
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
            self.item_uses.modifier(m) != 0
                || self.ailment_caps(m) != 0
                || gear_mods::worn_latents(self.career, self.inventory, m)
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
            HitEffect::Damage(_, n) | HitEffect::DrainHp(n) => n,
            HitEffect::Bane(foe, _, n) if foe == id => n,
            HitEffect::Down(..) | HitEffect::Control(..) => {
                if round.active() && self.tactical.skills.roll(chance) {
                    let divisor = effect_divisor(self, *round, effect.spell());
                    self.hit_status(round.opponent, effect, divisor);
                }
                return None;
            }
            _ => return None,
        };
        if !round.active() || !self.tactical.skills.roll(chance) {
            return None;
        }
        let spell = effect.spell();
        let divisor = effect_divisor(self, *round, spell);
        let amount = round.apply_extra_damage(amount.checked_div(divisor).unwrap_or(0));
        if matches!(effect, HitEffect::DrainHp(_)) {
            let most = self.resource_caps().hp;
            let healed = amount.min(most.saturating_sub(round.player_hp));
            round.player_hp += healed;
            if healed > 0 {
                self.battle.push(
                    self.clock.ticks(),
                    crate::battle::Kind::Healed {
                        amount: healed,
                        source: crate::battle::Source::Strike,
                    },
                );
            }
        }
        (amount > 0).then_some(crate::battle::AddedKind::Damage { spell, amount })
    }

    /// The status an additional effect puts on `opponent`, for half its time
    /// at the least or not at all (`divisor`, [`effect_divisor`]), and its
    /// line. ENGINE: at the strength of the engine's own spell or move.
    fn hit_status(&mut self, opponent: crate::practice::Opponent, effect: HitEffect, divisor: u16) {
        if !(1..=2).contains(&divisor) {
            return;
        }
        let now = self.clock.ticks();
        if let Some(kind) = put_status(
            &mut control_ops!(self),
            &mut self.monster_statuses,
            now,
            opponent,
            effect,
            divisor,
        ) {
            self.battle.push(now, kind);
        }
    }

    fn placed_members(&self) -> impl Iterator<Item = Member> + '_ {
        Member::ALL
            .into_iter()
            .filter(|m| self.career.party().is_active(*m) && self.party_battle.actor(*m).placed)
    }
    /// The weather the player stands in: a storm's, or the area's.
    pub(super) fn weather_now(&self) -> Option<u8> {
        kit_spells::weather(self, self.weather_here())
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
            Condition::HpUnderWithoutTp => {
                percent(self.health.hp, self.resource_caps().hp) <= n
                    && self.tactical.amount() < 1000
            }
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
            Condition::WeaponDrawnMpOver => {
                self.auto_attack.is_some() && i32::from(self.magic.mana) > n
            }
            Condition::InGarrison => {
                self.side_run.garrison.is_some()
                    && i32::from(crate::melee_skills::career_level(self.career)) >= n
            }
            Condition::InAssault => self.assault_run.is_some(),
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
                        [
                            F::Minuet,
                            F::Madrigal,
                            F::March,
                            F::Ballad,
                            F::Paeon,
                            F::Minne,
                        ]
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
            Condition::Day(d) => day() == u64::from(d),
            Condition::Zone => self
                .area
                .as_ref()
                .is_some_and(|a| i32::from(a.binding().area_ordinal) == n),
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
            Condition::JobLevel
            | Condition::JobMultiple
            | Condition::Subjob
            | Condition::MainJob
            | Condition::EquippedInSlot => false,
        }
    }
    /// The statuses the latents ask for, by the client's numbers.
    fn has_latent_status(&self, id: i32) -> bool {
        use crate::special_abilities::Ability as Special;
        let special = |a: Special| self.special.actor(0).active() == Some(a);
        match id {
            2..=4 | 16 => self.friendly_status_ids(0).contains(&(id as u16)),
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
    /// Evasion points, or percents of attack or defense, down for the seconds.
    Down(crate::monster_skills::Status, u16, u16),
    /// ENGINE: what the engine's own spell does, for the weapon's seconds.
    Control(crate::spellbook::Spell, u16),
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
/// Put a [`HitEffect::Down`] or [`HitEffect::Control`] on a monster; the line
/// the log shows for it.
pub(super) fn put_status(
    control: &mut super::control_ops::ControlOps,
    statuses: &mut crate::monster_skills::Statuses,
    now: u64,
    opponent: crate::practice::Opponent,
    effect: HitEffect,
    divisor: u16,
) -> Option<crate::battle::Kind> {
    use crate::{battle::AddedKind, friendly_afflictions::Effect as E, spellbook::Spell as S};
    let id = opponent.npc_id();
    let ticks = |seconds: u16| seconds.saturating_mul(60) / divisor.max(1);
    let status = match effect {
        HitEffect::Down(status, points, seconds) => {
            statuses.weaken(id, status, now, ticks(seconds), points);
            status
        }
        HitEffect::Control(spell, seconds) => {
            let ticks = ticks(seconds).min(crate::control_magic::duration(spell));
            if ticks == 0 || !control.apply_duration(id, spell, ticks) {
                return None;
            }
            let affliction = match spell {
                S::Paralyze => E::Paralyze,
                S::Blind => E::Blind,
                S::Silence => E::Silence,
                S::Sleep => return Some(gained(id, crate::monster_skills::Status::Sleep)),
                S::Stun => return Some(gained(id, crate::monster_skills::Status::Stun)),
                _ => return None,
            };
            return Some(crate::battle::Kind::AddedEffect {
                opponent,
                outgoing: true,
                effect: AddedKind::Affliction(affliction),
            });
        }
        _ => return None,
    };
    Some(gained(id, status))
}
fn gained(id: u32, status: crate::monster_skills::Status) -> crate::battle::Kind {
    crate::battle::Kind::MonsterStatus {
        holder: crate::monster_skills::Holder::Monster(id),
        status,
        gained: true,
    }
}
impl HitEffect {
    pub(super) fn of(row: &crate::kept_gear::Row) -> Option<(u8, Self)> {
        use crate::{monster_skills::Status as S, spellbook::Spell};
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
                147 => Self::Down(S::AttackDown, n(Mod::EffectPower), n(Mod::EffectDuration)),
                148 => Self::Down(S::EvasionDown, n(Mod::EffectPower), n(Mod::EffectDuration)),
                149 => Self::Down(S::DefenseDown, n(Mod::EffectPower), n(Mod::EffectDuration)),
                2 => Self::Control(Spell::Sleep, n(Mod::EffectDuration)),
                4 => Self::Control(Spell::Paralyze, n(Mod::EffectDuration)),
                5 => Self::Control(Spell::Blind, n(Mod::EffectDuration)),
                6 => Self::Control(Spell::Silence, n(Mod::EffectDuration)),
                10 => Self::Control(Spell::Stun, n(Mod::EffectDuration)),
                // LandSandBoat's row says 155 (Medicine) beside the Blind
                // group's burst; the mace's effect is Flash, 156.
                155 | 156 => Self::Control(Spell::Flash, n(Mod::EffectDuration)),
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
            Self::Down(crate::monster_skills::Status::EvasionDown, ..) => S::Gravity,
            Self::Down(..) => S::Dia,
            Self::Control(spell, _) => spell,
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
    /// Sentinel's points.
    pub sentinel: i32,
    pub null_physical: u8,
    /// Percent more damage of the double and the triple attack's hits.
    pub double_damage: u16,
    pub triple_damage: u16,
    /// Weapon damage a kick adds.
    pub kick_damage: u16,
    /// The weapon damage the kick's is set against.
    pub weapon_damage: u16,
    pub curse_resist: u8,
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
            counter: state.gear_chance(Mod::Counter).saturating_add(
                if state
                    .tactical
                    .abilities
                    .remaining(0, crate::job_abilities::Ability::Counterstance)
                    > 0
                {
                    state.gear_chance(Mod::CounterstanceEffect)
                } else {
                    0
                },
            ),
            zanshin: state.gear(Mod::Zanshin),
            sentinel: state.gear_sentinel(),
            null_physical: state.gear_chance(Mod::NullPhysical),
            double_damage: state.gear(Mod::DoubleAttackDamage).clamp(0, 100) as u16,
            triple_damage: state.gear(Mod::TripleAttackDamage).clamp(0, 100) as u16,
            kick_damage: state.gear(Mod::KickDamage).clamp(0, 999) as u16,
            weapon_damage: crate::physical::weapon_damage(
                state.inventory,
                state
                    .tactical
                    .skills
                    .effective(state.career, crate::melee_skills::weapon(state.inventory)),
            )
            .0
            .max(1),
            curse_resist: state.gear_chance(Mod::CurseResist),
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
    /// A kick of the round whose hit dealt `hit`: the worn kick damage joins
    /// the weapon's (ENGINE: in proportion, as the kick deals what the hit
    /// did).
    pub(super) fn kick(&self, hit: u16) -> u16 {
        let base = u32::from(self.weapon_damage);
        (u32::from(hit) * (base + u32::from(self.kick_damage)) / base).min(u32::from(u16::MAX))
            as u16
    }
}

/// Tests may set what the worn gear gives of a modifier, to watch one rule
/// alone.
#[cfg(test)]
pub(super) mod given {
    use super::Mod;
    use std::cell::RefCell;
    thread_local! {
        static NOW: RefCell<Vec<(Mod, i32)>> = const { RefCell::new(Vec::new()) };
    }
    pub(in crate::authority) fn of(m: Mod) -> Option<i32> {
        NOW.with(|now| now.borrow().iter().find(|(o, _)| *o == m).map(|(_, n)| *n))
    }
    pub(in crate::authority) fn during<T>(gear: &[(Mod, i32)], act: impl FnOnce() -> T) -> T {
        let before = NOW.with(|now| now.replace(gear.to_vec()));
        let out = act();
        NOW.with(|now| *now.borrow_mut() = before);
        out
    }
}
