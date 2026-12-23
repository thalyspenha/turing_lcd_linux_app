//! Decides when the panels with a clock are drawn again.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Updates start this long after the second changes, so a wake-up slightly off does not make the
/// clock repeat or skip a second.
const OFFSET: Duration = Duration::from_millis(100);

/// When to update again after an update started at `started`, with whole seconds of `interval`.
/// The time spent sending does not count, unless it is longer than the interval.
pub fn next_update(started: Instant, interval: Duration) -> Instant {
    let wall = SystemTime::now()
        .checked_sub(started.elapsed())
        .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
        .unwrap_or_default();
    started + wait(wall, interval)
}

/// `wall` is the time of day at the start of the last update.
fn wait(wall: Duration, interval: Duration) -> Duration {
    let into_the_second = Duration::from_nanos(wall.subsec_nanos().into());
    interval + OFFSET - into_the_second
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_second_is_shown_once_in_spite_of_late_wake_ups() {
        let second = Duration::from_secs(1);
        let mut wall = Duration::from_millis(5_950);
        let mut shown = wall.as_secs();
        for delay in [0, 3, 90, 0, 600, 45, 0, 899, 1].repeat(50) {
            wall += wait(wall, second) + Duration::from_millis(delay);
            assert_eq!(wall.as_secs(), shown + 1, "{wall:?}");
            shown = wall.as_secs();
        }
    }

    #[test]
    fn longer_intervals_count_from_the_start_of_the_update() {
        let wall = Duration::from_millis(5_100);
        assert_eq!(wait(wall, Duration::from_secs(3)), Duration::from_secs(3));
        let started = Instant::now() - Duration::from_secs(2);
        let next = next_update(started, Duration::from_secs(5)) - started;
        assert!(next > Duration::from_millis(4_100) && next <= Duration::from_millis(5_100));
    }
}
