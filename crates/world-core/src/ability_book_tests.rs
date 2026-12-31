//! The guard of the job abilities: every ability the engine's modules define
//! has the job, the level and the wait of LandSandBoat's `abilities` table
//! (compared with BG-Wiki's job pages; where the two differ the exception
//! below says so), and every ability the engine lacks is named here.
use crate::ability_wait::wait;
use crate::jobs::Job;
use std::collections::{BTreeMap, BTreeSet};

struct Row {
    job: Job,
    label: String,
    level: u8,
    /// Seconds.
    recast: u32,
    main_only: bool,
}

/// Abilities whose own number stays, and why.
const KEPT: [(&str, &str); 3] = [
    ("dismiss", "the engine's Dismiss has no wait"),
    ("deploy", "PUP1 writes ten seconds for LandSandBoat's five"),
    (
        "retrieve",
        "PUP1 writes ten seconds for LandSandBoat's five",
    ),
];

/// What LandSandBoat marks main job only beside the SP abilities (level 0 in
/// its table), the merits and the jobs' second SP abilities (level 96).
const MAIN_ONLY: [&str; 13] = [
    "afflatussolace",
    "afflatusmisery",
    "composure",
    "conspirator",
    "bully",
    "velocityshot",
    "yonin",
    "innin",
    "callwyvern",
    "dismiss",
    "spiritlink",
    // Merits, which only the main job has.
    "battuta",
    "rayke",
];

/// Abilities the engine does not have (docs/STATUS.md, "Job abilities").
const MISSING: [&str; 44] = [
    "divinecaress",
    "cascade",
    "bully",
    "larceny",
    "sepulcher",
    "intervene",
    "arcanecrest",
    "scarletdelirium",
    "soulenslavement",
    "spur",
    "runwild",
    "unleash",
    "tenuto",
    "marcato",
    "clarioncall",
    "bountyshot",
    "decoyshot",
    "hamanoha",
    "yaegasumi",
    "mikage",
    "dragonbreaker",
    "steadywing",
    "smitingbreath",
    "restoringbreath",
    "efflux",
    "unbridledlearning",
    "unbridledwisdom",
    "coursersroll",
    "blitzersroll",
    "misersroll",
    "companionsroll",
    "cuttingcards",
    "crookedcards",
    "tacticalswitch",
    "headyartifice",
    "climacticflourish",
    "featherstep",
    "strikingflourish",
    "ternaryflourish",
    "libra",
    "immanence",
    "caperemissarius",
    "collimatedfervor",
    "sange",
];

fn key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

/// Every ability the modules define in a table of their own.
fn rows() -> Vec<Row> {
    let mut out = Vec::new();
    let mut add = |job: Job, label: &str, level: u8, ticks: u32, main_only: bool| {
        out.push(Row {
            job,
            label: label.into(),
            level,
            recast: wait(label, ticks) / 60,
            main_only,
        })
    };
    for d in crate::job_abilities::catalog() {
        add(d.job, d.label, d.level, d.recast.into(), false);
    }
    for a in crate::special_abilities::Ability::ALL {
        add(
            a.job(),
            a.label(),
            1,
            crate::special_abilities::RECAST,
            true,
        );
    }
    for a in crate::support_abilities::Ability::EVERY {
        let e = crate::support_abilities::entry(a);
        add(a.job(), a.label(), e.level, e.recast.into(), e.main_only);
    }
    for t in crate::thf_toolkit::Thf::ABILITY {
        let e = crate::thf_toolkit::entry(t);
        add(Job::Thief, t.label(), e.level, e.recast.into(), false);
    }
    for a in crate::party_abilities::Ability::ALL {
        add(
            a.job(),
            a.name(),
            a.required_level(),
            a.recast().into(),
            false,
        );
    }
    macro_rules! table {
        ($module:ident, $job:expr, $main:expr) => {
            for a in crate::$module::Ability::EVERY {
                let d = a.definition();
                add($job, d.label, d.level, d.recast, $main(a));
            }
        };
    }
    table!(paladin, Job::Paladin, |a| a
        == crate::paladin::Ability::Invincible);
    table!(dark_knight, Job::DarkKnight, |a| a
        == crate::dark_knight::Ability::BloodWeapon);
    {
        use crate::ranger::Ability as A;
        for a in A::EVERY {
            let d = a.definition();
            let main = matches!(a, A::EagleEyeShot | A::VelocityShot);
            add(Job::Ranger, d.label, d.level, d.recast, main);
        }
    }
    {
        use crate::samurai::Ability as A;
        for a in A::EVERY {
            let d = a.definition();
            let main = a == A::MeikyoShisui;
            add(Job::Samurai, d.label, a.level(), d.recast, main);
        }
    }
    {
        use crate::dragoon::Ability as A;
        for a in A::EVERY {
            let d = a.definition();
            let main = matches!(
                a,
                A::SpiritSurge | A::CallWyvern | A::Dismiss | A::SpiritLink
            );
            add(Job::Dragoon, d.label, d.level, d.recast, main);
        }
    }
    table!(beastmaster, Job::Beastmaster, |a| a
        == crate::beastmaster::Ability::Familiar);
    for a in crate::post75_abilities::Ability::ALL {
        let d = a.definition();
        add(
            d.job,
            d.label,
            d.level,
            u32::from(d.recast) * 60,
            a.main_only(),
        );
    }
    for a in crate::job_kit::Ability::ALL {
        let d = a.definition();
        add(d.job, d.label, d.level, u32::from(d.recast) * 60, false);
    }
    for r in crate::expansion_runtime::ROWS {
        add(r.job, r.name, r.level, r.recast * 60, !r.support);
    }
    {
        use crate::puppetmaster::Ability as A;
        for a in A::ALL {
            let recast = a.recast(Default::default());
            add(
                Job::Puppetmaster,
                a.label(),
                a.level(),
                recast,
                a == A::Overdrive,
            );
        }
    }
    out
}

/// Every module's abilities have the job, the level, the wait and the main
/// job mark of the table.
#[test]
fn every_ability_has_the_job_level_and_recast_of_the_table() {
    let lsb = crate::lsb_battle::tables();
    let mut by_name = BTreeMap::new();
    for r in &lsb.abilities {
        by_name.entry(key(r.name)).or_insert(r);
    }
    let rows = rows();
    assert!(rows.len() > 170, "{}", rows.len());
    let mut wrong = Vec::new();
    for r in &rows {
        let k = key(&r.label);
        let Some(row) = by_name.get(&k) else {
            wrong.push(format!("{}: not in the table", r.label));
            continue;
        };
        if row.job != r.job as u8 {
            wrong.push(format!("{}: job {} not {:?}", r.label, row.job, r.job));
        }
        if row.level.max(1) != r.level.max(1) {
            wrong.push(format!("{}: level {} not {}", r.label, r.level, row.level));
        }
        let kept = KEPT.iter().any(|(name, _)| *name == k);
        if u32::from(row.recast) != r.recast && !kept {
            wrong.push(format!(
                "{}: recast {} not {}",
                r.label, r.recast, row.recast
            ));
        }
        let main = row.level == 0 || row.level == 96 || MAIN_ONLY.contains(&k.as_str());
        // A luopan needs the main job, so all of Geomancer's here do.
        if main != r.main_only && r.job != Job::Geomancer {
            wrong.push(format!("{}: main only {}", r.label, r.main_only));
        }
        assert!(
            !MISSING.contains(&k.as_str()),
            "{} is no longer missing",
            r.label
        );
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The missing abilities are real ones, and no ability of the table's jobs is
/// absent without being named.
#[test]
fn every_ability_of_the_table_is_present_or_named_as_missing() {
    let lsb = crate::lsb_battle::tables();
    let have: BTreeSet<_> = rows().iter().map(|r| key(&r.label)).collect();
    // Abilities other modules hold outside a table: steps, rolls, arts, runes,
    // pet commands and what a menu category is called.
    const ELSEWHERE: &str = "
        steal despoil feint assassinscharge warriorscharge tomahawk mantra
        formlessstrikes footwork chiblast counterstance martyr devotion
        soulvoice nightingale troubadour pianissimo mijingakure yonin innin
        astralflow assault retreat release elementalsiphon avatarsfavor
        bloodpactrage bloodpactward azurelore chainaffinity burstaffinity
        diffusion phantomroll doubleup snakeeye fold randomdeal wildcard
        quickdraw fightersroll monksroll healersroll wizardsroll warlocksroll
        roguesroll gallantsroll chaosroll beastroll choralroll huntersroll
        samurairoll ninjaroll drachenroll evokersroll magussroll corsairsroll
        puppetroll dancersroll scholarsroll boltersroll castersroll
        tacticiansroll alliesroll avengersroll naturalistsroll runeistsroll
        cooldown trance drainsamba drainsambaii drainsambaiii aspirsamba
        aspirsambaii curingwaltz curingwaltzii curingwaltziii curingwaltziv
        curingwaltzv divinewaltz divinewaltzii chocobojig quickstep boxstep
        desperateflourish violentflourish wildflourish tabularasa lightarts
        darkarts modusveritas penury rapture parsimony ebullience ignis gelus
        flabra tellus sulpor unda lux tenebrae sambas waltzes jigs steps
        flourishesi flourishesii flourishesiii stratagems runeenchantment
        effusion ward fight heel leave stay ready petcommands convergence
        mantra";
    let elsewhere: BTreeSet<_> = ELSEWHERE.split_whitespace().collect();
    let mut names = BTreeSet::new();
    let mut lost = Vec::new();
    for r in lsb.abilities.iter().filter(|r| (1..=22).contains(&r.job)) {
        let k = key(r.name);
        names.insert(k.clone());
        // The jugs' ready moves, the Blood Pacts and the elemental shots.
        let pet = r.job == Job::Beastmaster as u8 && matches!(r.level, 25 | 26) && r.recast < 5
            || r.job == Job::Summoner as u8 && matches!(r.recast, 0 | 60)
            || k.ends_with("shot") && r.recast == 1
            || r.job == Job::Bard as u8 && r.level == 25;
        if !pet && !have.contains(&k) && !elsewhere.contains(k.as_str()) && !MISSING.contains(&&*k)
        {
            lost.push(format!("{} ({}, {})", r.name, r.job, r.level));
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
    for m in MISSING {
        assert!(names.contains(m), "{m} is not in the table");
    }
}
