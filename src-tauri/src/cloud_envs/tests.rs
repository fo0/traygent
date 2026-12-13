//! The gate of „Environments abrufen“ (ADR-0018 → Consent and gate): without the saved Cloud
//! setting, during another read and within ten seconds of the last one nothing is resolved,
//! opened or built.
use super::gate::SPACING;
use super::*;
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};
use std::time::Duration;

fn with_cloud() -> AppSettings {
    let mut settings = AppSettings::default();
    settings.environments.push(EnvId::Cloud);
    settings
}

#[test]
fn cloud_is_not_listed_by_default() {
    assert!(!AppSettings::default().environments.contains(&EnvId::Cloud));
}

#[test]
fn without_the_saved_cloud_setting_nothing_is_resolved_opened_or_built() {
    let settings = AppSettings::default();
    let gate = Gate::new();
    let now = Instant::now();
    let fetched = Cell::new(0);
    let result = read_with(&settings, &gate, now, || {
        fetched.set(fetched.get() + 1);
        Ok(())
    });
    assert_eq!(result, Err(CLOUD_OFF.to_string()));
    assert_eq!(fetched.get(), 0);
    // The refusal claimed nothing: with Cloud saved the very next call is admitted.
    assert_eq!(read_with(&with_cloud(), &gate, now, || Ok(1)), Ok(1));
    // The production entry point with the real fetch: a read would have ended in a sign-in
    // or provider line (and, without the `updates` feature, in the build's own line).
    assert_eq!(read(&settings), Err(CLOUD_OFF.to_string()));
    assert_eq!(read(&settings), Err(CLOUD_OFF.to_string()));
}

#[test]
fn a_second_read_within_ten_seconds_of_the_last_start_is_refused() {
    let settings = with_cloud();
    let gate = Gate::new();
    let start = Instant::now();
    let fetched = Cell::new(0);
    let read_at = |after: Duration| {
        read_with(&settings, &gate, start + after, || {
            fetched.set(fetched.get() + 1);
            Ok(())
        })
    };
    assert_eq!(read_at(Duration::ZERO), Ok(()));
    assert_eq!(read_at(Duration::from_secs(1)), Err(TOO_SOON.to_string()));
    let just_before = SPACING - Duration::from_millis(1);
    assert_eq!(read_at(just_before), Err(TOO_SOON.to_string()));
    assert_eq!(fetched.get(), 1);
    // Measured from the admitted start; the refused calls did not move it.
    assert_eq!(read_at(SPACING), Ok(()));
    assert_eq!(fetched.get(), 2);
    assert_eq!(SPACING, Duration::from_secs(10));
}

#[test]
fn a_failed_read_counts_for_the_spacing_too() {
    let settings = with_cloud();
    let gate = Gate::new();
    let start = Instant::now();
    let failed: Result<(), String> = read_with(&settings, &gate, start, || Err("x".into()));
    assert_eq!(failed, Err("x".to_string()));
    let again = read_with(&settings, &gate, start + Duration::from_secs(5), || Ok(()));
    assert_eq!(again, Err(TOO_SOON.to_string()));
}

#[test]
fn a_read_during_another_is_refused_however_long_the_first_takes() {
    let settings = with_cloud();
    let gate = Gate::new();
    let start = Instant::now();
    let inner_fetched = Cell::new(false);
    let outer = read_with(&settings, &gate, start, || {
        // Past the spacing, so only the single flight can refuse it.
        let inner = read_with(&settings, &gate, start + SPACING * 2, || {
            inner_fetched.set(true);
            Ok(())
        });
        assert_eq!(inner, Err(BUSY.to_string()));
        Ok(())
    });
    assert_eq!(outer, Ok(()));
    assert!(!inner_fetched.get());
    // The flight ended with the first read; the refused call did not move the start.
    assert_eq!(
        read_with(&settings, &gate, start + SPACING, || Ok(())),
        Ok(())
    );
}

#[test]
fn a_panicking_read_ends_its_flight() {
    let settings = with_cloud();
    let gate = Gate::new();
    let start = Instant::now();
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        read_with(&settings, &gate, start, || -> Result<(), String> {
            panic!("a failing worker")
        })
    }));
    assert!(panicked.is_err());
    assert_eq!(
        read_with(&settings, &gate, start + SPACING, || Ok(())),
        Ok(())
    );
}

#[test]
fn of_simultaneous_reads_on_many_threads_exactly_one_is_admitted() {
    const THREADS: usize = 16;
    let settings = Arc::new(with_cloud());
    let gate = Arc::new(Gate::new());
    let barrier = Arc::new(Barrier::new(THREADS));
    let fetched = Arc::new(AtomicUsize::new(0));
    let now = Instant::now();
    let workers: Vec<_> = (0..THREADS)
        .map(|_| {
            let (settings, gate) = (settings.clone(), gate.clone());
            let (barrier, fetched) = (barrier.clone(), fetched.clone());
            std::thread::spawn(move || {
                barrier.wait();
                read_with(&settings, &gate, now, || {
                    fetched.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                })
            })
        })
        .collect();
    let results: Vec<_> = workers.into_iter().map(|w| w.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert_eq!(fetched.load(Ordering::SeqCst), 1);
    // The others met the running read or, once it ended, its start time.
    assert!(results
        .iter()
        .filter_map(|result| result.as_ref().err())
        .all(|reason| *reason == BUSY || *reason == TOO_SOON));
}

#[cfg(not(feature = "updates"))]
#[test]
fn a_build_without_the_network_client_says_so_after_the_gate() {
    let gate = Gate::new();
    let settings = with_cloud();
    let result = read_with(&settings, &gate, Instant::now(), || fetch(&settings));
    assert_eq!(result, Err(UNSUPPORTED.to_string()));
}

#[test]
fn the_gate_refuses_in_english_too() {
    crate::i18n::testing::english(|| {
        let refused = read_with(
            &AppSettings::default(),
            &Gate::new(),
            Instant::now(),
            || Ok(()),
        );
        assert_eq!(refused, Err("Turn on Cloud and save first.".to_string()));
    });
}
