//! Activity and story lines in the area's own dialogue.
//!
//! Nyzul Isle Investigation's floor, time and objective lines and the
//! battlefields' entry, time-limit, time-up and fallen lines are, in the
//! original, messages of the area's English event message file, which
//! LandSandBoat names by number in each area's `IDs.lua`.
//! `content/lsb/activity-lines.tsv` holds those numbers (GPL-3.0-or-later,
//! source commit in its header) and pairs the engine's battlefields with
//! LandSandBoat's; every area's line for a key item obtained is there too.
//! [`original`] names, for a battle-log entry, the owned
//! lines (`crate::owned_text::Line`) that word it and what they show; the
//! presenter reads them from the player's install and shows them in place of
//! the engine's line when the log shows the original wording.
//!
//! The rules and saves never see these lines: the table is presentation
//! only and is part of no identity. An entry the table does not word, or
//! one whose lines the install does not give, keeps the engine's line
//! (`crate::battle::Kind::line`), which is also what the engine wording
//! shows.
//!
//! **ENGINE-AUTHORED.** Which entries take which lines and the values they
//! fill (as LandSandBoat's scripts send them); the key items, the Runic Disc
//! and the investigation's name in Nyzul Isle's lines are the engine's
//! names; a lone battlefield's win (the original plays the area's win
//! cutscene), the reward and refusal lines and the stand-in battlefields keep
//! the engine's wording.
use crate::battle::Kind;
use crate::battlefield::Event as Field;
use crate::owned_text::{Fill, Line};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The LandSandBoat-derived table (data only).
pub const SOURCE: &str = include_str!("../content/lsb/activity-lines.tsv");

/// Nyzul Isle.
pub const NYZUL_ISLE: u16 = 77;

/// A family of engine battlefields (the table's `field` rows).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Family {
    Orb,
    Zilart,
    Promathia,
    AhtUrhgan,
    Wings,
}

impl Family {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "orb" => Self::Orb,
            "zilart" => Self::Zilart,
            "promathia" => Self::Promathia,
            "aht-urhgan" => Self::AhtUrhgan,
            "wings" => Self::Wings,
            _ => return None,
        })
    }
}

/// LandSandBoat's battlefield for an engine one: its area and the option
/// its entry line picks (`None`: no single battlefield).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arena {
    pub zone: u16,
    pub index: Option<u8>,
}

/// The parsed table.
#[derive(Debug, Default)]
pub struct Table {
    lines: BTreeMap<(u16, &'static str), Line>,
    fields: BTreeMap<(Family, &'static str), Arena>,
}

impl Table {
    /// Line `name` of area `zone`.
    pub fn line(&self, zone: u16, name: &str) -> Option<Line> {
        self.lines.get(&(zone, name)).copied()
    }
    /// Every line of the table.
    pub fn lines(&self) -> impl Iterator<Item = Line> + '_ {
        self.lines.values().copied()
    }
    /// LandSandBoat's battlefield for engine battlefield `id` of `family`.
    pub fn arena(&self, family: Family, id: &str) -> Option<Arena> {
        self.fields.get(&(family, id)).copied()
    }
    /// Every battlefield row.
    pub fn arenas(&self) -> impl Iterator<Item = (Family, &'static str, Arena)> + '_ {
        self.fields.iter().map(|((f, id), a)| (*f, *id, *a))
    }
}

/// Parse `text` (the table's format).
pub fn parse(text: &'static str) -> Result<Table, String> {
    let mut table = Table::default();
    for (n, row) in text.lines().enumerate() {
        let at = |why: &str| format!("activity-lines.tsv line {}: {why}", n + 1);
        if row.starts_with('#') || row.trim().is_empty() {
            continue;
        }
        let f: Vec<&'static str> = row.split('\t').collect();
        match f[..] {
            ["line", zone, name, message, values, anchor, quote] => {
                let zone: u16 = zone.parse().map_err(|_| at("bad zone"))?;
                let message: u32 = message.parse().map_err(|_| at("bad message"))?;
                let values: u8 = values.parse().map_err(|_| at("bad values"))?;
                let anchor: u32 = anchor.parse().map_err(|_| at("bad anchor"))?;
                if name.is_empty()
                    || !name
                        .bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
                {
                    return Err(at("bad name"));
                }
                if quote.trim().len() < 5 || anchor.abs_diff(message) > 200 {
                    return Err(at("the anchor is too short or too far"));
                }
                let line = Line::new(zone, message, values).anchored(anchor, quote);
                if table.lines.insert((zone, name), line).is_some() {
                    return Err(at("a line named twice"));
                }
            }
            ["field", family, id, zone, index] => {
                let family = Family::parse(family).ok_or_else(|| at("unknown family"))?;
                let zone: u16 = zone.parse().map_err(|_| at("bad zone"))?;
                let index = match index {
                    "-" => None,
                    i => Some(i.parse().map_err(|_| at("bad index"))?),
                };
                if table
                    .fields
                    .insert((family, id), Arena { zone, index })
                    .is_some()
                {
                    return Err(at("a battlefield named twice"));
                }
            }
            _ => return Err(at("unknown row")),
        }
    }
    // Every battlefield's area words its lines.
    for ((_, id), a) in &table.fields {
        for name in [ENTERING, TIME_LIMIT] {
            if a.index.is_some() && table.line(a.zone, name).is_none() {
                return Err(format!(
                    "activity-lines.tsv: battlefield {id}: area {} lacks {name}",
                    a.zone
                ));
            }
        }
    }
    Ok(table)
}

/// The table, parsed once (a bad table stops start-up).
pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).unwrap_or_else(|e| panic!("{e}")))
}

const ENTERING: &str = "ENTERING_THE_BATTLEFIELD_FOR";
const TIME_LIMIT: &str = "TIME_LIMIT_FOR_THIS_BATTLE_IS";
const TIME_UP: &str = "TIME_IN_THE_BATTLEFIELD_IS_UP";
const FALLEN: &str = "PARTY_MEMBERS_HAVE_FALLEN";

/// The owned lines (in order) that word `kind`, with what each shows;
/// `None` keeps the engine's line.
pub fn original(kind: &Kind) -> Option<Vec<(Line, Fill)>> {
    match *kind {
        Kind::Nyzul(event) => nyzul(event),
        Kind::KeyItemObtained { zone, key } => Some(vec![(
            table().line(zone, "KEYITEM_OBTAINED")?,
            Fill::default().with_name(&key.name()),
        )]),
        Kind::TowerLocked { zone } => {
            Some(vec![(table().line(zone, "LOCKED_WAY")?, Fill::default())])
        }
        Kind::Trust(crate::trust::Event::Learned { spell, zone }) => Some(vec![(
            table().line(zone, "YOU_LEARNED_TRUST")?,
            Fill::default().with_name(crate::trust::trust_name(spell)),
        )]),
        Kind::OrbBattlefield(event) => {
            use crate::bcnm::Event as Orb;
            let (index, event) = match event {
                Orb::Entered(i) => (i, Field::Entered),
                Orb::TimedOut(i) => (i, Field::TimedOut),
                Orb::Fell(i) => (i, Field::Fell),
                _ => return None,
            };
            let fight = crate::bcnm::fight(usize::from(index))?;
            battlefield(Family::Orb, &fight.key, event, u32::from(fight.minutes))
        }
        Kind::ZilartBattlefield { index, event } => {
            let b = crate::battlefield::ZILART.get(usize::from(index))?;
            battlefield(Family::Zilart, &index.to_string(), event, b.limit / 3600)
        }
        Kind::PromathiaBattlefield { index, event } => {
            let b = crate::battlefield::PROMATHIA.get(usize::from(index))?;
            battlefield(Family::Promathia, &index.to_string(), event, b.limit / 3600)
        }
        Kind::AhtUrhganBattlefield { index, event } => {
            let b = crate::battlefield::AHT_URHGAN.get(usize::from(index))?;
            battlefield(Family::AhtUrhgan, &index.to_string(), event, b.limit / 3600)
        }
        Kind::WingsBattlefield(event) => battlefield(
            Family::Wings,
            "0",
            event,
            crate::wotg::BATTLEFIELD_LIMIT / 3600,
        ),
        _ => None,
    }
}

/// A battlefield's lines: on entry the area's entry line (its option for
/// the battlefield) and its time limit (LandSandBoat sends the option as
/// value 1 and the minutes as value 3); the time-up and the fallen lines.
/// A win keeps the engine's line.
fn battlefield(family: Family, id: &str, event: Field, minutes: u32) -> Option<Vec<(Line, Fill)>> {
    let t = table();
    let arena = t.arena(family, id)?;
    let line = |name: &str| t.line(arena.zone, name);
    Some(match event {
        Field::Entered => {
            let index = i32::from(arena.index?);
            vec![
                (line(ENTERING)?, Fill::numbers(&[0, index])),
                (line(TIME_LIMIT)?, Fill::numbers(&[0, 0, 0, minutes as i32])),
            ]
        }
        Field::TimedOut => vec![(line(TIME_UP)?, Fill::default())],
        Field::Fell => vec![(line(FALLEN)?, Fill::default())],
        Field::Won => return None,
    })
}

/// Nyzul Isle's lines (as LandSandBoat's instance, rune and lamp scripts
/// send them).
fn nyzul(event: crate::nyzul::Event) -> Option<Vec<(Line, Fill)>> {
    use crate::nyzul::{Event, GearRule, Objective, Penalty};
    let t = table();
    let one = |name: &str, fill: Fill| Some(vec![(t.line(NYZUL_ISLE, name)?, fill)]);
    let n = |v: u32| Fill::numbers(&[v as i32]);
    let none = Fill::default;
    // ENGINE: the key items' and the disc's names are the engine's.
    let key_item = |name: &str| one("KEYITEM_OBTAINED", none().with_name(name));
    match event {
        Event::Orders => key_item("Nyzul Isle Assault Orders"),
        Event::Key => key_item("Runic Key"),
        Event::Entered => Some(vec![
            (
                t.line(NYZUL_ISLE, "COMMENCE")?,
                none().with_label("Nyzul Isle Investigation"),
            ),
            (
                t.line(NYZUL_ISLE, "TIME_TO_COMPLETE")?,
                n(crate::nyzul::tables().rules.minutes),
            ),
        ]),
        Event::Disc => one("NEW_USER", none().with_name("Runic Disc")),
        Event::Insufficient => one("INSUFFICIENT_TOKENS", none()),
        Event::Welcome(f) => one("WELCOME_TO_FLOOR", n(f.into())),
        Event::Objective(o) => one(
            match o {
                Objective::Leader => "OBJECTIVE_LEADER",
                Objective::SpecifiedEnemies => "ELIMINATE_SPECIFIED_ENEMIES",
                Objective::Lamps => "ACTIVATE_ALL_LAMPS",
                Objective::SpecifiedEnemy => "ELIMINATE_SPECIFIED_ENEMY",
                Objective::AllEnemies => "ELIMINATE_ALL_ENEMIES",
                // A free floor announces nothing (the engine's line is empty).
                Objective::Free => return None,
            },
            none(),
        ),
        Event::Gear(GearRule::AvoidDiscovery) => one("AVOID_DISCOVERY", none()),
        Event::Gear(GearRule::DoNotDestroy) => one("DO_NOT_DESTROY", none()),
        Event::Penalty(p) => {
            let second = match p {
                Penalty::Time => (t.line(NYZUL_ISLE, "TIME_LOSS")?, n(1)),
                Penalty::Tokens => (t.line(NYZUL_ISLE, "TOKEN_LOSS")?, none()),
                // The engine's own note follows: keep its wording.
                Penalty::Pathos => return None,
            };
            Some(vec![(t.line(NYZUL_ISLE, "MALFUNCTION")?, none()), second])
        }
        Event::Complete(f) => one("OBJECTIVE_COMPLETE", n(f.into())),
        Event::Remaining(s) if s >= 60 => one("TIME_REMAINING_MINUTES", n(s / 60)),
        Event::Remaining(s) => one("TIME_REMAINING_SECONDS", n(s)),
        Event::Fallen => one("PARTY_FALLEN", n(3)),
        Event::Failed => one("MISSION_FAILED", none()),
        Event::Tokens(k) => one("OBTAIN_TOKENS", n(k)),
        Event::Recorded(f) => one(
            "FLOOR_RECORD",
            Fill::numbers(&[0, f.into()]).with_name("Runic Disc"),
        ),
        Event::LampRegistered => one("LAMP_CERTIFICATION_REGISTERED", none()),
        Event::LampActive => one("LAMP_ACTIVE", none()),
        Event::LampSameTime => one("LAMP_SAME_TIME", none()),
        Event::LampCannot => one("LAMP_CANNOT_ACTIVATE", none()),
        Event::LampOrder => one("LAMP_ORDER", none()),
        Event::LampNotAll => one("LAMP_NOT_ALL_ACTIVE", none()),
        Event::Confirming => one("CONFIRMING_PROCEDURE", none()),
        Event::Vigil(_) => None,
    }
}

/// The lines of `kind` as `resolve` gives them, or `None` when any is not
/// given (the engine's line is kept whole rather than half worded).
pub fn resolved(
    kind: &Kind,
    resolve: &dyn Fn(Line, &Fill) -> Option<String>,
) -> Option<Vec<String>> {
    original(kind)?
        .iter()
        .map(|(l, f)| resolve(*l, f).filter(|s| !s.trim().is_empty()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::owned_text::{Numbered, Resolver};

    #[test]
    fn the_table_parses_and_names_every_carried_battlefield() {
        let t = table();
        assert!(t.lines().count() >= 100);
        // Every orb fight has its arena, in the fight's own area.
        for i in 0.. {
            let Some(f) = crate::bcnm::fight(i) else {
                break;
            };
            let a = t
                .arena(Family::Orb, &f.key)
                .unwrap_or_else(|| panic!("{}", f.key));
            assert_eq!(a.zone, f.zone, "{}", f.key);
            assert!(a.index.is_some());
        }
        // Every row names a battlefield the engine has.
        for (family, id, a) in t.arenas() {
            let known = match family {
                Family::Orb => (0..).map_while(crate::bcnm::fight).any(|f| f.key == id),
                Family::Zilart => id
                    .parse::<usize>()
                    .is_ok_and(|i| i < crate::battlefield::ZILART.len()),
                Family::Promathia => id
                    .parse::<usize>()
                    .is_ok_and(|i| i < crate::battlefield::PROMATHIA.len()),
                Family::AhtUrhgan => id
                    .parse::<usize>()
                    .is_ok_and(|i| i < crate::battlefield::AHT_URHGAN.len()),
                Family::Wings => id == "0",
            };
            assert!(known, "{family:?} {id}");
            for name in [TIME_UP, FALLEN] {
                // The Celestial Nexus has no time-up line in LandSandBoat.
                assert!(
                    t.line(a.zone, name).is_some() || a.zone == 181,
                    "{} {name}",
                    a.zone
                );
            }
        }
        // Refusals.
        for bad in [
            "line\t77\tX\t7000\t0\t7000\ttiny",
            "line\t77\tX\t7000\t0\t7500\tA quote too far away.",
            "line\t77\tlower\t7000\t0\t7000\tA quote that is fine.",
            "field\tcoliseum\t0\t139\t1",
            "field\torb\tx\t139\t1",
            "other\trow",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn entries_name_their_lines_and_values() {
        use crate::nyzul::{Event, Objective};
        let shown = |k: Kind| resolved(&k, &|l, f| Numbered.line(l, f));
        // A floor's welcome: Nyzul Isle's line with the floor.
        let welcome = shown(Kind::Nyzul(Event::Welcome(12))).unwrap();
        assert_eq!(welcome.len(), 1);
        assert!(welcome[0].starts_with("[77:7503 12"), "{welcome:?}");
        // Time under a minute is told in seconds.
        assert!(shown(Kind::Nyzul(Event::Remaining(30))).unwrap()[0].starts_with("[77:7328 30"));
        assert!(shown(Kind::Nyzul(Event::Remaining(120))).unwrap()[0].starts_with("[77:7327 2"));
        assert_eq!(shown(Kind::Nyzul(Event::Objective(Objective::Free))), None);
        // Entering Shooting Fish at Horlais Peak: its option 9, 15 minutes.
        let i = (0..)
            .map_while(crate::bcnm::fight)
            .position(|f| f.key == "shooting-fish")
            .unwrap();
        let entered = shown(Kind::OrbBattlefield(crate::bcnm::Event::Entered(i as u8))).unwrap();
        assert_eq!(entered, ["[139:7609 0,9]", "[139:7545 0,0,0,15]"]);
        // A win keeps the engine's line; so does a battlefield with no row.
        assert_eq!(
            shown(Kind::OrbBattlefield(crate::bcnm::Event::Won(i as u8))),
            None
        );
        let stand_in = Kind::ZilartBattlefield {
            index: 6,
            event: Field::Entered,
        };
        assert_eq!(shown(stand_in), None);
        // Ark Angels: no single battlefield, so no entry line, but its
        // time-up line.
        assert_eq!(
            shown(Kind::ZilartBattlefield {
                index: 3,
                event: Field::Entered
            }),
            None
        );
        assert_eq!(
            shown(Kind::ZilartBattlefield {
                index: 3,
                event: Field::TimedOut
            })
            .unwrap(),
            ["[180:7236]"]
        );
        // A line the install does not give keeps the engine's whole line.
        let half = resolved(
            &Kind::OrbBattlefield(crate::bcnm::Event::Entered(i as u8)),
            &|l, f| (l.message != 7545).then(|| Numbered.line(l, f)).flatten(),
        );
        assert_eq!(half, None);
    }
}
