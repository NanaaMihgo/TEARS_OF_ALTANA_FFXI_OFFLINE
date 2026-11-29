//! Independently owned ordinary native bodies. Scripted formation records,
//! player action ownership and actual rewards remain separate authorities.
//! This record lacks equipment and attribute context: its structural HP bound
//! is MAX_RESOURCE. Authority/Snapshot must additionally apply the exact full
//! checkpoint resource cap to every row and authenticate the shared player HP.
use crate::{
    area::fingerprint,
    area_combat::Population,
    enemies::Reference,
    jobs::Career,
    poison::Poison,
    practice::{Opponent, Outcome, Round},
};

pub const SOURCE: &str = include_str!("../content/campaign/ambient-combat.txt");
pub const MAX_OTHERS: usize = 7;
pub const RECORD_SIZE: usize = 624;
const HEADER_SIZE: usize = 64;
const ROW_SIZE: usize = 80;
const POLICY: [&str; 10] = [
    "FFXI_AMBIENT_COMBAT 1",
    "record FFXIAMBT revision1 header64 rows7x80 extent624 unused-allzero used-empty-retains-scene-population flags1 reservedzero",
    "row actual-Round32 enemy-Reference16 Wasp-Poison32 dense-native-actor-ID-order no-duplicate-body-or-player-clock",
    "requires adopted-ordinary-encounters physical-control-party-ability-content actual-access-range-LOS-home-population-return-lease-admission",
    "policy eight-ordinary-bodies-one-primary-seven-parked atomic-capacity-refusal no-truncation no-scripted-formation-forgery no-active-Group-with-ambient-rows",
    "policy switch-carry-one-player-recovery park-old-primary swap-exact-target-poison preserve-enemy-HP-windup-recovery no-extra-tick",
    "policy settled-Won-primary-promotes-lowest-ID-live-peer discard-old-source lease-release-promotes-without-forged-win no-load-reward",
    "policy shared-player-HP actual-defeat-or-withdrawal-stops-peers terminal-population-motion-rewards-before-retirement poison-relative-paid-once",
    "policy world-owned-used-binding exact-Continue departed-rows-clear-history-retained no-character-copy no-rearm-inheritance no-new-life-counter",
    "scope ordinary-ambient-foundation-only mixed-scripted-ambient-Horde-full-census-Lullaby-Elegy-native-Bard-AI-job-and-package-admission-unfinished",
];

pub fn identity() -> u64 {
    fingerprint(SOURCE.as_bytes())
}

pub fn validate_definition() -> Result<(), String> {
    if SOURCE.lines().ne(POLICY) {
        return Err("Unknown ambient combat policy".into());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Roster {
    used: bool,
    scene: u64,
    population: u64,
    others: [Option<Round>; MAX_OTHERS],
    poisons: [Poison; MAX_OTHERS],
}

fn native(round: Round) -> Result<u32, String> {
    round.validate_for_cap(crate::resources::MAX_RESOURCE)?;
    match (round.opponent, round.enemy_reference()) {
        (Opponent::Area(id), Some(_)) => Ok(id),
        _ => Err("Ambient body requires its actual native encounter definition".into()),
    }
}

fn parked(round: Round) -> Result<(), String> {
    native(round)?;
    let mut expected = round;
    expected.park_player();
    if expected != round {
        return Err("Ambient secondary owns player action state".into());
    }
    Ok(())
}

fn poison_target(poison: Poison, round: Round) -> Result<(), String> {
    if poison
        .effect()
        .is_some_and(|effect| !round.active() || effect.target != round.opponent)
    {
        return Err("Ambient poison belongs to a different or ended body".into());
    }
    // The private Poison representation already authenticates timer bounds;
    // the earned study and control-poison exclusion have their own validator.
    Poison::decode_with_area(&poison.encode(), true)?;
    Ok(())
}

impl Roster {
    pub fn used(self) -> bool {
        self.used
    }
    pub fn world(self) -> Option<(u64, u64)> {
        self.used.then_some((self.scene, self.population))
    }
    pub fn has_rounds(self) -> bool {
        self.others[0].is_some()
    }
    pub fn is_empty(self) -> bool {
        !self.has_rounds()
    }
    pub fn len(self) -> usize {
        self.others.iter().flatten().count()
    }
    pub fn rounds(self) -> [Option<Round>; MAX_OTHERS] {
        self.others
    }
    /// re757: the ambient encounters, for the session's HP scale.
    pub(crate) fn others_mut(&mut self) -> impl Iterator<Item = &mut Round> {
        self.others.iter_mut().flatten()
    }
    pub fn enemy(self, id: u32) -> Option<Round> {
        self.others
            .into_iter()
            .flatten()
            .find(|round| round.opponent.npc_id() == id)
    }

    pub fn body(self, slot: usize) -> Option<(Round, Poison)> {
        self.others
            .get(slot)
            .copied()
            .flatten()
            .map(|r| (r, self.poisons[slot]))
    }
    /// Explicit focus exchange removes this actual body from its legacy lane.
    pub fn take_body(&mut self, actor: u32) -> Option<(Round, Poison)> {
        let slot = self
            .others
            .iter()
            .position(|r| r.is_some_and(|r| r.opponent.npc_id() == actor))?;
        let body = (self.others[slot].unwrap(), self.poisons[slot]);
        self.retire(actor);
        Some(body)
    }
    pub fn store_body(&mut self, slot: usize, round: Round, poison: Poison) -> Result<(), String> {
        self.canonical()?;
        let (old, _) = self.body(slot).ok_or("Missing legacy ambient owner")?;
        if old.opponent != round.opponent
            || old.enemy_reference() != round.enemy_reference()
            || !old.active() && old.outcome != round.outcome
        {
            return Err("Ambient writeback changes its native life".into());
        }
        parked(round)?;
        poison_target(poison, round)?;
        self.others[slot] = Some(round);
        self.poisons[slot] = poison;
        Ok(())
    }

    fn canonical(self) -> Result<(), String> {
        if !self.used {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Noncanonical disabled ambient roster".into())
            };
        }
        if self.scene == 0 || self.population == 0 {
            return Err("Ambient history lacks its world binding".into());
        }
        let mut previous = 0;
        let mut empty = false;
        for (round, poison) in self.others.into_iter().zip(self.poisons) {
            let Some(round) = round else {
                empty = true;
                if poison != Poison::default() {
                    return Err("Empty ambient row contains poison".into());
                }
                continue;
            };
            let id = native(round)?;
            if empty || id <= previous {
                return Err("Ambient rows are not dense unique actor order".into());
            }
            parked(round)?;
            poison_target(poison, round)?;
            previous = id;
        }
        Ok(())
    }

    fn sort(&mut self) {
        // Poison travels with its actual body through changes of player owner.
        for i in 1..self.len() {
            let mut at = i;
            while at > 0
                && self.others[at - 1].unwrap().opponent.npc_id()
                    > self.others[at].unwrap().opponent.npc_id()
            {
                self.others.swap(at - 1, at);
                self.poisons.swap(at - 1, at);
                at -= 1;
            }
        }
    }

    pub fn insert(
        &mut self,
        mut round: Round,
        poison: Poison,
        world: (u64, u64),
    ) -> Result<bool, String> {
        self.canonical()?;
        let id = native(round)?;
        poison_target(poison, round)?;
        if world.0 == 0 || world.1 == 0 || self.used && world != (self.scene, self.population) {
            return Err("Ambient admission differs from retained world history".into());
        }
        if self.enemy(id).is_some() {
            return Ok(false);
        }
        let count = self.len();
        if count == MAX_OTHERS {
            return Err("Ambient combat capacity exhausted".into());
        }
        round.park_player();
        let mut next = *self;
        next.used = true;
        next.scene = world.0;
        next.population = world.1;
        next.others[count] = Some(round);
        next.poisons[count] = poison;
        next.sort();
        next.canonical()?;
        *self = next;
        Ok(true)
    }

    pub fn update_enemy(&mut self, round: Round) -> Result<(), String> {
        self.canonical()?;
        parked(round)?;
        let index = self
            .others
            .iter()
            .position(|old| old.is_some_and(|old| old.opponent == round.opponent))
            .ok_or("Ambient writeback has no actual owner")?;
        let old = self.others[index].unwrap();
        if old.enemy_reference() != round.enemy_reference()
            || !old.active() && old.outcome != round.outcome
        {
            return Err("Ambient writeback rebinds or rearms an existing life".into());
        }
        let mut next = *self;
        next.others[index] = Some(round);
        next.poisons[index].reconcile(Some(round));
        next.canonical()?;
        *self = next;
        Ok(())
    }

    pub fn retire(&mut self, id: u32) -> bool {
        let Some(index) = self
            .others
            .iter()
            .position(|r| r.is_some_and(|r| r.opponent.npc_id() == id))
        else {
            return false;
        };
        for at in index..MAX_OTHERS - 1 {
            self.others[at] = self.others[at + 1];
            self.poisons[at] = self.poisons[at + 1];
        }
        self.others[MAX_OTHERS - 1] = None;
        self.poisons[MAX_OTHERS - 1] = Poison::default();
        true
    }

    /// re774: a field spawn growth of its own world (the same scene, its
    /// population grown in place: every saved actor keeps its id, row and
    /// home) relabels the retained history and the parked bodies, never
    /// clearing or granting one. An unused roster stays unused.
    pub fn rebind_population(&mut self, scene: u64, before: u64, after: u64) -> Result<(), String> {
        if !self.used {
            return Ok(());
        }
        if after == 0 || self.scene != scene || self.population != before {
            return Err("Ambient rebinding needs its own predecessor population".into());
        }
        self.population = after;
        Ok(())
    }
    pub fn depart(&mut self) {
        self.others = [None; MAX_OTHERS];
        self.poisons = [Poison::default(); MAX_OTHERS];
    }

    pub fn switch(
        &mut self,
        primary: &mut Round,
        poison: &mut Poison,
        target: u32,
    ) -> Result<bool, String> {
        self.canonical()?;
        native(*primary)?;
        poison_target(*poison, *primary)?;
        if self.enemy(primary.opponent.npc_id()).is_some() {
            return Err("Ambient roster duplicates the actual primary".into());
        }
        if !primary.active() || primary.player_swing.is_some() {
            return Ok(false);
        }
        let Some(index) = self
            .others
            .iter()
            .position(|r| r.is_some_and(|r| r.active() && r.opponent.npc_id() == target))
        else {
            return Ok(false);
        };
        let mut next = *self;
        let mut promoted = next.others[index].unwrap();
        promoted.carry_player_from(*primary);
        let mut previous = *primary;
        previous.park_player();
        let promoted_poison = next.poisons[index];
        next.others[index] = Some(previous);
        next.poisons[index] = *poison;
        next.sort();
        next.canonical()?;
        *self = next;
        *primary = promoted;
        *poison = promoted_poison;
        Ok(true)
    }

    fn promote(&mut self, primary: &mut Round, poison: &mut Poison) -> Result<bool, String> {
        self.canonical()?;
        native(*primary)?;
        if primary.player_swing.is_some() {
            return Ok(false);
        }
        if self.enemy(primary.opponent.npc_id()).is_some() {
            return Err("Ambient roster duplicates the departing primary".into());
        }
        let Some(index) = self
            .others
            .iter()
            .position(|r| r.is_some_and(|r| r.active()))
        else {
            return Ok(false);
        };
        let mut next = *self;
        let mut promoted = next.others[index].unwrap();
        promoted.carry_player_from(*primary);
        let promoted_poison = next.poisons[index];
        next.retire(promoted.opponent.npc_id());
        next.canonical()?;
        *self = next;
        *primary = promoted;
        *poison = promoted_poison;
        Ok(true)
    }

    /// Caller has consumed the old primary's actual victory, population and
    /// motion result. Its defeated body must not occupy a live peer slot.
    pub fn advance_target(
        &mut self,
        primary: &mut Round,
        poison: &mut Poison,
    ) -> Result<bool, String> {
        if primary.outcome != Outcome::Won {
            return Ok(false);
        }
        self.promote(primary, poison)
    }

    /// Called only after the actual lease adapter releases the primary body.
    /// No win, reward or new player recovery is manufactured for Charm.
    pub fn release_primary(
        &mut self,
        primary: &mut Round,
        poison: &mut Poison,
    ) -> Result<bool, String> {
        if !matches!(primary.outcome, Outcome::Active | Outcome::Stopped) {
            return Ok(false);
        }
        self.promote(primary, poison)
    }

    pub fn synchronize(
        &mut self,
        primary: Option<Round>,
        career: Career,
        hp: u16,
    ) -> Result<(), String> {
        self.canonical()?;
        if !self.used {
            return Ok(());
        }
        if hp > crate::resources::MAX_RESOURCE {
            return Err("Ambient shared HP exceeds the structural resource bound".into());
        }
        let mut next = *self;
        for (round, poison) in next.others.iter_mut().zip(next.poisons.iter_mut()) {
            let Some(round) = round else {
                continue;
            };
            if round.active() {
                round.sync_character(career, hp)?;
                if hp == 0 {
                    round.finish(Outcome::Lost);
                } else if primary.is_none() {
                    round.finish(Outcome::Stopped);
                } else if let Some(ended) =
                    primary.filter(|p| matches!(p.outcome, Outcome::Lost | Outcome::Stopped))
                {
                    // A Lost primary necessarily has zero shared HP. Reject a
                    // mismatched caller rather than persisting invalid outcomes.
                    if ended.outcome == Outcome::Lost {
                        return Err("Ambient defeat disagrees with shared HP".into());
                    }
                    round.finish(Outcome::Stopped);
                }
            }
            poison.reconcile(Some(*round));
        }
        next.canonical()?;
        *self = next;
        Ok(())
    }

    pub fn poison_ticks(&mut self) -> [Option<(Opponent, u16, Option<Round>)>; MAX_OTHERS] {
        let mut events = [None; MAX_OTHERS];
        for (i, event) in events.iter_mut().enumerate() {
            self.poisons[i].reconcile(self.others[i]);
            if let Some((opponent, damage)) = self.poisons[i].tick() {
                if let Some(round) = self.others[i].as_mut() {
                    if let Some(actual) = round.poison(damage) {
                        *event = Some((
                            opponent,
                            actual,
                            (round.outcome == Outcome::Won).then_some(*round),
                        ));
                    }
                }
            }
            self.poisons[i].reconcile(self.others[i]);
        }
        events
    }

    pub fn validate(
        self,
        primary: Option<Round>,
        career: Career,
        scene: u64,
        population_identity: u64,
        population: &Population,
    ) -> Result<(), String> {
        self.canonical()?;
        if !self.used {
            return Ok(());
        }
        if (self.scene, self.population) != (scene, population_identity)
            || !career.encounters_enabled()
        {
            return Err("Ambient history differs from actual world or encounter career".into());
        }
        career.validate(crate::job_content::rules_for(career)?)?;
        population.validate(population_identity, None)?;
        if self.has_rounds() && primary.is_none() {
            return Err("Ambient peers lack an actual primary".into());
        }
        for round in self.others.into_iter().flatten() {
            round.validate_for_cap(crate::resources::MAX_RESOURCE)?;
            round.validate_career(career)?;
            if primary.is_some_and(|p| {
                p.opponent == round.opponent
                    || round.active()
                        && (p.player_hp != round.player_hp
                            || matches!(p.outcome, Outcome::Lost | Outcome::Stopped))
            }) {
                return Err("Ambient peers duplicate or disagree with the primary".into());
            }
            population.validate(population_identity, Some(round))?;
        }
        Ok(())
    }

    pub fn validate_poison(
        self,
        study: crate::dagger_study::Study,
        controls: crate::control_magic::Field,
    ) -> Result<(), String> {
        self.canonical()?;
        for (round, poison) in self.others.into_iter().zip(self.poisons) {
            crate::control_magic::validate_poison(controls, poison)?;
            poison.validate_context(study, round)?;
        }
        Ok(())
    }

    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        validate_definition()?;
        self.canonical()?;
        let mut bytes = [0; RECORD_SIZE];
        if !self.used {
            return Ok(bytes);
        }
        bytes[..8].copy_from_slice(b"FFXIAMBT");
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        bytes[12..14].copy_from_slice(&(self.len() as u16).to_le_bytes());
        bytes[14..16].copy_from_slice(&1u16.to_le_bytes());
        bytes[16..24].copy_from_slice(&identity().to_le_bytes());
        bytes[24..32].copy_from_slice(&self.scene.to_le_bytes());
        bytes[32..40].copy_from_slice(&self.population.to_le_bytes());
        for ((round, poison), row) in self
            .others
            .into_iter()
            .zip(self.poisons)
            .zip(bytes[HEADER_SIZE..].as_chunks_mut::<ROW_SIZE>().0)
        {
            row[..32].copy_from_slice(&Round::encode_saved(round));
            if let Some(reference) = round.and_then(Round::enemy_reference) {
                row[32..48].copy_from_slice(&reference.encode());
            }
            row[48..].copy_from_slice(&poison.encode());
        }
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8], career: Career) -> Result<Self, String> {
        validate_definition()?;
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid ambient combat record extent".into());
        }
        if bytes == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        let count = usize::from(u16::from_le_bytes(bytes[12..14].try_into().unwrap()));
        if &bytes[..8] != b"FFXIAMBT"
            || bytes[8..12] != 1u32.to_le_bytes()
            || bytes[14..16] != 1u16.to_le_bytes()
            || count > MAX_OTHERS
            || u64::from_le_bytes(bytes[16..24].try_into().unwrap()) != identity()
            || bytes[40..HEADER_SIZE].iter().any(|b| *b != 0)
            || bytes[HEADER_SIZE + count * ROW_SIZE..]
                .iter()
                .any(|b| *b != 0)
        {
            return Err("Unknown or corrupt ambient combat record".into());
        }
        let mut result = Self {
            used: true,
            scene: u64::from_le_bytes(bytes[24..32].try_into().unwrap()),
            population: u64::from_le_bytes(bytes[32..40].try_into().unwrap()),
            ..Self::default()
        };
        if !career.encounters_enabled() {
            return Err("Ambient history requires an encounter career".into());
        }
        career.validate(crate::job_content::rules_for(career)?)?;
        for (i, row) in bytes[HEADER_SIZE..]
            .as_chunks::<ROW_SIZE>()
            .0
            .iter()
            .take(count)
            .enumerate()
        {
            let reference = Reference::decode(&row[32..48])?
                .ok_or("Ambient body lacks its actual definition")?;
            let round = Round::decode_saved_with_definition(
                &row[..32],
                crate::resources::MAX_RESOURCE,
                true,
                false,
                true,
                Some(reference),
            )?
            .ok_or("Empty ambient participant row")?;
            round.validate_career(career)?;
            result.others[i] = Some(round);
            result.poisons[i] = Poison::decode_with_area(&row[48..], true)?;
        }
        result.canonical()?;
        if result.encode()?.as_slice() != bytes {
            return Err("Noncanonical ambient combat encoding".into());
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        area::{Actor, Binding, Definition, Role},
        jobs::Job,
    };

    const IDS: [u32; 9] = [
        0x0106600d, 0x0106600e, 0x01066016, 0x0106605d, 0x010660ec, 0x010660ed, 0x010660ee,
        0x0106619b, 0x0106619c,
    ];
    fn context() -> (Career, Definition, Population) {
        let career =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        // All nine actual native bindings are from area102; their analytical
        // poses qualify pure record/engine behavior, not native geometry.
        let area = Definition::new_with_spawn(
            Binding {
                scene: 0xa102,
                area_ordinal: 102,
                entity_slot: 6822,
                entity_source: 91,
                area_source: 92,
            },
            IDS.into_iter()
                .enumerate()
                .map(|(i, id)| Actor {
                    id,
                    source_row: i as u32 + 1,
                    name: format!("Defined native {i}"),
                    home: glam::Vec3::new(i as f32 * 3., 0., 2.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                })
                .collect(),
            glam::Vec3::ZERO,
        )
        .unwrap();
        let population = Population::new(&area);
        (career, area, population)
    }
    fn round(career: Career, id: u32) -> Round {
        Round::for_career(
            Opponent::Area(id),
            crate::resources::caps(career).hp,
            career,
        )
        .unwrap()
    }
    fn poison(round: Round, elapsed: usize) -> Poison {
        let mut poison = Poison::default();
        poison.apply(round.opponent, 1000);
        for _ in 0..elapsed {
            assert!(poison.tick().is_none());
        }
        poison
    }

    #[test]
    fn ambient_structural_hp_envelope_defers_full_gear_cap_to_parent_context() {
        let (career, area, population) = context();
        let world = (area.binding().scene, area.identity());
        // A pure record cannot establish a character's earned equipment or
        // attribute bonus. Qualify only its structural envelope here; the
        // authority/Host tests must prove actual gear-derived caps and refuse
        // the same row when its complete checkpoint cap is too small.
        let structural_hp = crate::resources::MAX_RESOURCE;
        assert!(structural_hp > crate::resources::caps(career).hp);
        let mut primary = Round::for_career(Opponent::Area(IDS[0]), structural_hp, career).unwrap();
        let peer = Round::for_career(Opponent::Area(IDS[1]), structural_hp, career).unwrap();
        let mut roster = Roster::default();
        roster.insert(peer, Poison::default(), world).unwrap();
        roster
            .validate(Some(primary), career, world.0, world.1, &population)
            .unwrap();
        assert_eq!(
            Roster::decode(&roster.encode().unwrap(), career).unwrap(),
            roster
        );
        primary.sync_character(career, structural_hp - 1).unwrap();
        roster
            .synchronize(Some(primary), career, structural_hp - 1)
            .unwrap();
        assert_eq!(roster.enemy(IDS[1]).unwrap().player_hp, structural_hp - 1);
        roster
            .validate(Some(primary), career, world.0, world.1, &population)
            .unwrap();
        let before = roster;
        assert!(roster
            .synchronize(Some(primary), career, structural_hp + 1)
            .is_err());
        assert_eq!(roster, before);
    }

    #[test]
    fn ambient_codec_is_exact_sorted_native_and_retains_empty_world_history() {
        validate_definition().unwrap();
        let (career, area, population) = context();
        let world = (area.binding().scene, area.identity());
        assert_eq!(Roster::default().encode().unwrap(), [0; RECORD_SIZE]);
        assert_eq!(
            Roster::decode(&[0; RECORD_SIZE], Career::default()).unwrap(),
            Roster::default()
        );
        let primary = round(career, IDS[0]);
        let mut roster = Roster::default();
        let later = round(career, IDS[5]);
        let earlier = round(career, IDS[1]);
        assert!(roster.insert(later, poison(later, 37), world).unwrap());
        assert!(roster.insert(earlier, Poison::default(), world).unwrap());
        assert_eq!(roster.rounds()[0].unwrap().opponent.npc_id(), IDS[1]);
        assert_eq!(roster.poisons[1].effect().unwrap().elapsed, 37);
        roster
            .validate(Some(primary), career, world.0, world.1, &population)
            .unwrap();
        let bytes = roster.encode().unwrap();
        assert_eq!(bytes.len(), 624);
        assert_eq!(&bytes[..8], b"FFXIAMBT");
        assert_eq!(u16::from_le_bytes(bytes[12..14].try_into().unwrap()), 2);
        assert_eq!(
            &bytes[HEADER_SIZE..HEADER_SIZE + 32],
            &Round::encode_saved(Some(earlier))
        );
        assert_eq!(
            &bytes[HEADER_SIZE + ROW_SIZE + 32..HEADER_SIZE + ROW_SIZE + 48],
            &later.enemy_reference().unwrap().encode()
        );
        assert_eq!(Roster::decode(&bytes, career).unwrap(), roster);
        assert!(Roster::decode(&bytes, Career::default()).is_err());
        assert!(roster
            .validate(Some(primary), career, world.0 + 1, world.1, &population)
            .is_err());
        assert!(roster
            .validate(None, career, world.0, world.1, &population)
            .is_err());
        assert!(roster
            .validate(Some(earlier), career, world.0, world.1, &population)
            .is_err());
        roster.depart();
        assert!(roster.used() && roster.is_empty());
        assert_eq!(roster.world(), Some(world));
        assert_eq!(Roster::default().world(), None);
        assert_ne!(roster.encode().unwrap(), [0; RECORD_SIZE]);
        assert_eq!(
            Roster::decode(&roster.encode().unwrap(), career).unwrap(),
            roster
        );
        let before = roster;
        assert!(roster
            .insert(earlier, Poison::default(), (world.0 + 1, world.1))
            .is_err());
        assert_eq!(roster, before);
    }

    #[test]
    fn ambient_codec_refuses_reserved_padding_order_reference_and_poison_corruption() {
        let (career, area, _) = context();
        let world = (area.binding().scene, area.identity());
        let mut roster = Roster::default();
        let first = round(career, IDS[1]);
        roster.insert(first, poison(first, 19), world).unwrap();
        roster
            .insert(round(career, IDS[2]), Poison::default(), world)
            .unwrap();
        let good = roster.encode().unwrap();
        for index in (40..64).chain([0, 8, 14, 16, HEADER_SIZE + ROW_SIZE * 2, RECORD_SIZE - 1]) {
            let mut bad = good;
            bad[index] ^= 0xff;
            assert!(Roster::decode(&bad, career).is_err(), "byte{index}");
        }
        for range in [
            24..32,
            32..40,
            HEADER_SIZE + 32..HEADER_SIZE + 48,
            HEADER_SIZE + 48 + 6..HEADER_SIZE + 48 + 8,
        ] {
            let mut bad = good;
            bad[range].fill(0);
            assert!(Roster::decode(&bad, career).is_err());
        }
        let mut bad = good;
        bad[12..14].copy_from_slice(&8u16.to_le_bytes());
        assert!(Roster::decode(&bad, career).is_err());
        let mut duplicate = good;
        duplicate[HEADER_SIZE + ROW_SIZE..HEADER_SIZE + ROW_SIZE * 2]
            .copy_from_slice(&good[HEADER_SIZE..HEADER_SIZE + ROW_SIZE]);
        assert!(Roster::decode(&duplicate, career).is_err());
        let mut reversed = good;
        reversed[HEADER_SIZE..HEADER_SIZE + ROW_SIZE]
            .copy_from_slice(&good[HEADER_SIZE + ROW_SIZE..HEADER_SIZE + ROW_SIZE * 2]);
        reversed[HEADER_SIZE + ROW_SIZE..HEADER_SIZE + ROW_SIZE * 2]
            .copy_from_slice(&good[HEADER_SIZE..HEADER_SIZE + ROW_SIZE]);
        assert!(Roster::decode(&reversed, career).is_err());
        let mut wrong_poison = good;
        wrong_poison[HEADER_SIZE + 48..HEADER_SIZE + ROW_SIZE]
            .copy_from_slice(&poison(round(career, IDS[0]), 19).encode());
        assert!(Roster::decode(&wrong_poison, career).is_err());
        assert!(Roster::decode(&good[..RECORD_SIZE - 1], career).is_err());
    }

    #[test]
    fn ambient_capacity_duplicate_and_checked_writeback_refuse_without_mutation() {
        let (career, area, mut population) = context();
        let world = (area.binding().scene, area.identity());
        let primary = round(career, IDS[0]);
        let mut roster = Roster::default();
        for id in IDS[1..8].iter().rev() {
            roster
                .insert(round(career, *id), Poison::default(), world)
                .unwrap();
        }
        assert_eq!(roster.len(), MAX_OTHERS);
        let full = roster;
        assert!(!roster
            .insert(round(career, IDS[1]), Poison::default(), world)
            .unwrap());
        assert_eq!(roster, full);
        assert!(roster
            .insert(round(career, IDS[8]), Poison::default(), world)
            .is_err());
        assert_eq!(roster, full);
        assert!(roster.update_enemy(primary).is_err());
        let mut busy = roster.enemy(IDS[1]).unwrap();
        assert!(busy.attack());
        assert!(roster.update_enemy(busy).is_err());
        assert_eq!(roster, full);
        let mut won = roster.enemy(IDS[1]).unwrap();
        assert_eq!(
            won.poison(won.enemy_hp),
            Some(crate::enemies::builtin().unwrap().actor(IDS[1]).unwrap().hp)
        );
        roster.update_enemy(won).unwrap();
        assert!(
            roster
                .validate(Some(primary), career, world.0, world.1, &population)
                .is_err(),
            "terminal population must be consumed first"
        );
        population.resolve(Some(won));
        roster
            .validate(Some(primary), career, world.0, world.1, &population)
            .unwrap();
        let ended = roster;
        assert!(
            roster.update_enemy(round(career, IDS[1])).is_err(),
            "new life requires real retirement/admission"
        );
        assert_eq!(roster, ended);
        assert!(roster.retire(IDS[1]));
        assert!(!roster.retire(IDS[1]));
        assert_eq!(roster.len(), MAX_OTHERS - 1);
        assert_eq!(roster.rounds()[0].unwrap().opponent.npc_id(), IDS[2]);
    }

    #[test]
    fn ambient_switch_preserves_one_paid_recovery_enemy_windup_and_exact_poison_phase() {
        let (career, area, _) = context();
        let world = (area.binding().scene, area.identity());
        let mut primary = round(career, IDS[5]);
        assert!(primary.attack_with_timing(40, 180));
        for _ in 0..30 {
            primary.tick_events_with_casting(false, false, false, 60, true, true);
        }
        assert!(primary.player_swing.is_none());
        assert_eq!(primary.cooldown, 150);
        let mut primary_poison = poison(primary, 37);
        let mut peer = round(career, IDS[1]);
        for _ in 0..1000 {
            if peer.enemy_swing == Some(7) {
                break;
            }
            peer.tick_events_with_casting(false, true, false, 60, false, false);
        }
        assert_eq!(peer.enemy_swing, Some(7));
        let peer_poison = poison(peer, 19);
        let mut roster = Roster::default();
        roster.insert(peer, peer_poison, world).unwrap();
        let old = primary;
        let old_roster = roster;
        let mut busy = round(career, IDS[5]);
        assert!(busy.attack());
        assert!(!roster
            .switch(&mut busy, &mut Poison::default(), IDS[1])
            .unwrap());
        assert_eq!(roster, old_roster);
        assert!(roster
            .switch(&mut primary, &mut primary_poison, IDS[1])
            .unwrap());
        assert_eq!(primary.opponent, peer.opponent);
        assert_eq!(primary.enemy_hp, peer.enemy_hp);
        assert_eq!(primary.enemy_swing, peer.enemy_swing);
        assert_eq!(primary.cooldown, old.cooldown);
        assert_eq!(primary.cycle_ticks, old.cycle_ticks);
        assert_eq!(primary_poison, peer_poison);
        let parked = roster.enemy(IDS[5]).unwrap();
        assert_eq!(parked.cooldown, 0);
        assert_eq!(parked.cycle_ticks, 60);
        assert_eq!(roster.poisons[0].effect().unwrap().elapsed, 37);
        assert_eq!(
            Roster::decode(&roster.encode().unwrap(), career).unwrap(),
            roster
        );
        assert!(roster
            .switch(&mut primary, &mut primary_poison, IDS[5])
            .unwrap());
        assert_eq!(primary, old);
        assert_eq!(primary_poison.effect().unwrap().elapsed, 37);
        assert_eq!(roster.enemy(IDS[1]).unwrap(), peer);
    }

    #[test]
    fn ambient_poison_is_relative_actual_fatal_once_and_study_control_checked() {
        let (career, area, _) = context();
        let mut roster = Roster::default();
        let mut target = round(career, IDS[1]);
        let initial = target.enemy_hp;
        assert_eq!(target.poison(initial - 1), Some(initial - 1));
        let p = poison(target, 119);
        roster
            .insert(target, p, (area.binding().scene, area.identity()))
            .unwrap();
        let learned =
            crate::dagger_study::Study::from_skill_projection(crate::dagger_study::THRESHOLD);
        roster.validate_poison(learned, Default::default()).unwrap();
        assert!(roster
            .validate_poison(Default::default(), Default::default())
            .is_err());
        let mut control = crate::control_magic::Field::default();
        assert!(control.apply(target.opponent.npc_id(), crate::spellbook::Spell::Poison, 1));
        assert!(roster.validate_poison(learned, control).is_err());
        let mut continued = Roster::decode(&roster.encode().unwrap(), career).unwrap();
        let events = roster.poison_ticks();
        assert_eq!(events, continued.poison_ticks());
        let (opponent, actual, won) = events[0].unwrap();
        assert_eq!(opponent, target.opponent);
        assert_eq!(actual, 1, "only actual remaining HP is debited");
        assert_eq!(won.unwrap().outcome, Outcome::Won);
        assert!(roster.poisons[0].effect().is_none());
        assert!(roster.poison_ticks().into_iter().all(|e| e.is_none()));
        assert_eq!(roster, continued);
    }

    #[test]
    fn ambient_promotion_lease_release_and_withdrawal_keep_real_ownership() {
        let (career, area, mut population) = context();
        let world = (area.binding().scene, area.identity());
        let mut primary = round(career, IDS[0]);
        let mut p = Poison::default();
        let mut roster = Roster::default();
        roster
            .insert(round(career, IDS[3]), Poison::default(), world)
            .unwrap();
        roster
            .insert(round(career, IDS[2]), Poison::default(), world)
            .unwrap();
        let prior = roster;
        assert!(!roster.advance_target(&mut primary, &mut p).unwrap());
        assert_eq!(roster, prior);
        primary.poison(primary.enemy_hp).unwrap();
        population.resolve(Some(primary));
        assert!(roster.advance_target(&mut primary, &mut p).unwrap());
        assert_eq!(primary.opponent.npc_id(), IDS[2]);
        assert!(roster.enemy(IDS[0]).is_none());
        assert!(roster.enemy(IDS[2]).is_none());
        assert_eq!(roster.len(), 1);
        // A real lease caller may promote the next peer without manufacturing
        // a Won outcome or storing the now independently leased source.
        assert!(roster.release_primary(&mut primary, &mut p).unwrap());
        assert_eq!(primary.opponent.npc_id(), IDS[3]);
        assert!(roster.used() && roster.is_empty());
        roster
            .insert(round(career, IDS[4]), Poison::default(), world)
            .unwrap();
        let before_hp = roster.enemy(IDS[4]).unwrap().enemy_hp;
        roster.synchronize(None, career, primary.player_hp).unwrap();
        let stopped = roster.enemy(IDS[4]).unwrap();
        assert_eq!(stopped.outcome, Outcome::Stopped);
        assert_eq!(stopped.enemy_hp, before_hp);
        population.resolve(Some(stopped));
        roster.retire(IDS[4]);
        roster
            .insert(round(career, IDS[5]), Poison::default(), world)
            .unwrap();
        roster.synchronize(Some(primary), career, 0).unwrap();
        assert_eq!(roster.enemy(IDS[5]).unwrap().outcome, Outcome::Lost);
        assert_eq!(roster.enemy(IDS[5]).unwrap().player_hp, 0);
    }
}
