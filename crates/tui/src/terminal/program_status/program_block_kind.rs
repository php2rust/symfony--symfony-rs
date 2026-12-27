//! `Symfony\Component\Tui\Terminal\ProgramStatus\ProgramBlockKind`.
//!
//! Upstream: symfony/tui Terminal/ProgramStatus/ProgramBlockKind.php

/// What a blocked program waits for from the user (OSC 7501).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProgramBlockKind {
    /// Approval to do something.
    Permission,
    /// An answer the user must type.
    Question,
    /// A login, token, or credential.
    Auth,
}

impl ProgramBlockKind {
    /// `cases()`.
    pub const CASES: [Self; 3] = [Self::Permission, Self::Question, Self::Auth];

    /// `$kind->value`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Permission => "permission",
            Self::Question => "question",
            Self::Auth => "auth",
        }
    }
}
