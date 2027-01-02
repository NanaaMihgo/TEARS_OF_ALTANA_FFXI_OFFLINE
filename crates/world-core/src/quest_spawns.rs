//! re807: quest monsters an event calls up (LandSandBoat's `SpawnMob` from
//! a quest's event finish), outside every released population.
//!
//! Retail spawns Claws of the Griffon's Fingerfilcher Dradzad when the ???
//! of Jugner Forest [S] plays event 202 (LandSandBoat's
//! `WOTG_SAN_2_Claws_of_the_Griffon`, read as a reference): he exists only
//! while he is up, despawns on defeat and when the character leaves.
//! A released area's population is never grown for him (the catalog line,
//! the field spawns table and every saved population stay as they are):
//! the authority adds him to its live population while the quest step
//! calls him (`authority::crystal_war_actions::summon`) and takes him out
//! again before a save or a departure (`Authority::dismiss_quest_spawns`),
//! so no checkpoint ever names him. His spawn point, level range and look
//! are LandSandBoat's data (`content/lsb/quest-spawns.tsv`, GPL-3.0-or-later); his
//! identity is the zone's owned entity row (id, row, name); he is drawn with
//! the owned rig of his look (`asset_cache::monster_models` row
//! `entity:01052176`). His statistics are the engine's notorious level
//! profile at the top of LandSandBoat's level range ([`level`]).
//!
//! re814: a battlefield's monster is called up the same way: Galarhigg of
//! WotG mission 7 (La Vaule [S], LandSandBoat's `purple_the_new_black`)
//! while its battlefield is open ([`Caller::Wings`]); the `quest` column
//! names a Crystal War quest id or `wotg:<mission id>`.
//!
//! re842: the instance battles (`crate::instance_battles`) call up their
//! monsters the same way: Light in the Darkness's Sapphirine Quadav
//! (LandSandBoat's Ruhotz Silvermines rows), In a Haze of Glory's Ghoyu's
//! Reverie Orcs and Goblins and WotG mission 14's Everbloom Hollow
//! beastmen (ENGINE-AUTHORED spots and levels at owned rows). A row marked
//! `troop` takes the ordinary field level profile ([`Spawn::troop`]).
//!
//! The Sky's notorious monsters (`sky`, [`Caller::Sky`]): the gods, the
//! Ollas, Ullikummi and Brigandish Blade, called by their ??? (`crate::sky`).
//!
//! The Sea's notorious monsters (`sea`, [`Caller::Sea`]): Jailer of
//! Justice, Jailer of Fortitude and his Kf'ghrah, and the two Ix'aern and
//! their Qn'aern, called by their ??? (`crate::sea`).
//!
//! Abyssea's notorious monsters (`abyssea`, [`Caller::Abyssea`]): those the
//! ??? of six Abyssea areas call with their pop items or key items
//! (`crate::abyssea_nms`).
//!
//! Limbus's sectors' monsters ([`Caller::Limbus`], `crate::limbus_sectors`):
//! every monster of a sector stands while its run is open (a late group's
//! once a fall calls it).
//!
//! Monsters' pets (`pet`, [`Caller::Pet`], `crate::monster_pets`): a pet
//! joins the area unseen while its master stands there, and stands beside
//! its master while the master's call holds.
//!
//! Dynamis's statues and called monsters ([`Caller::Dynamis`],
//! `crate::dynamis_spawns`): the time extensions and refill statues a
//! visit draws, the lottery monsters, the ??? monsters and the megabosses.
//!
//! Nyzul Isle's floor monsters ([`Caller::Nyzul`], `crate::nyzul`): those
//! the floor under way draws, each at its drawn spot.
//!
//! The Bastok and Windurst missions' battles (`mission:<formation>`,
//! [`Caller::Mission`], `crate::nation_events::ENCOUNTERS`): an opponent no
//! released population holds stands, unseen until the fight, while the served
//! nation's next step fights that formation. Its statistics are the missions'
//! own (`content/campaign/nation-enemies.txt`), not a level profile.
use crate::area::{Actor, Role};
use glam::{Vec3, Vec3Swizzles};
use std::sync::OnceLock;

/// The table (`content/lsb/quest-spawns.tsv`).
pub const SOURCE: &str = include_str!("../content/lsb/quest-spawns.tsv");

/// Enemy definitions of the quest monsters start here (above the field
/// level profiles, 7000 + level and 7100 + level).
const ENEMY_BASE: u32 = 7300;
/// The highest LandSandBoat level a row may name (Abyssea - Grauberg's
/// Alfard is 105); the engine level is bound to 75 ([`Spawn::level`]).
const MAX_LEVEL: u8 = 120;
/// re842: an instance battle's rank and file (ordinary field level
/// profiles) at 7200 + level.
const TROOP_BASE: u32 = 7200;

/// One quest monster.
#[derive(Clone, Debug, PartialEq)]
pub struct Spawn {
    /// Area ordinal.
    pub zone: u16,
    /// Owned entity id (LandSandBoat's spawn id).
    pub id: u32,
    pub name: String,
    /// Engine frame (x, -y, z) before grounding.
    pub at: Vec3,
    pub levels: (u8, u8),
    /// The pool's look model (`asset_cache::monster_models`).
    pub model: u16,
    /// re814: the quest or mission that calls it.
    pub caller: Caller,
    /// re842: an instance battle's rank and file (the ordinary field level
    /// profile); else the notorious profile.
    pub troop: bool,
}

/// re814: what calls a quest monster up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caller {
    /// A Crystal War quest (LandSandBoat's `xi.quest.id.crystalWar`).
    CrystalWar(u8),
    /// A WotG mission's battlefield (LandSandBoat's `xi.mission.id.wotg`).
    Wings(u8),
    /// re861: a Seekers of Adoulin mission's battle (`xi.mission.id.soa`).
    Adoulin(u8),
    /// A weapon-skill quest of the quest log (LandSandBoat's quest log and
    /// id, `crate::quest_log`): its monster stands while the map is held.
    Quest(u8, u16),
    /// re916: a monster fished up (`crate::fishing::FishMob`): it comes up
    /// before the angler (its `at` is the cast's, set when it is landed).
    Fished,
    /// An orb battlefield's monster (`crate::bcnm`, the fight's table
    /// index): up while its fight is open.
    Orb(u8),
    /// A Crystalline Prophecy mission's monster (LandSandBoat's
    /// `xi.mission.id.acp`, `crate::acp`): up while its ??? has called it.
    Crystalline(u8),
    /// A Moogle Kupo d'Etat mission's fight (`crate::amk`, LandSandBoat's
    /// `xi.mission.id.amk`): up while its confrontation wants it.
    Moogle(u8),
    /// A Shantotto Ascension mission's fight (`crate::asa`, LandSandBoat's
    /// `xi.mission.id.asa`): up while its protocrystal has called it.
    Shantotto(u8),
    /// A Rhapsodies of Vana'diel mission's monster (`crate::rov`, the line's
    /// step index): up while its ??? has called it and its fall is wanted.
    Rhapsodies(u8),
    /// A notorious monster of the Sky (`crate::sky`): up while its ??? (or
    /// the Olla before it) has called it.
    Sky,
    /// A notorious monster of the Sea (`crate::sea`): up while its ??? has
    /// called it.
    Sea,
    /// A notorious monster of Abyssea (`crate::abyssea_nms`): up while its
    /// ??? has called it.
    Abyssea,
    /// A field area's ??? monster (`crate::field_pops`): up while its ???
    /// has called it.
    Field,
    /// A Voidwalker (`crate::voidwalker`): up while an abyssite has brought
    /// it out.
    Voidwalker,
    /// An Assault mission's monster (`crate::assault`, the mission's
    /// number): up while the mission is under way.
    Assault(u8),
    /// A monster of a Limbus sector (`crate::limbus_sectors`): up while its
    /// sector's run is open and it has not fallen.
    Limbus,
    /// A monster's pet (`crate::monster_pets`): joins unseen beside its
    /// master and is up while its master's call holds.
    Pet,
    /// A Dynamis statue or called monster (`crate::dynamis_spawns`): up
    /// while the visit's run stands it.
    Dynamis,
    /// A monster of Nyzul Isle's floors (`crate::nyzul`): up while the
    /// floor under way holds it and it has not fallen.
    Nyzul,
    /// An attacker of a Garrison (`crate::side_systems::garrison`): up while
    /// its group has come and it has not fallen.
    Garrison,
    /// A Bastok or Windurst mission's battle (its `crate::battle_group`
    /// formation, one of `crate::nation_events::ENCOUNTERS`): up while the
    /// served nation's next step fights it.
    Mission(u8),
    /// One of the three the Pirate's Chart calls
    /// (`crate::side_systems::charts`): up until it has fallen.
    Chart,
}
impl Caller {
    fn parse(s: &str) -> Option<Self> {
        if s == "sky" {
            return Some(Self::Sky);
        }
        if s == "sea" {
            return Some(Self::Sea);
        }
        if s == "abyssea" {
            return Some(Self::Abyssea);
        }
        if s == "qm" {
            return Some(Self::Field);
        }
        if s == "voidwalker" {
            return Some(Self::Voidwalker);
        }
        if s == "pet" {
            return Some(Self::Pet);
        }
        if let Some(m) = s.strip_prefix("rov:") {
            let m: u8 = m.parse().ok()?;
            return matches!(
                m,
                crate::rov::LIONS_ROAR | crate::rov::LOST_AVATAR | crate::rov::SOMBER_DREAMS
            )
            .then_some(Self::Rhapsodies(m));
        }
        if let Some(m) = s.strip_prefix("asa:") {
            let m: u8 = m.parse().ok()?;
            return (m == crate::asa::SUGAR_COATED_DIRECTIVE).then_some(Self::Shantotto(m));
        }
        if let Some(m) = s.strip_prefix("amk:") {
            let m: u8 = m.parse().ok()?;
            return (m == crate::amk::ERRAND).then_some(Self::Moogle(m));
        }
        if let Some(m) = s.strip_prefix("wotg:") {
            let m: u8 = m.parse().ok()?;
            return (m <= crate::wotg::LAST_KNOWN).then_some(Self::Wings(m));
        }
        if let Some(m) = s.strip_prefix("soa:") {
            let m: u8 = m.parse().ok()?;
            return crate::soa::MISSIONS
                .contains(&m)
                .then_some(Self::Adoulin(m));
        }
        if let Some(m) = s.strip_prefix("acp:") {
            let m: u8 = m.parse().ok()?;
            return (m <= crate::acp::LAST).then_some(Self::Crystalline(m));
        }
        if let Some(f) = s.strip_prefix("mission:") {
            let f: u8 = f.parse().ok()?;
            return crate::nation_events::ENCOUNTERS
                .iter()
                .any(|e| e.formation == u32::from(f))
                .then_some(Self::Mission(f));
        }
        if let Some(q) = s.strip_prefix("quest:") {
            let (log, id) = q.split_once(':')?;
            let (log, id): (u8, u16) = (log.parse().ok()?, id.parse().ok()?);
            return (crate::quest_log::weapon_skill_quest(log, id).is_some()
                || crate::quest_log::chain(log, id).is_some())
            .then_some(Self::Quest(log, id));
        }
        let q: u8 = s.parse().ok()?;
        (q <= crate::crystal_war::MAX_ID).then_some(Self::CrystalWar(q))
    }
}

impl Spawn {
    /// The owned name-table row (`id & 0xfff`).
    pub fn source_row(&self) -> u32 {
        self.id & 0xfff
    }
    /// The engine level: the top of LandSandBoat's range, at most the
    /// engine's level-75 enemy bound (engine policy; the field spawns of
    /// the same zones are bound alike).
    pub fn level(&self) -> u8 {
        self.levels.1.min(75)
    }
    /// Whether it takes a level profile of this table's
    /// ([`enemy_sources`]); a mission battle's opponent has its own.
    pub fn profiled(&self) -> bool {
        !matches!(self.caller, Caller::Mission(_))
    }
    /// Its enemy definition id, if it is [`Self::profiled`].
    pub fn enemy(&self) -> u32 {
        if self.troop {
            TROOP_BASE + u32::from(self.level())
        } else {
            ENEMY_BASE + u32::from(self.level())
        }
    }
    /// The population actor at `home` (its spot grounded on the collision).
    pub fn actor(&self, home: Vec3) -> Actor {
        Actor {
            id: self.id,
            source_row: self.source_row(),
            name: self.name.clone(),
            home,
            radius: 0.4,
            height: 1.9,
            role: Role::Hostile,
        }
    }
}

/// re835: ENGINE-AUTHORED stands where LandSandBoat's spot lies on a slope
/// the owned collision does not support under a body of the monster's
/// size: Cernunnos (LandSandBoat's `(-508.989, 7.048, 288.029)` in Jugner
/// Forest, on ground falling 0.9 m within a metre) stands on the flat
/// ground 3.2 m south-east of it, 4.9 m from the Humus-rich Earth (engine
/// frame, y up). Bastok 6-1's Sphinxes stand on top of the Revelation Rock in
/// LandSandBoat, 3 and 4 m up; the rock is hollow, and one that gets inside
/// can neither reach its adventurer nor be reached: they stand on the sand on
/// either side of the ??? that calls them.
fn stand_for(id: u32) -> Option<Vec3> {
    match id {
        crate::wotg::CERNUNNOS => Some(Vec3::new(-507.989, -8.41, 285.029)),
        0x0107_d1b6 => Some(Vec3::new(-326., 0., -114.)),
        0x0107_d1b7 => Some(Vec3::new(-326.5, -0.3, -110.)),
        _ => None,
    }
}

/// re842: the nearest spot (rings of half a metre out to six metres from
/// `actor`'s home) where its body stands as `area::Definition::validate_scene`
/// requires: supported feet, no terrain through the body, no other body of
/// `placed`.
pub fn stand_near(
    world: &crate::collision::CollisionWorld,
    actor: &crate::area::Actor,
    placed: &[crate::area::Actor],
) -> Option<Vec3> {
    stand_within(world, actor, placed, (12, 2.))
}
/// ENGINE-AUTHORED: [`stand_near`], and for a row with no such spot (deep in a
/// slope or over a ledge) a wider look: twenty metres out and six up or down.
pub fn stand_about(
    world: &crate::collision::CollisionWorld,
    actor: &crate::area::Actor,
    placed: &[crate::area::Actor],
) -> Option<Vec3> {
    stand_near(world, actor, placed).or_else(|| stand_within(world, actor, placed, (40, 6.)))
}
/// The nearest spot within `rings` half metres, at most `level` up or down.
fn stand_within(
    world: &crate::collision::CollisionWorld,
    actor: &crate::area::Actor,
    placed: &[crate::area::Actor],
    (rings, level): (u8, f32),
) -> Option<Vec3> {
    let bears = |home: Vec3| {
        let r = actor.radius;
        [
            Vec3::ZERO,
            Vec3::X * r,
            Vec3::NEG_X * r,
            Vec3::Z * r,
            Vec3::NEG_Z * r,
        ]
        .into_iter()
        .all(|o| {
            let feet = home + o;
            world
                .ground(glam::Vec2::new(feet.x, feet.z), home.y + 0.1)
                .is_some_and(|hit| (hit.height - home.y).abs() <= 0.1)
        }) && world
            .swept_sphere_hit(
                home + Vec3::Y * (r + 0.11),
                home + Vec3::Y * (actor.height - r),
                r,
            )
            .is_none()
            && placed
                .iter()
                .all(|o| o.home.xz().distance_squared(home.xz()) >= (o.radius + r + 0.2).powi(2))
    };
    let at = actor.home;
    for ring in 0..=rings {
        let d = f32::from(ring) * 0.5;
        let steps = if ring == 0 { 1 } else { 8 * u32::from(ring) };
        for k in 0..steps {
            let a = std::f32::consts::TAU * k as f32 / steps as f32;
            let xz = glam::Vec2::new(at.x + d * a.cos(), at.z + d * a.sin());
            let Some(g) = world.ground(xz, at.y + level) else {
                continue;
            };
            let home = Vec3::new(xz.x, g.height, xz.y);
            if (home.y - at.y).abs() <= level && bears(home) {
                return Some(home);
            }
        }
    }
    None
}

fn parse(text: &str) -> Result<Vec<Spawn>, String> {
    let mut out: Vec<Spawn> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = || format!("quest spawn table line {}", n + 1);
        let f: Vec<&str> = line.split('\t').collect();
        // re842: an optional eleventh column marks a troop.
        let troop = match f.get(10) {
            None => false,
            Some(&"troop") => true,
            Some(_) => return Err(bad()),
        };
        if f.len() != 10 && f.len() != 11 {
            return Err(bad());
        }
        let num = |i: usize| f[i].parse::<f32>().map_err(|_| bad());
        let zone: u16 = f[0].parse().map_err(|_| bad())?;
        let id: u32 = f[1].parse().map_err(|_| bad())?;
        let levels: (u8, u8) = (
            f[6].parse().map_err(|_| bad())?,
            f[7].parse().map_err(|_| bad())?,
        );
        let s = Spawn {
            zone,
            id,
            name: f[2].to_owned(),
            at: stand_for(id).unwrap_or(Vec3::new(num(3)?, -num(4)?, num(5)?)),
            levels,
            model: f[8].parse().map_err(|_| bad())?,
            caller: Caller::parse(f[9]).ok_or_else(bad)?,
            troop,
        };
        if s.name.is_empty()
            || id >> 12 != 0x01000 | u32::from(zone)
            || !s.at.is_finite()
            || levels.0 == 0
            || levels.0 > levels.1
            || levels.1 > MAX_LEVEL
            || out.iter().any(|o| o.id == id)
        {
            return Err(bad());
        }
        out.push(s);
    }
    Ok(out)
}

/// re916: the fishing monsters (`content/lsb/fishing-mobs.tsv`) as called
/// monsters: an ordinary one takes the field level profile (a troop), a
/// notorious one the notorious profile; no spot of their own.
fn fished() -> impl Iterator<Item = Spawn> {
    crate::fishing::all_mobs().map(|m| Spawn {
        zone: m.zone,
        id: m.id,
        name: m.name.clone(),
        at: Vec3::ZERO,
        levels: m.levels,
        model: m.model,
        caller: Caller::Fished,
        troop: !m.nm,
    })
}

/// The parsed table (re916: and the fishing monsters; and the orb
/// battlefields' monsters, `crate::bcnm`; and Limbus's sectors' monsters,
/// `crate::limbus_sectors`).
pub fn table() -> Result<&'static [Spawn], String> {
    static DATA: OnceLock<Result<Vec<Spawn>, String>> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut out = parse(SOURCE)?;
        for s in fished()
            .chain(crate::bcnm::spawns())
            .chain(crate::assault::spawns())
            .chain(crate::limbus_sectors::spawns())
            .chain(crate::dynamis_spawns::spawns())
            .chain(crate::nyzul::spawns())
            .chain(crate::side_systems::garrison::spawns())
            .chain(crate::side_systems::charts::spawns())
        {
            if s.name.is_empty()
                || s.id >> 12 != 0x01000 | u32::from(s.zone)
                || s.levels.0 == 0
                || s.levels.0 > s.levels.1
                || s.levels.1 > MAX_LEVEL
                || out.iter().any(|o| o.id == s.id)
            {
                return Err(format!(
                    "fishing, battlefield or Limbus monster {:#010x}",
                    s.id
                ));
            }
            out.push(s);
        }
        Ok(out)
    })
    .as_ref()
    .map(Vec::as_slice)
    .map_err(Clone::clone)
}

/// Quest monster `id`, if it is one.
pub fn spawn(id: u32) -> Option<&'static Spawn> {
    static INDEX: OnceLock<std::collections::HashMap<u32, usize>> = OnceLock::new();
    let table = table().ok()?;
    let index = INDEX.get_or_init(|| table.iter().enumerate().map(|(i, s)| (s.id, i)).collect());
    index.get(&id).map(|&i| &table[i])
}

/// The quest monsters of area `zone`.
pub fn zone_spawns(zone: u16) -> impl Iterator<Item = &'static Spawn> {
    table()
        .unwrap_or_default()
        .iter()
        .filter(move |s| s.zone == zone)
}

/// The most a catalog packet of [`enemy_sources`] holds before the next
/// one starts (`enemies::Catalog::parse` takes 32 KiB).
const PACKET: usize = 31 * 1024;
/// A level whose rows overflow a packet continues in an overflow
/// definition of the same profile, this much higher (and again for each
/// further packet), named `.2`, `.3`, ...: above every field profile and
/// its overflows (`field_spawns`, up to 10,275 + level).
const OVERFLOW: u32 = 5000;

/// Their enemy definitions and bindings (`enemies::builtin`): the
/// engine's notorious level profile (`field_spawns::nm_profile`, twice
/// the experience); re842: a troop the ordinary one (`field_spawns::
/// profile`, the base experience). The rows fill packets of at most
/// [`PACKET`] bytes in table order: the first packet is the one catalog
/// these rows made before they outgrew it, and a level cut by a packet's
/// end goes on in an overflow definition ([`OVERFLOW`]).
pub fn enemy_sources() -> Result<&'static [String], String> {
    static DATA: OnceLock<Result<Vec<String>, String>> = OnceLock::new();
    DATA.get_or_init(|| {
        const HEAD: &str = "FFXI_ENEMIES 1\n";
        let mut packets = Vec::new();
        let mut out = String::from(HEAD);
        for troop in [false, true] {
            let mut levels: Vec<u8> = table()?
                .iter()
                .filter(|s| s.profiled() && s.troop == troop)
                .map(Spawn::level)
                .collect();
            levels.sort_unstable();
            levels.dedup();
            for level in levels {
                let base = crate::regional_content::base_exp(level)?;
                let (id, tag, (hp, damage), exp) = if troop {
                    (
                        TROOP_BASE + u32::from(level),
                        "troop",
                        crate::field_spawns::profile(level),
                        base,
                    )
                } else {
                    (
                        ENEMY_BASE + u32::from(level),
                        "nm",
                        crate::field_spawns::nm_profile(level),
                        (base * 2).min(10_000),
                    )
                };
                let head = format!("enemy {id} 1 quest.{tag}.{level} {level} {hp} {damage} {exp}\n");
                if out.len() + head.len() > PACKET {
                    packets.push(std::mem::replace(&mut out, String::from(HEAD)));
                }
                out += &head;
                let (mut current, mut part) = (id, 1);
                for s in table()?
                    .iter()
                    .filter(|s| s.profiled() && s.troop == troop && s.level() == level)
                {
                    let mut line = format!("spawn {} 0x{:08x} {current} 1\n", s.zone, s.id);
                    if out.len() + line.len() > PACKET {
                        packets.push(std::mem::replace(&mut out, String::from(HEAD)));
                        part += 1;
                        current = id + OVERFLOW * (part - 1);
                        out += &format!(
                            "enemy {current} 1 quest.{tag}.{level}.{part} {level} {hp} {damage} {exp}\n"
                        );
                        line = format!("spawn {} 0x{:08x} {current} 1\n", s.zone, s.id);
                    }
                    out += &line;
                }
            }
        }
        packets.push(out);
        Ok(packets)
    })
    .as_ref()
    .map(Vec::as_slice)
    .map_err(Clone::clone)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerfilcher_dradzad_is_claws_of_the_griffons_jugner_forest_orc() {
        let s = spawn(crate::crystal_war::FINGERFILCHER_DRADZAD).unwrap();
        assert_eq!(s.zone, 82);
        assert_eq!(s.id, 0x0105_2176);
        assert_eq!(s.source_row(), 0x176);
        assert_eq!(s.name, "Fingerfilcher Dradzad");
        assert_eq!(
            s.caller,
            Caller::CrystalWar(crate::crystal_war::CLAWS_OF_THE_GRIFFON)
        );
        assert_eq!((s.levels, s.level(), s.model), ((62, 65), 65, 2036));
        assert_eq!(s.at, Vec3::new(63.775, -0.263, 324.493));
        // Never a field spawn: the released field table stays as it was.
        assert!(crate::field_spawns::spawn(s.id).is_none());
        let own = |zone| {
            zone_spawns(zone)
                .filter(|s| !matches!(s.caller, Caller::Field | Caller::Voidwalker))
                .collect::<Vec<_>>()
        };
        assert_eq!(own(82).len(), 2);
        // East Ronfaure [S]: only its three Goblin Patrolmen's pets.
        assert_eq!(own(81).len(), 3);
        assert!(own(81).iter().all(|s| s.caller == Caller::Pet));
        let enemy = crate::enemies::builtin().unwrap().actor(s.id).unwrap();
        assert_eq!(enemy.level, 65);
        assert_eq!(
            (enemy.hp, enemy.damage),
            crate::field_spawns::nm_profile(65)
        );
    }

    #[test]
    fn galarhigg_is_purple_the_new_blacks_la_vaule_dragon() {
        let s = spawn(crate::wotg::GALARHIGG).unwrap();
        assert_eq!((s.zone, s.id, s.source_row()), (85, 0x0105_5131, 0x131));
        assert_eq!(s.name, "Galarhigg");
        assert_eq!(s.caller, Caller::Wings(crate::wotg::PURPLE_THE_NEW_BLACK));
        assert_eq!((s.levels, s.level(), s.model), ((65, 65), 65, 420));
        assert_eq!(s.at, Vec3::new(-449.661, 116.5, 361.521));
        assert!(crate::field_spawns::spawn(s.id).is_none());
        assert_eq!(zone_spawns(85).count(), 1);
        // re809: the notorious profile, so the NM health rate applies.
        let enemy = crate::enemies::builtin().unwrap().actor(s.id).unwrap();
        assert_eq!(enemy.level, 65);
        assert_eq!(
            (enemy.hp, enemy.damage),
            crate::field_spawns::nm_profile(65)
        );
    }

    #[test]
    fn the_table_refuses_malformed_rows() {
        let row = "82\t17113462\tX\t1\t2\t3\t62\t65\t2036\t16";
        assert_eq!(parse(row).unwrap().len(), 1);
        assert_eq!(
            parse("85\t17125681\tX\t1\t2\t3\t65\t65\t420\twotg:6").unwrap()[0].caller,
            Caller::Wings(6)
        );
        for bad in [
            "85\t17125681\tX\t1\t2\t3\t65\t65\t420\twotg:99",
            "85\t17125681\tX\t1\t2\t3\t65\t65\t420\twotg:",
            "82\t17113462\tX\t1\t2\t3\t66\t65\t2036\t16",
            "81\t17113462\tX\t1\t2\t3\t62\t65\t2036\t16",
            "82\t17113462\t\t1\t2\t3\t62\t65\t2036\t16",
            "82\t17113462\tX\t1\t2\t3\t62\t65\t2036\t200",
            "82\t17113462\tX\t1\t2\t3\t62\t65\t2036",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        assert!(parse(&format!("{row}\n{row}")).is_err());
    }
}
