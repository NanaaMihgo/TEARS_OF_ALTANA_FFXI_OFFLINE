//! Independent, opt-in PUP gear and master completion policy. Printed owned
//! descriptions establish native qualitative effects; the numeric policies in
//! SOURCE are explicitly authored. No old catalog or record identity changes.
use crate::{
    inventory::{Bag, Item},
    jobs::{Career, Job},
    loadout::Slot,
    pets,
    puppetmaster::{self as pup, Frame, Maneuver},
    weapon_skills::{Id, TpAxis},
};

pub const RECORD_SIZE: usize = 128;
pub const VERSION: u16 = 1;
pub const SOURCE: &str = include_str!("../content/campaign/puppetmaster-gear-effects.txt");
pub const REST_FIRST: u16 = 1200;
pub const REST_NEXT: u16 = 600;

pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.starts_with("PGE1 gear-master-completion1 explicitly-authored offline policy\n")
        || !SOURCE.contains("first1200 subsequent600")
        || !SOURCE.contains("chance30,60,90")
    {
        return Err("Unknown independent PUP gear completion policy".into());
    }
    Field::default().validate()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capture {
    pub element: u8,
    pub bonus: u8,
    pub remaining: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    adopted: bool,
    generation: u32,
    captures: [Capture; 3],
    rest_remaining: u16,
    rest_started: bool,
}
impl Field {
    pub fn used(self) -> bool {
        self.adopted
    }
    pub fn adopted(self) -> bool {
        self.adopted
    }
    pub fn adopt(&mut self) -> bool {
        if self.adopted {
            return false;
        }
        self.adopted = true;
        true
    }
    pub fn generation(self) -> u32 {
        self.generation
    }
    pub fn captures(self) -> [Capture; 3] {
        self.captures
    }
    pub fn rest_remaining(self) -> u16 {
        self.rest_remaining
    }
    pub fn rest_started(self) -> bool {
        self.rest_started
    }
    pub fn bind(&mut self, generation: u32) {
        let generation = if self.adopted { generation } else { 0 };
        if self.generation != generation {
            *self = Self {
                adopted: self.adopted,
                generation,
                ..Self::default()
            };
        }
    }
    /// Captures follow the exact live element/time multiset, including repeated
    /// elements. Consuming one equal slot can retain at most one equal capture.
    pub fn reconcile(&mut self, generation: u32, maneuvers: [Maneuver; 3]) {
        self.bind(generation);
        let mut retained = [Capture::default(); 3];
        if generation != 0 {
            for capture in self.captures {
                if capture.bonus != 1 || capture.remaining == 0 {
                    continue;
                }
                if let Some(index) = maneuvers.iter().enumerate().position(|(i, maneuver)| {
                    retained[i].bonus == 0
                        && maneuver.element == capture.element
                        && maneuver.remaining == capture.remaining
                }) {
                    retained[index] = capture;
                }
            }
        }
        self.captures = retained;
    }
    /// Called only after a real admitted insertion, never after mere glove equip
    /// or overload. The actual producer appends the successful maneuver at2.
    pub fn record_maneuver(&mut self, generation: u32, maneuvers: [Maneuver; 3], enhanced: bool) {
        self.reconcile(generation, maneuvers);
        let latest = maneuvers[2];
        if self.adopted
            && generation != 0
            && enhanced
            && latest.element < 7
            && latest.remaining > 0
            && latest.remaining <= pup::MANEUVER_DURATION
        {
            self.captures[2] = Capture {
                element: latest.element,
                bonus: 1,
                remaining: latest.remaining,
            };
        }
    }
    pub fn tick_maneuvers(&mut self) {
        for capture in &mut self.captures {
            capture.remaining = capture.remaining.saturating_sub(1);
            if capture.remaining == 0 {
                *capture = Capture::default();
            }
        }
    }
    pub fn arrive(&mut self) {
        self.rest_remaining = 0;
        self.rest_started = false;
    }
    /// Exactly one call per live eligible authority tick. Starting the clock
    /// consumes that tick, so the first pulse occurs on call1200, then every600.
    pub fn rest_tick(&mut self, generation: u32, eligible: bool) -> bool {
        self.bind(generation);
        if !self.adopted || generation == 0 || !eligible {
            self.arrive();
            return false;
        }
        if self.rest_remaining == 0 {
            self.rest_remaining = REST_FIRST;
        }
        self.rest_remaining -= 1;
        if self.rest_remaining == 0 {
            self.rest_started = true;
            self.rest_remaining = REST_NEXT;
            true
        } else {
            false
        }
    }
    pub fn maneuver_bonuses(
        self,
        generation: u32,
        maneuvers: [Maneuver; 3],
        level: u8,
    ) -> [u16; 7] {
        let mut bonuses = [0; 7];
        if !self.adopted || generation == 0 {
            return bonuses;
        }
        let mut matched = self;
        matched.reconcile(generation, maneuvers);
        let base = u16::from(level.clamp(1, crate::post75::MAX_LEVEL)) / 15 + 1;
        for (index, maneuver) in maneuvers.into_iter().enumerate() {
            if maneuver.element < 7
                && maneuver.remaining > 0
                && maneuver.remaining <= pup::MANEUVER_DURATION
            {
                let attribute = [0, 4, 3, 2, 1, 5, 6][usize::from(maneuver.element)];
                bonuses[attribute] += base + u16::from(matched.captures[index].bonus);
            }
        }
        bonuses
    }
    pub fn validate(self) -> Result<(), String> {
        if !self.adopted && self != Self::default()
            || self.generation == 0
                && (self.captures != [Capture::default(); 3] || self.rest_remaining != 0)
            || self.rest_remaining
                > if self.rest_started {
                    REST_NEXT
                } else {
                    REST_FIRST
                }
            || self.rest_remaining == 0 && self.rest_started
            || self.captures.into_iter().any(|capture| {
                if capture.bonus == 0 {
                    capture != Capture::default()
                } else {
                    capture.bonus != 1
                        || capture.element >= 7
                        || capture.remaining == 0
                        || capture.remaining > pup::MANEUVER_DURATION
                }
            })
        {
            return Err("Invalid independent PUP gear capture/rest state".into());
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut bytes = [0; RECORD_SIZE];
        if !self.used() {
            return Ok(bytes);
        }
        bytes[..4].copy_from_slice(b"PGE1");
        bytes[4..6].copy_from_slice(&VERSION.to_le_bytes());
        bytes[8..16].copy_from_slice(&identity().to_le_bytes());
        bytes[16] = 1;
        bytes[20..24].copy_from_slice(&self.generation.to_le_bytes());
        for (capture, target) in self
            .captures
            .into_iter()
            .zip(bytes[24..48].as_chunks_mut::<8>().0)
        {
            target[0] = capture.element;
            target[1] = capture.bonus;
            target[2..4].copy_from_slice(&capture.remaining.to_le_bytes());
        }
        bytes[48..50].copy_from_slice(&self.rest_remaining.to_le_bytes());
        bytes[50] = u8::from(self.rest_started);
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("PGE1 record size".into());
        }
        if bytes == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        if &bytes[..4] != b"PGE1"
            || bytes[4..6] != VERSION.to_le_bytes()
            || bytes[6..8] != [0; 2]
            || bytes[8..16] != identity().to_le_bytes()
            || bytes[16] != 1
            || bytes[17..20] != [0; 3]
            || bytes[50] > 1
            || bytes[51..].iter().any(|byte| *byte != 0)
            || bytes[24..48]
                .as_chunks::<8>()
                .0
                .iter()
                .any(|capture| capture[4..] != [0; 4])
        {
            return Err("Invalid PGE1 header, identity or reserved bytes".into());
        }
        let mut field = Self {
            adopted: true,
            generation: u32::from_le_bytes(bytes[20..24].try_into().unwrap()),
            rest_remaining: u16::from_le_bytes(bytes[48..50].try_into().unwrap()),
            rest_started: bytes[50] != 0,
            ..Self::default()
        };
        for (capture, source) in field
            .captures
            .iter_mut()
            .zip(bytes[24..48].as_chunks::<8>().0)
        {
            *capture = Capture {
                element: source[0],
                bonus: source[1],
                remaining: u16::from_le_bytes(source[2..4].try_into().unwrap()),
            };
        }
        field.validate()?;
        Ok(field)
    }
}

pub fn validate_context(
    field: Field,
    career: Career,
    rewards: crate::puppetmaster_rewards::Book,
    toolkit: crate::puppetmaster_toolkit::Field,
) -> Result<(), String> {
    field.validate()?;
    if field.used() {
        rewards.validate()?;
        toolkit.validate()?;
        if !crate::campaign::nation_play(career.campaign())
            || !rewards.starter_earned()
            || !toolkit.adopted()
        {
            return Err(
                "Independent PUP gear policy needs campaign, earned Starter and toolkit".into(),
            );
        }
    }
    Ok(())
}

/// Borrowed outer validators supply these small records directly. A dormant
/// binding may survive retirement until reconciliation; active captures/clocks
/// must prove the actual living player's automaton and its exact live slots.
pub fn validate_runtime(
    field: Field,
    pet: pets::State,
    actor: pup::Actor,
    resting: bool,
) -> Result<(), String> {
    field.validate()?;
    let count = field
        .captures
        .iter()
        .filter(|capture| capture.bonus != 0)
        .count();
    if count == 0 && field.rest_remaining == 0 {
        return Ok(());
    }
    if !pet.alive()
        || pet.owner() != Some(pets::Owner::Player)
        || pet.kind() != Some(pets::Kind::Automaton)
        || pup::assembly_from_profile(pet.profile_reference().map_or(0, |p| p.id)).is_none()
        || pet.generation() != field.generation
        || actor.generation != field.generation
        || field.rest_remaining > 0 && (!resting || !pet.placed())
    {
        return Err("PGE1 live effects lack their living own automaton/rest binding".into());
    }
    let mut reconciled = field;
    reconciled.reconcile(field.generation, actor.maneuvers);
    if reconciled
        .captures
        .iter()
        .filter(|capture| capture.bonus != 0)
        .count()
        != count
    {
        return Err("PGE1 enhanced maneuvers lack the actual element/time multiset".into());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MasterBonuses {
    pub attributes: [i16; 7],
    pub hp: u16,
    pub accuracy: u16,
    pub defense_delta: i16,
    pub lightning: u8,
}
fn equipped(field: Field, career: Career, bag: Bag, slot: Slot, item: Item, level: u8) -> bool {
    field.adopted()
        && career.main() == Some(Job::Puppetmaster)
        && crate::melee_skills::career_level(career) >= level
        && bag.loadout.enabled()
        && bag.loadout.validate(bag, career).is_ok()
        && bag.equipped(slot) == Some(item)
        && bag.count(item) > 0
}
fn head(field: Field, career: Career, bag: Bag) -> bool {
    equipped(field, career, bag, Slot::Head, Item::PuppetryTaj, 60)
}
fn hands(field: Field, career: Career, bag: Bag) -> bool {
    equipped(field, career, bag, Slot::Hands, Item::PuppetryDastanas, 56)
}
fn legs(field: Field, career: Career, bag: Bag) -> bool {
    equipped(field, career, bag, Slot::Legs, Item::PuppetryChuridars, 52)
}
pub fn master(field: Field, career: Career, bag: Bag) -> MasterBonuses {
    let mut out = MasterBonuses::default();
    if head(field, career, bag) {
        out.hp += 10;
        out.attributes[1] += 3;
        out.attributes[5] += 3;
        out.defense_delta -= 5;
    }
    if equipped(field, career, bag, Slot::Body, Item::PuppetryTobe, 58) {
        out.hp += 12;
        out.accuracy += 5;
        out.defense_delta += 1;
    }
    if hands(field, career, bag) {
        out.hp += 13;
        out.attributes[3] += 3;
        out.defense_delta -= 2;
    }
    if legs(field, career, bag) {
        out.hp += 11;
        out.attributes[6] += 3;
    }
    if repair_enabled(field, career, bag) {
        out.hp += 9;
        out.attributes[0] += 3;
        out.lightning = 10;
    }
    if equipped(field, career, bag, Slot::Range, Item::TurboAnimator, 40) {
        out.attributes[1] += 2;
    }
    if equipped(field, career, bag, Slot::Range, Item::AnimatorPlusOne, 71) {
        out.attributes[1] += 4;
    }
    out
}
/// Caller supplies the old shared resources::active_caps(...,false,false,...).
/// PGE HP is added before the unchanged weakness and curse transforms; the
/// legal main-PUP gear context cannot intersect Dark Knight's HP modifier.
pub fn active_caps(
    field: Field,
    career: Career,
    bag: Bag,
    mut base: crate::resources::Caps,
    weakness: bool,
    cursed: bool,
) -> crate::resources::Caps {
    base.hp = base
        .hp
        .saturating_add(master(field, career, bag).hp)
        .min(crate::resources::MAX_RESOURCE);
    if weakness {
        base.hp = (base.hp / 4).max(1);
        base.mp /= 4;
    }
    crate::limit_break::crests::apply_curse(base, cursed)
}
pub fn pet_caps(
    field: Field,
    career: Career,
    bag: Bag,
    config: pup::State,
    level: u8,
    pae: bool,
) -> pets::Caps {
    let level = u16::from(level.clamp(1, crate::post75::MAX_LEVEL));
    let (mut hp, mut mp) = match config.frame() {
        Frame::Harlequin => (100 + 11 * level, 45 + 5 * level),
        Frame::Valoredge => (140 + 16 * level, 0),
        Frame::Sharpshot => (110 + 12 * level, 0),
        Frame::Stormwaker => (80 + 9 * level, 80 + 9 * level),
    };
    let index = config.frame() as usize;
    if equipped(field, career, bag, Slot::Body, Item::PuppetryTobe, 58) {
        let (extra_hp, extra_mp) = [(20, 20), (24, 0), (18, 0), (16, 24)][index];
        hp += extra_hp;
        mp += extra_mp;
    }
    if equipped(field, career, bag, Slot::Range, Item::AnimatorPlusOne, 71) {
        let (extra_hp, extra_mp) = [(50, 50), (60, 0), (45, 0), (40, 60)][index];
        hp += extra_hp;
        mp += extra_mp;
    }
    let hp_percent = 100
        + if config.attachment(2265) { 15 } else { 0 }
        + if config.attachment(2262) { 10 } else { 0 };
    let mp_percent = 100
        + if config.attachment(2269) { 20 } else { 0 }
        + if config.attachment(2266) { 10 } else { 0 };
    let mut scaled_hp = (u32::from(hp) * hp_percent / 100) as u16;
    let mut scaled_mp = (u32::from(mp) * mp_percent / 100) as u16;
    if pae && config.attachment(2353) {
        scaled_hp += scaled_hp - hp;
        scaled_mp += scaled_mp - mp;
    }
    pets::Caps {
        hp: scaled_hp,
        mp: scaled_mp,
        tp: 3000,
    }
}
pub fn cure_power(field: Field, career: Career, bag: Bag, base: u16) -> u16 {
    if legs(field, career, bag) {
        (u32::from(base) * 105 / 100).min(u32::from(u16::MAX)) as u16
    } else {
        base
    }
}
pub fn overload_threshold(field: Field, career: Career, bag: Bag) -> u16 {
    if hands(field, career, bag) {
        105
    } else {
        100
    }
}
pub fn interrupt_chance(field: Field, career: Career, bag: Bag) -> Option<u8> {
    field
        .adopted()
        .then(|| if legs(field, career, bag) { 15 } else { 25 })
}
pub fn repair_enabled(field: Field, career: Career, bag: Bag) -> bool {
    equipped(field, career, bag, Slot::Feet, Item::PuppetryBabouches, 54)
}
pub fn rest_gain(field: Field, career: Career, bag: Bag) -> (u16, u16) {
    if !field.adopted() {
        (0, 0)
    } else if head(field, career, bag) {
        (13, 15)
    } else {
        (10, 12)
    }
}
pub fn shoulder_chance(tp: u16) -> u8 {
    (30 + u32::from(tp.clamp(1000, 3000) - 1000) * 30 / 1000) as u8
}
pub fn contextual_axis(field: Field, id: Id) -> Option<TpAxis> {
    (field.adopted() && id == Id::PupShoulderTackle).then_some(TpAxis::EffectChance)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn adopted() -> Field {
        let mut f = Field::default();
        assert!(f.adopt());
        f
    }
    fn m(element: u8, remaining: u16) -> Maneuver {
        Maneuver { element, remaining }
    }

    #[test]
    fn puppetmaster_gear_effects_strict_codec_and_generation_boundary() {
        validate_definition().unwrap();
        assert_eq!(Field::default().encode().unwrap(), [0; 128]);
        let mut f = adopted();
        f.record_maneuver(9, [m(0, 0), m(0, 0), m(1, 3600)], true);
        for _ in 0..1199 {
            assert!(!f.rest_tick(9, true));
        }
        assert_eq!(Field::decode(&f.encode().unwrap()).unwrap(), f);
        for index in [4, 6, 8, 16, 17, 28, 50, 51, 127] {
            let mut bytes = f.encode().unwrap();
            bytes[index] ^= 0xff;
            assert!(Field::decode(&bytes).is_err(), "byte{index}");
        }
        f.bind(10);
        assert_eq!(f.captures(), [Capture::default(); 3]);
        assert_eq!(f.rest_remaining(), 0);
        assert!(f.adopted());
        f.bind(0);
        f.validate().unwrap();
    }
    #[test]
    fn puppetmaster_gear_effects_capture_multiset_consumption_and_no_retroactive_bonus() {
        let mut f = adopted();
        let mut live = [m(0, 0), m(0, 0), m(0, 3600)];
        f.reconcile(1, live);
        assert_eq!(f.maneuver_bonuses(1, live, 75)[0], 6);
        f.record_maneuver(1, live, true);
        assert_eq!(f.maneuver_bonuses(1, live, 75)[0], 7);
        live = [m(0, 0), m(0, 3600), m(0, 3600)];
        f.record_maneuver(1, live, true);
        assert_eq!(f.maneuver_bonuses(1, live, 75)[0], 14);
        live[1] = m(0, 0);
        f.reconcile(1, live);
        assert_eq!(f.captures().iter().filter(|c| c.bonus == 1).count(), 1);
        f.tick_maneuvers();
        live[2].remaining -= 1;
        f.reconcile(1, live);
        assert_eq!(f.maneuver_bonuses(1, live, 75)[0], 7);
        f.arrive();
        assert_eq!(f.maneuver_bonuses(1, live, 75)[0], 7);
        live[2] = m(7, 3600);
        f.record_maneuver(1, live, true);
        assert_eq!(f.maneuver_bonuses(1, live, 75), [0; 7]);
    }
    #[test]
    fn puppetmaster_gear_effects_rest_exact_phase_continue_and_arrival() {
        let mut f = adopted();
        for _ in 0..1199 {
            assert!(!f.rest_tick(7, true));
        }
        let mut disk = Field::decode(&f.encode().unwrap()).unwrap();
        assert!(disk.rest_tick(7, true));
        assert_eq!(disk.rest_remaining(), 600);
        for _ in 0..599 {
            assert!(!disk.rest_tick(7, true));
        }
        assert!(disk.rest_tick(7, true));
        disk.arrive();
        assert_eq!(disk.rest_remaining(), 0);
        assert!(!disk.rest_started());
        assert!(!disk.rest_tick(7, true));
        assert_eq!(disk.rest_remaining(), 1199);
        assert!(!disk.rest_tick(7, false));
        assert_eq!(disk.rest_remaining(), 0);
    }
    #[test]
    fn puppetmaster_gear_effects_old_caps_rounding_exact_across_frames_levels_and_optic() {
        let career = crate::puppetmaster_stringing::tests::earned_context().0;
        for (head, frame) in [
            (pup::Head::Harlequin, Frame::Harlequin),
            (pup::Head::Harlequin, Frame::Valoredge),
            (pup::Head::Harlequin, Frame::Sharpshot),
            (pup::Head::Harlequin, Frame::Stormwaker),
        ] {
            let mut config = pup::State::default();
            config.configure(head, frame, 63, 15, false).unwrap();
            for (index, id) in [2265, 2269, 2353].into_iter().enumerate() {
                config
                    .equip_attachment(index as u8, id, u64::MAX, false)
                    .unwrap();
            }
            for level in [1, 14, 37, 70, 75] {
                let base = config.effective_caps(level);
                assert_eq!(
                    pet_caps(
                        Field::default(),
                        career,
                        Bag::default(),
                        config,
                        level,
                        false
                    ),
                    base
                );
                let mut native = pup::State::default();
                native.configure(head, frame, 63, 15, false).unwrap();
                let raw = native.effective_caps(level);
                let expected = pets::Caps {
                    hp: base.hp + (base.hp - raw.hp),
                    mp: base.mp + (base.mp - raw.mp),
                    ..base
                };
                assert_eq!(
                    pet_caps(
                        Field::default(),
                        career,
                        Bag::default(),
                        config,
                        level,
                        true
                    ),
                    expected
                );
            }
        }
    }
    #[test]
    fn puppetmaster_gear_effects_context_requires_earned_dependencies_without_current_job_gate() {
        let (mut c, rewards, _, toolkit) = crate::puppetmaster_stringing::tests::earned_context();
        let f = adopted();
        validate_context(f, c, rewards, toolkit).unwrap();
        assert!(validate_context(f, c, Default::default(), toolkit).is_err());
        assert!(validate_context(f, c, rewards, Default::default()).is_err());
        let rules = crate::job_content::rules_for(c).unwrap();
        c.change_main(
            Job::Warrior,
            crate::jobs::ChangeContext {
                at_job_change_location: true,
                alive: true,
                ..Default::default()
            },
            rules,
        )
        .unwrap();
        validate_context(f, c, rewards, toolkit).unwrap();
        assert_eq!(master(f, c, Bag::default()), MasterBonuses::default());
    }
    #[test]
    fn puppetmaster_gear_effects_shoulder_quote_is_additive_and_tp_interpolated() {
        let f = adopted();
        assert_eq!(
            [
                shoulder_chance(1000),
                shoulder_chance(1500),
                shoulder_chance(2000),
                shoulder_chance(3000)
            ],
            [30, 45, 60, 90]
        );
        assert_eq!(
            contextual_axis(f, Id::PupShoulderTackle),
            Some(TpAxis::EffectChance)
        );
        assert_eq!(
            contextual_axis(Field::default(), Id::PupShoulderTackle),
            None
        );
        assert_eq!(
            crate::puppetmaster_toolkit_master::definition(Id::PupShoulderTackle).hits,
            1
        );
        assert_eq!(
            crate::puppetmaster_toolkit_master::definition(Id::PupShoulderTackle).tp_axis,
            TpAxis::Damage
        );
    }
}
