use super::*;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pulse {
    Key(u16),
    Mouse(MouseAction),
}

impl Pulse {
    pub fn from_binding(binding: &Assignment) -> Option<Self> {
        match binding {
            Assignment::Key(key) if snap_supported(*key) => Some(Self::Key(*key)),
            Assignment::Mouse(action) => Some(Self::Mouse(*action)),
            _ => None,
        }
    }

    pub fn binding(self) -> Assignment {
        match self {
            Self::Key(key) => Assignment::Key(key),
            Self::Mouse(action) => Assignment::Mouse(action),
        }
    }

    pub(super) fn button(self) -> Option<usize> {
        match self {
            Self::Key(key) => Some(key as usize),
            Self::Mouse(action) => action.button().map(usize::from),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turbo {
    pub output: Pulse,
    pub interval_ms: u16,
    /// Total pulses including the initial press. None repeats until release.
    pub count: Option<u16>,
}

impl Turbo {
    pub const INTERVAL: std::ops::RangeInclusive<u16> = 20..=1000;
    pub const COUNT: std::ops::RangeInclusive<u16> = 2..=100;

    pub(super) fn valid(self) -> bool {
        Pulse::from_binding(&self.output.binding()).is_some()
            && Self::INTERVAL.contains(&self.interval_ms)
            && self.count.is_none_or(|n| Self::COUNT.contains(&n))
    }
}

struct Run {
    source: usize,
    window: usize,
    turbo: Turbo,
    next: Instant,
}

/// Owned by the hook session. Each press fires immediately, with no timer or
/// extra worker to keep alive once the last repeat has finished.
pub(super) struct Repeats(Vec<Run>);

impl Repeats {
    pub fn new() -> Self {
        Self(Vec::with_capacity(COUNT))
    }

    pub fn start(&mut self, source: usize, window: usize, turbo: Turbo, now: Instant) {
        // A new press on the same key replaces any unfinished burst rather
        // than building up a backlog of clicks.
        self.0.retain(|run| run.source != source);
        if window != 0 {
            self.0.push(Run {
                source,
                window,
                turbo,
                next: now,
            });
        }
    }

    pub fn release(&mut self, source: usize) {
        self.0
            .retain(|run| run.source != source || run.turbo.count.is_some());
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn wait_ms(&self, now: Instant) -> u32 {
        self.0
            .iter()
            .map(|run| {
                run.next
                    .saturating_duration_since(now)
                    .as_micros()
                    .div_ceil(1000) as u32
            })
            .min()
            .unwrap_or(u32::MAX)
    }

    pub fn tick(&mut self, now: Instant, window: usize, mut emit: impl FnMut(Pulse) -> bool) {
        self.0.retain_mut(|run| {
            if run.window != window
                || now.saturating_duration_since(run.next) > Duration::from_millis(500)
            {
                return false;
            }
            if now < run.next {
                return true;
            }
            if !emit(run.turbo.output) {
                return false;
            }
            if let Some(n) = &mut run.turbo.count {
                *n -= 1;
                if *n == 0 {
                    return false;
                }
            }
            run.next = now + Duration::from_millis(run.turbo.interval_ms.into());
            true
        });
    }
}
