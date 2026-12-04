use std::time::{Duration, Instant};

/// Preserve the cadence across small timer overshoots without building up a
/// backlog after a stall. A paint outside the schedule starts a new sequence.
pub(super) fn next(previous: Instant, start: Instant, period: Duration) -> Instant {
    if start < previous || start.duration_since(previous) >= period {
        start + period
    } else {
        previous + period
    }
}

#[test]
fn timer_jitter_never_slows_the_clock_or_replays_stale_frames() {
    for hz in [60., 144., 240., 360., 480.] {
        let period = Duration::from_secs_f64(1. / hz);
        let base = Instant::now();
        let mut due = base;
        for _ in 0..1000 {
            due = next(due, due + Duration::from_micros(200), period);
        }
        assert_eq!(due, base + period * 1000);
        let resume = due + Duration::from_secs(10);
        assert_eq!(next(due, resume, period), resume + period);
        assert_eq!(next(due, base, period), base + period);
    }
}
