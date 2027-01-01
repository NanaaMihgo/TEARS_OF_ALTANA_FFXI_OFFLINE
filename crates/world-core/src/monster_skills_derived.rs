//! The TP moves of every monster family the engine's own table
//! (`content/campaign/monster-skills.tsv`) does not author.
//!
//! A species outside that table takes the first skill list LandSandBoat's
//! mob template of its name gives it (`content/lsb/mob-skill-list-templates.tsv`,
//! `mob-skill-lists.tsv`), and each skill of the list becomes a move from
//! LandSandBoat's data: its animation, range and readying time
//! (`mob-skills.tsv`) and what its script does (`mob-skill-moves.tsv`: the
//! damage kind, hits, fTP, breath values and the first literal effect).
//!
//! **ENGINE-AUTHORED** where LandSandBoat's formulas are not data: a
//! physical move is one of the monster's melee hits scaled by fTP times
//! hits (100 to 400 %), a magical one its authored damage scaled by fTP, a
//! heal a tenth of its HP; an effect the engine has no status for is left
//! out, and a move left with neither damage nor effect is not used. A
//! bomb's Self-Destruct (`self-destruct_*`) is the explosion it is: fire
//! damage of a third of the HP the bomb has left to everyone within
//! [`BLAST_RADIUS`] yalms of it, and the bomb dies. (LandSandBoat's lists give
//! it to the bombs; a bomb cluster's, which its script picks by the bombs
//! left, is in none of them, so a cluster does not use it.) The
//! names are LandSandBoat's script names in title case, a family suffix
//! dropped where the unsuffixed script exists. These moves have no body
//! clips of their own (`asset_cache::monster_skill_motions` bakes the
//! authored families') and the game recipe does not bake their effect
//! files (`action_effects derivedskills` does; the result is too large for
//! the viewer's action caches), so they show in the log and in their
//! results only.
use super::{Effect, Kind, Move, NameSource, Potency, Status};
use std::collections::BTreeMap;

pub const MOVES: &str = include_str!("../content/lsb/mob-skill-moves.tsv");
const HEADER: &str =
    "script\tdamage\thits\tftp\tmultiplier\tcap\tdrain\tkind\teffect\tpower\ttick\tmin\tmax";
/// Whether `family` is a derived one (`lsb:<list>`).
pub fn is(family: &str) -> bool {
    family.starts_with("lsb:")
}
/// The basis every derived move carries.
pub const BASIS: &str = "lsb-derived";
/// ENGINE-AUTHORED: a derived heal restores this share of the user's HP.
const HEAL_PERCENT: u16 = 10;
/// ENGINE-AUTHORED: how far a bomb's Self-Destruct reaches, in yalms (the
/// game's choice, as its third of the bomb's HP; LandSandBoat's reach is 20).
pub const BLAST_RADIUS: u8 = 10;
/// Whether LandSandBoat script `name` is a bomb's Self-Destruct.
fn explodes(name: &str) -> bool {
    name.starts_with("self-destruct_")
}
/// ENGINE-AUTHORED bounds of a derived poison's HP per tick.
const POISON_MAX: u16 = 25;

struct Row {
    damage: &'static str,
    hits: f32,
    ftp: f32,
    multiplier: f32,
    cap: u32,
    drain: bool,
    kind: &'static str,
    effect: &'static str,
    power: u32,
    min: u32,
}

fn rows() -> Result<BTreeMap<&'static str, Row>, String> {
    let mut lines = MOVES
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some(HEADER) {
        return Err("mob skill moves header".into());
    }
    let mut out = BTreeMap::new();
    for line in lines {
        let f: Vec<&'static str> = line.split('\t').collect();
        let bad = || format!("mob skill moves row: {line}");
        if f.len() != 13 {
            return Err(bad());
        }
        let num = |s: &str| -> Result<f32, String> {
            if s == "-" {
                Ok(0.)
            } else {
                s.parse().map_err(|_| bad())
            }
        };
        let row = Row {
            damage: f[1],
            hits: num(f[2])?,
            ftp: num(f[3])?,
            multiplier: num(f[4])?,
            cap: num(f[5])? as u32,
            drain: match f[6] {
                "drain" => true,
                "-" => false,
                _ => return Err(bad()),
            },
            kind: f[7],
            effect: f[8],
            power: num(f[9])? as u32,
            min: num(f[11])? as u32,
        };
        if !matches!(
            row.damage,
            "physical" | "magical" | "breath" | "heal" | "none"
        ) || !matches!(row.kind, "status" | "gaze" | "buff" | "-")
            || out.insert(f[0], row).is_some()
        {
            return Err(bad());
        }
    }
    Ok(out)
}

/// The engine's effect of LandSandBoat's `xi.effect` name, if it has one.
fn effect(name: &str) -> Option<Effect> {
    use crate::friendly_afflictions::Effect as A;
    Some(match name {
        "poison" => Effect::Affliction(A::Poison),
        "paralysis" => Effect::Affliction(A::Paralyze),
        "blindness" => Effect::Affliction(A::Blind),
        "silence" => Effect::Affliction(A::Silence),
        n => Effect::Status(
            *Status::ALL
                .iter()
                .find(|s| s.session() && s.lsb_name() == n)?,
        ),
    })
}

/// A script name as the client writes a move ("head_butt" → "Head Butt").
fn title(script: &str) -> String {
    script
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_ascii_uppercase().to_string() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The move of LandSandBoat skill `s` for `family`, or `None` when the
/// engine cannot express it.
fn derive(
    family: &'static str,
    s: &crate::lsb_battle::MobSkill,
    rows: &BTreeMap<&'static str, Row>,
) -> Option<Move> {
    let row = rows.get(s.name)?;
    let percent = |x: f32| (x * 100.).round().clamp(100., 400.) as u16;
    let (mut kind, mut pct, mut cap) = match row.damage {
        "physical" => (Kind::Physical, percent(row.ftp * row.hits.max(1.)), 0),
        "magical" => (Kind::Magical, percent(row.ftp), 0),
        "breath" => {
            let bp = (row.multiplier * 10_000.).round();
            if !(1. ..=10_000.).contains(&bp) || row.cap == 0 || row.cap > u32::from(u16::MAX) {
                return None;
            }
            (Kind::Breath, bp as u16, row.cap as u16)
        }
        "heal" => (Kind::Heal, HEAL_PERCENT, 0),
        _ => (Kind::Enfeeble, 100, 0),
    };
    let found = if row.kind == "-" || row.min == 0 {
        None
    } else {
        effect(row.effect)
    };
    let mut gaze = false;
    let mut fx = Effect::None;
    let mut ticks = 0u16;
    let mut potency = 0u16;
    match (row.damage, found) {
        ("heal", _) => {}
        ("none", Some(e)) => {
            kind = if e.on_user() {
                Kind::Buff
            } else {
                Kind::Enfeeble
            };
            if (row.kind == "buff") != e.on_user() {
                return None;
            }
            gaze = row.kind == "gaze";
            fx = e;
        }
        ("none", None) => return None,
        // A damaging move keeps an effect on its targets only.
        (_, Some(e)) if e.on_target() && row.kind == "status" => fx = e,
        _ => {}
    }
    if fx == Effect::None && row.drain && kind == Kind::Magical {
        fx = Effect::Drain;
    }
    if fx.on_target() || fx.on_user() {
        ticks = (row.min * 60).min(u32::from(u16::MAX)) as u16;
        potency = match fx {
            Effect::Status(Status::Shell) => (row.power / 100).clamp(1, 100) as u16,
            // Slow's power is in ten-thousandths.
            Effect::Status(Status::Slow) => (row.power / 100).clamp(1, 100) as u16,
            Effect::Status(st) if st.potent() => row.power.clamp(1, 100) as u16,
            Effect::Affliction(crate::friendly_afflictions::Effect::Poison) => {
                row.power.clamp(1, u32::from(POISON_MAX)) as u16
            }
            Effect::Affliction(crate::friendly_afflictions::Effect::Blind) => {
                row.power.min(100) as u16
            }
            _ => 0,
        };
    }
    // LandSandBoat's aoe: 1 around the user, 2 around the target, 4 a cone
    // over its distance. A radius of 0 stands for the move's own distance
    // around the user, and for 8 yalms around the target.
    let reach = |text: &str| {
        text.parse::<f32>()
            .map_or(0, |r| r.round().clamp(0., 30.) as u8)
    };
    let (area, cone) = match s.aoe {
        1 | 2 => {
            let r = match (reach(s.radius), s.aoe) {
                (0, 1) => reach(s.distance),
                (0, _) => 8,
                (r, _) => r,
            };
            (r.max(1), false)
        }
        4 => (reach(s.distance).max(1), true),
        _ => (0, false),
    };
    if kind == Kind::Breath && !cone {
        // The engine's breaths are conal; another shape is magical damage
        // of the same strength class.
        kind = Kind::Magical;
        pct = 100;
        cap = 0;
    }
    let around_target = s.aoe == 2 && !explodes(s.name);
    let (area, cone) = if explodes(s.name) {
        (kind, pct, fx) = (Kind::SelfDestruct, 100, Effect::None);
        (BLAST_RADIUS, false)
    } else {
        (area, cone)
    };
    // A move on the user itself that the engine would aim at the party.
    let on_self = s.targets & 4 == 0;
    if on_self && !matches!(kind, Kind::Buff | Kind::Heal) {
        return None;
    }
    let base = s
        .name
        .rsplit_once('_')
        .map(|(b, _)| b)
        .filter(|b| rows.contains_key(b));
    let name: &'static str = if explodes(s.name) {
        "Self-Destruct"
    } else {
        Box::leak(title(base.unwrap_or(s.name)).into_boxed_str())
    };
    Some(Move {
        family,
        id: s.id,
        names: NameSource::Lsb,
        animation: s.animation,
        kind,
        percent: pct,
        effect: fx,
        ticks,
        potency,
        area,
        around_target,
        cone,
        gaze,
        cap,
        potency_rule: Potency::Fixed,
        weight: 1,
        basis: BASIS,
        name,
        lore: "",
    })
}

/// The derived families: every species name the authored table does not
/// hold, with its family, and the families' moves.
#[derive(Debug)]
pub(super) struct Derived {
    pub species: BTreeMap<&'static str, &'static str>,
    pub moves: Vec<Move>,
}

pub(super) fn build(authored: &[(&'static str, &'static str)]) -> Result<Derived, String> {
    let lsb = crate::lsb_battle::tables();
    let rows = rows()?;
    let mut families: BTreeMap<u16, Option<&'static str>> = BTreeMap::new();
    let mut out = Derived {
        species: BTreeMap::new(),
        moves: Vec::new(),
    };
    for (template, (_, lists)) in &lsb.templates {
        let Some(list) = lists.first().copied() else {
            continue;
        };
        let name = template.replace('_', " ");
        if authored.iter().any(|(n, _)| *n == name) {
            continue;
        }
        let family = *families.entry(list).or_insert_with(|| {
            let family: &'static str = Box::leak(format!("lsb:{list}").into_boxed_str());
            let mut any = false;
            for s in lsb.list(list) {
                let Some(m) = derive(family, s, &rows) else {
                    continue;
                };
                // One name is one move of a family.
                if out
                    .moves
                    .iter()
                    .any(|o| o.family == family && (o.id == m.id || o.name == m.name))
                {
                    continue;
                }
                out.moves.push(m);
                any = true;
            }
            any.then_some(family)
        });
        if let Some(family) = family {
            out.species.insert(Box::leak(name.into_boxed_str()), family);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::{table, validate_definition, Kind};
    use super::*;

    #[test]
    fn the_copied_move_table_parses_and_joins_the_skill_table() {
        let rows = rows().unwrap();
        assert_eq!(rows.len(), 1310);
        let lsb = crate::lsb_battle::tables();
        // Every row is a script of LandSandBoat's skill table or one its
        // table no longer lists; most are listed.
        let listed = rows
            .keys()
            .filter(|k| lsb.mob_skills.values().any(|s| s.name == **k))
            .count();
        assert!(listed > 1000, "{listed}");
        assert_eq!(title("head_butt"), "Head Butt");
        assert_eq!(effect("sleep_i"), Some(Effect::Status(Status::Sleep)));
        assert_eq!(effect("terror"), Some(Effect::Status(Status::Terror)));
        assert_eq!(effect("doom"), None);
        validate_definition().unwrap();
    }

    #[test]
    fn families_outside_the_authored_table_take_landsandboats_lists() {
        let t = table();
        // The authored families stay the authored ones.
        assert_eq!(t.family_of("Wild Rabbit"), Some("rabbit"));
        assert!(t
            .skills("rabbit")
            .iter()
            .all(|s| s.definition().basis != BASIS));
        // A tiger takes list 242: Roar (paralysis), Razor Fang, Claw
        // Cyclone (around it).
        let tiger = t.family_of("Forest Tiger").unwrap();
        assert_eq!(tiger, "lsb:242");
        let moves: Vec<_> = t.skills(tiger).iter().map(|s| *s.definition()).collect();
        assert!(!moves.is_empty());
        assert!(moves.iter().all(|m| m.basis == BASIS
            && m.weight == 1
            && m.names == NameSource::Lsb
            && (100..=400).contains(&m.percent)
                == (m.kind != Kind::Breath && m.kind != Kind::Heal)));
        let roar = moves.iter().find(|m| m.name == "Roar").unwrap();
        assert_eq!(roar.kind, Kind::Enfeeble);
        assert!(roar.effect.on_target() && roar.ticks > 0 && roar.area > 0);
        // An area move without a radius of its own reaches over its distance.
        let mut all = Vec::new();
        for family in t.derived_families() {
            all.extend(t.skills(family).iter().map(|s| *s.definition()));
        }
        assert!(all.iter().filter(|m| m.area > 1).count() > 300);
        assert!(all.iter().any(|m| m.around_target && m.area == 8));
        assert!(moves.iter().any(|m| m.kind == Kind::Physical));
        // Every list with a bomb's Self-Destruct has it as an explosion.
        let blasts: Vec<_> = all.iter().filter(|m| m.name == "Self-Destruct").collect();
        assert!(blasts.len() >= 4, "{}", blasts.len());
        assert!(blasts.iter().all(|m| m.kind == Kind::SelfDestruct
            && (m.percent, m.area, m.around_target, m.cone) == (100, BLAST_RADIUS, false, false)
            && m.effect == Effect::None
            && m.ticks == 0));
        let bomb = t.skills(t.family_of("Grenade").unwrap());
        assert!(bomb.iter().any(|s| s.name() == "Self-Destruct"));
        // Every derived move obeys the authored table's own rules.
        let mut n = 0;
        for family in t.derived_families() {
            let skills = t.skills(family);
            assert!(!skills.is_empty(), "{family}");
            for s in skills {
                let m = s.definition();
                n += 1;
                let timed = m.effect.on_target() || m.effect.on_user();
                assert_eq!(timed, m.ticks > 0, "{}", m.name);
                assert!(m.percent > 0 && !m.name.is_empty(), "{}", m.name);
                assert_eq!(m.kind == Kind::Breath, m.cap > 0, "{}", m.name);
                assert!(!(m.cone && m.area == 0), "{}", m.name);
                assert!(m.kind != Kind::Heal || m.effect == Effect::None);
                assert!(m.kind != Kind::Enfeeble || m.effect.on_target());
                assert!(m.kind == Kind::Buff || !m.effect.on_user(), "{}", m.name);
                assert!(m.kind != Kind::Buff || m.effect.on_user(), "{}", m.name);
                if let Effect::Status(st) = m.effect {
                    assert!(!st.potent() || (1..=100).contains(&m.potency));
                }
                // Picking is the authored rule.
                assert_eq!(s.name(), m.name);
            }
        }
        assert!(n > 500, "{n}");
        assert!(t.derived_species() > 3000, "{}", t.derived_species());
        // A species with no usable list has none.
        assert_eq!(t.family_of("No Such Monster"), None);
        let pick = super::super::pick(tiger, 7, 0, 99).unwrap();
        assert_eq!(pick.definition().family, tiger);
    }
}
