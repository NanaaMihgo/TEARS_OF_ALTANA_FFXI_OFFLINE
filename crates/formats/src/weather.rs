//! Owned area weather folders and time-of-day environment records.
//! Behavior follows the plain-language owned-weather specification. Unknown
//! environment fields remain in the raw record instead of being assigned a
//! guessed rendering meaning.
use std::collections::BTreeMap;

pub const TAGS: [[u8; 4]; 20] = [
    *b"fine", *b"suny", *b"clod", *b"mist", *b"dryw", *b"heat", *b"rain", *b"squl", *b"dust",
    *b"sand", *b"wind", *b"stom", *b"snow", *b"bliz", *b"thdr", *b"bolt", *b"aura", *b"ligt",
    *b"fogd", *b"dark",
];
pub const ALTERNATE_TAGS: [[u8; 4]; 20] = [
    *b"fin1", *b"sun1", *b"clo1", *b"mis1", *b"dry1", *b"hea1", *b"rai1", *b"squ1", *b"dus1",
    *b"san1", *b"win1", *b"sto1", *b"sno1", *b"bli1", *b"thd1", *b"bol1", *b"aur1", *b"lig1",
    *b"fog1", *b"dar1",
];
pub const RECORD_BYTES: usize = 172;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub minute: u16,
    pub raw: [u8; RECORD_BYTES],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub folders: BTreeMap<[u8; 4], Vec<Record>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightGroup {
    pub direct: [f32; 3],
    pub secondary: [f32; 3],
    /// Toward-light vector in the engine's Y-up frame (source stores a ray).
    pub direction: Option<[f32; 3]>,
    pub ambient: [f32; 3],
    pub fog: [f32; 3],
    pub near: f32,
    pub far: f32,
    /// The group's light intensity factor (record float 0x24 actor / 0x44
    /// world): the engine multiplies the group's directional light colour
    /// by it; ambient is not scaled (SPEC-event-mmb-light-intensity-depth-
    /// offset §1, SPEC-world-actor-light-intensity). Blended linearly like
    /// the colours.
    pub intensity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub lights: [LightGroup; 2],
    pub background: [f32; 3],
    pub sky_enabled: bool,
    pub sky_colors: [[f32; 3]; 8],
    pub sky_elevations: [f32; 8],
}

/// A record colour: bytes R, G, B in memory order, each / 255 (re734: the
/// client's record install reads byte +0 as red; SPEC-weather-night-
/// lighting-re734 §6 corrects the earlier B, G, R reading).
fn color(raw: &[u8], at: usize) -> [f32; 3] {
    [raw[at], raw[at + 1], raw[at + 2]].map(|v| f32::from(v) / 255.)
}
fn float(raw: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(raw[at..at + 4].try_into().unwrap())
}
fn unit(v: [f32; 3]) -> Option<[f32; 3]> {
    let n = v.iter().map(|c| c * c).sum::<f32>().sqrt();
    (n.is_finite() && n > 1e-6).then(|| v.map(|c| c / n))
}

impl Record {
    pub fn sample(&self) -> Result<Sample, String> {
        if self.minute >= 1440 {
            return Err("weather time outside one day".into());
        }
        let raw = &self.raw;
        let directional = u32::from_le_bytes(raw[..4].try_into().unwrap()) & 1 != 0;
        let lights = [0x0c, 0x2c].map(|at| LightGroup {
            direct: color(raw, at),
            secondary: if directional {
                [0.; 3]
            } else {
                color(raw, at + 4)
            },
            direction: directional
                .then(|| {
                    unit([
                        -(raw[at + 4] as i8 as f32),
                        raw[at + 5] as i8 as f32,
                        -(raw[at + 6] as i8 as f32),
                    ])
                })
                .flatten(),
            ambient: color(raw, at + 8),
            fog: color(raw, at + 12),
            far: float(raw, at + 16),
            near: float(raw, at + 20),
            intensity: float(raw, at + 24),
        });
        if lights.iter().any(|l| {
            !l.near.is_finite()
                || !l.far.is_finite()
                // The owned census spans 1..=2; a negative factor would make
                // a negative light colour, which no consumer admits.
                || !(l.intensity.is_finite() && l.intensity >= 0.)
                || (directional && l.direction.is_none())
        }) {
            return Err("invalid owned weather lighting or fog".into());
        }
        let sky_enabled = raw[0x5e] > 2;
        let sky_elevations = std::array::from_fn(|i| float(raw, 0x8c + i * 4));
        if sky_enabled
            && (sky_elevations
                .iter()
                .any(|e| !e.is_finite() || !(0. ..=1.).contains(e))
                || sky_elevations.windows(2).any(|p| p[0] > p[1]))
        {
            return Err("invalid owned sky elevation stops".into());
        }
        Ok(Sample {
            lights,
            background: color(raw, 0x4c),
            sky_enabled,
            sky_colors: std::array::from_fn(|i| color(raw, 0x6c + i * 4)),
            sky_elevations,
        })
    }
}

impl Sample {
    /// Interpolate already validated environments, for time-of-day records
    /// and an explicitly timed selected-weather transition.
    pub fn mix(self, other: Self, amount: f32) -> Self {
        let a = amount.clamp(0., 1.);
        let scalar = |x: f32, y: f32| x + (y - x) * a;
        let rgb = |x: [f32; 3], y: [f32; 3]| std::array::from_fn(|i| scalar(x[i], y[i]));
        Self {
            lights: std::array::from_fn(|i| {
                let (x, y) = (self.lights[i], other.lights[i]);
                LightGroup {
                    direct: rgb(x.direct, y.direct),
                    secondary: rgb(x.secondary, y.secondary),
                    direction: match (x.direction, y.direction) {
                        (Some(x), Some(y)) => unit(rgb(x, y)).or(Some(x)),
                        (x, y) => {
                            if a < 0.5 {
                                x
                            } else {
                                y
                            }
                        }
                    },
                    ambient: rgb(x.ambient, y.ambient),
                    fog: rgb(x.fog, y.fog),
                    near: scalar(x.near, y.near),
                    far: scalar(x.far, y.far),
                    intensity: scalar(x.intensity, y.intensity),
                }
            }),
            background: rgb(self.background, other.background),
            sky_enabled: if a < 0.5 {
                self.sky_enabled
            } else {
                other.sky_enabled
            },
            sky_colors: std::array::from_fn(|i| rgb(self.sky_colors[i], other.sky_colors[i])),
            sky_elevations: std::array::from_fn(|i| {
                scalar(self.sky_elevations[i], other.sky_elevations[i])
            }),
        }
    }
}

impl Area {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        Self::parse_under(bytes, b"weat")
    }

    /// A named environment folder's weather records: `tag/<weather>/HHMM`
    /// (for example an area file's `ev10`, the environment its sub-area
    /// slot makes current; private SPEC-event-host-state §6.4). The same
    /// record rules as the zone's `weat` folder apply.
    pub fn parse_environment(bytes: &[u8], tag: &[u8; 4]) -> Result<Self, String> {
        Self::parse_under(bytes, tag)
    }

    fn parse_under(bytes: &[u8], root: &[u8; 4]) -> Result<Self, String> {
        let chunks = crate::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
        let mut folders = Vec::new();
        let mut out = Self::default();
        for chunk in chunks {
            match chunk.declared & 0x7f {
                1 => folders.push(chunk.tag),
                0 => {
                    folders.pop();
                }
                0x2f => {
                    let Some(at) = folders.iter().rposition(|t| t == root) else {
                        continue;
                    };
                    let Some(tag) = folders.get(at + 1) else {
                        continue;
                    };
                    if !TAGS.contains(tag) && !ALTERNATE_TAGS.contains(tag) {
                        continue;
                    }
                    if !chunk.tag.iter().all(u8::is_ascii_digit) {
                        continue;
                    }
                    let n = chunk.tag.map(|b| u16::from(b - b'0'));
                    let (hour, minute) = (n[0] * 10 + n[1], n[2] * 10 + n[3]);
                    if hour >= 24 || minute >= 60 {
                        return Err("invalid weather HHMM tag".into());
                    }
                    let end = chunk
                        .payload_at()
                        .checked_add(RECORD_BYTES)
                        .ok_or("weather record overflow")?;
                    if end > chunk.offset + chunk.region() {
                        return Err("truncated weather record".into());
                    }
                    let record = Record {
                        minute: hour * 60 + minute,
                        raw: bytes
                            .get(chunk.payload_at()..end)
                            .ok_or("truncated weather payload")?
                            .try_into()
                            .unwrap(),
                    };
                    record.sample()?;
                    out.folders.entry(*tag).or_default().push(record);
                }
                _ => {}
            }
        }
        for records in out.folders.values_mut() {
            // Stable ordering retains equal-time records in resource order;
            // the owned nearest-time search keeps its first equal candidate.
            records.sort_by_key(|r| r.minute);
        }
        if out.folders.is_empty() {
            return Err("area has no ordinary weather records".into());
        }
        Ok(out)
    }

    /// Selected weather with the client's suny fallback. Weather scheduling and
    /// alternate-area selection belong to the host, not this reader.
    pub fn sample(&self, weather: u8, alternate: bool, minute: f32) -> Result<Sample, String> {
        if !minute.is_finite() {
            return Err("nonfinite weather time".into());
        }
        let tags = if alternate { &ALTERNATE_TAGS } else { &TAGS };
        let tag = tags
            .get(usize::from(weather))
            .ok_or("weather id outside owned table")?;
        let records = self
            .folders
            .get(tag)
            .or_else(|| self.folders.get(b"suny"))
            .ok_or("weather folder and suny fallback absent")?;
        if records.is_empty() {
            return Err("empty weather folder".into());
        }
        let time = minute.rem_euclid(1440.);
        let upper = records.partition_point(|r| f32::from(r.minute) <= time);
        let lower = if upper == 0 {
            records.len() - 1
        } else {
            upper - 1
        };
        let lower = records.partition_point(|r| r.minute < records[lower].minute);
        let upper = upper % records.len();
        let a = f32::from(records[lower].minute);
        let mut b = f32::from(records[upper].minute);
        let mut time = time;
        if upper <= lower {
            b += 1440.;
        }
        if time < a {
            time += 1440.;
        }
        Ok(records[lower]
            .sample()?
            .mix(records[upper].sample()?, (time - a) / (b - a)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn record(minute: u16, tint: u8) -> Record {
        let mut raw = [0; RECORD_BYTES];
        for at in [0x0c, 0x2c] {
            raw[at..at + 16].fill(tint);
            raw[at + 16..at + 20].copy_from_slice(&100f32.to_le_bytes());
            raw[at + 20..at + 24].copy_from_slice(&10f32.to_le_bytes());
        }
        Record { minute, raw }
    }

    #[test]
    fn weather_times_wrap_midnight_and_missing_folders_use_suny() {
        let area = Area {
            folders: BTreeMap::from([(*b"suny", vec![record(300, 0), record(1260, 255)])]),
        };
        let midnight = area.sample(6, false, 60.).unwrap();
        assert!((midnight.lights[1].fog[0] - 0.5).abs() < 1e-6);
        assert_eq!(area.sample(1, false, 300.).unwrap().lights[1].fog, [0.; 3]);
        assert_eq!(area.sample(1, false, 1260.).unwrap().lights[1].fog, [1.; 3]);
        assert_eq!(area.sample(6, false, 1500.).unwrap(), midnight);
        assert!(area.sample(20, false, 0.).is_err());
        assert!(area.sample(1, false, f32::NAN).is_err());
    }

    #[test]
    fn equal_time_weather_records_keep_the_first_resource_candidate() {
        let area = Area {
            folders: BTreeMap::from([(
                *b"suny",
                vec![
                    record(300, 0),
                    record(720, 100),
                    record(720, 200),
                    record(1080, 255),
                ],
            )]),
        };
        assert_eq!(
            area.sample(1, false, 720.).unwrap().lights[1].fog,
            [100. / 255.; 3]
        );
        let halfway = area.sample(1, false, 900.).unwrap().lights[1].fog[0];
        assert!((halfway - 177.5 / 255.).abs() < 1e-6);
    }

    #[test]
    fn light_intensity_reads_group_float_0x24_and_0x44_and_blends_linearly() {
        // SPEC-event-mmb-light-intensity-depth-offset §1.1/§1.3.
        let mut a = record(300, 0);
        a.raw[0x24..0x28].copy_from_slice(&0.5f32.to_le_bytes());
        a.raw[0x44..0x48].copy_from_slice(&1.25f32.to_le_bytes());
        let mut b = record(900, 0);
        b.raw[0x44..0x48].copy_from_slice(&0.25f32.to_le_bytes());
        let (a, b) = (a.sample().unwrap(), b.sample().unwrap());
        assert_eq!(a.lights[0].intensity, 0.5);
        assert_eq!(a.lights[1].intensity, 1.25);
        assert_eq!(a.mix(b, 0.25).lights[1].intensity, 1.);
        let mut bad = record(300, 0);
        bad.raw[0x44..0x48].copy_from_slice(&f32::INFINITY.to_le_bytes());
        assert!(bad.sample().is_err());
        // A negative factor would light negatively; it is refused.
        let mut negative = record(300, 0);
        negative.raw[0x24..0x28].copy_from_slice(&(-0.5f32).to_le_bytes());
        assert!(negative.sample().is_err());
    }

    #[test]
    fn weather_rejects_nonfinite_records_and_converts_source_direction() {
        let mut r = record(0, 0);
        r.raw[0] = 1;
        r.raw[0x11] = 127;
        r.raw[0x31] = 127;
        assert_eq!(r.sample().unwrap().lights[1].direction, Some([0., 1., 0.]));
        r.raw[0x3c..0x40].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(r.sample().is_err());
    }

    #[test]
    fn finite_unordered_indoor_fog_is_preserved_for_the_renderer() {
        let mut r = record(720, 0);
        r.raw[0x3c..0x40].copy_from_slice(&0f32.to_le_bytes());
        r.raw[0x40..0x44].copy_from_slice(&168.3f32.to_le_bytes());
        let light = r.sample().unwrap().lights[1];
        assert_eq!((light.far, light.near), (0., 168.3));
        assert_eq!(r.raw[0x40..0x44], 168.3f32.to_le_bytes());
    }

    #[test]
    fn owned_weather_records_select_rain_suny_and_midnight() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = crate::ftable::FileTables::open(root).unwrap();
        for zone in [230, 235, 241, 126, 125] {
            let file = tables.resolve(zone + 100).unwrap();
            let bytes = std::fs::read(crate::ftable::FileTables::path_for(root, &file)).unwrap();
            let area = Area::parse(&bytes).unwrap_or_else(|e| panic!("zone {zone}: {e}"));
            assert!(area.folders.contains_key(b"suny"));
            for weather in [1, 3, 6] {
                for minute in [0., 300., 1020., 1050., 1080., 1260., 1439.] {
                    let sample = area.sample(weather, false, minute).unwrap();
                    assert!(sample.lights.iter().all(|l| l.far > l.near));
                }
            }
        }
    }
}
