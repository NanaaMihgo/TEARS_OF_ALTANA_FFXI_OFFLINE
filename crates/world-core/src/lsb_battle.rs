//! re753: LandSandBoat's job-ability and mob-skill tables (GPL-3.0-or-later data,
//! `content/lsb/`, docs/research/provenance.md), read as references for the
//! engine's own presentation tables: `ability_effects` (which effect file a
//! job ability presents) and `monster_skills` (which moves a family uses and
//! which effect file each presents). The engine's tables stay the source of
//! play; this module only parses the copied tables so that tests can join
//! the two by name and animation.
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const ABILITIES: &str = include_str!("../content/lsb/abilities.tsv");
pub const MOB_SKILLS: &str = include_str!("../content/lsb/mob-skills.tsv");
pub const MOB_SKILL_LISTS: &str = include_str!("../content/lsb/mob-skill-lists.tsv");
pub const TEMPLATES: &str = include_str!("../content/lsb/mob-skill-list-templates.tsv");

/// LandSandBoat's `actionType` of an ability presented from the job-ability
/// effect files (the client's category 6).
pub const JOB_ABILITY: u8 = 6;
/// LandSandBoat's `actionType` of an ability presented from the actor's own
/// per-race bank of the weapon-skill category (category 3).
pub const BODY: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ability {
    pub id: u16,
    /// LandSandBoat's snake-case name (`trick_attack`).
    pub name: &'static str,
    pub job: u8,
    pub level: u8,
    pub animation: u16,
    pub action_type: u8,
    /// re824: the recast in seconds.
    pub recast: u16,
    /// LandSandBoat's valid targets (1 self, 2 party, 4 enemy, more above).
    pub targets: u16,
}
impl Ability {
    /// Whether the ability is aimed at an enemy.
    pub fn at_enemy(&self) -> bool {
        self.targets & 4 != 0
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MobSkill {
    pub id: u16,
    pub animation: u16,
    /// LandSandBoat's snake-case name (`ore_toss`, `head_butt_quadav`).
    pub name: &'static str,
    /// 0 single target, 1 around the user, 2 around the target, 4 conal.
    pub aoe: u8,
    /// The radius of an area move (`aoe` 1 or 2), as the table writes it.
    pub radius: &'static str,
    pub distance: &'static str,
    /// LandSandBoat's valid targets (1 self, 4 enemy).
    pub targets: u16,
    /// re830: the readying time in ms (LandSandBoat's `mob_prepare_time`,
    /// the activation time between "readies" and the move landing; 0: the
    /// move lands at once, with no readying message).
    pub prepare_ms: u16,
    /// re830: LandSandBoat's skill flags (`SKILLFLAG_NO_START_MSG` is 16).
    pub flag: u16,
    /// LandSandBoat's knockback level (0 none, 1..7 the client's table of
    /// scheduler op 0x5E); presentation only.
    pub knockback: u8,
}
#[derive(Debug)]
pub struct Tables {
    pub abilities: Vec<Ability>,
    pub mob_skills: BTreeMap<u16, MobSkill>,
    pub lists: BTreeMap<u16, Vec<u16>>,
    /// Template name (`Goblin_Thug`) → (species, skill lists).
    pub templates: BTreeMap<&'static str, (&'static str, Vec<u16>)>,
}

fn body(text: &'static str, header: &str) -> Result<Vec<Vec<&'static str>>, String> {
    let mut lines = text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some(header) {
        return Err(format!("LandSandBoat table header {header:?}"));
    }
    let n = header.split('\t').count();
    lines
        .map(|l| {
            let f: Vec<&'static str> = l.split('\t').collect();
            if f.len() == n {
                Ok(f)
            } else {
                Err(format!("LandSandBoat table row: {l}"))
            }
        })
        .collect()
}

/// re830: a `mob_skills` flag cell: a number, or the table's
/// `@SKILLFLAG_*` names summed with `+` (as mob_skills.sql spells them).
fn skill_flag(cell: &str) -> Result<u16, String> {
    cell.split('+').map(str::trim).try_fold(0u16, |sum, part| {
        let v = match part {
            "@SKILLFLAG_NONE" => 0,
            "@SKILLFLAG_ASTRAL_FLOW" => 2,
            "@SKILLFLAG_NO_TP_COST" => 4,
            "@SKILLFLAG_NO_START_MSG" => 16,
            "@SKILLFLAG_NO_FINISH_MSG" => 32,
            "@SKILLFLAG_BLOODPACT_RAGE" => 64,
            "@SKILLFLAG_BLOODPACT_WARD" => 128,
            "@SKILLFLAG_ALWAYS_ANIMATE" => 256,
            n => n
                .parse()
                .map_err(|_| format!("LandSandBoat skill flag {n}"))?,
        };
        Ok(sum | v)
    })
}
/// re830: LandSandBoat's `SKILLFLAG_NO_START_MSG`: no "readies" line.
pub const NO_START_MSG: u16 = 16;
fn num<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| format!("LandSandBoat number {s:?}"))
}

fn parse() -> Result<Tables, String> {
    let mut abilities = Vec::new();
    for f in body(
        ABILITIES,
        "id\tname\tjob\tlevel\tanimation\tanimation_ms\taction_type\ttargets\trecast\tcontent",
    )? {
        abilities.push(Ability {
            id: num(f[0])?,
            name: f[1],
            job: num(f[2])?,
            level: num(f[3])?,
            animation: num(f[4])?,
            action_type: num(f[6])?,
            recast: num(f[8])?,
            targets: num(f[7])?,
        });
    }
    let mut mob_skills = BTreeMap::new();
    for f in body(
        MOB_SKILLS,
        "id\tanimation\tname\taoe\tradius\tdistance\tanimation_ms\tprepare_ms\ttargets\tflag\tparam\tknockback",
    )? {
        let s = MobSkill {
            id: num(f[0])?,
            animation: num(f[1])?,
            name: f[2],
            aoe: num(f[3])?,
            radius: f[4],
            distance: f[5],
            targets: num(f[8])?,
            prepare_ms: num(f[7])?,
            flag: skill_flag(f[9])?,
            knockback: num(f[11])?,
        };
        if mob_skills.insert(s.id, s).is_some() {
            return Err(format!("duplicate LandSandBoat mob skill {}", s.id));
        }
    }
    let mut lists: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
    for f in body(MOB_SKILL_LISTS, "list\tname\tskill")? {
        lists.entry(num(f[0])?).or_default().push(num(f[2])?);
    }
    let mut templates = BTreeMap::new();
    for f in body(TEMPLATES, "template\tspecies\tlists\tzones")? {
        let ids = if f[2] == "-" {
            Vec::new()
        } else {
            f[2].split(',').map(num).collect::<Result<Vec<u16>, _>>()?
        };
        templates.insert(f[0], (f[1], ids));
    }
    Ok(Tables {
        abilities,
        mob_skills,
        lists,
        templates,
    })
}

pub fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| parse().expect("valid LandSandBoat battle tables"))
}

/// The snake-case form LandSandBoat names an ability or move by (`Avatar's
/// Favor` → `avatars_favor`, `Head Butt` → `head_butt`).
pub fn snake(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars().filter(|c| *c != '\'') {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_matches('_').to_string()
}

impl Tables {
    /// LandSandBoat's row of a job ability, by the engine's (owned) name.
    pub fn ability(&self, name: &str) -> Option<&Ability> {
        let key = snake(name);
        self.abilities.iter().find(|a| snake(a.name) == key)
    }
    /// The skill lists LandSandBoat gives the mob of a (display) name.
    pub fn lists_of(&self, mob: &str) -> Option<&[u16]> {
        self.templates
            .get(mob.replace(' ', "_").as_str())
            .map(|(_, l)| l.as_slice())
    }
    /// The skills of a list, as rows.
    pub fn list(&self, id: u16) -> Vec<&MobSkill> {
        self.lists
            .get(&id)
            .into_iter()
            .flatten()
            .filter_map(|s| self.mob_skills.get(s))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copied_tables_parse() {
        let t = tables();
        assert_eq!(t.abilities.len(), 616);
        assert_eq!(t.mob_skills.len(), 2694);
        assert_eq!(t.lists.values().map(Vec::len).sum::<usize>(), 3870);
        let steal = t.ability("Steal").unwrap();
        assert_eq!(
            (steal.id, steal.animation, steal.action_type),
            (41, 181, BODY)
        );
        assert_eq!(t.ability("Avatar's Favor").unwrap().id, 250);
        let ore = t.mob_skills[&611];
        assert_eq!((ore.animation, ore.name), (355, "ore_toss"));
        assert_eq!(t.lists_of("Young Quadav"), Some(&[202][..]));
        let quadav: Vec<_> = t.list(202).iter().map(|s| s.name).collect();
        assert_eq!(
            quadav,
            [
                "ore_toss",
                "head_butt_quadav",
                "shell_bash",
                "shell_guard",
                "howl"
            ]
        );
        assert_eq!(snake("Avatar's Favor"), "avatars_favor");
        assert_eq!(snake("Head Butt"), "head_butt");
    }
}
