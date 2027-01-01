//! Field doors (re735; private SPEC-field-doors): `FFXI_FIELD_DOORS` names
//! the baked field door cache (`asset_cache::field_doors`). The authority
//! gets the zones' doors as session configuration (who may talk to which
//! door, the door boxes that block the body while closed); the viewer plays
//! the owned `open`/`clos` schedulers on the drawn door parts from the
//! authority's status writes. Unset, play is unchanged.
use asset_cache::field_doors::FieldDoors;
use std::sync::Arc;

/// The loaded cache and the authority's catalog built from it.
pub struct Loaded {
    pub doors: FieldDoors,
    pub catalog: Arc<world_core::field_doors::Catalog>,
}

/// re856: a session cache (released on Return to Title), not a process
/// one: the decoded doors of every zone are about 80 MB.
static LOADED: crate::session_cache::SessionCache<Loaded> =
    crate::session_cache::SessionCache::new();

/// The authority's door catalog of a decoded cache. Each zone's owned
/// locked message is kept for the session (one bounded string per zone, and
/// its gates' own few lines).
pub fn catalog(doors: &FieldDoors) -> world_core::field_doors::Catalog {
    use world_core::field_doors as wd;
    wd::Catalog {
        zones: doors
            .zones
            .iter()
            .map(|z| wd::ZoneDoors {
                zone: z.zone,
                locked: z.locked.clone().map(|m| &*Box::leak(m.into_boxed_str())),
                lines: z
                    .lines
                    .iter()
                    .filter_map(|(code, text)| {
                        let line = world_core::dungeon_gates::Line::from_code(*code)?;
                        Some((line, &*Box::leak(text.clone().into_boxed_str())))
                    })
                    .collect(),
                doors: z
                    .doors
                    .iter()
                    .take(wd::MAX_DOORS)
                    .map(|d| wd::Door {
                        id: d.id,
                        name: d.name.clone(),
                        tag: d.tag,
                        centre: d.centre.into(),
                        extent: d.extent.into(),
                        yaw: d.yaw,
                        locked: d.locked,
                        opens: d.opens.clone(),
                    })
                    .collect(),
            })
            .collect(),
        // re747: the closed floor slabs the authority joins to collision.
        floors: doors
            .floors
            .iter()
            .map(|z| wd::ZoneFloors {
                zone: z.zone,
                floors: z
                    .boxes
                    .iter()
                    .map(|b| wd::Floor {
                        tag: b.tag,
                        centre: b.centre.into(),
                        extent: b.extent.into(),
                        yaw: b.yaw,
                    })
                    .collect(),
            })
            .collect(),
    }
    // A cache baked before the lids joined still holds them as slabs.
    .with_lids()
}

/// `--check-event-inputs` (re737): validate a decoded cache beyond its
/// decoder. Every door's id belongs to its zone and is unique there, its tag
/// is unique, its name is set, its box has positive finite extents, its
/// bound door data has parts that every track names, and the cache holds no
/// unbound door. re744: every lever opens doors of its own zone (never a
/// lever, never itself), and the doors a lever opens are locked to talk.
/// re747: floor slabs (the decoder checks each is flat and not a joined
/// door's box) are counted. Returns the PASS line's text.
pub fn check(doors: &FieldDoors) -> Result<String, String> {
    use asset_cache::field_doors::Evidence;
    if doors.cache.zones.len() != doors.zones.len() {
        return Err("field door cache: door data and field table differ in zones".into());
    }
    let (mut total, mut locked, mut gated, mut sounds, mut silent) = (0, 0, 0, 0, 0);
    let (mut levers, mut lever_doors) = (0, 0);
    let mut by = [0usize; 7];
    for z in &doors.zones {
        let data = doors
            .cache
            .zone(z.zone)
            .ok_or_else(|| format!("field door zone {} has no door data", z.zone))?;
        if data.actors.len() != z.doors.len() || data.doors.len() != z.doors.len() {
            return Err(format!(
                "field door zone {}: {} doors, {} actors, {} door objects",
                z.zone,
                z.doors.len(),
                data.actors.len(),
                data.doors.len()
            ));
        }
        for (i, d) in z.doors.iter().enumerate() {
            let fail = |why: &str| format!("field door zone {} {:#010x}: {why}", z.zone, d.id);
            if d.id >> 24 != 1 || (d.id >> 12) & 0xfff != u32::from(z.zone) {
                return Err(fail("id is not of this zone"));
            }
            if z.doors[..i].iter().any(|o| o.id == d.id || o.tag == d.tag) {
                return Err(fail("id or tag repeated"));
            }
            if d.name.is_empty() || d.tag[0] != b'_' {
                return Err(fail("no name or not a door tag"));
            }
            if d.extent.iter().any(|v| !(v.is_finite() && *v > 0.)) {
                return Err(fail("box has no extent"));
            }
            for target in &d.opens {
                let door = z
                    .doors
                    .iter()
                    .find(|o| o.id == *target)
                    .ok_or_else(|| fail("lever opens a door not of its zone"))?;
                if !door.opens.is_empty() || door.id == d.id || d.locked || !door.locked {
                    return Err(fail("lever must open locked doors, not levers"));
                }
            }
            if d.opens.is_empty() {
                lever_doors += usize::from(z.doors.iter().any(|l| l.opens.contains(&d.id)));
            } else {
                levers += 1;
            }
            let door = data.door_of(d.id).ok_or_else(|| fail("no door data"))?;
            if door.parts.is_empty()
                || door
                    .open
                    .tracks
                    .iter()
                    .chain(&door.close.tracks)
                    .any(|t| t.part as usize >= door.parts.len())
            {
                return Err(fail("door parts do not match its programs"));
            }
            for wave in door
                .open
                .sounds
                .iter()
                .chain(&door.close.sounds)
                .filter_map(|s| s.wave)
            {
                if data.pcm(wave).is_some() {
                    sounds += 1;
                } else {
                    silent += 1;
                }
            }
            total += 1;
            locked += usize::from(d.locked);
            gated += usize::from(world_core::field_doors::gated(d.id));
            by[match d.evidence {
                Evidence::Name => 0,
                Evidence::Event => 1,
                Evidence::Between => 2,
                Evidence::Order => 3,
                Evidence::Group => 4,
                Evidence::Lever => 5,
                Evidence::Reference => 6,
            }] += 1;
        }
    }
    let slabs: usize = doors.floors.iter().map(|z| z.boxes.len()).sum();
    Ok(format!(
        "{} zones, {} doors and {levers} levers ({} by name, {} by event, {} between proven doors, {} in order, {} by name group, {} by lever group, {} by the reference table); {lever_doors} doors opened by levers; {locked} lever/event doors locked, {gated} mission-gated; {sounds} door sounds with baked PCM, {silent} silent; {slabs} closed floor slabs in {} zones; ids, tags, boxes, parts and lever links checked",
        doors.zones.len(),
        total - levers,
        by[0],
        by[1],
        by[2],
        by[3],
        by[4],
        by[5],
        by[6],
        doors.floors.len()
    ))
}

/// Read a cache file and build its catalog.
pub fn read(path: &std::path::Path) -> Result<Loaded, String> {
    let doors = FieldDoors::read(path)?;
    let catalog = Arc::new(catalog(&doors));
    Ok(Loaded { doors, catalog })
}

/// `FFXI_FIELD_DOORS`, read once per session (re856: [`release`] forgets it
/// at Return to Title). A refused cache is logged and play continues without
/// field doors.
pub fn loaded() -> Option<Arc<Loaded>> {
    LOADED.get_or_load(|| {
        let path = std::env::var_os("FFXI_FIELD_DOORS")?;
        match read(std::path::Path::new(&path)) {
            Ok(l) => {
                log::info!(
                    "field doors: {} zones, {} doors",
                    l.doors.zones.len(),
                    l.doors.zones.iter().map(|z| z.doors.len()).sum::<usize>()
                );
                Some(l)
            }
            Err(error) => {
                log::warn!("field doors unavailable: {error}");
                None
            }
        }
    })
}

/// re856: forget the session's field doors (the next world reads them again).
pub fn release() -> bool {
    LOADED.release()
}

/// Give `authority` the field doors when the cache is supplied.
pub fn configure(authority: world_core::authority::Authority) -> world_core::authority::Authority {
    match loaded() {
        Some(l) => authority.with_field_doors(l.catalog.clone()),
        None => authority,
    }
}
