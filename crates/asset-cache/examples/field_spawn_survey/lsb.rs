//! re752: place a zone's LandSandBoat spawns (`world_core::lsb_mobs`) on
//! its owned collision.
//!
//! * Identity: each LandSandBoat spawn is matched to its zone's owned
//!   entity row by name, as re750 matched `npc_list`: the owned row at the
//!   spawn's id when it carries the spawn's name (the group's display name,
//!   else the leading words of its template), else the nearest owned row of
//!   that name not already matched (within 8 indices, or the zone's only
//!   row of that name).
//! * Species: the owned rig of the name (`monster_models`), else the owned
//!   rig whose model is the spawn's pool model (LandSandBoat's look model
//!   is the client's model id: rabbits 268, bats 260, worms 424 agree).
//! * Order: spawns are taken one site at a time (a roam region, or one
//!   fixed point), round robin over the sites in id order, a slot's
//!   members together, until the zone's bound.
//! * Place: a fixed point (or a route's first waypoint) at (x, -y, z) on
//!   the owned floor within 1.5 m (and 2.5 m in height); a region spawn
//!   at the best of eight floor points sampled inside its region (outer
//!   ring minus holes, floor within 6 m of the nearest corner's height),
//!   the one farthest from every body placed. Every point stands by the
//!   motion rules and keeps clear of other bodies, the entry (10 m) and the
//!   zone lines (8 m).
//! * Revisions (re756): the released table's rows (`kept`, revision one)
//!   stay exactly; their LandSandBoat spawns and owned rows are taken,
//!   their bodies are obstacles, and the zone gains new spawns (revision 2:
//!   the species re756 gave owned rigs, and spawns the old 64 bound left
//!   out) up to [`MAX_ADDED`] in all, within the area's actor room, and
//!   within the 32 rigs an area registry holds.
//! * Conditional spawns (re764, revision 3): LandSandBoat's notorious
//!   monsters and weather elementals are matched and drawn the same way
//!   but placed after the ordinary fill (which they never change), one at a
//!   time in id order (lottery NMs, then timed NMs, then weather
//!   elementals), up to the area's actor room (beyond the ordinary
//!   [`MAX_ADDED`]). A lottery NM needs its placeholder (an ordinary member
//!   of its slot) placed; its respawn is the slot's cooldown. Each carries
//!   its condition (`world_core::field_spawns::Condition`).
use super::{body, Placed, Rng};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::{BTreeMap, BTreeSet};
use world_core::collision::CollisionWorld;
use world_core::lsb_mobs::{self, Place, SpawnPoint, Tables};

/// re802: the scripted monsters a Crystal War quest calls up, by
/// LandSandBoat spawn id, with the quest's id (`world_core::crystal_war`):
/// The Tigress Strikes' War Lynx (Fort Karugo-Narugo [S],
/// `TIGRESS_STRIKES_WAR_LYNX`).
pub const QUEST_SPAWNS: &[(u32, u8)] = &[(17_170_645, 18)];

/// re764: the condition of a LandSandBoat spawn the survey treats apart
/// from the ordinary fill: 0 lottery NM, 1 timed NM, 2 weather elemental,
/// (re802) 3 a quest's scripted monster.
fn conditional(t: &Tables, l: &SpawnPoint) -> Option<u8> {
    if t.spawn_type(l) & lsb_mobs::SCRIPTED != 0 {
        QUEST_SPAWNS.iter().any(|(id, _)| *id == l.id).then_some(3)
    } else if t.notorious(l) {
        Some(if t.lottery(l).is_some() { 0 } else { 1 })
    } else if t.weather_element(l).is_some() {
        Some(2)
    } else {
        None
    }
}

/// re764: where a region spawn standing at `home` roams inside its region:
/// a disc (centre offset from home, radius) that stays within the engine's
/// roaming leash of home and lies inside the region the home stands in
/// (the first of the spawn's regions when none holds it), holes excluded.
/// Candidate centres are home and points 2, 4 and 6 m from it on eight
/// bearings, each inside the region; a disc counts when three quarters of
/// its test points (16 bearings at its radius and at half of it) are
/// inside. The largest disc wins (radius in half-metre steps, at least
/// 2 m; ties keep the centre nearer home). `None` for spawns that are not
/// region spawns or name no known region.
pub fn region_roam(t: &Tables, regions: &Regions, lsb: u32, home: Vec3) -> Option<(f32, Vec2)> {
    let l = t.spawn(lsb)?;
    let Place::Region(names) = &l.place else {
        return None;
    };
    let all: Vec<&Vec<Vec<Vec3>>> = names
        .iter()
        .filter_map(|n| regions.get(&(l.zone, n.clone())))
        .collect();
    let within = |rings: &Vec<Vec<Vec3>>, p: Vec2| {
        inside(&rings[0], p) && !rings[1..].iter().any(|h| inside(h, p))
    };
    let rings = all.iter().find(|r| within(r, home.xz())).or(all.first())?;
    let max = world_core::area_motion::ROAM_LEASH;
    let fits = |c: Vec2, r: f32| {
        let mut hits = 0;
        for k in 0..16 {
            let a = k as f32 * std::f32::consts::TAU / 16.;
            let d = Vec2::new(a.cos(), a.sin());
            hits += usize::from(within(rings, c + d * r));
            hits += usize::from(within(rings, c + d * (r / 2.)));
        }
        hits * 4 >= 32 * 3
    };
    let mut best: (f32, Vec2) = (2., Vec2::ZERO);
    let mut offsets = vec![Vec2::ZERO];
    for d in [2f32, 4., 6.] {
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            offsets.push(Vec2::new(a.cos(), a.sin()) * d);
        }
    }
    for offset in offsets {
        let c = home.xz() + offset;
        if !within(rings, c) {
            continue;
        }
        let mut r = max - offset.length();
        while r > best.0 + 0.25 {
            if fits(c, r) {
                best = (r, offset);
                break;
            }
            r -= 0.5;
        }
    }
    Some(best)
}

/// The most ordinary spawns a zone gains from LandSandBoat (re752: 64;
/// re756: 96; re772: 288, bounded by the area's actor room under the
/// 384-actor bound, `world_core::area::MAX_ACTORS`). Revision 28: 448, under
/// the 512-actor bound (64 short of it, as 288 was 96 short of 384: the
/// area's own actors, its conditional spawns and the room the authority
/// keeps for called monsters); only the revision's zones gain rows, so no
/// earlier zone's released rows change.
pub const MAX_ADDED: usize = 448;

/// re778: when not empty, the models whose spawns the current revision
/// adds, and only theirs (revision 6: the gnat 2012, rigged by the
/// death-overlay export). Their ordinary spawns are placed beyond
/// [`MAX_ADDED`], within the area's actor room (Meriphataud Mountains [S]
/// already holds 287 rows); every other spawn waits as before, so the
/// revision adds no other rows. Empty: the ordinary survey. Revision 20
/// added the assembled looks (`asset_cache::monster_models`, export
/// `assembled-<rule>`): the Mamool Ja, Lamiae, Merrows, Trolls and Qutrubs
/// of Aht Urhgan and the Ghrah, whose spawns earlier revisions left out
/// for want of a rig (1619 and 1712 still do not convert). Revision 21 adds
/// by zone ([`REVISION_ZONES`]), so this is empty.
pub const REVISION_MODELS: &[u16] = &[];

/// re797: when not empty, the zones the current revision adds spawns to,
/// and only theirs (revision 7: the three [S] areas Batallia Downs [S],
/// Rolanberry Fields [S] and Sauromugue Champaign [S], new in the catalog);
/// every other zone keeps its released rows and gains none. re800:
/// revision 8, East Ronfaure [S], North Gustaberg [S] and West
/// Sarutabaruta [S]. re802: revision 9, Fort Karugo-Narugo [S] and
/// Crawlers' Nest [S]. re803: revision 10, Abyssea - Konschtat, Abyssea -
/// Tahrongi and Abyssea - La Theine. re806: revision 11, Vunkerl Inlet [S],
/// Grauberg [S], Garlaige Citadel [S] and The Eldieme Necropolis [S].
/// re810: revision 12, Abyssea - Attohwa, Misareaux, Vunkerl, Altepa,
/// Uleguerand and Grauberg. re814: revision 13, La Vaule [S]. re816:
/// revision 14, Yahse Hunting Grounds and Ceizak Battlegrounds. re839:
/// revision 15, Rala Waterways, Yorcia Weald and Cirdas Caverns (the three
/// WotG instances hold no LandSandBoat spawn with a position). re860:
/// revision 16, Beaucedine Glacier [S] (in the catalog since re855,
/// without monsters) and Xarcabard [S]. re905: revision 17, Castle Zvahl
/// Baileys [S] (new) and the species of Beaucedine Glacier [S] and
/// Xarcabard [S] re860 left without a rig (their released rows kept); and
/// re904's Foret de Hennetiel and Sih Gates (in the catalog since re871,
/// without monsters; Rala Waterways [U] holds no LandSandBoat spawn with a
/// position). One revision for both tasks (one package). re911: the same
/// unreleased revision 17 also adds Castle Zvahl Keep [S], Kamihr Drifts
/// and Woh Gates (new areas).
/// Revision 18 was the Promathia and Aht Urhgan fields and dungeons, The
/// Sanctuary of Zi'Tah, Behemoth's Dominion, Ru'Aun Gardens, the Den of
/// Rancor, Castle Zvahl and Beadeaux [S]; revision 19 the original and
/// Zilart dungeons new in the catalog. Revision 20 added by model
/// ([`REVISION_MODELS`]) in every zone. Revision 21: the Sky, Ve'Lugannon
/// Palace and The Shrine of Ru'Avitau (new in the catalog; Ru'Aun Gardens
/// has held its LandSandBoat spawns since revision 18). Revision 23: the
/// Sea, Al'Taieu, the Grand Palace of Hu'Xzoi and The Garden of Ru'Hmet
/// (their species matched by `lsb_mobs::OWNED_NAMES`; the palace's and the
/// garden's Ghrah have been placed since revision 20). Revision 24: the
/// ten original Dynamis areas (new in the catalog). Revision 25: the Sea
/// and the Sky's two palaces again, for the species whose looks now
/// convert (`asset_cache::creature::Fit`: the Sea's Phuabo, Hpemde, Euvhi,
/// Zdei and Yovra, Ve'Lugannon Palace's Detectors, The Shrine of
/// Ru'Avitau's Defenders and Mother Globe), every earlier row kept.
/// Revision 26: Abyssea - Konschtat, Tahrongi, La Theine, Attohwa, Altepa
/// and Grauberg again, for the species whose looks convert now (the
/// monsters whose drops call the ???' notorious monsters,
/// `world_core::abyssea_nms`), every earlier row kept. Revision 27: the
/// level-99 areas Escha - Zi'Tah, Escha - Ru'Aun and Reisenjima (new in the
/// catalog; `world_core::level99_areas`). Revision 28: Al'Taieu, The Garden
/// of Ru'Hmet and The Shrine of Ru'Avitau again, for the spawns the bound of
/// 288 ordinary spawns left out (the bound is 448 now, under the 512-actor
/// area bound), every earlier row kept.
/// Empty with [`REVISION_NMS`].
pub const REVISION_ZONES: &[u16] = &[];

/// Revisions 29 and 30 add only the notorious monsters LandSandBoat's scripts bring
/// up (`world_core::lsb_mobs::ScriptedNm`), each at the first of its points
/// with room on the owned floor ([`place_scripted`]). They need no roam
/// regions, so the region extract may be `-`.
pub const REVISION_NMS: bool = true;

/// The most rigs one area creature registry holds
/// (`creature_registry`, the bake's bound; re772: 64, was 32).
pub const MAX_RIGS: usize = asset_cache::creature_registry::MAX_MODELS;

/// Rings (outer first) of each zone's roam regions, engine frame.
pub type Regions = BTreeMap<(u16, String), Vec<Vec<Vec3>>>;

pub fn read_regions(path: &std::path::Path) -> Result<Regions, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut out: Regions = BTreeMap::new();
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 4 {
            return Err("Region row needs 4 columns".into());
        }
        let zone: u16 = f[0].parse().map_err(|_| "region zone")?;
        let ring: usize = f[2].parse().map_err(|_| "region ring")?;
        let corners = f[3]
            .split(';')
            .map(|c| {
                let v: Vec<f32> = c.split(',').filter_map(|x| x.parse().ok()).collect();
                if v.len() == 3 {
                    Ok(lsb_mobs::engine_point([v[0], v[1], v[2]]))
                } else {
                    Err("region corner".to_string())
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        let rings = out.entry((zone, f[1].to_owned())).or_default();
        if rings.len() != ring {
            return Err("region rings out of order".into());
        }
        rings.push(corners);
    }
    Ok(out)
}

fn inside(ring: &[Vec3], p: Vec2) -> bool {
    let mut c = false;
    let n = ring.len();
    for i in 0..n {
        let (a, b) = (ring[i].xz(), ring[(i + n - 1) % n].xz());
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            c = !c;
        }
    }
    c
}

/// One owned entity row: id, source row, name.
pub struct Owned {
    pub id: u32,
    pub row: u32,
    pub name: String,
}

pub struct Zone<'a> {
    pub ordinal: u16,
    pub world: &'a CollisionWorld,
    pub entry: Vec3,
    pub lines: Vec<Vec3>,
    pub taken: Vec<Vec3>,
    /// The zone's usable owned rows (unique ids, rows 1..1024, not held).
    pub owned: Vec<Owned>,
    pub room: usize,
    /// re756: the released table's rows of this zone, kept exactly.
    pub kept: Vec<&'a world_core::field_spawns::Spawn>,
    /// re756: the rig fingerprints the area's registry already holds.
    pub rigs: BTreeSet<u64>,
}

/// A matched spawn: the LandSandBoat row, its owned id and row, name, rig.
struct Matched<'t> {
    lsb: &'t SpawnPoint,
    id: u32,
    row: u32,
    name: String,
    family: String,
}

/// The owned rig row for a matched name or pool model.
fn rig<'m>(
    species: &BTreeMap<&str, &'m asset_cache::monster_models::Row>,
    by_model: &BTreeMap<u16, &'m asset_cache::monster_models::Row>,
    name: &str,
    model: Option<u16>,
) -> Option<&'m asset_cache::monster_models::Row> {
    species
        .get(name)
        .copied()
        .or_else(|| model.and_then(|m| by_model.get(&m).copied()))
}

/// re767: one stderr line per spawn left out for want of a hostile rig, so
/// the survey's "no rig" counts can be split by model.
fn no_rig(l: &SpawnPoint, class: &str, model: Option<u16>, name: &str) {
    eprintln!(
        "NORIG\t{}\t{class}\t{}\t{name}\t{}",
        l.zone,
        model.map_or("-".into(), |m| m.to_string()),
        l.id
    );
}

#[allow(clippy::too_many_arguments)]
pub fn place(
    t: &Tables,
    regions: &Regions,
    z: &mut Zone,
    species: &BTreeMap<&str, &asset_cache::monster_models::Row>,
    by_model: &BTreeMap<u16, &asset_cache::monster_models::Row>,
    rng: &mut Rng,
    stats: &mut BTreeMap<&'static str, usize>,
) -> Vec<Placed> {
    if REVISION_NMS {
        return place_scripted(t, z, species, by_model, rng, stats);
    }
    if !REVISION_ZONES.is_empty() && !REVISION_ZONES.contains(&z.ordinal) {
        *stats.entry("not this revision").or_default() += 1;
        return Vec::new();
    }
    // Identity by name.
    let mut by_name: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, o) in z.owned.iter().enumerate() {
        by_name.entry(o.name.as_str()).or_default().push(i);
    }
    let rows: Vec<&SpawnPoint> = t.zone_spawns(z.ordinal).collect();
    let exact: BTreeSet<u32> = rows
        .iter()
        .filter(|l| {
            z.owned
                .iter()
                .any(|o| o.id == l.id && names(t, l).contains(&o.name))
        })
        .map(|l| l.id)
        .collect();
    let mut used: BTreeSet<u32> = exact.clone();
    used.extend(z.kept.iter().map(|k| k.id));
    // re764: placeholders already holding a lottery NM.
    let mut placeholders: BTreeSet<u32> = z
        .kept
        .iter()
        .filter_map(|k| world_core::field_spawns::lottery(k.id).map(|(ph, _)| ph))
        .collect();
    let kept_lsb: BTreeSet<u32> = z.kept.iter().filter_map(|k| k.lsb).collect();
    // The rigs of the kept rows count against the registry bound.
    let mut rigs = z.rigs.clone();
    for k in &z.kept {
        let model = k
            .lsb
            .and_then(|id| t.spawn(id))
            .and_then(|l| t.pool(l))
            .map(|p| p.model);
        if let Some(r) = rig(species, by_model, &k.name, model) {
            rigs.insert(r.identity);
        }
    }
    let mut matched: Vec<Matched> = Vec::new();
    let mut later: Vec<&SpawnPoint> = Vec::new();
    for l in rows {
        if kept_lsb.contains(&l.id) {
            continue;
        }
        if conditional(t, l).is_some() {
            later.push(l);
            continue;
        }
        let candidates = names(t, l);
        let found = if exact.contains(&l.id) {
            // A kept row already holds this owned id (re756).
            z.owned
                .iter()
                .find(|o| o.id == l.id && !z.kept.iter().any(|k| k.id == o.id))
        } else {
            candidates.iter().find_map(|n| {
                let list = by_name.get(n.as_str())?;
                let free: Vec<&Owned> = list
                    .iter()
                    .map(|i| &z.owned[*i])
                    .filter(|o| !used.contains(&o.id))
                    .collect();
                let best = free
                    .iter()
                    .min_by_key(|o| (i64::from(o.id) - i64::from(l.id)).abs())?;
                let d = (i64::from(best.id) - i64::from(l.id)).abs();
                let ties = free
                    .iter()
                    .filter(|o| (i64::from(o.id) - i64::from(l.id)).abs() == d)
                    .count();
                (ties == 1 && (d <= 8 || list.len() == 1)).then_some(*best)
            })
        };
        let Some(o) = found else {
            *stats.entry("no owned row").or_default() += 1;
            continue;
        };
        let model = t.pool(l).map(|p| p.model);
        let Some(r) = rig(species, by_model, &o.name, model) else {
            *stats.entry("no rig").or_default() += 1;
            no_rig(l, "ordinary", model, &o.name);
            continue;
        };
        if !REVISION_MODELS.is_empty() && !model.is_some_and(|m| REVISION_MODELS.contains(&m)) {
            *stats.entry("not this revision").or_default() += 1;
            continue;
        }
        if !rigs.contains(&r.identity) {
            if rigs.len() >= MAX_RIGS {
                *stats.entry("rig bound").or_default() += 1;
                continue;
            }
            rigs.insert(r.identity);
        }
        if !exact.contains(&l.id) {
            *stats.entry("moved id").or_default() += 1;
        }
        used.insert(o.id);
        matched.push(Matched {
            lsb: l,
            id: o.id,
            row: o.row,
            name: o.name.clone(),
            family: r.family.clone(),
        });
    }
    // Sites (a region or one fixed point) and their units (a slot's members).
    let site = |l: &SpawnPoint| match &l.place {
        Place::Region(r) => format!("region:{}", r[0]),
        _ => format!("at:{:08x}", l.id),
    };
    let mut sites: Vec<(String, Vec<Vec<usize>>)> = Vec::new();
    let mut unit_of_slot: BTreeMap<u16, (usize, usize)> = BTreeMap::new();
    for (i, m) in matched.iter().enumerate() {
        if let Some(&(s, u)) = m.lsb.slot.and_then(|slot| unit_of_slot.get(&slot)) {
            sites[s].1[u].push(i);
            continue;
        }
        let key = site(m.lsb);
        let s = match sites.iter().position(|(k, _)| *k == key) {
            Some(s) => s,
            None => {
                sites.push((key, Vec::new()));
                sites.len() - 1
            }
        };
        sites[s].1.push(vec![i]);
        if let Some(slot) = m.lsb.slot {
            unit_of_slot.insert(slot, (s, sites[s].1.len() - 1));
        }
    }
    let cap = if REVISION_MODELS.is_empty() {
        MAX_ADDED.min(z.room)
    } else {
        z.room
    }
    .saturating_sub(z.kept.len());
    let mut order: Vec<&Vec<usize>> = Vec::new();
    let mut taken_count = 0;
    'fill: for pass in 0.. {
        let mut any = false;
        for (_, units) in &sites {
            if let Some(unit) = units.get(pass) {
                any = true;
                if taken_count + unit.len() > cap {
                    break 'fill;
                }
                taken_count += unit.len();
                order.push(unit);
            }
        }
        if !any {
            break;
        }
    }
    // Place.
    let mut placed: Vec<Placed> = Vec::new();
    for unit in order {
        let mut unit_placed: Vec<Placed> = Vec::new();
        for &i in unit {
            let m = &matched[i];
            let (radius, height) = body(&m.family);
            let Some(feet) = spot(m.lsb, regions, z, radius, height, rng) else {
                *stats.entry("no floor").or_default() += 1;
                continue;
            };
            let (lo, hi) = m.lsb.levels;
            let (lo, hi) = (lo.clamp(1, 75), hi.clamp(1, 75).max(lo.clamp(1, 75)));
            z.taken.push(feet);
            unit_placed.push(Placed {
                name: m.name.clone(),
                id: m.id,
                source: m.row,
                level: rng.range(lo, hi),
                feet,
                radius,
                height,
                kind: if matches!(m.lsb.place, Place::Region(_)) {
                    "lsb-region"
                } else {
                    "lsb"
                },
                group: m.lsb.slot.map_or(0, |s| s + 1),
                respawn: world_core::field_spawns::lsb_respawn(t.respawn(m.lsb)),
                window: t.window(m.lsb),
                lsb: Some(m.lsb.id),
                revision: world_core::field_spawns::REVISION,
                condition: "-".into(),
            });
        }
        // A slot member without a window is up in the other hours of a
        // placed windowed partner.
        let partner = unit_placed.iter().find_map(|p| p.window);
        for p in &mut unit_placed {
            if p.window.is_none() {
                p.window = partner.map(|(a, b)| (b, a));
            }
        }
        placed.extend(unit_placed);
    }
    // re764: the conditional spawns, after the ordinary fill.
    later.sort_by_key(|l| (conditional(t, l), l.id));
    let mut room = z.room.saturating_sub(z.kept.len() + placed.len());
    let kept_ids: BTreeSet<u32> = z.kept.iter().map(|k| k.id).collect();
    for l in later {
        let class = conditional(t, l).unwrap_or(2);
        let tag = |what: &'static str| -> &'static str {
            match (class, what) {
                (3, "placed") => "quest: placed",
                (3, _) => "quest: not placed",
                (2, "no owned row") => "weather: no owned row",
                (2, "no rig") => "weather: no rig",
                (2, "rig bound") => "weather: rig bound",
                (2, "no room") => "weather: no room",
                (2, "no floor") => "weather: no floor",
                (2, _) => "weather: placed",
                (_, "no owned row") => "nm: no owned row",
                (_, "no rig") => "nm: no rig",
                (_, "rig bound") => "nm: rig bound",
                (_, "no room") => "nm: no room",
                (_, "no floor") => "nm: no floor",
                (_, "no placeholder") => "nm: no placeholder",
                (_, "placeholder added") => "nm: placeholder added",
                (_, _) => "nm: placed",
            }
        };
        let taken: BTreeSet<u32> = placed
            .iter()
            .map(|p| p.id)
            .chain(kept_ids.iter().copied())
            .collect();
        let Some(o) = find_owned(t, z, &by_name, &exact, &used, &taken, l) else {
            *stats.entry(tag("no owned row")).or_default() += 1;
            continue;
        };
        let model = t.pool(l).map(|p| p.model);
        let Some(r) = rig(species, by_model, &o.name, model) else {
            *stats.entry(tag("no rig")).or_default() += 1;
            no_rig(l, tag("no rig"), model, &o.name);
            continue;
        };
        if !REVISION_MODELS.is_empty() && !model.is_some_and(|m| REVISION_MODELS.contains(&m)) {
            *stats.entry("not this revision").or_default() += 1;
            continue;
        }
        if room == 0 {
            *stats.entry(tag("no room")).or_default() += 1;
            continue;
        }
        if !rigs.contains(&r.identity) && rigs.len() >= MAX_RIGS {
            *stats.entry(tag("rig bound")).or_default() += 1;
            continue;
        }
        // A lottery NM's placeholder: an ordinary member of its slot, placed
        // (released, or placed now); else one placed for it now.
        let lottery = t.lottery(l);
        let mut placeholder_row: Option<Placed> = None;
        let placeholder = match (lottery, l.slot) {
            (Some(_), Some(slot)) => {
                let member = |p: &SpawnPoint| {
                    p.zone == l.zone && p.slot == Some(slot) && conditional(t, p).is_none()
                };
                let partner = |lsb: Option<u32>| lsb.and_then(|id| t.spawn(id)).is_some_and(member);
                let found = z
                    .kept
                    .iter()
                    .filter(|k| partner(k.lsb) && world_core::field_spawns::lottery(k.id).is_none())
                    .map(|k| k.id)
                    .chain(
                        placed
                            .iter()
                            .filter(|p| p.condition == "-" && partner(p.lsb))
                            .map(|p| p.id),
                    )
                    .filter(|ph| !placeholders.contains(ph))
                    .min();
                match found {
                    Some(ph) => Some(ph),
                    None => {
                        // Place an unplaced ordinary member of the slot too.
                        let placed_lsb: BTreeSet<u32> = placed
                            .iter()
                            .filter_map(|p| p.lsb)
                            .chain(kept_lsb.iter().copied())
                            .collect();
                        let candidate = t
                            .zone_spawns(z.ordinal)
                            .filter(|p| member(p) && !placed_lsb.contains(&p.id))
                            .find_map(|p| {
                                let po = find_owned(t, z, &by_name, &exact, &used, &taken, p)?;
                                (po.id != o.id).then_some(())?;
                                let pr =
                                    rig(species, by_model, &po.name, t.pool(p).map(|x| x.model))?;
                                Some((p, po, pr))
                            });
                        let Some((p, po, pr)) = candidate else {
                            *stats.entry(tag("no placeholder")).or_default() += 1;
                            continue;
                        };
                        let new_rigs = [r.identity, pr.identity]
                            .into_iter()
                            .filter(|i| !rigs.contains(i))
                            .collect::<BTreeSet<_>>()
                            .len();
                        if room < 2 || rigs.len() + new_rigs > MAX_RIGS {
                            *stats.entry(tag("no room")).or_default() += 1;
                            continue;
                        }
                        let (radius, height) = body(&pr.family);
                        let Some(feet) = spot(p, regions, z, radius, height, rng) else {
                            *stats.entry(tag("no placeholder")).or_default() += 1;
                            continue;
                        };
                        let (lo, hi) = p.levels;
                        let (lo, hi) = (lo.clamp(1, 75), hi.clamp(1, 75).max(lo.clamp(1, 75)));
                        z.taken.push(feet);
                        placeholder_row = Some(Placed {
                            name: po.name.clone(),
                            id: po.id,
                            source: po.row,
                            level: rng.range(lo, hi),
                            feet,
                            radius,
                            height,
                            kind: if matches!(p.place, Place::Region(_)) {
                                "lsb-region"
                            } else {
                                "lsb"
                            },
                            group: p.slot.map_or(0, |s| s + 1),
                            respawn: world_core::field_spawns::lsb_respawn(t.respawn(p)),
                            window: t.window(p),
                            lsb: Some(p.id),
                            revision: world_core::field_spawns::REVISION,
                            condition: "-".into(),
                        });
                        Some(po.id)
                    }
                }
            }
            (Some(_), None) => {
                *stats.entry(tag("no placeholder")).or_default() += 1;
                continue;
            }
            _ => None,
        };
        let (radius, height) = body(&r.family);
        let Some(feet) = spot(l, regions, z, radius, height, rng) else {
            if let Some(p) = placeholder_row {
                // The placeholder alone is not wanted: free its spot again.
                z.taken.retain(|f| *f != p.feet);
            }
            *stats.entry(tag("no floor")).or_default() += 1;
            continue;
        };
        if let Some(p) = placeholder_row {
            if let Some(pr) = t
                .spawn(p.lsb.unwrap_or(0))
                .and_then(|x| rig(species, by_model, &p.name, t.pool(x).map(|m| m.model)))
            {
                rigs.insert(pr.identity);
            }
            used.insert(p.id);
            room -= 1;
            *stats.entry(tag("placeholder added")).or_default() += 1;
            placed.push(p);
        }
        rigs.insert(r.identity);
        used.insert(o.id);
        z.taken.push(feet);
        room -= 1;
        *stats.entry(tag("placed")).or_default() += 1;
        let (lo, hi) = l.levels;
        let (lo, hi) = (lo.clamp(1, 75), hi.clamp(1, 75).max(lo.clamp(1, 75)));
        let condition = match (lottery, placeholder) {
            (Some(lot), Some(ph)) => {
                placeholders.insert(ph);
                format!("nm:0x{ph:08x}:{}", lot.chance)
            }
            _ if class == 1 => "nm".to_string(),
            _ if class == 3 => format!(
                "quest:{}",
                QUEST_SPAWNS
                    .iter()
                    .find(|(id, _)| *id == l.id)
                    .map_or(0, |(_, q)| *q)
            ),
            _ => format!(
                "weather:{}",
                lsb_mobs::ELEMENTS[usize::from(t.weather_element(l).unwrap_or(0))]
            ),
        };
        let respawn = match lottery {
            Some(lot) => {
                world_core::field_spawns::nm_respawn(lot.cooldown.unwrap_or_else(|| t.respawn(l)))
            }
            None if class == 1 => world_core::field_spawns::nm_respawn(t.respawn(l)),
            None => world_core::field_spawns::lsb_respawn(t.respawn(l)),
        };
        placed.push(Placed {
            name: o.name.clone(),
            id: o.id,
            source: o.row,
            level: rng.range(lo, hi),
            feet,
            radius,
            height,
            kind: if matches!(l.place, Place::Region(_)) {
                "lsb-region"
            } else {
                "lsb"
            },
            group: l.slot.map_or(0, |s| s + 1),
            respawn,
            window: t.window(l),
            lsb: Some(l.id),
            revision: world_core::field_spawns::REVISION,
            condition,
        });
    }
    placed
}

/// How far off its point revision 30 may place a notorious monster.
const WIDE: usize = 12;

/// The nearest floor to `at` that bears the body, within [`WIDE`] metres on
/// the level and 6 in height.
fn wide_spot(z: &Zone, at: Vec3, radius: f32, height: f32) -> Option<Vec3> {
    (2..=WIDE)
        .flat_map(|r| (0..16).map(move |k| (r as f32, k as f32 * std::f32::consts::FRAC_PI_8)))
        .find_map(|(r, a)| {
            let xz = at.xz() + Vec2::new(a.cos(), a.sin()) * r;
            let g = z
                .world
                .ground(xz, at.y + 6.)
                .filter(|g| (g.height - at.y).abs() <= 6.)?;
            let feet = Vec3::new(xz.x, g.height, xz.y);
            (world_core::area_motion::stands(z.world, radius, height, feet)
                && clear(z, feet, radius))
            .then_some(feet)
        })
}

/// Revision 30: a notorious monster's weather or moon as the table writes it.
pub fn sky_text(sky: world_core::lsb_mobs::NmSky) -> String {
    use world_core::lsb_mobs::{NmSky, ELEMENTS};
    match sky {
        NmSky::Weather(e) => format!("nm:weather:{}", ELEMENTS[usize::from(e)]),
        NmSky::FullMoon => "nm:moon:full".into(),
        NmSky::NewMoon => "nm:moon:new".into(),
    }
}

/// Revisions 29 and 30: the zone's scripted notorious monsters.
fn place_scripted(
    t: &Tables,
    z: &mut Zone,
    species: &BTreeMap<&str, &asset_cache::monster_models::Row>,
    by_model: &BTreeMap<u16, &asset_cache::monster_models::Row>,
    rng: &mut Rng,
    stats: &mut BTreeMap<&'static str, usize>,
) -> Vec<Placed> {
    let mut by_name: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, o) in z.owned.iter().enumerate() {
        by_name.entry(o.name.as_str()).or_default().push(i);
    }
    let wanted: Vec<&SpawnPoint> = t
        .zone_spawns(z.ordinal)
        .filter(|l| t.scripted_nm(l).is_some())
        .filter(|l| !z.kept.iter().any(|k| k.lsb == Some(l.id)))
        .collect();
    let exact: BTreeSet<u32> = wanted
        .iter()
        .filter(|l| {
            z.owned
                .iter()
                .any(|o| o.id == l.id && names(t, l).contains(&o.name))
        })
        .map(|l| l.id)
        .collect();
    let mut taken: BTreeSet<u32> = z.kept.iter().map(|k| k.id).collect();
    let mut room = z.room.saturating_sub(z.kept.len());
    let mut rigs = z.rigs.clone();
    let mut placed = Vec::new();
    for l in wanted {
        let nm = t.scripted_nm(l).expect("filtered");
        let mut note = |what: &'static str| {
            *stats.entry(what).or_default() += 1;
            eprintln!("NM\t{}\t{}\t{:#010x}\t{what}", l.zone, l.template, l.id);
        };
        let Some(o) = find_owned(t, z, &by_name, &exact, &exact, &taken, l) else {
            if let Some(o) = z.owned.iter().find(|o| o.id == l.id) {
                eprintln!("OWNED {:#010x} {}", o.id, o.name);
            }
            note("nm: no owned row");
            continue;
        };
        let Some(r) = rig(species, by_model, &o.name, t.pool(l).map(|p| p.model)) else {
            note("nm: no rig");
            continue;
        };
        if room == 0 || (!rigs.contains(&r.identity) && rigs.len() >= MAX_RIGS) {
            note("nm: no room");
            continue;
        }
        let condition = match nm.lottery {
            None => nm.sky.map_or_else(|| "nm".to_string(), sky_text),
            Some((ph, chance)) => {
                let Some(row) = z.kept.iter().find(|k| {
                    k.lsb == Some(ph) && k.condition == world_core::field_spawns::Condition::Always
                }) else {
                    note("nm: no placeholder");
                    continue;
                };
                format!("nm:0x{:08x}:{chance}", row.id)
            }
        };
        let (radius, height) = body(&r.family);
        let feet = nm
            .points
            .iter()
            .find_map(|p| {
                let mut at = l.clone();
                at.place = Place::At(*p, None);
                spot(&at, &Regions::new(), z, radius, height, rng)
            })
            // Revision 30: a point off the owned floor takes the nearest
            // floor within WIDE metres.
            .or_else(|| {
                nm.points
                    .iter()
                    .find_map(|p| wide_spot(z, lsb_mobs::engine_point(*p), radius, height))
            });
        let Some(feet) = feet else {
            note("nm: no floor");
            continue;
        };
        note("nm: placed");
        rigs.insert(r.identity);
        taken.insert(o.id);
        z.taken.push(feet);
        room -= 1;
        let lo = l.levels.0.clamp(1, 75);
        let hi = l.levels.1.clamp(lo, 75);
        placed.push(Placed {
            name: o.name.clone(),
            id: o.id,
            source: o.row,
            level: rng.range(lo, hi),
            feet,
            radius,
            height,
            kind: "lsb",
            group: 0,
            respawn: world_core::field_spawns::nm_respawn(nm.respawn),
            window: t.window(l),
            lsb: Some(l.id),
            revision: world_core::field_spawns::REVISION,
            condition,
        });
    }
    placed
}

/// re764: the owned row of a conditional spawn (or of a placeholder placed
/// for it), as the ordinary matching finds one: its own owned row when that
/// carries its name (reserved in `used`), else the nearest free owned row of
/// one of its names; never one already `taken` by a row.
#[allow(clippy::too_many_arguments)]
fn find_owned(
    t: &Tables,
    z: &Zone,
    by_name: &BTreeMap<&str, Vec<usize>>,
    exact: &BTreeSet<u32>,
    used: &BTreeSet<u32>,
    taken: &BTreeSet<u32>,
    l: &SpawnPoint,
) -> Option<Owned> {
    let copy = |o: &Owned| Owned {
        id: o.id,
        row: o.row,
        name: o.name.clone(),
    };
    if exact.contains(&l.id) {
        return z
            .owned
            .iter()
            .find(|o| o.id == l.id && !taken.contains(&o.id))
            .map(copy);
    }
    names(t, l).iter().find_map(|n| {
        let list = by_name.get(n.as_str())?;
        let free: Vec<&Owned> = list
            .iter()
            .map(|i| &z.owned[*i])
            .filter(|o| !used.contains(&o.id) && !taken.contains(&o.id))
            .collect();
        let best = free
            .iter()
            .min_by_key(|o| (i64::from(o.id) - i64::from(l.id)).abs())?;
        let d = (i64::from(best.id) - i64::from(l.id)).abs();
        let ties = free
            .iter()
            .filter(|o| (i64::from(o.id) - i64::from(l.id)).abs() == d)
            .count();
        (ties == 1 && (d <= 8 || list.len() == 1)).then(|| copy(best))
    })
}

/// The candidate names of a spawn: its group's display name, then the
/// leading words of its template (the owned tables name "Akbaba", the
/// template "Akbaba_LTP").
fn names(t: &Tables, l: &SpawnPoint) -> Vec<String> {
    let mut out = vec![t.name(l)];
    let words: Vec<&str> = l.template.split('_').collect();
    for k in (1..words.len()).rev() {
        let n = words[..k].join(" ");
        if !out.contains(&n) {
            out.push(n);
        }
    }
    // re911: the owned name of a LandSandBoat template this client's
    // entity-name table spells otherwise (its rows at LandSandBoat's own
    // ids), tried last.
    if let Some(owned) = lsb_mobs::owned_name(l) {
        out.push(owned.into());
    }
    out
}

/// A standing spot for LandSandBoat spawn `l` clear of the zone's entry,
/// lines and taken spots, by the same rule its field spawns are placed
/// with (the `relocate` mode).
pub fn relocated(
    l: &SpawnPoint,
    regions: &Regions,
    z: &Zone,
    radius: f32,
    height: f32,
    rng: &mut Rng,
) -> Option<Vec3> {
    spot(l, regions, z, radius, height, rng)
}

fn clear(z: &Zone, feet: Vec3, radius: f32) -> bool {
    feet.xz().distance(z.entry.xz()) >= 10.
        && z.lines.iter().all(|l| l.xz().distance(feet.xz()) >= 8.)
        && z.taken
            .iter()
            .all(|t| t.xz().distance(feet.xz()) >= 2. * radius + 1.5)
}

fn spot(
    l: &SpawnPoint,
    regions: &Regions,
    z: &Zone,
    radius: f32,
    height: f32,
    rng: &mut Rng,
) -> Option<Vec3> {
    let ok = |feet: Vec3| {
        world_core::area_motion::stands(z.world, radius, height, feet) && clear(z, feet, radius)
    };
    match &l.place {
        Place::At(p, _) | Place::Route(p) => {
            let at = lsb_mobs::engine_point(*p);
            let mut offsets = vec![Vec2::ZERO];
            for r in [0.5f32, 1.0, 1.5] {
                for k in 0..8 {
                    let a = k as f32 * std::f32::consts::FRAC_PI_4;
                    offsets.push(Vec2::new(a.cos(), a.sin()) * r);
                }
            }
            offsets.into_iter().find_map(|o| {
                let xz = at.xz() + o;
                let g = z
                    .world
                    .ground(xz, at.y + 2.5)
                    .filter(|g| (g.height - at.y).abs() <= 2.5)?;
                let feet = Vec3::new(xz.x, g.height, xz.y);
                ok(feet).then_some(feet)
            })
        }
        Place::Region(names) => {
            let rings = names
                .iter()
                .find_map(|n| regions.get(&(l.zone, n.clone())))?;
            let outer = &rings[0];
            let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            for c in outer {
                lo = lo.min(c.xz());
                hi = hi.max(c.xz());
            }
            let mut best: Option<(f32, Vec3)> = None;
            let mut accepted = 0;
            for _ in 0..96 {
                if accepted >= 8 {
                    break;
                }
                let p = Vec2::new(
                    lo.x + rng.unit() * (hi.x - lo.x),
                    lo.y + rng.unit() * (hi.y - lo.y),
                );
                if !inside(outer, p) || rings[1..].iter().any(|h| inside(h, p)) {
                    continue;
                }
                let hint = outer
                    .iter()
                    .min_by(|a, b| a.xz().distance(p).partial_cmp(&b.xz().distance(p)).unwrap())
                    .map_or(0., |c| c.y);
                let Some(g) = z
                    .world
                    .ground(p, hint + 6.)
                    .filter(|g| (g.height - hint).abs() <= 6.)
                else {
                    continue;
                };
                let feet = Vec3::new(p.x, g.height, p.y);
                if !ok(feet) {
                    continue;
                }
                accepted += 1;
                let d = z
                    .taken
                    .iter()
                    .map(|t| t.xz().distance(feet.xz()))
                    .fold(1e6, f32::min);
                if best.is_none_or(|(b, _)| d > b) {
                    best = Some((d, feet));
                }
            }
            best.map(|(_, f)| f)
        }
    }
}
