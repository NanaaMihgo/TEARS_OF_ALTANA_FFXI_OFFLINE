//! The world's creature rigs as a recipe: which owned DAT each converted rig
//! comes from and with which export rule.
//!
//! A from-scratch build cannot copy rigs (they are converted owned assets),
//! so it records, per rig, the key that reproduces it: its fingerprint, the
//! package path it is written to, the owned source file and the export
//! rule. Converting the source with that rule must give exactly that
//! fingerprint ([`Creature::identity`]); a recipe row that no longer
//! reproduces is an error, never a silent new rig.
//!
//! Text form (tab separated, `#` comments, rows sorted by fingerprint):
//! `<16 hex fingerprint>\t<relative path>\t<owned source>\t<export>`.
//! The export names are [`Mode::name`]; `bat`, `wasp` and `rabbit` are the
//! fixed bundled candidates, whose source column must be `-`. An
//! `assembled-<rule>` row's source is an assembled look's own file, drawn on
//! the rig of the base model it names (`Creature::load_owned_assembled`, as
//! `monster_models` exports it). An `owned`, `owned-stationary` or
//! `owned-hidden-defeat` export may carry an ENGINE-AUTHORED fit after its
//! name (`owned-hidden-defeat+surfaced`, `owned+strike-at30`:
//! [`crate::creature::Fit`]).
use crate::creature::{AssembledRule, Creature, Fit};
use std::path::Path;

/// One export rule of [`Creature`]'s owned loaders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Owned,
    OwnedDefeat,
    OwnedHiddenDefeat,
    OwnedAttackVariant,
    OwnedLayeredDeath,
    OwnedStationary,
    OwnedInteractable,
    OwnedNpc,
    OwnedMammet,
    OwnedLayered,
    OwnedBattleStance,
    OwnedDeathOverlay,
    /// An assembled look on its base model's rig.
    Assembled(AssembledRule),
    Bat,
    Wasp,
    Rabbit,
}

impl Mode {
    pub const ALL: [Mode; 21] = [
        Mode::Owned,
        Mode::OwnedDefeat,
        Mode::OwnedHiddenDefeat,
        Mode::OwnedAttackVariant,
        Mode::OwnedLayeredDeath,
        Mode::OwnedStationary,
        Mode::OwnedInteractable,
        Mode::OwnedNpc,
        Mode::OwnedMammet,
        Mode::OwnedLayered,
        Mode::OwnedBattleStance,
        Mode::OwnedDeathOverlay,
        Mode::Assembled(AssembledRule::Owned),
        Mode::Assembled(AssembledRule::Stationary),
        Mode::Assembled(AssembledRule::HiddenDefeat),
        Mode::Assembled(AssembledRule::Layered),
        Mode::Assembled(AssembledRule::BattleStance),
        Mode::Assembled(AssembledRule::DeathOverlay),
        Mode::Bat,
        Mode::Wasp,
        Mode::Rabbit,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Mode::Owned => "owned",
            Mode::OwnedDefeat => "owned-defeat",
            Mode::OwnedHiddenDefeat => "owned-hidden-defeat",
            Mode::OwnedAttackVariant => "owned-attack-variant",
            Mode::OwnedLayeredDeath => "owned-layered-death",
            Mode::OwnedStationary => "owned-stationary",
            Mode::OwnedInteractable => "owned-interactable",
            Mode::OwnedNpc => "owned-npc",
            Mode::OwnedMammet => "owned-mammet",
            Mode::OwnedLayered => "owned-layered",
            Mode::OwnedBattleStance => "owned-battle-stance",
            Mode::OwnedDeathOverlay => "owned-death-overlay",
            Mode::Assembled(AssembledRule::Owned) => "assembled-owned",
            Mode::Assembled(AssembledRule::Stationary) => "assembled-stationary",
            Mode::Assembled(AssembledRule::HiddenDefeat) => "assembled-hidden-defeat",
            Mode::Assembled(AssembledRule::Layered) => "assembled-layered",
            Mode::Assembled(AssembledRule::BattleStance) => "assembled-battle-stance",
            Mode::Assembled(AssembledRule::DeathOverlay) => "assembled-death-overlay",
            Mode::Bat => "bat",
            Mode::Wasp => "wasp",
            Mode::Rabbit => "rabbit",
        }
    }

    pub fn parse(name: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.name() == name)
    }

    /// The exports that take a [`Fit`].
    pub fn fits(self) -> bool {
        matches!(
            self,
            Mode::Owned | Mode::OwnedStationary | Mode::OwnedHiddenDefeat
        )
    }

    /// Convert `source` with this rule and an ENGINE-AUTHORED fit (an empty
    /// fit is [`Mode::convert`]).
    pub fn convert_fitted(self, owned: &Path, source: &str, fit: Fit) -> Result<Creature, String> {
        let rule = match self {
            _ if fit.is_empty() => return self.convert(owned, source),
            Mode::Owned => AssembledRule::Owned,
            Mode::OwnedStationary => AssembledRule::Stationary,
            Mode::OwnedHiddenDefeat => AssembledRule::HiddenDefeat,
            _ => return Err(format!("{source} ({}): export takes no fit", self.name())),
        };
        Creature::load_owned_fitted(owned, Path::new(source), rule, fit)
            .map_err(|e| format!("{source} ({}{}): {e}", self.name(), fit.suffix()))
    }

    /// The fixed candidates take no source file.
    pub fn fixed(self) -> bool {
        matches!(self, Mode::Bat | Mode::Wasp | Mode::Rabbit)
    }

    /// Convert `source` (relative to the install `owned`) with this rule.
    pub fn convert(self, owned: &Path, source: &str) -> Result<Creature, String> {
        let s = Path::new(source);
        match self {
            Mode::Owned => Creature::load_owned_candidate(owned, s),
            Mode::OwnedDefeat => Creature::load_owned_with_defeat(owned, s, true),
            Mode::OwnedHiddenDefeat => Creature::load_owned_hidden_defeat(owned, s),
            Mode::OwnedAttackVariant => Creature::load_owned_attack_variant(owned, s),
            Mode::OwnedLayeredDeath => Creature::load_owned_layered_death(owned, s),
            Mode::OwnedStationary => Creature::load_owned_stationary(owned, s),
            Mode::OwnedInteractable => Creature::load_owned_interactable(owned, s),
            Mode::OwnedNpc => Creature::load_owned_npc(owned, s),
            Mode::OwnedMammet => Creature::load_owned_mammet(owned, s),
            Mode::OwnedLayered => Creature::load_owned_layered(owned, s),
            Mode::OwnedBattleStance => Creature::load_owned_battle_stance(owned, s),
            Mode::OwnedDeathOverlay => Creature::load_owned_death_overlay(owned, s),
            Mode::Assembled(rule) => Creature::load_owned_assembled(owned, s, rule),
            Mode::Bat => Creature::load_bat(owned),
            Mode::Wasp => Creature::load_wasp(owned),
            Mode::Rabbit => Creature::load_rabbit(owned),
        }
        .map_err(|e| format!("{source} ({}): {e}", self.name()))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub identity: u64,
    pub path: String,
    pub source: String,
    pub mode: Mode,
    /// ENGINE-AUTHORED clip choices written after the export's name.
    pub fit: Fit,
}

impl Row {
    /// Convert the row's source and check the recorded fingerprint.
    pub fn bake(&self, owned: &Path) -> Result<Creature, String> {
        let creature = self.mode.convert_fitted(owned, &self.source, self.fit)?;
        let identity = creature.identity()?;
        if identity != self.identity {
            return Err(format!(
                "{}: {} ({}{}) now converts to {identity:016x}, the recipe records {:016x}",
                self.path,
                self.source,
                self.mode.name(),
                self.fit.suffix(),
                self.identity
            ));
        }
        Ok(creature)
    }
}

fn valid_path(path: &str) -> bool {
    path.ends_with(".creature")
        && !path.starts_with('/')
        && path.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        })
}

/// Parse a recipe; rows must be sorted by fingerprint, with unique
/// fingerprints and paths.
pub fn parse(text: &str) -> Result<Vec<Row>, String> {
    let mut rows: Vec<Row> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("rig recipe line {}: {what}", n + 1);
        let f: Vec<&str> = line.split('\t').collect();
        let [hash, path, source, mode] = f.as_slice() else {
            return Err(bad("expected 4 tab-separated fields"));
        };
        let identity = u64::from_str_radix(hash, 16)
            .ok()
            .filter(|i| hash.len() == 16 && *i != 0)
            .ok_or_else(|| bad("fingerprint must be 16 hex digits, not zero"))?;
        let (mode, fit) = Fit::split(mode)
            .and_then(|(name, fit)| Some((Mode::parse(name)?, fit)))
            .filter(|(mode, fit)| fit.is_empty() || mode.fits())
            .ok_or_else(|| bad("unknown export"))?;
        if !valid_path(path) {
            return Err(bad("path must be a plain relative .creature path"));
        }
        if mode.fixed() != (*source == "-")
            || (!mode.fixed() && (source.starts_with('/') || source.contains("..")))
        {
            return Err(bad(
                "source must be a relative install file (- for bat/wasp/rabbit)",
            ));
        }
        if let Some(last) = rows.last() {
            if last.identity >= identity {
                return Err(bad("rows must be sorted by fingerprint, each once"));
            }
        }
        if rows.iter().any(|r| r.path == *path) {
            return Err(bad("path used twice"));
        }
        rows.push(Row {
            identity,
            path: (*path).into(),
            source: (*source).into(),
            mode,
            fit,
        });
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_round_trip_by_name() {
        for mode in Mode::ALL {
            assert_eq!(Mode::parse(mode.name()), Some(mode));
        }
        assert_eq!(Mode::parse("cache"), None);
    }

    #[test]
    fn parses_sorted_rows() {
        let rows = parse(
            "# comment\n\
             0000000000000001\tmodels/a.creature\tROM/1/2.DAT\towned\n\
             00000000000000f0\tmodels/b.creature\t-\tbat\n\
             00000000000000f1\tmodels/c.creature\tROM4/8/3.DAT\tassembled-hidden-defeat\n\
             00000000000000f2\tmodels/d.creature\tROM/1/3.DAT\towned-hidden-defeat+surfaced+strike-at10\n",
        )
        .unwrap();
        assert_eq!(rows.len(), 4);
        assert!(rows[2].fit.is_empty());
        assert_eq!(rows[3].mode, Mode::OwnedHiddenDefeat);
        assert!(rows[3].fit.surfaced);
        assert_eq!(rows[3].fit.strike, Some(*b"at10"));
        assert_eq!(rows[3].fit.suffix(), "+surfaced+strike-at10");
        assert_eq!(rows[0].mode, Mode::Owned);
        assert_eq!(rows[1].identity, 0xf0);
        assert_eq!(rows[1].source, "-");
        assert_eq!(rows[2].mode, Mode::Assembled(AssembledRule::HiddenDefeat));
    }

    #[test]
    fn refuses_bad_rows() {
        for text in [
            "0000000000000002\tmodels/a.creature\tROM/1/2.DAT\towned\n\
             0000000000000001\tmodels/b.creature\tROM/1/2.DAT\towned\n",
            "0000000000000001\tmodels/a.creature\tROM/1/2.DAT\towned\n\
             0000000000000001\tmodels/b.creature\tROM/1/2.DAT\towned\n",
            "0000000000000001\tmodels/a.creature\tROM/1/2.DAT\towned\n\
             0000000000000002\tmodels/a.creature\tROM/1/2.DAT\towned\n",
            "0000000000000000\tmodels/a.creature\tROM/1/2.DAT\towned\n",
            "001\tmodels/a.creature\tROM/1/2.DAT\towned\n",
            "0000000000000001\t../a.creature\tROM/1/2.DAT\towned\n",
            "0000000000000001\t/models/a.creature\tROM/1/2.DAT\towned\n",
            "0000000000000001\tmodels/a.bin\tROM/1/2.DAT\towned\n",
            "0000000000000001\tmodels/a.creature\tROM/1/2.DAT\tcache\n",
            "0000000000000001\tmodels/a.creature\t-\towned\n",
            "0000000000000001\tmodels/a.creature\tROM/4/103.DAT\tbat\n",
            "0000000000000001\tmodels/a.creature\t../x.DAT\towned\n",
            "0000000000000001\tmodels/a.creature\tROM/1/2.DAT\n",
            // Fits: only after the three ordinary exports, each once, with
            // an attack or battle-stance tag other than at00.
            "0000000000000001\tmodels/a.creature\tROM/1/2.DAT\towned-npc+surfaced\n",
            "0000000000000001\tmodels/a.creature\tROM4/8/3.DAT\tassembled-owned+strike-at10\n",
            "0000000000000001\tmodels/a.creature\tROM/1/2.DAT\towned+strike-at00\n",
            "0000000000000001\tmodels/a.creature\tROM/1/2.DAT\towned+strike-idl0\n",
            "0000000000000001\tmodels/a.creature\tROM/1/2.DAT\towned+strike-at1\n",
            "0000000000000001\tmodels/a.creature\tROM/1/2.DAT\towned+surfaced+surfaced\n",
            "0000000000000001\tmodels/a.creature\tROM/1/2.DAT\towned+strike-at10+strike-at20\n",
            "0000000000000001\tmodels/a.creature\tROM/1/2.DAT\towned+lift\n",
            "0000000000000001\tmodels/a.creature\tROM/1/2.DAT\towned+\n",
        ] {
            assert!(parse(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn missing_source_is_an_error() {
        let dir = std::env::temp_dir().join(format!("rig-recipe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let row = Row {
            identity: 1,
            path: "models/a.creature".into(),
            source: "ROM/1/2.DAT".into(),
            mode: Mode::Owned,
            fit: Fit::default(),
        };
        assert!(row.bake(&dir).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
