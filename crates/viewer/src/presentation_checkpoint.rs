//! Optional viewer-only state inside the host-bound presentation capsule.
//! Legacy payloads are raw weather; gameplay records are never interpreted here.
const MAGIC: &[u8; 8] = b"FFXIPR01";
const MAGIC_CAST: &[u8; 8] = b"FFXIPR02";
const MAGIC_FIRE: &[u8; 8] = b"FFXIPR03";
const CAST_HEADER: usize = 20;
pub const MAX_CAST_CANDIDATE: usize = 8 * 1024 * 1024;
/// Aggregate action/controller candidate; the host capsule supplies the outer
/// world/revision binding. Decoding never authorizes playback.
pub const MAX_FIRE_CANDIDATE: usize = 16 * 1024 * 1024;
const MAX_ACTORS: usize = 8;
const HEADER: usize = 16;

#[derive(Debug, PartialEq, Eq)]
pub struct Decoded<'a> {
    pub weather: Option<&'a [u8]>,
    pub mammets: Vec<(u32, u32)>,
    pub cast_candidate: Option<&'a [u8]>,
    pub fire_candidate: Option<&'a [u8]>,
}
fn valid_actor(actor: u32, elapsed: u32) -> bool {
    [
        world_core::cop_missions::ANCIENT_VOWS_BATTLEFIELD,
        world_core::cop_missions::FEARED_BATTLEFIELD,
    ]
    .into_iter()
    .any(|index| {
        let field = &world_core::battlefield::PROMATHIA[index];
        let mammet = world_core::promathia_zones::LINN_FOES
            .iter()
            .chain(world_core::promathia_zones::FEARED_FOES[..5].iter())
            .any(|foe| foe.id == actor);
        mammet && field.opponent(actor).is_some() && elapsed < field.limit
    })
}
fn validate(rows: &[(u32, u32)]) -> Result<(), String> {
    if rows.len() > MAX_ACTORS {
        return Err("too many Mammet presentation records".into());
    }
    for (i, &(actor, elapsed)) in rows.iter().enumerate() {
        if !valid_actor(actor, elapsed) || rows[..i].iter().any(|r| r.0 == actor) {
            return Err("invalid or duplicate Mammet presentation record".into());
        }
    }
    Ok(())
}
pub fn encode(weather: Option<&[u8]>, rows: &[(u32, u32)]) -> Result<Option<Vec<u8>>, String> {
    validate(rows)?;
    if weather.is_none() && rows.is_empty() {
        return Ok(None);
    }
    // Keep the existing on-disk weather payload byte-for-byte when there is
    // no additional state; older viewers can still consume those saves.
    if rows.is_empty() {
        return Ok(weather.map(<[u8]>::to_vec));
    }
    let weather = weather.unwrap_or_default();
    let size = HEADER
        .checked_add(weather.len())
        .and_then(|n| n.checked_add(rows.len() * 8))
        .ok_or("presentation length overflow")?;
    if size > world_host::presentation::MAX_PAYLOAD {
        return Err("presentation exceeds host capacity".into());
    }
    let mut out = Vec::with_capacity(size);
    out.extend(MAGIC);
    out.extend((weather.len() as u32).to_le_bytes());
    out.push(rows.len() as u8);
    out.extend([0; 3]);
    out.extend(weather);
    for &(actor, elapsed) in rows {
        out.extend(actor.to_le_bytes());
        out.extend(elapsed.to_le_bytes());
    }
    Ok(Some(out))
}
pub fn decode(bytes: &[u8]) -> Result<Decoded<'_>, String> {
    if bytes.starts_with(MAGIC_FIRE) {
        if bytes.len() < CAST_HEADER || bytes.len() > world_host::presentation::MAX_PAYLOAD {
            return Err("invalid Fire presentation header/extent".into());
        }
        let old_len = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let fire_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        if bytes[16..20] != [0; 4]
            || fire_len == 0
            || fire_len > MAX_FIRE_CANDIDATE
            || CAST_HEADER
                .checked_add(old_len)
                .and_then(|n| n.checked_add(fire_len))
                != Some(bytes.len())
        {
            return Err("invalid bounded Fire presentation extent".into());
        }
        let end = CAST_HEADER + old_len;
        let previous = &bytes[CAST_HEADER..end];
        if previous.starts_with(MAGIC_CAST) || previous.starts_with(MAGIC_FIRE) {
            return Err("nested action presentation envelope".into());
        }
        let mut decoded = if previous.is_empty() {
            Decoded {
                weather: None,
                mammets: Vec::new(),
                cast_candidate: None,
                fire_candidate: None,
            }
        } else {
            decode(previous)?
        };
        decoded.fire_candidate = Some(&bytes[end..]);
        return Ok(decoded);
    }
    if bytes.starts_with(MAGIC_CAST) {
        if bytes.len() < CAST_HEADER {
            return Err("invalid cast presentation header".into());
        }
        let old_len = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let cast_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        if bytes[16..20] != [0; 4]
            || cast_len == 0
            || cast_len > MAX_CAST_CANDIDATE
            || CAST_HEADER
                .checked_add(old_len)
                .and_then(|n| n.checked_add(cast_len))
                != Some(bytes.len())
        {
            return Err("invalid bounded cast presentation extent".into());
        }
        let end = CAST_HEADER + old_len;
        let mut previous = if old_len == 0 {
            Decoded {
                weather: None,
                mammets: Vec::new(),
                cast_candidate: None,
                fire_candidate: None,
            }
        } else {
            if bytes[CAST_HEADER..end].starts_with(MAGIC_CAST)
                || bytes[CAST_HEADER..end].starts_with(MAGIC_FIRE)
            {
                return Err("nested cast presentation envelope".into());
            }
            decode(&bytes[CAST_HEADER..end])?
        };
        previous.cast_candidate = Some(&bytes[end..]);
        return Ok(previous);
    }
    if !bytes.starts_with(MAGIC) {
        return Ok(Decoded {
            weather: Some(bytes),
            mammets: Vec::new(),
            cast_candidate: None,
            fire_candidate: None,
        });
    }
    if bytes.len() < HEADER || bytes[13..16] != [0; 3] {
        return Err("invalid presentation header".into());
    }
    let len = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let count = usize::from(bytes[12]);
    if count > MAX_ACTORS
        || HEADER
            .checked_add(len)
            .and_then(|n| n.checked_add(count * 8))
            != Some(bytes.len())
    {
        return Err("invalid presentation extent".into());
    }
    let weather = (len > 0).then_some(&bytes[HEADER..HEADER + len]);
    let mut rows = Vec::with_capacity(count);
    for i in 0..count {
        let start = HEADER + len + i * 8;
        let row = &bytes[start..start + 8];
        rows.push((
            u32::from_le_bytes(row[..4].try_into().unwrap()),
            u32::from_le_bytes(row[4..].try_into().unwrap()),
        ));
    }
    validate(&rows)?;
    Ok(Decoded {
        weather,
        mammets: rows,
        cast_candidate: None,
        fire_candidate: None,
    })
}
/// Add one bounded, opaque cast candidate to the legacy presentation payload.
/// This framing stores a candidate only; it does not authorize effect playback.
#[allow(dead_code)]
pub fn encode_with_cast(
    weather: Option<&[u8]>,
    rows: &[(u32, u32)],
    cast: &[u8],
) -> Result<Vec<u8>, String> {
    if cast.is_empty() || cast.len() > MAX_CAST_CANDIDATE {
        return Err("invalid cast candidate extent".into());
    }
    let old = encode(weather, rows)?.unwrap_or_default();
    let size = CAST_HEADER
        .checked_add(old.len())
        .and_then(|n| n.checked_add(cast.len()))
        .ok_or("presentation size overflow")?;
    if size > world_host::presentation::MAX_PAYLOAD {
        return Err("presentation exceeds host capacity".into());
    }
    let mut out = Vec::with_capacity(size);
    out.extend(MAGIC_CAST);
    out.extend((old.len() as u32).to_le_bytes());
    out.extend((cast.len() as u32).to_le_bytes());
    out.extend([0; 4]);
    out.extend(old);
    out.extend(cast);
    Ok(out)
}
/// Frame one bounded Fire candidate together with the existing weather/Mammet
/// payload. The caller must separately verify authority and all saved resources
/// before publishing it; no candidate may wrap another action envelope.
#[allow(dead_code)]
pub fn encode_with_fire(
    weather: Option<&[u8]>,
    rows: &[(u32, u32)],
    fire: &[u8],
) -> Result<Vec<u8>, String> {
    if fire.is_empty() || fire.len() > MAX_FIRE_CANDIDATE {
        return Err("invalid Fire candidate extent".into());
    }
    validate(rows)?;
    // Bound the complete allocation before the legacy encoder copies weather.
    // Its raw-weather case intentionally retains its existing byte contract.
    let size = fire_frame_size(weather.map_or(0, <[u8]>::len), rows.len(), fire.len())?;
    let old = encode(weather, rows)?.unwrap_or_default();
    if old.starts_with(MAGIC_CAST) || old.starts_with(MAGIC_FIRE) {
        return Err("nested action presentation envelope".into());
    }
    let mut out = Vec::with_capacity(size);
    out.extend(MAGIC_FIRE);
    out.extend((old.len() as u32).to_le_bytes());
    out.extend((fire.len() as u32).to_le_bytes());
    out.extend([0; 4]);
    out.extend(old);
    out.extend(fire);
    Ok(out)
}
fn fire_frame_size(weather: usize, actors: usize, fire: usize) -> Result<usize, String> {
    let previous = if actors == 0 {
        Some(weather)
    } else {
        actors
            .checked_mul(8)
            .and_then(|n| n.checked_add(HEADER))
            .and_then(|n| n.checked_add(weather))
    };
    let size = previous
        .and_then(|n| n.checked_add(CAST_HEADER))
        .and_then(|n| n.checked_add(fire))
        .ok_or("presentation size overflow")?;
    if size > world_host::presentation::MAX_PAYLOAD {
        return Err("presentation exceeds host capacity".into());
    }
    Ok(size)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presentation_envelope_roundtrip_legacy_and_rejects_damage() {
        let actor = world_core::promathia_zones::LINN_FOES[0].id;
        let bytes = encode(Some(b"old weather"), &[(actor, 1200)])
            .unwrap()
            .unwrap();
        assert_eq!(
            decode(&bytes).unwrap(),
            Decoded {
                weather: Some(b"old weather"),
                mammets: vec![(actor, 1200)],
                cast_candidate: None,
                fire_candidate: None,
            }
        );
        assert_eq!(
            decode(b"legacy weather").unwrap().weather,
            Some(&b"legacy weather"[..])
        );
        assert!(decode(&bytes[..bytes.len() - 1]).is_err());
        assert!(encode(None, &[(actor, 1), (actor, 2)]).is_err());
        assert!(encode(None, &[(0, 1)]).is_err());
        assert!(encode(None, &[]).unwrap().is_none());
    }

    #[test]
    fn fire_envelope_preserves_legacy_payloads_and_refuses_nested_or_partial_actions() {
        let actor = world_core::promathia_zones::LINN_FOES[0].id;
        let weather = b"legacy weather";
        let fire = b"opaque checked elsewhere";
        for (old_weather, rows) in [
            (None, Vec::new()),
            (Some(weather.as_slice()), Vec::new()),
            (Some(weather.as_slice()), vec![(actor, 1200)]),
        ] {
            let old = encode(old_weather, &rows).unwrap().unwrap_or_default();
            let bytes = encode_with_fire(old_weather, &rows, fire).unwrap();
            assert_eq!(&bytes[CAST_HEADER..CAST_HEADER + old.len()], old);
            let decoded = decode(&bytes).unwrap();
            assert_eq!(decoded.weather, old_weather);
            assert_eq!(decoded.mammets, rows);
            assert_eq!(decoded.fire_candidate, Some(fire.as_slice()));
            assert!(decoded.cast_candidate.is_none());
            for end in 0..bytes.len() {
                // A recognized complete magic prefix is required to distinguish
                // a damaged envelope from arbitrary legacy weather bytes.
                if end >= MAGIC_FIRE.len() {
                    assert!(decode(&bytes[..end]).is_err());
                }
            }
            let mut trailing = bytes.clone();
            trailing.push(0);
            assert!(decode(&trailing).is_err());
            let mut reserved = bytes;
            reserved[16] = 1;
            assert!(decode(&reserved).is_err());
        }
        let old = encode_with_cast(Some(weather), &[], b"old White candidate").unwrap();
        let decoded = decode(&old).unwrap();
        assert_eq!(decoded.weather, Some(weather.as_slice()));
        assert_eq!(
            decoded.cast_candidate,
            Some(b"old White candidate".as_slice())
        );
        assert!(decoded.fire_candidate.is_none());
        assert!(encode_with_fire(Some(&old), &[], fire).is_err());
        let fire = encode_with_fire(None, &[], fire).unwrap();
        assert!(encode_with_fire(Some(&fire), &[], b"second").is_err());
        let nested = encode_with_cast(Some(&fire), &[], b"cast").unwrap();
        assert!(decode(&nested).is_err());
        assert!(encode_with_fire(None, &[], &[]).is_err());
        assert!(encode_with_fire(None, &[], &vec![0; MAX_FIRE_CANDIDATE + 1]).is_err());
        let mut huge = fire;
        huge[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode(&huge).is_err());
        let cap = world_host::presentation::MAX_PAYLOAD;
        assert_eq!(fire_frame_size(cap - CAST_HEADER - 1, 0, 1).unwrap(), cap);
        assert!(fire_frame_size(cap - CAST_HEADER, 0, 1).is_err());
        assert!(fire_frame_size(usize::MAX, 0, 1).is_err());
        assert!(fire_frame_size(1, usize::MAX, 1).is_err());
        assert_eq!(
            fire_frame_size(4, 1, 2).unwrap(),
            CAST_HEADER + HEADER + 8 + 4 + 2
        );
    }
}
