//! What the job point types and gifts do beyond the sums `job_points` and its
//! older readers apply: most give what a worn piece can give, so they join
//! `State::gear`. Values are LandSandBoat's (`scripts/effects`,
//! `scripts/globals/job_utils`), a rank times the script's factor.
use super::*;
use crate::{gear_mods::Mod, job_points::modifier as gift};

impl State {
    /// The main job's rank of a job point type, at level 99.
    pub(super) fn job_rank(&self, key: &str) -> u16 {
        self.merits.job_points.rank_of(key, self.career)
    }
    /// The chance in 100 of Retaliation's answer.
    pub(super) fn retaliation_chance(&self) -> u8 {
        (crate::support_abilities::RETALIATION_CHANCE + self.job_rank("retaliation_effect")) as u8
    }
    /// `n` with `factor` percent more a rank of a job point type.
    pub(super) fn job_scale(&self, n: u16, key: &str, factor: u16) -> u16 {
        crate::job_traits_extra::scale_up(n, factor * self.job_rank(key))
    }
    /// MP a type gives back: `factor` percent of the most a rank.
    pub(super) fn job_point_mana(&mut self, key: &str, factor: u16) {
        let cap = self.resource_caps().mp;
        let more = u32::from(cap) * u32::from(factor * self.job_rank(key)) / 100;
        self.magic.mana = self.magic.mana.saturating_add(more as u16).min(cap);
    }
    /// Mug's HP: a twentieth of DEX and AGI a rank, none from the undead.
    pub(super) fn job_point_mug(&mut self) {
        use crate::attributes::Attribute::{Agility, Dexterity};
        let rank = self.job_rank("mug_effect");
        if rank == 0 || self.practice.is_none_or(crate::control_magic::undead) {
            return;
        }
        let own = self.player_attributes();
        let most = (own.get(Dexterity) + own.get(Agility)) * rank / 20;
        let taken = self
            .practice
            .as_mut()
            .map_or(0, |r| r.apply_extra_damage(most));
        let cap = self.resource_caps().hp;
        self.health.heal_for_cap(taken, cap);
        if let Some(round) = &mut self.practice {
            round.player_hp = self.health.hp;
        }
    }
    /// The types that lengthen an effect whose record allows no more than its
    /// own time: the clock stands still for as long, spread over the effect.
    pub(super) fn job_point_holds(&mut self) {
        use crate::{dark_knight::Ability as Drk, jobs::Job as J, ranger::Ability as Rng};
        let now = self.clock.ticks();
        let ticks = |key: &str, seconds: u32| 60 * seconds * u32::from(self.job_rank(key));
        match self.career.main() {
            Some(J::DarkKnight) => {
                let more = ticks("souleater_duration", 1);
                self.dark_knight.hold(Drk::Souleater, more, now);
            }
            Some(J::Ranger) => {
                let more = ticks("shadowbind_duration", 1);
                self.ranger.hold(Rng::Shadowbind, more, now);
            }
            Some(J::Dancer) => {
                let (samba, jig) = (ticks("samba_duration", 2), ticks("jig_duration", 1));
                self.dancer_state.hold(samba, jig, now);
            }
            _ => {}
        }
    }
    /// What the types add to the player's pet as a fighter.
    pub(super) fn job_point_pet(&self, kind: crate::pets::Kind, f: &mut crate::physical::Fighter) {
        use crate::pets::Kind;
        let (accuracy, attack) = match kind {
            Kind::Jug | Kind::Charmed => (self.job_rank("pet_accuracy_bonus"), 0),
            Kind::Avatar => (
                self.job_rank("spirit_accuracy_bonus"),
                2 * self.job_rank("spirit_physical_attack"),
            ),
            _ => return,
        };
        f.accuracy = f.accuracy.saturating_add(accuracy);
        f.attack = f.attack.saturating_add(attack);
    }
    /// What the types and gifts add to a modifier of the worn gear.
    pub(super) fn job_point_bonus(&self, m: Mod) -> i32 {
        let points = self.merits.job_points;
        if !points.counts(self.career) {
            return 0;
        }
        let gift = match m {
            Mod::MagicEvasion => gift::MAGIC_EVASION,
            Mod::CriticalDamage => gift::CRITICAL_DAMAGE,
            Mod::CriticalDefense => gift::CRITICAL_DEFENSE,
            Mod::CounterDamage => gift::COUNTER_DAMAGE,
            Mod::EnspellDamage => gift::ENSPELL_DAMAGE,
            Mod::MartialArts => gift::MARTIAL_ARTS,
            Mod::DualWield => gift::DUAL_WIELD,
            Mod::SongCast => gift::SONG_CAST,
            Mod::PactDelay => gift::PACT_DELAY,
            Mod::Snapshot => gift::SNAPSHOT,
            Mod::FencerTp => gift::FENCER_TP,
            Mod::Healing => gift::HEALING,
            Mod::Divine => gift::DIVINE,
            Mod::Enfeebling => gift::ENFEEBLING,
            Mod::Elemental => gift::ELEMENTAL,
            Mod::Dark => gift::DARK,
            Mod::Summoning => gift::SUMMONING,
            Mod::Ninjutsu => gift::NINJUTSU,
            Mod::Blue => gift::BLUE,
            _ => 0,
        };
        let gift = if gift == 0 {
            0
        } else {
            points.gift(gift, self.career)
        };
        gift + self.job_type_bonus(m)
    }
    fn job_type_bonus(&self, m: Mod) -> i32 {
        use crate::{
            dark_knight::Ability as Drk, job_abilities::Ability as Job, jobs::Job as J,
            ninja_runtime::Stance, post75_abilities::Ability as Late, ranger::Ability as Rng,
            samurai::Ability as Sam, special_abilities::Ability as Hour,
        };
        let rank = |key: &str| i32::from(self.job_rank(key));
        let when = |on: bool, key: &str, factor: i32| if on { factor * rank(key) } else { 0 };
        let job = |a: Job| self.tactical.abilities.remaining(0, a) > 0;
        let hour = |a: Hour| self.special.actor(0).active() == Some(a);
        let shot = |a: Rng| self.ranger.active(a);
        match (self.career.main(), m) {
            (Some(J::Warrior), Mod::Attack | Mod::RangedAttack) => {
                when(job(Job::Berserk), "berserk_effect", 2)
                    + when(self.party_abilities.remaining(0) > 0, "warcry_effect", 3)
                    + when(
                        m == Mod::Attack && self.post75_abilities.active(Late::BrazenRush),
                        "brazen_rush_effect",
                        4,
                    )
            }
            (Some(J::Warrior), Mod::Defense) => when(job(Job::Defender), "defender_effect", 1),
            (Some(J::Warrior), Mod::Accuracy | Mod::RangedAccuracy) => {
                when(hour(Hour::MightyStrikes), "mighty_strikes_effect", 2)
                    + when(job(Job::Aggressor), "aggressor_effect", 1)
            }
            (Some(J::Warrior), Mod::Critical) => when(
                self.post75_abilities.active(Late::BloodRage),
                "blood_rage_effect",
                1,
            ),
            (Some(J::Monk), Mod::Accuracy) => {
                when(hour(Hour::HundredFists), "hundred_fists_effect", 2)
                    + when(job(Job::Focus), "focus_effect", 1)
            }
            (Some(J::Monk), Mod::Evasion) => when(job(Job::Dodge), "dodge_effect", 1),
            (Some(J::WhiteMage), Mod::BarspellEvasion) => 2 * rank("bar_spell_effect"),
            (Some(J::BlackMage), Mod::MagicDamage) => {
                rank("magic_damage_bonus") + when(hour(Hour::Manafont), "manafont_effect", 3)
            }
            (Some(J::RedMage), Mod::MagicDamage) => {
                when(hour(Hour::Chainspell), "chainspell_effect", 2)
            }
            (Some(J::RedMage), Mod::Accuracy) => {
                when(self.support_abilities.composed(), "composure_effect", 1)
            }
            (Some(J::Thief), Mod::MagicEvasion) => {
                when(hour(Hour::PerfectDodge), "perfect_dodge_effect", 3)
            }
            (Some(J::Paladin), Mod::ShieldBash) => 10 * rank("shield_bash_effect"),
            (Some(J::Paladin), Mod::Enmity) => when(
                self.paladin.active(crate::paladin::Ability::Sentinel),
                "sentinel_effect",
                1,
            ),
            // The worn gear's Weapon Bash counts in hundredths.
            (Some(J::DarkKnight), Mod::WeaponBash) => 1000 * rank("weapon_bash_effect"),
            (Some(J::DarkKnight), Mod::Attack) => when(
                self.dark_knight.active(Drk::LastResort),
                "last_resort_effect",
                2,
            ),
            (Some(J::Ranger), Mod::RangedAttack) => {
                when(shot(Rng::Sharpshot), "sharpshot_effect", 2)
                    + when(shot(Rng::Barrage), "barrage_effect", 3)
                    + when(shot(Rng::VelocityShot), "velocity_shot_effect", 2)
            }
            (Some(J::Ranger), Mod::Critical) => when(shot(Rng::Camouflage), "camouflage_effect", 1),
            (Some(J::Ranger), Mod::Enmity) => {
                when(shot(Rng::UnlimitedShot), "unlimited_shot_effect", -2)
            }
            (Some(J::Samurai), Mod::Defense) => {
                when(self.samurai.active(Sam::Seigan), "seigan_effect", 3)
            }
            (Some(J::Samurai), Mod::Str) => {
                when(self.samurai.active(Sam::Hasso), "hasso_effect", 1)
            }
            // In hundredths of a percent.
            (Some(J::Samurai), Mod::SkillchainDamage) => when(
                self.samurai.active(Sam::MeikyoShisui),
                "meikyo_shisui_effect",
                200,
            ),
            (Some(J::Dancer), Mod::FlourishAccuracy) => rank("flourish_i_effect"),
            (Some(J::Puppetmaster), Mod::MartialArts) => 2 * rank("martial_arts_effect"),
            (Some(J::Ninja), Mod::MagicAccuracy) => rank("ninjutsu_accuracy_bonus"),
            (Some(J::Ninja), Mod::Evasion) => when(
                self.ninja_runtime.stance() == Some(Stance::Yonin),
                "yonin_effect",
                2,
            ),
            (Some(J::Ninja), Mod::Accuracy) => when(
                self.ninja_runtime.stance() == Some(Stance::Innin),
                "innin_effect",
                1,
            ),
            (Some(J::Dragoon), Mod::MainDamage) => {
                when(self.dragoon.surge_remaining() > 0, "spirit_surge_effect", 1)
            }
            // The client's own text: the table has the types, no script them.
            (Some(J::Dancer), Mod::WaltzPotency) => 2 * rank("waltz_potency"),
            (Some(J::Beastmaster), Mod::CharmChance) => rank("charm_success_rate"),
            (Some(J::Beastmaster), Mod::RewardHp) => rank("reward_effect"),
            (Some(J::Puppetmaster), Mod::RepairPotency) => 3 * rank("repair_effect"),
            (Some(J::Corsair), Mod::RandomDeal) => 2 * rank("random_deal_effect"),
            (Some(J::Corsair), Mod::Recycle) => rank("ammo_consumption"),
            _ => 0,
        }
    }
    /// The gift that shortens the special ability's wait, and the types that
    /// shorten others.
    pub(crate) fn job_point_recasts(&mut self) {
        // An hour of the two the older records write, and the gift's minutes
        // for the job played now.
        let points = self.merits.job_points;
        let gift = if points.counts(self.career) {
            3600 * u32::from(points.gift_bonus(gift::SPECIAL_RECAST, self.career))
        } else {
            0
        };
        use crate::jobs::Job as J;
        let now = self.clock.ticks();
        let main = self.career.main();
        let less = |job: J| 3600 * 60 + if main == Some(job) { gift } else { 0 };
        // These two records hold the SP ability of whatever job used it.
        self.special.rest_special(3600 * 60 + gift);
        self.career.rest_special(3600 * 60 + gift);
        self.paladin.rest_special(less(J::Paladin));
        self.dark_knight.rest_special(less(J::DarkKnight));
        self.beastmaster.rest_special(less(J::Beastmaster));
        self.bard_runtime.rest_special(less(J::Bard));
        self.ranger.rest_special(less(J::Ranger));
        self.samurai.rest_special(less(J::Samurai));
        self.ninja_runtime.rest_special(less(J::Ninja));
        self.dragoon.rest_special(less(J::Dragoon));
        self.summoner.rest_special(less(J::Summoner));
        self.blue_book.rest_special(less(J::BlueMage));
        self.corsair_roll.rest_special(less(J::Corsair));
        self.puppetmaster.rest_special(less(J::Puppetmaster));
        self.dancer_state.rest_special(less(J::Dancer));
        self.scholar_state.rest_special(less(J::Scholar));
        if gift > 0 && matches!(main, Some(J::Geomancer | J::RuneFencer)) {
            self.expansion.rest_special(gift, now);
        }
        let steal = 120 * u32::from(self.job_rank("steal_recast"));
        self.steal.shorten(steal);
    }
}
