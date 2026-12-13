//! Single flight and spacing of „Environments abrufen“: one read at a time, none within
//! [`SPACING`] of the previous one's start. A stale or faulty panel can therefore neither
//! run two reads at once nor repeat one in a loop.
use super::{BUSY, TOO_SOON};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

pub(super) const SPACING: Duration = Duration::from_secs(10);

struct State {
    running: bool,
    /// When the last admitted read started; a refused call does not move it.
    last_start: Option<Instant>,
}

pub(super) struct Gate(Mutex<State>);

/// An admitted read. Dropping it — also while a panic unwinds — ends the single flight.
pub(super) struct Running<'a>(&'a Gate);

impl Gate {
    pub(super) const fn new() -> Self {
        Self(Mutex::new(State {
            running: false,
            last_start: None,
        }))
    }

    /// The state holds two plain values and every critical section leaves them consistent,
    /// so a poisoned lock is taken over rather than turned into a permanent refusal.
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Check and claim under one lock: of two simultaneous calls exactly one is admitted.
    pub(super) fn enter(&self, now: Instant) -> Result<Running<'_>, String> {
        let mut state = self.state();
        if state.running {
            return Err(BUSY.into());
        }
        // A clock that did not advance (`now` before the last start) counts as too soon.
        if state
            .last_start
            .is_some_and(|last| now.saturating_duration_since(last) < SPACING)
        {
            return Err(TOO_SOON.into());
        }
        state.running = true;
        state.last_start = Some(now);
        Ok(Running(self))
    }
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.state().running = false;
    }
}
