//! Private offline survey (re749): author the engine's field monster
//! spawns (`world_core::field_spawns`, `content/npc/field-spawns.tsv`).
//!
//! `field_spawn_survey <catalog.areas> <out.tsv> <mob-regions.tsv>
//! <base field-spawns.tsv>` with `FFXI_DATA_DIR`.
//!
//! re756: the base table is the released one (format 2 or 3); its rows are
//! written unchanged as revision 1 and each zone gains revision 2 rows
//! (`lsb` module: kept rows, the 96 bound, the 32-rig registry bound).
//!
//! re752: a zone LandSandBoat covers (`world_core::lsb_mobs`: at least one
//! of its spawns matches an owned entity row with an owned rig and stands on
//! the owned collision) takes LandSandBoat's spawns instead (module `lsb`:
//! fixed points at their retail spot, roam-region spawns at points of their
//! region from the private region extract `mob-regions.tsv`, LandSandBoat's
//! levels, respawns and hour windows). Only the zones it does not cover keep
//! the re749 survey below, unchanged.
//!
//! For each catalog area of a zone in [`ZONES`] (an engine-authored level
//! range per field zone and dungeon, from general knowledge of the
//! original game), it reads the zone's owned entity-name table and keeps
//! the species the engine draws with a real owned rig
//! (`asset_cache::monster_models`) that the table lists at least twice (a
//! regular species, not a named monster). It floods the ground a body can
//! walk to from the area entry, its actors and its owned arrivals (the
//! player's own movement, 5 m lattice,
//! `body_flood`'s rule), then places:
//! * hand-placed camps ([`CAMPS`]): a species' groups at the reachable
//!   ground nearest an owned landmark (the zone's owned zone line toward a
//!   named zone, or the entry), where general knowledge of the original
//!   game puts its camps (beastmen by their strongholds);
//! * spread groups of the zone's roster over the rest of the reachable
//!   ground (farthest-point sampling), species weighted by how many owned
//!   entity rows each has and by how well its level band fits the zone.
//!
//! Every point stands by the motion rules (`area_motion::stands`), clear of
//! the entry (30 m), the zone lines (25 m) and every existing actor (15 m),
//! with room to roam. Entity ids are unused rows of the owned table not
//! held by any population or enemy binding. Writes the TSV and prints a
//! per-zone summary. Never reads or writes a save, profile or package.
use asset_cache::bundle::ExplorationBundle;
use formats::entity_names::EntityNames;
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use world_core::collision::{CollisionWorld, Player, Rules};

#[path = "field_spawn_survey/lsb.rs"]
mod lsb;

/// Engine-authored level range per zone (general knowledge of the original
/// game's zone level bands; approximate). Towns, battlefields, instances
/// and mission-only areas are absent, as are the zones whose populations
/// a mission pack holds exact (Promathia, Aht Urhgan, Zi'Tah, Behemoth's
/// Dominion, the Den of Rancor, Ru'Aun Gardens).
const ZONES: &[(u16, u8, u8)] = &[
    (82, 20, 35),
    // re797: the three [S] areas of WotG mission 1 (revision 7).
    (84, 20, 35),
    (91, 20, 35),
    (98, 25, 40),
    // re800: the [S] twins of the East Ronfaure, North Gustaberg and West
    // Sarutabaruta maws (revision 8).
    (81, 15, 30),
    (88, 15, 30),
    (95, 15, 30),
    // re802: the Windurst Crystal War quests' areas (revision 9).
    (96, 60, 75),
    (171, 55, 70),
    // re803: Abyssea - Konschtat, Abyssea - Tahrongi and Abyssea - La Theine
    // (revision 10).
    (15, 75, 90),
    (45, 75, 90),
    (132, 75, 90),
    // re806: the San d'Oria and Bastok Crystal War quests' areas (revision
    // 11).
    (83, 60, 75),
    (89, 55, 70),
    (164, 60, 75),
    (175, 65, 80),
    // re810: Abyssea - Attohwa, Misareaux, Vunkerl (Scars) and Altepa,
    // Uleguerand, Grauberg (Heroes) (revision 12).
    (215, 80, 90),
    (216, 80, 90),
    (217, 80, 90),
    (218, 85, 95),
    (253, 85, 95),
    (254, 85, 95),
    // re814: La Vaule [S], WotG missions 6 and 7 (revision 13).
    (85, 70, 85),
    // re816: Yahse Hunting Grounds and Ceizak Battlegrounds, Seekers of
    // Adoulin's first frontier (revision 14).
    (260, 99, 113),
    (261, 99, 113),
    // re839: Rala Waterways, Yorcia Weald and Cirdas Caverns (revision 15).
    (258, 99, 113),
    (263, 99, 113),
    (270, 99, 113),
    // re860: Beaucedine Glacier [S] and Xarcabard [S] (revision 16).
    (136, 70, 85),
    (137, 75, 90),
    // re905: Castle Zvahl Baileys [S] (revision 17; Beaucedine Glacier [S]
    // and Xarcabard [S] grow with the species re905 rigged).
    (138, 75, 90),
    // re904: Foret de Hennetiel and Sih Gates (revision 17; in the catalog
    // since re871 without monsters).
    (262, 99, 113),
    (268, 99, 113),
    // re911: Castle Zvahl Keep [S], Kamihr Drifts and Woh Gates (revision
    // 17, extended: nothing of it has shipped).
    (155, 75, 90),
    (267, 99, 113),
    (273, 99, 113),
    // Revision 18: the areas the mission packs had left without field
    // monsters, and Beadeaux [S] (LandSandBoat covers each; the bands are
    // the fallback's).
    (2, 20, 35),
    (4, 30, 45),
    (5, 50, 70),
    (7, 40, 60),
    (9, 40, 60),
    (11, 40, 60),
    (12, 55, 75),
    (16, 25, 40),
    (18, 25, 40),
    (20, 25, 40),
    (22, 45, 60),
    (24, 30, 45),
    (25, 35, 50),
    (27, 35, 50),
    (28, 45, 60),
    (29, 45, 60),
    (30, 35, 50),
    (33, 65, 75),
    (34, 70, 75),
    (35, 70, 75),
    (51, 60, 80),
    (52, 60, 80),
    (54, 70, 85),
    (61, 70, 85),
    (68, 65, 80),
    (72, 70, 85),
    (79, 70, 85),
    (92, 60, 80),
    (121, 50, 70),
    (127, 50, 70),
    (130, 65, 80),
    (160, 65, 80),
    (161, 50, 65),
    (162, 55, 70),
    // Revision 19: the original and Zilart dungeons new in the catalog
    // (LandSandBoat covers each; the bands are the fallback's).
    (153, 60, 75),
    (154, 70, 75),
    (169, 50, 65),
    (176, 40, 70),
    (191, 5, 20),
    (192, 5, 30),
    (194, 5, 30),
    (196, 15, 35),
    (198, 12, 30),
    (205, 60, 75),
    (212, 40, 75),
    (213, 45, 75),
    // Revision 21: the Sky, Ve'Lugannon Palace and The Shrine of Ru'Avitau
    // (LandSandBoat covers both; the bands are the fallback's).
    (177, 70, 75),
    (178, 70, 75),
    // Revision 24: the ten original Dynamis areas (LandSandBoat covers
    // each; the bands are the fallback's).
    (39, 70, 75),
    (40, 70, 75),
    (41, 70, 75),
    (42, 70, 75),
    (134, 70, 75),
    (135, 70, 75),
    (185, 70, 75),
    (186, 70, 75),
    (187, 70, 75),
    (188, 70, 75),
    // Revision 27: the level-99 areas Escha - Zi'Tah, Escha - Ru'Aun and
    // Reisenjima (LandSandBoat covers each; the bands are the fallback's).
    (288, 70, 75),
    (289, 70, 75),
    (291, 70, 75),
    (90, 20, 35),
    (97, 25, 40),
    (100, 1, 8),
    (101, 1, 10),
    (102, 8, 20),
    (103, 12, 20),
    (104, 15, 25),
    (105, 20, 30),
    (106, 1, 8),
    (107, 1, 8),
    (108, 8, 18),
    (109, 12, 25),
    (110, 15, 30),
    (111, 50, 65),
    (112, 60, 75),
    (113, 50, 65),
    (114, 40, 55),
    (115, 1, 8),
    (116, 1, 8),
    (117, 8, 18),
    (118, 12, 25),
    (119, 15, 30),
    (120, 20, 35),
    // re764: Ro'Maeve (122): the Zilart pack's check now admits its zone's
    // field spawns beside an admitted shape (re756 left it out: the check
    // refused the 94 it placed).
    (122, 55, 70),
    (123, 25, 40),
    (124, 30, 45),
    (125, 35, 50),
    (126, 20, 35),
    (128, 50, 65),
    (140, 10, 20),
    (141, 15, 25),
    (142, 10, 20),
    (143, 10, 20),
    (145, 10, 20),
    (147, 15, 30),
    (148, 25, 40),
    (149, 15, 30),
    (150, 25, 40),
    (151, 20, 40),
    (157, 25, 45),
    (158, 30, 45),
    (159, 50, 70),
    (166, 25, 40),
    (167, 35, 50),
    (172, 1, 10),
    (173, 15, 30),
    (174, 50, 65),
    (184, 20, 35),
    (190, 10, 25),
    (193, 15, 30),
    (195, 30, 50),
    (197, 30, 50),
    (200, 35, 50),
    (204, 35, 55),
    (208, 40, 60),
];

/// Engine-authored species level bands (general knowledge, approximate);
/// a species without one takes its zone's range.
const LEVELS: &[(&str, u8, u8)] = &[
    ("Wild Rabbit", 1, 4),
    ("Forest Hare", 2, 6),
    ("Savanna Rarab", 1, 4),
    ("Sand Hare", 13, 17),
    ("Canyon Rarab", 6, 10),
    ("Beach Bunny", 10, 14),
    ("Bog Bunny", 20, 24),
    ("Variable Hare", 50, 55),
    ("Ding Bats", 3, 7),
    ("Stink Bats", 12, 16),
    ("Night Bats", 18, 22),
    ("Seeker Bats", 25, 30),
    ("Moon Bat", 25, 30),
    ("Blade Bat", 25, 30),
    ("Dire Bat", 45, 50),
    ("Bumblebee", 6, 9),
    ("Huge Hornet", 9, 13),
    ("Killer Bee", 24, 28),
    ("Huge Wasp", 25, 30),
    ("Death Wasp", 45, 50),
    ("Damselfly", 14, 18),
    ("Hill Lizard", 7, 11),
    ("Rock Lizard", 3, 6),
    ("Sand Lizard", 15, 19),
    ("Mist Lizard", 20, 24),
    ("Labyrinth Lizard", 30, 35),
    ("Tunnel Worm", 2, 6),
    ("Rock Eater", 25, 30),
    ("Snipper", 10, 14),
    ("River Crab", 8, 12),
    ("Robber Crab", 25, 30),
    ("Clipper", 28, 32),
    ("Goobbue", 20, 28),
    ("Goobbue Farmer", 25, 30),
    ("Poison Funguar", 15, 19),
    ("Jugner Funguar", 21, 24),
    ("Marsh Funguar", 25, 30),
    ("Poltergeist", 18, 22),
    ("Lost Soul", 35, 40),
    ("Mandragora", 3, 6),
    ("Tiny Mandragora", 1, 3),
    ("Yuhtunga Mandragora", 30, 35),
    ("Yhoator Mandragora", 35, 40),
    ("Pygmaioi", 30, 35),
    ("Akbaba", 9, 13),
    ("Zu", 30, 38),
    ("Bomb", 8, 10),
    ("Grenade", 15, 17),
    ("Explosure", 40, 48),
    ("Orcish Fodder", 4, 8),
    ("Orcish Grunt", 10, 15),
    ("Orcish Fighter", 15, 20),
    ("Orcish Bowshooter", 18, 22),
    ("Orcish Trooper", 22, 26),
    ("Orcish Zerker", 25, 30),
    ("Orcish Dreadnought", 30, 35),
    ("Young Quadav", 3, 7),
    ("Copper Quadav", 8, 12),
    ("Veteran Quadav", 12, 16),
    ("Silver Quadav", 15, 20),
    ("Iron Quadav", 20, 25),
    ("Garnet Quadav", 22, 27),
    ("Ruby Quadav", 25, 30),
    ("Yagudo Initiate", 3, 7),
    ("Yagudo Acolyte", 8, 12),
    ("Yagudo Mendicant", 12, 16),
    ("Yagudo Scribe", 15, 20),
    ("Yagudo Persecutor", 20, 25),
    ("Yagudo Votary", 22, 27),
    ("Yagudo Drummer", 25, 30),
    ("Goblin Thug", 4, 8),
    ("Goblin Ambusher", 13, 17),
    ("Goblin Robber", 15, 20),
    ("Goblin Poacher", 20, 25),
    ("Goblin Reaper", 25, 30),
    ("Goblin Trader", 18, 22),
    ("Goblin Bandit", 25, 30),
    ("Goblin Smithy", 30, 35),
    ("Goblin Craftsman", 30, 35),
    ("Goblin Foreman", 35, 40),
    ("Ghoul", 15, 22),
];

/// Hand-placed camps (general knowledge of the original game): zone,
/// species, anchor (`exit:<ordinal>` the owned zone line toward that zone,
/// or `entry`), groups, members per group.
const CAMPS: &[(u16, &str, &str, u8, u8)] = &[
    // West Ronfaure: Orcish camps toward Ghelsba Outpost.
    (100, "Orcish Fodder", "exit:140", 2, 3),
    // Jugner Forest: Orcs on the road to Davoi.
    (104, "Orcish Grunt", "exit:149", 2, 3),
    (104, "Orcish Fighter", "exit:149", 1, 3),
    // Gustaberg and Pashhow: Quadav by Palborough and Beadeaux.
    (106, "Young Quadav", "exit:143", 2, 3),
    (109, "Copper Quadav", "exit:147", 2, 3),
    (109, "Veteran Quadav", "exit:147", 1, 3),
    // Sarutabaruta and Meriphataud: Yagudo by Giddeus and Oztroja.
    (115, "Yagudo Initiate", "exit:145", 2, 3),
    (119, "Yagudo Acolyte", "exit:151", 2, 3),
    (119, "Yagudo Mendicant", "exit:151", 1, 3),
    // The strongholds themselves: their beastmen hold the entry halls.
    (140, "Orcish Grunt", "entry", 2, 3),
    (143, "Copper Quadav", "entry", 2, 3),
    (145, "Yagudo Acolyte", "entry", 2, 3),
    (147, "Silver Quadav", "entry", 2, 3),
    (149, "Orcish Fighter", "entry", 2, 3),
    // Valkurm Dunes: Goblin Ambushers along the dunes.
    (103, "Goblin Ambusher", "entry", 1, 2),
];

/// One placed spawn.
#[derive(Clone, PartialEq)]
struct Placed {
    name: String,
    id: u32,
    source: u32,
    level: u8,
    feet: Vec3,
    radius: f32,
    height: f32,
    kind: &'static str,
    group: u16,
    /// Seconds.
    respawn: u32,
    window: Option<(u8, u8)>,
    lsb: Option<u32>,
    /// The table revision that added the row (a released row keeps its own).
    revision: u8,
    /// re764: the condition column ("-", "nm", "nm:<placeholder>[+<count>]:<chance>",
    /// "weather:<element>").
    condition: String,
}

/// re764: a row's condition as the table writes it.
fn condition_text(c: world_core::field_spawns::Condition) -> String {
    use world_core::field_spawns::Condition;
    match c {
        Condition::Always => "-".into(),
        Condition::Notorious => "nm".into(),
        Condition::Lottery {
            placeholder,
            count: 1,
            chance,
        } => format!("nm:0x{placeholder:08x}:{chance}"),
        // Revision 22: a script's lottery over consecutive placeholders.
        Condition::Lottery {
            placeholder,
            count,
            chance,
        } => format!("nm:0x{placeholder:08x}+{count}:{chance}"),
        Condition::NotoriousSky(sky) => lsb::sky_text(sky),
        Condition::Weather(e) => {
            format!("weather:{}", world_core::lsb_mobs::ELEMENTS[usize::from(e)])
        }
        Condition::Quest(q) => format!("quest:{q}"),
    }
}

impl Placed {
    /// A released table row, as the survey placed it.
    fn from_spawn(s: &world_core::field_spawns::Spawn) -> Self {
        use world_core::field_spawns::Kind;
        Self {
            name: s.name.clone(),
            id: s.id,
            source: s.source_row,
            level: s.level,
            feet: s.home,
            radius: s.radius,
            height: s.height,
            kind: match s.kind {
                Kind::Lsb => "lsb",
                Kind::LsbRegion => "lsb-region",
                Kind::Camp => "camp",
                Kind::Spread => "spread",
            },
            group: s.group,
            respawn: s.respawn,
            window: s.window,
            lsb: s.lsb,
            revision: s.revision,
            condition: condition_text(s.condition),
        }
    }
    fn actor(&self) -> world_core::area::Actor {
        world_core::area::Actor {
            id: self.id,
            source_row: self.source,
            name: self.name.clone(),
            home: self.feet,
            radius: self.radius,
            height: self.height,
            role: world_core::area::Role::Hostile,
        }
    }
}

const STEP: f32 = 5.;
const MAX_POINTS: usize = 40_000;
const MAX_ADDED: usize = 48;

fn body(family: &str) -> (f32, f32) {
    match family {
        "goobbue" => (0.9, 3.0),
        "morbol" => (0.8, 2.4),
        "orc" | "quadav" | "yagudo" | "goblin" | "skeleton" => (0.4, 1.9),
        "bomb" | "bird" | "ghost" => (0.5, 1.7),
        "crab" | "lizard" => (0.5, 1.3),
        "rabbit" | "mandragora" => (0.3, 1.0),
        // re756: the larger LandSandBoat families given rigs.
        "sheep" | "dhalmel" | "tiger" | "coeurl" | "raptor" | "manticore" | "hound" => (0.6, 1.8),
        "golem" | "gigas" => (0.9, 3.6),
        "dragon" | "wyvern" => (1.0, 3.0),
        // re767: the families given hostile rigs by re767.
        "shadow" => (0.4, 1.9),
        "elemental" | "gnole" | "peiste" => (0.6, 2.0),
        "treant" | "sandworm" => (1.0, 3.6),
        _ => (0.4, 1.5),
    }
}

fn bounded(path: &Path, bound: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("Open {}: {e}", path.display()))?
        .take(bound as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > bound {
        return Err("Input exceeds bound".into());
    }
    Ok(bytes)
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    fn range(&mut self, lo: u8, hi: u8) -> u8 {
        lo + (self.unit() * f32::from(hi - lo + 1)).min(f32::from(hi - lo)) as u8
    }
}

/// Lattice keys are (x, z) / STEP on one fixed grid (origin 0, 0); every
/// seed (the entry, the existing actors, the owned arrivals) floods into
/// the same map, so ground any of them reaches counts once.
fn flood(world: &CollisionWorld, seeds: &[Vec3]) -> HashMap<(i32, i32), Vec3> {
    let key = |p: Vec3| ((p.x / STEP).round() as i32, (p.z / STEP).round() as i32);
    let mut seen = HashMap::new();
    let mut queue = VecDeque::new();
    for start in seeds {
        let mut settle = Player::new(*start);
        for _ in 0..30 {
            settle.tick_with_rules(world, Vec2::ZERO, (0., 1.), 1. / 60., &[], Rules::ORIGINAL);
        }
        if settle.motion.airborne() || seen.contains_key(&key(settle.position)) {
            continue;
        }
        seen.insert(key(settle.position), settle.position);
        queue.push_back(settle.position);
    }
    let ticks = ((STEP * 1.5 / 5.) * 60.).ceil() as usize + 4;
    while let Some(p) = queue.pop_front() {
        if seen.len() >= MAX_POINTS {
            break;
        }
        let (i, j) = key(p);
        for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let k = (i + di, j + dj);
            if seen.contains_key(&k) {
                continue;
            }
            let target = Vec2::new(k.0 as f32 * STEP, k.1 as f32 * STEP);
            let mut walker = Player::new(p);
            for _ in 0..ticks {
                let d = target - walker.position.xz();
                if d.length() < 0.05 {
                    break;
                }
                let yaw = (-d.x).atan2(-d.y);
                let speed = (d.length() / (5. / 60.)).min(1.);
                walker.tick_with_rules(
                    world,
                    Vec2::new(0., 1.),
                    (yaw, speed),
                    1. / 60.,
                    &[],
                    Rules::ORIGINAL,
                );
            }
            if walker.position.xz().distance(target) <= STEP * 0.2 && !walker.motion.airborne() {
                seen.insert(k, walker.position);
                queue.push_back(walker.position);
            }
        }
    }
    seen
}

struct Row {
    name: String,
    bundle: PathBuf,
    area: PathBuf,
    /// The area's creature registry (catalog column 8), if any.
    creatures: Option<PathBuf>,
}

fn catalog(path: &Path) -> Result<Vec<Row>, String> {
    let text = String::from_utf8(bounded(path, 1 << 20)?).map_err(|e| e.to_string())?;
    let base = path.parent().unwrap_or(Path::new("."));
    Ok(text
        .lines()
        .skip(1)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            Row {
                name: f[0].to_owned(),
                bundle: base.join(f[1]),
                area: base.join(f[2]),
                creatures: f.get(7).filter(|c| **c != "-").map(|c| base.join(c)),
            }
        })
        .collect())
}

/// `relocate <catalog.areas> <mob-regions.tsv> <out.tsv>`: a new home for
/// every authored hostile (a plan row, not a field spawn) that is one of
/// LandSandBoat's spawns: its fixed point, or a point of its roam region on
/// the owned collision, clear of the entry, the zone lines and every other
/// actor. Writes `area-file-stem id x y z` rows (the floor exact) for the
/// plans; an actor with no standing spot keeps its place and is reported.
fn relocate(args: &[String]) -> Result<(), String> {
    let [catalog_path, regions, out_path] = args else {
        return Err(
            "field_spawn_survey relocate <catalog.areas> <mob-regions.tsv> <out.tsv> (FFXI_DATA_DIR)"
                .into(),
        );
    };
    let lsb_tables = world_core::lsb_mobs::tables()?;
    let regions = lsb::read_regions(Path::new(regions))?;
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let files = asset_cache::zone_lines::read_landscapes(&root, &world_core::landscapes::VERIFIED)?;
    let (pairs, _) = asset_cache::zone_lines::pair(&files)?;
    let mut out = String::new();
    let (mut moved, mut kept) = (0, 0);
    for row in catalog(Path::new(catalog_path))? {
        let full = asset_cache::area::read(&row.area)?;
        let base = world_core::field_spawns::base(&full)?;
        let ordinal = full.binding().area_ordinal;
        let camp: Vec<&world_core::area::Actor> = base
            .actors()
            .iter()
            .filter(|a| a.role == world_core::area::Role::Hostile)
            .filter(|a| lsb_tables.spawn(a.id).is_some_and(|l| l.zone == ordinal))
            .collect();
        if camp.is_empty() {
            continue;
        }
        let bundle = ExplorationBundle::read(&row.bundle)?;
        let world = CollisionWorld::new(
            bundle
                .terrain
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
        )
        .for_scene(bundle.zone);
        let entry = full
            .spawn()
            .or_else(|| full.actors().first().map(|a| a.home))
            .ok_or("Area without entry")?;
        let mut zone = lsb::Zone {
            ordinal,
            world: &world,
            entry,
            lines: pairs
                .iter()
                .filter(|p| p.source == bundle.zone)
                .map(|p| Vec3::from(p.trigger.centre_engine()))
                .collect(),
            taken: full
                .actors()
                .iter()
                .filter(|a| camp.iter().all(|c| c.id != a.id))
                .map(|a| a.home)
                .collect(),
            owned: Vec::new(),
            room: 0,
            kept: Vec::new(),
            rigs: BTreeSet::new(),
        };
        let mut rng = Rng(0x51ab_c0de_0c4a_3b17 ^ (u64::from(ordinal) << 32 | u64::from(ordinal)));
        let stem = row
            .area
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("area file name")?;
        for a in camp {
            let l = lsb_tables.spawn(a.id).expect("filtered");
            match lsb::relocated(l, &regions, &zone, a.radius, a.height, &mut rng) {
                Some(feet) => {
                    out += &format!(
                        "{stem}\t{:#010x}\t{}\t{}\t{}\n",
                        a.id, feet.x, feet.y, feet.z
                    );
                    zone.taken.push(feet);
                    moved += 1;
                }
                None => {
                    eprintln!("KEPT\t{stem}\t{:#010x}\tno standing spot", a.id);
                    zone.taken.push(a.home);
                    kept += 1;
                }
            }
        }
    }
    std::fs::File::create_new(out_path)
        .and_then(|mut f| f.write_all(out.as_bytes()))
        .map_err(|e| format!("{out_path}: {e}"))?;
    println!("relocated {moved}, kept in place {kept}");
    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("relocate") {
        return relocate(&args[1..]);
    }
    if !(4..=5).contains(&args.len()) {
        return Err(
            "field_spawn_survey <catalog.areas> <out.tsv> <mob-regions.tsv> <base field-spawns.tsv> [<out field-roam.tsv>] (FFXI_DATA_DIR)".into(),
        );
    }
    // re764: the roam discs of every LandSandBoat region row written.
    let mut roam_out = world_core::field_spawns::ROAM_SOURCE
        .lines()
        .take_while(|l| l.starts_with('#'))
        .map(|l| format!("{l}\n"))
        .collect::<String>();
    let base_table = world_core::field_spawns::parse(
        &String::from_utf8(bounded(Path::new(&args[3]), 8 << 20)?).map_err(|e| e.to_string())?,
    )?;
    let lsb_tables = world_core::lsb_mobs::tables()?;
    let regions = if lsb::REVISION_NMS && args[2] == "-" {
        lsb::Regions::new()
    } else {
        lsb::read_regions(Path::new(&args[2]))?
    };
    // re752: an owned rig by model id, for LandSandBoat names the rigs table
    // does not list (the first row of each model).
    let mut by_model: BTreeMap<u16, &asset_cache::monster_models::Row> = BTreeMap::new();
    let catalog_path = Path::new(&args[0]);
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let models = asset_cache::monster_models::table()?;
    let species: BTreeMap<&str, &asset_cache::monster_models::Row> = models
        .iter()
        .filter(|r| !r.name.starts_with("entity:"))
        .filter(|r| r.export.hostile())
        .map(|r| (r.name.as_str(), r))
        .collect();
    for r in species.values() {
        if let Some(m) = r.model {
            by_model.entry(m).or_insert(r);
        }
    }
    let mut lsb_stats: BTreeMap<&'static str, usize> = BTreeMap::new();
    // Every id any population of the package holds, and every enemy binding.
    let mut held: BTreeSet<u32> = BTreeSet::new();
    let dir = catalog_path.parent().unwrap_or(Path::new("."));
    for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_some_and(|e| e == "area") {
            if let Ok(area) = asset_cache::area::read(&path) {
                held.extend(area.actors().iter().map(|a| a.id));
            }
        }
    }
    let enemies = world_core::enemies::builtin()?;
    // Owned zone lines (engine frame) per scene, with their destination area.
    let files = asset_cache::zone_lines::read_landscapes(&root, &world_core::landscapes::VERIFIED)?;
    let (pairs, _) = asset_cache::zone_lines::pair(&files)?;
    let area_of: BTreeMap<u64, u16> = world_core::landscapes::VERIFIED
        .iter()
        .map(|l| (l.scene, l.area))
        .collect();
    let mut out = String::from(
        "FFXI_FIELD_SPAWNS 4\n\
# FFXI New Engine: field monster spawns (re749, re752, re756, re764). world_core::field_spawns.\n\
# Server data not in the client files (the server sends monster positions).\n\
# `lsb` and `lsb-region` rows are LandSandBoat's spawns (GPL-3.0-or-later data,\n\
# commit f07e73a8, content/lsb/mob-*.tsv and its roam regions; see\n\
# docs/research/provenance.md): positions (x, -y, z) or a point of the\n\
# spawn's roam region on the owned collision, level ranges, respawns and\n\
# hour windows, each matched by name to its zone's owned entity row and an\n\
# owned rig. `camp` and `spread` rows (zones LandSandBoat does not cover)\n\
# are ENGINE-AUTHORED (re749: owned entity tables, owned rigs, owned\n\
# collision, engine level ranges). Written by the asset-cache example\n\
# field_spawn_survey.\n\
# Columns (tab separated): zone id row name level x y z radius height kind\n\
#   group respawn window lsb revision condition\n\
#   group    camp/spread group; for lsb rows the LandSandBoat slot + 1 (0 none).\n\
#   respawn  seconds after a defeat.\n\
#   window   Vana'diel hours up (start-end, wrapping), - always.\n\
#   lsb      the LandSandBoat spawn id (- for camp/spread).\n\
#   revision the table revision that added the row (1 re749/re752, 2 re756,\n\
#            3 re764, 4 re767, 5 re772, 6 re778, 7 re797, 8 re800, 9 re802,\n\
#            10 re803, 11 re806, 12 re810, 13 re814, 14 re816, 15 re839,\n\
#            16 re860, 17 re904, re905, re911, then 18 to 31;\n\
#            a zone grows in revision order; released rows never change).\n\
#   condition (re764) - always; nm a notorious monster (its own respawn);\n\
#            nm:<placeholder>[+<count>]:<chance> a lottery NM (respawn = the slot's\n\
#            cooldown); weather:<element> up only in its element's weather;\n\
#            (re802) quest:<id> called up by Crystal War quest <id> only.\n",
    );
    let mut summary = Vec::new();
    for row in catalog(catalog_path)? {
        // A built package's population already holds its field spawns: the
        // survey grows the population without them (`field_spawns::base`).
        let area = world_core::field_spawns::base(&asset_cache::area::read(&row.area)?)?;
        let ordinal = area.binding().area_ordinal;
        let Some(&(_, zmin, zmax)) = ZONES.iter().find(|z| z.0 == ordinal) else {
            continue;
        };
        if lsb::REVISION_NMS
            && !lsb_tables
                .zone_spawns(ordinal)
                .any(|l| lsb_tables.scripted_nm(l).is_some())
        {
            continue;
        }
        // Each zone draws from its own sequence (a zone's rows do not depend
        // on the others).
        let mut rng = Rng(0x7e74_9a11_f1e1_d5aa ^ (u64::from(ordinal) << 32 | u64::from(ordinal)));
        let base_kept: Vec<&world_core::field_spawns::Spawn> =
            base_table.iter().filter(|s| s.zone == ordinal).collect();
        let slot = area.binding().entity_slot as usize;
        let entities = bounded(
            &tables
                .resolve(slot)
                .map(|r| formats::ftable::FileTables::path_for(&root, &r))
                .ok_or("Unresolved entity slot")?,
            formats::entity_names::MAX_BYTES,
        )?;
        let names = EntityNames::decode(&entities).map_err(|e| e.to_string())?;
        // re752: LandSandBoat's spawns where they cover the zone.
        {
            let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
            for r in names.rows() {
                *counts.entry(r.id).or_default() += 1;
            }
            let owned: Vec<lsb::Owned> = names
                .rows()
                .iter()
                .filter(|r| {
                    r.id > 3
                        && counts[&r.id] == 1
                        && r.row > 0
                        && r.row < 1024
                        && (r.id >> 12) & 0xfff == u32::from(ordinal)
                        && r.id & 0xff00_0000 == 0x0100_0000
                        && !held.contains(&r.id)
                        && (enemies.actor(r.id).is_err()
                            || world_core::field_spawns::spawn(r.id).is_some())
                })
                .filter_map(|r| {
                    Some(lsb::Owned {
                        id: r.id,
                        row: r.row as u32,
                        name: std::str::from_utf8(r.name_bytes).ok()?.to_owned(),
                    })
                })
                .collect();
            let bundle = ExplorationBundle::read(&row.bundle)?;
            let world = CollisionWorld::new(
                bundle
                    .terrain
                    .indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
            )
            .for_scene(bundle.zone);
            let entry = area
                .spawn()
                .or_else(|| area.actors().first().map(|a| a.home))
                .ok_or("Area without entry")?;
            let mut zone = lsb::Zone {
                ordinal,
                world: &world,
                entry,
                lines: pairs
                    .iter()
                    .filter(|p| p.source == bundle.zone)
                    .map(|p| Vec3::from(p.trigger.centre_engine()))
                    .collect(),
                taken: area
                    .actors()
                    .iter()
                    .map(|a| a.home)
                    .chain(base_kept.iter().map(|k| k.home))
                    .collect(),
                owned,
                room: world_core::area::MAX_ACTORS.saturating_sub(area.actors().len() + 16),
                kept: base_kept.clone(),
                rigs: row
                    .creatures
                    .as_deref()
                    .map(asset_cache::creature_registry::Registry::references)
                    .transpose()?
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(identity, _)| identity)
                    .collect(),
            };
            let mut stats = BTreeMap::new();
            let placed = lsb::place(
                lsb_tables, &regions, &mut zone, &species, &by_model, &mut rng, &mut stats,
            );
            let old: Vec<Placed> = base_kept.iter().map(|k| Placed::from_spawn(k)).collect();
            let n_old = old.len();
            let mut all = old.clone();
            all.extend(placed);
            let kept = validated(&area, bundle.zone, &world, all, ordinal);
            if kept.len() < n_old || kept[..n_old] != old[..] {
                return Err(format!(
                    "{ordinal}: a released field spawn no longer validates"
                ));
            }
            if !kept.is_empty() {
                let fixed = kept.iter().filter(|p| p.kind == "lsb").count();
                let mut roster: Vec<&str> = kept.iter().map(|p| p.name.as_str()).collect();
                roster.sort_unstable();
                roster.dedup();
                summary.push(format!(
                    "{ordinal}\t{}\tlsb {}\tfixed {fixed}\tregion {}\twindowed {}\t{stats:?}\troster {}",
                    row.name,
                    kept.len(),
                    kept.len() - fixed,
                    kept.iter().filter(|p| p.window.is_some()).count(),
                    roster.join(",")
                ));
                for (k, v) in stats {
                    *lsb_stats.entry(k).or_default() += v;
                }
                let new = kept[n_old..].to_vec();
                let mut leashes: Vec<(u32, f32, Vec2)> = kept
                    .iter()
                    .filter(|p| p.kind == "lsb-region")
                    .filter_map(|p| {
                        lsb::region_roam(lsb_tables, &regions, p.lsb?, p.feet)
                            .map(|(r, c)| (p.id, r, c))
                    })
                    .collect();
                leashes.sort_by_key(|(id, _, _)| *id);
                for (id, r, c) in leashes {
                    roam_out += &format!("{id:08x}\t{r:.1}\t{:.1}\t{:.1}\n", c.x, c.y);
                }
                write_rows(&mut out, ordinal, old, new);
                continue;
            }
            summary.push(format!("{ordinal}\t{}\tno lsb ({stats:?})", row.name));
            // Revision 20 adds by model, LandSandBoat's spawns only: a zone
            // it leaves empty gains no engine-authored rows either; nor
            // (revision 21) does a zone outside the revision's zones.
            if lsb::REVISION_NMS
                || !lsb::REVISION_MODELS.is_empty()
                || (!lsb::REVISION_ZONES.is_empty() && !lsb::REVISION_ZONES.contains(&ordinal))
            {
                continue;
            }
        }
        // Unique, unused rows of regular species.
        let mut by_name: BTreeMap<String, Vec<(u32, u32)>> = BTreeMap::new();
        let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
        for r in names.rows() {
            *counts.entry(r.id).or_default() += 1;
        }
        for r in names.rows() {
            let Ok(name) = std::str::from_utf8(r.name_bytes) else {
                continue;
            };
            if r.id <= 3
                || counts[&r.id] != 1
                || r.row == 0
                || r.row >= 1024
                || (r.id >> 12) & 0xfff != u32::from(ordinal)
                || r.id & 0xff00_0000 != 0x0100_0000
                || !species.contains_key(name)
            {
                continue;
            }
            by_name
                .entry(name.to_owned())
                .or_default()
                .push((r.id, r.row as u32));
        }
        let total: BTreeMap<String, usize> =
            by_name.iter().map(|(n, v)| (n.clone(), v.len())).collect();
        for list in by_name.values_mut() {
            // The table's own rows do not count (the survey reproduces them).
            list.retain(|(id, _)| {
                !held.contains(id)
                    && (enemies.actor(*id).is_err()
                        || world_core::field_spawns::spawn(*id).is_some())
            });
        }
        by_name.retain(|n, v| total[n] >= 3 && !v.is_empty());
        if by_name.is_empty() {
            summary.push(format!("{ordinal}\t{}\tno roster", row.name));
            continue;
        }
        let bundle = ExplorationBundle::read(&row.bundle)?;
        let world = CollisionWorld::new(
            bundle
                .terrain
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
        )
        .for_scene(bundle.zone);
        let entry = area
            .spawn()
            .or_else(|| area.actors().first().map(|a| a.home))
            .ok_or("Area without entry")?;
        let mut seeds = vec![entry];
        seeds.extend(area.actors().iter().map(|a| a.home));
        seeds.extend(
            pairs
                .iter()
                .filter(|p| p.destination == bundle.zone)
                .map(|p| Vec3::from(p.marker.centre_engine())),
        );
        let reached = flood(&world, &seeds);
        let lines: Vec<(u16, Vec3)> = pairs
            .iter()
            .filter(|p| p.source == bundle.zone)
            .map(|p| {
                (
                    area_of.get(&p.destination).copied().unwrap_or(0),
                    Vec3::from(p.trigger.centre_engine()),
                )
            })
            .collect();
        let neighbours = |k: (i32, i32)| {
            [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .filter(|(a, b)| reached.contains_key(&(k.0 + a, k.1 + b)))
                .count()
        };
        let mut taken: Vec<Vec3> = area.actors().iter().map(|a| a.home).collect();
        let clear = |p: Vec3, taken: &[Vec3], spacing: f32| {
            p.xz().distance(entry.xz()) >= 30.
                && lines.iter().all(|(_, l)| l.xz().distance(p.xz()) >= 25.)
                && taken.iter().all(|t| t.xz().distance(p.xz()) >= spacing)
        };
        let mut candidates: Vec<Vec3> = reached
            .iter()
            .filter(|(k, _)| neighbours(**k) == 4)
            .map(|(_, p)| *p)
            .collect();
        candidates.sort_by(|a, b| {
            (a.x, a.z)
                .partial_cmp(&(b.x, b.z))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let room = world_core::area::MAX_ACTORS.saturating_sub(area.actors().len() + 4);
        let cap = MAX_ADDED.min(room);
        let mut placed: Vec<Placed> = Vec::new();
        let mut group = 0u16;
        // Place one group of `members` of `name` around `centre`.
        let mut place_group = |name: &str,
                               centre: Vec3,
                               members: u8,
                               kind: &'static str,
                               by_name: &mut BTreeMap<String, Vec<(u32, u32)>>,
                               taken: &mut Vec<Vec3>,
                               placed: &mut Vec<Placed>,
                               rng: &mut Rng|
         -> usize {
            let row = species[name];
            let (radius, height) = body(&row.family);
            // The species band within the zone's range, else the band.
            let (lo, hi) = LEVELS
                .iter()
                .find(|l| l.0 == name)
                .map_or((zmin, zmax), |l| {
                    let (lo, hi) = (l.1.max(zmin), l.2.min(zmax));
                    if lo <= hi {
                        (lo, hi)
                    } else {
                        (l.1, l.2)
                    }
                });
            group += 1;
            let mut n = 0;
            for m in 0..members {
                if placed.len() >= cap {
                    break;
                }
                let Some(list) = by_name.get_mut(name) else {
                    break;
                };
                if list.is_empty() {
                    break;
                }
                let mut spot = None;
                for attempt in 0..24 {
                    let angle = rng.unit() * std::f32::consts::TAU;
                    let reach = if m == 0 && attempt == 0 {
                        0.
                    } else {
                        2.5 + rng.unit() * 3.
                    };
                    let xz = centre.xz() + Vec2::new(angle.sin(), angle.cos()) * reach;
                    let Some(g) = world
                        .ground(xz, centre.y + 1.5)
                        .filter(|g| (g.height - centre.y).abs() <= 1.5)
                    else {
                        continue;
                    };
                    let feet = Vec3::new(xz.x, g.height, xz.y);
                    if world_core::area_motion::stands(&world, radius, height, feet)
                        && taken
                            .iter()
                            .all(|t| t.xz().distance(feet.xz()) >= 2. * radius + 1.5)
                    {
                        spot = Some(feet);
                        break;
                    }
                }
                let Some(feet) = spot else {
                    continue;
                };
                let (id, source) = list.remove(0);
                let level = rng.range(lo, hi);
                taken.push(feet);
                placed.push(Placed {
                    name: name.to_owned(),
                    id,
                    source,
                    level,
                    feet,
                    radius,
                    height,
                    kind,
                    group,
                    respawn: world_core::field_spawns::RESPAWN_SECONDS,
                    window: None,
                    lsb: None,
                    revision: 1,
                    condition: "-".into(),
                });
                n += 1;
            }
            n
        };
        let mut camps = 0;
        for &(zone, name, anchor, groups, members) in CAMPS {
            if zone != ordinal || !by_name.contains_key(name) {
                continue;
            }
            let point = match anchor.strip_prefix("exit:") {
                Some(dest) => {
                    let dest: u16 = dest.parse().map_err(|_| "camp anchor")?;
                    match lines.iter().find(|(d, _)| *d == dest) {
                        Some((_, p)) => *p,
                        None => continue,
                    }
                }
                None => entry,
            };
            for _ in 0..groups {
                let centre = candidates
                    .iter()
                    .filter(|p| clear(**p, &taken, 12.))
                    .min_by(|a, b| {
                        a.xz()
                            .distance(point.xz())
                            .partial_cmp(&b.xz().distance(point.xz()))
                            .unwrap()
                    })
                    .copied();
                if let Some(centre) = centre {
                    if centre.xz().distance(point.xz()) <= 160. {
                        camps += place_group(
                            name,
                            centre,
                            members,
                            "camp",
                            &mut by_name,
                            &mut taken,
                            &mut placed,
                            &mut rng,
                        );
                    }
                }
            }
        }
        // Spread groups, farthest from everything placed so far.
        let groups_wanted =
            ((candidates.len() as f32 * STEP * STEP) / 6000.).clamp(2., 16.) as usize;
        let mut spread = 0;
        for _ in 0..groups_wanted {
            if placed.len() >= cap {
                break;
            }
            let Some(centre) = candidates
                .iter()
                .filter(|p| clear(**p, &taken, 15.))
                .max_by(|a, b| {
                    let d = |p: &Vec3| {
                        taken
                            .iter()
                            .map(|t| t.xz().distance(p.xz()))
                            .fold(f32::MAX, f32::min)
                    };
                    d(a).partial_cmp(&d(b)).unwrap()
                })
                .copied()
            else {
                break;
            };
            // Species weighted by owned rows and level fit.
            let weights: Vec<(String, f32)> = by_name
                .iter()
                .filter(|(_, v)| !v.is_empty())
                .map(|(n, _)| {
                    let fit = LEVELS.iter().find(|l| l.0 == n).map_or(1., |l| {
                        if l.2 < zmin || l.1 > zmax {
                            0.15
                        } else {
                            1.
                        }
                    });
                    (n.clone(), total[n] as f32 * fit)
                })
                .collect();
            let sum: f32 = weights.iter().map(|w| w.1).sum();
            if sum <= 0. {
                break;
            }
            let mut pick = rng.unit() * sum;
            let mut name = weights[0].0.clone();
            for (n, w) in &weights {
                if pick <= *w {
                    name = n.clone();
                    break;
                }
                pick -= w;
            }
            let members = match rng.unit() {
                u if u < 0.4 => 1,
                u if u < 0.8 => 2,
                _ => 3,
            };
            let n = place_group(
                &name,
                centre,
                members,
                "spread",
                &mut by_name,
                &mut taken,
                &mut placed,
                &mut rng,
            );
            if n == 0 {
                // Keep the spot from being chosen again.
                taken.push(centre);
            }
            spread += n;
        }
        let kept = validated(&area, bundle.zone, &world, placed, ordinal);
        let camp_n = kept.iter().filter(|p| p.kind == "camp").count();
        let spread_n = kept.len() - camp_n;
        let _ = (camps, spread);
        summary.push(format!(
            "{ordinal}\t{}\treached {}\tcamp {camp_n}\tspread {spread_n}\tlines {:?}\troster {}",
            row.name,
            reached.len(),
            lines.iter().map(|l| l.0).collect::<Vec<_>>(),
            by_name.keys().cloned().collect::<Vec<_>>().join(",")
        ));
        let (old, new): (Vec<Placed>, Vec<Placed>) = kept.into_iter().partition(|p| {
            base_table
                .iter()
                .any(|b| b.id == p.id && Placed::from_spawn(b) == *p)
        });
        write_rows(&mut out, ordinal, old, new);
    }
    std::fs::File::create(&args[1])
        .and_then(|mut f| f.write_all(out.as_bytes()))
        .map_err(|e| e.to_string())?;
    if let Some(path) = args.get(4) {
        std::fs::File::create(path)
            .and_then(|mut f| f.write_all(roam_out.as_bytes()))
            .map_err(|e| e.to_string())?;
    }
    for line in summary {
        println!("{line}");
    }
    println!("lsb {lsb_stats:?}");
    Ok(())
}

/// The placed rows that keep the grown population standing on this
/// collision (all, else single rows dropped until it does).
fn validated(
    area: &world_core::area::Definition,
    scene: u64,
    world: &CollisionWorld,
    placed: Vec<Placed>,
    ordinal: u16,
) -> Vec<Placed> {
    if placed.is_empty() {
        return placed;
    }
    let added: Vec<_> = placed.iter().map(Placed::actor).collect();
    let ok = area
        .extend_actors(added)
        .and_then(|g| g.validate_scene(scene, world));
    let Err(e) = ok else {
        return placed;
    };
    let mut kept: Vec<Placed> = Vec::new();
    for p in &placed {
        let mut trial: Vec<_> = kept
            .iter()
            .chain(std::iter::once(p))
            .map(Placed::actor)
            .collect();
        trial.sort_by_key(|a| a.id);
        if area
            .extend_actors(trial)
            .and_then(|g| g.validate_scene(scene, world))
            .is_ok()
        {
            kept.push(p.clone());
        }
    }
    eprintln!(
        "{ordinal}: dropped {} rows ({e})",
        placed.len() - kept.len()
    );
    kept
}

/// One zone's rows: the released ones (each its own revision) then the new
/// ones (the current revision), each in revision then id order.
fn write_rows(out: &mut String, ordinal: u16, mut old: Vec<Placed>, mut new: Vec<Placed>) {
    old.sort_by_key(|p| (p.revision, p.id));
    new.sort_by_key(|p| p.id);
    let rows = old.into_iter().map(|p| {
        let r = p.revision;
        (p, r)
    });
    let rows = rows.chain(
        new.into_iter()
            .map(|p| (p, world_core::field_spawns::REVISION)),
    );
    for (p, revision) in rows {
        *out += &format!(
            "{ordinal}\t0x{:08x}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{revision}\t{}\n",
            p.id,
            p.source,
            p.name,
            p.level,
            p.feet.x,
            p.feet.y,
            p.feet.z,
            p.radius,
            p.height,
            p.kind,
            p.group,
            p.respawn,
            p.window
                .map_or("-".to_string(), |(a, b)| format!("{a}-{b}")),
            p.lsb.map_or("-".to_string(), |v| format!("0x{v:08x}")),
            p.condition,
        );
    }
}
