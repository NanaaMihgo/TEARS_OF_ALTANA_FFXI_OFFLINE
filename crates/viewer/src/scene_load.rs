//! One bounded CPU preparation job. GPU upload/publication stays on the window thread.
use std::sync::{
    atomic::{AtomicBool, AtomicU8, Ordering},
    mpsc, Arc,
};
use std::thread::JoinHandle;

// Native content preparation currently passes bounded Authority/Checkpoint
// values through several validated construction layers. The retained-cache
// integration reproduced an overflow on this real worker's default 2MiB stack.
// Reserve the same 8MiB used by the authority's native construction checks;
// results remain boxed by the caller and only one world load runs at a time.
const WORKER_STACK_BYTES: usize = 8 * 1024 * 1024;
#[derive(Clone)]
pub struct Progress {
    cancelled: Arc<AtomicBool>,
    stage: Arc<AtomicU8>,
}
impl Progress {
    pub fn check(&self) -> Result<(), String> {
        if self.cancelled.load(Ordering::Acquire) {
            Err("World load cancelled.".into())
        } else {
            Ok(())
        }
    }
    pub fn preparing(&self) {
        self.stage.store(1, Ordering::Release);
    }
}
pub struct Job<T> {
    receiver: mpsc::Receiver<Result<T, String>>,
    handle: JoinHandle<()>,
    progress: Progress,
}
impl<T: Send + 'static> Job<T> {
    pub fn spawn(
        work: impl FnOnce(Progress) -> Result<T, String> + Send + 'static,
    ) -> Result<Self, String> {
        let progress = Progress {
            cancelled: Arc::new(AtomicBool::new(false)),
            stage: Arc::new(AtomicU8::new(0)),
        };
        let worker = progress.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        let handle = std::thread::Builder::new()
            .name("world-preparation".into())
            .stack_size(WORKER_STACK_BYTES)
            .spawn(move || {
                let result = work(worker);
                let _ = sender.send(result);
            })
            .map_err(|e| format!("Start world loader: {e}"))?;
        Ok(Self {
            receiver,
            handle,
            progress,
        })
    }
    pub fn cancel(&self) {
        self.progress.cancelled.store(true, Ordering::Release);
    }
    pub fn cancelled(&self) -> bool {
        self.progress.cancelled.load(Ordering::Acquire)
    }
    /// re896: the worker's stage: 0 reading and decoding, 1 preparing.
    pub fn stage(&self) -> u8 {
        self.progress.stage.load(Ordering::Acquire)
    }
    pub fn label(&self) -> &'static str {
        if self.cancelled() {
            "Cancelling world load…"
        } else if self.progress.stage.load(Ordering::Acquire) == 0 {
            "Reading and decoding world…"
        } else {
            "Preparing collision and character…"
        }
    }
    // A finished worker guarantees no blocking join or preparation on this thread.
    pub fn ready(&self) -> bool {
        self.handle.is_finished()
    }
    pub fn finish(self) -> Result<T, String> {
        if !self.ready() {
            return Err("World loader is still running.".into());
        }
        self.receiver
            .try_recv()
            .map_err(|_| "World loader stopped without a result.".to_string())?
    }
}
impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.progress.cancelled.store(true, Ordering::Release);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn progress_cancel_and_result_do_not_block_dispatch() {
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let job = Job::spawn(move |progress| {
            progress.preparing();
            started_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            progress.check()?;
            Ok(42)
        })
        .unwrap();
        started_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap();
        assert!(!job.ready());
        assert!(job.label().contains("Preparing"));
        job.cancel();
        assert!(job.cancelled());
        release_tx.send(()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while !job.ready() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(job.finish().unwrap_err().contains("cancelled"));
    }
    #[test]
    fn completion_and_panics_are_terminal() {
        for panic in [false, true] {
            let job = Job::spawn(move |_| {
                if panic {
                    panic!("loader fixture");
                }
                Ok(42)
            })
            .unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            while !job.ready() {
                assert!(std::time::Instant::now() < deadline);
                std::thread::yield_now();
            }
            if panic {
                assert!(job.finish().is_err());
            } else {
                assert_eq!(job.finish().unwrap(), 42);
            }
        }
    }
}
