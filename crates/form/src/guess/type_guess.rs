//! Port of Symfony\Component\Form\Guess\TypeGuess.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Guess/TypeGuess.php

use php2rs_compatibility_tools::value::PhpArray;

use super::{Guess, check_confidence};
use crate::exception::Error;

/// `TypeGuess`: a guessed form type with its options.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeGuess {
    type_: String,
    options: PhpArray,
    confidence: i64,
}

impl TypeGuess {
    /// `new TypeGuess($type, $options, $confidence)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an unknown confidence.
    pub fn new(type_: &str, options: PhpArray, confidence: i64) -> Result<Self, Error> {
        Ok(Self {
            type_: type_.to_owned(),
            options,
            confidence: check_confidence(confidence)?,
        })
    }

    /// `getType()`.
    pub fn get_type(&self) -> &str {
        &self.type_
    }

    /// `getOptions()`.
    pub fn get_options(&self) -> &PhpArray {
        &self.options
    }
}

impl Guess for TypeGuess {
    fn get_confidence(&self) -> i64 {
        self.confidence
    }
}
