//! Port of Symfony\Component\HttpClient\Recorder\RecorderMode.php.
//!
//! Upstream: symfony/http-client Recorder/RecorderMode.php

/// `RecorderMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RecorderMode {
    /// Replays HTTP requests from the HAR file, and throws when one is
    /// missing without reaching the network.
    Replay,
    /// Makes the real HTTP requests and records them into the HAR file.
    Record,
    /// Replays HTTP requests from the HAR file, and makes and records the
    /// ones it does not contain yet.
    Missing,
    /// Completely ignores the recording system and executes requests
    /// normally.
    #[default]
    Passthrough,
}

impl RecorderMode {
    /// `RecorderMode::cases()`.
    pub const CASES: [Self; 4] = [Self::Replay, Self::Record, Self::Missing, Self::Passthrough];

    /// `$mode->value`.
    pub const fn value(self) -> &'static str {
        match self {
            Self::Replay => "replay",
            Self::Record => "record",
            Self::Missing => "missing",
            Self::Passthrough => "passthrough",
        }
    }

    /// `RecorderMode::tryFrom($value)`.
    pub fn try_from_value(value: &str) -> Option<Self> {
        Self::CASES.into_iter().find(|mode| value == mode.value())
    }
}
