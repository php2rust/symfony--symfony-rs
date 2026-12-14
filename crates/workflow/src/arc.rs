//! Port of Symfony\Component\Workflow\Arc.php: a place and the number of
//! tokens a transition takes from it or puts in it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Arc.php

use crate::exception::{Error, Result};

/// `final class Arc`: `public readonly string $place`, `public readonly
/// int $weight`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arc {
    pub place: String,
    pub weight: i64,
}

impl Arc {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\Arc";

    /// `new Arc($place, $weight)`: a weight below 1 and an empty place
    /// name are PHP `\InvalidArgumentException`s.
    pub fn new(place: impl Into<String>, weight: i64) -> Result<Self> {
        let place = place.into();
        if weight < 1 {
            return Err(Error::spl_invalid_argument(format!(
                "The weight must be greater than 0, {weight} given."
            )));
        }
        if place.is_empty() {
            return Err(Error::spl_invalid_argument(
                "The place name cannot be empty.",
            ));
        }
        Ok(Self { place, weight })
    }

    /// An arc of weight 1 (`Transition` makes one from a place name).
    pub(crate) fn place(place: &str) -> Result<Self> {
        Self::new(place, 1)
    }
}
