//! re890: ENGINE-authored point lights for the zone's own lamp props that
//! keep no owned light.
//!
//! Southern San d'Oria places its `obj_light` sconce 183 times but keeps 39
//! owned lights; the rest of its sconces stay dark. This module picks a
//! zone's lamp props by their own model ids (the MZB placement labels; since
//! re901 by the reviewed table [`LAMPS`], `lamps.tsv`, instead of re890's
//! word rule), pairs every owned light with the lamp placement nearest it,
//! and gives each unpaired placement one ENGINE light:
//!
//! * **Where.** A model with paired owned lights places its new lights at
//!   the same model-space offset (the median over its pairs: the owned
//!   sconce light sits about 1.5 units out from the wall in front of it).
//!   A model with none places the light at the top centre of its own
//!   geometry's bounds, a little above.
//! * **What.** Colour, range, strength and day curve are copied from the
//!   paired owned light of the same model whose placement is nearest. A
//!   model with none takes its kind's ENGINE light ([`LampKind::light`]:
//!   lamp, torch, brazier, candle or glow) and the zone's most used owned
//!   curve (so its lamps follow the zone's own night schedule), else none.
//! * **No duplicates.** A light within [`OWNED_CLEARANCE`] of an owned light
//!   is dropped, as is one within [`MERGE`] of an engine light already made
//!   (level-of-detail copies and multi-part lamps place their parts
//!   together).
//!
//! Everything here is ENGINE (not retail): the table, the radii, the kind
//! lights and the placement rule.
use super::{Light, Zone};
use formats::mzb::MzbObject;
use glam::{Mat3, Vec3};
use std::collections::BTreeMap;

/// The name every engine light carries (owned names are `pl01`-style).
pub const ENGINE_NAME: [u8; 4] = *b"ENGN";
/// ENGINE: an owned light pairs with the nearest lamp placement within this
/// many units of the placement's origin.
pub const PAIR_RADIUS: f32 = 3.;
/// ENGINE: no engine light closer than this to an owned light.
pub const OWNED_CLEARANCE: f32 = 3.;
/// ENGINE: engine lights closer than this merge (the first is kept).
pub const MERGE: f32 = 1.5;
/// ENGINE: a lamp model without owned evidence larger than this (its
/// largest model-space extent times its placement scale) is not a lamp
/// (a lighthouse, a fire room, a strung rope of lights).
pub const MAX_LAMP_SIZE: f32 = 6.;
/// ENGINE: a defaulted light sits this far above its model's top.
pub const ABOVE_TOP: f32 = 0.25;
/// ENGINE: the light a lamp kind takes when its model keeps no paired owned
/// light (bytes R G B with 0x80 = 1, range, strength).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KindLight {
    pub rgb: [u8; 3],
    pub range: f32,
    pub strength: f32,
}

/// ENGINE: a lamp prop's kind, from the reviewed table ([`LAMPS`]). re901:
/// the fire kinds and plain lamps take, per field, the median over the
/// table's names of that kind that keep owned lights of each name's median
/// owned light within 3 units of its placements (79 lamp names, 7 torch, 6
/// candle, 5 brazier; measured with `audit_lamp_names`); the glow's range,
/// strength and fallback colour are judgement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LampKind {
    /// Lamps and lanterns (owned median 80 58 25, range 8, strength 8).
    Lamp,
    /// Wall and hand torches (owned median be 78 2d, range 10, strength 6).
    Torch,
    /// Braziers, bonfires and open fires (owned median 99 40 0a, range 10,
    /// strength 6).
    Brazier,
    /// Candles and candlesticks (owned median b4 78 32, range 6, strength
    /// 10).
    Candle,
    /// Otherworldly lamps (Promyvion, Ra'Kaznar, Hazhalm): the zone's own
    /// most used owned colour, else [`GLOW_RGB`]; range 6, strength 5.
    Glow,
}

/// ENGINE: a glow lamp's colour in a zone that keeps no owned light.
pub const GLOW_RGB: [u8; 3] = [0x60, 0x80, 0xc0];

impl LampKind {
    /// A table kind word: `Some(None)` for `none` (reviewed, not a lamp).
    fn parse(word: &str) -> Option<Option<Self>> {
        Some(match word {
            "lamp" => Some(Self::Lamp),
            "torch" => Some(Self::Torch),
            "brazier" => Some(Self::Brazier),
            "candle" => Some(Self::Candle),
            "glow" => Some(Self::Glow),
            "none" => None,
            _ => return None,
        })
    }

    /// The kind's light; a glow takes `zone_rgb` (the zone's most used owned
    /// colour) when there is one.
    pub fn light(self, zone_rgb: Option<[u8; 3]>) -> KindLight {
        let (rgb, range, strength) = match self {
            Self::Lamp => ([0x80, 0x58, 0x25], 8., 8.),
            Self::Torch => ([0xbe, 0x78, 0x2d], 10., 6.),
            Self::Brazier => ([0x99, 0x40, 0x0a], 10., 6.),
            Self::Candle => ([0xb4, 0x78, 0x32], 6., 10.),
            Self::Glow => (zone_rgb.unwrap_or(GLOW_RGB), 6., 5.),
        };
        KindLight {
            rgb,
            range,
            strength,
        }
    }
}

/// re901: the reviewed lamp table (ENGINE), one row per placement name:
/// `name<TAB>kind<TAB>reason`, kind `lamp`, `torch`, `brazier`, `candle`,
/// `glow` or `none` (reviewed, not a lamp). A name not listed is not a
/// lamp. Replaces re890's word rule.
pub const LAMPS: &str = include_str!("lamps.tsv");

type Table = BTreeMap<&'static str, Option<LampKind>>;

/// The table's rows, or the first malformed line.
fn parse_table(text: &'static str) -> Result<Table, String> {
    let mut out = BTreeMap::new();
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let f: Vec<&str> = line.split('\t').collect();
        let [name, kind, reason] = f[..] else {
            return Err(format!("lamp table: {line:?} is not name, kind, reason"));
        };
        let kind = LampKind::parse(kind).ok_or_else(|| format!("lamp table: kind {kind:?}"))?;
        if name.is_empty()
            || name.len() > 16
            || !name.bytes().all(|b| b.is_ascii_graphic())
            || reason.trim().is_empty()
            || out.insert(name, kind).is_some()
        {
            return Err(format!("lamp table: row {name:?}"));
        }
    }
    Ok(out)
}

fn table() -> &'static Table {
    static TABLE: std::sync::OnceLock<Table> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| parse_table(LAMPS).expect("the reviewed lamp table"))
}

/// A placement label as the table spells it (up to the first space or NUL).
fn label(id: &[u8; 16]) -> &str {
    let end = id
        .iter()
        .position(|b| *b == 0 || *b == b' ')
        .unwrap_or(id.len());
    std::str::from_utf8(&id[..end]).unwrap_or("")
}

/// Where an engine light's parameters came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineSource {
    /// Copied from the nearest paired owned light of the same model.
    SameModel = 1,
    /// The ENGINE light of the lamp's kind ([`LampKind::light`]; re890's
    /// one warm default until re901). The byte is unchanged.
    KindDefault = 2,
}

impl EngineSource {
    pub fn from_byte(b: u8) -> Option<Self> {
        match b {
            1 => Some(Self::SameModel),
            2 => Some(Self::KindDefault),
            _ => None,
        }
    }
}

/// One ENGINE light: never an owned light (kept apart in [`Zone::engine`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineLight {
    /// The light, named [`ENGINE_NAME`], in the engine frame (y up).
    pub light: Light,
    /// The lamp model's own 16-byte id.
    pub model: [u8; 16],
    pub source: EngineSource,
}

/// One zone placement with its model's model-space bounds (zone frame,
/// y down), when known.
#[derive(Clone, Debug)]
pub struct Prop {
    pub object: MzbObject,
    pub bounds: Option<([f32; 3], [f32; 3])>,
}

/// The reviewed kind of a placement label, `None` when it is not a lamp.
pub fn lamp_kind(id: &[u8; 16]) -> Option<LampKind> {
    table().get(label(id)).copied().flatten()
}

/// Whether a placement label names a lamp (the reviewed table).
pub fn lamp_like(id: &[u8; 16]) -> bool {
    lamp_kind(id).is_some()
}

/// The placement's model-to-zone linear part (scale then rotation), as
/// [`MzbObject::transform_point`] applies it.
fn linear(object: &MzbObject) -> Mat3 {
    let origin = Vec3::from(object.transform_point([0.; 3]));
    Mat3::from_cols(
        Vec3::from(object.transform_point([1., 0., 0.])) - origin,
        Vec3::from(object.transform_point([0., 1., 0.])) - origin,
        Vec3::from(object.transform_point([0., 0., 1.])) - origin,
    )
}

/// Zone frame (y down) to the engine frame (y up), and back.
fn flip(p: Vec3) -> Vec3 {
    Vec3::new(p.x, -p.y, p.z)
}

fn median(mut values: Vec<f32>) -> f32 {
    values.sort_by(f32::total_cmp);
    let n = values.len();
    if n % 2 == 1 {
        values[n / 2]
    } else {
        0.5 * (values[n / 2 - 1] + values[n / 2])
    }
}

/// The zone's most used owned curve, if any light keeps one.
fn common_curve(zone: &Zone) -> Option<u16> {
    let mut counts: BTreeMap<u16, usize> = BTreeMap::new();
    for c in zone.lights.iter().filter_map(|l| l.curve) {
        *counts.entry(c).or_default() += 1;
    }
    counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
        .map(|(c, _)| c)
}

/// The zone's most used owned colour, if it keeps a light.
fn common_rgb(zone: &Zone) -> Option<[u8; 3]> {
    let mut counts: BTreeMap<[u8; 3], usize> = BTreeMap::new();
    for l in &zone.lights {
        *counts.entry(l.rgb).or_default() += 1;
    }
    counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
        .map(|(c, _)| c)
}

/// ENGINE lights for `props`' lamp-like placements that keep no owned light
/// (`zone`'s own lights), in placement order.
pub fn engine_lights(zone: &Zone, props: &[Prop]) -> Vec<EngineLight> {
    let lamps: Vec<&Prop> = props.iter().filter(|p| lamp_like(&p.object.id)).collect();
    if lamps.is_empty() {
        return Vec::new();
    }
    let origin = |p: &Prop| flip(Vec3::from(p.object.translation));
    // Pair each owned light with its nearest lamp placement.
    let mut paired: Vec<Option<usize>> = vec![None; lamps.len()];
    for (li, light) in zone.lights.iter().enumerate() {
        let at = Vec3::from(light.position);
        let nearest = lamps
            .iter()
            .enumerate()
            .map(|(i, p)| (origin(p).distance(at), i))
            .filter(|(d, _)| *d <= PAIR_RADIUS)
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        if let Some((_, i)) = nearest {
            paired[i].get_or_insert(li);
        }
    }
    // Per model: its pairs and the median model-space offset of their lights.
    let mut by_model: BTreeMap<[u8; 16], Vec<(usize, usize)>> = BTreeMap::new();
    for (i, light) in paired.iter().enumerate() {
        if let Some(li) = light {
            by_model
                .entry(lamps[i].object.id)
                .or_default()
                .push((i, *li));
        }
    }
    let offsets: BTreeMap<[u8; 16], Vec3> = by_model
        .iter()
        .filter_map(|(model, pairs)| {
            let locals: Vec<Vec3> = pairs
                .iter()
                .filter_map(|&(i, li)| {
                    let object = &lamps[i].object;
                    let m = linear(object);
                    (m.determinant().abs() > 1e-6).then(|| {
                        let zone_at = flip(Vec3::from(zone.lights[li].position));
                        m.inverse() * (zone_at - Vec3::from(object.translation))
                    })
                })
                .collect();
            (!locals.is_empty()).then(|| {
                let axis = |f: fn(&Vec3) -> f32| median(locals.iter().map(f).collect());
                (
                    *model,
                    Vec3::new(axis(|v| v.x), axis(|v| v.y), axis(|v| v.z)),
                )
            })
        })
        .collect();
    let curve = common_curve(zone);
    let zone_rgb = common_rgb(zone);
    let mut out: Vec<EngineLight> = Vec::new();
    for (i, prop) in lamps.iter().enumerate() {
        if paired[i].is_some() {
            continue;
        }
        let object = &prop.object;
        let (local, source) = match offsets.get(&object.id) {
            Some(offset) => (*offset, EngineSource::SameModel),
            None => {
                let Some((lo, hi)) = prop.bounds else {
                    continue;
                };
                let (lo, hi) = (Vec3::from(lo), Vec3::from(hi));
                let scale = Vec3::from(object.scale).abs().max_element();
                if (hi - lo).max_element() * scale > MAX_LAMP_SIZE {
                    continue;
                }
                // The top is the smallest y (zone frame, y down).
                let top = Vec3::new(
                    0.5 * (lo.x + hi.x),
                    lo.y - ABOVE_TOP / scale.max(1e-3),
                    0.5 * (lo.z + hi.z),
                );
                (top, EngineSource::KindDefault)
            }
        };
        let at = flip(Vec3::from(object.transform_point(local.to_array())));
        if !at.is_finite()
            || zone
                .lights
                .iter()
                .any(|l| Vec3::from(l.position).distance(at) < OWNED_CLEARANCE)
            || out
                .iter()
                .any(|e| Vec3::from(e.light.position).distance(at) < MERGE)
        {
            continue;
        }
        let light = match source {
            EngineSource::SameModel => {
                let here = origin(prop);
                let (_, li) = by_model[&object.id]
                    .iter()
                    .map(|&(j, li)| (origin(lamps[j]).distance(here), li))
                    .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
                    .unwrap();
                let owned = zone.lights[li];
                Light {
                    name: ENGINE_NAME,
                    position: at.to_array(),
                    ..owned
                }
            }
            EngineSource::KindDefault => {
                let kind = lamp_kind(&object.id)
                    .unwrap_or(LampKind::Lamp)
                    .light(zone_rgb);
                Light {
                    name: ENGINE_NAME,
                    position: at.to_array(),
                    range: kind.range,
                    strength: kind.strength,
                    rgb: kind.rgb,
                    curve,
                }
            }
        };
        out.push(EngineLight {
            light,
            model: object.id,
            source,
        });
    }
    out
}

/// One of a zone file's own type-5 generators that is not a retained light
/// (create kind 0x47): flames, glows, smoke and sparks the zone places.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectSite {
    pub name: [u8; 4],
    /// The create op's kind byte.
    pub kind: u8,
    /// The create op's position, engine frame (y up).
    pub position: [f32; 3],
}

/// Every non-light type-5 generator of one zone file (evidence for which
/// props carry a flame or glow; re901's lamp review).
pub fn effect_sites(bytes: &[u8]) -> Result<Vec<EffectSite>, String> {
    let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in records.iter().filter(|r| r.declared & 0x7f == 5) {
        let payload = bytes
            .get(r.payload_at()..r.offset + r.region())
            .unwrap_or(&[]);
        let Ok(program) = formats::effect::parse_type5_program(payload) else {
            continue;
        };
        let Some(first) = program.sections[1].commands.first() else {
            continue;
        };
        let Ok((create, _)) = crate::original_emote_particle::create(first.data) else {
            continue;
        };
        if create.kind() == 0x47 {
            continue;
        }
        let [x, y, z] = create.position();
        out.push(EffectSite {
            name: r.tag,
            kind: create.kind(),
            position: [x, -y, z],
        });
    }
    Ok(out)
}

/// Every placement of one zone file with its model's bounds: the literal
/// MMB models, or the encoded ones through `decoder`.
pub fn zone_props(
    bytes: &[u8],
    decoder: Option<&formats::mmb_encoded::Decoder>,
) -> Result<Vec<Prop>, String> {
    let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let encoded = !formats::mmb::encoded_records(bytes, &records)
        .map_err(|e| e.to_string())?
        .is_empty();
    let models = match (encoded, decoder) {
        (true, Some(decoder)) => decoder.collect(bytes, &records),
        _ => formats::mmb::collect_from_container(bytes, &records),
    }
    .map_err(|e| e.to_string())?;
    let mut bounds: BTreeMap<[u8; 16], ([f32; 3], [f32; 3])> = BTreeMap::new();
    for (_, _, model) in &models {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for v in model
            .pieces
            .iter()
            .flat_map(|p| &p.models)
            .flat_map(|m| &m.vertices)
        {
            lo = lo.min(Vec3::from(v.position));
            hi = hi.max(Vec3::from(v.position));
        }
        if lo.x <= hi.x {
            // A later model with the same id wins (as the zone assembly).
            bounds.insert(model.model_name, (lo.to_array(), hi.to_array()));
        }
    }
    let placements =
        formats::mzb::collect_from_container(bytes, &records).map_err(|e| e.to_string())?;
    Ok(placements
        .into_iter()
        .flat_map(|(_, _, mzb)| mzb.objects)
        .map(|object| Prop {
            bounds: bounds.get(&object.id).copied(),
            object,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(name: &str) -> [u8; 16] {
        let mut id = [b' '; 16];
        id[..name.len()].copy_from_slice(name.as_bytes());
        id
    }

    fn prop(name: &str, at: [f32; 3], yaw: f32) -> Prop {
        Prop {
            object: MzbObject {
                id: id(name),
                translation: [at[0], -at[1], at[2]],
                rotation: [0., yaw, 0.],
                scale: [1.; 3],
                extra: [0.; 4],
                refs: Vec::new(),
            },
            bounds: Some(([-0.1, -0.6, -0.4], [0.1, 0.3, 0.])),
        }
    }

    fn owned(at: [f32; 3]) -> Light {
        Light {
            name: *b"pl01",
            position: at,
            range: 6.,
            strength: 8.,
            rgb: [0xbc, 0x80, 0x1c],
            curve: Some(0),
        }
    }

    #[test]
    fn the_reviewed_table_names_lamps_and_drops_doubtful_names() {
        let table = parse_table(LAMPS).unwrap();
        assert!(table.len() > 150, "{}", table.len());
        for (yes, kind) in [
            ("obj_light", LampKind::Lamp),
            ("lamp_dai", LampKind::Lamp),
            ("tr_fire2", LampKind::Torch),
            ("nor_kagaribi", LampKind::Brazier),
            ("shokudai01_m", LampKind::Candle),
            ("ts_tourou_m", LampKind::Lamp),
            ("k_lamp5", LampKind::Glow),
            // re901 additions the word rule missed.
            ("lump", LampKind::Lamp),
            ("ramp01", LampKind::Lamp),
            ("tochi1", LampKind::Torch),
            ("firewood", LampKind::Brazier),
        ] {
            assert_eq!(lamp_kind(&id(yes)), Some(kind), "{yes}");
        }
        for no in [
            // Reviewed and dropped.
            "light_kabe",
            "lamp_rope",
            "lightrope",
            "todai_light_m",
            // Never listed.
            "lighthouse",
            "fireroom",
            "door01",
            "be_turo_ed01",
            "_plant_01",
        ] {
            assert!(!lamp_like(&id(no)), "{no}");
        }
        assert_eq!(table.get("light_kabe"), Some(&None), "listed as none");
        assert!(parse_table("lamp\tlamp\n").is_err(), "no reason");
        assert!(parse_table("lamp\tsun\tbright\n").is_err(), "unknown kind");
        assert!(parse_table("a\tlamp\tx\na\tnone\ty\n").is_err(), "twice");
    }

    #[test]
    fn dark_sconces_copy_their_owned_twin_and_lit_ones_are_left_alone() {
        let zone = Zone {
            // Each owned light 1.5 units in front of a sconce facing +z
            // (yaw 0: model -z).
            lights: vec![owned([0., 2.2, -1.5]), owned([20., 2.2, -1.5])],
            curves: vec![super::super::Curve {
                name: *b"pttm",
                keys: vec![(0., 1.), (1., 1.)],
            }],
            engine: Vec::new(),
        };
        let props = vec![
            prop("obj_light", [0., 2., 0.], 0.),
            prop("obj_light", [20., 2., 0.], 0.),
            // A dark sconce turned half round: its light goes to +z.
            prop("obj_light", [40., 2., 0.], std::f32::consts::PI),
            // A second, a level-of-detail copy in the same spot: one light.
            prop("obj_light", [40., 2., 0.], std::f32::consts::PI),
            prop("door01", [60., 0., 0.], 0.),
        ];
        let engine = engine_lights(&zone, &props);
        assert_eq!(engine.len(), 1, "{engine:?}");
        let e = engine[0];
        assert_eq!(e.source, EngineSource::SameModel);
        assert_eq!(e.light.name, ENGINE_NAME);
        assert_eq!(e.model, id("obj_light"));
        let p = Vec3::from(e.light.position);
        assert!(p.distance(Vec3::new(40., 2.2, 1.5)) < 1e-3, "{p}");
        assert_eq!(
            (e.light.range, e.light.strength, e.light.rgb, e.light.curve),
            (6., 8., [0xbc, 0x80, 0x1c], Some(0))
        );
    }

    #[test]
    fn a_lamp_model_without_owned_lights_takes_its_kind_on_top() {
        let zone = Zone {
            lights: vec![owned([500., 0., 0.])],
            curves: vec![super::super::Curve {
                name: *b"pttm",
                keys: vec![(0., 1.), (1., 1.)],
            }],
            engine: Vec::new(),
        };
        let mut big = prop("lamp_m", [0., 0., 30.], 0.);
        big.bounds = Some(([-5., -20., -5.], [5., 0., 5.]));
        let props = vec![
            prop("k_lamp5", [10., 1., 0.], 0.),
            prop("tr_fire", [20., 1., 0.], 0.),
            big,
            prop("lamp", [499., 0., 0.], 0.),
            prop("light_kabe", [40., 1., 0.], 0.),
        ];
        let engine = engine_lights(&zone, &props);
        assert_eq!(
            engine.len(),
            2,
            "too big, next to an owned light, not a lamp: {engine:?}"
        );
        let (glow, torch) = (engine[0], engine[1]);
        assert_eq!(glow.source, EngineSource::KindDefault);
        // Top centre (model y -0.6 is the top, y down) and a little above.
        let p = Vec3::from(glow.light.position);
        assert!(
            p.distance(Vec3::new(10., 1. + 0.6 + ABOVE_TOP, -0.2)) < 1e-4,
            "{p}"
        );
        // A glow takes the zone's own colour; a torch its kind's.
        assert_eq!(glow.light.rgb, [0xbc, 0x80, 0x1c]);
        assert_eq!((glow.light.range, glow.light.strength), (6., 5.));
        let t = LampKind::Torch.light(None);
        assert_eq!(
            (torch.light.rgb, torch.light.range, torch.light.strength),
            (t.rgb, t.range, t.strength)
        );
        assert_eq!(t.rgb, [0xbe, 0x78, 0x2d]);
        assert_eq!(torch.light.curve, Some(0), "the zone's own lamp schedule");
        assert_eq!(LampKind::Glow.light(None).rgb, GLOW_RGB);
    }
}
