//! re856: process-wide caches that belong to a playing session. Each is read
//! on first use, as the `OnceLock`s they replace were, but Return to Title
//! releases them ([`SessionCache::release`]) so the title holds no world
//! data and the next world reads them again. A failed read is remembered
//! until the release (one attempt per session, never one per frame).
use std::sync::{Arc, Mutex};

pub struct SessionCache<T> {
    slot: Mutex<Option<Option<Arc<T>>>>,
}

impl<T> SessionCache<T> {
    pub const fn new() -> Self {
        Self {
            slot: Mutex::new(None),
        }
    }
    /// The cached value, reading it with `load` when the session has not
    /// tried yet. `load` runs under the cache's lock, so two threads never
    /// read the same file at once.
    pub fn get_or_load(&self, load: impl FnOnce() -> Option<T>) -> Option<Arc<T>> {
        let mut slot = self.slot.lock().unwrap_or_else(|e| e.into_inner());
        slot.get_or_insert_with(|| load().map(Arc::new)).clone()
    }
    /// Forget the value (and a failed read). Holders of an `Arc` keep theirs
    /// until they drop it. Returns whether anything was cached.
    pub fn release(&self) -> bool {
        self.slot
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .is_some()
    }
    /// Whether a read (successful or not) is cached.
    pub fn is_loaded(&self) -> bool {
        self.slot
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
    }
}

impl<T> Default for SessionCache<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_once_per_session_and_again_after_a_release() {
        let cache = SessionCache::<u32>::new();
        let mut reads = 0;
        assert!(!cache.is_loaded());
        assert_eq!(
            cache
                .get_or_load(|| {
                    reads += 1;
                    Some(7)
                })
                .as_deref(),
            Some(&7)
        );
        let held = cache.get_or_load(|| unreachable!("read once")).unwrap();
        assert!(cache.release());
        assert!(!cache.is_loaded());
        assert_eq!(*held, 7, "a holder keeps its value past the release");
        assert_eq!(
            cache
                .get_or_load(|| {
                    reads += 1;
                    Some(8)
                })
                .as_deref(),
            Some(&8)
        );
        assert_eq!(reads, 2);
    }

    #[test]
    fn a_failed_read_is_not_retried_until_the_release() {
        let cache = SessionCache::<u32>::new();
        assert_eq!(cache.get_or_load(|| None), None);
        assert_eq!(cache.get_or_load(|| unreachable!("not retried")), None);
        assert!(cache.release());
        assert_eq!(cache.get_or_load(|| Some(1)).as_deref(), Some(&1));
        assert!(cache.release());
        assert!(!cache.release());
    }
}
