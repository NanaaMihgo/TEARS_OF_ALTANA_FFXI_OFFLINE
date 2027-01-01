//! re774: field monster aggression and linking.
//!
//! Which field monsters are aggressive, how they detect (sight, sound, low
//! HP, magic, job abilities), whether they see through Sneak and Invisible
//! and whether they link is LandSandBoat's data (`content/lsb/mob-aggro.tsv`,
//! GPL-3.0-or-later, LandSandBoat commit `f07e73a8`, data only; see
//! docs/research/provenance.md). The rules that read it are written for the
//! engine from the original game's well-known behaviour (the emulator's code
//! was read as a reference only):
//!
//! - an aggressive monster engages the player when it detects them (alter
//!   egos and companions are never noticed on their own), unless the
//!   player's level makes it check "Too weak"
//!   (the engine's own check, [`crate::enemies::Definition::difficulty`]);
//!   a resting player is detected whatever the level;
//! - sight: within the sight range and the monster's 90-degree facing cone,
//!   not while Invisible (or hidden); sound: within the sound range, not
//!   while Sneak is up; magic: a spell being cast within the magic range;
//!   low HP (below 75 %) and job abilities and weapon skills: within 20 m.
//!   True detection sees through Sneak and Invisible. Every sense needs a
//!   clear line of sight from the monster;
//! - a linking monster of the same family joins a fight one of its kin is
//!   in when it stands within its link radius of it (and, if it detects by
//!   sight only, faces it), whoever started that fight.
//!
//! - re778: a field monster in a fight keeps track of its target while it
//!   can detect it (its senses, the line of sight needed only beyond melee
//!   reach), tracks it by scent when it detects by scent, or cannot move
//!   (asleep, stunned, bound); after [`DEAGGRO_TICKS`] without that it loses
//!   interest and walks home (LandSandBoat's 25 s deaggro).
//!
//! The scan runs every [`SCAN_TICKS`] host ticks (LandSandBoat's zone tick is
//! 400 ms) and only over monsters near the player. Every value here is session behaviour: nothing is saved (a fight it starts is
//! an ordinary saved fight; a restored fight starts its tracking afresh).
use glam::{Vec3, Vec3Swizzles};
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/mob-aggro.tsv");
/// The families that help one another (goblins, moblins and bugbears; orcs
/// and their war machines; ...).
const LINK_GROUPS: &str = include_str!("../content/lsb/mob-link-groups.tsv");

fn parse_groups(source: &str) -> Result<HashMap<u16, u16>, String> {
    let mut groups = HashMap::new();
    for line in source.lines().filter(|l| !l.starts_with('#')) {
        let c: Vec<_> = line.split('\t').collect();
        let [group, family, name] = c[..] else {
            return Err(format!("bad link group row {line}"));
        };
        let number = |v: &str| {
            v.parse::<u16>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or_else(|| format!("bad link group number {v}"))
        };
        if name.is_empty() || groups.insert(number(family)?, number(group)?).is_some() {
            return Err(format!("bad link group family {line}"));
        }
    }
    Ok(groups)
}

/// Whether two different families help each other.
fn allied(a: u16, b: u16) -> bool {
    static GROUPS: OnceLock<HashMap<u16, u16>> = OnceLock::new();
    let groups = GROUPS.get_or_init(|| parse_groups(LINK_GROUPS).expect("bundled link groups"));
    a != b && groups.get(&a).is_some_and(|g| groups.get(&b) == Some(g))
}

/// Detection flags (LandSandBoat `xi.detects`).
pub const SIGHT: u16 = 0x001;
pub const HEARING: u16 = 0x002;
pub const LOW_HP: u16 = 0x004;
pub const MAGIC: u16 = 0x020;
pub const ABILITY: u16 = 0x040;
pub const SCENT: u16 = 0x100;
/// Behaviour flag (LandSandBoat `xi.behavior`): aggroes by ambush.
pub const AMBUSH: u16 = 0x200;

/// The server's default ranges, metres.
pub const SIGHT_RANGE: f32 = 15.;
pub const SOUND_RANGE: f32 = 8.;
pub const MAGIC_RANGE: f32 = 20.;
pub const LINK_RADIUS: f32 = 10.;
/// Low HP and ability detection only reach this far.
pub const CLOSE_RANGE: f32 = 20.;
/// An ambusher springs on anyone this close who is not under Sneak.
pub const AMBUSH_RANGE: f32 = 3.;
/// Half the sight cone (the cone is 90 degrees wide).
pub const SIGHT_HALF_ANGLE: f32 = std::f32::consts::FRAC_PI_4;
/// How far a low-HP detector notices a player of this HP percent (BG-Wiki's
/// facts): 8 yalms with the HP in yellow, 18 in orange, 20 in red; `None`
/// above. The steps are the HP number's colours (`ui::game::hp_colour_index`).
pub fn low_hp_range(hp_percent: u8) -> Option<f32> {
    match hp_percent {
        ..=25 => Some(CLOSE_RANGE),
        26..=50 => Some(18.),
        51..=75 => Some(8.),
        _ => None,
    }
}
/// The farthest any sense reaches, for the scan's prefilter.
pub const MAX_RANGE: f32 = 32.;

/// re778: ticks a fighting monster goes without detecting its target before
/// it loses interest (LandSandBoat's 25 s, `MOB_ADDITIONAL_TIME_TO_DEAGGRO`
/// 0).
pub const DEAGGRO_TICKS: u64 = 25 * 60;
/// re778: within this distance a fighting monster needs no line of sight to
/// its target (LandSandBoat: its battle target within melee range).
pub const MELEE_REACH: f32 = 4.;
/// Host ticks between scans (0.4 s at 60 Hz).
pub const SCAN_TICKS: u64 = 24;
/// Ticks without aggression after arriving in an area, a restore, a
/// cutscene or turning aggression on (5 s).
pub const GRACE_TICKS: u32 = 5 * 60;
/// How long a cast or a job ability stays noticeable after it is used
/// (a little more than one scan for an ability; a typical cast for magic).
pub const ABILITY_TICKS: u64 = 30;
pub const MAGIC_TICKS: u64 = 3 * 60;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Behaviour {
    pub aggressive: bool,
    pub links: bool,
    pub true_detection: bool,
    pub detects: u16,
    pub flags: u16,
    pub sight: f32,
    pub sound: f32,
    pub magic: f32,
    pub link_radius: f32,
    pub no_link: bool,
    pub always_aggro: bool,
    pub no_aggro: bool,
    pub family: u16,
}

impl Behaviour {
    /// Whether it engages on its own at all.
    pub fn hostile(&self) -> bool {
        (self.aggressive || self.always_aggro) && !self.no_aggro
    }
}

fn parse_row(c: &[&str]) -> Result<((u16, String), Behaviour), String> {
    if c.len() != 15 {
        return Err(format!("mob-aggro row has {} columns", c.len()));
    }
    let flag = |s: &str| match s {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(format!("bad mob-aggro flag {s}")),
    };
    let hex = |s: &str| {
        u16::from_str_radix(s.trim_start_matches("0x"), 16)
            .map_err(|e| format!("bad mob-aggro flags {s}: {e}"))
    };
    let range = |s: &str, default: f32| -> Result<f32, String> {
        if s == "-" {
            Ok(default)
        } else {
            s.parse::<u16>()
                .map(f32::from)
                .map_err(|e| format!("bad mob-aggro range {s}: {e}"))
        }
    };
    let set = |s: &str| -> Result<bool, String> {
        if s == "-" {
            Ok(false)
        } else {
            s.parse::<i32>()
                .map(|v| v > 0)
                .map_err(|e| format!("bad mob-aggro mod {s}: {e}"))
        }
    };
    let zone = c[0]
        .parse::<u16>()
        .map_err(|e| format!("bad mob-aggro zone: {e}"))?;
    Ok((
        (zone, c[1].to_string()),
        Behaviour {
            aggressive: flag(c[2])?,
            links: flag(c[3])?,
            true_detection: flag(c[4])?,
            detects: hex(c[5])?,
            flags: hex(c[6])?,
            sight: range(c[7], SIGHT_RANGE)?,
            sound: range(c[8], SOUND_RANGE)?,
            magic: range(c[9], MAGIC_RANGE)?,
            link_radius: range(c[10], LINK_RADIUS)?,
            no_link: set(c[11])?,
            always_aggro: set(c[12])?,
            no_aggro: set(c[13])?,
            family: c[14]
                .parse()
                .map_err(|e| format!("bad mob-aggro family: {e}"))?,
        },
    ))
}

/// The table: (zone, template) -> behaviour.
pub type Table = HashMap<(u16, String), Behaviour>;

/// The parsed table.
pub fn table() -> Result<&'static Table, String> {
    static DATA: OnceLock<Result<Table, String>> = OnceLock::new();
    DATA.get_or_init(|| {
        SOURCE
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .map(|l| parse_row(&l.split('\t').collect::<Vec<_>>()))
            .collect()
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// The behaviour of field spawn `id` (an actor entity id), through its
/// LandSandBoat spawn's template. `None`: not a LandSandBoat field spawn
/// (authored camps, mission and battlefield enemies never aggro).
pub fn behaviour(id: u32) -> Option<Behaviour> {
    static INDEX: OnceLock<HashMap<u32, Behaviour>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            let (Ok(spawns), Ok(lsb), Ok(table)) = (
                crate::field_spawns::table(),
                crate::lsb_mobs::tables(),
                table(),
            ) else {
                return HashMap::new();
            };
            spawns
                .iter()
                .filter_map(|s| {
                    let point = lsb.spawn(s.lsb?)?;
                    let b = table.get(&(point.zone, point.template.clone()))?;
                    Some((s.id, *b))
                })
                .collect()
        })
        .get(&id)
        .copied()
}

/// What the scanned target is doing (the player, or for a companion only
/// its position and HP).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Senses {
    pub invisible: bool,
    pub sneak: bool,
    pub hp_percent: u8,
    pub casting: bool,
    pub ability: bool,
    /// Yalms taken off the distance a monster hears from (Stealth).
    pub stealth: u8,
}

/// Whether a monster at `at` facing `heading` (the engine's heading: the
/// forward direction is (sin, 0, cos)) notices a target at `target`, before
/// the line-of-sight test (the caller's).
pub fn notices(b: &Behaviour, at: Vec3, heading: f32, target: Vec3, s: Senses) -> bool {
    let distance = at.distance(target);
    if distance > MAX_RANGE {
        return false;
    }
    let invisible = s.invisible && !b.true_detection;
    let sneak = s.sneak && !b.true_detection;
    if b.detects & SIGHT != 0
        && !invisible
        && distance < b.sight
        && facing(at, heading, target, SIGHT_HALF_ANGLE)
    {
        return true;
    }
    if b.flags & AMBUSH != 0 && distance < AMBUSH_RANGE && !sneak {
        return true;
    }
    if b.detects & HEARING != 0 && distance < b.sound - f32::from(s.stealth) && !sneak {
        return true;
    }
    if b.detects & MAGIC != 0 && distance < b.magic && s.casting {
        return true;
    }
    if distance > CLOSE_RANGE {
        return false;
    }
    if b.detects & LOW_HP != 0 && low_hp_range(s.hp_percent).is_some_and(|r| distance <= r) {
        return true;
    }
    b.detects & ABILITY != 0 && s.ability
}

/// Whether `target` lies within `half` radians of the heading (the
/// target on top of the monster counts as in front).
pub fn facing(at: Vec3, heading: f32, target: Vec3, half: f32) -> bool {
    let d = (target - at).xz();
    if d.length_squared() < 1e-6 {
        return true;
    }
    let forward = glam::Vec2::new(heading.sin(), heading.cos());
    forward.dot(d.normalize()) >= half.cos()
}

/// Whether linker `l` (at `at`, facing `heading`) joins kin `engaged`
/// fighting at `kin`: both link and are the same family, or their families
/// help each other (whether or not they help their own), within the linker's link
/// radius, and a sight-only linker faces it. Line of sight is the caller's.
pub fn links_to(l: &Behaviour, at: Vec3, heading: f32, engaged: &Behaviour, kin: Vec3) -> bool {
    let kin_links = l.links && engaged.links && l.family == engaged.family;
    (kin_links || allied(l.family, engaged.family))
        && !l.no_link
        && at.distance(kin) <= l.link_radius
        && (l.detects & SIGHT == 0
            || l.detects & HEARING != 0
            || facing(at, heading, kin, SIGHT_HALF_ANGLE))
}

/// re778: whether a fighting monster at `at` still detects its target at
/// `target` (LandSandBoat's `CanTrackByScent` or `CanDetectTarget`): by
/// scent when it detects by scent (`deodorized` masks it), else by its
/// senses while it faces the target (a fighting monster turns to it) when
/// `sees` (a clear line of sight, or within [`MELEE_REACH`]).
pub fn keeps_track(
    b: &Behaviour,
    at: Vec3,
    target: Vec3,
    s: Senses,
    deodorized: bool,
    sees: bool,
) -> bool {
    if b.detects & SCENT != 0 && !deodorized {
        return true;
    }
    let d = (target - at).xz();
    let heading = if d.length_squared() < 1e-6 {
        0.
    } else {
        d.x.atan2(d.y)
    };
    sees && notices(b, at, heading, target, s)
}

/// Session-only aggression state (never saved): the grace after arrival
/// and when a cast or a job ability was last used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    grace: u32,
    magic_until: u64,
    ability_until: u64,
    /// Whether the last tick had aggression on (turning it on starts a
    /// grace).
    on: bool,
    /// re778: each fighting field monster's last tick of detecting its
    /// target.
    tracked: BTreeMap<u32, u64>,
    /// The monster a cast, song or shot under way is meant for, while
    /// nothing has reached it yet.
    unaware: Option<u32>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            grace: GRACE_TICKS,
            magic_until: 0,
            ability_until: 0,
            on: false,
            tracked: BTreeMap::new(),
            unaware: None,
        }
    }
}

impl Session {
    /// A new arrival (area entry, restore): a fresh grace.
    pub fn arrive(&mut self) {
        *self = Self::default();
    }
    /// One host tick at `now`; whether this tick scans.
    pub fn tick(&mut self, enabled: bool, now: u64) -> bool {
        if !enabled {
            self.on = false;
            return false;
        }
        if !self.on {
            self.on = true;
            self.grace = GRACE_TICKS;
        }
        if self.grace > 0 {
            self.grace -= 1;
            return false;
        }
        now.is_multiple_of(SCAN_TICKS)
    }
    pub fn note_magic(&mut self, now: u64) {
        self.magic_until = now + MAGIC_TICKS;
    }
    pub fn note_ability(&mut self, now: u64) {
        self.ability_until = now + ABILITY_TICKS;
    }
    pub fn casting(&self, now: u64) -> bool {
        now < self.magic_until
    }
    pub fn ability(&self, now: u64) -> bool {
        now < self.ability_until
    }
    /// Whether monster `id` does not know yet that it is being acted on.
    pub fn unaware(&self, id: u32) -> bool {
        self.unaware == Some(id)
    }
    pub fn unaware_target(&self) -> Option<u32> {
        self.unaware
    }
    pub fn keep_unaware(&mut self, id: u32) {
        self.unaware = Some(id);
    }
    /// Monster `id` was reached (or noticed someone): it fights.
    pub fn rouse(&mut self, id: u32) {
        if self.unaware == Some(id) {
            self.unaware = None;
        }
    }
    pub fn in_grace(&self) -> bool {
        self.grace > 0
    }
    /// re778: fighting monster `id` detected its target at `now` or not;
    /// whether it has now gone [`DEAGGRO_TICKS`] without (a monster first
    /// seen now starts tracked).
    pub fn track(&mut self, id: u32, now: u64, detected: bool) -> bool {
        let seen = self.tracked.entry(id).or_insert(now);
        if detected || *seen > now {
            *seen = now;
        }
        now - *seen >= DEAGGRO_TICKS
    }
    /// re778: keep tracking only the monsters `fighting` names.
    pub fn retain_tracked(&mut self, fighting: impl Fn(u32) -> bool) {
        self.tracked.retain(|id, _| fighting(*id));
    }
    /// re778: start every fight's tracking afresh (aggression off, the
    /// grace, a dialogue or anything else that stops the scan).
    pub fn reset_tracking(&mut self) {
        self.tracked.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Goblins, moblins and bugbears, orcs and war machines, single bats and
    /// bat trios, saplings and treants help each other; other families do
    /// not, and the radius and the facing hold for them too.
    #[test]
    fn allied_families_link_across() {
        assert!(allied(58, 56) && allied(63, 64) && allied(77, 81) && allied(150, 152));
        assert!(!allied(58, 63) && !allied(58, 58));
        let goblin = table().unwrap()[&(101, "Goblin_Thug".to_string())];
        assert_eq!(goblin.family, 58);
        let bugbear = Behaviour {
            family: 56,
            links: false,
            ..goblin
        };
        let near = Vec3::new(0., 0., 6.);
        assert!(links_to(&bugbear, Vec3::ZERO, 0., &goblin, near));
        assert!(links_to(&goblin, Vec3::ZERO, 0., &bugbear, near));
        assert!(!links_to(&goblin, Vec3::ZERO, 0., &bugbear, near * 2.));
        assert!(!links_to(&goblin, Vec3::ZERO, 0., &orc(), near));
        // Its own family still needs the link flag.
        assert!(!links_to(&bugbear, Vec3::ZERO, 0., &bugbear, near));
        assert!(parse_groups("1\t2").is_err());
    }

    fn orc() -> Behaviour {
        table().unwrap()[&(100, "Orcish_Fodder".to_string())]
    }

    /// re778: tracking by scent, by senses with a sight line, and the 25 s
    /// clock (restarted by a detection or a reset).
    #[test]
    fn fighting_monsters_keep_track_or_lose_interest() {
        let orc = orc();
        let goblin = table().unwrap()[&(101, "Goblin_Thug".to_string())];
        let s = Senses {
            hp_percent: 100,
            ..Senses::default()
        };
        let behind = Vec3::new(0., 0., -6.);
        // The orc smells its target wherever it is, unless deodorized.
        assert!(keeps_track(&orc, Vec3::ZERO, behind, s, false, false));
        assert!(!keeps_track(&orc, Vec3::ZERO, behind, s, true, false));
        // The goblin sees it (it turns to its target) with a sight line...
        assert!(keeps_track(&goblin, Vec3::ZERO, behind, s, false, true));
        assert!(!keeps_track(&goblin, Vec3::ZERO, behind, s, false, false));
        // ...not under Invisible, nor beyond its sight.
        let hidden = Senses {
            invisible: true,
            ..s
        };
        assert!(!keeps_track(
            &goblin,
            Vec3::ZERO,
            behind,
            hidden,
            false,
            true
        ));
        assert!(!keeps_track(
            &goblin,
            Vec3::ZERO,
            Vec3::new(0., 0., 16.),
            s,
            false,
            true
        ));
        let mut session = Session::default();
        assert!(!session.track(7, 100, false));
        assert!(!session.track(7, 100 + DEAGGRO_TICKS - 1, false));
        assert!(!session.track(7, 100 + DEAGGRO_TICKS - 1, true));
        assert!(session.track(7, 100 + 2 * DEAGGRO_TICKS - 1, false));
        session.reset_tracking();
        assert!(!session.track(7, 10_000, false));
        session.retain_tracked(|id| id != 7);
        assert!(!session.track(7, 10_000 + DEAGGRO_TICKS - 1, false));
    }

    #[test]
    fn table_parses_with_retail_flags() {
        let t = table().unwrap();
        // re839: 70 more (Rala Waterways, Yorcia Weald, Cirdas Caverns);
        // re860: 49 more (Beaucedine Glacier [S], Xarcabard [S]); re904: 51
        // more (Foret de Hennetiel, Sih Gates); re905: 39 more (Castle Zvahl
        // Baileys [S]); re911: 84 more (Castle Zvahl Keep [S], Kamihr
        // Drifts, Woh Gates); revision 18's zones: 954 more.
        // Revision 19: 335 more; revision 21 (the Sky): 27 more; revision
        // 22: Despot and its placeholder Groundskeepers, 2 more; revision 24
        // (the Dynamis areas): 750 more; revision 27 (Escha - Zi'Tah, Escha -
        // Ru'Aun, Reisenjima): 70 more; revision 29 (the scripted notorious
        // monsters): 70 more; revision 30 (the conditional ones): 59 more.
        assert_eq!(t.len(), 4741);
        let orc = orc();
        assert!(orc.aggressive && orc.links && !orc.true_detection);
        assert_eq!(orc.detects, SIGHT | SCENT);
        assert_eq!((orc.sight, orc.sound), (SIGHT_RANGE, SOUND_RANGE));
        let rabbit = t[&(100, "Wild_Rabbit".to_string())];
        assert!(!rabbit.hostile() && !rabbit.links);
        // Bones hear and smell blood (low HP).
        let bones = t[&(100, "Enchanted_Bones_war".to_string())];
        assert!(bones.aggressive);
        assert_eq!(bones.detects, HEARING | LOW_HP);
        // Every field spawn has its template's behaviour.
        for s in crate::field_spawns::table().unwrap() {
            assert!(behaviour(s.id).is_some(), "{:#010x} {}", s.id, s.name);
        }
    }

    #[test]
    fn sight_needs_the_facing_cone_and_no_invisible() {
        let b = orc();
        let at = Vec3::ZERO;
        let s = Senses {
            hp_percent: 100,
            ..Senses::default()
        };
        // Facing +z (heading 0): 10 m ahead is seen, 10 m behind is not.
        assert!(notices(&b, at, 0., Vec3::new(0., 0., 10.), s));
        assert!(!notices(&b, at, 0., Vec3::new(0., 0., -10.), s));
        // 40 degrees off is in the cone, 50 degrees is not.
        let off = |deg: f32| Vec3::new(deg.to_radians().sin(), 0., deg.to_radians().cos()) * 10.;
        assert!(notices(&b, at, 0., off(40.), s));
        assert!(!notices(&b, at, 0., off(50.), s));
        // Beyond the sight range.
        assert!(!notices(&b, at, 0., Vec3::new(0., 0., 15.5), s));
        // Invisible hides from sight unless true detection.
        let hidden = Senses {
            invisible: true,
            ..s
        };
        assert!(!notices(&b, at, 0., Vec3::new(0., 0., 5.), hidden));
        let truth = Behaviour {
            true_detection: true,
            ..b
        };
        assert!(notices(&truth, at, 0., Vec3::new(0., 0., 5.), hidden));
    }

    #[test]
    fn sound_low_hp_magic_and_abilities() {
        let bones = table().unwrap()[&(100, "Enchanted_Bones_war".to_string())];
        let at = Vec3::ZERO;
        let full = Senses {
            hp_percent: 100,
            ..Senses::default()
        };
        // Heard from behind within 8 m, not beyond; Sneak hides it.
        assert!(notices(&bones, at, 0., Vec3::new(0., 0., -7.), full));
        assert!(!notices(&bones, at, 0., Vec3::new(0., 0., -9.), full));
        let sneak = Senses {
            sneak: true,
            ..full
        };
        assert!(!notices(&bones, at, 0., Vec3::new(0., 0., -7.), sneak));
        // Low HP is noticed even under Sneak, the farther the lower it is.
        for (hp_percent, reach) in [
            (75, 8.),
            (51, 8.),
            (50, 18.),
            (26, 18.),
            (25, 20.),
            (1, 20.),
        ] {
            let hurt = Senses {
                hp_percent,
                ..sneak
            };
            for (z, seen) in [(reach - 0.5, true), (reach + 0.5, false)] {
                let to = Vec3::new(0., 0., -z);
                assert_eq!(
                    notices(&bones, at, 0., to, hurt),
                    seen,
                    "{hp_percent}% at {z}"
                );
            }
        }
        let healthy = Senses {
            hp_percent: 76,
            ..sneak
        };
        assert!(!notices(&bones, at, 0., Vec3::new(0., 0., -7.), healthy));
        // Magic within the magic range for a magic detector only.
        let magic = Behaviour {
            detects: MAGIC,
            ..bones
        };
        let casting = Senses {
            casting: true,
            ..full
        };
        assert!(notices(&magic, at, 0., Vec3::new(0., 0., -19.), casting));
        assert!(!notices(&magic, at, 0., Vec3::new(0., 0., -19.), full));
        assert!(!notices(&bones, at, 0., Vec3::new(0., 0., -19.), casting));
        let ability = Behaviour {
            detects: ABILITY,
            ..bones
        };
        let used = Senses {
            ability: true,
            ..full
        };
        assert!(notices(&ability, at, 0., Vec3::new(0., 0., -15.), used));
        assert!(!notices(&ability, at, 0., Vec3::new(0., 0., -15.), full));
    }

    #[test]
    fn level_check_and_links() {
        let orc = orc();
        let kin = Vec3::new(0., 0., 5.);
        // A sight-only linker must face its kin.
        let sight_only = Behaviour {
            detects: SIGHT,
            ..orc
        };
        assert!(links_to(&sight_only, Vec3::ZERO, 0., &orc, kin));
        assert!(!links_to(
            &sight_only,
            Vec3::ZERO,
            std::f32::consts::PI,
            &orc,
            kin
        ));
        assert!(!links_to(
            &orc,
            Vec3::ZERO,
            0.,
            &orc,
            Vec3::new(0., 0., 11.)
        ));
        let other = Behaviour { family: 1, ..orc };
        assert!(!links_to(&other, Vec3::ZERO, 0., &orc, kin));
        let alone = Behaviour {
            links: false,
            ..orc
        };
        assert!(!links_to(&alone, Vec3::ZERO, 0., &orc, kin));
    }

    #[test]
    fn session_grace_and_scan_cadence() {
        let mut s = Session::default();
        // Off: never scans.
        assert!(!(0..1000).any(|t| s.tick(false, t)));
        // On: a grace first, then one scan every SCAN_TICKS.
        let scans: Vec<u64> = (1000..2000).filter(|&t| s.tick(true, t)).collect();
        assert!(scans[0] >= 1000 + u64::from(GRACE_TICKS));
        assert!(scans.windows(2).all(|w| w[1] - w[0] == SCAN_TICKS));
        // Turning it off and on again starts a new grace.
        s.tick(false, 2000);
        assert!(!s.tick(true, 2016) && s.in_grace());
        s.note_ability(10);
        assert!(s.ability(39) && !s.ability(40));
        s.note_magic(10);
        assert!(s.casting(189) && !s.casting(190));
    }
}
