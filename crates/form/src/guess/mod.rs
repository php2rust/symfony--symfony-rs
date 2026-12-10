//! Port of Symfony\Component\Form\Guess\Guess.php: a guess with a
//! confidence, and the best of several guesses.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Guess/Guess.php

mod type_guess;
mod value_guess;

use std::sync::Arc;

pub use type_guess::TypeGuess;
pub use value_guess::ValueGuess;

use crate::exception::{Class, Error};

/// `Guess::VERY_HIGH_CONFIDENCE`.
pub const VERY_HIGH_CONFIDENCE: i64 = 3;
/// `Guess::HIGH_CONFIDENCE`.
pub const HIGH_CONFIDENCE: i64 = 2;
/// `Guess::MEDIUM_CONFIDENCE`.
pub const MEDIUM_CONFIDENCE: i64 = 1;
/// `Guess::LOW_CONFIDENCE`.
pub const LOW_CONFIDENCE: i64 = 0;

/// `Guess`: a guess with a confidence.
pub trait Guess {
    /// `getConfidence()`.
    fn get_confidence(&self) -> i64;
}

/// The `Guess` constructor's check: `confidence` is one of the constants.
///
/// # Errors
///
/// `InvalidArgumentException` for any other value.
pub fn check_confidence(confidence: i64) -> Result<i64, Error> {
    if (LOW_CONFIDENCE..=VERY_HIGH_CONFIDENCE).contains(&confidence) {
        Ok(confidence)
    } else {
        Err(Error::new(
            Class::InvalidArgument,
            "The confidence should be one of the constants defined in Guess.",
        ))
    }
}

/// `Guess::getBestGuess($guesses)`: the first guess with the highest
/// confidence.
pub fn get_best_guess<G: Guess + ?Sized>(guesses: &[Arc<G>]) -> Option<Arc<G>> {
    let mut result = None;
    let mut max_confidence = -1;
    for guess in guesses {
        let confidence = guess.get_confidence();
        if max_confidence < confidence {
            max_confidence = confidence;
            result = Some(Arc::clone(guess));
        }
    }
    result
}
