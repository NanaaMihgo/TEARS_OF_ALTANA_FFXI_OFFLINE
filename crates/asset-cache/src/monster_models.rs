//! Gate M1: the engine-authored monster → owned model table.
//!
//! The engine is its own server, so which owned monster model a hostile
//! species renders with is engine content, not decoded retail data. Each row
//! names an owned monster model id (the owned slot table resolves file id =
//! 1300 + model id), the exact owned DAT it converts from, the export rule
//! used for its four presentation clips, a size, the expected converted cache
//! fingerprint and an honest confidence note. Rows are keyed by the hostile
//! actor name the engine reads from the owned zone entity-name tables, so
//! every actor of that species in every area renders with the same model.
//! Explicit `entity:xxxxxxxx` rows bind event-only non-PC participants without
//! treating a generic name such as `01` as a species in every zone.
use crate::creature::{AssembledRule, Creature, Fit};
use std::path::Path;

pub const SOURCE: &str = include_str!("monster_models.tsv");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Export {
    /// Ordinary owned rig with its own idle/run/strike/death clips.
    Owned,
    /// Owned rig that never walks; Move is an alias of its owned idle.
    OwnedStationary,
    /// An owned rig without a death clip; the defeated actor must be hidden.
    OwnedHiddenDefeat,
    /// An owned noncombatant with idle/move clips and explicit idle aliases
    /// for the unused strike and defeat presentation slots.
    OwnedInteractable,
    /// Mammet's actual body with its owned ded5 death aliased to Downed.
    OwnedMammet,
    /// re756: a town NPC's own model (`Creature::load_owned_npc`); never a
    /// hostile export.
    OwnedNpc,
    /// re767: a hostile body split into three PC-style bone layers
    /// (`Creature::load_owned_layered`: the shadows).
    OwnedLayered,
    /// re767: a hostile rig with no strike clip whose battle stance is its
    /// Strike (`Creature::load_owned_battle_stance`: the elementals).
    OwnedBattleStance,
    /// re778: a hostile rig whose `ded1` is a death overlay of its corpse
    /// layer (`Creature::load_owned_death_overlay`: the gnat).
    OwnedDeathOverlay,
    /// An assembled look (`Creature::load_owned_assembled`): the source is
    /// an owned part file with no rig of its own, drawn on the rig of the
    /// base model its `init` routine names, with that base file's clips
    /// chosen by the rule (`assembled-owned`, `assembled-hidden-defeat`,
    /// ...: the ordinary export of the same name, applied to the base).
    Assembled(AssembledRule),
    /// An existing converted cache in the package (path relative to the catalog).
    Cache,
}

/// The rules an assembled look can take, in the order the probe tries them.
pub const ASSEMBLED_RULES: [AssembledRule; 6] = [
    AssembledRule::Owned,
    AssembledRule::Stationary,
    AssembledRule::HiddenDefeat,
    AssembledRule::Layered,
    AssembledRule::BattleStance,
    AssembledRule::DeathOverlay,
];

impl Export {
    /// re767: an export that presents a hostile combatant (its own strike
    /// and death, or the explicit hostile aliases), never a friendly one.
    pub fn hostile(self) -> bool {
        matches!(
            self,
            Self::Owned
                | Self::OwnedStationary
                | Self::OwnedHiddenDefeat
                | Self::OwnedLayered
                | Self::OwnedBattleStance
                | Self::OwnedDeathOverlay
                | Self::Assembled(_)
        )
    }
    /// A rig that never walks (its Move is its idle).
    pub fn stationary(self) -> bool {
        matches!(
            self,
            Self::OwnedStationary | Self::Assembled(AssembledRule::Stationary)
        )
    }
    /// A rig without a death clip: the defeated actor is hidden.
    pub fn hidden_defeat(self) -> bool {
        matches!(
            self,
            Self::OwnedHiddenDefeat | Self::Assembled(AssembledRule::HiddenDefeat)
        )
    }
    /// The table's name of this export.
    pub fn name(self) -> &'static str {
        match self {
            Self::Owned => "owned",
            Self::OwnedStationary => "owned-stationary",
            Self::OwnedHiddenDefeat => "owned-hidden-defeat",
            Self::OwnedInteractable => "owned-interactable",
            Self::OwnedMammet => "owned-mammet",
            Self::OwnedNpc => "owned-npc",
            Self::OwnedLayered => "owned-layered",
            Self::OwnedBattleStance => "owned-battle-stance",
            Self::OwnedDeathOverlay => "owned-death-overlay",
            Self::Assembled(AssembledRule::Owned) => "assembled-owned",
            Self::Assembled(AssembledRule::Stationary) => "assembled-stationary",
            Self::Assembled(AssembledRule::HiddenDefeat) => "assembled-hidden-defeat",
            Self::Assembled(AssembledRule::Layered) => "assembled-layered",
            Self::Assembled(AssembledRule::BattleStance) => "assembled-battle-stance",
            Self::Assembled(AssembledRule::DeathOverlay) => "assembled-death-overlay",
            Self::Cache => "cache",
        }
    }
    fn parse(name: &str) -> Option<Self> {
        let all = [
            Self::Owned,
            Self::OwnedStationary,
            Self::OwnedHiddenDefeat,
            Self::OwnedInteractable,
            Self::OwnedMammet,
            Self::OwnedNpc,
            Self::OwnedLayered,
            Self::OwnedBattleStance,
            Self::OwnedDeathOverlay,
            Self::Cache,
        ];
        all.into_iter()
            .chain(ASSEMBLED_RULES.map(Self::Assembled))
            .find(|e| e.name() == name)
    }
    /// Convert an owned model file under `owned` by this export with an
    /// ENGINE-AUTHORED [`Fit`] (`owned`, `owned-stationary` and
    /// `owned-hidden-defeat` take one); an empty fit is [`Export::load`].
    pub fn load_fitted(
        self,
        owned: &Path,
        source: &Path,
        fit: Fit,
    ) -> Result<Creature, crate::character::CharacterError> {
        let rule = match self {
            _ if fit.is_empty() => return self.load(owned, source),
            Self::Owned => AssembledRule::Owned,
            Self::OwnedStationary => AssembledRule::Stationary,
            Self::OwnedHiddenDefeat => AssembledRule::HiddenDefeat,
            _ => {
                return Err(crate::character::CharacterError::Invalid(
                    "export takes no fit",
                ))
            }
        };
        Creature::load_owned_fitted(owned, source, rule, fit)
    }
    /// Whether this export takes a [`Fit`].
    pub fn fits(self) -> bool {
        matches!(
            self,
            Self::Owned | Self::OwnedStationary | Self::OwnedHiddenDefeat
        )
    }
    /// Convert an owned model file under `owned` by this export (not
    /// [`Export::Cache`], which reads a package file).
    pub fn load(
        self,
        owned: &Path,
        source: &Path,
    ) -> Result<Creature, crate::character::CharacterError> {
        match self {
            Self::Owned => Creature::load_owned_candidate(owned, source),
            Self::OwnedStationary => Creature::load_owned_stationary(owned, source),
            Self::OwnedHiddenDefeat => Creature::load_owned_hidden_defeat(owned, source),
            Self::OwnedInteractable => Creature::load_owned_interactable(owned, source),
            Self::OwnedMammet => Creature::load_owned_mammet(owned, source),
            Self::OwnedNpc => Creature::load_owned_npc(owned, source),
            Self::OwnedLayered => Creature::load_owned_layered(owned, source),
            Self::OwnedBattleStance => Creature::load_owned_battle_stance(owned, source),
            Self::OwnedDeathOverlay => Creature::load_owned_death_overlay(owned, source),
            Self::Assembled(rule) => Creature::load_owned_assembled(owned, source, rule),
            Self::Cache => Err(crate::character::CharacterError::Invalid(
                "a package cache is not an owned export",
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Confidence {
    Low,
    Medium,
    High,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: String,
    pub family: String,
    /// Owned monster model id; `None` for an existing package cache.
    pub model: Option<u16>,
    pub source: String,
    pub export: Export,
    /// ENGINE-AUTHORED clip choices after the export's name (`+surfaced`,
    /// `+strike-<tag>`); empty for most rows.
    pub fit: Fit,
    pub scale: f32,
    pub identity: u64,
    pub confidence: Confidence,
    pub note: String,
}

impl Row {
    /// Short file name for the converted cache of this row's model.
    pub fn cache_name(&self) -> String {
        match self.model {
            Some(model) => format!("{model}-{}.creature", self.family),
            None => format!("{}-{:016x}.creature", self.family, self.identity),
        }
    }
    /// Convert the row's owned model (or read its package cache) and check the
    /// converted fingerprint against the authored one.
    pub fn load(&self, owned: &Path, catalog_dir: &Path) -> Result<Creature, String> {
        checked(self.load_any(owned, catalog_dir)?, self)
    }

    /// The row's rig as this install gives it, without the recorded
    /// identity check: a patched model file converts to another identity,
    /// which the caller reports (the identity is the reference install's).
    pub fn load_any(&self, owned: &Path, catalog_dir: &Path) -> Result<Creature, String> {
        let source = Path::new(&self.source);
        match self.export {
            Export::Cache => return Creature::read(&catalog_dir.join(source)),
            export => export.load_fitted(owned, source, self.fit),
        }
        .map_err(|e| format!("{}: {e}", self.name))
    }
}

fn checked(creature: Creature, row: &Row) -> Result<Creature, String> {
    let identity = creature.identity()?;
    if identity != row.identity {
        return Err(format!(
            "{}: converted model {identity:016x} differs from authored {:016x}",
            row.name, row.identity
        ));
    }
    Ok(creature)
}

pub fn table() -> Result<Vec<Row>, String> {
    parse(SOURCE)
}

pub fn lookup<'a>(rows: &'a [Row], name: &str) -> Option<&'a Row> {
    rows.iter().find(|r| r.name == name)
}

/// re765: the owned models of the `lsb-model:<model>` rows (re756's
/// LandSandBoat species, found only by a spawn's pool model), sorted and
/// without models another row of the table already renders with another
/// rig. re789: a row drawing the same converted rig (an event or battlefield
/// actor's `entity:` row on the species' own model, as re781's second
/// Quadav and re789's Antican trio) leaves the species in the set.
pub fn species_models() -> Result<Vec<u16>, String> {
    let rows = table()?;
    let mut out: Vec<u16> = rows
        .iter()
        .filter(|r| r.name.starts_with("lsb-model:"))
        .filter(|r| {
            !rows.iter().any(|o| {
                !o.name.starts_with("lsb-model:") && o.model == r.model && o.identity != r.identity
            })
        })
        .filter_map(|r| r.model)
        .collect();
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

/// re752: the rig of a field monster: the species row of its LandSandBoat
/// pool's look model, the client model id LandSandBoat records (the first
/// such row by name among the ordinary owned rigs), else its name's row. The
/// model comes first: one name covers several models (Akbaba is 444 on La
/// Theine Plateau and 445 in Tahrongi Canyon), and its name's row holds one.
pub fn lookup_field<'a>(rows: &'a [Row], name: &str, model: Option<u16>) -> Option<&'a Row> {
    let named = lookup(rows, name);
    named
        .filter(|r| model.is_some() && r.model == model)
        .or_else(|| {
            let model = model?;
            rows.iter()
                .filter(|r| {
                    !r.name.starts_with("entity:") && r.model == Some(model) && r.export.hostile()
                })
                .min_by(|a, b| a.name.cmp(&b.name))
        })
        .or(named)
}

/// The row area monster `id` is drawn by: its own `entity:` row, else
/// [`lookup_field`]'s.
pub fn lookup_actor<'a>(rows: &'a [Row], id: u32, name: &str) -> Option<&'a Row> {
    lookup(rows, &format!("entity:{id:08x}")).or_else(|| lookup_field(rows, name, field_model(id)))
}

/// re752: the LandSandBoat pool look model of field spawn `id`, if it is a
/// LandSandBoat row.
pub fn field_model(id: u32) -> Option<u16> {
    let spawn = world_core::field_spawns::spawn(id)?;
    let t = world_core::lsb_mobs::tables().ok()?;
    t.pool(t.spawn(spawn.lsb?)?).map(|p| p.model)
}

pub(crate) fn parse(text: &str) -> Result<Vec<Row>, String> {
    let mut rows: Vec<Row> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("monster model table line {}: {what}", n + 1);
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 9 || f.iter().any(|s| s.is_empty()) {
            return Err(bad("expected 9 non-empty tab-separated fields"));
        }
        let (export, fit) = Fit::split(f[4])
            .and_then(|(name, fit)| Some((Export::parse(name)?, fit)))
            .filter(|(export, fit)| fit.is_empty() || export.fits())
            .ok_or_else(|| bad("unknown export"))?;
        let model = match (f[2], export) {
            ("-", Export::Cache) => None,
            (m, export) if export != Export::Cache => {
                Some(m.parse::<u16>().map_err(|_| bad("model id"))?)
            }
            _ => return Err(bad("model id / export mismatch")),
        };
        let scale: f32 = f[5].parse().map_err(|_| bad("scale"))?;
        let identity = u64::from_str_radix(f[6], 16).map_err(|_| bad("identity"))?;
        let confidence = match f[7] {
            "high" => Confidence::High,
            "medium" => Confidence::Medium,
            "low" => Confidence::Low,
            _ => return Err(bad("confidence")),
        };
        let source = Path::new(f[3]);
        if f[6].len() != 16
            || identity == 0
            || !(0.1..=4.).contains(&scale)
            || source
                .components()
                .any(|c| !matches!(c, std::path::Component::Normal(_)))
            || rows.iter().any(|r| r.name == f[0])
            || rows
                .iter()
                .any(|r| r.model == model && model.is_some() && r.identity != identity)
        {
            return Err(bad("invalid, duplicate or inconsistent row"));
        }
        rows.push(Row {
            name: f[0].into(),
            family: f[1].into(),
            model,
            source: f[3].into(),
            export,
            fit,
            scale,
            identity,
            confidence,
            note: f[8].into(),
        });
    }
    if rows.is_empty() {
        return Err("Empty monster model table.".into());
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authored_table_is_consistent() {
        let rows = table().unwrap();
        assert!(rows.len() >= 100);
        // Every family keeps one name→model choice per species and a model id
        // always converts to the same cache in every row that names it.
        for row in &rows {
            for other in &rows {
                if row.model.is_some() && row.model == other.model {
                    assert_eq!(row.identity, other.identity);
                    assert_eq!(row.family, other.family, "{}", row.name);
                }
            }
        }
        let get = |n| lookup(&rows, n).unwrap();
        // Plural "Bats" names are the three-bat swarm, single bats are not.
        assert_eq!(get("Ding Bats").model, Some(260));
        assert_eq!(get("Moon Bat").model, Some(257));
        // Beastmen render as their own nation's beastman, never a goblin or a Hume.
        assert_eq!(get("Orcish Fodder").family, "orc");
        assert_eq!(get("Young Quadav").family, "quadav");
        assert_eq!(get("Yagudo Initiate").family, "yagudo");
        assert_eq!(get("Tunnel Worm").export, Export::OwnedStationary);
        assert!(lookup(&rows, "Maat").is_none());
    }
    #[test]
    fn owned_rows_reproduce_their_authored_fingerprints() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let rows = table().unwrap();
        for name in [
            "Orcish Fodder",
            "Ding Bats",
            "Tunnel Worm",
            "Goobbue",
            "entity:01098014",
            "entity:01098020",
            "entity:01098016",
            "entity:01098017",
            "entity:01098019",
            "Mammet-19 Epsilon",
            // re807: the two Jugner Forest [S] quest Orcs.
            "entity:01052176",
            "entity:01052178",
            // re814: La Vaule [S]'s battlefield dragon.
            "entity:01055131",
            // re835: Jugner Forest's mission 10 treant.
            "entity:010681dd",
            // Ark Angel GK's Wyvern (its own look, 780) and a Detector's
            // Caretaker (`world_core::monster_pets`).
            "entity:010b4016",
            "entity:010b1004",
            // The Dynamis dragoons' wyverns (look 761).
            "lsb-model:761",
        ] {
            let row = lookup(&rows, name).unwrap();
            row.load(Path::new(&root), Path::new(".")).unwrap();
        }
    }
    /// re724: every catalog hostile the packaged world drew as a Hume
    /// stand-in (`monster_models event-missing`) converts to its authored
    /// rig, which the event creature registry now carries.
    #[test]
    fn hume_stand_in_hostiles_convert_to_their_authored_rigs() {
        let rows = table().unwrap();
        let names = [
            "Orcish Fodder",
            "Goblin Ambusher",
            "Ghoul",
            "Fodderchief Vokdek",
            "Sureshot Snatgat",
            "Strongarm Zodvad",
            "Boggelmann",
            "Minotaur",
            "Mammet-19 Epsilon",
            "Lioumere",
            "Bugbby",
            "Ul'aern",
            "Imperial Gear",
            "Imperial Gears",
        ];
        let identities: std::collections::BTreeSet<u64> = names
            .iter()
            .map(|n| lookup(&rows, n).unwrap().identity)
            .collect();
        assert_eq!(identities.len(), names.len());
        assert_eq!(lookup(&rows, "Orcish Fodder").unwrap().model, Some(616));
        let Some(root) = owned_tests::reference() else {
            return;
        };
        for name in names {
            let rig = lookup(&rows, name)
                .unwrap()
                .load(Path::new(&root), Path::new("."))
                .unwrap();
            assert!(!rig
                .mesh(crate::creature::Motion::Idle, 0.)
                .unwrap()
                .is_empty());
        }
    }
    /// re765: the battle-effect `species` set: the lsb-model rows' models,
    /// none another row renders, each one's converted identity naming it
    /// back (the battle runtime finds a drawn rig's routines by identity).
    /// re789: the Zilart battlefield opponents are drawn on their
    /// LandSandBoat looks (entity rows, found before their name), not the
    /// Hume stand-in; the species set keeps the Antica looks they share.
    #[test]
    fn zilart_opponents_have_their_own_models() {
        let rows = table().unwrap();
        for (entity, model) in [
            (0x010a8001u32, 1297u16),
            (0x010a8002, 1280),
            (0x010a8003, 1270),
            (0x010b3001, 799),
            (0x010b5003, 776),
            (0x010b4001, 784),
            (0x010b4004, 786),
            (0x010b400d, 785),
            (0x010b4010, 787),
            (0x010b4013, 788),
            (0x01024009, 1309),
            (0x0102400a, 779),
        ] {
            let row = lookup(&rows, &format!("entity:{entity:08x}")).unwrap();
            assert_eq!(row.model, Some(model), "{entity:08x}");
        }
        let species = species_models().unwrap();
        assert!(species.contains(&1297) && species.contains(&1280));
    }
    /// re924: every event-only cast member with a LandSandBoat model of its
    /// own (`world_core::lsb_npcs::event_cast`) has an entity row on that
    /// model, so the event rigs are baked for it; with the owned install
    /// each converts to its recorded fingerprint.
    #[test]
    fn the_glint_cast_has_entity_rows_on_its_own_models() {
        let rows = table().unwrap();
        let cast: Vec<_> = world_core::lsb_npcs::event_cast(138).collect();
        assert!(!cast.is_empty());
        for (id, name, model) in &cast {
            let row =
                lookup(&rows, &format!("entity:{id:08x}")).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(row.model, Some(*model), "{name}");
        }
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let mut seen = std::collections::BTreeSet::new();
        for (id, name, _) in &cast {
            let row = lookup(&rows, &format!("entity:{id:08x}")).unwrap();
            if !seen.insert(row.identity) {
                continue;
            }
            let rig = row
                .load(Path::new(&root), Path::new("."))
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(rig.identity().unwrap(), row.identity, "{name}");
        }
    }

    /// Every monster a quest calls is drawn: with a rig of its own row or its
    /// name's, or dressed as a person (`world_core::lsb_npcs::appearance`).
    #[test]
    fn every_quest_monster_has_a_body() {
        let rows = table().unwrap();
        let bare: Vec<String> = world_core::quest_spawns::table()
            .unwrap()
            .iter()
            .filter(|s| {
                matches!(
                    s.caller,
                    world_core::quest_spawns::Caller::Quest(..)
                        | world_core::quest_spawns::Caller::Mission(_)
                )
            })
            .filter(|s| {
                lookup(&rows, &format!("entity:{:08x}", s.id))
                    .or_else(|| lookup(&rows, &s.name))
                    .is_none()
                    && world_core::lsb_npcs::appearance(s.id).is_none()
            })
            .map(|s| format!("{} {:#010x}", s.name, s.id))
            .collect();
        assert!(bare.is_empty(), "{bare:#?}");
    }

    #[test]
    fn species_models_are_the_landsandboat_rows_and_resolve_by_identity() {
        let rows = table().unwrap();
        let models = species_models().unwrap();
        assert!(models.len() >= 100, "{}", models.len());
        assert!(models.windows(2).all(|w| w[0] < w[1]));
        for m in [416u16, 392, 340, 396, 408] {
            assert!(models.contains(&m), "{m}");
        }
        for m in &models {
            let row = lookup(&rows, &format!("lsb-model:{m}")).unwrap();
            assert!(rows.iter().all(|o| o.name.starts_with("lsb-model:")
                || o.model != Some(*m)
                || o.identity == row.identity));
            let named = crate::action_effects::battle::creature_model(row.identity);
            // An identity shared with an earlier row (one owned rig under
            // two model ids) names that row's model, whose routines the
            // rig then plays.
            assert!(named.is_some(), "{m}");
        }
    }
    /// re756: the LandSandBoat look-model rows are found by a spawn's pool
    /// model, never by name, and convert to their authored rigs with their
    /// own move, strike and death clips.
    #[test]
    fn landsandboat_model_rows_are_found_by_pool_model() {
        let rows = table().unwrap();
        let lsb: Vec<&Row> = rows
            .iter()
            .filter(|r| r.name.starts_with("lsb-model:"))
            .collect();
        assert!(lsb.len() >= 100, "{}", lsb.len());
        for r in &lsb {
            assert_eq!(r.name, format!("lsb-model:{}", r.model.unwrap()));
            assert!(r.export.hostile(), "{}", r.name);
        }
        // Opo-opo 416, sapling 392, sheep 340, crawler 396, beetle 408.
        for (name, model, family) in [
            ("Young Opo-opo", 416, "opo_opo"),
            ("Wandering Sapling", 392, "sapling"),
            ("Mad Sheep", 340, "sheep"),
            ("Crawler", 396, "crawler"),
            ("Stag Beetle", 408, "beetle"),
        ] {
            assert!(lookup(&rows, name).is_none(), "{name}");
            let row = lookup_field(&rows, name, Some(model)).unwrap();
            assert_eq!((row.model, row.family.as_str()), (Some(model), family));
        }
        let Some(root) = owned_tests::reference() else {
            return;
        };
        for model in [416u16, 392, 340, 396, 408] {
            let row = lookup(&rows, &format!("lsb-model:{model}")).unwrap();
            let rig = row.load(Path::new(&root), Path::new(".")).unwrap();
            for motion in [
                crate::creature::Motion::Move,
                crate::creature::Motion::Strike,
                crate::creature::Motion::Downed,
            ] {
                assert!(rig.period(motion).unwrap() > 0.);
            }
        }
    }

    /// A field monster's look model decides before its name: Akbaba is model
    /// 444 on La Theine Plateau and the name's row holds the roc-like 336.
    #[test]
    fn the_look_model_decides_before_the_name() {
        let rows = table().unwrap();
        for (name, model) in [("Akbaba", 444), ("Akbaba", 445), ("Zu", 445), ("Zu", 336)] {
            let row = lookup_field(&rows, name, Some(model)).unwrap();
            assert_eq!(row.model, Some(model), "{name}");
        }
        assert_eq!(
            lookup_field(&rows, "Akbaba", None).unwrap().model,
            Some(336)
        );
        // Every field spawn whose look model has a rig is given that model.
        for spawn in world_core::field_spawns::table().unwrap() {
            let Some(model) = field_model(spawn.id) else {
                continue;
            };
            let held = rows.iter().any(|r| {
                !r.name.starts_with("entity:") && r.model == Some(model) && r.export.hostile()
            });
            if held && lookup(&rows, &format!("entity:{:08x}", spawn.id)).is_none() {
                let row = lookup_actor(&rows, spawn.id, &spawn.name).unwrap();
                assert_eq!(row.model, Some(model), "{:#x} {}", spawn.id, spawn.name);
            }
        }
    }

    /// re767: the rows re767 added are found by their pool models: the
    /// gigas whose flaps the reader now takes, the shadows (layered), the
    /// elementals (battle stance) and the later model range (2033 gnole,
    /// resolved through `formats::ftable::model_slot`), and convert to
    /// their authored rigs.
    #[test]
    fn re767_rows_are_found_by_pool_model_and_convert() {
        let rows = table().unwrap();
        for (model, family, export) in [
            (708u16, "gigas", Export::Owned),
            (384, "hecteyes", Export::Owned),
            (531, "shadow", Export::OwnedLayered),
            (436, "elemental", Export::OwnedBattleStance),
            (440, "elemental", Export::OwnedBattleStance),
            (2033, "gnole", Export::Owned),
            (2012, "gnat", Export::OwnedDeathOverlay),
        ] {
            let row = lookup_field(&rows, "no such name", Some(model)).unwrap();
            assert_eq!(
                (row.family.as_str(), row.export),
                (family, export),
                "{model}"
            );
        }
        assert_eq!(formats::ftable::model_slot(2033), 51795 + 533);
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let tables = formats::ftable::FileTables::open(Path::new(&root)).unwrap();
        for model in [708u16, 384, 531, 436, 440, 2033, 2246, 2012] {
            let row = lookup(&rows, &format!("lsb-model:{model}")).unwrap();
            let file = tables
                .resolve(formats::ftable::model_slot(model) as usize)
                .unwrap();
            assert_eq!(file.relative_path(), row.source, "{model}");
            row.load(Path::new(&root), Path::new(".")).unwrap();
        }
    }

    /// re904: the SoA frontier species of Foret de Hennetiel and Sih Gates
    /// are found by their LandSandBoat pool models and convert to their
    /// authored owned rigs with their own move, strike and defeat clips.
    #[test]
    fn re904_frontier_rows_are_found_by_pool_model_and_convert() {
        let rows = table().unwrap();
        let expected = [
            (294u16, "slime", Export::Owned),
            (349, "pugil", Export::Owned),
            (1350, "eft", Export::Owned),
            (1353, "diremite", Export::Owned),
            (1729, "orobon", Export::Owned),
            (1748, "chigoe", Export::OwnedHiddenDefeat),
            (1934, "leech", Export::Owned),
            (1936, "bee", Export::Owned),
            (2013, "gnat", Export::OwnedDeathOverlay),
            (2150, "elemental", Export::Owned),
            (2151, "elemental", Export::Owned),
            (2520, "velkk", Export::Owned),
            (2525, "velkk", Export::Owned),
            (2530, "leafkin", Export::Owned),
            (2535, "twitherym", Export::Owned),
            (2536, "twitherym", Export::Owned),
            (2545, "chapuli", Export::Owned),
            (2555, "craklaw", Export::Owned),
            (2565, "umbril", Export::Owned),
            (2570, "acuex", Export::Owned),
            (2575, "heartwing", Export::Owned),
            (2666, "frog", Export::Owned),
        ];
        for (model, family, export) in expected {
            let row = lookup_field(&rows, "no such name", Some(model)).unwrap();
            assert_eq!(row.name, format!("lsb-model:{model}"));
            assert_eq!(
                (row.family.as_str(), row.export),
                (family, export),
                "{model}"
            );
        }
        // Not rows: the notorious Numbing Blossom 2776 and Pungent Fungus
        // 2775 (owned-npc bodies, no move or strike clip) and the Fomor
        // Pioneer 2867 (no single owned creature rig).
        for model in [2775u16, 2776, 2867] {
            assert!(lookup_field(&rows, "no such name", Some(model)).is_none());
        }
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let tables = formats::ftable::FileTables::open(Path::new(&root)).unwrap();
        for (model, _, export) in expected {
            let row = lookup(&rows, &format!("lsb-model:{model}")).unwrap();
            let file = tables
                .resolve(formats::ftable::model_slot(model) as usize)
                .unwrap();
            assert_eq!(file.relative_path(), row.source, "{model}");
            let rig = row.load(Path::new(&root), Path::new(".")).unwrap();
            let mut motions = vec![
                crate::creature::Motion::Move,
                crate::creature::Motion::Strike,
            ];
            if export != Export::OwnedHiddenDefeat {
                motions.push(crate::creature::Motion::Downed);
            }
            for motion in motions {
                assert!(rig.period(motion).unwrap() > 0., "{model} {motion:?}");
            }
        }
    }

    /// re905: the [S] glacier and Castle Zvahl Baileys [S] species re860
    /// left without a rig are found by their pool models, each on its own
    /// owned file (never another creature's), and convert to their authored
    /// rigs with their own move and strike clips (the gargouille has no
    /// `ded0`: hidden at defeat).
    #[test]
    fn re905_rows_are_found_by_pool_model_and_convert() {
        let rows = table().unwrap();
        let cases: [(u16, &str, Export); 20] = [
            (271, "gigas", Export::Owned),
            (274, "gigas", Export::Owned),
            (275, "gigas", Export::Owned),
            (421, "dragon", Export::Owned),
            (747, "demon", Export::Owned),
            (750, "demon", Export::Owned),
            (752, "demon", Export::Owned),
            (755, "demon", Export::Owned),
            (1360, "taurus", Export::Owned),
            (1841, "corpselight", Export::Owned),
            (2218, "demon", Export::Owned),
            (2219, "demon", Export::Owned),
            (2220, "demon", Export::Owned),
            (2221, "demon", Export::Owned),
            (2222, "amphiptere", Export::Owned),
            (2223, "ruszor", Export::Owned),
            (2225, "gargouille", Export::OwnedHiddenDefeat),
            (2236, "imp", Export::Owned),
            (265, "ahriman", Export::Owned),
            (2046, "orc", Export::Owned),
        ];
        for (model, family, export) in cases {
            let row = lookup_field(&rows, "no such name", Some(model)).unwrap();
            assert_eq!(
                (row.family.as_str(), row.export, row.model),
                (family, export, Some(model)),
                "{model}"
            );
            assert_eq!(
                crate::action_effects::battle::creature_model(row.identity),
                Some(model)
            );
        }
        // Count Halphas (re861) draws the same owned kindred as model 2219.
        assert_eq!(
            lookup(&rows, "entity:0108810c").unwrap().identity,
            lookup(&rows, "lsb-model:2219").unwrap().identity
        );
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let tables = formats::ftable::FileTables::open(Path::new(&root)).unwrap();
        for (model, _, export) in cases {
            let row = lookup(&rows, &format!("lsb-model:{model}")).unwrap();
            let file = tables
                .resolve(formats::ftable::model_slot(model) as usize)
                .unwrap();
            assert_eq!(file.relative_path(), row.source, "{model}");
            let rig = row.load(Path::new(&root), Path::new(".")).unwrap();
            let mut motions = vec![
                crate::creature::Motion::Move,
                crate::creature::Motion::Strike,
            ];
            if export == Export::Owned {
                motions.push(crate::creature::Motion::Downed);
            }
            for motion in motions {
                assert!(rig.period(motion).unwrap() > 0., "{model} {motion:?}");
            }
        }
    }

    /// re911: the species of Castle Zvahl Keep [S], Kamihr Drifts and Woh
    /// Gates without a rig are found by pool model; with owned data each is
    /// its model slot's own file and loads with its own move, strike and
    /// death clips. 2814 (no creature motion) and 2804 (an owned-npc body
    /// with no move or strike) are not rows.
    #[test]
    fn re911_rows_are_found_by_pool_model_and_convert() {
        let rows = table().unwrap();
        let cases: [(u16, &str); 24] = [
            (1048, "orc"),
            (1053, "quadav"),
            (1054, "quadav"),
            (1055, "quadav"),
            (1084, "yagudo"),
            (1085, "yagudo"),
            (1845, "vampyr"),
            (2044, "orc"),
            (2047, "orc"),
            (2050, "orc"),
            (2053, "orc"),
            (2078, "yagudo"),
            (2081, "yagudo"),
            (2119, "quadav"),
            (2124, "quadav"),
            (2129, "quadav"),
            (2237, "imp"),
            (2195, "yztarg"),
            (2600, "raaz"),
            (2663, "sheep"),
            (2664, "ram"),
            (1365, "hippogryph"),
            (2239, "frog"),
            (2605, "dullahan"),
        ];
        for (model, family) in cases {
            let row = lookup_field(&rows, "no such name", Some(model)).unwrap();
            assert_eq!(
                (row.family.as_str(), row.export, row.model),
                (family, Export::Owned, Some(model)),
                "{model}"
            );
            assert_eq!(
                crate::action_effects::battle::creature_model(row.identity),
                Some(model)
            );
        }
        for model in [2804, 2814] {
            assert!(lookup(&rows, &format!("lsb-model:{model}")).is_none());
        }
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let tables = formats::ftable::FileTables::open(Path::new(&root)).unwrap();
        for (model, _) in cases {
            let row = lookup(&rows, &format!("lsb-model:{model}")).unwrap();
            let file = tables
                .resolve(formats::ftable::model_slot(model) as usize)
                .unwrap();
            assert_eq!(file.relative_path(), row.source, "{model}");
            let rig = row.load(Path::new(&root), Path::new(".")).unwrap();
            for motion in [
                crate::creature::Motion::Move,
                crate::creature::Motion::Strike,
                crate::creature::Motion::Downed,
            ] {
                assert!(rig.period(motion).unwrap() > 0., "{model} {motion:?}");
            }
        }
    }

    #[test]
    fn owned_mammet_body_keeps_its_punch_and_partial_death() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let rows = table().unwrap();
        let rig = lookup(&rows, "Mammet-19 Epsilon")
            .unwrap()
            .load(Path::new(&root), Path::new("."))
            .unwrap();
        assert_eq!(rig.bone_count(), 94);
        let idle = rig.mesh(crate::creature::Motion::Idle, 0.).unwrap();
        for motion in [
            crate::creature::Motion::Strike,
            crate::creature::Motion::Downed,
        ] {
            let posed = rig.mesh(motion, rig.period(motion).unwrap() * 0.5).unwrap();
            assert_eq!(posed.indices, idle.indices);
            assert!(posed
                .vertices
                .iter()
                .flat_map(|v| v.position)
                .all(f32::is_finite));
            assert!(posed
                .vertices
                .iter()
                .zip(&idle.vertices)
                .any(|(a, b)| a.position != b.position));
        }
    }
    #[test]
    fn owned_event_character_rigs_accept_their_single_part_motion_banks() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let rows = table().unwrap();
        for (entity, motion_file, routine) in [
            ("entity:01098014", "ROM/69/118.DAT", *b"tlc0"),
            ("entity:01098014", "ROM/69/118.DAT", *b"zet0"),
            ("entity:01098020", "ROM/69/44.DAT", *b"tlc0"),
            ("entity:01098020", "ROM/69/43.DAT", *b"thk1"),
        ] {
            let rig = lookup(&rows, entity)
                .unwrap()
                .load(root, Path::new("."))
                .unwrap();
            let bytes = std::fs::read(root.join(motion_file)).unwrap();
            let routine = crate::original_emote::EventRoutine::resolve_creature(
                &bytes,
                routine,
                rig.bone_count(),
            )
            .unwrap_or_else(|error| panic!("{entity} {motion_file} {routine:?}: {error}"));
            for tick in [0., 15., 40., 80.] {
                let mesh = rig
                    .event_mesh(crate::creature::Motion::Idle, 0., &routine, tick)
                    .unwrap();
                assert!(!mesh.is_empty());
                assert!(mesh
                    .vertices
                    .iter()
                    .flat_map(|v| v.position)
                    .all(f32::is_finite));
            }
        }
    }
    /// Assembled looks (`formats::assembly`): a part file with no rig of its
    /// own converts on the rig of the base model its `init` routine names,
    /// with the base's clips by the row's rule and the parts of both files.
    #[test]
    fn assembled_looks_convert_on_their_base_rigs() {
        use crate::creature::{AssembledRule, Motion};
        let rows = table().unwrap();
        let hidden = Export::Assembled(AssembledRule::HiddenDefeat);
        let owned = Export::Assembled(AssembledRule::Owned);
        // (row, base model, export): Mamool Ja, Lamiae, Merrows, Trolls,
        // Qutrubs, the ghrah and Valkeng's automaton.
        let looks = [
            ("lsb-model:1609", 1600u16, hidden),
            ("lsb-model:1603", 1600, hidden),
            ("lsb-model:1618", 1601, hidden),
            ("lsb-model:1626", 1625, hidden),
            ("lsb-model:1653", 1641, hidden),
            ("lsb-model:1668", 1665, hidden),
            ("lsb-model:1685", 1680, owned),
            // Troll Fugitives' paladin Broken Troll Soldiers.
            ("lsb-model:1688", 1681, owned),
            ("lsb-model:1707", 1705, owned),
            ("lsb-model:1733", 1732, owned),
            ("lsb-model:1161", 1160, hidden),
            ("entity:0103901f", 1976, owned),
        ];
        for (name, _, export) in looks {
            let row = lookup(&rows, name).unwrap();
            assert_eq!(row.export, export, "{name}");
            assert!(row.export.hostile(), "{name}");
            assert_eq!(row.export.hidden_defeat(), export == hidden, "{name}");
            assert!(!row.export.stationary(), "{name}");
        }
        assert_eq!(Export::parse("assembled-hidden-defeat"), Some(hidden));
        assert_eq!(Export::parse(hidden.name()), Some(hidden));
        assert_eq!(Export::parse("assembled"), None);
        // Valkeng is drawn on his own automaton look, not the doll's rig.
        assert_eq!(lookup(&rows, "entity:0103901f").unwrap().model, Some(1977));
        // A Crystalline Prophecy's Seed monsters are ordinary owned rigs.
        for m in 2352u16..=2356 {
            let row = lookup(&rows, &format!("lsb-model:{m}")).unwrap();
            assert_eq!(row.export, Export::Owned, "{m}");
        }
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let file = |model: u16| {
            tables
                .resolve(formats::ftable::model_slot(model) as usize)
                .unwrap()
                .relative_path()
        };
        for (name, base, _) in looks {
            let row = lookup(&rows, name).unwrap();
            assert_eq!(row.source, file(row.model.unwrap()), "{name}");
            let (found, base_file) = Creature::assembled_base(root, Path::new(&row.source))
                .unwrap()
                .unwrap_or_else(|| panic!("{name} is not assembled"));
            assert_eq!((found, base_file.as_str()), (base, file(base).as_str()));
            let rig = row.load(root, Path::new(".")).unwrap();
            // The base's skeleton, and the parts of both files (an
            // automaton's base holds none, the ghrah's look none).
            let skeletons =
                formats::skeleton::collect(&std::fs::read(root.join(&base_file)).unwrap()).unwrap();
            assert_eq!(rig.bone_count(), skeletons[0].bones.len(), "{name}");
            let parts = |path: &str| {
                formats::skinned::collect(&std::fs::read(root.join(path)).unwrap())
                    .unwrap()
                    .len()
            };
            let look_parts = parts(&row.source);
            assert_eq!(
                rig.character.parts_len(),
                parts(&base_file) + look_parts,
                "{name}"
            );
            assert_eq!(look_parts == 0, name == "lsb-model:1161", "{name}");
            for motion in [Motion::Idle, Motion::Move, Motion::Strike, Motion::Downed] {
                let mesh = rig.mesh(motion, 0.).unwrap();
                assert!(!mesh.is_empty(), "{name} {motion:?}");
            }
        }
        for m in 2352u16..=2356 {
            let row = lookup(&rows, &format!("lsb-model:{m}")).unwrap();
            assert_eq!(row.source, file(m));
            row.load(root, Path::new(".")).unwrap();
        }
        // An ordinary model file is not an assembled look; the two looks on
        // NPC bases (no strike or death clip) take no hostile rule.
        assert!(Creature::assembled_base(root, Path::new(&file(1600)))
            .unwrap()
            .is_none());
        for m in [1619u16, 1712] {
            for rule in ASSEMBLED_RULES {
                assert!(
                    Export::Assembled(rule)
                        .load(root, Path::new(&file(m)))
                        .is_err(),
                    "{m} {rule:?}"
                );
            }
        }
    }
    #[test]
    fn parser_rejects_ambiguous_rows() {
        let ok = "A\tf\t1\tROM/1/1.DAT\towned\t1.00\t0000000000000001\thigh\tn\n";
        assert_eq!(parse(ok).unwrap().len(), 1);
        for bad in [
            "A\tf\t1\tROM/1/1.DAT\towned\t1.00\t0000000000000000\thigh\tn",
            "A\tf\t1\t../x\towned\t1.00\t0000000000000001\thigh\tn",
            "A\tf\t-\tROM/1/1.DAT\towned\t1.00\t0000000000000001\thigh\tn",
            "A\tf\t1\tROM/1/1.DAT\towned\t9.00\t0000000000000001\thigh\tn",
            "A\tf\t1\tROM/1/1.DAT\tguess\t1.00\t0000000000000001\thigh\tn",
            "A\tf\t1\tROM/1/1.DAT\towned\t1.00\t0000000000000001\tsure\tn",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        assert!(parse(&format!("{ok}{ok}")).is_err());
        let clash = "B\tf\t1\tROM/1/1.DAT\towned\t1.00\t0000000000000002\thigh\tn\n";
        assert!(parse(&format!("{ok}{clash}")).is_err());
        // A fit follows only the three ordinary hostile exports.
        let fitted = "A\tf\t1\tROM/1/1.DAT\towned-hidden-defeat+surfaced+strike-at10\t1.00\t0000000000000001\thigh\tn\n";
        let row = &parse(fitted).unwrap()[0];
        assert_eq!(row.export, Export::OwnedHiddenDefeat);
        assert_eq!(
            row.fit,
            Fit {
                strike: Some(*b"at10"),
                surfaced: true,
                ..Fit::default()
            }
        );
        for bad in [
            "A\tf\t1\tROM/1/1.DAT\towned-npc+strike-at10\t1.00\t0000000000000001\thigh\tn",
            "A\tf\t1\tROM/1/1.DAT\tassembled-owned+surfaced\t1.00\t0000000000000001\thigh\tn",
            "A\tf\t1\tROM/1/1.DAT\towned+strike-at00\t1.00\t0000000000000001\thigh\tn",
            "A\tf\t1\tROM/1/1.DAT\towned+strike-ded0\t1.00\t0000000000000001\thigh\tn",
            "A\tf\t1\tROM/1/1.DAT\towned+lift\t1.00\t0000000000000001\thigh\tn",
            "A\tf\t-\tROM/1/1.DAT\tcache+surfaced\t1.00\t0000000000000001\thigh\tn",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    /// The Sea's other looks and the Sky's spheres convert as hostile rigs
    /// with their ENGINE-AUTHORED fits: the burrowing Phuabo and Hpemde on
    /// their surfaced stance (the Hpemde's exactly its non-burrowing kin's
    /// rig), the strike-less Euvhi, Aern, spheres and Yovra on one of their
    /// own clips, and the Zdei files with two identical skeleton records.
    #[test]
    fn sea_and_sky_looks_convert_with_their_fits() {
        let rows = table().unwrap();
        let fit = |m: u16| lookup(&rows, &format!("lsb-model:{m}")).unwrap();
        for m in [1154u16, 1151] {
            assert!(fit(m).fit.surfaced, "{m}");
        }
        assert_eq!(fit(1151).identity, fit(1152).identity);
        assert_eq!(fit(526).fit.strike, Some(*b"at10"));
        assert_eq!(fit(1148).fit.strike, Some(*b"btl0"));
        assert_eq!(fit(1148).export, Export::OwnedStationary);
        assert_eq!(fit(314).identity, fit(315).identity);
        for m in 1368u16..=1377 {
            assert!(fit(m).fit.strike.is_some(), "{m}");
            assert_eq!(fit(m).family, "aern");
        }
        for m in [1157u16, 1158] {
            assert!(fit(m).fit.is_empty() && fit(m).export.hidden_defeat());
        }
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let models = [
            1154u16, 1155, 1151, 1152, 526, 1157, 1158, 1148, 1149, 1368, 1369, 1370, 1371, 1372,
            1373, 1374, 1375, 1376, 1377, 314, 315,
        ];
        let top = |c: &Creature, motion| c.mesh(motion, 0.).unwrap().bounds().unwrap().max[1];
        for m in models {
            let row = fit(m);
            let file = tables
                .resolve(formats::ftable::model_slot(m) as usize)
                .unwrap();
            assert_eq!(file.relative_path(), row.source, "{m}");
            let rig = row.load(root, Path::new(".")).unwrap();
            assert!(row.export.hostile(), "{m}");
            // The area check's label height (the idle pose's top, scaled,
            // plus 0.2) lies in 0.2..=32, and every pose stands above the
            // floor.
            let label = top(&rig, crate::creature::Motion::Idle) * row.scale + 0.2;
            assert!(label > 0.2 && label <= 32., "{m} {label}");
            for motion in [
                crate::creature::Motion::Idle,
                crate::creature::Motion::Move,
                crate::creature::Motion::Strike,
                crate::creature::Motion::Downed,
            ] {
                assert!(top(&rig, motion) > 0., "{m} {motion:?}");
            }
        }
        let source = |m: u16| Path::new(&fit(m).source).to_path_buf();
        // Without their fit the burrowing rigs stand under the floor, and a
        // rig that does not burrow, or has its own at00, refuses the fit.
        let plain = Creature::load_owned_candidate(root, &source(1154)).unwrap();
        assert!(top(&plain, crate::creature::Motion::Idle) < 0.);
        let surfaced = Fit {
            strike: None,
            surfaced: true,
            ..Fit::default()
        };
        assert!(Export::Owned
            .load_fitted(root, &source(1155), surfaced)
            .is_err());
        let strike = Fit {
            strike: Some(*b"at10"),
            surfaced: false,
            ..Fit::default()
        };
        assert!(Export::Owned
            .load_fitted(root, &source(1155), strike)
            .is_err());
        // The strike-less rigs refuse the plain hostile export.
        for m in [526u16, 1368, 314] {
            assert!(
                Creature::load_owned_candidate(root, &source(m)).is_err(),
                "{m}"
            );
        }
        // The Zdei file holds two skeleton records with identical bones.
        let bytes = std::fs::read(root.join(source(1157))).unwrap();
        let skeletons = formats::skeleton::collect(&bytes).unwrap();
        assert_eq!(skeletons.len(), 2);
        assert_eq!(skeletons[0].bones, skeletons[1].bones);
    }
}
