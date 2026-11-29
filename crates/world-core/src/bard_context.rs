//! Shared pure context validation for the three Bard records. This is not
//! authority admission: actual living bodies, equipment, range/LOS and earned
//! acquisition still require their own real checks.
use crate::{
    bard_effects::Field,
    bard_items,
    bard_knowledge::{self as knowledge, Book},
    bard_music::{Aim, Key, Source},
    bard_runtime::Runtime,
    inventory::Bag,
    jobs::{Career, Job},
    storage::Storage,
};

pub const SOURCE: &str = include_str!("../content/campaign/bard-context.txt");
const POLICY: [&str; 10] = [
    "FFXI_BARD_CONTEXT 1",
    "policy standalone-records BKN1 BRU1 BFX1 exact-codecs unchanged-layouts-identities",
    "policy conditional-use record-used-or-native-holdings zero-absent-no-new-predecessor-restrictions",
    "policy adoption-all-three-or-none used-requires-SanDoria-encounter-career holdings-require-adoption global-AF-testimony-ownership",
    "policy current-world native-hostilepet-keys enemy-caster-binding pending-world-tuple require-nonzero-scene-population",
    "policy player-pending learned-natural-song captured-main-matches-current captured-level-at-most-effective support-voice-only",
    "policy finished-origin-retention no-current-caster-life-or-world-demand no-current-gear-skill-rank-recomputation",
    "policy character-equality runtime-adopted-player-channel effects-adopted-friendly-recovery-character-harmful11-18-including-playerpet excludes-world-and-counters",
    "policy merge-monotonic-max-runtime-serial-effects-epoch-draw separate-from-character-equality",
    "scope pure-validation no-current-HP-life-LOS-collision-equipment-source-or-job-admission-proof no-grants",
];

#[derive(Clone, Copy, Debug)]
pub struct Records<'a> {
    pub knowledge: &'a Book,
    pub runtime: &'a Runtime,
    pub effects: &'a Field,
    pub career: Career,
    pub inventory: Bag,
    pub storage: Storage,
    pub scene: u64,
    pub population: u64,
}

pub fn validate_definition() -> Result<(), String> {
    knowledge::validate_definition()?;
    crate::bard_runtime::validate_definition()?;
    crate::bard_effects::validate_definition()?;
    bard_items::validate_definition()?;
    if SOURCE.lines().ne(POLICY) {
        return Err("Unknown Bard context policy".into());
    }
    Ok(())
}

/// Native holdings also force the new format, even if malformed input omitted
/// adoption. That input is rejected by validate; it must never select an old
/// envelope and silently discard the holdings policy.
pub fn used(
    knowledge: &Book,
    runtime: &Runtime,
    effects: &Field,
    inventory: Bag,
    storage: Storage,
) -> bool {
    knowledge.used() || runtime.used() || effects.used() || bard_items::owned(inventory, storage)
}

pub fn validate(records: Records<'_>) -> Result<(), String> {
    let Records {
        knowledge,
        runtime,
        effects,
        career,
        inventory,
        storage,
        scene,
        population,
    } = records;
    knowledge.validate()?;
    runtime.validate()?;
    effects.validate()?;
    if !used(knowledge, runtime, effects, inventory, storage) {
        // All predecessor career/inventory restrictions remain owned by their
        // original validators. An absent Bard record imposes no new ones.
        return Ok(());
    }
    if !(knowledge.adopted() && runtime.adopted() && effects.adopted()) {
        return Err("Bard knowledge, runtime and effects require atomic adoption".into());
    }
    let rules = crate::job_content::rules_for(career)?;
    career.validate(rules)?;
    if !crate::campaign::nation_play(career.campaign()) || !career.encounters_enabled() {
        return Err("Bard records require the San d'Oria encounter career".into());
    }
    bard_items::validate_ownership(inventory, storage)?;
    let world = (scene, population);
    for key in effects.keys().chain(runtime.enemy_key()) {
        validate_world_key(key, world)?;
    }
    let sources = [Some(Source::Player), runtime.enemy_key().map(Source::Enemy)];
    for source in sources.into_iter().flatten() {
        if let Some(pending) = runtime.pending(source) {
            if scene == 0 || population == 0 || pending.world != world {
                return Err("Bard pending cast belongs to a different actual world".into());
            }
            match pending.aim {
                Aim::Hostile(key) | Aim::BeneficialEnemy(key) => validate_world_key(key, world)?,
                _ => {}
            }
            if source == Source::Player {
                let effective = knowledge::effective_level(career);
                let capture = pending.quote.capture;
                if !knowledge.knows(pending.quote.song)
                    || effective < crate::bard_catalog::definition(pending.quote.song).level
                    || capture.level > effective
                    || capture.main_bard != (career.main() == Some(Job::Bard))
                {
                    return Err("Bard player pending song lacks learned natural eligibility".into());
                }
            }
        }
    }
    // Finished Origin.source records deliberately are not traversed here. A
    // real finished song may survive the caster's death or a world transition.
    Ok(())
}
fn validate_world_key(key: Key, world: (u64, u64)) -> Result<(), String> {
    key.validate()?;
    if key.scene != 0 && (world.0 == 0 || world.1 == 0 || (key.scene, key.population) != world) {
        return Err("Bard world-bound life differs from actual scene/population".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bard_catalog::SongId,
        bard_effects::BuffTarget,
        bard_music::{self as music, Capture, Origin},
        pets::{Recipient, Target},
    };
    fn song(id: u16) -> SongId {
        SongId::new(id).unwrap()
    }
    fn capture(level: u8) -> Capture {
        Capture {
            main_bard: true,
            level,
            singing: 0,
            instrument_skill: 0,
            instrument: None,
            charisma: 50,
            ranks: [0; 9],
            magic_haste: 0,
            soul_voice: false,
            nightingale: false,
            troubadour: false,
            pianissimo: false,
        }
    }
    fn career() -> Career {
        Career::start_campaign_encounters(Job::Bard, crate::campaign::Campaign::SanDoria).unwrap()
    }
    fn adopted() -> (Book, Runtime, Field) {
        let (mut k, mut r, mut f) = (Book::default(), Runtime::default(), Field::default());
        k.adopt();
        r.adopt();
        f.adopt();
        (k, r, f)
    }
    fn records<'a>(k: &'a Book, r: &'a Runtime, f: &'a Field) -> Records<'a> {
        Records {
            knowledge: k,
            runtime: r,
            effects: f,
            career: career(),
            inventory: Bag::default(),
            storage: Storage::default(),
            scene: 17,
            population: 23,
        }
    }
    #[test]
    fn absent_records_add_no_predecessor_restrictions_and_adoption_is_atomic() {
        validate_definition().unwrap();
        let (k, r, f) = (Book::default(), Runtime::default(), Field::default());
        let absent = Records {
            career: Career::default(),
            scene: 0,
            population: 0,
            ..records(&k, &r, &f)
        };
        validate(absent).unwrap();
        assert!(!used(&k, &r, &f, absent.inventory, absent.storage));
        let (ak, ar, af) = adopted();
        for (k, r, f) in [
            (&ak, &r, &f),
            (&k, &ar, &f),
            (&k, &r, &af),
            (&ak, &ar, &f),
            (&ak, &r, &af),
            (&k, &ar, &af),
        ] {
            assert!(validate(records(k, r, f)).is_err());
        }
        let all = records(&ak, &ar, &af);
        validate(all).unwrap();
        assert!(validate(Records {
            career: Career::default(),
            ..all
        })
        .is_err());
        assert!(validate(Records {
            career: Career::start_campaign(Job::Bard, crate::campaign::Campaign::SanDoria).unwrap(),
            ..all
        })
        .is_err());
        // Merely owning empty adopted policies does not create world state.
        validate(Records {
            scene: 0,
            population: 0,
            ..all
        })
        .unwrap();
    }
    #[test]
    fn native_holdings_force_used_and_cannot_bypass_adoption_or_global_ownership() {
        let (k, r, f) = (Book::default(), Runtime::default(), Field::default());
        let mut inventory = Bag::default();
        assert!(inventory.add(bard_items::scroll(song(389)).unwrap(), 1));
        assert!(used(&k, &r, &f, inventory, Storage::default()));
        assert!(validate(Records {
            inventory,
            ..records(&k, &r, &f)
        })
        .is_err());
        let (k, r, f) = adopted();
        validate(Records {
            inventory,
            ..records(&k, &r, &f)
        })
        .unwrap();
        let artifact = crate::inventory::Item::decode(13857).unwrap();
        let mut inventory = Bag::default();
        let mut storage = Storage::default();
        assert!(inventory.add(artifact, 1));
        assert!(storage.transfer(&mut inventory, artifact, 1, 1, true));
        assert!(inventory.add(artifact, 1));
        assert!(validate(Records {
            inventory,
            storage,
            ..records(&k, &r, &f)
        })
        .is_err());
    }
    #[test]
    fn pending_requires_learned_natural_eligibility_but_allows_levelup() {
        let (mut k, mut r, f) = adopted();
        r.begin(
            Source::Player,
            (17, 23),
            music::quote(song(389), capture(1)).unwrap(),
            Aim::Party,
        )
        .unwrap();
        assert!(validate(records(&k, &r, &f)).is_err());
        k.learn(song(389)).unwrap();
        validate(records(&k, &r, &f)).unwrap();
        assert!(validate(Records {
            scene: 19,
            ..records(&k, &r, &f)
        })
        .is_err());
        let mut raised = career();
        let rules = crate::job_content::rules_for(raised).unwrap();
        let next = raised
            .progress(Job::Bard, rules)
            .unwrap()
            .next_level_xp
            .unwrap();
        raised.award(next, rules).unwrap();
        assert!(knowledge::effective_level(raised) > 1);
        validate(Records {
            career: raised,
            ..records(&k, &r, &f)
        })
        .unwrap();
        let mut impossible = Runtime::default();
        impossible.adopt();
        impossible
            .begin(
                Source::Player,
                (17, 23),
                music::quote(song(389), capture(7)).unwrap(),
                Aim::Party,
            )
            .unwrap();
        assert!(validate(records(&k, &impossible, &f)).is_err());
        let other =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        assert!(validate(Records {
            career: other,
            ..records(&k, &r, &f)
        })
        .is_err());
    }
    #[test]
    fn current_world_keys_and_enemy_binding_are_distinct_from_finished_origins() {
        let (k, mut r, mut f) = adopted();
        let caster = f.ensure_key(Target::Enemy(100), (17, 23)).unwrap();
        r.bind_enemy(caster).unwrap();
        let good = records(&k, &r, &f);
        validate(good).unwrap();
        assert!(validate(Records {
            population: 29,
            ..good
        })
        .is_err());
        assert!(validate(Records {
            scene: 0,
            population: 0,
            ..good
        })
        .is_err());
        let body = f
            .ensure_key(Target::Friendly(Recipient::Player), (17, 23))
            .unwrap();
        let q = music::quote(song(368), capture(7)).unwrap();
        f.apply_hostile(
            body,
            Origin {
                source: Source::Enemy(caster),
                serial: 1,
            },
            q,
            1,
        )
        .unwrap();
        r.retire_enemy(caster).unwrap();
        f.retire(caster);
        // Finished harmful work can legitimately outlive a departed caster.
        validate(Records {
            scene: 31,
            population: 37,
            ..records(&k, &r, &f)
        })
        .unwrap();
        validate(Records {
            scene: 0,
            population: 0,
            ..records(&k, &r, &f)
        })
        .unwrap();
        let hostile_pet = f
            .ensure_key(
                Target::Friendly(Recipient::HostilePet {
                    owner: 200,
                    generation: 2,
                }),
                (17, 23),
            )
            .unwrap();
        assert!(f.keys().any(|key| key == hostile_pet));
        assert!(validate(Records {
            scene: 31,
            population: 37,
            ..records(&k, &r, &f)
        })
        .is_err());
    }
    #[test]
    fn opaque_character_views_ignore_world_work_and_counters_but_keep_character_changes() {
        let (k, mut r, mut f) = adopted();
        let r_character = r.character();
        let f_character = f.character();
        let native = f.ensure_key(Target::Enemy(100), (17, 23)).unwrap();
        let hostile = f
            .ensure_key(
                Target::Friendly(Recipient::HostilePet {
                    owner: 100,
                    generation: 1,
                }),
                (17, 23),
            )
            .unwrap();
        r.bind_enemy(native).unwrap();
        r.begin(
            Source::Enemy(native),
            (17, 23),
            music::quote(song(389), capture(1)).unwrap(),
            Aim::EnemyParty,
        )
        .unwrap();
        f.apply_hostile(
            hostile,
            Origin {
                source: Source::Player,
                serial: 1,
            },
            music::quote(song(368), capture(7)).unwrap(),
            1,
        )
        .unwrap();
        f.sample_percent(50).unwrap();
        assert_eq!(r.character(), r_character);
        assert_eq!(f.character(), f_character);
        assert!(r.last_serial() > 0);
        assert_eq!(f.counters(), (2, 1));
        let mut world_r = r;
        let mut world_f = f;
        r.begin(
            Source::Player,
            (17, 23),
            music::quote(song(389), capture(1)).unwrap(),
            Aim::Party,
        )
        .unwrap();
        let pet = f
            .ensure_key(
                Target::Friendly(Recipient::PlayerPet { generation: 3 }),
                (17, 23),
            )
            .unwrap();
        assert_ne!(f.character(), f_character);
        f.apply_hostile(
            pet,
            Origin {
                source: Source::Enemy(native),
                serial: 2,
            },
            music::quote(song(421), capture(39)).unwrap(),
            1,
        )
        .unwrap();
        f.apply_beneficial(
            BuffTarget::Friendly(Recipient::Player),
            Origin {
                source: Source::Player,
                serial: 3,
            },
            music::quote(song(389), capture(1)).unwrap(),
        )
        .unwrap();
        assert_ne!(r.character(), r_character);
        // A revisited world progressed farther than the arriving character.
        // Its allocator streams must survive copying that character's state.
        world_r.interrupt(Source::Enemy(native));
        world_r
            .begin(
                Source::Enemy(native),
                (17, 23),
                music::quote(song(394), capture(3)).unwrap(),
                Aim::EnemyParty,
            )
            .unwrap();
        world_r.interrupt(Source::Enemy(native));
        world_r
            .begin(
                Source::Enemy(native),
                (17, 23),
                music::quote(song(399), capture(11)).unwrap(),
                Aim::EnemyParty,
            )
            .unwrap();
        world_f.ensure_key(Target::Enemy(101), (17, 23)).unwrap();
        world_f.ensure_key(Target::Enemy(102), (17, 23)).unwrap();
        for _ in 0..3 {
            world_f.sample_percent(50).unwrap();
        }
        let merged_r = world_r.with_player_from(&r);
        let merged_f = world_f.with_character_from(&f);
        assert_eq!(merged_r.character(), r.character());
        assert_eq!(merged_r.enemy_key(), world_r.enemy_key());
        assert_eq!(merged_f.character(), f.character());
        assert!(merged_f.keys().any(|key| key == native));
        assert!(merged_f.keys().any(|key| key == hostile));
        assert!(merged_f.keys().any(|key| key == pet));
        assert!(
            merged_r.last_serial() >= r.last_serial()
                && merged_r.last_serial() >= world_r.last_serial()
        );
        assert_eq!(merged_f.counters(), (4, 4));
        assert!(
            merged_f.counters().0 >= f.counters().0
                && merged_f.counters().1 >= world_f.counters().1
        );
        // Context is independent of comparison: the retained player pending
        // still needs actual earned learning before a live checkpoint is valid.
        assert!(validate(records(&k, &merged_r, &merged_f)).is_err());
    }
}
