//! The four legacy weapon-skill commands as derived, authored rows.
//!
//! Combo, Wasp Sting, Fast Blade and Heavy Swing predate the shared
//! [`crate::weapon_skills`] catalogue: each one is its own [`Action`], its own
//! [`Command`] and formerly its own four-way branch of the authority executor.
//! This table is the single spelling of their family, label, hit count, request
//! tag, battle source, study impact, poison and blocker, so the executor, the
//! shared catalogue and the ordinary F8 page read one row instead of repeating
//! the command branch.
//!
//! The rows are derived and authored offline, and they keep the legacy math: the
//! executor still scales the flat `strike_damage()` by `TP/1000` for Combo, Fast
//! Blade and Heavy Swing, leaves Wasp Sting's own strike unscaled, spends all TP
//! at accept and returns the ordinary delay TP per landed hit. Nothing here is
//! earned, persisted or identity-bearing: there is no record and no book bit,
//! and [`crate::weapon_skills::identity`] deliberately excludes this table so no
//! save or journal revision moves. The source policy token that protected these
//! commands reads `old-commands-shared-derived-rows` since JAB9; that policy-line
//! rewrite is what moved the WSK1 record to revision 2 in place. See
//! `docs/JAB9_AUDIT.md` §B.
use crate::{
    authority::{Action, Command},
    battle,
    melee_skills::Skill,
    weapon_skills::{self, Id},
};

/// The closed set, in the audit's row order.
pub const EVERY: [Id; 4] = [
    Id::LegacyCombo,
    Id::LegacyWaspSting,
    Id::LegacyFastBlade,
    Id::LegacyHeavySwing,
];
/// Reserved authored skill-id block the four rows occupy, one per row.
pub const ID_BASE: u16 = 42_040;
/// Whole skill units the legacy gate demands, matching `melee_skills::State::effective`.
pub const REQUIRED_SKILL: u16 = 5;

/// Which legacy study fallback shapes `strike_damage()` before the hit loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StudyImpact {
    Hand,
    Sword,
    Staff,
    /// Wasp Sting uses the plain strike; no study multiplier applies.
    Identity,
}

/// The row's legacy blocker and its flat `*_checked` fallback, one per row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocker {
    Combo,
    WaspSting,
    HeavySwing,
    FastBlade,
}

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    /// The one command this row answers, so a request resolves to a row instead
    /// of the executor branching on the command itself.
    pub action: Action,
    /// The weapon family the legacy gate and the plain strike use.
    pub family: Skill,
    pub label: &'static str,
    /// Landed-hit ceiling; the accuracy loop rolls at most this many times.
    pub hits: u8,
    /// The `Request::encode` tag the client sends for [`Entry::action`].
    pub menu_id: u16,
    pub source: battle::Source,
    pub study: StudyImpact,
    /// Wasp Sting is also a status; no other legacy row applies one.
    pub poison: bool,
    pub blocker: Blocker,
}

const TABLES: [Entry; 4] = [
    Entry {
        action: Action::Combo,
        family: Skill::HandToHand,
        label: "Combo",
        hits: 3,
        menu_id: 44,
        source: battle::Source::Combo,
        study: StudyImpact::Hand,
        poison: false,
        blocker: Blocker::Combo,
    },
    Entry {
        action: Action::WaspSting,
        family: Skill::Dagger,
        label: "Wasp Sting",
        hits: 1,
        menu_id: 41,
        source: battle::Source::WaspSting,
        study: StudyImpact::Identity,
        poison: true,
        blocker: Blocker::WaspSting,
    },
    Entry {
        action: Action::FastBlade,
        family: Skill::Sword,
        label: "Fast Blade",
        hits: 2,
        menu_id: 34,
        source: battle::Source::FastBlade,
        study: StudyImpact::Sword,
        poison: false,
        blocker: Blocker::FastBlade,
    },
    Entry {
        action: Action::HeavySwing,
        family: Skill::Staff,
        label: "Heavy Swing",
        hits: 1,
        menu_id: 39,
        source: battle::Source::HeavySwing,
        study: StudyImpact::Staff,
        poison: false,
        blocker: Blocker::HeavySwing,
    },
];

/// The §B values, transcribed once so [`validate_definition`] can refuse a table
/// that drifted from the audit.
const AUDIT: [(u16, &str, Skill, u8, u16); 4] = [
    (42_040, "Combo", Skill::HandToHand, 3, 44),
    (42_041, "Wasp Sting", Skill::Dagger, 1, 41),
    (42_042, "Fast Blade", Skill::Sword, 2, 34),
    (42_043, "Heavy Swing", Skill::Staff, 1, 39),
];

/// Presentation metadata for the shared catalogue; the executor owns the math,
/// so the TP axis is the only numeric claim these rows make.
const DEFINITIONS: [weapon_skills::Definition; 4] = [
    damage(3, [1000, 2000, 3000]),
    damage(1, [1000; 3]),
    damage(2, [1000, 2000, 3000]),
    damage(1, [1000, 2000, 3000]),
];

const fn damage(hits: u8, ftp: [u16; 3]) -> weapon_skills::Definition {
    weapon_skills::Definition {
        hits,
        tp_axis: weapon_skills::TpAxis::Damage,
        // The one shared additional effect, Shield Break's Ice evasion down, is
        // not a legacy row's.
        effect: None,
        // The legacy rows scale the strike itself and carry no WSC.
        wsc: [0; 7],
        ftp,
        accuracy: [0; 3],
    }
}

pub fn index(id: Id) -> Option<usize> {
    EVERY.iter().position(|v| *v == id)
}
pub fn from_id(id: u16) -> Option<Id> {
    EVERY.into_iter().find(|v| v.id() == id)
}
pub fn entry(id: Id) -> Option<&'static Entry> {
    index(id).map(|i| &TABLES[i])
}
/// The row one legacy command answers; `None` for every other command.
pub fn for_command(command: Command) -> Option<&'static Entry> {
    TABLES.iter().find(|row| row.action.command() == command)
}
pub fn family(id: Id) -> Skill {
    entry(id).expect("validated legacy weapon-skill row").family
}
pub fn label(id: Id) -> &'static str {
    entry(id).expect("validated legacy weapon-skill row").label
}
pub fn menu_id(id: Id) -> u16 {
    entry(id)
        .expect("validated legacy weapon-skill row")
        .menu_id
}
pub fn hits(id: Id) -> u8 {
    entry(id).expect("validated legacy weapon-skill row").hits
}
pub fn source(id: Id) -> battle::Source {
    entry(id).expect("validated legacy weapon-skill row").source
}
pub fn poison(id: Id) -> bool {
    entry(id).expect("validated legacy weapon-skill row").poison
}
pub fn definition(id: Id) -> &'static weapon_skills::Definition {
    &DEFINITIONS[index(id).expect("validated legacy weapon-skill row")]
}

fn request_tag(command: Command) -> Option<u16> {
    crate::authority::Request {
        sequence: 0,
        command,
    }
    .encode()
    .ok()
    .map(|bytes| u16::from(bytes[9]))
}

/// Assert the table is closed, its ids unique, and its metadata still matches the
/// §B row values and the shared catalogue's own view of the same rows. Nothing is
/// read from or written to state.
pub fn validate_definition() -> Result<(), String> {
    validate_table(&EVERY, &TABLES, &AUDIT)
}

fn validate_table(
    every: &[Id],
    tables: &[Entry],
    audit: &[(u16, &'static str, Skill, u8, u16)],
) -> Result<(), String> {
    if every.len() != tables.len() || tables.len() != audit.len() {
        return Err("Legacy weapon-skill table is not closed".into());
    }
    for (i, id) in every.iter().copied().enumerate() {
        let row = &tables[i];
        let (audit_id, label, family, hits, menu_id) = audit[i];
        if every[..i].contains(&id) {
            return Err("Duplicate legacy weapon-skill row".into());
        }
        if id.id() != audit_id
            || !(ID_BASE..ID_BASE + tables.len() as u16).contains(&id.id())
            || row.label != label
            || row.family != family
            || row.hits != hits
            || row.menu_id != menu_id
            || request_tag(row.action.command()) != Some(row.menu_id)
            || row.source.label() != row.label
            || !Action::ALL.contains(&row.action)
            || row.poison != (id == Id::LegacyWaspSting)
            || for_command(row.action.command()).map(|found| found.label) != Some(row.label)
        {
            return Err("Legacy weapon-skill row differs from the audit table".into());
        }
        // The shared catalogue must present the same row it will execute.
        if Id::from_id(id.id()) != Ok(id)
            || id.family() != row.family
            || id.name() != row.label
            || id.required_skill() != REQUIRED_SKILL
            || weapon_skills::definition(id).hits != row.hits
            || definition(id).hits != row.hits
        {
            return Err("Legacy weapon-skill row differs from the shared catalogue".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_rows_keep_their_audited_metadata_and_resolve_through_the_shared_catalogue() {
        validate_definition().unwrap();
        assert_eq!(EVERY.len(), 4);
        assert_eq!(
            EVERY.map(|id| (family(id), hits(id), menu_id(id), poison(id))),
            [
                (Skill::HandToHand, 3, 44, false),
                (Skill::Dagger, 1, 41, true),
                (Skill::Sword, 2, 34, false),
                (Skill::Staff, 1, 39, false),
            ]
        );
        assert_eq!(
            EVERY.map(source),
            [
                battle::Source::Combo,
                battle::Source::WaspSting,
                battle::Source::FastBlade,
                battle::Source::HeavySwing,
            ]
        );
        assert_eq!(
            EVERY.map(|id| entry(id).unwrap().blocker),
            [
                Blocker::Combo,
                Blocker::WaspSting,
                Blocker::FastBlade,
                Blocker::HeavySwing,
            ]
        );
        for (i, id) in EVERY.into_iter().enumerate() {
            let row = entry(id).unwrap();
            assert_eq!(index(id), Some(i));
            assert_eq!(from_id(id.id()), Some(id));
            assert_eq!(request_tag(row.action.command()), Some(row.menu_id));
            assert_eq!(
                for_command(row.action.command()).map(|found| found.label),
                Some(row.label)
            );
            assert_eq!(Id::from_id(id.id()).unwrap(), id);
            assert_eq!(id.family(), row.family);
            assert_eq!(id.name(), row.label);
            assert_eq!(id.required_skill(), REQUIRED_SKILL);
            assert_eq!(definition(id).hits, row.hits);
        }
        assert!(entry(Id::RagingFists).is_none());
        assert!(for_command(Command::Attack).is_none());
    }

    #[test]
    fn legacy_metadata_checks_refuse_a_drifted_row() {
        let mut drifted = TABLES;
        drifted[0].hits = 2;
        assert!(validate_table(&EVERY, &drifted, &AUDIT).is_err());
        let mut drifted = TABLES;
        drifted[1].poison = false;
        assert!(validate_table(&EVERY, &drifted, &AUDIT).is_err());
        let mut drifted = TABLES;
        drifted[2].menu_id = 35;
        assert!(validate_table(&EVERY, &drifted, &AUDIT).is_err());
        let mut drifted = EVERY;
        drifted[3] = Id::LegacyCombo;
        assert!(validate_table(&drifted, &TABLES, &AUDIT).is_err());
    }
}
