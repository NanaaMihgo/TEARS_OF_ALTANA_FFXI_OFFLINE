//! Authored ordinary circle/return services, checked against owned identities
//! and inspected geometry. These poses are not claimed retail spawn coordinates.
use crate::{
    area::{Definition, Role},
    jobs::Job,
};
use glam::Vec3;
pub const SOURCE: &str = include_str!("../../../content/campaign/stars-world.txt");
#[derive(Clone, Copy, Debug)]
pub struct Arena {
    pub ordinal: u16,
    pub scene: u64,
    pub circle: u32,
    pub exit: u32,
    pub lobby: Vec3,
    pub circle_home: Vec3,
    pub arrival: Vec3,
    pub exit_home: Vec3,
    pub heading: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Opponent {
    pub job: Job,
    pub actor: u32,
    pub home: Vec3,
}
fn builtin() -> &'static (Vec<Arena>, Vec<Opponent>) {
    static DATA: std::sync::OnceLock<(Vec<Arena>, Vec<Opponent>)> = std::sync::OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE).expect("immutable Stars world"))
}
pub fn arenas() -> &'static [Arena] {
    &builtin().0
}
pub fn opponents() -> &'static [Opponent] {
    &builtin().1
}
fn parse(source: &str) -> Result<(Vec<Arena>, Vec<Opponent>), String> {
    let mut lines = source
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'));
    if lines.next() != Some("FFXI_STARS_WORLD 1")
        || lines.next()
            != Some(
                "policy keep-existing-actors lobby-circle-entry testimony-paid-at-admission checked-return no-refill no-client-coordinates solo-home-range48",
            )
    {
        return Err("Unknown Stars world revision".into());
    }
    let mut areas = Vec::new();
    let mut mobs = Vec::new();
    let n = |s: &str| -> Result<u32, String> {
        s.strip_prefix("0x")
            .map_or_else(|| s.parse(), |h| u32::from_str_radix(h, 16))
            .map_err(|_| "Invalid Stars world integer".into())
    };
    for l in lines {
        let f = l.split_whitespace().collect::<Vec<_>>();
        let v = |i: usize| -> Result<Vec3, String> {
            let a = |i: usize| {
                f[i].parse::<f32>()
                    .map_err(|_| "Invalid Stars pose".to_string())
            };
            let p = Vec3::new(a(i)?, a(i + 1)?, a(i + 2)?);
            if !p.is_finite() || p.abs().max_element() > 10000. {
                return Err("Unbounded Stars pose".into());
            }
            Ok(p)
        };
        if f.first() == Some(&"arena") && f.len() == 18 {
            let a = Arena {
                ordinal: u16::try_from(n(f[1])?).map_err(|_| "Invalid arena ordinal")?,
                scene: u64::from_str_radix(f[2], 16).map_err(|_| "Invalid Stars scene")?,
                circle: n(f[3])?,
                exit: n(f[4])?,
                lobby: v(5)?,
                circle_home: v(8)?,
                arrival: v(11)?,
                exit_home: v(14)?,
                heading: f[17].parse::<f32>().map_err(|_| "Invalid Stars heading")?,
            };
            let expected = match a.ordinal {
                139 => (0x252b522bafc04686, 0x0108b223, 0x0108b224),
                144 => (0x03e8c227488672ed, 0x010902db, 0x010902dc),
                146 => (0x294e4a17fa8580c9, 0x01092241, 0x01092242),
                _ => return Err("Unknown Stars arena".into()),
            };
            if (a.scene, a.circle, a.exit) != expected
                || !a.heading.is_finite()
                || a.heading.abs() > std::f32::consts::PI
                || areas.iter().any(|b: &Arena| a.ordinal == b.ordinal)
            {
                return Err("Invalid Stars arena identity".into());
            }
            areas.push(a);
        } else if f.first() == Some(&"maat") && f.len() == 6 {
            let j = match f[1] {
                "WAR" => Job::Warrior,
                "MNK" => Job::Monk,
                "WHM" => Job::WhiteMage,
                "BLM" => Job::BlackMage,
                "RDM" => Job::RedMage,
                "THF" => Job::Thief,
                _ => return Err("Unknown Stars opponent job".into()),
            };
            let actor = n(f[2])?;
            if actor != super::maat_actor(j) || mobs.iter().any(|o: &Opponent| o.job == j) {
                return Err("Invalid source-bound Maat identity".into());
            }
            mobs.push(Opponent {
                job: j,
                actor,
                home: v(3)?,
            });
        } else {
            return Err("Invalid Stars world row".into());
        }
    }
    if areas.len() != 3 || mobs.len() != 6 {
        return Err("Incomplete Stars world definition".into());
    }
    Ok((areas, mobs))
}
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
pub fn for_scene(scene: u64) -> Option<&'static Arena> {
    arenas().iter().find(|a| a.scene == scene)
}
pub fn for_job(job: Job) -> &'static Arena {
    arenas()
        .iter()
        .find(|a| a.ordinal == super::trial(job).ordinal)
        .expect("Stars arena")
}
pub fn opponent(job: Job) -> &'static Opponent {
    if job == Job::Bard {
        return &BARD_OPPONENT;
    }
    if job == Job::Ninja {
        return &NINJA_OPPONENT;
    }
    if job == Job::BlueMage {
        return &BLUE_OPPONENT;
    }
    if job == Job::Corsair {
        return &CORSAIR_OPPONENT;
    }
    if job == Job::Dancer {
        return &DANCER_OPPONENT;
    }
    if job == Job::Scholar {
        return &SCHOLAR_OPPONENT;
    }
    if job == Job::Summoner {
        return &SUMMONER_OPPONENT;
    }
    if job == Job::Dragoon {
        return &DRAGOON_OPPONENT;
    }
    if job == Job::Paladin {
        return &PALADIN_OPPONENT;
    }
    if job == Job::DarkKnight {
        return &DARK_KNIGHT_OPPONENT;
    }
    if job == Job::Ranger {
        return &RANGER_OPPONENT;
    }
    if job == Job::Beastmaster {
        return &BEASTMASTER_OPPONENT;
    }
    if job == Job::Samurai {
        return &SAMURAI_OPPONENT;
    }
    opponents()
        .iter()
        .find(|o| o.job == job)
        .expect("Stars opponent")
}
/// PLD stages its independent controller on the retained WAR arena actor/profile.
/// Existing area populations, source identities and saved positions stay intact.
pub const PALADIN_OPPONENT: Opponent = Opponent {
    job: Job::Paladin,
    actor: super::PALADIN_MAAT,
    home: Vec3::new(-156., 25.250616, 118.),
};
/// DRK has an independent controller on the already verified BLM body/pose.
pub const DARK_KNIGHT_OPPONENT: Opponent = Opponent {
    job: Job::DarkKnight,
    actor: super::DARK_KNIGHT_MAAT,
    home: Vec3::new(-152., 25.090384, 118.),
};
/// Source-verified WAR body, independent authored Ranger controller.
pub const RANGER_OPPONENT: Opponent = Opponent {
    job: Job::Ranger,
    actor: super::RANGER_MAAT,
    home: Vec3::new(-156., 25.250616, 118.),
};
/// Verified WAR body/profile, explicitly authored independent Samurai staging.
pub const SAMURAI_OPPONENT: Opponent = Opponent {
    job: Job::Samurai,
    actor: super::SAMURAI_MAAT,
    home: Vec3::new(-156., 25.250616, 118.),
};
/// Original WAR body, with a separately persisted Beastmaster controller.
pub const BEASTMASTER_OPPONENT: Opponent = Opponent {
    job: Job::Beastmaster,
    actor: super::BEASTMASTER_MAAT,
    home: Vec3::new(-156., 25.250616, 118.),
};
/// Retained WAR body with an independent, persisted Dragoon/wyvern controller.
pub const DRAGOON_OPPONENT: Opponent = Opponent {
    job: Job::Dragoon,
    actor: super::DRAGOON_MAAT,
    home: Vec3::new(-156., 25.250616, 118.),
};
/// Authored finite-avatar controller on the unchanged verified WAR body.
pub const SUMMONER_OPPONENT: Opponent = Opponent {
    job: Job::Summoner,
    actor: super::SUMMONER_MAAT,
    home: Vec3::new(-156., 25.250616, 118.),
};
/// Authored Blue Mage controller on the unchanged verified WAR body.
pub const BLUE_OPPONENT: Opponent = Opponent {
    job: Job::BlueMage,
    actor: super::BLUE_MAAT,
    home: Vec3::new(-156., 25.250616, 118.),
};
/// Authored Scholar controller on the unchanged verified WAR body.
pub const SCHOLAR_OPPONENT: Opponent = Opponent {
    job: Job::Scholar,
    actor: super::SCHOLAR_MAAT,
    home: Vec3::new(-156., 25.250616, 118.),
};
/// Authored Dancer controller on the unchanged verified WAR body.
pub const DANCER_OPPONENT: Opponent = Opponent {
    job: Job::Dancer,
    actor: super::DANCER_MAAT,
    home: Vec3::new(-156., 25.250616, 118.),
};
/// Authored Corsair controller on the unchanged verified WAR body.
pub const CORSAIR_OPPONENT: Opponent = Opponent {
    job: Job::Corsair,
    actor: super::CORSAIR_MAAT,
    home: Vec3::new(-156., 25.250616, 118.),
};
/// Authored Ninja controller on the unchanged verified WAR body.
pub const NINJA_OPPONENT: Opponent = Opponent {
    job: Job::Ninja,
    actor: super::NINJA_MAAT,
    home: Vec3::new(-156., 25.250616, 118.),
};
/// Authored Bard controller on the unchanged verified WAR body.
pub const BARD_OPPONENT: Opponent = Opponent {
    job: Job::Bard,
    actor: super::BARD_MAAT,
    home: Vec3::new(-156., 25.250616, 118.),
};
/// The camp's sixteen-metre leash would forfeit legal twenty-metre spell and
/// kiting positions in these rooms. This forty-eight-metre bound is authored.
pub fn home_range(scene: u64, id: u32) -> f32 {
    if opponents()
        .iter()
        .chain(std::iter::once(&PALADIN_OPPONENT))
        .chain(std::iter::once(&DARK_KNIGHT_OPPONENT))
        .chain(std::iter::once(&RANGER_OPPONENT))
        .chain(std::iter::once(&SAMURAI_OPPONENT))
        .chain(std::iter::once(&BEASTMASTER_OPPONENT))
        .chain(std::iter::once(&DRAGOON_OPPONENT))
        .chain(std::iter::once(&SUMMONER_OPPONENT))
        .chain(std::iter::once(&BARD_OPPONENT))
        .chain(std::iter::once(&NINJA_OPPONENT))
        .chain(std::iter::once(&BLUE_OPPONENT))
        .chain(std::iter::once(&CORSAIR_OPPONENT))
        .chain(std::iter::once(&DANCER_OPPONENT))
        .chain(std::iter::once(&SCHOLAR_OPPONENT))
        .any(|o| o.actor == id && for_job(o.job).scene == scene)
    {
        48.
    } else {
        crate::area_combat::HOME_RANGE
    }
}
pub fn validate_area(area: &Definition) -> Result<(), String> {
    let a = for_scene(area.binding().scene).ok_or("Not a Stars arena")?;
    if a.ordinal != area.binding().area_ordinal {
        return Err("Stars scene/ordinal mismatch".into());
    }
    for (id, role, p) in [
        (a.circle, Role::Interactable, a.circle_home),
        (a.exit, Role::Interactable, a.exit_home),
    ]
    .into_iter()
    .chain(
        opponents()
            .iter()
            .filter(|o| super::trial(o.job).ordinal == a.ordinal)
            .map(|o| (o.actor, Role::Hostile, o.home)),
    ) {
        if area
            .actor(id)
            .is_none_or(|actor| actor.role != role || actor.home.distance(p) > 0.015)
        {
            return Err(format!(
                "Missing or incompatible Stars service/opponent {id:#010x}"
            ));
        }
    }
    Ok(())
}
/// Required before the catalog enables quest acceptance or testimony drops.
/// Geometry and walking connections receive separate host checks.
pub fn validate_pack(areas: &[Definition]) -> Result<(), String> {
    use std::collections::BTreeSet;
    super::validate_definition()?;
    crate::maat::validate_definition()?;
    let mut ordinals = BTreeSet::new();
    for a in areas {
        if !ordinals.insert(a.binding().area_ordinal) {
            return Err("Stars catalog repeats an area identity".into());
        }
    }
    let area = |ordinal: u16| -> Result<&Definition, String> {
        let a = areas
            .iter()
            .find(|a| a.binding().area_ordinal == ordinal)
            .ok_or_else(|| format!("Stars requires area{ordinal}"))?;
        crate::landscapes::validate(a)?;
        if a.binding().entity_slot != 6720 + u32::from(ordinal) {
            return Err("Stars area uses an incompatible owned entity table".into());
        }
        crate::enemies::builtin()?.validate_area(a)?;
        Ok(a)
    };
    let actor = |ordinal, id, role| -> Result<(), String> {
        if area(ordinal)?.actor(id).is_none_or(|a| a.role != role) {
            return Err(format!(
                "Stars requires area{ordinal} actor{id:#010x} with role{role:?}"
            ));
        }
        Ok(())
    };
    actor(243, crate::limit_break::MAAT, Role::Interactable)?;
    area(140)?;
    for (ordinal, ids) in [
        (141, &[0x0108d053, 0x0108d056, 0x0108d071][..]),
        (142, &[0x0108e001, 0x0108e002, 0x0108e099, 0x0108e09b][..]),
    ] {
        for id in ids {
            actor(ordinal, *id, Role::Hostile)?;
        }
    }
    for source in super::SOURCES {
        actor(source.ordinal, source.actor, Role::Hostile)?;
    }
    actor(
        super::SUMMONER_SOURCE_ROW.ordinal,
        super::SUMMONER_SOURCE_ROW.actor,
        Role::Hostile,
    )?;
    actor(
        super::BARD_SOURCE_ROW.ordinal,
        super::BARD_SOURCE_ROW.actor,
        Role::Hostile,
    )?;
    actor(
        super::NINJA_SOURCE_ROW.ordinal,
        super::NINJA_SOURCE_ROW.actor,
        Role::Hostile,
    )?;
    actor(
        super::BLUE_SOURCE_ROW.ordinal,
        super::BLUE_SOURCE_ROW.actor,
        Role::Hostile,
    )?;
    actor(
        super::CORSAIR_SOURCE_ROW.ordinal,
        super::CORSAIR_SOURCE_ROW.actor,
        Role::Hostile,
    )?;
    actor(
        super::DANCER_SOURCE_ROW.ordinal,
        super::DANCER_SOURCE_ROW.actor,
        Role::Hostile,
    )?;
    actor(
        super::SCHOLAR_SOURCE_ROW.ordinal,
        super::SCHOLAR_SOURCE_ROW.actor,
        Role::Hostile,
    )?;
    for arena in arenas() {
        validate_area(area(arena.ordinal)?)?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paladin_uses_the_existing_arena_body_without_changing_population_identity() {
        let warrior = opponent(Job::Warrior);
        let paladin = opponent(Job::Paladin);
        assert_eq!(warrior.actor, paladin.actor);
        assert_eq!(warrior.home, paladin.home);
        assert_eq!(for_job(Job::Paladin).ordinal, 139);
        assert!(super::super::maat_matches(139, paladin.actor, Job::Paladin));
        assert!(!super::super::maat_matches(
            146,
            paladin.actor,
            Job::Paladin
        ));
        assert!(!super::super::maat_matches(
            139,
            paladin.actor,
            Job::DarkKnight
        ));
        let enemy = crate::enemies::builtin()
            .unwrap()
            .actor(paladin.actor)
            .unwrap();
        assert_eq!(enemy.hp, super::super::trial(Job::Paladin).hp);
        assert_eq!(enemy.base_exp, 0);
        assert_eq!(
            opponents().len(),
            6,
            "the source-bound world table is frozen"
        );
        assert!(opponents().iter().any(|row| row.actor == paladin.actor));
    }

    #[test]
    fn circle_intent_has_no_client_coordinate_or_reward_payload() {
        use crate::authority::{Command, Request};
        for command in [Command::UseStarsCircle, Command::MaatTransport] {
            let r = Request {
                sequence: 42,
                command,
            };
            let bytes = r.encode().unwrap();
            assert_eq!(Request::decode(&bytes).unwrap(), r);
            for at in 20..bytes.len() {
                let mut bad = bytes;
                bad[at] = 1;
                assert!(Request::decode(&bad).is_err(), "reserved byte{at}");
            }
        }
    }
    #[test]
    fn layout_is_complete_and_preserves_source_instance_identities() {
        assert!(parse(SOURCE).is_ok());
        assert!(parse(&SOURCE.replace("0x010902dc", "0x010902dd")).is_err());
        assert!(parse(&SOURCE.replace("maat THF", "maat RDM")).is_err());
        for j in Job::ALL {
            let a = for_job(j);
            assert_eq!(opponent(j).actor, super::super::maat_actor(j));
            assert!(a.arrival.distance(opponent(j).home) > 2.);
            assert_eq!(home_range(a.scene, opponent(j).actor), 48.);
            assert_eq!(
                home_range(42, opponent(j).actor),
                crate::area_combat::HOME_RANGE
            );
        }
    }
}
