//! The optional clock of the bridges' request parsers
//! (`$this->clock?->now()->getTimestamp() ?? time()`).
//!
//! Upstream: none

use std::fmt;

use symfony_clock::SharedClock;

/// `?ClockInterface $clock = null` of a request parser.
#[derive(Clone, Default)]
pub struct RequestClock(Option<SharedClock>);

impl RequestClock {
    /// `null`: the system's time.
    pub const SYSTEM: Self = Self(None);

    /// `$this->clock?->now()->getTimestamp() ?? time()`.
    #[must_use]
    pub fn time(&self) -> i64 {
        self.0
            .as_ref()
            .map_or_else(php2rs_compatibility_tools::value::clock::time, |clock| {
                clock.now().get_timestamp()
            })
    }
}

impl From<SharedClock> for RequestClock {
    fn from(clock: SharedClock) -> Self {
        Self(Some(clock))
    }
}

impl fmt::Debug for RequestClock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0.is_some() {
            "RequestClock(clock)"
        } else {
            "RequestClock(time())"
        })
    }
}
