//! What the log says of connections without a ticket: any local process can open them, and one
//! that keeps trying must not push everything else out of the log.
use std::time::{Duration, Instant};

/// Lines of one [`SPAN`]; further ones are only counted.
pub(super) const SHOWN: u32 = 5;
pub(super) const SPAN: Duration = Duration::from_secs(60);

#[derive(Default)]
pub(super) struct Refusals {
    /// The first one of the span and how many there were since.
    span: Option<(Instant, u32)>,
}

impl Refusals {
    /// The lines for one more. How many a span left out is said with the first one after it.
    pub(super) fn lines(&mut self, reason: &str, now: Instant) -> Vec<String> {
        let mut lines = Vec::new();
        let (since, count) = match self.span {
            Some((since, count)) if now.duration_since(since) < SPAN => (since, count + 1),
            past => {
                let left_out = past.map_or(0, |(_, count)| count.saturating_sub(SHOWN));
                if left_out > 0 {
                    lines.push(format!("chrome bridge: {left_out} more refused"));
                }
                (now, 1)
            }
        };
        self.span = Some((since, count));
        if count <= SHOWN {
            lines.push(format!("chrome bridge: refused: {reason}"));
        }
        lines
    }
}
