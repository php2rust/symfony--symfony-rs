//! `Symfony\Component\Tui\Terminal\ProgramStatus\ProgramState`.
//!
//! Upstream: symfony/tui Terminal/ProgramStatus/ProgramState.php

/// What a program tells the terminal it is doing (OSC 7501).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProgramState {
    /// At rest, waiting for the user's next instruction.
    Idle,
    /// Running.
    Working,
    /// Finished a piece of work whose result the user has not seen yet.
    Done,
    /// Cannot continue until the user does something.
    Blocked,
    /// Failed and stopped.
    Error,
}

impl ProgramState {
    /// `cases()`.
    pub const CASES: [Self; 5] = [
        Self::Idle,
        Self::Working,
        Self::Done,
        Self::Blocked,
        Self::Error,
    ];

    /// `$state->value`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Working => "working",
            Self::Done => "done",
            Self::Blocked => "blocked",
            Self::Error => "error",
        }
    }
}
