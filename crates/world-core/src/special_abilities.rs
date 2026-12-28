//! Six original special abilities with a shared two-hour actor recast.
//! Published legacy careers retain their saved timing; explicit adoption preserves
//! paid remainder. Critical potency bridges the authored damage model (approx.).
use crate::{
    jobs::{Career, Job},
    party::Member,
};
pub const SOURCE: &str = include_str!("../content/campaign/special-abilities.txt");
pub const RECORD_SIZE: usize = 128;
pub const RECAST: u32 = 7200 * 60;
pub const AFTERCAST: u16 = 180;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ability {
    MightyStrikes = 1,
    HundredFists = 2,
    Benediction = 3,
    Manafont = 4,
    Chainspell = 5,
    PerfectDodge = 6,
}
impl Ability {
    pub const ALL: [Self; 6] = [
        Self::MightyStrikes,
        Self::HundredFists,
        Self::Benediction,
        Self::Manafont,
        Self::Chainspell,
        Self::PerfectDodge,
    ];
    pub fn decode(id: u8) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|a| *a as u8 == id)
            .ok_or_else(|| "Unknown special ability; preserve save".into())
    }
    pub fn job(self) -> Job {
        Job::ALL[self as usize - 1]
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::MightyStrikes => "Mighty Strikes",
            Self::HundredFists => "Hundred Fists",
            Self::Benediction => "Benediction",
            Self::Manafont => "Manafont",
            Self::Chainspell => "Chainspell",
            Self::PerfectDodge => "Perfect Dodge",
        }
    }
    pub fn duration(self) -> u16 {
        match self {
            Self::MightyStrikes | Self::HundredFists => 45 * 60,
            Self::Benediction => 0,
            Self::Manafont | Self::Chainspell => 60 * 60,
            Self::PerfectDodge => 30 * 60,
        }
    }
    pub fn menu_id(self) -> u8 {
        128 + self as u8
    }
}
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
pub fn validate_definition() -> Result<(), String> {
    let mut lines = SOURCE
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'));
    if lines.next() != Some("FFXI_SPECIAL_ABILITIES 1") {
        return Err("Unknown special ability definitions".into());
    }
    for a in Ability::ALL {
        let row = format!(
            "ability {} {} {} 1 {} 7200",
            a as u8,
            a.label().replace(' ', "_"),
            ["WAR", "MNK", "WHM", "BLM", "RDM", "THF"][a as usize - 1],
            a.duration() / 60
        );
        if lines.next() != Some(row.as_str()) {
            return Err("Invalid special ability identity/timing".into());
        }
    }
    let expected=["policy main-only shared-recast paid-start host60 pause-freeze travel-retain death-job-change-clear-effect retain-recast",
        "policy adoption-retain-paid-legacy-remainder no-retroactive-extension no-refill no-exp-grant",
        "policy mighty-critical-potency-approx150percent hundred-quarter-normal-cycle no-tp-delay-change perfect-normal-melee-only",
        "policy chainspell-paid-mp new-casts-zero-recast retain-prior-recasts aftercast180ticks"];
    if !lines.eq(expected) {
        return Err("Unknown special ability policy".into());
    }
    Ok(())
}
/// One actor, reused for a player, companion or authored enemy behavior. It owns
/// costs/timers only; callers resolve healing and spell/melee effects normally.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Actor {
    recast: u32,
    ability: Option<Ability>,
    remaining: u16,
    legacy: bool,
    quick_spell: u16,
    aftercast: u16,
}
impl Actor {
    pub fn recast(self) -> u32 {
        self.recast
    }
    pub fn remaining(self) -> u16 {
        self.remaining
    }
    pub fn active(self) -> Option<Ability> {
        (self.remaining > 0).then_some(self.ability).flatten()
    }
    pub fn last(self) -> Option<Ability> {
        self.ability
    }
    pub fn aftercast(self) -> u16 {
        self.aftercast
    }
    pub fn begin(&mut self, ability: Ability, job: Job, ready: bool) -> bool {
        if !ready || self.recast != 0 || ability.job() != job {
            return false;
        }
        self.legacy = false;
        self.recast = RECAST;
        self.remaining = ability.duration();
        self.ability = Some(ability);
        true
    }
    pub fn tick(&mut self) {
        self.aftercast = self.aftercast.saturating_sub(1);
        self.recast = self.recast.saturating_sub(1);
        self.remaining = self.remaining.saturating_sub(1);
        if self.recast == 0 {
            self.ability = None;
            self.legacy = false;
        }
    }
    /// The special ability's shorter wait (`crate::ability_wait::rest`).
    pub(crate) fn rest_special(&mut self, less: u32) {
        crate::ability_wait::rest(&mut self.recast, RECAST, less);
    }
    pub fn clear_effect(&mut self) {
        self.remaining = 0;
    }
    pub fn melee(self, base: u16) -> u16 {
        if self.active() == Some(Ability::MightyStrikes) {
            (u32::from(base) * 150 / 100).min(u32::from(u16::MAX)) as u16
        } else {
            base
        }
    }
    pub fn cycle(self, base: u16) -> u16 {
        if self.active() == Some(Ability::HundredFists) {
            (base / 4).max(30)
        } else {
            base
        }
    }
    pub fn dodges_melee(self) -> bool {
        self.active() == Some(Ability::PerfectDodge)
    }
    pub fn chainspell(self) -> bool {
        self.active() == Some(Ability::Chainspell)
    }
    pub fn manafont(self) -> bool {
        self.active() == Some(Ability::Manafont)
    }
    fn validate(self) -> Result<(), String> {
        if self.aftercast > AFTERCAST
            || self.quick_spell != 0
                && (crate::spellbook::Spell::decode(self.quick_spell).is_err()
                    || self.aftercast < AFTERCAST - 1)
        {
            return Err("Invalid Chainspell paid cast/aftercast".into());
        }
        if self.legacy && self.recast == 0
            || self.recast > RECAST
            || self.ability.is_some() != (self.recast > 0)
            || self.legacy
                && self
                    .ability
                    .is_some_and(|a| !matches!(a, Ability::Benediction | Ability::Manafont))
            || self.remaining > 0 && self.ability.is_none()
            || self.active().is_some_and(|a| {
                self.remaining > a.duration()
                    || self.recast
                        < (if self.legacy {
                            crate::job_content::MANAFONT_RECAST
                        } else {
                            RECAST
                        }) - u32::from(a.duration() - self.remaining)
            })
        {
            return Err("Invalid special ability timer/effect".into());
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; 12], String> {
        self.validate()?;
        let mut b = [0; 12];
        b[..4].copy_from_slice(&self.recast.to_le_bytes());
        b[4] = self.ability.map_or(0, |a| a as u8);
        b[5] = u8::from(self.legacy);
        b[6..8].copy_from_slice(&self.remaining.to_le_bytes());
        b[8..10].copy_from_slice(&self.quick_spell.to_le_bytes());
        b[10..12].copy_from_slice(&self.aftercast.to_le_bytes());
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != 12 || b[5] > 1 {
            return Err("Invalid special ability actor record".into());
        }
        let a = Self {
            recast: u32::from_le_bytes(b[..4].try_into().unwrap()),
            ability: if b[4] == 0 {
                None
            } else {
                Some(Ability::decode(b[4])?)
            },
            remaining: u16::from_le_bytes(b[6..8].try_into().unwrap()),
            legacy: b[5] != 0,
            quick_spell: u16::from_le_bytes(b[8..10].try_into().unwrap()),
            aftercast: u16::from_le_bytes(b[10..12].try_into().unwrap()),
        };
        a.validate()?;
        Ok(a)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    enabled: bool,
    actors: [Actor; 7],
}
impl State {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    /// The player's shorter wait (`crate::ability_wait::rest`).
    pub(crate) fn rest_special(&mut self, less: u32) {
        self.actors[0].rest_special(less);
    }
    pub fn actor(self, id: u8) -> Actor {
        self.actors.get(id as usize).copied().unwrap_or_default()
    }
    pub fn adopt(&mut self, c: Career, royal: bool) -> Result<bool, String> {
        validate_definition()?;
        if !crate::campaign::nation_play(c.campaign()) || !royal {
            return Err("Special abilities require the Royal checkpoint".into());
        }
        if self.enabled {
            return Ok(false);
        }
        if *self != Self::default() {
            return Err("Unknown special ability state; preserve save".into());
        }
        let mut next = Self {
            enabled: true,
            ..Default::default()
        };
        next.actors[0].recast = c.benediction_cooldown().max(c.manafont_cooldown());
        next.actors[0].legacy = next.actors[0].recast > 0;
        if next.actors[0].recast > 0 {
            next.actors[0].ability = Some(if c.manafont_cooldown() >= c.benediction_cooldown() {
                Ability::Manafont
            } else {
                Ability::Benediction
            });
        }
        if c.manafont_remaining() > 0 {
            next.actors[0].ability = Some(Ability::Manafont);
            next.actors[0].remaining = c.manafont_remaining();
        }
        next.validate(c, royal, true)?;
        *self = next;
        Ok(true)
    }
    pub fn begin(&mut self, id: u8, a: Ability, job: Job, ready: bool) -> bool {
        if !self.enabled {
            return false;
        }
        self.actors
            .get_mut(id as usize)
            .is_some_and(|s| s.begin(a, job, ready))
    }
    pub fn tick(&mut self) {
        if self.enabled {
            for a in &mut self.actors {
                a.tick();
            }
        }
    }
    /// Accelerate only the cast just accepted and paid by the ordinary rules.
    /// Recasts that existed before activation are never reset.
    pub fn quicken_paid_cast(
        &mut self,
        magic: &mut crate::real_magic::State,
    ) -> Result<bool, String> {
        if !self.enabled || !self.actors[0].chainspell() {
            return Ok(false);
        }
        let Some(cast) = magic.cast() else {
            return Ok(false);
        };
        if self.actors[0].aftercast != 0 || self.actors[0].quick_spell != 0 || cast.elapsed != 0 {
            return Err("Chainspell cast did not pass the shared aftercast gate".into());
        }
        magic.quicken_paid_cast()?;
        self.actors[0].quick_spell = cast.spell as u16;
        self.actors[0].aftercast = AFTERCAST;
        Ok(true)
    }
    pub fn reconcile_cast(&mut self, magic: &mut crate::real_magic::State) -> Result<(), String> {
        let id = self.actors[0].quick_spell;
        if self.enabled && id != 0 && magic.cast().is_none() {
            magic.finish_quick_recast(crate::spellbook::Spell::decode(id)?)?;
            self.actors[0].quick_spell = 0;
        }
        Ok(())
    }
    pub fn validate_cast(self, magic: crate::real_magic::State) -> Result<(), String> {
        let id = self.actors[0].quick_spell;
        if id != 0
            && (!self.enabled
                || magic.cast().is_none_or(|c| {
                    c.spell as u16 != id || c.elapsed + 1 < magic.definition(c.spell).casting_ticks
                }))
        {
            return Err("Saved Chainspell payment/cast disagree; preserve save".into());
        }
        Ok(())
    }
    pub fn reconcile(&mut self, c: Career, alive: bool, party: crate::party_battle::State) {
        if self.actors[0]
            .active()
            .is_some_and(|a| Some(a.job()) != c.main())
            || !alive
        {
            self.actors[0].clear_effect();
        }
        for m in Member::ALL {
            if !c.party().is_active(m) || party.actor(m).hp == 0 {
                self.actors[m as usize].clear_effect();
            }
        }
    }
    pub fn validate(self, c: Career, royal: bool, alive: bool) -> Result<(), String> {
        if !self.enabled {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Disabled special abilities contain state".into())
            };
        }
        validate_definition()?;
        if self.actors[0]
            .active()
            .filter(|a| *a == Ability::Manafont)
            .map_or(0, |_| self.actors[0].remaining)
            != c.manafont_remaining()
            || !royal
            || !crate::campaign::nation_play(c.campaign())
            || self.actors[0].recast < c.benediction_cooldown().max(c.manafont_cooldown())
            || self.actors[0].legacy
                && self.actors[0].recast != c.benediction_cooldown().max(c.manafont_cooldown())
            || self.actors[0].quick_spell != 0 && c.main() != Some(Job::RedMage)
            || self.actors[0]
                .active()
                .is_some_and(|a| Some(a.job()) != c.main() || !alive)
        {
            return Err("Special ability context or legacy paid recast mismatch".into());
        }
        for (i, a) in self.actors.iter().enumerate() {
            a.validate()?;
            if i > 0 && a.legacy {
                return Err("Companion cannot inherit player legacy recast".into());
            }
            if i > 0
                && a.active().is_some_and(|s| {
                    !c.party().is_active(Member::ALL[i - 1])
                        || s.job() != crate::party_battle::job(Member::ALL[i - 1])
                })
            {
                return Err("Inactive companion special ability".into());
            }
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            if self != Self::default() {
                return Err("Disabled special ability book".into());
            }
            return Ok(b);
        }
        b[..8].copy_from_slice(b"FFXISPEC");
        b[8..12].copy_from_slice(&1u32.to_le_bytes());
        b[12..20].copy_from_slice(&identity().to_le_bytes());
        for (i, a) in self.actors.into_iter().enumerate() {
            b[24 + i * 12..36 + i * 12].copy_from_slice(&a.encode()?);
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid special ability book extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..8] != b"FFXISPEC"
            || b[8..12] != 1u32.to_le_bytes()
            || b[12..20] != identity().to_le_bytes()
            || b[20..24] != [0; 4]
            || b[108..].iter().any(|v| *v != 0)
        {
            return Err("Unknown special ability book/revision; preserve save".into());
        }
        let mut s = Self {
            enabled: true,
            ..Default::default()
        };
        for (i, a) in s.actors.iter_mut().enumerate() {
            *a = Actor::decode(&b[24 + i * 12..36 + i * 12])?;
        }
        Ok(s)
    }
}
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::authority::{Authority, Command, Request};
    pub(crate) fn fixture(job: Job) -> Authority {
        let previous = crate::steal::tests::authority_fixture();
        let area = previous.state().area.clone().unwrap();
        let mut h = Authority::new_area(
            crate::collision::CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            glam::Vec2::ZERO,
            area.binding().scene,
            area,
        )
        .unwrap()
        .with_character_storage()
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_attribute_content(true)
        .unwrap()
        .with_physical_content(true)
        .unwrap()
        .with_bard_content(true)
        .unwrap()
        .with_bard_tempo_content(true)
        .unwrap()
        .with_royal_content(true)
        .unwrap()
        .with_stars_content(true)
        .unwrap()
        .with_steal_content(true)
        .unwrap()
        .with_special_content(true)
        .unwrap();
        let mut cp = previous.checkpoint();
        let context = crate::jobs::ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        };
        {
            let cp = cp.data_mut();
            cp.career
                .change_main(
                    job,
                    context,
                    crate::job_content::rules_for(cp.career).unwrap(),
                )
                .unwrap();
        }
        {
            let cp = cp.data_mut();
            cp.career
                .award(
                    crate::campaign::progression()
                        .unwrap()
                        .threshold(35)
                        .unwrap(),
                    crate::job_content::rules_for(cp.career).unwrap(),
                )
                .unwrap();
        }
        {
            let cp = cp.data_mut();
            cp.health.hp = crate::resources::caps(cp.career).hp - 20;
        }
        {
            let cp = cp.data_mut();
            cp.magic.mana = crate::resources::caps(cp.career).mp.saturating_sub(11);
        }
        {
            let cp = cp.data_mut();
            cp.special.adopt(cp.career, true).unwrap();
        }
        h.restore(cp.clone()).unwrap();
        h
    }
    fn send(h: &mut Authority, command: Command) -> bool {
        h.receive(
            &Request {
                sequence: h.next_sequence(),
                command,
            }
            .encode()
            .unwrap(),
        )
        .unwrap()
    }
    #[test]
    fn normal_main_job_specials_pay_two_hours_preserve_resources_and_restart() {
        for a in Ability::ALL {
            let mut h = fixture(a.job());
            let before = h.checkpoint();
            let other = Ability::ALL
                .into_iter()
                .find(|other| other.job() != a.job())
                .unwrap();
            assert!(!send(&mut h, Command::UseSpecial(other)));
            assert_eq!(h.checkpoint(), before);
            assert!(send(&mut h, Command::UseSpecial(a)), "{}", a.label());
            assert_eq!(h.state().special.actor(0).recast(), RECAST);
            assert!(!send(&mut h, Command::UseSpecial(a)));
            assert_eq!(h.state().magic.mana, before.magic.mana);
            assert_eq!(h.state().career.main(), before.career.main());
            assert_eq!(h.state().inventory, before.inventory);
            assert_eq!(
                h.state().health.hp,
                if a == Ability::Benediction {
                    h.state().resource_caps().hp
                } else {
                    before.health.hp
                }
            );
            let saved = h.checkpoint();
            let mut resumed = fixture(a.job());
            resumed.restore(saved.clone()).unwrap();
            assert_eq!(resumed.checkpoint(), saved);
            assert!(send(&mut resumed, Command::TogglePause));
            resumed.advance(0.1).unwrap();
            assert_eq!(resumed.state().special, saved.special);
            assert!(send(&mut resumed, Command::TogglePause));
            resumed.advance(1. / 60.).unwrap();
            assert_eq!(resumed.state().special.actor(0).recast(), RECAST - 1);
            let request = Request {
                sequence: 1,
                command: Command::UseSpecial(a),
            }
            .encode()
            .unwrap();
            assert_eq!(
                Request::decode(&request).unwrap().command,
                Command::UseSpecial(a)
            );
            for at in 21..32 {
                let mut bad = request;
                bad[at] = 1;
                assert!(Request::decode(&bad).is_err());
            }
        }
    }
    #[test]
    fn hundred_fists_queues_fast_paired_round_and_keeps_paid_swing_when_effect_expires() {
        let mut h = fixture(Job::Monk);
        h.relocate_within_area(glam::Vec3::X, 0.).unwrap();
        let base = h.state().attack_cycle();
        assert!(send(&mut h, Command::UseSpecial(Ability::HundredFists)));
        assert_eq!(h.state().attack_cycle(), base / 4);
        assert!(send(&mut h, Command::SelectTarget(Some(0x01093199))));
        assert!(send(&mut h, Command::Engage));
        assert!(send(&mut h, Command::SetAutoAttack(false)));
        assert!(send(&mut h, Command::Attack));
        let queued = h.checkpoint();
        assert_eq!(queued.practice.unwrap().cycle_ticks, base / 4);
        assert_eq!(queued.practice.unwrap().hands(), 2);
        let mut resumed = fixture(Job::Monk);
        resumed.restore(queued.clone()).unwrap();
        assert_eq!(resumed.checkpoint(), queued);
        let mut boundary = queued.clone();
        boundary.special.actors[0].remaining = 1;
        boundary.special.actors[0].recast =
            RECAST - u32::from(Ability::HundredFists.duration()) + 1;
        resumed.restore(boundary.clone()).unwrap();
        resumed.advance(1. / 60.).unwrap();
        assert_eq!(resumed.state().special.actor(0).active(), None);
        assert_eq!(resumed.state().attack_cycle(), base);
        let paid = resumed.checkpoint();
        resumed.restore(paid.clone()).unwrap();
        assert_eq!(resumed.checkpoint(), paid);
        assert_eq!(paid.practice.unwrap().player_swing, Some(1));
        let mut missing = paid.clone();
        missing.special = Default::default();
        assert!(resumed.restore(missing.clone()).is_err());
        assert_eq!(resumed.checkpoint(), paid);
    }
    #[test]
    fn mighty_changes_actual_landed_melee_and_perfect_dodge_avoids_live_enemy_swings() {
        let mut h = fixture(Job::Warrior);
        h.relocate_within_area(glam::Vec3::X, 0.).unwrap();
        let damage = h.state().strike_damage();
        let mut cp = h.checkpoint();
        // Private RNG fixture: guarantee the first physical accuracy check lands.
        for seed in 1u64..1000 {
            let mut bytes = cp.tactical.skills.encode();
            bytes[16..24].copy_from_slice(&seed.to_le_bytes());
            let candidate = crate::melee_skills::State::decode(&bytes, cp.career).unwrap();
            let mut probe = candidate;
            if probe.roll(20) {
                cp.tactical.skills = candidate;
                break;
            }
        }
        h.restore(cp.clone()).unwrap();
        assert!(send(&mut h, Command::UseSpecial(Ability::MightyStrikes)));
        send(&mut h, Command::SelectTarget(Some(0x01093199)));
        send(&mut h, Command::Engage);
        send(&mut h, Command::SetAutoAttack(false));
        assert!(send(&mut h, Command::Attack));
        let before = h.state().practice.unwrap().enemy_hp;
        for _ in 0..15 {
            h.advance(1. / 60.).unwrap();
        }
        assert_eq!(
            before - h.state().practice.unwrap().enemy_hp,
            (u32::from(damage) * 150 / 100) as u16
        );
        let mut thief = fixture(Job::Thief);
        thief.relocate_within_area(glam::Vec3::X, 0.).unwrap();
        assert!(send(&mut thief, Command::UseSpecial(Ability::PerfectDodge)));
        send(&mut thief, Command::SelectTarget(Some(0x01093199)));
        send(&mut thief, Command::Engage);
        send(&mut thief, Command::SetAutoAttack(false));
        let hp = thief.state().health.hp;
        for _ in 0..250 {
            thief.advance(1. / 60.).unwrap();
        }
        assert_eq!(thief.state().health.hp, hp);
        assert!(thief.state().practice.unwrap().active());
        let saved = thief.checkpoint();
        thief.restore(saved.clone()).unwrap();
        assert_eq!(thief.checkpoint(), saved);
    }
    #[test]
    fn benediction_heals_nearby_live_party_without_mana_refill_or_raising_the_dead() {
        let mut h = fixture(Job::WhiteMage);
        let mut cp = h.checkpoint();
        for m in Member::ALL.into_iter().take(5) {
            cp.career.recruit_companion(m).unwrap();
            cp.career.invite_companion(m).unwrap();
        }
        {
            let cp = cp.data_mut();
            cp.party_battle = crate::party_battle::State::adopt(cp.career).unwrap();
        }
        cp.party_battle.adopt_tiered_magic().unwrap();
        h.restore(cp.clone()).unwrap();
        h.advance(1. / 60.).unwrap();
        let mut cp = h.checkpoint();
        cp.health.hp = h.state().resource_caps().hp;
        for m in cp.career.party().members() {
            assert!(cp.party_battle.actor(m).placed);
            cp.party_battle.hurt(m, 23);
        }
        cp.party_battle.hurt(Member::SanDoriaRanger, u16::MAX);
        cp.real_magic.effects.apply(
            Member::SanDoriaVanguard as u8,
            crate::spellbook::Spell::Protect,
        );
        h.restore(cp.clone()).unwrap();
        let before = h.checkpoint();
        let mut far = fixture(Job::WhiteMage);
        far.restore(before.clone()).unwrap();
        far.relocate_within_area(glam::Vec3::new(25., 0., 0.), 0.)
            .unwrap();
        assert!(!send(&mut far, Command::UseSpecial(Ability::Benediction)));
        assert_eq!(far.state().special, before.special);
        assert!(send(&mut h, Command::UseSpecial(Ability::Benediction)));
        for m in before
            .career
            .party()
            .members()
            .filter(|m| *m != Member::SanDoriaRanger)
        {
            assert_eq!(
                h.state().party_battle.actor(m).hp,
                h.state().party_battle.member_caps(m).hp
            );
            assert_eq!(
                h.state().party_battle.actor(m).mp,
                before.party_battle.actor(m).mp
            );
        }
        assert_eq!(h.state().party_battle.actor(Member::SanDoriaRanger).hp, 0);
        assert_eq!(h.state().real_magic.effects, before.real_magic.effects);
        assert_eq!(h.state().magic.mana, before.magic.mana);
        let saved = h.checkpoint();
        h.restore(saved.clone()).unwrap();
        assert_eq!(h.checkpoint(), saved);
    }
    #[test]
    fn chainspell_pays_mp_delivers_once_keeps_prior_recasts_and_has_shared_aftercast() {
        use crate::{jobs::SpellId, spellbook::Spell};
        let mut h = fixture(Job::RedMage);
        let mut cp = h.checkpoint();
        {
            let cp = cp.data_mut();
            cp.career
                .learn(
                    SpellId::new(1).unwrap(),
                    crate::job_content::rules_for(cp.career).unwrap(),
                )
                .unwrap();
        }
        cp.inventory
            .add(Spell::CureII.definition().scroll.item(), 1);
        {
            let cp = cp.data_mut();
            cp.real_magic
                .learn_scroll(
                    &mut cp.career,
                    &mut cp.inventory,
                    Spell::CureII.definition().scroll,
                    cp.journey,
                )
                .unwrap();
        }
        h.restore(cp.clone()).unwrap();
        assert!(send(&mut h, Command::CastReal(Spell::CureII)));
        for _ in 0..Spell::CureII.definition().casting_ticks + 1 {
            h.advance(1. / 60.).unwrap();
        }
        let prior = h.state().real_magic.remaining(Spell::CureII);
        assert!(prior > 0);
        let mut cp = h.checkpoint();
        cp.health.hp = h.state().resource_caps().hp - 20;
        h.restore(cp.clone()).unwrap();
        assert!(send(&mut h, Command::UseSpecial(Ability::Chainspell)));
        assert_eq!(h.state().real_magic.remaining(Spell::CureII), prior);
        assert!(!send(&mut h, Command::CastReal(Spell::CureII)));
        // Even under Chainspell a spell's animation is waited out.
        assert!(!send(&mut h, Command::CastReal(Spell::Cure)));
        for _ in 0..120 {
            h.advance(1. / 60.).unwrap();
        }
        let prior = h.state().real_magic.remaining(Spell::CureII);
        let mana = h.state().magic.mana;
        assert!(send(&mut h, Command::CastReal(Spell::Cure)));
        assert_eq!(h.state().magic.mana, mana - Spell::Cure.definition().mp);
        assert_eq!(
            h.state().real_magic.cast().unwrap().elapsed,
            Spell::Cure.definition().casting_ticks - 1
        );
        let pending = h.checkpoint();
        let mut resumed = fixture(Job::RedMage);
        resumed.restore(pending.clone()).unwrap();
        assert_eq!(resumed.checkpoint(), pending);
        resumed.advance(1. / 60.).unwrap();
        assert_eq!(
            resumed.state().health.hp,
            resumed.state().resource_caps().hp
        );
        assert!(resumed.state().real_magic.cast().is_none());
        assert_eq!(resumed.state().real_magic.remaining(Spell::Cure), 0);
        assert_eq!(
            resumed.state().real_magic.remaining(Spell::CureII),
            prior - 1
        );
        assert_eq!(
            resumed.state().real_spell_blocker(Spell::Cure),
            Some("Recovering after spellcasting")
        );
        let paid = resumed.state().magic.mana;
        assert!(!send(&mut resumed, Command::CastReal(Spell::Cure)));
        assert_eq!(resumed.state().magic.mana, paid);
        for _ in 0..AFTERCAST - 1 {
            resumed.advance(1. / 60.).unwrap();
        }
        assert_eq!(resumed.state().special.actor(0).aftercast(), 0);
        let mut cp = resumed.checkpoint();
        cp.health.hp -= 10;
        resumed.restore(cp.clone()).unwrap();
        let before_second_cast = resumed.state().magic.mana;
        assert!(send(&mut resumed, Command::CastReal(Spell::Cure)));
        assert!(send(
            &mut resumed,
            Command::Input {
                movement: glam::Vec2::X,
                yaw: 0.
            }
        ));
        assert!(resumed.state().real_magic.cast().is_none());
        assert_eq!(resumed.state().real_magic.remaining(Spell::Cure), 0);
        assert_eq!(
            resumed.state().magic.mana,
            before_second_cast,
            "interrupted: its MP returned"
        );
    }
    #[test]
    fn legacy_paid_timer_adoption_is_exact_and_new_activations_use_two_hours() {
        let mut c = crate::steal::tests::authority_fixture().checkpoint().career;
        let context = crate::jobs::ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        };
        c.change_main(
            Job::BlackMage,
            context,
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        assert!(c.begin_manafont());
        for _ in 0..30 {
            c.tick_abilities();
        }
        let before = c;
        let mut book = State::default();
        assert!(book.adopt(c, true).unwrap());
        assert_eq!(book.actor(0).recast(), c.manafont_cooldown());
        assert_eq!(book.actor(0).remaining(), c.manafont_remaining());
        assert_eq!(State::decode(&book.encode().unwrap()).unwrap(), book);
        assert_eq!(c, before);
        assert!(!book.adopt(c, true).unwrap());
        for _ in 0..10 {
            book.tick();
            c.tick_abilities();
        }
        book.validate(c, true, true).unwrap();
        for at in [0, 8, 12, 20, 108, 127] {
            let mut bad = book.encode().unwrap();
            bad[at] ^= 1;
            assert!(State::decode(&bad).is_err());
        }
    }
    #[test]
    fn shared_actor_cost_duration_melee_modes_and_codec() {
        validate_definition().unwrap();
        for a in Ability::ALL {
            let mut s = Actor::default();
            assert!(!s.begin(a, a.job(), false));
            assert_eq!(s, Actor::default());
            assert!(s.begin(a, a.job(), true));
            assert_eq!(s.recast(), RECAST);
            assert!(!s.begin(a, a.job(), true));
            assert_eq!(Actor::decode(&s.encode().unwrap()).unwrap(), s);
            if a.duration() > 0 {
                for _ in 0..a.duration() {
                    s.tick();
                }
                assert_eq!(s.active(), None);
                assert_eq!(s.recast(), RECAST - u32::from(a.duration()));
            }
        }
        let mut mighty = Actor::default();
        mighty.begin(Ability::MightyStrikes, Job::Warrior, true);
        assert_eq!(mighty.melee(100), 150);
        let mut fists = Actor::default();
        fists.begin(Ability::HundredFists, Job::Monk, true);
        assert_eq!(fists.cycle(240), 60);
        let mut dodge = Actor::default();
        dodge.begin(Ability::PerfectDodge, Job::Thief, true);
        assert!(dodge.dodges_melee());
        assert!(!dodge.manafont());
    }
}
