//! Source-bound regional camps. Names identify owned rows; placements, levels,
//! rewards and visual proxies are explicit offline policy, never retail claims.
use crate::{
    area::{Definition as Area, Role},
    area_loot::Material,
};
use std::{ops::Range, sync::OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionRole {
    Combat,
    Town,
    Transit,
}
#[derive(Clone, Debug)]
pub struct Region {
    pub ordinal: u16,
    pub role: RegionRole,
    pub entity_slot: u32,
    pub entity_source: u64,
    pub area_source: u64,
    pub min_level: u8,
    pub max_level: u8,
    pub giver: u32,
    pub required: u16,
    pub reward_xp: u32,
    pub reward_gil: u32,
}
#[derive(Clone, Debug)]
pub struct ActorSpec {
    pub ordinal: u16,
    pub id: u32,
    pub row: u32,
    pub name: String,
    pub role: Role,
    pub offset: [f32; 2],
    pub enemy_id: u32,
    pub level: u8,
    pub hp: u16,
    pub damage: u16,
    pub base_exp: u32,
    pub gil: u32,
    pub drop: Option<Material>,
    pub visual: String,
}
#[derive(Clone, Debug)]
pub struct Packet {
    pub key: String,
    pub areas: Vec<Region>,
    pub actors: Vec<ActorSpec>,
}
fn number(s: &str) -> Result<u64, String> {
    s.strip_prefix("0x")
        .map_or_else(|| s.parse(), |v| u64::from_str_radix(v, 16))
        .map_err(|_| "Invalid regional number".into())
}
pub fn base_exp(level: u8) -> Result<u32, String> {
    if !(1..=99).contains(&level) {
        return Err("Regional level outside1–99".into());
    }
    if level > 75 {
        // re791: the same rule over the 99-row curve (76-98 use their own
        // step; 99 repeats 98's). Levels 1-75 keep the 75-row table exactly.
        let table = crate::campaign::progression_99()?;
        let lower = level.min(98);
        return Ok(
            (table.threshold(lower + 1).unwrap() - table.threshold(lower).unwrap())
                .div_ceil(8)
                .max(100),
        );
    }
    let table = crate::campaign::progression()?;
    let lower = level.min(74);
    Ok(
        (table.threshold(lower + 1).unwrap() - table.threshold(lower).unwrap())
            .div_ceil(8)
            .max(100),
    )
}
pub fn parse(source: &str, key: &str, ids: Range<u32>) -> Result<Packet, String> {
    if source.len() > 32768 || !matches!(key, "west" | "east" | "remote") {
        return Err("Unsupported regional packet".into());
    }
    let mut lines = source
        .lines()
        .map(|l| l.split('#').next().unwrap().trim())
        .filter(|l| !l.is_empty());
    if lines.next() != Some("FFXI_REGIONAL_CONTENT 1") {
        return Err("Unknown regional revision".into());
    }
    let mut p = Packet {
        key: key.into(),
        areas: Vec::new(),
        actors: Vec::new(),
    };
    for line in lines {
        let f = line.split_whitespace().collect::<Vec<_>>();
        let n = |i: usize| -> Result<u32, String> {
            number(f[i])?
                .try_into()
                .map_err(|_| "Regional integer overflow".into())
        };
        let u8n = |i| -> Result<u8, String> {
            n(i)?
                .try_into()
                .map_err(|_| "Regional byte overflow".into())
        };
        let u16n = |i| -> Result<u16, String> {
            n(i)?
                .try_into()
                .map_err(|_| "Regional word overflow".into())
        };
        match f.first().copied() {
            Some("area") if f.len() == 12 => {
                let r = Region {
                    ordinal: u16n(1)?,
                    role: match f[2] {
                        "combat" => RegionRole::Combat,
                        "town" => RegionRole::Town,
                        "transit" => RegionRole::Transit,
                        _ => return Err("Unknown regional role".into()),
                    },
                    entity_slot: n(3)?,
                    entity_source: number(f[4])?,
                    area_source: number(f[5])?,
                    min_level: u8n(6)?,
                    max_level: u8n(7)?,
                    giver: n(8)?,
                    required: u16n(9)?,
                    reward_xp: n(10)?,
                    reward_gil: n(11)?,
                };
                if !crate::landscapes::VERIFIED
                    .iter()
                    .any(|a| a.area == r.ordinal)
                    || r.entity_slot == 0
                    || r.entity_source == 0
                    || r.area_source == 0
                    || p.areas.iter().any(|a| a.ordinal == r.ordinal)
                    || match r.role {
                        RegionRole::Combat => {
                            !(1..=r.max_level).contains(&r.min_level)
                                || r.max_level > 75
                                || r.giver <= 3
                                || !(1..=99).contains(&r.required)
                                || !(1..=1000).contains(&r.reward_xp)
                                || r.reward_gil == 0
                                || r.reward_gil > 10000
                        }
                        _ => {
                            r.min_level != 0
                                || r.max_level != 0
                                || r.giver != 0
                                || r.required != 0
                                || r.reward_xp != 0
                                || r.reward_gil != 0
                        }
                    }
                {
                    return Err("Invalid/duplicate regional area".into());
                }
                p.areas.push(r);
            }
            Some("actor") if f.len() == 16 => {
                let coordinate = |i: usize| {
                    f[i].parse::<f32>()
                        .map_err(|_| "Invalid regional offset".to_owned())
                };
                let a = ActorSpec {
                    ordinal: u16n(1)?,
                    id: n(2)?,
                    row: n(3)?,
                    name: f[4].replace('_', " "),
                    role: match f[5] {
                        "hostile" => Role::Hostile,
                        "interactable" => Role::Interactable,
                        _ => return Err("Unknown regional actor role".into()),
                    },
                    offset: [coordinate(6)?, coordinate(7)?],
                    enemy_id: n(8)?,
                    level: u8n(9)?,
                    hp: u16n(10)?,
                    damage: u16n(11)?,
                    base_exp: n(12)?,
                    gil: n(13)?,
                    drop: if n(14)? == 0 {
                        None
                    } else {
                        Some(Material::decode(n(14)?)?)
                    },
                    visual: f[15].into(),
                };
                if a.id <= 3
                    || !(1..1024).contains(&a.row)
                    || a.name.is_empty()
                    || a.name.len() > 27
                    || !a.name.is_ascii()
                    || a.offset.iter().any(|v| !v.is_finite() || v.abs() > 4000.)
                    || !matches!(
                        a.visual.as_str(),
                        "bat"
                            | "rabbit"
                            | "bee"
                            | "lizard"
                            | "crab"
                            | "goblin"
                            | "quadav"
                            | "mandragora"
                            | "yagudo"
                            | "crawler"
                            | "bird"
                            | "worm"
                            | "goobbue"
                            | "anchor"
                    )
                    || p.actors.iter().any(|b| {
                        b.id == a.id
                            || (b.ordinal == a.ordinal && b.row == a.row)
                            || (a.enemy_id != 0 && b.enemy_id == a.enemy_id)
                    })
                    || match a.role {
                        Role::Hostile => {
                            !ids.contains(&a.enemy_id)
                                || a.hp == 0
                                || a.damage == 0
                                || a.damage > 999
                                || a.base_exp != base_exp(a.level)?
                                || a.gil == 0
                                || a.gil > 10000
                                || a.visual == "anchor"
                        }
                        Role::Interactable => {
                            a.enemy_id != 0
                                || a.level != 0
                                || a.hp != 0
                                || a.damage != 0
                                || a.base_exp != 0
                                || a.gil != 0
                                || a.drop.is_some()
                                || a.visual != "anchor"
                        }
                    }
                {
                    return Err("Invalid/duplicate regional actor".into());
                }
                p.actors.push(a);
            }
            _ => return Err("Malformed regional row".into()),
        }
    }
    if p.areas.is_empty() || p.areas.len() > 17 || p.actors.len() > 128 {
        return Err("Regional packet exceeds bounds".into());
    }
    for a in &p.actors {
        let r = p
            .areas
            .iter()
            .find(|r| r.ordinal == a.ordinal)
            .ok_or("Regional actor has no area")?;
        if r.role == RegionRole::Transit
            || a.role == Role::Hostile
                && (r.role != RegionRole::Combat || a.level < r.min_level || a.level > r.max_level)
        {
            return Err("Actor conflicts with declared regional role/band".into());
        }
    }
    for r in &p.areas {
        let actors = p
            .actors
            .iter()
            .filter(|a| a.ordinal == r.ordinal)
            .collect::<Vec<_>>();
        match r.role {
            RegionRole::Combat
                if !actors
                    .iter()
                    .any(|a| a.id == r.giver && a.role == Role::Interactable)
                    || !actors
                        .iter()
                        .any(|a| a.role == Role::Hostile && a.drop.is_some()) =>
            {
                return Err("Regional combat needs a real giver and material economy".into())
            }
            RegionRole::Town
                if actors.is_empty() || actors.iter().any(|a| a.role == Role::Hostile) =>
            {
                return Err("Invalid regional town".into())
            }
            RegionRole::Transit if !actors.is_empty() => {
                return Err("Transit area contains actors".into())
            }
            _ => (),
        }
    }
    Ok(p)
}
pub fn packets() -> Result<[&'static Packet; 3], String> {
    Ok([
        crate::regional_west::packet()?,
        crate::regional_east::packet()?,
        crate::regional_remote::packet()?,
    ])
}
pub fn regions() -> Result<Vec<&'static Region>, String> {
    Ok(packets()?
        .into_iter()
        .flat_map(|p| p.areas.iter())
        .collect())
}
pub fn actors(ordinal: u16) -> Result<Vec<&'static ActorSpec>, String> {
    Ok(packets()?
        .into_iter()
        .flat_map(|p| p.actors.iter())
        .filter(|a| a.ordinal == ordinal)
        .collect())
}
pub fn region(ordinal: u16) -> Option<&'static Region> {
    regions().ok()?.into_iter().find(|r| r.ordinal == ordinal)
}
pub fn sources() -> [(&'static str, &'static str); 3] {
    [
        ("regional-west.rules", crate::regional_west::SOURCE),
        ("regional-east.rules", crate::regional_east::SOURCE),
        ("regional-remote.rules", crate::regional_remote::SOURCE),
    ]
}
pub fn enemy_source() -> Result<&'static str, String> {
    static DATA: OnceLock<Result<String, String>> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut s = String::from("FFXI_ENEMIES 1\n");
        for p in packets()? {
            for a in &p.actors {
                if a.role == Role::Hostile {
                    s += &format!(
                        "enemy {} 1 regional.{}.{}.{} {} {} {} {}\ngil {} 1 {}\nspawn {} {} {} 1\n",
                        a.enemy_id,
                        p.key,
                        a.ordinal,
                        a.row,
                        a.level,
                        a.hp,
                        a.damage,
                        a.base_exp,
                        a.enemy_id,
                        a.gil,
                        a.ordinal,
                        a.id,
                        a.enemy_id
                    );
                }
            }
        }
        Ok(s)
    })
    .as_ref()
    .map(String::as_str)
    .map_err(Clone::clone)
}
pub fn validate_area(area: &Area) -> Result<(), String> {
    let Some(r) = region(area.binding().area_ordinal) else {
        return Ok(());
    };
    let b = area.binding();
    if b.entity_slot != r.entity_slot
        || b.entity_source != r.entity_source
        || b.area_source != r.area_source
    {
        return Err("Regional owned-source binding differs".into());
    }
    let expected = actors(r.ordinal)?;
    // re749: beside the complete packet, only the zone's field spawns.
    let extra = area
        .actors()
        .iter()
        .filter(|a| !expected.iter().any(|e| e.id == a.id))
        .collect::<Vec<_>>();
    if area.actors().len() != expected.len() + extra.len()
        || extra
            .iter()
            .any(|a| !crate::field_spawns::is_field_spawn(area, a.id))
    {
        return Err("Regional population differs from its complete declared role".into());
    }
    for a in expected {
        let live = area.actor(a.id).ok_or("Missing regional actor")?;
        let spawn = area.spawn().ok_or("Regional area needs preserved entry")?;
        if (live.home.x - spawn.x - a.offset[0]).abs() > 0.002
            || (live.home.z - spawn.z - a.offset[1]).abs() > 0.002
            || area.actor_binding(a.id) != b
            || live.name != a.name
            || live.role != a.role
        {
            return Err("Regional actor differs from checked source/policy".into());
        }
    }
    Ok(())
}
pub fn objective(area: &Area) -> Result<Option<crate::area_objective::Definition>, String> {
    let Some(r) = region(area.binding().area_ordinal).filter(|r| r.role == RegionRole::Combat)
    else {
        return Ok(None);
    };
    validate_area(area)?;
    Ok(Some(crate::area_objective::Definition::new(
        area,
        r.giver,
        actors(r.ordinal)?
            .into_iter()
            .filter(|a| a.role == Role::Hostile)
            .map(|a| a.id)
            .collect(),
        r.required,
        r.reward_xp,
    )?))
}
pub fn loot(area: &Area) -> Result<Option<crate::area_loot::Definition>, String> {
    if region(area.binding().area_ordinal).is_none_or(|r| r.role != RegionRole::Combat) {
        return Ok(None);
    }
    validate_area(area)?;
    Ok(Some(crate::area_loot::Definition::new(
        area,
        actors(area.binding().area_ordinal)?
            .into_iter()
            .filter_map(|a| {
                a.drop.map(|material| crate::area_loot::Drop {
                    actor: a.id,
                    material,
                    count: 1,
                })
            })
            .collect(),
    )?))
}
pub fn reward_gil(area: &Area, giver: u32) -> u32 {
    if validate_area(area).is_err() {
        return 0;
    }
    region(area.binding().area_ordinal)
        .filter(|r| r.giver == giver && r.role == RegionRole::Combat)
        .map_or(0, |r| r.reward_gil)
}
pub fn validate_catalog(areas: &[Area]) -> Result<bool, String> {
    // Every retained regional population was empty. Unknown additions must not
    // evade policy validation by omitting all of the expected actor IDs.
    let introduced = areas
        .iter()
        .any(|a| ORDINALS.contains(&a.binding().area_ordinal) && !a.actors().is_empty());
    if !introduced {
        return Ok(false);
    }
    for r in regions()? {
        let mut matches = areas
            .iter()
            .filter(|a| a.binding().area_ordinal == r.ordinal);
        let a = matches.next().ok_or("Missing regional area")?;
        if matches.next().is_some() {
            return Err("Duplicate regional area".into());
        }
        validate_area(a)?;
    }
    Ok(true)
}

pub const ORDINALS: [u16; 17] = [
    106, 107, 108, 109, 110, 115, 116, 117, 157, 173, 114, 174, 113, 80, 82, 90, 97,
];
pub fn validate_definition() -> Result<(), String> {
    let regions = regions()?;
    if regions.len() != ORDINALS.len()
        || ORDINALS
            .iter()
            .any(|id| regions.iter().filter(|r| r.ordinal == *id).count() != 1)
        || regions
            .iter()
            .filter(|r| r.role == RegionRole::Combat)
            .count()
            != 15
        || regions.iter().any(|r| {
            r.role == RegionRole::Transit && r.ordinal != 157
                || r.role == RegionRole::Town && r.ordinal != 80
        })
    {
        return Err("Incomplete/duplicate regional roles".into());
    }
    let actors = packets()?
        .into_iter()
        .flat_map(|p| p.actors.iter())
        .collect::<Vec<_>>();
    if actors.iter().enumerate().any(|(i, a)| {
        actors[..i]
            .iter()
            .any(|old| old.id == a.id || a.enemy_id != 0 && old.enemy_id == a.enemy_id)
    }) {
        return Err("Cross-region actor/enemy collision".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::{Actor, Binding};
    use glam::Vec3;

    fn area(r: &Region, populated: bool) -> Area {
        Area::new_with_spawn(
            Binding {
                scene: u64::from(r.ordinal),
                area_ordinal: r.ordinal,
                entity_slot: r.entity_slot,
                entity_source: r.entity_source,
                area_source: r.area_source,
            },
            if populated {
                actors(r.ordinal)
                    .unwrap()
                    .into_iter()
                    .map(|s| Actor {
                        id: s.id,
                        source_row: s.row,
                        name: s.name.clone(),
                        home: Vec3::new(s.offset[0], 0., s.offset[1]),
                        radius: 0.3,
                        height: 1.8,
                        role: s.role,
                    })
                    .collect()
            } else {
                vec![]
            },
            Vec3::ZERO,
        )
        .unwrap()
    }

    #[test]
    fn full_catalog_requires_exact_population_roles_and_preserves_empty_legacy() {
        validate_definition().unwrap();
        let regions = regions().unwrap();
        let legacy = regions.iter().map(|r| area(r, false)).collect::<Vec<_>>();
        assert!(!validate_catalog(&legacy).unwrap());
        let mut current = regions.iter().map(|r| area(r, true)).collect::<Vec<_>>();
        assert!(validate_catalog(&current).unwrap());
        assert_eq!(current.iter().map(|a| a.actors().len()).sum::<usize>(), 91);
        assert!(validate_catalog(&current[1..]).is_err());
        current[0] = legacy[0].clone();
        assert!(validate_catalog(&current).is_err());
        let r = regions
            .iter()
            .find(|r| r.role == RegionRole::Transit)
            .unwrap();
        let unknown = Actor {
            id: 999999,
            source_row: 1000,
            name: "Unknown guide".into(),
            home: Vec3::new(5., 0., 5.),
            radius: 0.3,
            height: 1.8,
            role: Role::Interactable,
        };
        let bad =
            Area::new_with_spawn(area(r, false).binding(), vec![unknown], Vec3::ZERO).unwrap();
        assert!(validate_catalog(&[bad]).is_err());
    }

    /// A later client inserts rows in a zone's entity-name table: the bake
    /// finds the actor by its name on another row, and the row is the
    /// install's fact, not the actor's identity.
    #[test]
    fn an_actor_a_later_client_moved_to_another_row_is_still_the_regional_actor() {
        let r = regions().unwrap()[0];
        let moved = |edit: &dyn Fn(&mut Actor)| {
            let base = area(r, true);
            let mut actors = base.actors().to_vec();
            edit(&mut actors[0]);
            Area::new_with_spawn(base.binding(), actors, Vec3::ZERO).unwrap()
        };
        validate_area(&moved(&|a| a.source_row = 1001)).unwrap();
        assert!(validate_area(&moved(&|a| a.name = "Another".into())).is_err());
        assert!(validate_area(&moved(&|a| a.home.x += 1.)).is_err());
    }

    #[test]
    fn ordinary_regional_targets_pay_positive_xp_at_every_level_without_optional_nm() {
        let catalog = crate::enemies::builtin().unwrap();
        let targets = packets()
            .unwrap()
            .into_iter()
            .flat_map(|p| &p.actors)
            .filter(|a| a.role == Role::Hostile && a.name != "Yowie")
            .collect::<Vec<_>>();
        for player in 1..=75 {
            let choices = targets
                .iter()
                .filter(|a| {
                    (i16::from(player) - 3..=i16::from(player) + 2).contains(&i16::from(a.level))
                })
                .collect::<Vec<_>>();
            assert!(!choices.is_empty(), "No ordinary camp for level {player}");
            for a in choices {
                let def = catalog.actor(a.id).unwrap();
                assert!(def.reward(player) > 0);
                assert_eq!(def.base_exp, base_exp(a.level).unwrap());
                assert_eq!(def.gil, u32::from(a.level) * 40);
            }
        }
    }

    #[test]
    fn regional_rewards_refuse_overridden_actor_sources_even_with_retained_header() {
        let r = region(106).unwrap();
        let old = area(r, false);
        let good = area(r, true);
        let mut binding = good.binding();
        binding.entity_source ^= 1;
        let changed = Area::new_with_spawn(binding, good.actors().to_vec(), Vec3::ZERO).unwrap();
        let ids = good.actors().iter().map(|a| a.id).collect::<Vec<_>>();
        let spoofed = old.extend_source(&changed, &ids).unwrap();
        assert_eq!(spoofed.binding(), good.binding());
        assert!(validate_area(&spoofed).is_err());
        assert!(objective(&spoofed).is_err());
        assert!(loot(&spoofed).is_err());
        assert_eq!(reward_gil(&spoofed, r.giver), 0);
    }

    #[test]
    fn derived_enemy_extension_preserves_frozen_references_rewards_and_rejects_overlap() {
        let source = include_str!("../content/campaign/enemies.txt");
        let old = crate::enemies::Catalog::parse(source).unwrap();
        let full = crate::enemies::builtin().unwrap();
        let regional = crate::enemies::Catalog::parse(enemy_source().unwrap()).unwrap();
        let mentor = crate::enemies::Catalog::parse(
            crate::puppetmaster_trial_runtime::enemy_source().unwrap(),
        )
        .unwrap();
        let zilart = crate::enemies::Catalog::parse(crate::zilart_zones::enemy_source()).unwrap();
        assert_eq!(regional.len(), 75);
        assert_eq!(mentor.len(), 1);
        // Six 26R field definitions, six battlefield opponents (26U), the
        // Ro'Maeve Nightmare Vase (zilart-working-r5) and the seven r7 field
        // definitions (Zi'Tah, the Promyvions and Behemoth's Dominion), and
        // the seven r8 arena opponents (Kam'lanaut, five Ark Angels, Bahamut),
        // and (27R) Apocalypse Nigh's Kam'lanaut and Eald'narche.
        assert_eq!(zilart.len(), 29);
        // The three Spire bosses of Chains of Promathia 1-3 (27C), and (27D)
        // the Ancient Vows Mammets and eight chapter 2 field definitions, and
        // (27E) three chapter 3 battlefield foes and nine field definitions,
        // and (27F) three chapter 4 battlefield foes and three field ones,
        // and (27G) three chapter 5 battlefield foes and three field ones,
        // and (27H) five A Century of Hardship foes and six field ones, and
        // (27H2) six Ulmia's path battlefield foes and three field ones, and
        // (27I) eight chapter 6 and 7 battlefield definitions, and (27J)
        // four chapter 8 battlefield definitions and five field ones, and (27L)
        // Dalham, and (27O) four Pso'Xja gargoyles and Nunyunuwi, and (27Q)
        // Promathia.
        let cop = crate::enemies::Catalog::parse(crate::promathia_zones::enemy_source()).unwrap();
        assert_eq!(cop.len(), 80);
        // Seven Treasures of Aht Urhgan field definitions (28C), eight more
        // (28D), six more (28E), five more (28F), twelve more (28G),
        // fourteen more (28H).
        let toau = crate::enemies::Catalog::parse(crate::aht_urhgan_zones::enemy_source()).unwrap();
        assert_eq!(toau.len(), 52);
        // Gate N5: the nation missions' four Cardian aces, four Yagudo
        // champions and three Antica; Gate N6 the Throne Room's Zeid (two)
        // and Shadow of Rage, Davoi's Purpleflash Brukdok (bound to nobody
        // now) and Fenrir Prime; the seven of the missions' ??? fights
        // (Sphinx, Salamander, Magma, Mokkurkalfi, Gigaplasm, Jack, Queen).
        let nation = crate::enemies::Catalog::parse(crate::nation_events::enemy_source()).unwrap();
        assert_eq!(nation.len(), 23);
        // re749: one level profile per level the field spawns use (re764:
        // and one notorious profile per level the field NMs use).
        let field: usize = crate::field_spawns::enemy_sources()
            .unwrap()
            .iter()
            .map(|s| crate::enemies::Catalog::parse(s).unwrap().len())
            .sum();
        let mut levels: Vec<(bool, u8)> = crate::field_spawns::table()
            .unwrap()
            .iter()
            .map(|s| (s.condition.notorious(), s.level))
            .collect();
        levels.sort_unstable();
        levels.dedup();
        // re810: plus the level-75 overflow definition (7475); re839: and
        // its second (7875); re905: and its third (8275), for re904's and
        // re905's revision 17; revision 18: and a fourth (8675); revision
        // 21 (the Sky's 428 level-75 rows): and a fifth (9075); revision 24
        // (the Dynamis areas' 1,978 level-75 rows): and a sixth and seventh
        // (9475, 9875); revision 27 (the level-99 areas): and an eighth
        // (10275).
        assert_eq!(field, levels.len() + 8);
        // re807: the quest monsters an event calls up (Fingerfilcher
        // Dradzad at 65, Cobraclaw Buchzvotch at 75); re842: the instance
        // battles' leaders (60, 75) and troops (60, 72, 75); re847:
        // Madthrasher Zradbodd and One-eyed Gwajboj (73).
        // The quest monsters' packets (`quest_spawns::enemy_sources`), and
        // the overflow definitions of the levels a packet's end cuts.
        let sources = crate::quest_spawns::enemy_sources().unwrap();
        let quest = sources[1..].iter().fold(
            crate::enemies::Catalog::parse(&sources[0]).unwrap(),
            |c, s| {
                c.extend(crate::enemies::Catalog::parse(s).unwrap())
                    .unwrap()
            },
        );
        let overflows = sources
            .iter()
            .flat_map(|s| s.lines())
            .filter(|l| {
                l.starts_with("enemy ")
                    && l.split(' ')
                        .nth(3)
                        .is_some_and(|k| k.split('.').count() == 4)
            })
            .count();
        // Each packet's end cuts a level at most (Nyzul Isle's monsters
        // took the rows to a third packet whose start begins a level).
        assert!(overflows < sources.len());
        // re871: the sluice foes' troop at 74. re916: and the fishing
        // monsters' levels (troops, notorious ones) the others do not use;
        // and the orb battlefields' monsters' (`crate::bcnm`), the Assault
        // missions' (`crate::assault`) and Limbus's sectors'
        // (`crate::limbus_sectors`: Temenos's pets at 72 and 74) likewise;
        // and the monsters' pets (`crate::monster_pets`); and Dynamis's
        // statues and called monsters (`crate::dynamis_spawns`); and Nyzul
        // Isle's floor monsters (`crate::nyzul`).
        // A mission battle's opponents take the missions' own definitions.
        let table: Vec<_> = crate::quest_spawns::table()
            .unwrap()
            .iter()
            .filter(|s| s.profiled())
            .collect();
        let added = |c: crate::quest_spawns::Caller| {
            matches!(
                c,
                crate::quest_spawns::Caller::Fished
                    | crate::quest_spawns::Caller::Orb(_)
                    | crate::quest_spawns::Caller::Assault(_)
                    | crate::quest_spawns::Caller::Limbus
                    | crate::quest_spawns::Caller::Pet
                    | crate::quest_spawns::Caller::Dynamis
                    | crate::quest_spawns::Caller::Nyzul
                    | crate::quest_spawns::Caller::Garrison
                    | crate::quest_spawns::Caller::Chart
                    // The field areas' ??? monsters and the Voidwalkers.
                    | crate::quest_spawns::Caller::Field
                    | crate::quest_spawns::Caller::Voidwalker
            )
        };
        let mut fished: Vec<(bool, u8)> = table
            .iter()
            .filter(|s| added(s.caller))
            .map(|s| (s.troop, s.level()))
            .filter(|k| {
                !table
                    .iter()
                    .any(|o| !added(o.caller) && (o.troop, o.level()) == *k)
            })
            .collect();
        fished.sort_unstable();
        fished.dedup();
        // The quest log's hunts: the old tiger at 20, the leech at 32, the
        // Forger at 33, the Wyrmfly of Eco-Warrior at 30 and the artifact
        // quests' monsters at each level of theirs that no other called
        // monster has (41 to 64, with Borghertz's Dark Spark at 55), and
        // Elderly Pursuits' Para at 51; and A Moogle Kupo d'Etat's Cardians'
        // troop at 40; and A Shantotto Ascension's Cloister primes at 40
        // (the notorious profile); and A Crystalline Prophecy's Seed
        // beastmen's troop at 50 (its Seed Mandragoras, notorious at 32,
        // share the leech's).
        // And quest 0:105's Giollemitte B Feroun at 38.
        assert_eq!(quest.len(), 39 + fished.len() + overflows);
        assert_eq!(
            full.len(),
            old.len()
                + regional.len()
                + mentor.len()
                + zilart.len()
                + cop.len()
                + toau.len()
                + nation.len()
                + quest.len()
                + field
        );
        assert_eq!(
            full.actor(crate::puppetmaster_trial::MENTOR_ACTOR)
                .unwrap()
                .reference,
            crate::puppetmaster_trial_runtime::owner_reference().unwrap()
        );
        for line in source.lines().filter(|l| l.starts_with("spawn ")) {
            let id = number(line.split_whitespace().nth(2).unwrap())
                .unwrap()
                .try_into()
                .unwrap();
            let before = old.actor(id).unwrap();
            let after = full.resolve(before.reference).unwrap();
            assert_eq!(
                (
                    after.key.as_str(),
                    after.level,
                    after.hp,
                    after.damage,
                    after.base_exp,
                    after.gil
                ),
                (
                    before.key.as_str(),
                    before.level,
                    before.hp,
                    before.damage,
                    before.base_exp,
                    before.gil
                )
            );
        }
        assert!(old
            .extend(crate::enemies::Catalog::parse(source).unwrap())
            .is_err());
    }
}
