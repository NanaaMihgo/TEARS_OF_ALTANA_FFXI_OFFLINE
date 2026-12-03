//! Monsters' pets: which monster is whose pet, and what becomes of a pet
//! when its master falls.
//!
//! `content/lsb/mob-pets.tsv` names each master and its pet by their owned
//! monster ids (LandSandBoat's `mob_pets` rows) and the pet's fate, from
//! the master's main job as LandSandBoat runs it (read as a behaviour
//! reference; no code copied):
//!
//! - [`Fate::Falls`]: a summoner's pet falls with its master, at once, as
//!   the master falls (also a fall that raises the master,
//!   `crate::monster_reraise`, since the master did fall). A pet that was
//!   fighting the character ends its fight fallen; its fall pays nothing
//!   (no EXP, no drop, no defeat rule: LandSandBoat gives a Limbus pet no
//!   EXP, as every monster of a battlefield, and its drop rate is nil).
//! - [`Fate::Stays`]: any other master's pet fights on; once it is out of
//!   its fight while its master is down, it leaves without a fall
//!   (LandSandBoat despawns a disengaged pet whose master is dead).
//!
//! The table is read at start-up and refuses a row it does not understand,
//! a repeated pet, a master that is its own pet and an id that names no
//! monster. The link is general: the authority
//! (`authority::monster_pet_actions`) answers any master's fall, whatever
//! content stands it. [`Session`] holds the falls not yet answered and the
//! pets left behind; it is never saved (a restore or an arrival clears it).
//!
//! ENGINE-AUTHORED: the pet falls one authority tick after its master (the
//! fall is answered at the start of the next tick, when no fight is being
//! resolved); a pet that stands but is not fighting the character leaves
//! at once without a fall (as a Limbus struck monster does).
use std::sync::OnceLock;

/// The table (`content/lsb/mob-pets.tsv`).
pub const SOURCE: &str = include_str!("../content/lsb/mob-pets.tsv");

const MAGIC: &str = "FFXI_MOB_PETS 1";

/// What becomes of a pet when its master falls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// It falls with its master (a summoner's).
    Falls,
    /// It fights on, and leaves once out of its fight while its master is
    /// down.
    Stays,
}

/// One row: a master, its pet and the pet's fate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub master: u32,
    pub pet: u32,
    pub fate: Fate,
}

fn hex(s: &str) -> Option<u32> {
    (s.len() == 8 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(s, 16).ok())
        .flatten()
        .filter(|id| *id != 0)
}

/// The rows of `text`. `known` says whether an id names a monster.
fn parse(text: &str, known: impl Fn(u32) -> bool) -> Result<Vec<Row>, String> {
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some(MAGIC) {
        return Err(format!("mob pets table: expected {MAGIC:?}"));
    }
    let mut rows: Vec<Row> = Vec::new();
    for line in lines {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("mob pets row {line:?}: {what}");
        let words: Vec<&str> = line.split('\t').collect();
        let [master, pet, fate] = words[..] else {
            return Err(bad("expected three columns"));
        };
        let master = hex(master).ok_or_else(|| bad("master"))?;
        let pet = hex(pet).ok_or_else(|| bad("pet"))?;
        let fate = match fate {
            "falls" => Fate::Falls,
            "stays" => Fate::Stays,
            _ => return Err(bad("fate")),
        };
        if master == pet {
            return Err(bad("a master is not its own pet"));
        }
        // A master and its pet stand in one zone (the id's zone bits).
        if master >> 12 != pet >> 12 {
            return Err(bad("master and pet in different zones"));
        }
        if rows.iter().any(|r| r.pet == pet) {
            return Err(bad("repeated pet"));
        }
        if rows.iter().any(|r| r.pet == master || r.master == pet) {
            return Err(bad("a pet is no master"));
        }
        if !known(master) || !known(pet) {
            return Err(bad("no monster of that id"));
        }
        rows.push(Row { master, pet, fate });
    }
    if rows.is_empty() {
        return Err("mob pets table: no rows".into());
    }
    Ok(rows)
}

fn monster(id: u32) -> bool {
    crate::quest_spawns::spawn(id).is_some() || crate::field_spawns::spawn(id).is_some()
}

/// Every row, in table order.
pub fn rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| parse(SOURCE, monster).expect("content/lsb/mob-pets.tsv"))
}

/// Validate the table (start-up).
pub fn validate() -> Result<(), String> {
    parse(SOURCE, monster).map(|_| ())
}

/// Master `id`'s pets, each with its fate.
pub fn pets_of(id: u32) -> impl Iterator<Item = (u32, Fate)> {
    rows()
        .iter()
        .filter(move |r| r.master == id)
        .map(|r| (r.pet, r.fate))
}

/// Pet `id`'s master.
pub fn master_of(id: u32) -> Option<u32> {
    rows().iter().find(|r| r.pet == id).map(|r| r.master)
}

/// The most masters' falls and pets left behind the session holds at once
/// (an area holds at most `area::MAX_ACTORS` actors).
pub const MAX_HELD: usize = crate::area::MAX_ACTORS;

/// The session's masters' falls not yet answered and the pets left
/// behind (never saved).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Session {
    fallen: Vec<u32>,
    orphans: Vec<u32>,
}

impl Session {
    /// Monster `id` fell: when it is a master, its fall waits to be
    /// answered. `true` when it was held.
    pub fn fell(&mut self, id: u32) -> bool {
        if pets_of(id).next().is_none() || self.fallen.contains(&id) {
            return false;
        }
        if self.fallen.len() >= MAX_HELD {
            return false;
        }
        self.fallen.push(id);
        true
    }
    /// The masters' falls to answer now (taken off the list).
    pub fn take_fallen(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.fallen)
    }
    /// Pet `id` is left behind fighting (its master fell; it stays).
    pub fn leave_behind(&mut self, id: u32) {
        if !self.orphans.contains(&id) && self.orphans.len() < MAX_HELD {
            self.orphans.push(id);
        }
    }
    /// The pets left behind.
    pub fn orphans(&self) -> &[u32] {
        &self.orphans
    }
    /// Pet `id` is no longer left behind (it left, fell or its master
    /// stands again).
    pub fn settle(&mut self, id: u32) {
        self.orphans.retain(|p| *p != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "FFXI_MOB_PETS 1\n# a comment\n";

    fn known(id: u32) -> bool {
        (0x0102_5000..0x0102_5100).contains(&id) || id == 0x0102_6001
    }

    #[test]
    fn the_table_reads_the_limbus_masters() {
        validate().unwrap();
        assert_eq!(rows().len(), 13);
        // Summoners' pets fall; dragoons' and beastmasters' stay.
        assert_eq!(
            pets_of(0x0102_50ef).collect::<Vec<_>>(),
            [(0x0102_50f0, Fate::Falls)]
        );
        assert_eq!(
            pets_of(0x0102_50f7).collect::<Vec<_>>(),
            [(0x0102_50f8, Fate::Stays)]
        );
        assert_eq!(master_of(0x0102_5120), Some(0x0102_511f));
        assert_eq!(master_of(0x0102_511f), None);
        assert_eq!(pets_of(0x0102_5121).count(), 0);
        let falls = rows().iter().filter(|r| r.fate == Fate::Falls).count();
        assert_eq!(falls, 7);
        // Every pet is a Limbus monster of its master's sector.
        for r in rows() {
            let (sm, _) = crate::limbus_sectors::mob(r.master).unwrap();
            let (sp, _) = crate::limbus_sectors::mob(r.pet).unwrap();
            assert_eq!(sm, sp, "{:#010x}", r.pet);
        }
    }

    /// Each pet a Limbus fight rule calls is the pet of the rule's monster,
    /// unless the group is an Astral Flow avatar (no pet) or a support set.
    #[test]
    fn the_sectors_called_pets_are_their_callers_pets() {
        use crate::limbus_sectors::{sectors, FightAction};
        for s in sectors() {
            for f in &s.fights {
                let groups = match f.action {
                    FightAction::Call(g) => vec![g],
                    FightAction::Relay(a, b) => vec![a, b],
                    FightAction::Empty(_) => continue,
                };
                for g in groups {
                    for i in s.members(g) {
                        let m = &s.mobs[i];
                        if let Some(master) = master_of(m.id) {
                            assert_eq!(master, f.mob, "{}", m.name);
                        } else {
                            assert!(
                                !m.name.ends_with("Elemental")
                                    && !m.name.ends_with("Wyvern")
                                    && !m.name.ends_with("Wynav")
                                    && !m.name.ends_with("Euvhi"),
                                "{} has no master",
                                m.name
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_row_parses() {
        let rows = parse(&format!("{HEAD}01025016\t01025017\tstays\n"), known).unwrap();
        assert_eq!(
            rows,
            [Row {
                master: 0x0102_5016,
                pet: 0x0102_5017,
                fate: Fate::Stays,
            }]
        );
    }

    #[test]
    fn a_malformed_table_is_refused() {
        assert!(parse("01025016\t01025017\tstays\n", known).is_err());
        assert!(parse("FFXI_MOB_PETS 2\n01025016\t01025017\tstays\n", known).is_err());
        assert!(parse(HEAD, known).is_err());
        for row in [
            "01025016\t01025017",
            "01025016\t01025017\tstays\t1",
            "01025016 01025017 stays",
            "1025016\t01025017\tstays",
            "0x025016\t01025017\tstays",
            "01025016\t0102501g\tstays",
            "00000000\t01025017\tstays",
            "01025016\t01025017\tdies",
            "01025016\t01025017\tFalls",
            "01025016\t01025016\tfalls",
            // Another zone, an unknown monster.
            "01025016\t01026001\tfalls",
            "01025016\t01025ff0\tfalls",
        ] {
            assert!(parse(&format!("{HEAD}{row}\n"), known).is_err(), "{row}");
        }
        // A repeated pet; a pet that is a master; a master that is a pet.
        let row = "01025016\t01025017\tstays\n";
        assert!(parse(&format!("{HEAD}{row}{row}"), known).is_err());
        assert!(parse(&format!("{HEAD}{row}01025017\t01025018\tstays\n"), known).is_err());
        assert!(parse(&format!("{HEAD}{row}01025015\t01025016\tstays\n"), known).is_err());
        // Two pets of one master are allowed.
        assert_eq!(
            parse(&format!("{HEAD}{row}01025016\t01025018\tfalls\n"), known)
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn the_session_holds_masters_and_pets_left_behind() {
        let mut s = Session::default();
        // Not a master: nothing held.
        assert!(!s.fell(0x0102_5017));
        assert!(s.fell(0x0102_5016));
        assert!(!s.fell(0x0102_5016));
        assert!(s.fell(0x0102_50ef));
        assert_eq!(s.take_fallen(), [0x0102_5016, 0x0102_50ef]);
        assert!(s.take_fallen().is_empty());
        s.leave_behind(0x0102_5017);
        s.leave_behind(0x0102_5017);
        assert_eq!(s.orphans(), [0x0102_5017]);
        s.settle(0x0102_5017);
        assert_eq!(s, Session::default());
    }
}
