//! The world's creature rigs as a recipe: which owned DAT each converted rig
//! comes from and with which export rule.
//!
//! A from-scratch build cannot copy rigs (they are converted owned assets),
//! so it records, per rig, what reproduces it: the owned source file and the
//! export rule, which together are the rig's key ([`Row::key`],
//! `<source>@<export>`), the package path and the fingerprint
//! ([`Creature::identity`]) the reference install gives. Tables and plans
//! name a rig by its key. The fingerprint is a reference check: an install
//! whose model file was patched converts to another one, and
//! [`Row::bake_any`] still bakes that rig ([`Outcome`]); `bake_rigs` writes
//! it under its own fingerprint and records key -> fingerprint in the
//! package's `rigs.keys` ([`Keys`]), through which the builder's registries
//! and `world_plan bake` find it. [`Row::bake`] keeps the strict check.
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

/// How a row's rig came out of an install ([`Row::bake_any`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The recorded fingerprint: the reference install's rig.
    Same,
    /// Another fingerprint: the model file changed and the rig was converted
    /// again from it with the row's rule (and its fit: a fit names clips and
    /// is checked against the file at conversion, so one that converts
    /// still holds).
    Rebuilt,
    /// The row's ENGINE-AUTHORED fit no longer converts on the changed file
    /// (the clip it names, or the measured burrow, is gone); the rig was
    /// converted with the plain export instead.
    PlainExport,
}

impl Outcome {
    /// The compat row's detail for a rig that is not [`Outcome::Same`].
    pub fn detail(self) -> &'static str {
        match self {
            Outcome::Same => "as recorded",
            Outcome::Rebuilt => "model file changed; rig rebuilt from your install",
            Outcome::PlainExport => {
                "model file changed; rig rebuilt from your install with the plain export \
                 (its hand-fitted clips do not fit the changed file)"
            }
        }
    }
}

/// Decide a row's rig from its conversions: `fitted` is the row's own
/// conversion, `plain` (asked for only when the row has a fit and the fitted
/// conversion fails) the plain export's. `T` is the converted rig.
pub fn resolve<T>(
    recorded: u64,
    has_fit: bool,
    fitted: Result<(T, u64), String>,
    plain: impl FnOnce() -> Result<(T, u64), String>,
) -> Result<(T, u64, Outcome), String> {
    match fitted {
        Ok((rig, got)) if got == recorded => Ok((rig, got, Outcome::Same)),
        Ok((rig, got)) => Ok((rig, got, Outcome::Rebuilt)),
        Err(e) if !has_fit => Err(e),
        Err(first) => match plain() {
            Ok((rig, got)) => Ok((rig, got, Outcome::PlainExport)),
            Err(e) => Err(format!("{first}; plain export: {e}")),
        },
    }
}

impl Row {
    /// The row's rig key: `<source>@<export>` with the export column as the
    /// table writes it (fit included), e.g. `ROM/165/115.DAT@owned`,
    /// `-@bat`. It names the rig in every committed table and plan; the
    /// fingerprint is only what the reference install gives.
    pub fn key(&self) -> String {
        format!("{}@{}{}", self.source, self.mode.name(), self.fit.suffix())
    }

    /// The package path of the rig an install gives with fingerprint
    /// `actual`: the recorded path when it is the recorded fingerprint,
    /// else `models/<actual>.creature` in place of a recorded
    /// `models/<recorded>.creature` (any other recorded path is kept).
    pub fn path_for(&self, actual: u64) -> String {
        let named = format!("{:016x}.creature", self.identity);
        match self.path.strip_suffix(&named) {
            Some(dir) if actual != self.identity => format!("{dir}{actual:016x}.creature"),
            _ => self.path.clone(),
        }
    }

    /// Convert the row's source as any install gives it: the recorded
    /// fingerprint is a reference check, not a requirement ([`resolve`]).
    /// Fails only when the source does not convert at all.
    pub fn bake_any(&self, owned: &Path) -> Result<(Creature, u64, Outcome), String> {
        let with_identity = |c: Result<Creature, String>| {
            let c = c?;
            let i = c.identity()?;
            Ok((c, i))
        };
        resolve(
            self.identity,
            !self.fit.is_empty(),
            with_identity(self.mode.convert_fitted(owned, &self.source, self.fit)),
            || with_identity(self.mode.convert(owned, &self.source)),
        )
    }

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
        let row = Row {
            identity,
            path: (*path).into(),
            source: (*source).into(),
            mode,
            fit,
        };
        if rows.iter().any(|r| r.key() == row.key()) {
            return Err(bad("rig key used twice"));
        }
        rows.push(row);
    }
    Ok(rows)
}

/// The header of a package's rig key file ([`Keys`]).
pub const KEYS_HEADER: &str = "FFXI_RIG_KEYS_V1";

/// One baked rig of a package's `rigs.keys`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    /// The rig key ([`Row::key`]).
    pub key: String,
    /// The fingerprint the recipe records (the reference install's).
    pub recorded: u64,
    /// The fingerprint of the rig this install gave.
    pub actual: u64,
    /// Where the package holds it.
    pub path: String,
}

/// A package's `rigs.keys`: what each rig key resolved to on the install the
/// package was built from. `bake_rigs bake` writes it beside `models/`; the
/// builder's registries and `world_plan bake` name rigs through it, so a
/// rig whose model file a patch changed is still found by its key.
///
/// Text form: [`KEYS_HEADER`], then `<key>\t<recorded>\t<actual>\t<path>`
/// per baked rig in recipe order (fingerprints as 16 hex digits). A rig the
/// install could not give has no row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keys(pub Vec<Key>);

impl Keys {
    pub fn encode(&self) -> String {
        let mut out = format!("{KEYS_HEADER}\n");
        for k in &self.0 {
            out += &format!(
                "{}\t{:016x}\t{:016x}\t{}\n",
                k.key, k.recorded, k.actual, k.path
            );
        }
        out
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        if lines.next() != Some(KEYS_HEADER) {
            return Err(format!("rig keys: expected {KEYS_HEADER}"));
        }
        let hex = |s: &str| {
            u64::from_str_radix(s, 16)
                .ok()
                .filter(|v| s.len() == 16 && *v != 0)
        };
        let mut keys: Vec<Key> = Vec::new();
        for (n, line) in lines.enumerate() {
            let bad = |what: &str| format!("rig keys line {}: {what}", n + 2);
            let f: Vec<&str> = line.split('\t').collect();
            let [key, recorded, actual, path] = f.as_slice() else {
                return Err(bad("expected 4 tab-separated fields"));
            };
            let (Some(recorded), Some(actual)) = (hex(recorded), hex(actual)) else {
                return Err(bad("fingerprints must be 16 hex digits, not zero"));
            };
            if !key.contains('@') || !valid_path(path) {
                return Err(bad("expected <source>@<export> and a .creature path"));
            }
            if keys.iter().any(|k| k.key == *key) {
                return Err(bad("rig key used twice"));
            }
            keys.push(Key {
                key: (*key).into(),
                recorded,
                actual,
                path: (*path).into(),
            });
        }
        Ok(Self(keys))
    }

    /// The baked rig a key names.
    pub fn get(&self, key: &str) -> Option<&Key> {
        self.0.iter().find(|k| k.key == key)
    }

    /// The baked rig whose recorded fingerprint is `recorded`.
    pub fn by_recorded(&self, recorded: u64) -> Option<&Key> {
        self.0.iter().find(|k| k.recorded == recorded)
    }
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
    fn keys_name_rows_by_source_and_export() {
        let rows = parse(
            "0000000000000001\tmodels/0000000000000001.creature\tROM/1/2.DAT\towned\n\
             00000000000000f0\tmodels/b.creature\t-\tbat\n\
             00000000000000f2\tmodels/d.creature\tROM/1/2.DAT\towned+strike-at10\n",
        )
        .unwrap();
        let keys: Vec<_> = rows.iter().map(Row::key).collect();
        assert_eq!(
            keys,
            [
                "ROM/1/2.DAT@owned",
                "-@bat",
                "ROM/1/2.DAT@owned+strike-at10"
            ]
        );
        // A rig the install gives with another fingerprint is written under
        // that fingerprint; a path that is not named by it is kept.
        assert_eq!(rows[0].path_for(1), "models/0000000000000001.creature");
        assert_eq!(rows[0].path_for(0xabc), "models/0000000000000abc.creature");
        assert_eq!(rows[1].path_for(0xabc), "models/b.creature");
        // Two rows with one key are refused.
        assert!(parse(
            "0000000000000001\tmodels/a.creature\tROM/1/2.DAT\towned\n\
             0000000000000002\tmodels/b.creature\tROM/1/2.DAT\towned\n"
        )
        .is_err());
    }

    #[test]
    fn a_changed_fingerprint_is_rebuilt_not_refused() {
        let plain = || -> Result<((), u64), String> { Ok(((), 9)) };
        let unused = || -> Result<((), u64), String> { panic!("plain export not needed") };
        // The recorded fingerprint.
        assert_eq!(
            resolve(5, true, Ok(((), 5)), unused).unwrap(),
            ((), 5, Outcome::Same)
        );
        // Another fingerprint: still baked, from the install.
        assert_eq!(
            resolve(5, false, Ok(((), 7)), unused).unwrap(),
            ((), 7, Outcome::Rebuilt)
        );
        // A hand-fitted row that still converts keeps its fit.
        assert_eq!(
            resolve(5, true, Ok(((), 7)), unused).unwrap(),
            ((), 7, Outcome::Rebuilt)
        );
        // A fit the changed file no longer allows takes the plain export.
        assert_eq!(
            resolve(5, true, Err("no at10".into()), plain).unwrap(),
            ((), 9, Outcome::PlainExport)
        );
        // A source that does not convert at all is still an error.
        assert!(resolve::<()>(5, false, Err("gone".into()), unused).is_err());
        let failed = resolve::<()>(5, true, Err("no at10".into()), || Err("gone".into()));
        assert_eq!(failed.unwrap_err(), "no at10; plain export: gone");
        assert!(Outcome::Rebuilt
            .detail()
            .contains("rebuilt from your install"));
    }

    #[test]
    fn rig_keys_round_trip_and_refuse_bad_rows() {
        let keys = Keys(vec![
            Key {
                key: "ROM/1/2.DAT@owned".into(),
                recorded: 1,
                actual: 1,
                path: "models/0000000000000001.creature".into(),
            },
            Key {
                key: "-@bat".into(),
                recorded: 0xf0,
                actual: 0xf1,
                path: "models/00000000000000f1.creature".into(),
            },
        ]);
        let text = keys.encode();
        assert!(text.starts_with("FFXI_RIG_KEYS_V1\nROM/1/2.DAT@owned\t0000000000000001\t"));
        let back = Keys::parse(&text).unwrap();
        assert_eq!(back, keys);
        assert_eq!(back.get("-@bat").unwrap().actual, 0xf1);
        assert_eq!(back.by_recorded(0xf0).unwrap().key, "-@bat");
        assert!(back.get("-@wasp").is_none());
        for bad in [
            "",
            "FFXI_RIG_KEYS_V2\n",
            "FFXI_RIG_KEYS_V1\nROM/1/2.DAT@owned\t0000000000000001\t0000000000000001\n",
            "FFXI_RIG_KEYS_V1\nROM/1/2.DAT\t0000000000000001\t0000000000000001\tmodels/a.creature\n",
            "FFXI_RIG_KEYS_V1\nA@owned\t0000000000000000\t0000000000000001\tmodels/a.creature\n",
            "FFXI_RIG_KEYS_V1\nA@owned\t0000000000000001\t1\tmodels/a.creature\n",
            "FFXI_RIG_KEYS_V1\nA@owned\t0000000000000001\t0000000000000001\t../a.creature\n",
            "FFXI_RIG_KEYS_V1\nA@owned\t0000000000000001\t0000000000000001\tmodels/a.creature\n\
             A@owned\t0000000000000002\t0000000000000002\tmodels/b.creature\n",
        ] {
            assert!(Keys::parse(bad).is_err(), "{bad:?}");
        }
    }

    fn recipe_text(name: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/game-recipe")
            .join(name);
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    /// The world rigs' keys and what each gives on `root`, four at a time.
    type Baked = Vec<(Row, Result<(u64, Outcome), String>)>;

    fn bake_every_row(root: &Path) -> Baked {
        let rows = parse(&recipe_text("world-rigs.tsv")).unwrap();
        let chunk = rows.len().div_ceil(4).max(1);
        std::thread::scope(|s| {
            let parts: Vec<_> = rows
                .chunks(chunk)
                .map(|part| {
                    s.spawn(move || {
                        part.iter()
                            .map(|r| (r.clone(), r.bake_any(root).map(|(_, f, o)| (f, o))))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
        })
    }

    /// No game data: every world-creatures.tsv row names a rig of the rig
    /// tables by key, with the fingerprint those tables record.
    #[test]
    fn world_creatures_name_rigs_by_key() {
        let mut keys = std::collections::BTreeMap::new();
        for row in parse(&recipe_text("world-rigs.tsv")).unwrap() {
            keys.insert(row.key(), row.identity);
        }
        for line in recipe_text("event-creatures.tsv").lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if line.starts_with('#') || f[0] == "identity" {
                continue;
            }
            let identity = u64::from_str_radix(f[0], 16).unwrap();
            keys.entry(format!("events/creatures/{}", f[1]))
                .or_insert(identity);
        }
        let mut rows = 0;
        for line in recipe_text("world-creatures.tsv").lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if line.starts_with('#') || f[0] == "registry" {
                continue;
            }
            let [registry, fingerprint, key] = f[..] else {
                panic!("{line:?}: expected registry, fingerprint, rig");
            };
            let recorded = keys
                .get(key)
                .unwrap_or_else(|| panic!("{registry}: no rig table gives {key}"));
            assert_eq!(format!("{recorded:016x}"), fingerprint, "{registry} {key}");
            rows += 1;
        }
        assert!(rows > 0);
    }

    /// Contract: on any install at or above the minimum client every world
    /// rig key gives a rig (a patched model file may give another
    /// fingerprint; the build still bakes it).
    #[test]
    fn every_rig_key_resolves_on_the_install() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let failed: Vec<_> = bake_every_row(Path::new(&root))
            .into_iter()
            .filter_map(|(row, got)| got.err().map(|e| format!("{}: {e}", row.key())))
            .collect();
        assert!(
            failed.is_empty(),
            "{} keys do not resolve: {failed:?}",
            failed.len()
        );
    }

    /// Reference: on the reference install every key gives exactly the
    /// fingerprint the recipe records.
    #[test]
    fn reference_install_gives_every_recorded_fingerprint() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let differ: Vec<_> = bake_every_row(Path::new(&root))
            .into_iter()
            .filter(|(row, got)| got.as_ref().ok() != Some(&(row.identity, Outcome::Same)))
            .map(|(row, got)| format!("{} {:016x}: {got:?}", row.key(), row.identity))
            .collect();
        assert!(differ.is_empty(), "{differ:?}");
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
