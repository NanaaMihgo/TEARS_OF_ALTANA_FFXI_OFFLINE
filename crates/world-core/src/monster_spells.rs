//! Field monster spells and melee added effects (re723): the engine-authored
//! table of which ordinary field species cast, what they cast and which
//! species' melee hits carry an added effect, and the session-only book of
//! each caster's MP, cast and recasts.
//!
//! Spell ids, names, MP and 60 Hz timing are the owned spell table's (through
//! the engine's campaign magic catalog); a black caster casts the table's BLM
//! spells a BLM of its level knows, a white caster the WHM ones. Who casts,
//! how often and how hard is engine-authored server data
//! (`content/campaign/monster-spells.tsv` states the evidence). The book is
//! runtime state: never encoded in a save, journal or checkpoint, and it
//! starts empty for every new engagement.
use crate::spellbook::Spell;
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/monster-spells.tsv");
/// Spell range (yalms): the engine's own enemy-spell range (battle magic,
/// field magic: `range20`).
pub const RANGE: f32 = 20.;
/// A white caster heals itself only below this share of its maximum HP.
pub const HEAL_BELOW_PERCENT: u32 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Damage,
    Enfeeble(crate::friendly_afflictions::Effect),
    Heal,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Role {
    pub name: &'static str,
    pub job: crate::jobs::Job,
    pub mp_per_level: u16,
    /// Ticks into the fight before the first cast.
    pub first: u16,
    /// Ticks between casts (from the end of one to the start of the next).
    pub between: u16,
    pub lore: &'static str,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub role: &'static str,
    pub spell: Spell,
    pub name: &'static str,
    pub use_: Use,
    pub percent: u16,
    /// Affliction duration in ticks (60 per second).
    pub ticks: u16,
    pub weight: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Added {
    pub species: &'static str,
    pub effect: crate::friendly_afflictions::Effect,
    pub chance: u8,
    pub ticks: u16,
    pub lore: &'static str,
}
#[derive(Debug)]
pub struct Table {
    pub roles: Vec<Role>,
    /// (species, role, basis)
    pub species: Vec<(&'static str, &'static str, &'static str)>,
    pub spells: Vec<Row>,
    pub added: Vec<Added>,
}
impl Table {
    pub fn role_of(&self, species: &str) -> Option<&Role> {
        let (_, role, _) = self.species.iter().find(|(n, _, _)| *n == species)?;
        self.roles.iter().find(|r| r.name == *role)
    }
    pub fn added_of(&self, species: &str) -> Option<&Added> {
        self.added.iter().find(|a| a.species == species)
    }
    /// The rows a caster of `role` at `level` may cast (the role job's owned
    /// spell level at or below the caster's).
    pub fn known(&self, role: &Role, level: u8) -> Vec<&Row> {
        self.spells
            .iter()
            .filter(|r| r.role == role.name)
            .filter(|r| {
                r.spell
                    .definition()
                    .required_level(role.job)
                    .is_some_and(|l| l <= level)
            })
            .collect()
    }
}

fn affliction(s: &str) -> Option<crate::friendly_afflictions::Effect> {
    use crate::friendly_afflictions::Effect as A;
    Some(match s {
        "poison" => A::Poison,
        "paralyze" => A::Paralyze,
        "blind" => A::Blind,
        "silence" => A::Silence,
        _ => return None,
    })
}

fn parse(source: &'static str) -> Result<Table, String> {
    let mut lines = source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some("FFXI_MONSTER_SPELLS 1") {
        return Err("monster spells header".into());
    }
    let mut table = Table {
        roles: Vec::new(),
        species: Vec::new(),
        spells: Vec::new(),
        added: Vec::new(),
    };
    for line in lines {
        let f: Vec<&'static str> = line.split('\t').collect();
        let bad = || format!("monster spells row: {line}");
        let seconds = |s: &str| -> Result<u16, String> {
            s.parse::<u16>()
                .map_err(|_| bad())?
                .checked_mul(60)
                .ok_or_else(bad)
        };
        match f.as_slice() {
            ["role", name, job, mp, first, between, lore] => {
                let job = match *job {
                    "BLM" => crate::jobs::Job::BlackMage,
                    "WHM" => crate::jobs::Job::WhiteMage,
                    _ => return Err(bad()),
                };
                if table.roles.iter().any(|r| r.name == *name) || !lore.starts_with("lore: ") {
                    return Err(bad());
                }
                table.roles.push(Role {
                    name,
                    job,
                    mp_per_level: mp.parse().map_err(|_| bad())?,
                    first: seconds(first)?,
                    between: seconds(between)?,
                    lore,
                });
            }
            ["species", name, role, basis] => {
                if !table.roles.iter().any(|r| r.name == *role)
                    || table.species.iter().any(|(n, _, _)| n == name)
                    || basis.is_empty()
                {
                    return Err(bad());
                }
                table.species.push((name, role, basis));
            }
            ["spell", role, id, name, use_, percent, effect, secs, weight] => {
                let spell = Spell::decode(id.parse().map_err(|_| bad())?).map_err(|_| bad())?;
                let use_ = match (*use_, affliction(effect)) {
                    ("damage", None) if *effect == "none" => Use::Damage,
                    ("heal", None) if *effect == "none" => Use::Heal,
                    ("enfeeble", Some(a)) => Use::Enfeeble(a),
                    _ => return Err(bad()),
                };
                let row = Row {
                    role,
                    spell,
                    name,
                    use_,
                    percent: percent.parse().map_err(|_| bad())?,
                    ticks: seconds(secs)?,
                    weight: weight.parse().map_err(|_| bad())?,
                };
                let enfeeble = matches!(row.use_, Use::Enfeeble(_));
                if !table.roles.iter().any(|r| r.name == *role)
                    || spell.definition().label != row.name
                    || row.weight == 0
                    || enfeeble != (row.ticks > 0)
                    || enfeeble == (row.percent > 0)
                    || row.percent > 400
                    || table
                        .spells
                        .iter()
                        .any(|r| r.role == row.role && r.spell == row.spell)
                {
                    return Err(bad());
                }
                table.spells.push(row);
            }
            ["added", species, effect, chance, secs, lore] => {
                let row = Added {
                    species,
                    effect: affliction(effect).ok_or_else(bad)?,
                    chance: chance.parse().map_err(|_| bad())?,
                    ticks: seconds(secs)?,
                    lore,
                };
                if !(1..=100).contains(&row.chance)
                    || row.ticks == 0
                    || !lore.starts_with("lore: ")
                    || table.added.iter().any(|a| a.species == row.species)
                {
                    return Err(bad());
                }
                table.added.push(row);
            }
            _ => return Err(bad()),
        }
    }
    // Every role casts something a level-1..75 caster of its job knows.
    if table.roles.iter().any(|r| table.known(r, 75).is_empty()) {
        return Err("monster spells role without spells".into());
    }
    Ok(table)
}

pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("validated monster spell table"))
}
pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

/// Engine rule (re723): a deterministic draw in `0..total` from the actor,
/// its cast count, the host tick and a salt, independent of every saved
/// random stream (as `monster_skills::pick`).
pub fn draw(actor: u32, uses: u32, tick: u64, salt: &[u8], total: u32) -> u32 {
    if total == 0 {
        return 0;
    }
    let mut bytes = salt.to_vec();
    bytes.extend(actor.to_le_bytes());
    bytes.extend(uses.to_le_bytes());
    bytes.extend(tick.to_le_bytes());
    (crate::area::fingerprint(&bytes) % u64::from(total)) as u32
}

/// The row a caster picks among `rows`, by their weights.
pub fn pick<'a>(rows: &[&'a Row], actor: u32, uses: u32, tick: u64) -> Option<&'a Row> {
    let total: u32 = rows.iter().map(|r| u32::from(r.weight)).sum();
    if total == 0 {
        return None;
    }
    let mut roll = draw(actor, uses, tick, b"monster-spell-pick-v1", total);
    for row in rows {
        let weight = u32::from(row.weight);
        if roll < weight {
            return Some(row);
        }
        roll -= weight;
    }
    None
}

/// One cast in progress.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cast {
    pub spell: Spell,
    pub elapsed: u16,
    /// The target chosen at the start: `None` the player, else a companion;
    /// the caster itself for a heal (`itself`).
    pub target: Option<crate::party::Member>,
    pub itself: bool,
    /// The player's pet, when it topped the caster's enmity at the start.
    pub pet: Option<crate::pets::Recipient>,
    /// The caster's HP at the start: any damage taken interrupts.
    pub hp: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caster {
    pub mp: u16,
    pub cast: Option<Cast>,
    /// Ticks until the next cast may start.
    pub wait: u16,
    pub uses: u32,
    /// Per-spell recasts, by spell id.
    recasts: [(u16, u16); 8],
}
impl Caster {
    pub fn recast(&self, spell: Spell) -> u16 {
        self.recasts
            .iter()
            .find(|(s, _)| *s == spell as u16)
            .map_or(0, |(_, t)| *t)
    }
    fn set_recast(&mut self, spell: Spell, ticks: u16) {
        if let Some(slot) = self
            .recasts
            .iter_mut()
            .find(|(s, t)| *s == spell as u16 || *t == 0)
        {
            *slot = (spell as u16, ticks);
        }
    }
}
/// Session-only monster casting, by actor. Never encoded.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    casters: BTreeMap<u32, Caster>,
}
impl Book {
    pub fn get(&self, actor: u32) -> Option<&Caster> {
        self.casters.get(&actor)
    }
    pub fn casting(&self, actor: u32) -> Option<Cast> {
        self.casters.get(&actor).and_then(|c| c.cast)
    }
    pub fn is_empty(&self) -> bool {
        self.casters.is_empty()
    }
    /// The caster's entry, first seen with a full MP pool and the role's
    /// first-cast wait.
    pub fn enter(&mut self, actor: u32, role: &Role, level: u8) -> &mut Caster {
        self.casters.entry(actor).or_insert_with(|| Caster {
            mp: role.mp_per_level.saturating_mul(u16::from(level)),
            wait: role.first,
            ..Caster::default()
        })
    }
    /// One host tick of every caster's waits and recasts.
    pub fn advance(&mut self) {
        for c in self.casters.values_mut() {
            c.wait = c.wait.saturating_sub(1);
            for (_, t) in &mut c.recasts {
                *t = t.saturating_sub(1);
            }
        }
    }
    /// Pay for and start a cast.
    pub fn start(&mut self, actor: u32, cast: Cast) -> bool {
        let Some(c) = self.casters.get_mut(&actor) else {
            return false;
        };
        let mp = cast.spell.definition().mp;
        if c.cast.is_some() || c.mp < mp {
            return false;
        }
        c.mp -= mp;
        c.uses += 1;
        c.cast = Some(cast);
        true
    }
    /// End the cast (released or interrupted): the spell's recast and the
    /// role's wait start; spent MP is not returned.
    pub fn finish(&mut self, actor: u32, role: &Role) -> Option<Cast> {
        let c = self.casters.get_mut(&actor)?;
        let cast = c.cast.take()?;
        c.set_recast(cast.spell, cast.spell.definition().recast_ticks);
        c.wait = role.between;
        Some(cast)
    }
    pub fn tick_cast(&mut self, actor: u32) -> Option<Cast> {
        let c = self.casters.get_mut(&actor)?;
        let cast = c.cast.as_mut()?;
        cast.elapsed = cast.elapsed.saturating_add(1);
        Some(*cast)
    }
    /// Forget actors that no longer fight (defeated, disengaged, left).
    pub fn retain(&mut self, live: impl Fn(u32) -> bool) {
        self.casters.retain(|id, _| live(*id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_parses_and_casters_know_their_jobs_spells() {
        let t = table();
        assert_eq!(t.roles.len(), 2);
        let black = t.role_of("Yagudo Scribe").unwrap();
        assert_eq!(black.job, crate::jobs::Job::BlackMage);
        let names = |level| -> Vec<&str> { t.known(black, level).iter().map(|r| r.name).collect() };
        // The owned BLM levels: Stone 1, Poison 3, Blind 4, Water 5, Aero 9.
        assert_eq!(names(1), ["Stone"]);
        assert_eq!(names(5), ["Stone", "Water", "Poison", "Blind"]);
        assert!(names(30).contains(&"Thunder"));
        let white = t.role_of("Yagudo Acolyte").unwrap();
        let known: Vec<_> = t.known(white, 5).iter().map(|r| r.name).collect();
        assert_eq!(known, ["Cure", "Banish", "Paralyze"]);
        assert!(t.role_of("Wild Rabbit").is_none());
        assert_eq!(
            t.added_of("Bumblebee").map(|a| a.effect),
            Some(crate::friendly_afflictions::Effect::Poison)
        );
        for r in &t.spells {
            assert_eq!(r.spell.definition().label, r.name);
        }
    }

    #[test]
    fn picks_are_deterministic_and_weighted() {
        let t = table();
        let rows = t.known(t.role_of("Yagudo Scribe").unwrap(), 30);
        let a = pick(&rows, 7, 0, 600).unwrap();
        assert_eq!(a, pick(&rows, 7, 0, 600).unwrap());
        let mut seen = std::collections::BTreeSet::new();
        for uses in 0..256 {
            seen.insert(pick(&rows, 7, uses, 600).unwrap().name);
        }
        assert_eq!(
            seen.len(),
            rows.len(),
            "every known spell is picked: {seen:?}"
        );
    }

    #[test]
    fn the_book_pays_waits_recasts_and_forgets() {
        let t = table();
        let role = t.role_of("Yagudo Scribe").unwrap();
        let mut b = Book::default();
        assert_eq!(b.enter(9, role, 10).mp, 40);
        assert_eq!(b.get(9).unwrap().wait, role.first);
        let cast = Cast {
            spell: Spell::Stone,
            elapsed: 0,
            target: None,
            itself: false,
            pet: None,
            hp: 100,
        };
        assert!(b.start(9, cast));
        assert!(!b.start(9, cast), "one cast at a time");
        assert_eq!(b.get(9).unwrap().mp, 40 - Spell::Stone.definition().mp);
        assert_eq!(b.tick_cast(9).unwrap().elapsed, 1);
        assert_eq!(b.finish(9, role).unwrap().spell, Spell::Stone);
        let c = b.get(9).unwrap();
        assert_eq!(
            c.recast(Spell::Stone),
            Spell::Stone.definition().recast_ticks
        );
        assert_eq!(c.wait, role.between);
        b.advance();
        assert_eq!(b.get(9).unwrap().wait, role.between - 1);
        b.retain(|id| id != 9);
        assert!(b.is_empty());
    }
}
