//! PPR1 opt-in actual combat policy, independent of the frozen gated PPQ source.
//! Authored mentor balance is not a retail-statistics claim. Fixed256: PPR1 at0,
//! revision1 at4, adopted5, zero6..8, identity8, saved proc RNG16, zero24..256.
use crate::{
    collision::{BodyObstacle, CollisionWorld},
    enemies::{Catalog, Reference},
    health::Health,
    jobs::{Career, Job},
    pets::{Kind, Owner, Pending},
    practice::{Outcome, Round},
    puppetmaster_trial::{self as trial, progress::Phase},
    puppetmaster_trial_effects::Field as Effects,
    puppetmaster_trial_instance::{self as instance, Field as Instance},
};
pub const SOURCE: &str = include_str!("../content/campaign/puppetmaster_trial_runtime.txt");
pub const RECORD_SIZE: usize = 256;
pub const OWNER_ID: u32 = 20001;
pub const OWNER_LEVEL: u8 = 70;
pub const OWNER_HP: u16 = 3300;
pub const OWNER_DAMAGE: u16 = 110;
pub const OWNER_CYCLE: u16 = 380;
pub const VALKENG_RADIUS: f32 = 0.3;
pub const VALKENG_HEIGHT: f32 = 1.8;
pub const PLACEMENT_SAMPLES_PER_RING: usize = 16;
pub const PLACEMENT_RADII: [f32; 2] = [2., 4.];
pub const PLACEMENT_VERTICAL_LIMIT: f32 = 1.;
pub const VALKENG_PROFILE: u16 = 38;
pub const VALKENG_HP: u16 = 870;
pub const VALKENG_MP: u16 = 395;
pub const STUN_DURATION: u16 = 120;
pub const SPIKES_STUN_CHANCE: u8 = 50;
pub const RNG_SEED: u64 = 0x50555052554e3031;
fn catalog() -> Result<&'static Catalog, String> {
    static DATA: std::sync::OnceLock<Result<Catalog, String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| Catalog::parse(SOURCE))
        .as_ref()
        .map_err(Clone::clone)
}
pub fn enemy_source() -> Result<&'static str, String> {
    catalog()?;
    Ok(SOURCE)
}
pub fn owner_reference() -> Result<Reference, String> {
    Ok(catalog()?.actor(trial::MENTOR_ACTOR)?.reference)
}
pub fn identity() -> u64 {
    let mut b = SOURCE.as_bytes().to_vec();
    b.extend(b"PPR1:256:rev1:flag5:identity8:rng16:reserved24..256:xorshift13-7-17-upper32:eligible-positive-lightning-only");
    for v in [
        RECORD_SIZE as u64,
        OWNER_ID.into(),
        OWNER_LEVEL.into(),
        OWNER_HP.into(),
        OWNER_DAMAGE.into(),
        OWNER_CYCLE.into(),
        VALKENG_PROFILE.into(),
        VALKENG_HP.into(),
        VALKENG_MP.into(),
        STUN_DURATION.into(),
        SPIKES_STUN_CHANCE.into(),
        RNG_SEED,
    ] {
        b.extend(v.to_le_bytes());
    }
    b.extend((PLACEMENT_SAMPLES_PER_RING as u64).to_le_bytes());
    for value in [
        VALKENG_RADIUS,
        VALKENG_HEIGHT,
        PLACEMENT_RADII[0],
        PLACEMENT_RADII[1],
        PLACEMENT_VERTICAL_LIMIT,
    ] {
        b.extend(value.to_bits().to_le_bytes());
    }
    crate::area::fingerprint(&b)
}
/// Deterministic real engagement placement, shared with the cache geometry proof.
/// No fallback ground is invented. The caller supplies actual occupied bodies.
pub fn valkeng_position(
    world: &CollisionWorld,
    owner: glam::Vec3,
    bodies: &[BodyObstacle],
) -> Result<glam::Vec3, String> {
    use glam::{Vec3, Vec3Swizzles};
    if !owner.is_finite() {
        return Err("Valkeng placement needs a finite actual owner pose".into());
    }
    (0..PLACEMENT_SAMPLES_PER_RING * PLACEMENT_RADII.len())
        .filter_map(|n| {
            let angle = n as f32 * std::f32::consts::TAU / PLACEMENT_SAMPLES_PER_RING as f32;
            let desired = owner
                + Vec3::new(angle.cos(), 0., angle.sin())
                    * PLACEMENT_RADII[n / PLACEMENT_SAMPLES_PER_RING];
            world
                .ground(desired.xz(), owner.y + PLACEMENT_VERTICAL_LIMIT)
                .map(|g| Vec3::new(desired.x, g.height, desired.z))
        })
        .find(|p| {
            (p.y - owner.y).abs() <= PLACEMENT_VERTICAL_LIMIT
                && world.can_stand(*p, VALKENG_RADIUS)
                && !bodies.iter().any(|b| b.blocks(*p))
        })
        .ok_or("No supported unoccupied Valkeng placement at actual engagement".into())
}
pub fn validate_definition() -> Result<(), String> {
    let d = catalog()?.actor(trial::MENTOR_ACTOR)?;
    if d.reference.id != OWNER_ID
        || d.reference.revision != 1
        || d.level != OWNER_LEVEL
        || d.hp != OWNER_HP
        || d.damage != OWNER_DAMAGE
        || d.base_exp != 0
        || d.gil != 0
        || crate::puppetmaster::State::default()
            .effective_caps(OWNER_LEVEL)
            .hp
            != VALKENG_HP
        || crate::puppetmaster::State::default()
            .effective_caps(OWNER_LEVEL)
            .mp
            != VALKENG_MP
    {
        return Err("PUP actual runtime authored policy differs".into());
    }
    Ok(())
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    adopted: bool,
    rng: u64,
}
impl Field {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn adopted(self) -> bool {
        self.adopted
    }
    pub fn adopt(&mut self) -> bool {
        if self.used() {
            return false;
        }
        self.adopted = true;
        self.rng = RNG_SEED;
        true
    }
    pub fn roll_spikes_stun(&mut self) -> bool {
        if !self.adopted {
            return false;
        }
        let (rng, draw) = crate::puppetmaster_damage::next_rng(self.rng);
        self.rng = rng;
        draw % 100 < u32::from(SPIKES_STUN_CHANCE)
    }
    pub fn validate(self) -> Result<(), String> {
        if self.adopted != (self.rng != 0) {
            return Err("PUP runtime RNG/adoption differs".into());
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return Ok(b);
        }
        b[..4].copy_from_slice(b"PPR1");
        b[4] = 1;
        b[5] = 1;
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16..24].copy_from_slice(&self.rng.to_le_bytes());
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("PUP runtime extent differs".into());
        }
        if b.iter().all(|x| *x == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"PPR1"
            || b[4] != 1
            || b[5] != 1
            || b[6..8] != [0; 2]
            || b[8..16] != identity().to_le_bytes()
            || b[24..].iter().any(|x| *x != 0)
        {
            return Err("PUP runtime header/source/padding differs".into());
        }
        let v = Self {
            adopted: true,
            rng: u64::from_le_bytes(b[16..24].try_into().unwrap()),
        };
        v.validate()?;
        Ok(v)
    }
}
pub struct Validation<'a> {
    pub trial: &'a trial::Field,
    pub instance: Instance,
    pub effects: Effects,
    pub runtime: Field,
    pub pets: &'a crate::pets::Field,
    pub puppetmaster: &'a crate::puppetmaster::State,
    pub feedback: &'a crate::puppetmaster_feedback::Field,
    pub toolkit: &'a crate::puppetmaster_toolkit::Field,
    pub circuits: &'a crate::puppetmaster_circuits::Field,
    pub career: Career,
    pub health: Health,
    pub scene: u64,
    pub population: u64,
    pub tick: u64,
    pub round: Option<Round>,
    pub group_active: bool,
}
pub fn matches_exception(trial: &trial::Field, pet: crate::pets::State, pending: Pending) -> bool {
    trial.boss.pet_pending().is_some_and(|p| {
        p.action.pet_source()
            && Some(p.attempt) == trial.progress.attempt()
            && trial.boss.valkeng_generation() == Some(pet.generation())
            && pending.action == p.action.action_id()
            && pending.target == p.target
            && pending.generation == pet.generation()
            && pending.scene == p.attempt.scene
            && pending.windup == p.windup
            && pending.remaining == p.remaining
            && pending.paid_mp == p.paid_mp
            && pending.paid_tp == 0
            && pet.mp() <= p.mp_after
    })
}
pub fn validate_records(v: Validation<'_>) -> Result<(), String> {
    v.runtime.validate()?;
    if !v.runtime.used() {
        return Ok(());
    }
    validate_definition()?;
    v.instance.validate()?;
    v.trial.validate()?;
    if !v.instance.adopted()
        || !v.toolkit.adopted()
        || !v.feedback.adopted()
        || !v.circuits.adopted()
    {
        return Err(
            "PUP combat runtime lacks prior instance/toolkit/feedback/circuit policies".into(),
        );
    }
    let Some(binding) = v.instance.binding() else {
        if v.effects.used() || v.trial.progress.inside() {
            return Err("PUP runtime local state survived exit".into());
        }
        return Ok(());
    };
    if v.scene != binding.attempt.scene
        || v.population != instance::derived_population()
        || v.trial.progress.attempt() != Some(binding.attempt)
        || !v.trial.progress.inside()
        || v.career.main() != Some(Job::Puppetmaster)
        || !v.career.solo_trial()
        || v.group_active
    {
        return Err("PUP actual runtime instance/solo/attempt differs".into());
    }
    let p = v.pets.hostile();
    if v.trial.progress.phase() == Phase::Lost {
        use trial::progress::Reason;
        if v.trial.progress.reason() == Reason::Defeat && v.health.hp > 0
            || v.trial.progress.reason() == Reason::Timeout
                && v.trial.progress.elapsed() != trial::progress::DEADLINE
        {
            return Err("Terminal PUP defeat/timeout lacks its actual health/clock fact".into());
        }
    }
    match v.trial.progress.phase() {
        Phase::Preparing => {
            if v.round.is_some()
                || p.present()
                || v.effects.used()
                || v.trial.boss.valkeng_generation().is_some()
            {
                return Err("Preparing PUP runtime already contains combat".into());
            }
        }
        Phase::Lost
            if v.trial.progress.engaged_ticks() == 0
                && v.trial.boss.valkeng_generation().is_none() =>
        {
            if v.round.is_some()
                || p.present()
                || v.effects.used()
                || v.trial.boss.owner_pending().is_some()
                || v.trial.boss.pet_pending().is_some()
            {
                return Err("Unengaged terminal PUP runtime fabricated combat state".into());
            }
        }
        Phase::Engaged | Phase::Won | Phase::Lost => {
            // The area clears a finished fight a few seconds after its end; the
            // hero may still be on the way to the exit then.
            if v.round.is_none() && v.trial.progress.running() {
                return Err("Engaged PUP runtime lacks owner round".into());
            }
            let reference = owner_reference()?;
            if v.round.is_some_and(|round| {
                round.opponent.npc_id() != trial::MENTOR_ACTOR
                    || round.enemy_reference() != Some(reference)
                    || round.max_hp() != OWNER_HP
            }) {
                return Err("PUP owner actual reference/resources differ".into());
            }
            let generation = v
                .trial
                .boss
                .valkeng_generation()
                .ok_or("Engaged PUP runtime lacks once-only Valkeng generation")?;
            if p.generation() != generation
                || v.effects.attempt() != Some(binding.attempt)
                || v.effects.valkeng_generation() != Some(generation)
            {
                return Err("PUP runtime actual Valkeng/effects generation differs".into());
            }
            if v.trial.progress.running() {
                if v.health.hp == 0
                    || v.round
                        .is_some_and(|r| !r.active() || r.enemy_hp <= OWNER_HP / 4)
                {
                    return Err("Running PUP runtime retained terminal owner/player outcome".into());
                }
                let key = v
                    .effects
                    .player_key()
                    .ok_or("PUP runtime player lifetime absent")?;
                if v.feedback.find(key).is_none()
                    || v.feedback.scene != v.scene
                    || v.feedback.population != v.population
                {
                    return Err("PUP runtime player lifetime differs".into());
                }
            }
            if !v.trial.boss.valkeng_defeated()
                && v.trial.progress.running()
                && (!p.alive()
                    || !p.placed()
                    || p.kind() != Some(Kind::Automaton)
                    || p.owner() != Some(Owner::Hostile(trial::MENTOR_ACTOR))
                    || p.profile_reference()
                        != Some(crate::pets::profile(VALKENG_PROFILE)?.reference)
                    || p.level() != OWNER_LEVEL
                    || p.hp() > VALKENG_HP
                    || p.mp() > VALKENG_MP
                    || p.scene() != v.scene
                    || p.population() != v.population
                    || v.puppetmaster.hostile.generation != generation)
            {
                return Err("PUP runtime actual Harlequin body/caps differs".into());
            }
            if v.trial.boss.valkeng_defeated() && p.alive() {
                return Err("Defeated Valkeng cannot respawn".into());
            }
            if let Some(receipt) = v.trial.boss.pet_pending() {
                let pending = p
                    .pending()
                    .ok_or("Paid PUP exception lacks actual PET channel")?;
                if !matches_exception(v.trial, p, pending) || receipt.mp_after > VALKENG_MP {
                    return Err("Paid PUP exception differs from actual PET channel/MP".into());
                }
                if let Some(k) = receipt.target_key {
                    if v.feedback.find(k).is_none() {
                        return Err("Paid PUP exception target lifetime retired".into());
                    }
                }
            } else if p
                .pending()
                .is_some_and(|q| q.action >= trial::boss::ACTION_BASE)
            {
                return Err("Actual PUP PET exception lacks Boss receipt".into());
            }
            if let Some(receipt) = v.trial.boss.owner_pending() {
                if receipt.attempt != binding.attempt {
                    return Err("Paid PUP owner receipt attempt differs".into());
                }
                if let Some(k) = receipt.target_key {
                    if v.feedback.find(k).is_none() {
                        return Err("Paid PUP owner target lifetime retired".into());
                    }
                }
            }
            if !v.trial.progress.running() {
                if v.trial.boss.owner_pending().is_some()
                    || v.trial.boss.pet_pending().is_some()
                    || p.pending().is_some()
                {
                    return Err("Terminal PUP runtime retained paid channels".into());
                }
                if v.trial.progress.phase() == Phase::Won
                    && (v.health.hp == 0 || v.round.is_some_and(|r| r.enemy_hp > OWNER_HP / 4))
                {
                    return Err("PUP victory lacks living actual owner concession".into());
                }
                if v.round
                    .is_some_and(|r| matches!(r.outcome, Outcome::Active))
                {
                    return Err("Terminal PUP runtime retained active owner".into());
                }
            }
        }
        _ => return Err("Active PUP runtime has non-instance progress phase".into()),
    }
    // Neither a clock query nor a domain receipt may silently advance combat.
    let _ = v.tick;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puppetmaster_actual_runtime_placement_requires_real_ground_and_unoccupied_body() {
        let empty = CollisionWorld::new([]);
        assert!(valkeng_position(&empty, glam::Vec3::ZERO, &[]).is_err());
        let world = CollisionWorld::new([
            [[-20., 0., -20.], [20., 0., 20.], [20., 0., -20.]],
            [[-20., 0., -20.], [-20., 0., 20.], [20., 0., 20.]],
        ]);
        let first = valkeng_position(&world, glam::Vec3::ZERO, &[]).unwrap();
        assert_eq!(first, glam::Vec3::new(2., 0., 0.));
        let occupied = BodyObstacle {
            feet: first,
            radius: VALKENG_RADIUS,
            height: VALKENG_HEIGHT,
        };
        let second = valkeng_position(&world, glam::Vec3::ZERO, &[occupied]).unwrap();
        assert_ne!(second, first);
        assert!(!occupied.blocks(second));
        let obstruction = BodyObstacle {
            feet: glam::Vec3::ZERO,
            radius: 10.,
            height: VALKENG_HEIGHT,
        };
        assert!(valkeng_position(&world, glam::Vec3::ZERO, &[obstruction]).is_err());
        assert!(valkeng_position(&world, glam::Vec3::NAN, &[]).is_err());
    }
    #[test]
    fn puppetmaster_actual_runtime_policy_packet_is_independent_and_zero_reward() {
        validate_definition().unwrap();
        let r = owner_reference().unwrap();
        assert_eq!((r.id, r.revision), (20001, 1));
        assert_ne!(
            trial::MENTOR_ACTOR,
            crate::limit_break::stars::maat_actor(Job::Warrior)
        );
    }
    #[test]
    fn puppetmaster_actual_runtime_rng_is_exact_saved_xorshift_and_no_implicit_adoption() {
        let mut f = Field::default();
        assert!(!f.roll_spikes_stun());
        assert!(!f.used());
        assert!(f.adopt());
        assert!(!f.adopt());
        let mut rng = RNG_SEED;
        for _ in 0..100 {
            let (next, draw) = crate::puppetmaster_damage::next_rng(rng);
            rng = next;
            assert_eq!(f.roll_spikes_stun(), draw % 100 < 50);
            assert_eq!(Field::decode(&f.encode().unwrap()).unwrap(), f);
        }
    }
    #[test]
    fn puppetmaster_actual_runtime_codec_rejects_unknown_and_noncanonical_records() {
        assert_eq!(Field::default().encode().unwrap(), [0; 256]);
        let mut f = Field::default();
        f.adopt();
        let b = f.encode().unwrap();
        for at in [0, 4, 5, 6, 7, 8, 24, 255] {
            let mut bad = b;
            bad[at] ^= 128;
            assert!(Field::decode(&bad).is_err());
        }
        let mut bad = b;
        bad[16..24].fill(0);
        assert!(Field::decode(&bad).is_err());
        assert!(Field::decode(&b[..255]).is_err());
    }
}
