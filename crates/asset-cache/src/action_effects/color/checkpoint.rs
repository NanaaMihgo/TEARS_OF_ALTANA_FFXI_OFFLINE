//! Candidate-only snapshot of independent actor-color tasks. Does not prove
//! host actor lifetime or authorize publication into a restored scene.
use super::*;
const MAGIC: &[u8; 8] = b"ACTCLR01";
const LIMIT: usize = 1024 * 1024;
fn u32s(out: &mut Vec<u8>, v: u32) {
    out.extend(v.to_le_bytes());
}
fn u64s(out: &mut Vec<u8>, v: u64) {
    out.extend(v.to_le_bytes());
}
fn life(out: &mut Vec<u8>, v: ActorHandle) {
    u32s(out, v.entity);
    u64s(out, v.generation);
}
fn owner(out: &mut Vec<u8>, v: Owner) {
    u64s(out, v.instance);
    out.extend(v.task.to_le_bytes());
}
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}
fn valid_drive(d: &Drive) -> bool {
    d.origin.instance != 0
        && d.initial_time.is_finite()
        && d.remaining.is_finite()
        && (-524288.0..=524272.0).contains(&d.initial_time)
        && d.initial_time.fract() == 0.
        && if d.blocked || d.initial_time <= 0. {
            d.remaining == d.initial_time
        } else {
            d.remaining > 0. && d.remaining <= d.initial_time
        }
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).ok_or("color checkpoint overflow")?;
        let b = self
            .bytes
            .get(self.at..end)
            .ok_or("truncated color checkpoint")?;
        self.at = end;
        Ok(b)
    }
    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn life(&mut self) -> Result<ActorHandle, String> {
        let actor = ActorHandle {
            entity: self.u32()?,
            generation: self.u64()?,
        };
        if actor.generation == 0 {
            return Err("invalid color life".into());
        }
        Ok(actor)
    }
    fn owner(&mut self) -> Result<Owner, String> {
        let owner = Owner {
            instance: self.u64()?,
            task: self.u16()?,
        };
        if owner.instance == 0 {
            return Err("invalid color owner".into());
        }
        Ok(owner)
    }
    fn float(&mut self) -> Result<f32, String> {
        let value = f32::from_bits(self.u32()?);
        if !value.is_finite() {
            return Err("nonfinite color time".into());
        }
        Ok(value)
    }
}
/// Encode all actor colors and currently retained mode0 drives exactly.
pub fn encode(book: &Book) -> Result<Vec<u8>, String> {
    if book.actors.len() > MAX_ACTORS || book.drives.len() > book.actors.len() {
        return Err("color actor bound exceeded".into());
    }
    let mut out = Vec::new();
    out.extend(MAGIC);
    u32s(&mut out, book.actors.len() as u32);
    for (&key, state) in &book.actors {
        if key.generation == 0
            || state
                .locks
                .as_ref()
                .is_some_and(|v| v.len() > MAX_LOCKS || v.iter().any(|o| o.instance == 0))
        {
            return Err("invalid color actor".into());
        }
        life(&mut out, key);
        u32s(&mut out, state.color);
        match &state.locks {
            None => out.push(0),
            Some(locks) => {
                out.push(1);
                out.push(locks.len() as u8);
                for &o in locks {
                    owner(&mut out, o);
                }
            }
        }
    }
    u32s(&mut out, book.drives.len() as u32);
    for (&key, drive) in &book.drives {
        if !book.actors.contains_key(&key) || !valid_drive(drive) {
            return Err("invalid color drive".into());
        }
        life(&mut out, key);
        owner(&mut out, drive.origin);
        u32s(&mut out, drive.initial_color);
        u32s(&mut out, drive.target_color);
        u32s(&mut out, drive.initial_time.to_bits());
        u32s(&mut out, drive.remaining.to_bits());
        out.push(u8::from(drive.blocked));
    }
    if out.len() > LIMIT - 32 {
        return Err("color checkpoint exceeds bound".into());
    }
    let digest = crate::external_decode::sha256(&out);
    out.extend(digest);
    Ok(out)
}
/// Decode all-or-nothing. The caller must match every life and scene epoch.
pub fn decode(bytes: &[u8]) -> Result<Book, String> {
    if bytes.len() < 48 || bytes.len() > LIMIT {
        return Err("invalid color checkpoint extent".into());
    }
    let end = bytes.len() - 32;
    if crate::external_decode::sha256(&bytes[..end]) != bytes[end..] {
        return Err("color checkpoint checksum mismatch".into());
    }
    let mut r = Reader {
        bytes: &bytes[..end],
        at: 0,
    };
    if r.take(8)? != MAGIC {
        return Err("unsupported color checkpoint".into());
    }
    let count = r.u32()? as usize;
    if count > MAX_ACTORS {
        return Err("color actor bound exceeded".into());
    }
    let mut book = Book::default();
    for _ in 0..count {
        let key = r.life()?;
        let color = r.u32()?;
        let locks = match r.byte()? {
            0 => None,
            1 => {
                let n = usize::from(r.byte()?);
                if n > MAX_LOCKS {
                    return Err("color lock bound exceeded".into());
                }
                let mut locks = BTreeSet::new();
                for _ in 0..n {
                    if !locks.insert(r.owner()?) {
                        return Err("duplicate color lock".into());
                    }
                }
                Some(locks)
            }
            _ => return Err("invalid color lock state".into()),
        };
        if book.actors.insert(key, Actor { color, locks }).is_some() {
            return Err("duplicate color actor".into());
        }
    }
    let count = r.u32()? as usize;
    if count > book.actors.len() {
        return Err("color drive bound exceeded".into());
    }
    for _ in 0..count {
        let key = r.life()?;
        let origin = r.owner()?;
        let initial_color = r.u32()?;
        let target_color = r.u32()?;
        let initial_time = r.float()?;
        let remaining = r.float()?;
        let blocked = match r.byte()? {
            0 => false,
            1 => true,
            _ => return Err("invalid color blocked state".into()),
        };
        let drive = Drive {
            origin,
            initial_color,
            target_color,
            initial_time,
            remaining,
            blocked,
        };
        if !book.actors.contains_key(&key)
            || !valid_drive(&drive)
            || book.drives.insert(key, drive).is_some()
        {
            return Err("invalid color drive owner".into());
        }
    }
    if r.at != r.bytes.len() {
        return Err("trailing color checkpoint bytes".into());
    }
    Ok(book)
}
/// Restrict a candidate to the supplied actor lives and one admitted action.
/// Unknown concurrent owners must be captured by a broader scene component.
pub fn validate_for(book: &Book, instance: u64, lives: &[ActorHandle]) -> Result<(), String> {
    if instance == 0
        || book.actors.keys().any(|actor| !lives.contains(actor))
        || book
            .drives
            .values()
            .any(|drive| drive.origin.instance != instance)
        || book.actors.values().any(|actor| {
            actor
                .locks
                .as_ref()
                .is_some_and(|locks| locks.iter().any(|owner| owner.instance != instance))
        })
    {
        return Err("color checkpoint has foreign life or owner".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn color_checkpoint_preserves_live_drive_locks_and_paused_resume() {
        let actor = ActorHandle {
            entity: 3,
            generation: 9,
        };
        let origin = Owner {
            instance: 4,
            task: 2,
        };
        let mut a = Book::default();
        a.register(actor, 0x80808080).unwrap();
        a.set_locks(actor, Some(&[])).unwrap();
        a.begin(origin, actor, 0x800080ff, 30, 1.).unwrap();
        a.advance(11.).unwrap();
        let bytes = encode(&a).unwrap();
        let mut b = decode(&bytes).unwrap();
        assert_eq!(encode(&b).unwrap(), bytes);
        b.advance(0.).unwrap();
        assert_eq!(a.color(actor), b.color(actor));
        for _ in 0..21 {
            a.advance(1.).unwrap();
            b.advance(1.).unwrap();
            assert_eq!(a.color(actor), b.color(actor));
            assert_eq!(a.active(actor), b.active(actor));
        }
        let mut damaged = bytes;
        damaged[15] ^= 1;
        assert!(decode(&damaged).is_err());
    }
    #[test]
    fn color_checkpoint_rejects_forged_unreachable_timer() {
        let actor = ActorHandle {
            entity: 4,
            generation: 5,
        };
        let mut book = Book::default();
        book.register(actor, 0x80808080).unwrap();
        book.set_locks(actor, Some(&[])).unwrap();
        book.begin(
            Owner {
                instance: 7,
                task: 0,
            },
            actor,
            0x800080ff,
            30,
            1.,
        )
        .unwrap();
        let mut bytes = encode(&book).unwrap();
        bytes[68..72].copy_from_slice(&(-1f32).to_bits().to_le_bytes());
        let end = bytes.len() - 32;
        let digest = crate::external_decode::sha256(&bytes[..end]);
        bytes[end..].copy_from_slice(&digest);
        assert!(decode(&bytes).is_err());
    }
}
