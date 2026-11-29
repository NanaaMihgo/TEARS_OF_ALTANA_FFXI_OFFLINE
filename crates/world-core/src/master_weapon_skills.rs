//! The ten derived cap-tier ("master") weapon skills, one per family.
//!
//! Each ordinary family already carries a shipped source-bound row, an authored
//! second-tier row and an authored quested row in
//! [`crate::weapon_skill_unlocks`]. This table adds the single cap-tier row that
//! the family's own combat skill unlocks at level 75, so that a fully trained
//! main job has one more weapon skill to spend its TP on.
//!
//! Every row is **derived**: it is earned by the family's combat skill crossing
//! its authored threshold and nothing else. There is no fee, no station step, no
//! earned bit, no book, no record and no save or journal revision. This is the
//! same shape as [`crate::weapon_skill_unlocks::Kind::Ordinary`] and
//! [`crate::legacy_weapon_skills`], which is why
//! [`crate::weapon_skills::identity`] keeps reading only its own eight
//! source-bound rows and no frozen extent moves.
//!
//! Every name below is an authored placeholder in the reserved own-skill block
//! `42050-42059`. This project owns only a 256-ordinal weapon-skill name table and
//! it is not enumerated offline, so no row here asserts a retail name, ordinal,
//! quest or NPC, and no row claims an additional effect.
use crate::melee_skills::Skill;
use crate::weapon_skills::{self, Definition, Id, TpAxis};

pub const SOURCE: &str = include_str!("../content/campaign/master-weapon-skills.txt");
/// Reserved authored skill-id block the ten rows occupy, one per family.
pub const ID_BASE: u16 = 42_050;
pub const ROWS: usize = 10;
/// Master rows unlock only at the earned main-job cap.
pub const LEVEL: u8 = 75;

/// The closed set, one row per family in family order.
pub const EVERY: [Id; ROWS] = [
    Id::MasterHandToHand,
    Id::MasterDagger,
    Id::MasterSword,
    Id::MasterGreatSword,
    Id::MasterAxe,
    Id::MasterGreatAxe,
    Id::MasterScythe,
    Id::MasterPolearm,
    Id::MasterClub,
    Id::MasterStaff,
];

pub struct Row {
    pub family: Skill,
    /// Whole skill units the row needs, matching `melee_skills::State::effective`.
    pub threshold: u16,
}

const TABLES: [Row; ROWS] = [
    Row {
        family: Skill::HandToHand,
        threshold: 270,
    },
    Row {
        family: Skill::Dagger,
        threshold: 265,
    },
    Row {
        family: Skill::Sword,
        threshold: 245,
    },
    Row {
        family: Skill::GreatSword,
        threshold: 250,
    },
    Row {
        family: Skill::Axe,
        threshold: 265,
    },
    Row {
        family: Skill::GreatAxe,
        threshold: 270,
    },
    Row {
        family: Skill::Scythe,
        threshold: 250,
    },
    Row {
        family: Skill::Polearm,
        threshold: 235,
    },
    Row {
        family: Skill::Club,
        threshold: 250,
    },
    Row {
        family: Skill::Staff,
        threshold: 235,
    },
];

const LABELS: [&str; ROWS] = [
    "H2H Mastery",
    "Dagger Mastery",
    "Sword Mastery",
    "Great Sword Mastery",
    "Axe Mastery",
    "Great Axe Mastery",
    "Scythe Mastery",
    "Polearm Mastery",
    "Club Mastery",
    "Staff Mastery",
];

const DEFINITIONS: [Definition; ROWS] = [
    damage(5, [320, 320, 0, 0, 0, 0, 0], [1250, 1750, 2250]),
    accuracy(5, [0, 350, 0, 350, 0, 0, 0], [0, 15, 30]),
    damage(4, [300, 0, 0, 0, 0, 0, 0], [1750, 2000, 2500]),
    damage(3, [400, 0, 0, 0, 0, 0, 0], [2000, 2250, 2500]),
    damage(4, [350, 0, 0, 0, 0, 0, 0], [1500, 1750, 2000]),
    damage(3, [350, 0, 250, 0, 0, 0, 0], [1750, 2000, 2500]),
    damage(4, [350, 0, 0, 0, 0, 0, 0], [1750, 2000, 2250]),
    damage(4, [350, 250, 0, 0, 0, 0, 0], [1500, 1750, 2000]),
    accuracy(3, [0, 0, 0, 0, 0, 350, 0], [0, 15, 30]),
    damage(3, [250, 0, 0, 0, 0, 250, 0], [1750, 2000, 2500]),
];

const fn damage(hits: u8, wsc: [u16; 7], ftp: [u16; 3]) -> Definition {
    Definition {
        hits,
        tp_axis: TpAxis::Damage,
        effect: None,
        wsc,
        ftp,
        accuracy: [0; 3],
    }
}

const fn accuracy(hits: u8, wsc: [u16; 7], bonus: [i16; 3]) -> Definition {
    Definition {
        hits,
        tp_axis: TpAxis::Accuracy,
        effect: None,
        wsc,
        ftp: [1000; 3],
        accuracy: bonus,
    }
}

pub fn index(id: Id) -> Option<usize> {
    EVERY.iter().position(|v| *v == id)
}
pub fn from_id(id: u16) -> Option<Id> {
    EVERY.into_iter().find(|v| v.id() == id)
}
pub fn row(id: Id) -> &'static Row {
    &TABLES[index(id).expect("validated master weapon skill row")]
}
pub fn label(id: Id) -> &'static str {
    LABELS[index(id).expect("validated master weapon skill row")]
}
pub fn family(id: Id) -> Skill {
    row(id).family
}
/// Whole skill units, matching `State::effective`; raw skill uses tenths.
pub fn threshold(id: Id) -> u16 {
    row(id).threshold
}
pub fn definition(id: Id) -> &'static Definition {
    &DEFINITIONS[index(id).expect("validated master weapon skill row")]
}
/// Open to every job whose own frozen rank for the family is non-zero at the
/// earned cap. No new job table is authored for these rows.
pub fn permitted(id: Id, job: crate::jobs::Job) -> bool {
    crate::melee_skills::cap(job, LEVEL, family(id)) > 0
}

pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

fn parse(text: &str) -> Result<Vec<(Skill, u16)>, String> {
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("FFXI_MASTER_WEAPON_SKILLS 1") {
        return Err("Unknown master weapon skill header".into());
    }
    let mut rows: Vec<(Skill, u16)> = Vec::new();
    let mut record = false;
    for line in lines.filter(|l| !l.is_empty()) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields[0] {
            "record" => {
                if fields
                    != [
                        "record",
                        "MST1",
                        "revision1",
                        "derived-not-granted",
                        "authored-placeholders",
                        "no-state",
                        "no-new-rng",
                    ]
                {
                    return Err("Unknown master weapon skill record".into());
                }
                record = true;
            }
            "policy" => {}
            "skill" => {
                if !record {
                    return Err("Master weapon skill rows precede the record".into());
                }
                // skill master <family> <id> <threshold> hits<N> <axis>TP <WSC..> fTP<a-b-c> [bonus]
                if fields.len() < 8 || fields[1] != "master" {
                    return Err("Malformed master weapon skill row".into());
                }
                let family = family_from_key(fields[2])
                    .ok_or_else(|| format!("Unknown master weapon skill family {}", fields[2]))?;
                let id: u16 = fields[3]
                    .parse()
                    .map_err(|_| "Malformed master weapon skill id".to_string())?;
                let threshold: u16 = fields[4]
                    .parse()
                    .map_err(|_| "Malformed master weapon skill threshold".to_string())?;
                let Some(slot) = EVERY.iter().position(|v| v.id() == id) else {
                    return Err(format!(
                        "Master weapon skill id {id} is not in the closed set"
                    ));
                };
                if TABLES[slot].family != family {
                    return Err(format!("Master weapon skill {id} has the wrong family"));
                }
                if TABLES[slot].threshold != threshold {
                    return Err(format!("Master weapon skill {id} has the wrong threshold"));
                }
                if !fields[5].starts_with("hits") {
                    return Err("Malformed master weapon skill hit count".into());
                }
                let hits: u8 = fields[5][4..]
                    .parse()
                    .map_err(|_| "Malformed master weapon skill hit count".to_string())?;
                let axis = if fields[6] == "damageTP" {
                    TpAxis::Damage
                } else if fields[6] == "accuracyTP" {
                    TpAxis::Accuracy
                } else {
                    return Err("Unknown master weapon skill TP axis".into());
                };
                if DEFINITIONS[slot].hits != hits {
                    return Err(format!("Master weapon skill {id} has the wrong hit count"));
                }
                if DEFINITIONS[slot].tp_axis != axis {
                    return Err(format!("Master weapon skill {id} has the wrong TP axis"));
                }
                // The remaining tokens are the WSC pairs and the fTP triple; they
                // are cross-checked against the runtime table so a hand-edited
                // source line cannot silently disagree with combat.
                let wsc = parse_wsc(&fields[7..])?;
                if wsc != DEFINITIONS[slot].wsc {
                    return Err(format!("Master weapon skill {id} has the wrong WSC"));
                }
                let ftp = parse_ftp(&fields[7..])?;
                if ftp != DEFINITIONS[slot].ftp {
                    return Err(format!("Master weapon skill {id} has the wrong fTP"));
                }
                rows.push((family, threshold));
            }
            other => return Err(format!("Unknown master weapon skill directive {other}")),
        }
    }
    if rows.len() != ROWS {
        return Err("Master weapon skill table is incomplete".into());
    }
    for (i, row) in rows.iter().enumerate() {
        if row.0 != TABLES[i].family || row.1 != TABLES[i].threshold {
            return Err("Master weapon skill rows are out of order".into());
        }
    }
    Ok(rows)
}

fn parse_wsc(tokens: &[&str]) -> Result<[u16; 7], String> {
    let mut wsc = [0u16; 7];
    for token in tokens {
        let Some(open) = token.find(char::is_numeric) else {
            continue;
        };
        let (key, value) = token.split_at(open);
        let Some(attribute) = attribute_index(key) else {
            continue;
        };
        wsc[attribute] = value
            .parse()
            .map_err(|_| format!("Malformed master weapon skill WSC value {value}"))?;
    }
    Ok(wsc)
}

fn parse_ftp(tokens: &[&str]) -> Result<[u16; 3], String> {
    for token in tokens {
        let Some(rest) = token.strip_prefix("fTP") else {
            continue;
        };
        // A single value is the flat `fTP1000` spelling the unlock rows use; it
        // means one coefficient across all three TP tiers.
        let parts: Vec<&str> = rest.split('-').collect();
        let mut ftp = [0u16; 3];
        match parts.len() {
            1 => {
                let value: u16 = parts[0]
                    .parse()
                    .map_err(|_| format!("Malformed master weapon skill fTP value {}", parts[0]))?;
                ftp = [value; 3];
            }
            3 => {
                for (slot, part) in parts.iter().enumerate() {
                    ftp[slot] = part
                        .parse()
                        .map_err(|_| format!("Malformed master weapon skill fTP value {part}"))?;
                }
            }
            _ => return Err("Master weapon skill fTP needs one or three tiers".into()),
        }
        return Ok(ftp);
    }
    Err("Master weapon skill row has no fTP".into())
}

fn attribute_index(key: &str) -> Option<usize> {
    match key {
        "STR" => Some(0),
        "DEX" => Some(1),
        "VIT" => Some(2),
        "AGI" => Some(3),
        "INT" => Some(4),
        "MND" => Some(5),
        "CHR" => Some(6),
        _ => None,
    }
}

fn family_key(skill: Skill) -> &'static str {
    match skill {
        Skill::HandToHand => "h2h",
        Skill::Dagger => "dagger",
        Skill::Sword => "sword",
        Skill::GreatSword => "greatsword",
        Skill::Axe => "axe",
        Skill::GreatAxe => "greataxe",
        Skill::Scythe => "scythe",
        Skill::Polearm => "polearm",
        Skill::Club => "club",
        Skill::Staff => "staff",
        _ => "unsupported",
    }
}

fn family_from_key(key: &str) -> Option<Skill> {
    TABLES
        .iter()
        .map(|r| r.family)
        .find(|family| family_key(*family) == key)
}

/// Cross-check the authored policy against the runtime tables and the real
/// level-75 family caps that make each row reachable.
pub fn validate_runtime() -> Result<(), String> {
    validate_definition()?;
    for id in EVERY {
        let threshold = threshold(id);
        let family = family(id);
        if !crate::jobs::Job::ALL
            .into_iter()
            .any(|job| crate::melee_skills::cap(job, LEVEL, family) >= threshold)
        {
            return Err(format!(
                "Master weapon skill {} is unreachable at level {LEVEL}",
                label(id)
            ));
        }
        let ordinary = crate::weapon_skill_unlocks::EVERY
            .into_iter()
            .find(|row| {
                crate::weapon_skill_unlocks::kind(*row)
                    == crate::weapon_skill_unlocks::Kind::Ordinary
                    && crate::weapon_skill_unlocks::family(*row) == family
            })
            .ok_or("Master weapon skill family has no ordinary tier")?;
        if threshold <= crate::weapon_skill_unlocks::threshold(ordinary) {
            return Err(format!(
                "Master weapon skill {} is not above the ordinary tier",
                label(id)
            ));
        }
        let definition = definition(id);
        if definition.effect.is_some() || definition.hits == 0 {
            return Err(format!("Master weapon skill {} is malformed", label(id)));
        }
        if !weapon_skills::Id::ALL
            .into_iter()
            .all(|other| other.name() != id.name())
        {
            return Err(format!("Master weapon skill {} collides", label(id)));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::Job;

    #[test]
    fn master_table_is_complete_bounded_and_ordered() {
        validate_runtime().unwrap();
        assert_eq!(EVERY.len(), ROWS);
        for (i, id) in EVERY.into_iter().enumerate() {
            assert_eq!(usize::from(id.id() - ID_BASE), i, "{id:?}");
            assert_eq!(index(id), Some(i));
            assert_eq!(from_id(id.id()), Some(id));
            assert_eq!(row(id).family, TABLES[i].family);
            assert_eq!(definition(id).hits, DEFINITIONS[i].hits);
        }
        // Nothing may claim an effect, and the block must not overlap the
        // twenty unlock rows or the six merit rows.
        assert!(EVERY.into_iter().all(|id| definition(id).effect.is_none()));
        assert!(weapon_skills::Id::ALL
            .into_iter()
            .all(|id| index(id).is_none()));
        assert!(crate::weapon_skill_unlocks::EVERY
            .into_iter()
            .all(|id| index(id).is_none()));
        assert!(crate::merit_weapon_skills::EVERY
            .into_iter()
            .all(|id| index(id).is_none()));
    }

    #[test]
    fn master_rows_are_reachable_and_above_the_ordinary_tier() {
        // Each threshold must sit at or under the primary job's own level-75 cap
        // for the family, otherwise the row could never be earned.
        let cases = [
            (Id::MasterHandToHand, Job::Monk, 276),
            (Id::MasterDagger, Job::Thief, 269),
            (Id::MasterSword, Job::Warrior, 250),
            (Id::MasterGreatSword, Job::Warrior, 256),
            (Id::MasterAxe, Job::Warrior, 269),
            (Id::MasterGreatAxe, Job::Warrior, 276),
            (Id::MasterScythe, Job::Warrior, 256),
            (Id::MasterPolearm, Job::Warrior, 240),
            (Id::MasterClub, Job::WhiteMage, 256),
            (Id::MasterStaff, Job::BlackMage, 240),
        ];
        for (id, job, cap) in cases {
            let family = family(id);
            assert_eq!(
                crate::melee_skills::cap(job, LEVEL, family),
                cap,
                "{id:?} primary cap"
            );
            assert!(threshold(id) <= cap, "{id:?} is unreachable");
            assert!(permitted(id, job), "{id:?} must be open to {job:?}");
        }
        // A job with no native rank in the family never earns the row.
        assert!(!permitted(Id::MasterGreatSword, Job::Thief));
        assert!(!permitted(Id::MasterHandToHand, Job::BlackMage));
    }

    /// The derived rows must not pick up a later gate on the way to the
    /// executor: the unlock book and the merit pack both answer `None` for an id
    /// they do not own, so `weapon_skill_blocker` reduces to ordinary
    /// eligibility and nothing else.
    #[test]
    fn master_rows_add_no_unlock_or_merit_gate() {
        let book = crate::weapon_skill_unlocks::Book::default();
        let pack = crate::merit_weapon_skills::Context::default();
        let career = crate::jobs::Career::default();
        for id in EVERY {
            assert_eq!(crate::weapon_skill_unlocks::unlock_blocker(book, id), None);
            assert_eq!(
                crate::merit_weapon_skills::use_blocker(career, pack, Default::default(), id),
                None
            );
            // The station step is never offered for a derived row, and says so.
            assert_eq!(
                crate::weapon_skill_unlocks::learn_reason(
                    career,
                    crate::melee_skills::State::default(),
                    book,
                    0,
                    id
                ),
                Some("This weapon skill is earned by combat skill, not awakened")
            );
        }
    }

    #[test]
    fn master_rows_resolve_through_the_shared_weapon_skill_dispatch() {
        for id in EVERY {
            assert_eq!(weapon_skills::definition(id).hits, definition(id).hits);
            assert_eq!(id.family(), family(id));
            assert_eq!(id.name(), label(id));
            assert_eq!(id.required_skill(), threshold(id));
            assert!(weapon_skills::Id::from_id(id.id()).is_ok());
        }
        // The eight frozen source-bound rows keep their own labels, so the new
        // table cannot shadow them.
        assert_eq!(Id::RagingFists.name(), "Raging Fists");
        assert_eq!(Id::TrueStrike.name(), "True Strike");
    }
}
