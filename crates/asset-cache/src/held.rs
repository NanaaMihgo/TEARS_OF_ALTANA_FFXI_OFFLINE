//! A payload that stays in its cache file until something asks for it.
//!
//! The effect caches hold every sound, mesh and picture of every action in
//! the game, gigabytes decoded, of which one session shows a handful. A cache
//! read from a file ([`reading`]) decodes and checks each payload once, notes
//! where in the file it stands and lets it go; the first use reads that place
//! again and keeps it. A payload made in memory (a bake, a test, bytes
//! decoded without a file) is simply held.
use std::{
    cell::RefCell,
    fs::File,
    ops::Deref,
    sync::{Arc, OnceLock},
};

/// The file being decoded on this thread and the bytes read from it.
struct Reading {
    file: Arc<File>,
    base: usize,
    len: usize,
}
thread_local! {
    static READING: RefCell<Option<Reading>> = const { RefCell::new(None) };
}

/// Run `decode` over `bytes`, the whole content of `file`: payloads made in
/// it from slices of `bytes` can be let go and read again.
pub(crate) fn reading<R>(file: File, bytes: &[u8], decode: impl FnOnce() -> R) -> R {
    struct End;
    impl Drop for End {
        fn drop(&mut self) {
            READING.with(|r| *r.borrow_mut() = None);
        }
    }
    READING.with(|r| {
        *r.borrow_mut() = Some(Reading {
            file: Arc::new(file),
            base: bytes.as_ptr() as usize,
            len: bytes.len(),
        })
    });
    let _end = End;
    decode()
}

/// Where a payload stands in its file, and how its bytes are read.
struct Place<T> {
    file: Arc<File>,
    at: u64,
    len: usize,
    decode: fn(&[u8]) -> Result<Arc<T>, String>,
}
impl<T> Clone for Place<T> {
    fn clone(&self) -> Self {
        Self {
            file: self.file.clone(),
            ..*self
        }
    }
}
impl<T> Place<T> {
    fn read(&self) -> Result<Arc<T>, String> {
        let mut bytes = vec![0; self.len];
        read_at(&self.file, &mut bytes, self.at).map_err(|e| e.to_string())?;
        (self.decode)(&bytes)
    }
}
#[cfg(unix)]
fn read_at(file: &File, bytes: &mut [u8], at: u64) -> std::io::Result<()> {
    std::os::unix::fs::FileExt::read_exact_at(file, bytes, at)
}
#[cfg(windows)]
fn read_at(file: &File, mut bytes: &mut [u8], mut at: u64) -> std::io::Result<()> {
    use std::os::windows::fs::FileExt;
    while !bytes.is_empty() {
        let n = file.seek_read(bytes, at)?;
        if n == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        bytes = &mut bytes[n..];
        at += n as u64;
    }
    Ok(())
}

/// A shared payload, perhaps still in its file.
pub struct Held<T> {
    value: OnceLock<Arc<T>>,
    place: Option<Place<T>>,
}
impl<T> Held<T> {
    pub fn new(value: T) -> Self {
        Arc::new(value).into()
    }
    /// The payload `value`, which `decode` gives from `bytes`: with a place
    /// in the file being read, where there is one.
    pub(crate) fn from_bytes(
        bytes: &[u8],
        value: Arc<T>,
        decode: fn(&[u8]) -> Result<Arc<T>, String>,
    ) -> Self {
        let place = READING.with(|r| {
            let r = r.borrow();
            let r = r.as_ref()?;
            let at = (bytes.as_ptr() as usize).checked_sub(r.base)?;
            (at.checked_add(bytes.len())? <= r.len).then(|| Place {
                file: r.file.clone(),
                at: at as u64,
                len: bytes.len(),
                decode,
            })
        });
        Self {
            value: OnceLock::from(value),
            place,
        }
    }
    /// Let the payload go if its file has it.
    pub(crate) fn let_go(&mut self) {
        if self.place.is_some() {
            self.value = OnceLock::new();
        }
    }
    /// Whether the payload is still in its file (it was checked when the
    /// file was read).
    pub(crate) fn in_file(&self) -> bool {
        self.value.get().is_none()
    }
    /// The payload, read now if it is still in its file.
    pub fn shared(&self) -> &Arc<T> {
        self.value.get_or_init(|| {
            let place = self.place.as_ref().expect("a payload or its place");
            // The file was read whole and checked when the game started and
            // is still open: only a failing disk comes here.
            place
                .read()
                .unwrap_or_else(|e| panic!("effect cache unreadable since it was checked: {e}"))
        })
    }
    /// The payload to change (a bake); it has no place in a file any more.
    pub(crate) fn make_mut(&mut self) -> &mut T
    where
        T: Clone,
    {
        self.shared();
        self.place = None;
        Arc::make_mut(self.value.get_mut().unwrap())
    }
}
impl<T> From<Arc<T>> for Held<T> {
    fn from(value: Arc<T>) -> Self {
        Self {
            value: OnceLock::from(value),
            place: None,
        }
    }
}
impl<T> Clone for Held<T> {
    fn clone(&self) -> Self {
        Self {
            value: self.value.clone(),
            place: self.place.clone(),
        }
    }
}
impl<T> Deref for Held<T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.shared()
    }
}
impl<T> AsRef<T> for Held<T> {
    fn as_ref(&self) -> &T {
        self.shared()
    }
}
impl<T: std::fmt::Debug> std::fmt::Debug for Held<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.shared().fmt(f)
    }
}
impl<T: PartialEq> PartialEq for Held<T> {
    fn eq(&self, other: &Self) -> bool {
        let same_place = match (&self.place, &other.place) {
            (Some(a), Some(b)) => Arc::ptr_eq(&a.file, &b.file) && (a.at, a.len) == (b.at, b.len),
            _ => false,
        };
        same_place || Arc::ptr_eq(self.shared(), other.shared()) || **self == **other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(b: &[u8]) -> Result<Arc<Vec<u8>>, String> {
        Ok(Arc::new(b.to_vec()))
    }

    #[test]
    fn a_payload_let_go_is_read_from_its_place_again() {
        let path = std::env::temp_dir().join(format!("toa-held-{}", std::process::id()));
        let whole: Vec<u8> = (0..=255).collect();
        std::fs::write(&path, &whole).unwrap();
        let file = File::open(&path).unwrap();
        let (mut placed, mut strange) = reading(file, &whole, || {
            let elsewhere = whole[40..60].to_vec();
            (
                Held::from_bytes(&whole[40..60], bytes(&whole[40..60]).unwrap(), bytes),
                Held::from_bytes(&elsewhere, bytes(&elsewhere).unwrap(), bytes),
            )
        });
        let before = placed.clone();
        placed.let_go();
        strange.let_go();
        assert!(placed.in_file() && !strange.in_file() && !before.in_file());
        assert_eq!(placed, before);
        assert_eq!(**placed.shared(), whole[40..60]);
        assert!(!placed.in_file());
        assert_eq!(placed, strange);
        // Outside a file's reading nothing has a place.
        let mut plain = Held::from_bytes(&whole[..4], bytes(&whole[..4]).unwrap(), bytes);
        plain.let_go();
        assert!(!plain.in_file());
        std::fs::remove_file(path).unwrap();
    }
}
