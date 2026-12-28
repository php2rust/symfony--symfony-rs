//! Port of Guess/GuessTest.php.
//!
//! Upstream: symfony/form Tests/Guess/GuessTest.php

use std::sync::Arc;

use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::guess::{
    Guess, HIGH_CONFIDENCE, LOW_CONFIDENCE, MEDIUM_CONFIDENCE, check_confidence, get_best_guess,
};

use crate::common::assert_exception;

/// `TestGuess extends Guess`.
#[derive(Debug)]
struct TestGuess(i64);

impl TestGuess {
    fn new(confidence: i64) -> Result<Arc<Self>, Error> {
        Ok(Arc::new(Self(check_confidence(confidence)?)))
    }
}

impl Guess for TestGuess {
    fn get_confidence(&self) -> i64 {
        self.0
    }
}

#[test]
fn testGetBestGuessReturnsGuessWithHighestConfidence() {
    let guess1 = TestGuess::new(MEDIUM_CONFIDENCE).expect("guess");
    let guess2 = TestGuess::new(LOW_CONFIDENCE).expect("guess");
    let guess3 = TestGuess::new(HIGH_CONFIDENCE).expect("guess");

    let best = get_best_guess(&[guess1, guess2, Arc::clone(&guess3)]).expect("a guess");

    assert!(Arc::ptr_eq(&guess3, &best));
}

#[test]
fn testGuessExpectsValidConfidence() {
    assert_exception("\\InvalidArgumentException", TestGuess::new(5));
}
