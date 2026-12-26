//! What both places need to copy many files: a few threads, and how far they are.
use super::{stop_if_cancelled, Move, Phase, Progress};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_millis(100);

/// Tells the panel now and then how many bytes are copied.
pub(super) struct Meter<'a> {
    job: &'a Move<'a>,
    total: u64,
    copied: AtomicU64,
    shown: Mutex<Instant>,
}

impl<'a> Meter<'a> {
    pub(super) fn new(job: &'a Move<'a>, total: u64) -> Self {
        let meter = Self {
            job,
            total,
            copied: AtomicU64::new(0),
            shown: Mutex::new(Instant::now()),
        };
        meter.show(0);
        meter
    }

    pub(super) fn add(&self, bytes: u64) {
        let copied = self.copied.fetch_add(bytes, Ordering::Relaxed) + bytes;
        if let Ok(mut shown) = self.shown.try_lock() {
            if shown.elapsed() >= EVERY {
                *shown = Instant::now();
                self.show(copied);
            }
        }
    }

    fn show(&self, copied: u64) {
        (self.job.progress)(Progress {
            phase: Phase::Copying,
            copied,
            total: self.total,
        });
    }
}

/// Does `work` for every item, on a few threads, until one fails or the move is cancelled.
pub(super) fn each<T: Sync>(
    job: &Move,
    items: &[T],
    work: impl Fn(&T) -> Result<(), String> + Sync,
) -> Result<(), String> {
    let next = AtomicUsize::new(0);
    let failed: Mutex<Option<String>> = Mutex::new(None);
    let stopped = AtomicBool::new(false);
    let threads = std::thread::available_parallelism().map_or(4, |count| count.get().clamp(2, 8));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while !stopped.load(Ordering::Relaxed) {
                    let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) else {
                        return;
                    };
                    if let Err(error) = stop_if_cancelled(job).and_then(|()| work(item)) {
                        stopped.store(true, Ordering::Relaxed);
                        failed
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .get_or_insert(error);
                        return;
                    }
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap_or_else(PoisonError::into_inner);
    failed.map_or(Ok(()), Err)
}
