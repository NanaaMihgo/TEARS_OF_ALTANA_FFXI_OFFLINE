//! Explicit player race contribution over the frozen ATS1 calculator. This does
//! not admit a presentation body or claim retail racial HP/MP/level75 accuracy.
use crate::{
    attributes::{self, Race, Values},
    inventory::Bag,
    jobs::Career,
    storage::Storage,
};
pub const SOURCE: &str = include_str!("../content/campaign/race_attributes.txt");
pub const SOURCE_V2: &str = include_str!("../content/campaign/race_attributes_v2.txt");
pub const RECORD_SIZE: usize = 64;
const LINES:[&str;9]=[
    "FFXI_RACE_ATTRIBUTES 1",
    "record RAS1 revision1 fixed64 immutable-race no-resource-refill",
    "races Hume Elvaan",
    "policy frozen-ATS1-calculator-dependency player-only-selected-race-contribution",
    "policy same-grade-main-earned-support-equipped-signed-modifiers clamp1-through999",
    "policy disabled-exact-old-Hume no-auto-adoption no-race-switch no-presentation-admission",
    "policy calculator-accurate-through50 higher-linear-extrapolation-approximate not-retail75-proof",
    "policy unchanged-authored-job-HP-MP-caps current-HP-MP-TP inventory-skills-RNG-effects-cooldowns-collider",
    "policy companions-NPCs-Trion-retain-own-frozen-profiles no-player-race-borrowing",
];
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.lines().eq(LINES) {
        return Err("Unknown race attribute policy".into());
    }
    let expected = SOURCE
        .replace("FFXI_RACE_ATTRIBUTES 1", "FFXI_RACE_ATTRIBUTES 2")
        .replace(
            "record RAS1 revision1 fixed64",
            "record RAS1 revision1-Hume-Elvaan revision2-Tarutaru-Mithra-Galka fixed64",
        )
        .replace(
            "races Hume Elvaan",
            "races Hume Elvaan Tarutaru Mithra Galka",
        );
    if SOURCE_V2 != expected {
        return Err("Unknown extended race attribute policy".into());
    }
    attributes::validate_definition()
}
pub fn identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"ffxi-race-attributes-v1\0".as_slice(),
            SOURCE.as_bytes(),
            &attributes::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub fn identity_v2() -> u64 {
    crate::area::fingerprint(
        &[
            b"ffxi-race-attributes-v2\0".as_slice(),
            SOURCE_V2.as_bytes(),
            &attributes::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub fn revision_for(race: Race) -> u8 {
    match race {
        Race::Hume | Race::Elvaan => 1,
        _ => 2,
    }
}
/// In-process content proof for one scene. This proves the exact policy and
/// calculator dependency; it does not authorize a profile or replace the host's
/// staged Authority/runtime checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Readiness {
    scene: u64,
    policy: u64,
    dependency: u64,
}
impl Readiness {
    pub fn from_source(scene: u64, source: &str) -> Result<Self, String> {
        validate_definition()?;
        if scene == 0 || ![SOURCE, SOURCE_V2].contains(&source) {
            return Err("Race attribute readiness requires an exact source and scene".into());
        }
        Ok(Self {
            scene,
            policy: if source == SOURCE {
                identity()
            } else {
                identity_v2()
            },
            dependency: attributes::identity(),
        })
    }
    pub fn require(self, scene: u64, race: Race) -> Result<(), String> {
        validate_definition()?;
        if self.scene != scene
            || scene == 0
            || ![identity(), identity_v2()].contains(&self.policy)
            || self.dependency != attributes::identity()
            || (revision_for(race) == 2 && self.policy != identity_v2())
        {
            return Err("Missing or incompatible scene race attribute policy".into());
        }
        Ok(())
    }
    pub fn revision(self) -> u8 {
        if self.policy == identity_v2() {
            2
        } else {
            1
        }
    }
    pub fn scene(self) -> u64 {
        self.scene
    }
    pub fn policy(self) -> u64 {
        self.policy
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Context {
    race: Option<Race>,
}
impl Context {
    pub fn enabled(self) -> bool {
        self.race.is_some()
    }
    pub fn race(self) -> Option<Race> {
        self.race
    }
    /// Frozen revision-one adoption API; a boolean cannot grant new races.
    pub fn adopt(
        &mut self,
        career: Career,
        bag: Bag,
        attributes: attributes::Context,
        race: Race,
        ready: bool,
    ) -> Result<bool, String> {
        if revision_for(race) != 1 {
            return Err("This race requires revision-two readiness".into());
        }
        self.adopt_supported(career, bag, attributes, race, ready)
    }
    pub fn adopt_with_readiness(
        &mut self,
        career: Career,
        bag: Bag,
        attributes: attributes::Context,
        race: Race,
        readiness: Readiness,
    ) -> Result<bool, String> {
        readiness.require(readiness.scene(), race)?;
        self.adopt_supported(career, bag, attributes, race, true)
    }
    pub fn revision(self) -> u8 {
        self.race.map_or(0, revision_for)
    }
    fn adopt_supported(
        &mut self,
        career: Career,
        bag: Bag,
        attributes: attributes::Context,
        race: Race,
        ready: bool,
    ) -> Result<bool, String> {
        validate_definition()?;
        if !ready
            || !attributes.enabled()
            || career.main().is_none()
            || !crate::campaign::nation_play(career.campaign())
            || !bag.loadout.enabled()
        {
            return Err(
                "Race attributes require exact content and adopted campaign attributes/loadout"
                    .into(),
            );
        }
        bag.loadout.validate(bag, career)?;
        if let Some(current) = self.race {
            if current != race {
                return Err("Adopted race attributes cannot change race".into());
            }
            return Ok(false);
        }
        self.race = Some(race);
        Ok(true)
    }
    pub fn validate(
        self,
        career: Career,
        bag: Bag,
        storage: Storage,
        attributes: attributes::Context,
    ) -> Result<(), String> {
        if self.race.is_none() {
            return Ok(());
        }
        validate_definition()?;
        if !attributes.enabled()
            || career.main().is_none()
            || !crate::campaign::nation_play(career.campaign())
            || !bag.loadout.enabled()
        {
            return Err(
                "Race attributes require adopted campaign attributes/loadout; preserve save".into(),
            );
        }
        bag.loadout.validate(bag, career)?;
        attributes.validate(career, bag, storage)
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut bytes = [0; RECORD_SIZE];
        if let Some(race) = self.race {
            bytes[..4].copy_from_slice(b"RAS1");
            let revision = revision_for(race);
            bytes[4..8].copy_from_slice(&u32::from(revision).to_le_bytes());
            bytes[8..16].copy_from_slice(
                &if revision == 1 {
                    identity()
                } else {
                    identity_v2()
                }
                .to_le_bytes(),
            );
            bytes[16..24].copy_from_slice(&attributes::identity().to_le_bytes());
            bytes[24] = race as u8;
        }
        bytes
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Unknown race attribute extent".into());
        }
        if bytes.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        validate_definition()?;
        let race = match bytes[24] {
            1 => Race::Hume,
            2 => Race::Elvaan,
            3 => Race::Tarutaru,
            4 => Race::Mithra,
            5 => Race::Galka,
            _ => return Err("Unsupported race attribute race; preserve save".into()),
        };
        let revision = revision_for(race);
        if &bytes[..4] != b"RAS1"
            || bytes[4..8] != u32::from(revision).to_le_bytes()
            || bytes[8..16]
                != if revision == 1 {
                    identity()
                } else {
                    identity_v2()
                }
                .to_le_bytes()
            || bytes[16..24] != attributes::identity().to_le_bytes()
            || bytes[25..].iter().any(|b| *b != 0)
        {
            return Err(
                "Unknown race attribute revision/policy/dependency/padding; preserve save".into(),
            );
        }
        Ok(Self { race: Some(race) })
    }
}
/// Disabled and explicitly Hume contexts call the frozen helper verbatim.
/// Other actors never call this player's contextual resolver.
pub fn player(career: Career, bag: Bag, context: Context) -> Values {
    let Some(race) = context.race.filter(|r| *r != Race::Hume) else {
        return attributes::player(career, bag);
    };
    let base = attributes::base(
        race,
        career.main().expect("validated race attribute career"),
        crate::melee_skills::career_level(career),
        career
            .support_level_for_selected(
                crate::job_content::rules_for(career).expect("validated career"),
            )
            .expect("validated support"),
    );
    let gear = attributes::equipped(bag);
    Values(std::array::from_fn(|i| {
        (i32::from(base.0[i]) + i32::from(gear[i])).clamp(1, 999) as u16
    }))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        inventory::Item,
        jobs::{ChangeContext, Job},
        journey::Journey,
        loadout::Slot,
    };
    #[test]
    fn race_readiness_requires_exact_source_scene_and_frozen_dependencies() {
        assert_eq!(identity(), 0x9f20448e649cd02c);
        assert_eq!(attributes::identity(), 0x5e9cd965cdf7d103);
        let ready = Readiness::from_source(7, SOURCE).unwrap();
        assert_eq!((ready.scene(), ready.policy()), (7, identity()));
        ready.require(7, Race::Hume).unwrap();
        ready.require(7, Race::Elvaan).unwrap();
        assert!(ready.require(8, Race::Elvaan).is_err());
        assert!(ready.require(0, Race::Hume).is_err());
        for race in [Race::Tarutaru, Race::Mithra, Race::Galka] {
            assert!(ready.require(7, race).is_err());
        }
        assert!(Readiness::from_source(0, SOURCE).is_err());
        for changed in [
            SOURCE.trim_end().to_string(),
            format!("{SOURCE}\n"),
            SOURCE.replace("Hume Elvaan", "Hume Mithra"),
        ] {
            assert_ne!(changed, SOURCE);
            assert!(Readiness::from_source(7, &changed).is_err());
        }
        for altered in [
            Readiness {
                policy: ready.policy ^ 1,
                ..ready
            },
            Readiness {
                dependency: ready.dependency ^ 1,
                ..ready
            },
        ] {
            assert!(altered.require(7, Race::Elvaan).is_err());
        }
        // The additive proof does not alter disabled or enabled durable records.
        assert_eq!(Context::default().encode(), [0; RECORD_SIZE]);
        let context = Context {
            race: Some(Race::Elvaan),
        };
        let before = context.encode();
        assert_eq!(before[8..16], 0x9f20448e649cd02cu64.to_le_bytes());
        assert_eq!(Context::decode(&before).unwrap().encode(), before);
    }
    #[test]
    fn v64_races_require_revision_two_and_keep_existing_records_exact() {
        let ready = Readiness::from_source(42, SOURCE_V2).unwrap();
        assert_eq!(ready.revision(), 2);
        let old = Readiness::from_source(42, SOURCE).unwrap();
        let c = career(Job::Warrior, 50);
        let (bag, attrs) = kit(c);
        for race in Race::ALL {
            ready.require(42, race).unwrap();
            assert!(ready.require(43, race).is_err());
            let mut context = Context::default();
            context
                .adopt_with_readiness(c, bag, attrs, race, ready)
                .unwrap();
            assert_eq!(context.revision(), revision_for(race));
            let bytes = context.encode();
            assert_eq!(Context::decode(&bytes).unwrap(), context);
            context.validate(c, bag, Storage::default(), attrs).unwrap();
            if revision_for(race) == 1 {
                assert_eq!(bytes, adopted(c, bag, attrs, race).encode());
            } else {
                let mut disabled = Context::default();
                assert!(disabled
                    .adopt_with_readiness(c, bag, attrs, race, old)
                    .is_err());
                assert_eq!(disabled, Context::default());
                for index in [0, 4, 8, 16, 25, 63] {
                    let mut bad = bytes;
                    bad[index] ^= 1;
                    assert!(Context::decode(&bad).is_err());
                }
                let mut downgraded = bytes;
                downgraded[4..8].copy_from_slice(&1u32.to_le_bytes());
                downgraded[8..16].copy_from_slice(&identity().to_le_bytes());
                assert!(Context::decode(&downgraded).is_err());
                for other in [1, 2, 0, 255] {
                    let mut bad = bytes;
                    bad[24] = other;
                    assert!(Context::decode(&bad).is_err());
                }
            }
            let before = context;
            assert!(context
                .adopt_with_readiness(
                    c,
                    bag,
                    attrs,
                    if race == Race::Hume {
                        Race::Galka
                    } else {
                        Race::Hume
                    },
                    ready
                )
                .is_err());
            assert_eq!(context, before);
        }
    }
    #[test]
    fn v64_race_stats_use_existing_tables_and_live_signed_equipment() {
        let ready = Readiness::from_source(42, SOURCE_V2).unwrap();
        // Independent WAR50 sums of the frozen grade bases/scales.
        for (race, expected) in [
            (Race::Tarutaru, [43, 43, 37, 46, 43, 31, 37]),
            (Race::Mithra, [46, 52, 37, 49, 34, 31, 31]),
            (Race::Galka, [52, 43, 49, 40, 31, 34, 31]),
        ] {
            let c = career(Job::Warrior, 50);
            let (bag, attrs) = kit(c);
            let mut ctx = Context::default();
            ctx.adopt_with_readiness(c, bag, attrs, race, ready)
                .unwrap();
            assert_eq!(player(c, bag, ctx).0, expected);
        }
        for race in Race::ALL {
            for job in Job::ALL {
                for level in [1, 50, 75] {
                    let c = career(job, level);
                    let (mut bag, attrs) = kit(c);
                    let mut ctx = Context::default();
                    ctx.adopt_with_readiness(c, bag, attrs, race, ready)
                        .unwrap();
                    assert_eq!(
                        player(c, bag, ctx),
                        attributes::base(race, job, level, None)
                    );
                    if level == 75 {
                        let naked = player(c, bag, ctx);
                        assert!(bag.add(Item::FlameRing, 1));
                        assert!(bag.equip_slot(Slot::RingLeft, Some(Item::FlameRing), c));
                        let equipped = player(c, bag, ctx);
                        assert_eq!(equipped.0[0], naked.0[0] + 5);
                        assert_eq!(equipped.0[5], naked.0[5] - 2);
                    }
                }
            }
        }
    }
    fn career(job: Job, level: u8) -> Career {
        let mut c =
            Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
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
    fn kit(c: Career) -> (Bag, attributes::Context) {
        let mut bag = Bag::default();
        bag.enable_loadout(c, Journey::Available).unwrap();
        let mut attrs = attributes::Context::default();
        attrs.adopt(c, bag, true).unwrap();
        (bag, attrs)
    }
    fn adopted(c: Career, bag: Bag, attrs: attributes::Context, race: Race) -> Context {
        let mut context = Context::default();
        assert!(context.adopt(c, bag, attrs, race, true).unwrap());
        context
    }
    #[test]
    fn race_attributes_strict_codec_keeps_frozen_ats1_and_rejects_unknowns() {
        validate_definition().unwrap();
        assert_eq!(identity(), 0x9f20448e649cd02c);
        assert_eq!(attributes::identity(), 0x5e9cd965cdf7d103);
        assert_eq!(Context::default().encode(), [0; 64]);
        assert_eq!(Context::decode(&[0; 64]).unwrap(), Context::default());
        let c = career(Job::Warrior, 50);
        let (bag, attrs) = kit(c);
        let old = attrs.encode();
        for race in [Race::Hume, Race::Elvaan] {
            let mut context = adopted(c, bag, attrs, race);
            let bytes = context.encode();
            assert_eq!(Context::decode(&bytes).unwrap(), context);
            context.validate(c, bag, Storage::default(), attrs).unwrap();
            assert!(!context.adopt(c, bag, attrs, race, true).unwrap());
            let before = context;
            assert!(context
                .adopt(
                    c,
                    bag,
                    attrs,
                    if race == Race::Hume {
                        Race::Elvaan
                    } else {
                        Race::Hume
                    },
                    true
                )
                .is_err());
            assert_eq!(context, before);
            for index in [0, 4, 8, 16, 25, 63] {
                let mut bad = bytes;
                bad[index] ^= 1;
                assert!(Context::decode(&bad).is_err());
            }
            for key in [0, 3, 4, 5, 255] {
                let mut bad = bytes;
                bad[24] = key;
                assert!(Context::decode(&bad).is_err());
            }
            assert!(Context::decode(&bytes[..63]).is_err());
            let mut extra = bytes.to_vec();
            extra.push(0);
            assert!(Context::decode(&extra).is_err());
        }
        assert_eq!(attrs.encode(), old);
        assert_eq!(old[16], Race::Hume as u8);
        let mut forged = old;
        forged[16] = Race::Elvaan as u8;
        assert!(attributes::Context::decode(&forged).is_err());
    }
    #[test]
    fn race_attributes_earned_levels_have_independent_race_contributions_and_exact_hume() {
        for (level, hume, elvaan) in [
            (1, [8, 7, 6, 7, 5, 5, 6], [9, 7, 7, 6, 4, 6, 6]),
            (
                50,
                [49, 43, 40, 43, 34, 34, 37],
                [55, 40, 43, 37, 28, 40, 37],
            ),
            (
                75,
                [70, 61, 56, 61, 48, 48, 53],
                [79, 58, 61, 53, 40, 57, 53],
            ),
        ] {
            let c = career(Job::Warrior, level);
            let (bag, attrs) = kit(c);
            assert_eq!(player(c, bag, Context::default()).0, hume);
            assert_eq!(player(c, bag, adopted(c, bag, attrs, Race::Hume)).0, hume);
            assert_eq!(
                player(c, bag, adopted(c, bag, attrs, Race::Elvaan)).0,
                elvaan
            );
            for job in Job::ALL {
                let c = career(job, level);
                let (bag, attrs) = kit(c);
                assert_eq!(
                    player(c, bag, adopted(c, bag, attrs, Race::Hume)),
                    attributes::player(c, bag)
                );
            }
        }
    }
    #[test]
    fn race_attributes_earned_selected_support_and_equipped_copies_are_resolved_live() {
        let mut c = career(Job::Warrior, 50);
        assert!(c.accept_elder_memories().unwrap());
        let mut bag = Bag::default();
        for item in crate::support_job::ITEMS {
            assert!(bag.add(item, 1));
            assert_eq!(c.trade_elder_memories(&mut bag), Some(item));
        }
        assert!(c.observe_support_zone());
        let change = ChangeContext {
            alive: true,
            at_job_change_location: true,
            ..Default::default()
        };
        assert!(c
            .change_main(
                Job::WhiteMage,
                change,
                crate::job_content::rules_for(c).unwrap()
            )
            .unwrap());
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(50)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        assert!(c.select_support(Some(Job::Warrior), change).unwrap());
        assert_eq!(
            c.support_level_for_selected(crate::job_content::rules_for(c).unwrap())
                .unwrap(),
            Some((Job::Warrior, 25))
        );
        let (mut bag, attrs) = kit(c);
        let context = adopted(c, bag, attrs, Race::Elvaan);
        assert_eq!(player(c, bag, context).0, [54, 37, 48, 37, 35, 59, 48]);
        assert!(bag.add(Item::SaintlyRing, 2));
        assert!(bag.equip_slot(Slot::RingLeft, Some(Item::SaintlyRing), c));
        assert!(bag.equip_slot(Slot::RingRight, Some(Item::SaintlyRing), c));
        assert_eq!(player(c, bag, context).0, [54, 37, 48, 37, 35, 63, 48]);
        assert!(bag.equip_slot(Slot::RingLeft, None, c));
        assert_eq!(player(c, bag, context).0, [54, 37, 48, 37, 35, 61, 48]);
        let c = career(Job::WhiteMage, 75);
        let (mut bag, attrs) = kit(c);
        let context = adopted(c, bag, attrs, Race::Elvaan);
        let naked = player(c, bag, context);
        assert!(bag.add(Item::FlameRing, 1));
        assert!(bag.equip_slot(Slot::RingLeft, Some(Item::FlameRing), c));
        assert_eq!(
            player(c, bag, context).get(attributes::Attribute::Strength),
            naked.get(attributes::Attribute::Strength) + 5
        );
        assert_eq!(
            player(c, bag, context).get(attributes::Attribute::Mind),
            naked.get(attributes::Attribute::Mind) - 2
        );
    }
    #[test]
    fn race_attributes_party_prefix_and_frozen_contexts_are_unchanged() {
        let c = career(Job::Warrior, 50);
        let (bag, attrs) = kit(c);
        let mut original = crate::party_battle::State::default();
        original.attributes = attrs;
        let mut extended = original;
        extended.race_attributes = adopted(c, bag, attrs, Race::Hume);
        assert_eq!(original.encode_prefix(), extended.encode_prefix());
        assert_eq!(original.attributes.encode(), extended.attributes.encode());
        assert_eq!(original.physical.encode(), extended.physical.encode());
        assert_eq!(
            extended.without_poses().race_attributes,
            extended.race_attributes
        );
    }
    #[test]
    fn race_attributes_prerequisites_and_supported_races_cannot_be_bypassed() {
        let c = career(Job::Warrior, 50);
        let (bag, attrs) = kit(c);
        for race in [Race::Tarutaru, Race::Mithra, Race::Galka] {
            let mut context = Context::default();
            assert!(context.adopt(c, bag, attrs, race, true).is_err());
            assert!(!context.enabled());
        }
        let mut context = Context::default();
        assert!(context.adopt(c, bag, attrs, Race::Hume, false).is_err());
        assert!(context
            .adopt(c, bag, attributes::Context::default(), Race::Hume, true)
            .is_err());
        assert!(context
            .adopt(c, Bag::default(), attrs, Race::Hume, true)
            .is_err());
        let context = adopted(c, bag, attrs, Race::Elvaan);
        assert!(context
            .validate(c, bag, Storage::default(), attributes::Context::default())
            .is_err());
        Context::default()
            .validate(
                Career::default(),
                Bag::default(),
                Storage::default(),
                attributes::Context::default(),
            )
            .unwrap();
    }
}
