//! Versioned authored campaign encounters. Owned actor identities are explicitly
//! bound by content; no statistics, levels or species are inferred from names.
use crate::area::{fingerprint, Definition as Area, Role};
use std::sync::OnceLock;
const SOURCE: &str = include_str!("../content/campaign/enemies.txt");
pub const REFERENCE_SIZE: usize = 16;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reference {
    pub id: u32,
    pub revision: u32,
    pub fingerprint: u64,
}
impl Reference {
    pub fn encode(self) -> [u8; REFERENCE_SIZE] {
        let mut b = [0; REFERENCE_SIZE];
        b[..4].copy_from_slice(&self.id.to_le_bytes());
        b[4..8].copy_from_slice(&self.revision.to_le_bytes());
        b[8..].copy_from_slice(&self.fingerprint.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Option<Self>, String> {
        if b.len() != REFERENCE_SIZE {
            return Err("Invalid saved enemy definition extent.".into());
        }
        if b == [0; REFERENCE_SIZE] {
            return Ok(None);
        }
        let r = Self {
            id: u32::from_le_bytes(b[..4].try_into().unwrap()),
            revision: u32::from_le_bytes(b[4..8].try_into().unwrap()),
            fingerprint: u64::from_le_bytes(b[8..].try_into().unwrap()),
        };
        builtin()?.resolve(r)?;
        Ok(Some(r))
    }
}
#[derive(Clone, Debug)]
pub struct Definition {
    pub reference: Reference,
    pub key: String,
    pub level: u8,
    pub hp: u16,
    pub damage: u16,
    pub base_exp: u32,
    pub gil: u32,
    /// Authored change to the elemental resistance threshold. This separate
    /// field is intentionally excluded from the saved encounter fingerprint.
    affinities: [i8; 7],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element {
    Earth,
    Fire,
    Ice,
    Wind,
    Lightning,
    Water,
    Light,
}
impl Element {
    fn index(self) -> usize {
        match self {
            Self::Earth => 0,
            Self::Fire => 1,
            Self::Ice => 2,
            Self::Wind => 3,
            Self::Lightning => 4,
            Self::Water => 5,
            Self::Light => 6,
        }
    }
    fn parse(raw: &str) -> Result<Self, String> {
        match raw {
            "earth" => Ok(Self::Earth),
            "fire" => Ok(Self::Fire),
            "ice" => Ok(Self::Ice),
            "wind" => Ok(Self::Wind),
            "lightning" => Ok(Self::Lightning),
            "water" => Ok(Self::Water),
            "light" => Ok(Self::Light),
            _ => Err("Unknown enemy affinity element.".into()),
        }
    }
}
impl Definition {
    pub fn resistance_adjustment(&self, element: Element) -> i8 {
        self.affinities[element.index()]
    }
}
impl Definition {
    /// re809: whether this is a notorious monster's definition: the placed
    /// field NMs' and lottery NMs' level profiles (`field.nm.*`,
    /// `field_spawns::enemy_sources`) and the quest monsters an event calls
    /// up (`quest.nm.*`, `quest_spawns::enemy_sources`). The session's
    /// notorious monster HP rate scales these; every other definition
    /// (battlefield and mission bosses included, which the catalog does not
    /// mark notorious) takes the enemy HP rate.
    pub fn notorious(&self) -> bool {
        self.key.starts_with("field.nm.") || self.key.starts_with("quest.nm.")
    }
}
impl Definition {
    /// The experience a defeat pays a player of this level. ENGINE: an even
    /// match pays the definition's own base (an eighth of a level for an
    /// ordinary monster), not the original's flat 200; the level difference
    /// then scales it as the original does (`crate::check::rate`).
    pub fn reward(&self, player_level: u8) -> u32 {
        // re791: above 75 a high-tier creature fights and pays at its scaled
        // level (identity at or below 75).
        let level = crate::post75::scaled_level(self.level, player_level);
        let base = crate::post75::scaled_base_exp(self.base_exp, self.level, level);
        (u64::from(base) * u64::from(crate::check::rate(level, player_level))
            / u64::from(crate::check::EVEN)) as u32
    }
    pub fn difficulty(&self, player_level: u8) -> &'static str {
        let level = crate::post75::scaled_level(self.level, player_level);
        crate::check::word(level, player_level)
    }
    /// Whether it checks "Too weak" to a player of `player_level`.
    pub fn too_weak(&self, player_level: u8) -> bool {
        self.difficulty(player_level) == crate::check::TOO_WEAK
    }
}
#[derive(Clone, Copy, Debug)]
struct Spawn {
    area: u16,
    actor: u32,
    id: u32,
    revision: u32,
}
/// The most definitions the merged catalog holds.
const MERGED_DEFINITIONS: usize = 1024;
/// The most spawns the merged catalog holds: every field spawn beside the
/// authored packets (one packet stays at most 4,096).
const MERGED_SPAWNS: usize = 48 * 1024;
#[derive(Clone, Debug)]
pub struct Catalog {
    definitions: Vec<Definition>,
    spawns: Vec<Spawn>,
}
impl Catalog {
    pub fn parse(source: &str) -> Result<Self, String> {
        if source.len() > 32 * 1024 {
            return Err("Enemy catalog exceeds32KiB.".into());
        }
        let mut lines = source.lines().filter_map(|l| {
            let l = l.split('#').next().unwrap().trim();
            (!l.is_empty()).then_some(l)
        });
        if lines.next() != Some("FFXI_ENEMIES 1") {
            return Err("Unknown enemy catalog format.".into());
        }
        let mut definitions = Vec::new();
        let mut spawns = Vec::new();
        let mut gil_rewards = Vec::new();
        let mut affinities = Vec::new();
        fn n(s: &str) -> Result<u32, String> {
            s.strip_prefix("0x")
                .map_or_else(|| s.parse(), |s| u32::from_str_radix(s, 16))
                .map_err(|_| "Invalid enemy catalog integer.".into())
        }
        for line in lines {
            let f: Vec<_> = line.split_whitespace().collect();
            match f.as_slice() {
                ["enemy", id, revision, key, level, hp, damage, xp] => {
                    let (id, revision, level, hp, damage, xp) =
                        (n(id)?, n(revision)?, n(level)?, n(hp)?, n(damage)?, n(xp)?);
                    if id == 0
                        || revision == 0
                        || !(1..=75).contains(&level)
                        || !(1..=u32::from(u16::MAX)).contains(&hp)
                        || !(1..=999).contains(&damage)
                        || xp > 10000
                        || key.len() > 64
                        || !key
                            .bytes()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'.')
                    {
                        return Err("Enemy definition exceeds supported bounds.".into());
                    }
                    let mut bytes = b"authored-enemy-v1".to_vec();
                    for number in [id, revision, level, hp, damage, xp] {
                        bytes.extend(number.to_le_bytes());
                    }
                    bytes.extend(key.as_bytes());
                    definitions.push(Definition {
                        reference: Reference {
                            id,
                            revision,
                            fingerprint: fingerprint(&bytes),
                        },
                        key: (*key).into(),
                        level: level as u8,
                        hp: hp as u16,
                        damage: damage as u16,
                        base_exp: xp,
                        gil: 0,
                        affinities: [0; 7],
                    });
                }
                ["affinity", id, revision, element, adjustment] => {
                    let (id, revision) = (n(id)?, n(revision)?);
                    let element = Element::parse(element)?;
                    let adjustment = adjustment
                        .parse::<i8>()
                        .map_err(|_| "Invalid enemy affinity adjustment.")?;
                    if !(-30..=30).contains(&adjustment)
                        || affinities.iter().any(|r: &(u32, u32, Element, i8)| {
                            (r.0, r.1, r.2) == (id, revision, element)
                        })
                    {
                        return Err("Invalid or duplicate enemy elemental affinity.".into());
                    }
                    affinities.push((id, revision, element, adjustment));
                }
                ["gil", id, revision, amount] => {
                    let reward = (n(id)?, n(revision)?, n(amount)?);
                    if reward.2 == 0
                        || reward.2 > 10000
                        || gil_rewards
                            .iter()
                            .any(|r: &(u32, u32, u32)| (r.0, r.1) == (reward.0, reward.1))
                    {
                        return Err("Invalid or duplicate enemy gil reward".into());
                    }
                    gil_rewards.push(reward);
                }
                ["spawn", area, actor, id, revision] => {
                    let (area, actor, id, revision) = (n(area)?, n(actor)?, n(id)?, n(revision)?);
                    if !(1..u32::from(crate::area::MAX_AREA_ORDINAL_END)).contains(&area)
                        || actor <= 3
                    {
                        return Err("Invalid campaign spawn identity.".into());
                    }
                    spawns.push(Spawn {
                        area: area as u16,
                        actor,
                        id,
                        revision,
                    });
                }
                _ => return Err("Malformed enemy catalog row.".into()),
            }
        }
        for (id, revision, gil) in gil_rewards {
            let def = definitions
                .iter_mut()
                .find(|d| d.reference.id == id && d.reference.revision == revision)
                .ok_or("Enemy gil reward has no definition")?;
            def.gil = gil;
            def.reference.fingerprint = fingerprint(
                &[
                    b"authored-enemy-gil-v1".as_slice(),
                    &def.reference.fingerprint.to_le_bytes(),
                    &gil.to_le_bytes(),
                ]
                .concat(),
            );
        }
        for (id, revision, element, adjustment) in affinities {
            let def = definitions
                .iter_mut()
                .find(|d| d.reference.id == id && d.reference.revision == revision)
                .ok_or("Enemy affinity has no definition")?;
            def.affinities[element.index()] = adjustment;
        }
        definitions.sort_by_key(|d| (d.reference.id, d.reference.revision));
        spawns.sort_by_key(|s| s.actor);
        if definitions.is_empty()
            || definitions.len() > 1024
            || spawns.len() > 4096
            || definitions.windows(2).any(|w| {
                w[0].reference.id == w[1].reference.id
                    && (w[0].reference.revision == w[1].reference.revision || w[0].key != w[1].key)
            })
            || spawns.windows(2).any(|w| w[0].actor == w[1].actor)
        {
            return Err(
                "Duplicate enemy identity/revision, changed stable key or oversized catalog."
                    .into(),
            );
        }
        if definitions.iter().enumerate().any(|(i, d)| {
            definitions[..i]
                .iter()
                .any(|prior| prior.key == d.key && prior.reference.id != d.reference.id)
        }) {
            return Err("A stable enemy key cannot have multiple IDs.".into());
        }
        let catalog = Self {
            definitions,
            spawns,
        };
        for spawn in &catalog.spawns {
            catalog.definition(spawn.id, spawn.revision)?;
        }
        Ok(catalog)
    }
    /// Append an independently bounded packet without revising a published row.
    pub fn extend(mut self, addition: Self) -> Result<Self, String> {
        if let Some(d) = addition.definitions.iter().find(|d| {
            self.definitions
                .iter()
                .any(|old| old.reference.id == d.reference.id || old.key == d.key)
        }) {
            return Err(format!(
                "Regional enemy definition {} ({}) repeats a published one",
                d.reference.id, d.key
            ));
        }
        if let Some(s) = addition
            .spawns
            .iter()
            .find(|s| self.spawns.iter().any(|old| old.actor == s.actor))
        {
            return Err(format!(
                "Regional enemy spawn 0x{:08x} (area {}) repeats a published one",
                s.actor, s.area
            ));
        }
        let (definitions, spawns) = (
            self.definitions.len() + addition.definitions.len(),
            self.spawns.len() + addition.spawns.len(),
        );
        if definitions > MERGED_DEFINITIONS || spawns > MERGED_SPAWNS {
            return Err(format!(
                "Regional enemies outgrow the merged catalog: {definitions} of {MERGED_DEFINITIONS} definitions, {spawns} of {MERGED_SPAWNS} spawns"
            ));
        }
        self.definitions.extend(addition.definitions);
        self.spawns.extend(addition.spawns);
        self.definitions
            .sort_by_key(|d| (d.reference.id, d.reference.revision));
        self.spawns.sort_by_key(|s| s.actor);
        Ok(self)
    }
    pub fn len(&self) -> usize {
        self.definitions.len()
    }
    pub fn is_empty(&self) -> bool {
        self.definitions.is_empty()
    }
    fn definition(&self, id: u32, revision: u32) -> Result<&Definition, String> {
        self.definitions
            .iter()
            .find(|d| d.reference.id == id && d.reference.revision == revision)
            .ok_or_else(|| {
                "Unknown enemy definition/revision; keep the save and install matching content."
                    .into()
            })
    }
    pub fn resolve(&self, reference: Reference) -> Result<&Definition, String> {
        let def = self.definition(reference.id, reference.revision)?;
        if def.reference != reference {
            return Err("Enemy revision fingerprint changed without migration.".into());
        }
        Ok(def)
    }
    /// Whether any definition carries this stable key.
    pub fn has_key(&self, key: &str) -> bool {
        self.definitions.iter().any(|d| d.key == key)
    }
    pub fn actor(&self, actor: u32) -> Result<&Definition, String> {
        let s = self
            .spawns
            .iter()
            .find(|s| s.actor == actor)
            .ok_or("Missing campaign enemy binding.")?;
        self.definition(s.id, s.revision)
    }
    pub fn validate_area(&self, area: &Area) -> Result<(), String> {
        for actor in area.actors().iter().filter(|a| a.role == Role::Hostile) {
            let s = self
                .spawns
                .iter()
                .find(|s| s.actor == actor.id && s.area == area.binding().area_ordinal)
                .ok_or_else(|| {
                    format!(
                        "Missing enemy definition for area{} actor{:08x}.",
                        area.binding().area_ordinal,
                        actor.id
                    )
                })?;
            self.definition(s.id, s.revision)?;
        }
        Ok(())
    }
}
/// The lowest and highest of `levels` (`None` when there are none).
pub fn level_range(levels: impl IntoIterator<Item = u8>) -> Option<(u8, u8)> {
    levels.into_iter().fold(None, |range, level| {
        Some(range.map_or((level, level), |(lo, hi): (u8, u8)| {
            (lo.min(level), hi.max(level))
        }))
    })
}

/// The levels of the ordinary monsters of `area`, lowest and highest: what
/// roams there, as a map's "Lv 1-10" names it. Those are its field spawns
/// that are always up; notorious monsters, weather and quest spawns, and
/// the mission and quest foes placed in the area are left out. An area with
/// no such spawn falls back to its hostile actors' levels. `None` when it
/// has no hostile actor with a level.
pub fn area_levels(area: &Area) -> Option<(u8, u8)> {
    let catalog = builtin().ok();
    let level = |id: u32| {
        catalog
            .and_then(|c| c.actor(id).ok())
            .map(|d| d.level)
            .or_else(|| crate::field_spawns::spawn(id).map(|s| s.level))
            .filter(|level| *level > 0)
    };
    let hostile = || area.actors().iter().filter(|a| a.role == Role::Hostile);
    level_range(
        hostile()
            .filter(|a| {
                crate::field_spawns::spawn(a.id)
                    .is_some_and(|s| s.condition == crate::field_spawns::Condition::Always)
            })
            .filter_map(|a| level(a.id)),
    )
    .or_else(|| level_range(hostile().filter_map(|a| level(a.id))))
}

pub fn builtin() -> Result<&'static Catalog, String> {
    static DATA: OnceLock<Result<Catalog, String>> = OnceLock::new();
    DATA.get_or_init(|| {
        Catalog::parse(SOURCE)?
            .extend(Catalog::parse(crate::regional_content::enemy_source()?)?)?
            .extend(Catalog::parse(
                crate::puppetmaster_trial_runtime::enemy_source()?,
            )?)?
            .extend(Catalog::parse(crate::zilart_zones::enemy_source())?)?
            .extend(Catalog::parse(crate::promathia_zones::enemy_source())?)?
            .extend(Catalog::parse(crate::aht_urhgan_zones::enemy_source())?)?
            .extend(Catalog::parse(crate::nation_events::enemy_source())?)
            // re807: the quest monsters an event calls up.
            .and_then(|catalog| {
                crate::quest_spawns::enemy_sources()?
                    .iter()
                    .try_fold(catalog, |c, source| c.extend(Catalog::parse(source)?))
            })
            .and_then(|catalog| {
                // re749: the field spawns' level profiles and bindings.
                crate::field_spawns::enemy_sources()?
                    .iter()
                    .try_fold(catalog, |c, source| c.extend(Catalog::parse(source)?))
            })
    })
    .as_ref()
    .map_err(Clone::clone)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repeated_enemy_and_a_full_catalog_are_told_apart() {
        let all = builtin().unwrap();
        let (definitions, spawns) = (all.definitions.len(), all.spawns.len());
        println!("COUNT {definitions} definitions, {spawns} spawns");
        // Room for more, so that a bound is raised before it is met.
        assert!(definitions <= MERGED_DEFINITIONS * 9 / 10, "{definitions}");
        assert!(spawns <= MERGED_SPAWNS * 9 / 10, "{spawns}");
        let packet = |id: u32, key: &str, first: u32, n: u32| {
            let mut out = format!("FFXI_ENEMIES 1\nenemy {id} 1 {key} 1 10 1 1\n");
            for a in first..first + n {
                out += &format!("spawn 100 0x{a:08x} {id} 1\n");
            }
            Catalog::parse(&out).unwrap()
        };
        let base = || packet(900_001, "test.a", 0x0106_4001, 2);
        let e = base()
            .extend(packet(900_002, "test.b", 0x0106_4002, 1))
            .unwrap_err();
        assert!(
            e.contains("spawn 0x01064002") && e.contains("repeats"),
            "{e}"
        );
        let e = base()
            .extend(packet(900_001, "test.b", 0x0106_4009, 1))
            .unwrap_err();
        assert!(e.contains("definition 900001"), "{e}");
        let mut full = base();
        let one = full.spawns[0];
        full.spawns.resize(MERGED_SPAWNS, one);
        let e = full
            .extend(packet(900_002, "test.b", 0x0106_4009, 1))
            .unwrap_err();
        assert!(e.contains("outgrow"), "{e}");
    }
    #[test]
    fn a_level_range_is_the_lowest_and_highest() {
        assert_eq!(level_range([]), None);
        assert_eq!(level_range([7]), Some((7, 7)));
        assert_eq!(level_range([5, 1, 10, 3]), Some((1, 10)));
    }
    #[test]
    fn gil_rewards_bind_only_declared_revisions_and_keep_legacy_references() {
        let source =
            "FFXI_ENEMIES 1\nenemy 99 1 test.enemy 42 1000 50 100\nspawn 147 0x01093105 99 1\n";
        let old = Catalog::parse(source).unwrap();
        let upgraded = Catalog::parse(&(source.to_owned() + "gil 99 1 60\n")).unwrap();
        assert_eq!(old.actor(0x01093105).unwrap().gil, 0);
        assert_eq!(upgraded.actor(0x01093105).unwrap().gil, 60);
        assert_ne!(
            old.actor(0x01093105).unwrap().reference,
            upgraded.actor(0x01093105).unwrap().reference
        );
        for extra in [
            "gil 99 1 0\n",
            "gil 100 1 60\n",
            "gil 99 1 60\ngil 99 1 60\n",
        ] {
            assert!(Catalog::parse(&(source.to_owned() + extra)).is_err());
        }
        // Adding other records cannot reinterpret existing saved enemies.
        let predecessor_source = SOURCE
            .lines()
            .filter(|line| {
                let fields: Vec<_> = line.split_whitespace().collect();
                !(fields.first() == Some(&"enemy") && fields.get(2) == Some(&"2"))
                    && !(fields.first() == Some(&"gil") && fields.get(2) == Some(&"2"))
                    && !(fields.first() == Some(&"affinity") && fields.get(2) == Some(&"2"))
            })
            .map(|line| {
                if line.trim_start().starts_with("spawn ") {
                    line.rsplit_once(' ')
                        .map(|(prefix, _)| format!("{prefix} 1"))
                        .unwrap_or_else(|| line.to_owned())
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let predecessor = Catalog::parse(&predecessor_source).unwrap();
        for actor in [0x01064006, 0x010780e6, 0x0109e02d] {
            let old_reference = predecessor.actor(actor).unwrap().reference;
            assert_eq!(
                builtin().unwrap().resolve(old_reference).unwrap().reference,
                old_reference
            );
            assert_eq!(
                builtin().unwrap().actor(actor).unwrap().reference.revision,
                2
            );
        }
    }
    #[test]
    fn distinct_stats_rewards_and_saved_revisions() {
        let catalog = builtin().unwrap();
        let young = catalog.actor(0x01064006).unwrap();
        let grown = catalog.actor(0x01064007).unwrap();
        assert_eq!(
            (young.level, young.hp, young.damage, young.reward(1)),
            (1, 48, 8, 100)
        );
        assert_eq!(
            (grown.level, grown.hp, grown.damage, grown.reward(1)),
            (2, 60, 10, 110)
        );
        // Well below, but not yet "Too weak".
        assert_eq!((young.difficulty(5), young.reward(5)), ("Easy prey", 65));
        assert_eq!((young.difficulty(12), young.reward(12)), ("Too weak", 0));
        assert_eq!(grown.reward(5), 70);
        assert_eq!(grown.difficulty(1), "Tough");
        assert_eq!(grown.difficulty(2), "Even match");
        assert_eq!(
            Reference::decode(&grown.reference.encode()).unwrap(),
            Some(grown.reference)
        );
        for at in [0, 4, 8] {
            let mut b = grown.reference.encode();
            b[at] ^= 128;
            assert!(Reference::decode(&b).is_err());
        }
        assert!(Catalog::parse(&SOURCE.replace("1 48 8 100", "1 48 0 100")).is_err());
        assert!(
            Catalog::parse(&SOURCE.replace("0x01064007 2 2", "0x01064007 4294967295 2")).is_err()
        );
        assert!(Catalog::parse(&SOURCE.replace("0x01064007", "0x01064006")).is_err());
    }

    #[test]
    fn authored_affinities_are_revision_scoped_and_do_not_rewrite_encounter_identity() {
        let source =
            "FFXI_ENEMIES 1\nenemy 99 1 test.enemy 42 1000 50 100\nspawn 147 0x01093105 99 1\n";
        let baseline = Catalog::parse(source).unwrap();
        let authored = Catalog::parse(
            &(source.to_owned() + "affinity 99 1 fire 15\naffinity 99 1 water -15\n"),
        )
        .unwrap();
        let before = baseline.actor(0x01093105).unwrap();
        let after = authored.actor(0x01093105).unwrap();
        assert_eq!(before.reference, after.reference);
        assert_eq!(
            after.resistance_adjustment(Element::Fire),
            15,
            "positive values raise the fire resistance threshold"
        );
        assert_eq!(
            after.resistance_adjustment(Element::Water),
            -15,
            "negative values lower the water resistance threshold"
        );
        for extra in [
            "affinity 99 1 void 10\n",
            "affinity 99 1 fire 31\n",
            "affinity 99 1 fire 10\naffinity 99 1 fire 12\n",
            "affinity 100 1 fire 10\n",
        ] {
            assert!(Catalog::parse(&(source.to_owned() + extra)).is_err());
        }
    }

    #[test]
    fn live_bomb_families_have_authored_fire_resistance_and_water_weakness() {
        let catalog = builtin().unwrap();
        for actor in [0x010650bd, 0x010650f4, 0x01065143] {
            let enemy = catalog.actor(actor).unwrap();
            assert_eq!(enemy.resistance_adjustment(Element::Fire), 15);
            assert_eq!(enemy.resistance_adjustment(Element::Water), -15);
        }
    }

    #[test]
    fn revision_two_exp_matches_threshold_growth_without_rewriting_saved_battles() {
        use crate::{
            campaign,
            jobs::{Career, Job},
        };

        let catalog = builtin().unwrap();
        let progression = campaign::progression().unwrap();
        for level in [1, 10, 20, 30, 39, 50, 60, 70, 72] {
            let enemy = catalog
                .definitions
                .iter()
                .find(|d| d.reference.revision == 2 && d.level == level && d.base_exp > 0)
                .unwrap_or_else(|| panic!("no ordinary revision-2 enemy at level {level}"));
            let gap =
                progression.threshold(level + 1).unwrap() - progression.threshold(level).unwrap();
            let expected = 100.max(gap.div_ceil(8));
            assert_eq!(enemy.base_exp, expected, "level {level}");
            assert_eq!(
                enemy.reward(level),
                expected,
                "level {level} even-match EXP"
            );
            if gap > 800 {
                assert!((gap..=gap + 7).contains(&(enemy.reward(level) * 8)));
            } else {
                assert_eq!(enemy.reward(level), 100);
            }
        }

        let rules = crate::job_content::rules_for(
            Career::start_campaign_encounters(Job::RedMage, crate::campaign::Campaign::SanDoria)
                .unwrap(),
        )
        .unwrap();
        let mut career =
            Career::start_campaign_encounters(Job::RedMage, crate::campaign::Campaign::SanDoria)
                .unwrap();
        career
            .award(progression.threshold(39).unwrap(), rules)
            .unwrap();
        let level40 = catalog
            .definitions
            .iter()
            .find(|d| d.reference.revision == 2 && d.level == 39 && d.base_exp > 0)
            .unwrap();
        assert_eq!(career.progress(Job::RedMage, rules).unwrap().level, 39);
        for _ in 0..8 {
            career.award(level40.reward(39), rules).unwrap();
        }
        assert_eq!(career.progress(Job::RedMage, rules).unwrap().level, 40);
    }

    #[test]
    fn east_ronfaure_uses_source_checked_ids_and_existing_starter_profiles() {
        let catalog = builtin().unwrap();
        for (actor, expected_id, expected_level) in [
            (0x01065015, 3, 2),
            (0x01065016, 4, 3),
            (0x0106503f, 5, 3),
            (0x01065040, 6, 5),
        ] {
            let definition = catalog.actor(actor).unwrap();
            assert_eq!(definition.reference.id, expected_id);
            assert_eq!(definition.level, expected_level);
        }
    }

    #[test]
    fn la_theine_level_twenty_pack_has_a_level_seventeen_bridge_and_stable_actor_bindings() {
        let catalog = builtin().unwrap();
        for (actor, level, key) in [
            (0x0106605d, 17, "latheine.grenade.veteran"),
            (0x0106619b, 18, "latheine.poltergeist.young"),
            (0x0106619c, 20, "latheine.poltergeist.veteran"),
        ] {
            let enemy = catalog.actor(actor).unwrap();
            assert_eq!(enemy.level, level);
            assert_eq!(enemy.key, key);
            assert!(enemy.reward(16) > 0);
            assert!(enemy.reward(level) > 0);
        }
    }

    #[test]
    fn valkurm_level_twenty_pack_binds_owned_named_families_with_progression_levels() {
        let catalog = builtin().unwrap();
        for (actor, level, key) in [
            (0x01067007, 16, "valkurm.sandhare.mature"),
            (0x01067008, 16, "valkurm.sandhare.mature"),
            (0x0106700a, 18, "valkurm.goblin.ambusher"),
            (0x0106700b, 18, "valkurm.goblin.ambusher"),
            (0x0106708a, 19, "valkurm.hilllizard.mature"),
            (0x0106708b, 19, "valkurm.hilllizard.mature"),
            (0x0106701a, 20, "valkurm.damselfly.mature"),
        ] {
            let enemy = catalog.actor(actor).unwrap();
            assert_eq!((enemy.level, enemy.key.as_str()), (level, key));
            assert!(enemy.reward(level) > 0);
            assert!(enemy.difficulty(level) == "Even match");
        }
    }
}
