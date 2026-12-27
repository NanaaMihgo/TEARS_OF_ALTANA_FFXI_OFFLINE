//! Exact owned mono-voice state plus already-submitted, not-yet-played samples.
//! Queued contributions are captured at the original mix; they are never
//! reconstructed by rewinding a current gain, envelope or looping cursor.
use super::{Pool, Voice, VoiceId, FULL_CONTROL};
use std::collections::{BTreeMap, BTreeSet};
const MAGIC: &[u8; 8] = b"AUDVOC01";
pub const MAX_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_VOICES: usize = 64;
pub const MAX_QUEUED_FRAMES: usize = 48_000;
pub const MAX_PCM_SAMPLES: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PcmIdentity {
    pub sha256: [u8; 32],
    pub frames: u64,
    pub loop_start: Option<u64>,
}
impl PcmIdentity {
    pub(crate) fn of(samples: &[i16], loop_start: Option<usize>) -> Self {
        let mut bytes = Vec::with_capacity(samples.len() * 2 + 24);
        bytes.extend(b"owned-mono-pcm-v1");
        bytes.extend((samples.len() as u64).to_le_bytes());
        bytes.extend(
            loop_start
                .map(|n| n as u64)
                .unwrap_or(u64::MAX)
                .to_le_bytes(),
        );
        for sample in samples {
            bytes.extend(sample.to_le_bytes());
        }
        Self {
            sha256: sha256(&bytes),
            frames: samples.len() as u64,
            loop_start: loop_start.map(|n| n as u64),
        }
    }
    fn validate(self) -> Result<(), String> {
        if self.frames == 0
            || self.frames > MAX_PCM_SAMPLES as u64
            || self.loop_start.is_some_and(|frame| frame >= self.frames)
        {
            return Err("invalid checkpoint PCM extent/loop".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cursor {
    frame: u64,
    gain: f32,
    volume: i64,
    envelope: Option<(u32, i64)>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub(crate) id: VoiceId,
    pub(crate) pcm: PcmIdentity,
    pub(crate) cursor: Option<Cursor>,
    pub(crate) queued: Vec<i16>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub(crate) stream: u64,
    pub(crate) revision: u64,
    pub(crate) rate: u32,
    pub(crate) envelope_ns: u32,
    pub(crate) master: u8,
    pub(crate) queued_master: Vec<u8>,
    pub(crate) rows: Vec<Row>,
}
impl Snapshot {
    pub fn stream(&self) -> u64 {
        self.stream
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn rate(&self) -> u32 {
        self.rate
    }
    pub fn queued_frames(&self) -> usize {
        self.queued_master.len()
    }
    pub fn voices(&self) -> impl Iterator<Item = (VoiceId, PcmIdentity)> + '_ {
        self.rows.iter().map(|row| (row.id, row.pcm))
    }
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.stream == 0
            || self.revision == 0
            || self.rate != 48000
            || self.envelope_ns >= 16_000_000
            || self.master > 100
            || self.rows.len() > MAX_VOICES
            || self.queued_frames() > MAX_QUEUED_FRAMES
            || self.queued_master.iter().any(|gain| *gain > 100)
            || self.rows.windows(2).any(|pair| pair[0].id >= pair[1].id)
        {
            return Err("invalid owned voice snapshot bounds".into());
        }
        let mut pcm_samples = 0u64;
        for row in &self.rows {
            VoiceId::from_value(row.id.value())?;
            row.pcm.validate()?;
            pcm_samples = pcm_samples
                .checked_add(row.pcm.frames)
                .filter(|n| *n <= MAX_PCM_SAMPLES as u64)
                .ok_or("voice snapshot PCM resource census exceeds memory bound")?;
            if row.queued.len() > self.queued_frames()
                || row.cursor.is_none() && row.queued.is_empty()
            {
                return Err("invalid queued voice extent".into());
            }
            if let Some(cursor) = &row.cursor {
                if cursor.frame >= row.pcm.frames
                    || !cursor.gain.is_finite()
                    || !(0. ..=1.).contains(&cursor.gain)
                    || !(0..=FULL_CONTROL).contains(&cursor.volume)
                {
                    return Err("invalid owned voice cursor/gain".into());
                }
                if let Some((remaining, step)) = cursor.envelope {
                    let end = i128::from(cursor.volume) + i128::from(remaining) * i128::from(step);
                    if remaining == 0
                        || !(-FULL_CONTROL..=FULL_CONTROL).contains(&step)
                        || !(0..=i128::from(FULL_CONTROL)).contains(&end)
                    {
                        return Err("invalid owned voice envelope".into());
                    }
                }
            }
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let size = 44usize
            .checked_add(self.queued_frames())
            .and_then(|n| {
                self.rows
                    .iter()
                    .try_fold(n, |sum, row| sum.checked_add(92 + row.queued.len() * 2))
            })
            .and_then(|n| n.checked_add(32))
            .filter(|n| *n <= MAX_BYTES)
            .ok_or("voice snapshot exceeds byte bound")?;
        let mut bytes = Vec::with_capacity(size);
        bytes.extend(MAGIC);
        bytes.extend(self.stream.to_le_bytes());
        bytes.extend(self.revision.to_le_bytes());
        bytes.extend(self.rate.to_le_bytes());
        bytes.extend(self.envelope_ns.to_le_bytes());
        bytes.extend((self.queued_frames() as u32).to_le_bytes());
        bytes.extend((self.rows.len() as u32).to_le_bytes());
        bytes.extend([self.master, 0, 0, 0]);
        bytes.extend(&self.queued_master);
        for row in &self.rows {
            bytes.extend(row.id.value().to_le_bytes());
            bytes.extend(row.pcm.sha256);
            bytes.extend(row.pcm.frames.to_le_bytes());
            bytes.extend(row.pcm.loop_start.unwrap_or(u64::MAX).to_le_bytes());
            match &row.cursor {
                None => {
                    bytes.extend([0; 4]);
                    bytes.extend([0; 32]);
                }
                Some(cursor) => {
                    bytes.extend([1, u8::from(cursor.envelope.is_some()), 0, 0]);
                    bytes.extend(cursor.frame.to_le_bytes());
                    bytes.extend(cursor.gain.to_bits().to_le_bytes());
                    bytes.extend(cursor.volume.to_le_bytes());
                    bytes.extend(cursor.envelope.map_or(0, |pair| pair.0).to_le_bytes());
                    bytes.extend(cursor.envelope.map_or(0, |pair| pair.1).to_le_bytes());
                }
            }
            bytes.extend((row.queued.len() as u32).to_le_bytes());
            for sample in &row.queued {
                bytes.extend(sample.to_le_bytes());
            }
        }
        if bytes.len() + 32 != size {
            return Err("internal voice snapshot size mismatch".into());
        }
        let digest = sha256(&bytes);
        bytes.extend(digest);
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 76 || bytes.len() > MAX_BYTES {
            return Err("invalid voice snapshot extent".into());
        }
        let end = bytes.len() - 32;
        if sha256(&bytes[..end]) != bytes[end..] {
            return Err("voice snapshot checksum mismatch".into());
        }
        let mut reader = Reader {
            bytes: &bytes[..end],
            at: 0,
        };
        if reader.take(8)? != MAGIC {
            return Err("unsupported voice snapshot".into());
        }
        let stream = reader.u64()?;
        let revision = reader.u64()?;
        let rate = reader.u32()?;
        let envelope_ns = reader.u32()?;
        let frames = reader.u32()? as usize;
        let count = reader.u32()? as usize;
        let master = reader.take(4)?;
        if frames > MAX_QUEUED_FRAMES
            || count > MAX_VOICES
            || master[1..] != [0; 3]
            || 44 + frames + count * 92 > end
        {
            return Err("invalid voice snapshot section extents".into());
        }
        let master = master[0];
        let queued_master = reader.take(frames)?.to_vec();
        let mut rows = Vec::with_capacity(count);
        for _ in 0..count {
            let id = VoiceId::from_value(reader.u32()?)?;
            let sha256 = reader.take(32)?.try_into().unwrap();
            let frames = reader.u64()?;
            let loop_start = match reader.u64()? {
                u64::MAX => None,
                n => Some(n),
            };
            let flags: [u8; 4] = reader.take(4)?.try_into().unwrap();
            let frame = reader.u64()?;
            let gain = f32::from_bits(reader.u32()?);
            let volume = reader.i64()?;
            let remaining = reader.u32()?;
            let step = reader.i64()?;
            let cursor = match flags {
                [0, 0, 0, 0]
                    if frame == 0
                        && gain.to_bits() == 0
                        && volume == 0
                        && remaining == 0
                        && step == 0 =>
                {
                    None
                }
                [1, flag @ (0 | 1), 0, 0] if flag == 1 || remaining == 0 && step == 0 => {
                    Some(Cursor {
                        frame,
                        gain,
                        volume,
                        envelope: (flag == 1).then_some((remaining, step)),
                    })
                }
                _ => return Err("invalid voice snapshot flags".into()),
            };
            let queued_len = reader.u32()? as usize;
            if queued_len > queued_master.len() || queued_len * 2 > reader.bytes.len() - reader.at {
                return Err("invalid queued voice PCM extent".into());
            }
            let mut queued = Vec::with_capacity(queued_len);
            for _ in 0..queued_len {
                queued.push(i16::from_le_bytes(reader.take(2)?.try_into().unwrap()));
            }
            rows.push(Row {
                id,
                pcm: PcmIdentity {
                    sha256,
                    frames,
                    loop_start,
                },
                cursor,
                queued,
            });
        }
        if reader.at != reader.bytes.len() {
            return Err("trailing voice snapshot data".into());
        }
        let result = Self {
            stream,
            revision,
            rate,
            envelope_ns,
            master,
            queued_master,
            rows,
        };
        result.validate()?;
        Ok(result)
    }
}
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).ok_or("voice decode overflow")?;
        let result = self
            .bytes
            .get(self.at..end)
            .ok_or("truncated voice snapshot")?;
        self.at = end;
        Ok(result)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn i64(&mut self) -> Result<i64, String> {
        Ok(i64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
}
pub struct RestoreResource {
    pub saved: VoiceId,
    pub samples: Vec<i16>,
    pub loop_start: Option<usize>,
}
pub(crate) struct Prepared {
    pub(crate) snapshot: Snapshot,
    pub(crate) resources: BTreeMap<VoiceId, RestoreResource>,
}
impl Prepared {
    pub(crate) fn new(snapshot: Snapshot, resources: Vec<RestoreResource>) -> Result<Self, String> {
        snapshot.validate()?;
        if resources.len() != snapshot.rows.len() {
            return Err("voice resource census mismatch".into());
        }
        let mut total = 0usize;
        let mut joined = BTreeMap::new();
        for resource in resources {
            total = total
                .checked_add(resource.samples.len())
                .filter(|n| *n <= MAX_PCM_SAMPLES)
                .ok_or("restored voice PCM exceeds aggregate memory bound")?;
            let row = snapshot
                .rows
                .iter()
                .find(|row| row.id == resource.saved)
                .ok_or("unmatched voice resource")?;
            if PcmIdentity::of(&resource.samples, resource.loop_start) != row.pcm
                || joined.insert(resource.saved, resource).is_some()
            {
                return Err("voice PCM identity mismatch".into());
            }
        }
        Ok(Self {
            snapshot,
            resources: joined,
        })
    }
    pub(crate) fn pool(
        mut self,
        mapping: &[(VoiceId, VoiceId)],
    ) -> Result<(Pool, Snapshot), String> {
        if mapping.len() != self.snapshot.rows.len()
            || mapping
                .iter()
                .map(|pair| pair.1)
                .collect::<BTreeSet<_>>()
                .len()
                != mapping.len()
        {
            return Err("invalid fresh voice mapping".into());
        }
        let mut pool = Pool::default();
        for row in &mut self.snapshot.rows {
            let fresh = mapping
                .iter()
                .find(|pair| pair.0 == row.id)
                .ok_or("unmapped saved voice")?
                .1;
            let resource = self
                .resources
                .remove(&row.id)
                .ok_or("missing restored PCM")?;
            VoiceId::from_value(fresh.value())?;
            row.id = fresh;
            if let Some(cursor) = &row.cursor {
                pool.voices.insert(
                    fresh,
                    Voice {
                        samples: resource.samples,
                        frame: cursor.frame as usize,
                        loop_start: resource.loop_start,
                        gain: cursor.gain,
                        pan: 0.,
                        volume: cursor.volume,
                        envelope: cursor.envelope,
                        identity: Some(row.pcm),
                    },
                );
            }
        }
        self.snapshot.rows.sort_by_key(|row| row.id);
        Ok((pool, self.snapshot))
    }
}
impl Pool {
    pub(crate) fn checkpoint_rows(&mut self) -> BTreeMap<VoiceId, Row> {
        self.voices
            .iter_mut()
            .map(|(id, voice)| {
                if voice.identity.is_none() {
                    voice.identity = Some(PcmIdentity::of(&voice.samples, voice.loop_start));
                }
                (
                    *id,
                    Row {
                        id: *id,
                        pcm: voice.identity.unwrap(),
                        cursor: Some(Cursor {
                            frame: voice.frame as u64,
                            gain: voice.gain,
                            volume: voice.volume,
                            envelope: voice.envelope,
                        }),
                        queued: Vec::new(),
                    },
                )
            })
            .collect()
    }
    pub(crate) fn contributions(
        &mut self,
        frames: usize,
    ) -> BTreeMap<VoiceId, (PcmIdentity, Vec<i16>)> {
        self.voices
            .iter_mut()
            .map(|(id, voice)| {
                if voice.identity.is_none() {
                    voice.identity = Some(PcmIdentity::of(&voice.samples, voice.loop_start));
                }
                let audible = if voice.loop_start.is_some() {
                    frames
                } else {
                    frames.min(voice.samples.len() - voice.frame)
                };
                let samples = (0..audible)
                    .map(|offset| {
                        let sample = f64::from(
                            voice
                                .index_after(offset)
                                .map_or(0, |index| voice.samples[index]),
                        );
                        (sample * f64::from(voice.gain) * voice.volume.max(0) as f64
                            / FULL_CONTROL as f64) as i16
                    })
                    .collect();
                (*id, (voice.identity.unwrap(), samples))
            })
            .collect()
    }
}

// SHA256 copied from this project's own asset-cache::external_decode helper;
// keeping the audio crate free of asset/converter dependencies.
fn sha256(bytes: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut data = bytes.to_vec();
    data.push(0x80);
    while data.len() % 64 != 56 {
        data.push(0);
    }
    data.extend(((bytes.len() as u64) * 8).to_be_bytes());
    for block in data.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (w, word) in w.iter_mut().zip(block.as_chunks::<4>().0) {
            *w = u32::from_be_bytes(*word);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 32];
    for (o, x) in out.as_chunks_mut::<4>().0.iter_mut().zip(h) {
        *o = x.to_be_bytes();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voices::Command;
    fn snapshot(pool: &mut Pool) -> Snapshot {
        Snapshot {
            stream: 11,
            revision: 7,
            rate: 48000,
            envelope_ns: 3_123_456,
            master: 35,
            queued_master: vec![35; 3],
            rows: pool
                .checkpoint_rows()
                .into_values()
                .map(|mut row| {
                    row.queued = vec![10, -20, 30];
                    row
                })
                .collect(),
        }
    }
    fn pool() -> Pool {
        let mut result = Pool::default();
        result.command(Command::Start(
            VoiceId(1),
            vec![10, 20, 30, 40, 50, 60],
            Some(2),
            0.75,
        ));
        result.advance(5);
        result.command(Command::Stop(VoiceId(1), 30));
        result.tick();
        result
    }
    #[test]
    fn fire_voice_snapshot_preserves_loop_partial_cursor_and_exact_signed_fade() {
        let mut warm = pool();
        let captured = snapshot(&mut warm);
        let bytes = captured.encode().unwrap();
        assert_eq!(Snapshot::decode(&bytes).unwrap(), captured);
        let prepared = Prepared::new(
            captured.clone(),
            vec![RestoreResource {
                saved: VoiceId(1),
                samples: vec![10, 20, 30, 40, 50, 60],
                loop_start: Some(2),
            }],
        )
        .unwrap();
        let (mut cold, rebound) = prepared.pool(&[(VoiceId(1), VoiceId(19))]).unwrap();
        assert_eq!(rebound.rows[0].queued, [10, -20, 30]);
        assert_eq!(rebound.rows[0].id, VoiceId(19));
        for frames in [1, 2, 511, 0, 9, 1024] {
            assert_eq!(
                (0..520).map(|n| warm.sample(n)).collect::<Vec<_>>(),
                (0..520).map(|n| cold.sample(n)).collect::<Vec<_>>()
            );
            warm.advance(frames);
            cold.advance(frames);
            warm.tick();
            cold.tick();
        }
        for _ in 0..30 {
            warm.tick();
            cold.tick();
        }
        assert_eq!(warm.ids().count(), 0);
        assert_eq!(cold.ids().count(), 0);
        assert!(Prepared::new(
            captured,
            vec![RestoreResource {
                saved: VoiceId(1),
                samples: vec![10, 20, 30, 40, 50, 61],
                loop_start: Some(2)
            }]
        )
        .is_err());
    }
    #[test]
    fn fire_voice_snapshot_codec_rejects_corruption_bounds_and_invalid_state() {
        let source = snapshot(&mut pool());
        let bytes = source.encode().unwrap();
        for end in 0..bytes.len() {
            assert!(Snapshot::decode(&bytes[..end]).is_err());
        }
        for at in 0..bytes.len() {
            let mut changed = bytes.clone();
            changed[at] ^= 1;
            assert!(Snapshot::decode(&changed).is_err(), "changed byte {at}");
        }
        for at in [32, 36] {
            let mut changed = bytes.clone();
            changed[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
            let end = changed.len() - 32;
            let digest = sha256(&changed[..end]);
            changed[end..].copy_from_slice(&digest);
            assert!(Snapshot::decode(&changed).is_err());
        }
        let mut bad = source.clone();
        bad.rows[0].cursor.as_mut().unwrap().frame = bad.rows[0].pcm.frames;
        assert!(bad.encode().is_err());
        let mut bad = source.clone();
        bad.rows[0].cursor.as_mut().unwrap().gain = f32::NAN;
        assert!(bad.encode().is_err());
        let mut bad = source.clone();
        bad.rows[0].cursor.as_mut().unwrap().envelope = Some((u32::MAX, i64::MAX));
        assert!(bad.encode().is_err());
        let mut bad = source.clone();
        bad.rows[0].queued.resize(4, 0);
        assert!(bad.encode().is_err());
        let mut bad = source;
        bad.rows.push(bad.rows[0].clone());
        assert!(bad.encode().is_err());
    }
    #[test]
    fn fire_voice_pcm_identity_binds_actual_samples_extent_and_loop() {
        assert_eq!(
            sha256(b"abc"),
            [
                0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae,
                0x22, 0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61,
                0xf2, 0x00, 0x15, 0xad
            ]
        );
        let base = PcmIdentity::of(&[1, 2, 3], Some(1));
        assert_ne!(base, PcmIdentity::of(&[1, 2, 4], Some(1)));
        assert_ne!(base, PcmIdentity::of(&[1, 2, 3], Some(2)));
        assert_ne!(base, PcmIdentity::of(&[1, 2, 3, 0], Some(1)));
    }
}
