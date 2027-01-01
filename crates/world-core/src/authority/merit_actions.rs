//! The retail merits (`crate::retail_merits`) at the rules they belong to.
//! The numbers are LandSandBoat's (`data/merits.yaml` and the scripts that
//! read each one); where the engine keeps another scale, a comment says so.
use super::*;
use crate::gear_mods::Mod;
use crate::magic_skills::Skill;

impl State {
    /// A merit's value for the present job and level.
    pub(crate) fn merit(&self, key: &str) -> u16 {
        self.merits.retail.value_of(key, self.career)
    }
    /// The merits that give what a worn piece can give.
    pub(super) fn merit_bonus(&self, m: Mod) -> i32 {
        let now = self.clock.ticks();
        let key = match m {
            Mod::Enmity => {
                return i32::from(self.merit("enmity_increase"))
                    - i32::from(self.merit("enmity_decrease"))
            }
            Mod::CriticalEvasion => "enemy_crit_rate",
            Mod::SpellInterruption => "spell_interruption_rate",
            Mod::KickAttack => "kick_attack_rate",
            Mod::StoreTp => "store_tp_effect",
            Mod::Zanshin => "zanshin_attack_rate",
            Mod::RapidShot => "rapid_shot_rate",
            Mod::EnspellDamage => "enspell_damage",
            Mod::BarspellEvasion => "bar_spell_effect",
            Mod::CureCast => "cure_cast_time",
            Mod::MagicAccuracy => "magic_accuracy",
            Mod::Hp if self.ninja_runtime.stance() == Some(crate::ninja_runtime::Stance::Yonin) => {
                "yonin_effect"
            }
            Mod::SubtleBlow if self.expansion.swordplay > 0 => "sleight_of_sword",
            Mod::FastCast if self.warded(now) => "inspiration",
            _ => return 0,
        };
        self.merit(key).into()
    }
    /// Whether Vallation or Valiance is up.
    fn warded(&self, now: u64) -> bool {
        use crate::expansion_runtime::Timer;
        self.expansion.active(Timer::Vallation, now) || self.expansion.active(Timer::Valiance, now)
    }
    /// The recast merits: each cuts its ability's wait once, as it begins.
    pub(crate) fn merit_recasts(&mut self) {
        use crate::jobs::Job as J;
        use crate::{
            dark_knight::Ability as Drk, expansion_runtime::Ability as Xpn,
            job_abilities::Ability as Job, paladin::Ability as Pld,
            party_abilities::Ability as Pty, ranger::Ability as Rng, samurai::Ability as Sam,
            support_abilities::Ability as Sup, thf_toolkit::Thf,
        };
        let retail = self.merits.retail;
        if !retail.active() {
            return;
        }
        let career = self.career;
        let less = |key: &str| u32::from(retail.value_of(key, career)) * 60;
        let now = self.clock.ticks();
        match career.main() {
            Some(J::Warrior) => {
                let book = &mut self.tactical.abilities;
                book.shorten(Job::Berserk, less("berserk_recast"));
                book.shorten(Job::Defender, less("defender_recast"));
                book.shorten(Job::Aggressor, less("aggressor_recast"));
                self.party_abilities
                    .shorten(Pty::Warcry, less("warcry_recast"));
            }
            Some(J::Monk) => {
                let book = &mut self.tactical.abilities;
                book.shorten(Job::Focus, less("focus_recast"));
                book.shorten(Job::Dodge, less("dodge_recast"));
                book.shorten(Job::Chakra, less("chakra_recast"));
            }
            Some(J::WhiteMage) => self
                .tactical
                .abilities
                .shorten_divine_seal(less("divine_seal_recast"), now),
            Some(J::BlackMage) => self
                .support_abilities
                .shorten(Sup::ElementalSeal, less("elemental_seal_recast")),
            Some(J::RedMage) => self
                .tactical
                .abilities
                .shorten(Job::Convert, less("convert_recast")),
            Some(J::Thief) => {
                for (a, key) in [
                    (Thf::Flee, "flee_recast"),
                    (Thf::Hide, "hide_recast"),
                    (Thf::SneakAttack, "sneak_attack_recast"),
                    (Thf::TrickAttack, "trick_attack_recast"),
                ] {
                    self.thf.shorten(a, less(key));
                }
            }
            Some(J::Paladin) => {
                for (a, key) in [
                    (Pld::ShieldBash, "shield_bash_recast"),
                    (Pld::HolyCircle, "holy_circle_recast"),
                    (Pld::Sentinel, "sentinel_recast"),
                    (Pld::Rampart, "rampart_recast"),
                ] {
                    self.paladin.shorten(a, less(key));
                }
            }
            Some(J::DarkKnight) => {
                for (a, key) in [
                    (Drk::Souleater, "souleater_recast"),
                    (Drk::ArcaneCircle, "arcane_circle_recast"),
                    (Drk::LastResort, "last_resort_recast"),
                    // The table's key says "effect"; the client's own text for
                    // the merit is a shorter recast.
                    (Drk::WeaponBash, "weapon_bash_effect"),
                ] {
                    self.dark_knight.shorten(a, less(key));
                }
            }
            Some(J::Ranger) => {
                for (a, key) in [
                    (Rng::Camouflage, "camouflage_recast"),
                    (Rng::Sharpshot, "sharpshot_recast"),
                    (Rng::UnlimitedShot, "unlimited_shot_recast"),
                ] {
                    self.ranger.shorten(a, less(key));
                }
            }
            Some(J::Samurai) => {
                for (a, key) in [
                    (Sam::ThirdEye, "third_eye_recast"),
                    (Sam::WardingCircle, "warding_circle_recast"),
                    (Sam::Meditate, "meditate_recast"),
                ] {
                    self.samurai.shorten(a, less(key));
                }
            }
            Some(J::Geomancer) => {
                for (a, key) in [
                    (Xpn::EclipticAttrition, "ecliptic_att_recast"),
                    (Xpn::LifeCycle, "life_cycle_recast"),
                    (Xpn::BlazeOfGlory, "blaze_of_glory_recast"),
                    (Xpn::Dematerialize, "dematerialize_recast"),
                ] {
                    self.expansion.shorten(a, less(key), now);
                }
            }
            // As Weapon Bash: the client's text is a shorter recast.
            Some(J::RuneFencer) => {
                self.expansion
                    .shorten(Xpn::Gambit, less("gambit_effect"), now);
            }
            _ => {}
        }
    }
}

/// The timed spells of `crate::complete_magic` that are enhancing magic: the
/// bar spells, Auspice, Phalanx, Invisible, Sneak, Deodorize, Reraise and the
/// spikes.
fn enhancing(spell: u16) -> bool {
    spell < 204 || (249..=251).contains(&spell)
}
/// How many ticks more than its own `own` an enhancing effect lasts: `everyone`
/// on whoever it is, and Composure's on top.
fn longer(everyone: u32, composed: bool, own: u32) -> u32 {
    if composed {
        everyone + crate::support_abilities::composure_more(own + everyone)
    } else {
        everyone
    }
}
impl State {
    /// What lengthens the party's enhancing effects now: the ticks every one of
    /// them lasts longer, and whether Composure stretches the player's own.
    fn enhancing_longer(&self) -> (u32, bool) {
        let more = 60
            * u32::from(
                self.merit("enhancing_magic_duration") + self.job_rank("enhancing_magic_duration"),
            )
            // ENGINE: Naturalist's Roll's percent is of three minutes, what most of
            // these effects last.
            + 108
                * u32::from(
                    self.corsair_roll
                        .strength(crate::corsair_rolls::Effect::EnhancingDuration),
                );
        (more, self.support_abilities.composed())
    }
    /// How long an enhancing effect whose record says `left` of its own `own`
    /// ticks really has on friendly `actor` (0 the player). A lengthened
    /// effect's record runs slower than the clock ([`lengthen_effects`]), so
    /// whoever shows a timer shows this.
    pub fn enhancing_left(&self, actor: u8, left: u32, own: u32) -> u32 {
        let (everyone, composed) = self.enhancing_longer();
        let more = longer(everyone, composed && actor == 0, own);
        let (left, own, more) = (u64::from(left), u64::from(own.max(1)), u64::from(more));
        // One given for longer than its spell's time has only that much of it
        // stretched.
        let stretched = left.min(own);
        u32::try_from(left + (stretched * more).div_ceil(own)).unwrap_or(u32::MAX)
    }
    /// The player's Protect, Haste, Refresh, enspell and the other effects of
    /// the support magic, by their slot, and what each really has left.
    pub fn support_left(&self) -> impl Iterator<Item = (usize, crate::spellbook::Spell, u32)> + '_ {
        self.real_magic
            .effects
            .at(0)
            .into_iter()
            .enumerate()
            .filter_map(|(slot, b)| {
                let spell = b.spell?;
                let own = crate::support_magic::duration(spell);
                Some((slot, spell, self.enhancing_left(0, b.remaining, own)))
            })
    }
    /// The player's effects of the level 76-99 tiers and Crusade.
    pub fn expansion_left(&self) -> impl Iterator<Item = (crate::spellbook::Spell, u32)> + '_ {
        use crate::{expansion_magic as xm, spellbook::Spell};
        let mut slots = std::collections::BTreeSet::new();
        [
            Spell::ShellV,
            Spell::RegenIV,
            Spell::Crusade,
            Spell::Baramnesia,
            Spell::ProtectV,
            Spell::RegenV,
            Spell::RefreshII,
        ]
        .into_iter()
        .filter(move |s| slots.insert(xm::overlay(*s)))
        .filter_map(|s| {
            let left = self.real_magic.effects.expansion_remaining(0, s);
            (left > 0).then(|| (s, self.enhancing_left(0, left, xm::duration(s))))
        })
    }
    /// The player's timed spells (`crate::complete_magic`), by spell number.
    pub fn timed_left(&self) -> Vec<(u16, u32)> {
        self.real_magic
            .complete_effects()
            .expanded(&self.mixed.complete_magic)
            .rows()
            .filter(|r| r.actor == 0)
            .map(|r| {
                let own = crate::spellbook::Spell::decode(r.spell)
                    .map_or(0, crate::complete_magic::duration);
                let left = if enhancing(r.spell) {
                    self.enhancing_left(0, r.remaining, own)
                } else {
                    r.remaining
                };
                (r.spell, left)
            })
            .collect()
    }
    /// What the player's Stoneskin really has left (`None`: none is up).
    pub fn stoneskin_left(&self) -> Option<u32> {
        let barrier = self.party_battle.absorption.at(0);
        (barrier.capacity > 0).then(|| {
            self.enhancing_left(
                0,
                barrier.remaining.into(),
                crate::stoneskin::DURATION.into(),
            )
        })
    }
}

/// The enspells, bar spells and other enhancing effects of a Red Mage last
/// longer, and a White Mage's Regen gives more. ENGINE: it counts for every
/// such effect on the party, for the effects keep no caster; Composure's
/// longer ones count for the player's own.
pub(super) fn lengthen_effects(s: &mut State, pulses: &mut [(u16, u16); 7]) {
    let now = s.clock.ticks();
    s.job_point_holds();
    let (everyone, composed) = s.enhancing_longer();
    if everyone > 0 || composed {
        let more = |actor: u8, own: u32| longer(everyone, composed && actor == 0, own);
        s.real_magic
            .effects
            .lengthen(|actor, own| more(actor as u8, own), now);
        s.real_magic.additional.effects.lengthen(
            |r| r.actor <= 6 && enhancing(r.spell),
            |actor, own| more(actor as u8, own),
            now,
        );
        let skin = crate::stoneskin::DURATION;
        s.party_battle
            .absorption
            .lengthen(skin, more(0, skin.into()), now);
    }
    let more = 60 * u32::from(s.merit("elemental_debuff_duration"));
    if more > 0 {
        s.real_magic.additional.effects.lengthen(
            |r| (235..=240).contains(&r.spell),
            |_, _| more,
            now,
        );
    }
    let regen = s.merit("regen_effect");
    for (hp, _) in pulses.iter_mut().filter(|p| regen > 0 && p.0 > 0) {
        *hp += regen;
    }
}
/// A Red Mage's enfeebling magic lasts longer.
pub(super) fn lengthen_enfeebles(s: &mut State) {
    let more = 60
        * u32::from(s.merit("enfeebling_magic_duration") + s.job_rank("enfeebling_magic_duration"));
    if more > 0 {
        let now = s.clock.ticks();
        s.battle_group.controls.lengthen(more, now);
    }
}

const ELEMENTS: [&str; 6] = ["fire", "ice", "wind", "earth", "lightning", "water"];

fn elemental(native: u16) -> Option<usize> {
    (Skill::of(native) == Some(Skill::Elemental))
        .then(|| crate::magic_hit::spell(native))
        .flatten()
        .map(|row| usize::from(row.element))
}
/// The magic accuracy a spell has by its element and skill.
pub(super) fn spell_accuracy(s: &State, native: u16) -> i32 {
    let element = crate::magic_hit::spell(native)
        .and_then(|row| ELEMENTS.get(usize::from(row.element)))
        .map_or(0, |e| s.merit(&format!("{e}_magic_accuracy")));
    let skill = if elemental(native).is_some() {
        s.merit("elemental_magic_accuracy")
    } else {
        0
    };
    i32::from(element + skill)
}
/// The percent an elemental spell's damage has by the potency merits:
/// LandSandBoat adds their points to the magic attack bonus.
pub(super) fn spell_potency(s: &State, native: u16) -> u16 {
    let Some(element) = elemental(native).and_then(|e| ELEMENTS.get(e)) else {
        return 100;
    };
    let mut points = s.merit(&format!("{element}_magic_potency"));
    if ancient(native) {
        points += s.merit("ancient_magic_atk_bonus");
    }
    let attack = 100 + u32::from(s.magic_atk_bonus_percent());
    (100 * (attack + u32::from(points)) / attack) as u16
}
/// What the merit adds to a Banish spell's base damage.
pub(super) fn banish_damage(s: &State, spell: crate::spellbook::Spell) -> u16 {
    use crate::spellbook::Spell as S;
    match spell {
        S::Banish | S::BanishII | S::BanishIII | S::Banishga | S::BanishgaII => {
            s.merit("banish_effect")
        }
        _ => 0,
    }
}
/// The percent a magic burst of ancient magic gains.
pub(super) fn burst_damage(s: &State, native: u16) -> u16 {
    if ancient(native) {
        s.merit("ancient_magic_burst_dmg")
    } else {
        0
    }
}
fn ancient(native: u16) -> bool {
    (204..=215).contains(&native)
}
/// ENGINE: LandSandBoat gives the merit no rule; the client's text is a
/// greater amount, taken as the percent the table holds.
pub(super) fn aspir(s: &State, power: u16) -> u16 {
    crate::job_traits_extra::scale_up(power, s.merit("aspir_absorption_amount"))
}
/// Closed Position: accuracy and evasion while the player and the opponent
/// face each other.
pub(crate) fn closed_position(s: &State) -> u16 {
    let points = s.merit("closed_position");
    if points == 0 {
        return 0;
    }
    let Some(enemy) = s.practice.filter(|r| r.active()) else {
        return 0;
    };
    let Some(pose) = s.area_motion.pose(enemy.opponent.npc_id()) else {
        return 0;
    };
    let at = s.player.position;
    const HALF: f32 = std::f32::consts::FRAC_PI_4;
    if crate::aggro::facing(at, s.player.heading, pose.position, HALF)
        && crate::aggro::facing(pose.position, pose.heading, at, HALF)
    {
        points
    } else {
        0
    }
}
