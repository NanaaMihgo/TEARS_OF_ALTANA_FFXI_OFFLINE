//! Source-only independent PUP testimony witness. Authority supplies genuinely
//! new encounter/award transitions; queries and record decoding grant nothing.
use crate::{
    enemies::Reference,
    health::Health,
    jobs::{Career, Job},
    pets::Target,
    practice::{Outcome, Round},
    puppetmaster_feedback::{Field as Feedback, Key},
    puppetmaster_rewards::Book,
    puppetmaster_toolkit::Field as Toolkit,
    puppetmaster_trial::{
        self as trial,
        acquisition::{Proof, Stage},
    },
};
pub const SOURCE: &str = include_str!("../content/campaign/puppetmaster_trial_source.txt");
pub const RECORD_SIZE: usize = 512;
pub const SOURCE_SCENE: u64 = 0x274d398973d8dfb2;
pub const SOURCE_AREA: u16 = trial::acquisition::SOURCE_AREA;
pub const SOURCE_ACTOR: u32 = trial::acquisition::SOURCE_ACTOR;
pub const STATION_SCENE: u64 = 0x6ed946f79fedf682;
pub const STATION_AREA: u16 = trial::acquisition::STATION_AREA;
pub const STATION_ACTOR: u32 = trial::acquisition::STATION_ACTOR;
pub const MIN_LEVEL: u8 = 66;
pub const MAX_LEVEL: u8 = 75;
const SOURCE_REFERENCE_ID: u32 = 96;
const SOURCE_REFERENCE_REVISION: u32 = 2;
const MAGIC: &[u8; 4] = b"PPW1";
const REVISION: u8 = 1;
const CONTRACT_MARKER:&str="contract command189 action1-Adopt action2-AcceptProof action3-ClaimProof PPW1/fixed512 source-only/noarena freshPFDepoch actualActive-to-Won";
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Phase {
    #[default]
    Idle = 0,
    Captured = 1,
    Witnessed = 2,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Action {
    Adopt = 1,
    AcceptProof = 2,
    ClaimProof = 3,
}
impl Action {
    pub fn decode(tag: u8) -> Result<Self, String> {
        match tag {
            1 => Ok(Self::Adopt),
            2 => Ok(Self::AcceptProof),
            3 => Ok(Self::ClaimProof),
            _ => Err("Unknown PUP source action".into()),
        }
    }
}
fn source_reference() -> Result<Reference, String> {
    let reference = crate::enemies::builtin()?.actor(SOURCE_ACTOR)?.reference;
    if reference.id != SOURCE_REFERENCE_ID || reference.revision != SOURCE_REFERENCE_REVISION {
        return Err("PUP source native association differs".into());
    }
    Ok(reference)
}
pub fn identity() -> u64 {
    let mut b = SOURCE.as_bytes().to_vec();
    b.extend(b"PPW1:rev1:512:header64:phase6:next16:last24:accepted32:lastResolvedCycle36:zero40..64:origin64:cycle64:area68:level70:scene72:population80:actor88:ref92:serial112:epoch120:capture128:resolution136:maxHP144:tail146zero:strict-source-only");
    b.extend((RECORD_SIZE as u64).to_le_bytes());
    b.extend(SOURCE_SCENE.to_le_bytes());
    b.extend(SOURCE_AREA.to_le_bytes());
    b.extend(SOURCE_ACTOR.to_le_bytes());
    b.extend(STATION_SCENE.to_le_bytes());
    b.extend(STATION_AREA.to_le_bytes());
    b.extend(STATION_ACTOR.to_le_bytes());
    b.extend([
        REVISION,
        MIN_LEVEL,
        MAX_LEVEL,
        Phase::Idle as u8,
        Phase::Captured as u8,
        Phase::Witnessed as u8,
        Action::Adopt as u8,
        Action::AcceptProof as u8,
        Action::ClaimProof as u8,
    ]);
    b.extend(
        source_reference()
            .expect("checked PUP native source")
            .encode(),
    );
    crate::area::fingerprint(&b)
}
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.starts_with("FFXI_PUPPETMASTER_TRIAL_SOURCE 1\n")
        || !SOURCE.lines().any(|line| line == CONTRACT_MARKER)
    {
        return Err("Unknown independent PUP source policy".into());
    }
    if !SOURCE.lines().any(|line|line==format!("station {STATION_AREA} {STATION_SCENE:#018x} {STATION_ACTOR:#010x} Endracion actual-interactable quiet-living-range-sight"))
        || !SOURCE.lines().any(|line|line==format!("source {SOURCE_AREA} {SOURCE_SCENE:#018x} {SOURCE_ACTOR:#010x} Demon_Knight actual-owned-hostile normal-native-enemy-reference")) {
        return Err("PUP source/station policy differs from compiled binding".into());
    }
    source_reference()?;
    Field::default().validate()
}
/// Catalog capability only: exact scene/actor metadata does not establish
/// native geometry, source provenance, placement or playable trial admission.
pub fn available_in(areas: &[crate::area::Definition]) -> Result<bool, String> {
    validate_definition()?;
    let mut complete = true;
    for (ordinal, scene, actor_id, name, role) in [
        (
            STATION_AREA,
            STATION_SCENE,
            STATION_ACTOR,
            "Endracion",
            crate::area::Role::Interactable,
        ),
        (
            SOURCE_AREA,
            SOURCE_SCENE,
            SOURCE_ACTOR,
            "Demon Knight",
            crate::area::Role::Hostile,
        ),
    ] {
        if crate::landscapes::VERIFIED
            .iter()
            .filter(|row| row.area == ordinal && row.scene == scene)
            .count()
            != 1
        {
            return Err("PUP source capability lacks its unique verified landscape binding".into());
        }
        let mut candidates = areas.iter().filter(|area| {
            let binding = area.binding();
            binding.area_ordinal == ordinal
                || binding.scene == scene
                || area.actor(actor_id).is_some()
        });
        let Some(area) = candidates.next() else {
            complete = false;
            continue;
        };
        if candidates.next().is_some() {
            return Err("Ambiguous PUP source/station catalog population".into());
        }
        if area.binding().area_ordinal != ordinal || area.binding().scene != scene {
            return Err("PUP source/station catalog scene identity differs".into());
        }
        match area.actor(actor_id) {
            None => complete = false,
            Some(actor) if actor.name == name && actor.role == role => {}
            Some(_) => return Err("PUP source/station catalog actor identity differs".into()),
        }
    }
    Ok(complete)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Origin {
    pub cycle: u32,
    pub area: u16,
    pub level: u8,
    pub scene: u64,
    pub population: u64,
    pub actor: u32,
    pub reference: Reference,
    pub serial: u64,
    pub epoch: u64,
    pub capture_tick: u64,
    pub resolution_tick: u64,
    pub max_hp: u16,
}
impl Origin {
    pub fn key(self) -> Key {
        Key {
            target: Target::Enemy(self.actor),
            epoch: self.epoch,
        }
    }
    fn validate(self) -> Result<(), String> {
        if self.cycle == 0
            || self.area != SOURCE_AREA
            || self.scene != SOURCE_SCENE
            || self.population == 0
            || self.actor != SOURCE_ACTOR
            || !(MIN_LEVEL..=MAX_LEVEL).contains(&self.level)
            || self.serial == 0
            || self.epoch == 0
            || self.reference != source_reference()?
            || self.max_hp == 0
            || self.max_hp != crate::enemies::builtin()?.resolve(self.reference)?.hp
        {
            return Err("PUP witness source provenance differs".into());
        }
        self.key().validate()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capture {
    pub cycle: u32,
    pub area: u16,
    pub level: u8,
    pub scene: u64,
    pub population: u64,
    pub actor: u32,
    pub reference: Reference,
    pub fresh_key: Key,
    pub tick: u64,
    pub max_hp: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Victory {
    pub serial: u64,
    pub cycle: u32,
    pub scene: u64,
    pub population: u64,
    pub actor: u32,
    pub reference: Reference,
    pub key: Key,
    pub tick: u64,
    pub max_hp: u16,
    pub previous_active: bool,
    pub now_won: bool,
    pub enemy_hp: u16,
    pub player_alive: bool,
    pub current_main_pup: bool,
    pub current_level: u8,
}
/// All fields are authoritative current facts, shared by core and host adapters.
/// Witnessed provenance is deliberately independent of the current area/round.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    pub trial: &'a trial::Field,
    pub career: Career,
    pub rewards: &'a Book,
    pub toolkit: &'a Toolkit,
    pub feedback: &'a Feedback,
    pub scene: u64,
    pub population: u64,
    pub source_round: Option<Round>,
    pub tick: u64,
    pub health: Health,
    pub source_available: bool,
    pub circuit_active: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    enabled: bool,
    phase: Phase,
    next_serial: u64,
    last_resolved: u64,
    accepted_cycle: u32,
    last_resolved_cycle: u32,
    origin: Option<Origin>,
}
pub type Record = Field;
impl Field {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn adopted(self) -> bool {
        self.enabled
    }
    pub fn phase(self) -> Phase {
        self.phase
    }
    pub fn next_serial(self) -> u64 {
        self.next_serial
    }
    pub fn last_resolved(self) -> u64 {
        self.last_resolved
    }
    pub fn accepted_cycle(self) -> u32 {
        self.accepted_cycle
    }
    pub fn last_resolved_cycle(self) -> u32 {
        self.last_resolved_cycle
    }
    pub fn origin(self) -> Option<Origin> {
        self.origin
    }
    pub fn adopt(&mut self) -> bool {
        if self.used() {
            return false;
        }
        self.enabled = true;
        self.next_serial = 1;
        true
    }
    /// Call only after the staged PPQ accept transaction actually advances its
    /// cycle. Counters survive renewed acceptance and discarded issued items.
    pub fn new_accept(&mut self, proof: Proof) -> Result<(), String> {
        self.validate()?;
        proof.validate()?;
        if !self.enabled || proof.stage() != Stage::Accepted {
            return Err("PUP source acceptance lacks adopted accepted proof".into());
        }
        if proof.cycle() <= self.accepted_cycle {
            return Err("PUP source origin cannot be cleared by the same/older cycle".into());
        }
        self.accepted_cycle = proof.cycle();
        self.phase = Phase::Idle;
        self.origin = None;
        Ok(())
    }
    /// The supplied key must have been freshly allocated at actual NEW Round
    /// admission. The primitive cannot turn a queried old Round into that event.
    pub fn capture(&mut self, proof: Proof, input: Capture) -> Result<Option<Origin>, String> {
        self.validate()?;
        proof.validate()?;
        if !self.enabled
            || proof.stage() != Stage::Accepted
            || proof.cycle() != input.cycle
            || proof.cycle() != self.accepted_cycle
            || self.accepted_cycle <= self.last_resolved_cycle
            || self.phase == Phase::Witnessed
        {
            return Ok(None);
        }
        let origin = Origin {
            cycle: input.cycle,
            area: input.area,
            level: input.level,
            scene: input.scene,
            population: input.population,
            actor: input.actor,
            reference: input.reference,
            serial: self.next_serial,
            epoch: input.fresh_key.epoch,
            capture_tick: input.tick,
            resolution_tick: 0,
            max_hp: input.max_hp,
        };
        origin.validate()?;
        if input.fresh_key != origin.key() {
            return Err("PUP witness fresh key targets another actor".into());
        }
        if self.phase == Phase::Captured {
            if self.origin.is_some_and(|o| {
                o.cycle == origin.cycle
                    && o.scene == origin.scene
                    && o.population == origin.population
                    && o.key() == origin.key()
            }) {
                return Ok(None);
            }
            return Err("Retire the previous PUP witness encounter before a new capture".into());
        }
        let next = self
            .next_serial
            .checked_add(1)
            .ok_or("PUP source witness serial exhausted")?;
        let mut candidate = *self;
        candidate.phase = Phase::Captured;
        candidate.origin = Some(origin);
        candidate.next_serial = next;
        candidate.validate()?;
        *self = candidate;
        Ok(Some(origin))
    }
    /// Only the trusted actual Active-to-Won callback may call this. A dead
    /// target's PFD key need not still be allocated. No callback is synthesized
    /// from saved/query state or from a source-only command.
    pub fn resolve(&mut self, proof: &mut Proof, event: Victory) -> Result<bool, String> {
        self.validate()?;
        proof.validate()?;
        let Some(o) = self.origin.filter(|_| self.phase == Phase::Captured) else {
            return Ok(false);
        };
        if proof.stage() != Stage::Accepted
            || proof.cycle() != o.cycle
            || event.cycle != o.cycle
            || event.serial != o.serial
            || event.serial <= self.last_resolved
            || event.scene != o.scene
            || event.population != o.population
            || event.actor != o.actor
            || event.reference != o.reference
            || event.key != o.key()
            || event.max_hp != o.max_hp
            || event.tick < o.capture_tick
            || !event.previous_active
            || !event.now_won
            || event.enemy_hp != 0
            || !event.player_alive
            || !event.current_main_pup
            || !(MIN_LEVEL..=MAX_LEVEL).contains(&event.current_level)
        {
            return Ok(false);
        }
        let mut next = *self;
        let mut earned = *proof;
        if !earned.record_victory(o.area, o.actor, o.cycle)? {
            return Ok(false);
        }
        let mut origin = o;
        origin.resolution_tick = event.tick;
        next.phase = Phase::Witnessed;
        next.origin = Some(origin);
        next.last_resolved = o.serial;
        next.last_resolved_cycle = next.accepted_cycle;
        next.validate()?;
        *self = next;
        *proof = earned;
        Ok(true)
    }
    /// Cancellation names the actual retiring lifetime. A late old retirement
    /// cannot cancel a new capture; witnessed provenance never clears here.
    pub fn cancel_capture(&mut self, serial: u64, epoch: u64) -> bool {
        if self.phase != Phase::Captured
            || !self
                .origin
                .is_some_and(|o| o.serial == serial && o.epoch == epoch)
        {
            return false;
        }
        self.phase = Phase::Idle;
        self.origin = None;
        true
    }
    pub fn validate(self) -> Result<(), String> {
        if !self.enabled {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Unadopted PUP witness contains state".into())
            };
        }
        if self.next_serial == 0
            || self.last_resolved >= self.next_serial
            || self.last_resolved_cycle > self.accepted_cycle
            || (self.last_resolved == 0) != (self.last_resolved_cycle == 0)
            || (self.accepted_cycle == 0 && (self.next_serial != 1 || self.last_resolved != 0))
        {
            return Err("PUP witness serial bounds differ".into());
        }
        match (self.phase, self.origin) {
            (Phase::Idle, None)
                if self.accepted_cycle == 0 || self.accepted_cycle > self.last_resolved_cycle =>
            {
                Ok(())
            }
            (Phase::Captured, Some(o)) => {
                o.validate()?;
                if o.serial.checked_add(1) != Some(self.next_serial)
                    || o.serial <= self.last_resolved
                    || o.resolution_tick != 0
                    || o.cycle != self.accepted_cycle
                    || self.accepted_cycle <= self.last_resolved_cycle
                {
                    return Err("PUP captured witness counters/ticks differ".into());
                }
                Ok(())
            }
            (Phase::Witnessed, Some(o)) => {
                o.validate()?;
                if o.serial.checked_add(1) != Some(self.next_serial)
                    || o.serial != self.last_resolved
                    || o.resolution_tick < o.capture_tick
                    || o.cycle != self.accepted_cycle
                    || self.accepted_cycle != self.last_resolved_cycle
                {
                    return Err("PUP resolved witness counters/ticks differ".into());
                }
                Ok(())
            }
            _ => Err("PUP witness phase/origin differs".into()),
        }
    }
    pub fn validate_context(self, c: Context<'_>) -> Result<(), String> {
        self.validate()?;
        if !self.used() && !c.trial.used() {
            return Ok(());
        }
        if !self.enabled {
            return Err("PUP proof requires adopted source witness".into());
        }
        c.trial.validate()?;
        c.rewards.validate()?;
        c.toolkit.validate()?;
        if !c.source_available
            || !c.toolkit.adopted()
            || !c.rewards.three_artifact_quests_complete()
            || !crate::campaign::nation_play(c.career.campaign())
            || !matches!(
                crate::job_content::rules_for(c.career)?.level_cap(),
                70..=99
            )
        {
            return Err("PUP source witness prerequisites/content differ".into());
        }
        if c.trial.progress.phase() != trial::progress::Phase::Idle
            || c.trial.progress.inside()
            || c.trial.progress.completed()
            || c.trial.progress.attempts() != 0
            || c.trial.last_admitted_cycle() != 0
            || c.trial.boss.used()
            || c.trial.proof.stage() == Stage::Spent
        {
            return Err("Source-only PUP save cannot contain arena progress".into());
        }
        match (self.phase, c.trial.proof.stage()) {
            (Phase::Idle, Stage::Idle)
                if self.next_serial == 1
                    && self.last_resolved == 0
                    && self.accepted_cycle == 0
                    && self.last_resolved_cycle == 0 => {}
            (Phase::Idle, Stage::Accepted)
                if c.trial.proof.cycle() == self.accepted_cycle
                    && self.accepted_cycle > self.last_resolved_cycle => {}
            (Phase::Captured, Stage::Accepted) => {
                let o = self.origin.unwrap();
                let r = c.source_round.ok_or("Captured PUP source round missing")?;
                c.feedback.validate()?;
                if c.health.hp == 0
                    || c.career.main() != Some(Job::Puppetmaster)
                    || !(MIN_LEVEL..=crate::post75::MAX_LEVEL)
                        .contains(&crate::melee_skills::career_level(c.career))
                    || c.circuit_active
                    || c.scene != o.scene
                    || c.population != o.population
                    || o.cycle != c.trial.proof.cycle()
                    || o.capture_tick > c.tick
                    || r.opponent.npc_id() != o.actor
                    || !r.active()
                    || r.outcome != Outcome::Active
                    || r.enemy_hp == 0
                    || r.enemy_hp > o.max_hp
                    || r.max_hp() != o.max_hp
                    || r.enemy_reference() != Some(o.reference)
                    || !c.feedback.adopted()
                    || c.feedback.scene != o.scene
                    || c.feedback.population != o.population
                    || c.feedback.find(o.key()).is_none()
                {
                    return Err(
                        "Captured PUP witness differs from actual active source lifetime".into(),
                    );
                }
            }
            (Phase::Witnessed, Stage::Ready | Stage::Issued) => {
                let o = self.origin.unwrap();
                if o.cycle != c.trial.proof.cycle() || o.resolution_tick > c.tick {
                    return Err("Witnessed PUP proof cycle/clock differs".into());
                }
            }
            _ => return Err("PUP proof stage lacks its matching source witness".into()),
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return Ok(b);
        }
        b[..4].copy_from_slice(MAGIC);
        b[4] = REVISION;
        b[5] = 1;
        b[6] = self.phase as u8;
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16..24].copy_from_slice(&self.next_serial.to_le_bytes());
        b[24..32].copy_from_slice(&self.last_resolved.to_le_bytes());
        b[32..36].copy_from_slice(&self.accepted_cycle.to_le_bytes());
        b[36..40].copy_from_slice(&self.last_resolved_cycle.to_le_bytes());
        if let Some(o) = self.origin {
            b[64..68].copy_from_slice(&o.cycle.to_le_bytes());
            b[68..70].copy_from_slice(&o.area.to_le_bytes());
            b[70] = o.level;
            b[72..80].copy_from_slice(&o.scene.to_le_bytes());
            b[80..88].copy_from_slice(&o.population.to_le_bytes());
            b[88..92].copy_from_slice(&o.actor.to_le_bytes());
            b[92..108].copy_from_slice(&o.reference.encode());
            b[112..120].copy_from_slice(&o.serial.to_le_bytes());
            b[120..128].copy_from_slice(&o.epoch.to_le_bytes());
            b[128..136].copy_from_slice(&o.capture_tick.to_le_bytes());
            b[136..144].copy_from_slice(&o.resolution_tick.to_le_bytes());
            b[144..146].copy_from_slice(&o.max_hp.to_le_bytes());
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("PUP witness extent differs".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        validate_definition()?;
        if &b[..4] != MAGIC || b[4] != REVISION || b[5] != 1 || b[8..16] != identity().to_le_bytes()
        {
            return Err("PUP witness revision/policy/adoption differs".into());
        }
        let u16at = |i| u16::from_le_bytes(b[i..i + 2].try_into().unwrap());
        let u32at = |i| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        let u64at = |i| u64::from_le_bytes(b[i..i + 8].try_into().unwrap());
        let phase = match b[6] {
            0 => Phase::Idle,
            1 => Phase::Captured,
            2 => Phase::Witnessed,
            _ => return Err("Unknown PUP witness phase".into()),
        };
        let origin = if phase == Phase::Idle {
            None
        } else {
            Some(Origin {
                cycle: u32at(64),
                area: u16at(68),
                level: b[70],
                scene: u64at(72),
                population: u64at(80),
                actor: u32at(88),
                reference: Reference::decode(&b[92..108])?
                    .ok_or("PUP witness reference missing")?,
                serial: u64at(112),
                epoch: u64at(120),
                capture_tick: u64at(128),
                resolution_tick: u64at(136),
                max_hp: u16at(144),
            })
        };
        let f = Self {
            enabled: true,
            phase,
            next_serial: u64at(16),
            last_resolved: u64at(24),
            accepted_cycle: u32at(32),
            last_resolved_cycle: u32at(36),
            origin,
        };
        f.validate()?;
        if f.encode()?.as_slice() != b {
            return Err("Noncanonical PUP witness reserved/origin bytes".into());
        }
        Ok(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        artifact_chains::Piece,
        campaign::Campaign,
        inventory::{Bag, Item},
        practice::Opponent,
        puppetmaster_rewards::Component,
        storage::Storage,
    };
    // Pure domain fixtures exercise transitions/codec, not actual host awards.
    struct Fixture {
        career: Career,
        rewards: Book,
        toolkit: Toolkit,
        feedback: Feedback,
        trial: trial::Field,
        witness: Field,
        round: Round,
        tick: u64,
    }
    impl Fixture {
        fn new() -> Self {
            let mut career =
                Career::start_campaign_encounters(Job::Puppetmaster, Campaign::SanDoria).unwrap();
            career.unlock_first_limit_break().unwrap();
            career.unlock_mountains().unwrap();
            career.unlock_crests().unwrap();
            career.unlock_clouds().unwrap();
            career
                .award(
                    crate::campaign::progression()
                        .unwrap()
                        .threshold(66)
                        .unwrap(),
                    crate::job_content::rules_for(career).unwrap(),
                )
                .unwrap();
            let mut rewards = Book::default();
            rewards.acquire_component(Component::Starter).unwrap();
            for (i, piece) in [Piece::Weapon, Piece::Legs, Piece::Head]
                .into_iter()
                .enumerate()
            {
                let step = crate::puppetmaster_gear::step(piece);
                assert!(rewards.start_quest(piece, 10 + i as u64 * 2).unwrap());
                assert!(rewards
                    .record_victory(step.area, step.actor, 11 + i as u64 * 2)
                    .unwrap());
                assert!(rewards.claim(piece).unwrap());
            }
            let mut toolkit = Toolkit::default();
            assert!(toolkit.adopt());
            let mut feedback = Feedback::default();
            assert!(feedback.adopt());
            feedback.scene = SOURCE_SCENE;
            feedback.population = 9;
            feedback.allocate(Target::Enemy(SOURCE_ACTOR)).unwrap();
            let mut trial = trial::Field::default();
            assert!(trial
                .accept_proof(career, true, Bag::default(), Storage::default())
                .unwrap());
            let mut witness = Field::default();
            assert!(witness.adopt());
            witness.new_accept(trial.proof).unwrap();
            let round = Round::for_career(Opponent::Area(SOURCE_ACTOR), 100, career).unwrap();
            Self {
                career,
                rewards,
                toolkit,
                feedback,
                trial,
                witness,
                round,
                tick: 0,
            }
        }
        fn context(&self) -> Context<'_> {
            Context {
                trial: &self.trial,
                career: self.career,
                rewards: &self.rewards,
                toolkit: &self.toolkit,
                feedback: &self.feedback,
                scene: SOURCE_SCENE,
                population: 9,
                source_round: Some(self.round),
                tick: self.tick,
                health: Health::default(),
                source_available: true,
                circuit_active: false,
            }
        }
        fn input(&self) -> Capture {
            Capture {
                cycle: self.trial.proof.cycle(),
                area: SOURCE_AREA,
                level: 66,
                scene: SOURCE_SCENE,
                population: 9,
                actor: SOURCE_ACTOR,
                reference: source_reference().unwrap(),
                fresh_key: self.feedback.key(Target::Enemy(SOURCE_ACTOR)).unwrap(),
                tick: self.tick,
                max_hp: self.round.max_hp(),
            }
        }
        fn capture(&mut self) -> Origin {
            self.witness
                .capture(self.trial.proof, self.input())
                .unwrap()
                .unwrap()
        }
        fn victory(&self) -> Victory {
            let o = self.witness.origin().unwrap();
            Victory {
                serial: o.serial,
                cycle: o.cycle,
                scene: o.scene,
                population: o.population,
                actor: o.actor,
                reference: o.reference,
                key: o.key(),
                tick: self.tick,
                max_hp: o.max_hp,
                previous_active: true,
                now_won: true,
                enemy_hp: 0,
                player_alive: true,
                current_main_pup: true,
                current_level: 66,
            }
        }
        fn resolve(&mut self) {
            let v = self.victory();
            assert!(self.witness.resolve(&mut self.trial.proof, v).unwrap());
        }
    }
    #[test]
    fn puppetmaster_witness_catalog_availability_requires_unique_exact_metadata() {
        use crate::area::{Actor, Binding, Definition, Role};
        fn population(area: u16, scene: u64, id: u32, name: &str, role: Role) -> Definition {
            Definition::new(
                Binding {
                    scene,
                    area_ordinal: area,
                    entity_slot: 1,
                    entity_source: 2,
                    area_source: 3,
                },
                vec![Actor {
                    id,
                    source_row: 1,
                    name: name.into(),
                    home: glam::Vec3::ZERO,
                    radius: 0.3,
                    height: 1.8,
                    role,
                }],
            )
            .unwrap()
        }
        let station = population(
            STATION_AREA,
            STATION_SCENE,
            STATION_ACTOR,
            "Endracion",
            Role::Interactable,
        );
        let source = population(
            SOURCE_AREA,
            SOURCE_SCENE,
            SOURCE_ACTOR,
            "Demon Knight",
            Role::Hostile,
        );
        assert!(!available_in(&[]).unwrap());
        assert!(!available_in(std::slice::from_ref(&station)).unwrap());
        assert!(!available_in(std::slice::from_ref(&source)).unwrap());
        assert!(available_in(&[station.clone(), source.clone()]).unwrap());
        let partial = population(
            SOURCE_AREA,
            SOURCE_SCENE,
            SOURCE_ACTOR + 1,
            "Other actor",
            Role::Hostile,
        );
        assert!(!available_in(&[station.clone(), partial]).unwrap());
        for malformed in [
            population(
                SOURCE_AREA,
                SOURCE_SCENE,
                SOURCE_ACTOR,
                "Demon Knight",
                Role::Interactable,
            ),
            population(
                SOURCE_AREA,
                SOURCE_SCENE,
                SOURCE_ACTOR,
                "Wrong actor",
                Role::Hostile,
            ),
            population(
                SOURCE_AREA,
                SOURCE_SCENE + 1,
                SOURCE_ACTOR,
                "Demon Knight",
                Role::Hostile,
            ),
            population(
                SOURCE_AREA + 1,
                SOURCE_SCENE,
                SOURCE_ACTOR,
                "Demon Knight",
                Role::Hostile,
            ),
        ] {
            assert!(available_in(&[station.clone(), malformed]).is_err());
        }
        assert!(available_in(&[station.clone(), source.clone(), source.clone()]).is_err());
        assert!(available_in(&[station.clone(), station, source.clone()]).is_err());
        // Missing station must not conceal an ambiguous source catalog.
        assert!(available_in(&[source.clone(), source]).is_err());
    }
    #[test]
    fn puppetmaster_witness_default_and_adoption_are_canonical_and_grant_nothing() {
        validate_definition().unwrap();
        assert_eq!(Field::default().encode().unwrap(), [0; RECORD_SIZE]);
        assert_eq!(Field::decode(&[0; RECORD_SIZE]).unwrap(), Field::default());
        let mut f = Field::default();
        let q = trial::Field::default();
        assert!(f.adopt());
        assert!(!f.adopt());
        assert_eq!(
            (
                f.phase(),
                f.next_serial(),
                f.last_resolved(),
                f.accepted_cycle(),
                f.last_resolved_cycle()
            ),
            (Phase::Idle, 1, 0, 0, 0)
        );
        assert_eq!(q, trial::Field::default());
        assert_eq!(Field::decode(&f.encode().unwrap()).unwrap(), f);
        for tag in [0, 4, 189, 255] {
            assert!(Action::decode(tag).is_err());
        }
        assert_eq!(Action::decode(3).unwrap(), Action::ClaimProof);
    }
    #[test]
    fn puppetmaster_witness_same_tick_zero_award_is_atomic_and_once() {
        let mut x = Fixture::new();
        let o = x.capture();
        assert_eq!(o.capture_tick, 0);
        x.witness.validate_context(x.context()).unwrap();
        let captured = x.witness;
        let proof = x.trial.proof;
        let good = x.victory();
        let wrong = [
            Victory {
                serial: good.serial + 1,
                ..good
            },
            Victory {
                cycle: good.cycle + 1,
                ..good
            },
            Victory {
                key: Key {
                    epoch: good.key.epoch + 1,
                    ..good.key
                },
                ..good
            },
            Victory {
                population: 10,
                ..good
            },
            Victory {
                max_hp: good.max_hp + 1,
                ..good
            },
            Victory {
                previous_active: false,
                ..good
            },
            Victory {
                now_won: false,
                ..good
            },
            Victory {
                enemy_hp: 1,
                ..good
            },
            Victory {
                player_alive: false,
                ..good
            },
            Victory {
                current_main_pup: false,
                ..good
            },
            Victory {
                current_level: 65,
                ..good
            },
        ];
        for v in wrong {
            assert!(!x.witness.resolve(&mut x.trial.proof, v).unwrap());
            assert_eq!((x.witness, x.trial.proof), (captured, proof));
        }
        x.resolve();
        assert_eq!(x.trial.proof.stage(), Stage::Ready);
        assert_eq!(
            (
                x.witness.last_resolved(),
                x.witness.accepted_cycle(),
                x.witness.last_resolved_cycle()
            ),
            (1, 1, 1)
        );
        assert_eq!(x.witness.origin().unwrap().resolution_tick, 0);
        let ready = (x.witness, x.trial.proof);
        assert!(!x.witness.resolve(&mut x.trial.proof, good).unwrap());
        assert_eq!((x.witness, x.trial.proof), ready);
        assert!(!x.witness.cancel_capture(o.serial, o.epoch));
        assert_eq!(
            Field::decode(&x.witness.encode().unwrap()).unwrap(),
            x.witness
        );
    }
    #[test]
    fn puppetmaster_witness_cancelled_and_replaced_lifetimes_cannot_credit() {
        let mut x = Fixture::new();
        let old = x.capture();
        let late = x.victory();
        assert!(!x.witness.cancel_capture(old.serial, old.epoch + 1));
        assert!(x.witness.cancel_capture(old.serial, old.epoch));
        assert_eq!(x.witness.next_serial(), 2);
        assert!(x.witness.new_accept(x.trial.proof).is_err());
        assert!(x.feedback.remove(old.key()));
        let key = x.feedback.allocate(Target::Enemy(SOURCE_ACTOR)).unwrap();
        assert!(key.epoch > old.epoch);
        let now = x.capture();
        assert_eq!(now.serial, 2);
        assert_eq!(x.witness.capture(x.trial.proof, x.input()).unwrap(), None);
        assert_eq!(x.witness.next_serial(), 3);
        assert!(!x.witness.resolve(&mut x.trial.proof, late).unwrap());
        x.resolve();
        assert_eq!(x.witness.last_resolved(), 2);
    }
    #[test]
    fn puppetmaster_witness_new_accept_keeps_counter_and_cycle_lineage() {
        let mut x = Fixture::new();
        x.capture();
        x.resolve();
        let mut bag = Bag::default();
        assert!(x.trial.proof.claim(&mut bag, Storage::default()).unwrap());
        assert_eq!(bag.count(Item::PuppetmasterTestimony), 1);
        assert!(bag.remove(Item::PuppetmasterTestimony, 1));
        assert!(x
            .trial
            .accept_proof(x.career, true, bag, Storage::default())
            .unwrap());
        x.witness.new_accept(x.trial.proof).unwrap();
        assert_eq!(
            (
                x.witness.phase(),
                x.witness.origin(),
                x.witness.next_serial(),
                x.witness.last_resolved(),
                x.witness.accepted_cycle(),
                x.witness.last_resolved_cycle()
            ),
            (Phase::Idle, None, 2, 1, 2, 1)
        );
        x.witness.validate_context(x.context()).unwrap();
        let before = x.witness;
        assert!(x.witness.new_accept(x.trial.proof).is_err());
        assert_eq!(x.witness, before);
        let mut forged = x.witness;
        forged.accepted_cycle = 1;
        assert!(forged.validate().is_err());
        let mut raw = x.witness.encode().unwrap();
        raw[32..36].copy_from_slice(&1u32.to_le_bytes());
        assert!(Field::decode(&raw).is_err());
        raw = x.witness.encode().unwrap();
        raw[36..40].copy_from_slice(&2u32.to_le_bytes());
        assert!(Field::decode(&raw).is_err());
    }
    #[test]
    fn puppetmaster_witness_captured_continue_requires_actual_active_lifetime() {
        let mut x = Fixture::new();
        x.capture();
        x.witness.validate_context(x.context()).unwrap();
        let restored = Field::decode(&x.witness.encode().unwrap()).unwrap();
        restored.validate_context(x.context()).unwrap();
        let base = x.context();
        for bad in [
            Context { scene: 1, ..base },
            Context {
                population: 10,
                ..base
            },
            Context {
                health: Health {
                    hp: 0,
                    ..base.health
                },
                ..base
            },
            Context {
                circuit_active: true,
                ..base
            },
            Context {
                source_round: None,
                ..base
            },
            Context {
                source_available: false,
                ..base
            },
        ] {
            assert!(restored.validate_context(bad).is_err());
        }
        let mut won = x.round;
        won.outcome = Outcome::Won;
        won.enemy_hp = 0;
        assert!(restored
            .validate_context(Context {
                source_round: Some(won),
                ..base
            })
            .is_err());
        let mut feedback = x.feedback;
        assert!(feedback.remove(x.witness.origin().unwrap().key()));
        assert!(restored
            .validate_context(Context {
                feedback: &feedback,
                ..base
            })
            .is_err());
    }
    #[test]
    fn puppetmaster_witness_witnessed_provenance_survives_claim_travel_and_job_change() {
        let mut x = Fixture::new();
        x.capture();
        let key = x.witness.origin().unwrap().key();
        assert!(x.feedback.remove(key));
        x.resolve();
        let record = x.witness;
        let mut bag = Bag::default();
        assert!(x.trial.proof.claim(&mut bag, Storage::default()).unwrap());
        let feedback = Feedback::default();
        // Keep the earned cap/progression prerequisites; current main is no longer PUP.
        let rules = crate::job_content::rules_for(x.career).unwrap();
        let mut other = x.career;
        assert!(other
            .change_main(
                Job::Warrior,
                crate::jobs::ChangeContext {
                    at_job_change_location: true,
                    alive: true,
                    ..Default::default()
                },
                rules
            )
            .unwrap());
        assert_eq!(other.main(), Some(Job::Warrior));
        x.witness
            .validate_context(Context {
                career: other,
                scene: 1,
                population: 42,
                source_round: None,
                feedback: &feedback,
                health: Health {
                    hp: 0,
                    ..Health::default()
                },
                circuit_active: true,
                ..x.context()
            })
            .unwrap();
        assert_eq!(x.witness, record);
        assert_eq!(x.witness.origin().unwrap().key(), key);
        assert_eq!(bag.count(Item::PuppetmasterTestimony), 1);
    }
    #[test]
    fn puppetmaster_witness_codec_rejects_reserved_reference_and_lineage_forgery() {
        let mut x = Fixture::new();
        x.capture();
        let bytes = x.witness.encode().unwrap();
        for i in [0, 4, 5, 6, 7, 8, 40, 63, 71, 108, 111, 146, 511] {
            let mut bad = bytes;
            bad[i] ^= 1;
            assert!(Field::decode(&bad).is_err(), "offset {i}");
        }
        assert!(Field::decode(&bytes[..511]).is_err());
        for (offset, value) in [(64, 0u32), (88, 0x010a2007), (92, 1), (96, 1)] {
            let mut bad = bytes;
            bad[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            assert!(Field::decode(&bad).is_err(), "offset {offset}");
        }
        let mut bad = bytes;
        bad[120..128].fill(0);
        assert!(Field::decode(&bad).is_err());
        let mut bad = bytes;
        bad[144..146].copy_from_slice(&(x.round.max_hp() + 1).to_le_bytes());
        assert!(Field::decode(&bad).is_err());
        x.tick = 10;
        assert!(x
            .witness
            .validate_context(Context {
                tick: 0,
                ..x.context()
            })
            .is_ok());
        let mut future = x.witness;
        future.origin.as_mut().unwrap().capture_tick = 11;
        assert!(future.validate_context(x.context()).is_err());
    }
    #[test]
    fn puppetmaster_witness_capture_failure_and_serial_exhaustion_are_unchanged() {
        let mut x = Fixture::new();
        let before = x.witness;
        let mut wrong = x.input();
        wrong.fresh_key.target = Target::Enemy(0x010a2007);
        assert!(x.witness.capture(x.trial.proof, wrong).is_err());
        assert_eq!(x.witness, before);
        wrong = x.input();
        wrong.reference.revision = 1;
        assert!(x.witness.capture(x.trial.proof, wrong).is_err());
        assert_eq!(x.witness, before);
        x.witness.next_serial = u64::MAX;
        let full = x.witness;
        assert!(x.witness.capture(x.trial.proof, x.input()).is_err());
        assert_eq!(x.witness, full);
    }
    #[test]
    fn puppetmaster_witness_delayed_victory_requires_original_reference_and_forward_clock() {
        let mut x = Fixture::new();
        x.tick = 10;
        x.capture();
        let captured = (x.witness, x.trial.proof);
        let good = x.victory();
        let mut reference = good.reference;
        reference.revision = 1;
        for event in [
            Victory { tick: 9, ..good },
            Victory { reference, ..good },
            Victory {
                scene: good.scene + 1,
                ..good
            },
            Victory {
                actor: good.actor + 1,
                ..good
            },
            Victory {
                current_level: MAX_LEVEL + 1,
                ..good
            },
        ] {
            assert!(!x.witness.resolve(&mut x.trial.proof, event).unwrap());
            assert_eq!((x.witness, x.trial.proof), captured);
        }
        assert!(x
            .witness
            .validate_context(Context {
                tick: 9,
                ..x.context()
            })
            .is_err());
        x.tick = 11;
        x.resolve();
        assert_eq!(x.witness.origin().unwrap().resolution_tick, 11);
        assert!(x
            .witness
            .validate_context(Context {
                tick: 10,
                ..x.context()
            })
            .is_err());
        x.witness.validate_context(x.context()).unwrap();
    }
    #[test]
    fn puppetmaster_witness_context_requires_the_current_proof_pair() {
        let mut x = Fixture::new();
        // Neither a missing adopted witness nor an unrelated fresh adoption can
        // authenticate an already accepted proof after a restart.
        assert!(Field::default().validate_context(x.context()).is_err());
        let mut unrelated = Field::default();
        assert!(unrelated.adopt());
        assert!(unrelated.validate_context(x.context()).is_err());
        x.capture();
        x.resolve();
        let first_witness = x.witness;
        let mut bag = Bag::default();
        assert!(x.trial.proof.claim(&mut bag, Storage::default()).unwrap());
        assert!(bag.remove(Item::PuppetmasterTestimony, 1));
        assert!(x
            .trial
            .accept_proof(x.career, true, bag, Storage::default())
            .unwrap());
        // A valid old Witnessed envelope still cannot authenticate cycle two.
        assert!(first_witness.validate_context(x.context()).is_err());
        x.witness.new_accept(x.trial.proof).unwrap();
        x.witness.validate_context(x.context()).unwrap();
        assert_eq!(
            (x.witness.last_resolved(), x.witness.last_resolved_cycle()),
            (1, 1)
        );
    }
    #[test]
    fn puppetmaster_witness_source_context_never_admits_arena_or_spent_proof() {
        let mut x = Fixture::new();
        x.capture();
        x.resolve();
        let mut bag = Bag::default();
        assert!(x.trial.proof.claim(&mut bag, Storage::default()).unwrap());
        assert!(x.trial.invite(true).unwrap());
        assert!(x.witness.validate_context(x.context()).is_err());
        assert!(x.trial.proof.consume(&mut bag).unwrap());
        assert!(x.witness.validate_context(x.context()).is_err());
        let empty_trial = trial::Field::default();
        let empty_book = Book::default();
        let empty_kit = Toolkit::default();
        let empty_feedback = Feedback::default();
        Field::default()
            .validate_context(Context {
                trial: &empty_trial,
                rewards: &empty_book,
                toolkit: &empty_kit,
                feedback: &empty_feedback,
                source_available: false,
                ..x.context()
            })
            .unwrap();
    }
}
