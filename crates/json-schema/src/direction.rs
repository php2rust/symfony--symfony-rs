//! Port of Symfony\Component\JsonSchema\Direction.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema Direction.php

/// `Direction`: whether a schema describes the data a class is
/// denormalized from, or the data it is normalized to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Only the writable properties, required when the class cannot be
    /// instantiated without them.
    Input,
    /// Only the readable properties, required when they are always
    /// initialized.
    Output,
}

impl Direction {
    /// `$direction->name`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Input => "Input",
            Self::Output => "Output",
        }
    }
}
