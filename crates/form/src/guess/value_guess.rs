//! Port of Symfony\Component\Form\Guess\ValueGuess.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Guess/ValueGuess.php

use php2rs_compatibility_tools::value::Value;

use super::{Guess, check_confidence};
use crate::exception::Error;

/// `ValueGuess`: a guessed value (`string|int|bool|null`).
#[derive(Debug, Clone, PartialEq)]
pub struct ValueGuess {
    value: Value,
    confidence: i64,
}

impl ValueGuess {
    /// `new ValueGuess($value, $confidence)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an unknown confidence.
    pub fn new(value: Value, confidence: i64) -> Result<Self, Error> {
        Ok(Self {
            value,
            confidence: check_confidence(confidence)?,
        })
    }

    /// `getValue()`.
    pub fn get_value(&self) -> &Value {
        &self.value
    }
}

impl Guess for ValueGuess {
    fn get_confidence(&self) -> i64 {
        self.confidence
    }
}
