//! re866: an opt-in, content-addressed memo of decoded registry bodies for
//! the offline geometry checks (`--check-areas`, `--check-content`), which
//! read the same area creature rigs and Puppetmaster assemblies for many
//! catalog rows. Off unless [`enable`] is called; play never calls it, so a
//! running game decodes exactly as before.
//!
//! The key is the complete input of the decode and its checks (every byte
//! of the file plus the identity/profile it is checked against), compared
//! byte for byte on a hit, never only by a hash. Every caller still reads
//! its files and applies its byte budgets; only a repeated decode of
//! identical bytes, already checked in this process, is skipped. A failed
//! decode is not remembered.
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

static ENABLED: AtomicBool = AtomicBool::new(false);

/// Turns the memo on for the rest of the process.
pub fn enable() {
    ENABLED.store(true, Ordering::SeqCst);
}

pub(crate) fn enabled() -> bool {
    ENABLED.load(Ordering::SeqCst)
}

/// The entries of one hash slot: each complete key and its decoded value.
type Slot<T> = Vec<(Arc<[u8]>, Arc<T>)>;

/// One kind of memoized decode.
pub(crate) struct Memo<T> {
    entries: Mutex<HashMap<u64, Slot<T>>>,
}

impl<T> Memo<T> {
    pub(crate) fn new() -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
        }
    }

    /// `make()`'s value for the input `key`: decoded and checked once per
    /// distinct key while the memo is enabled, on every call otherwise.
    pub(crate) fn get_or(
        &self,
        key: &[u8],
        make: impl FnOnce() -> Result<T, String>,
    ) -> Result<Arc<T>, String> {
        if !enabled() {
            return make().map(Arc::new);
        }
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        key.hash(&mut hasher);
        let slot = hasher.finish();
        if let Some(found) = self.find(slot, key) {
            return Ok(found);
        }
        let value = Arc::new(make()?);
        let mut entries = self.entries.lock().unwrap();
        let bucket = entries.entry(slot).or_default();
        if let Some((_, found)) = bucket.iter().find(|(k, _)| &k[..] == key) {
            return Ok(found.clone());
        }
        bucket.push((Arc::from(key), value.clone()));
        Ok(value)
    }

    fn find(&self, slot: u64, key: &[u8]) -> Option<Arc<T>> {
        let entries = self.entries.lock().unwrap();
        entries
            .get(&slot)?
            .iter()
            .find(|(k, _)| &k[..] == key)
            .map(|(_, v)| v.clone())
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.entries.lock().unwrap().values().map(Vec::len).sum()
    }
}

/// The memo key of a file checked against one 64-bit identity (and an
/// optional 16-bit profile): the identity, profile and every byte.
pub(crate) fn key(identity: u64, profile: Option<u16>, bytes: &[u8]) -> Vec<u8> {
    let mut key = Vec::with_capacity(bytes.len() + 11);
    key.extend_from_slice(&identity.to_le_bytes());
    match profile {
        Some(p) => {
            key.push(1);
            key.extend_from_slice(&p.to_le_bytes());
        }
        None => key.push(0),
    }
    key.extend_from_slice(bytes);
    key
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// The memo is process-global state; one test exercises both modes in
    /// order so no other test of this crate sees it enabled midway.
    #[test]
    fn decodes_once_per_identical_input_and_never_remembers_failures() {
        let memo = Memo::<usize>::new();
        let calls = AtomicUsize::new(0);
        let decode = |bytes: &[u8]| {
            calls.fetch_add(1, Ordering::SeqCst);
            if bytes.is_empty() {
                Err("empty".to_owned())
            } else {
                Ok(bytes.len())
            }
        };
        assert!(!enabled());
        let a = key(7, None, b"abc");
        assert_eq!(*memo.get_or(&a, || decode(b"abc")).unwrap(), 3);
        assert_eq!(*memo.get_or(&a, || decode(b"abc")).unwrap(), 3);
        assert_eq!((calls.load(Ordering::SeqCst), memo.len()), (2, 0));

        enable();
        calls.store(0, Ordering::SeqCst);
        assert_eq!(*memo.get_or(&a, || decode(b"abc")).unwrap(), 3);
        assert_eq!(*memo.get_or(&a, || decode(b"abc")).unwrap(), 3);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        // Another identity, profile or byte is another input.
        for other in [
            key(8, None, b"abc"),
            key(7, Some(0), b"abc"),
            key(7, None, b"abd"),
        ] {
            memo.get_or(&other, || decode(b"abc")).unwrap();
        }
        assert_eq!((calls.load(Ordering::SeqCst), memo.len()), (4, 4));
        let empty = key(7, None, b"");
        assert!(memo.get_or(&empty, || decode(b"")).is_err());
        assert!(memo.get_or(&empty, || decode(b"")).is_err());
        assert_eq!((calls.load(Ordering::SeqCst), memo.len()), (6, 4));
        ENABLED.store(false, Ordering::SeqCst);
    }
}
