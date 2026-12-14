//! Port of Symfony\Component\Console\SignalRegistry\SignalMap.php: the
//! name of a signal number.
//!
//! PHP reads the names from the pcntl extension's constants; this port
//! reads them from [`crate::pcntl::CONSTANTS`], in the same order, so a
//! number with two names gets the later one (`array_flip()`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console SignalRegistry/SignalMap.php

use std::sync::OnceLock;

use crate::pcntl;

/// `SignalMap`.
pub struct SignalMap;

impl SignalMap {
    /// `SignalMap::getSignalName($signal)`.
    pub fn get_signal_name(signal: i64) -> Option<&'static str> {
        static MAP: OnceLock<Vec<(i64, &'static str)>> = OnceLock::new();
        let map = MAP.get_or_init(|| {
            let mut map: Vec<(i64, &'static str)> = Vec::new();
            for (name, value) in pcntl::CONSTANTS {
                if !name.starts_with("SIG") || name.starts_with("SIG_") || name == "SIGBABY" {
                    continue;
                }
                match map.iter_mut().find(|(v, _)| *v == value) {
                    Some(entry) => entry.1 = name,
                    None => map.push((value, name)),
                }
            }
            map
        });
        map.iter()
            .find(|(v, _)| *v == signal)
            .map(|(_, name)| *name)
    }
}
