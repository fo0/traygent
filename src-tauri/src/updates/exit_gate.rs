//! The gate between an app update's exit and everything that exit would cut short (#203).
//!
//! The installer starts and Traygent exits moments after the last idle check. The update
//! closes the gate **first** and judges idleness **then** ([`Closing::if_idle`]); a session
//! start, an agent CLI update, a sign-in and a profile sync hold a [`Pass`] for as long as
//! they run. Both sides decide under one lock, so in every interleaving one sees the other: a
//! pass taken before keeps the gate open ([`ExitGate::try_close`]), one asked for afterwards
//! is refused.
use super::auto::{idle, Activity};
use crate::i18n::Text;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// A user action refused because Traygent is about to exit for its update.
pub const EXITING: Text = Text::new(
    "Traygent is restarting for an update. Please try again in a moment.",
    "Traygent startet für ein Update neu. Bitte gleich noch einmal versuchen.",
);

#[derive(Default)]
struct State {
    closed: bool,
    passes: usize,
}

/// One per process; open until an update closes it.
pub struct ExitGate(Mutex<State>);

/// Held by one running operation; an automatic install cannot close the gate meanwhile.
#[must_use]
pub struct Pass<'a>(&'a ExitGate);

/// The closed gate. Dropping it opens the gate again, so every way an install ends without
/// an exit does. One at a time: the update task's own busy flag sees to it.
#[must_use]
pub struct Closing<'a>(&'a ExitGate);

impl ExitGate {
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Self {
        Self(Mutex::new(State {
            closed: false,
            passes: 0,
        }))
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Registers an operation, or refuses it with [`EXITING`] while the gate is closed.
    pub fn enter(&self) -> Result<Pass<'_>, Text> {
        let mut state = self.lock();
        if state.closed {
            return Err(EXITING);
        }
        state.passes += 1;
        Ok(Pass(self))
    }

    /// The automatic install: closes the gate, or `None` while an operation runs.
    pub fn try_close(&self) -> Option<Closing<'_>> {
        let mut state = self.lock();
        if state.passes > 0 {
            return None;
        }
        state.closed = true;
        Some(Closing(self))
    }

    /// „Installieren“: closes the gate at once. The user's click does not wait for what
    /// already runs, but nothing new may begin.
    pub fn close(&self) -> Closing<'_> {
        self.lock().closed = true;
        Closing(self)
    }
}

impl Drop for Pass<'_> {
    fn drop(&mut self) {
        self.0.lock().passes -= 1;
    }
}

impl<'a> Closing<'a> {
    /// The final idle check: `activity` must be read after the gate closed, so it also shows
    /// what an operation that just ended left behind. `None`, with the gate open again, while
    /// the app is not idle.
    pub fn if_idle(self, activity: &Activity) -> Option<Closing<'a>> {
        idle(activity).then_some(self)
    }

    /// The installer runs and the app exits: the gate stays closed until the process ends.
    pub fn stay_closed(self) {
        std::mem::forget(self);
    }
}

impl Drop for Closing<'_> {
    fn drop(&mut self) {
        self.0.lock().closed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Barrier;

    /// The automatic install's last step with nothing but the gate in its way.
    fn idle_close(gate: &ExitGate) -> Option<Closing<'_>> {
        gate.try_close()?.if_idle(&Activity::default())
    }

    #[test]
    fn a_running_operation_defers_the_install_and_the_gate_opens_again() {
        let gate = ExitGate::new();
        let first = gate.enter().unwrap();
        let second = gate.enter().unwrap();
        assert!(idle_close(&gate).is_none());
        drop(first);
        assert!(idle_close(&gate).is_none(), "one still runs");
        assert!(gate.enter().is_ok(), "a deferred install refuses nothing");
        drop(second);
        assert!(idle_close(&gate).is_some());
    }

    #[test]
    fn an_app_that_is_not_idle_opens_the_gate_again() {
        let gate = ExitGate::new();
        let activity = Activity {
            popup_visible: true,
            ..Activity::default()
        };
        assert!(gate.try_close().unwrap().if_idle(&activity).is_none());
        assert!(gate.enter().is_ok());
    }

    #[test]
    fn a_closed_gate_refuses_until_the_install_failed() {
        let gate = ExitGate::new();
        let closing = gate.try_close().unwrap();
        assert_eq!(
            gate.enter().err().map(String::from).as_deref(),
            Some(EXITING.get())
        );
        let closing = closing.if_idle(&Activity::default()).expect("idle");
        assert!(gate.enter().is_err(), "recording and staging run");
        // The attempt could not be recorded, or the installer did not start.
        drop(closing);
        assert!(gate.enter().is_ok());
    }

    #[test]
    fn a_started_installer_keeps_the_gate_closed() {
        let gate = ExitGate::new();
        idle_close(&gate).expect("idle").stay_closed();
        assert!(gate.enter().is_err());
    }

    #[test]
    fn a_manual_install_waits_for_nothing_but_lets_nothing_new_begin() {
        let gate = ExitGate::new();
        let running = gate.enter().unwrap();
        let closing = gate.close();
        assert!(gate.enter().is_err());
        drop(running);
        assert!(gate.enter().is_err(), "an operation's end opens nothing");
        drop(closing);
        assert!(gate.enter().is_ok());
    }

    /// Every order of both sides' steps: the operation enters, then ends; the update closes
    /// the gate, then judges. An operation never runs once the update decided to exit.
    #[test]
    fn no_interleaving_lets_an_operation_run_into_the_exit() {
        #[derive(Clone, Copy, Debug)]
        enum Step {
            Enter,
            End,
            Close,
            Judge,
        }
        use Step::{Close, End, Enter, Judge};
        let orders = [
            [Enter, End, Close, Judge],
            [Enter, Close, End, Judge],
            [Enter, Close, Judge, End],
            [Close, Enter, End, Judge],
            [Close, Enter, Judge, End],
            [Close, Judge, Enter, End],
        ];
        for order in orders {
            let gate = ExitGate::new();
            let (mut pass, mut closing, mut exits) = (None, None, false);
            let (mut ran, mut judged) = (false, false);
            for step in order {
                match step {
                    Enter => {
                        pass = gate.enter().ok();
                        ran = pass.is_some();
                    }
                    End => pass = None,
                    Close => closing = gate.try_close(),
                    Judge => {
                        judged = true;
                        let idle = closing
                            .take()
                            .and_then(|closing| closing.if_idle(&Activity::default()));
                        exits = idle.map(Closing::stay_closed).is_some();
                    }
                }
                assert!(!(exits && pass.is_some()), "{order:?} at {step:?}");
            }
            assert!(judged && (ran || exits), "one side goes ahead: {order:?}");
        }
    }

    /// The same with real threads: both sides start at once, and whoever won, the operation
    /// never runs while the update believes the app idle.
    #[test]
    fn racing_threads_never_both_win() {
        for _ in 0..500 {
            let gate = ExitGate::new();
            let start = Barrier::new(2);
            let exiting = AtomicBool::new(false);
            std::thread::scope(|scope| {
                scope.spawn(|| {
                    start.wait();
                    if let Ok(_pass) = gate.enter() {
                        assert!(!exiting.load(Ordering::SeqCst));
                        std::thread::yield_now();
                        assert!(!exiting.load(Ordering::SeqCst));
                    }
                });
                scope.spawn(|| {
                    start.wait();
                    if let Some(closing) = idle_close(&gate) {
                        exiting.store(true, Ordering::SeqCst);
                        closing.stay_closed();
                    }
                });
            });
        }
    }
}
