//! A process that keeps trying without a ticket does not fill the log.
use super::super::refusals::{Refusals, SHOWN, SPAN};
use std::time::{Duration, Instant};

#[test]
fn a_flood_is_a_few_lines_and_a_count() {
    let mut refusals = Refusals::default();
    let start = Instant::now();
    let line = "chrome bridge: refused: unknown ticket";
    let flood = (0..SHOWN + 200).map(|at| start + Duration::from_millis(at.into()));
    let lines: Vec<_> = flood
        .flat_map(|now| refusals.lines("unknown ticket", now))
        .collect();
    assert_eq!(lines, vec![line; SHOWN as usize]);
    let later = refusals.lines("unknown ticket", start + SPAN);
    assert_eq!(later, ["chrome bridge: 200 more refused", line]);
    // A span that left none out says nothing of it.
    assert_eq!(refusals.lines("unknown ticket", start + SPAN * 2), [line]);
}
