//! Port of FormTypeGuesserChainTest.php.
//!
//! Upstream: symfony/form Tests/FormTypeGuesserChainTest.php

use std::any::Any;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::text_type;
use php2rs_rustfony_form::form_type_guesser_chain::FormTypeGuesserChain;
use php2rs_rustfony_form::form_type_guesser_interface::{
    FormTypeGuesserInterface, FormTypeGuesserRef,
};
use php2rs_rustfony_form::guess::{HIGH_CONFIDENCE, TypeGuess, ValueGuess};

/// The anonymous guesser that keeps its calls.
#[derive(Default)]
struct RecordingGuesser {
    calls: Mutex<Vec<[String; 3]>>,
}

impl RecordingGuesser {
    fn call(&self, method: &str, class: &str, property: &str) {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push([method.to_owned(), class.to_owned(), property.to_owned()]);
    }
}

fn type_guess() -> Result<TypeGuess, Error> {
    TypeGuess::new(text_type::CLASS, PhpArray::new(), HIGH_CONFIDENCE)
}

fn value_guess() -> Result<ValueGuess, Error> {
    ValueGuess::new(Value::Bool(true), HIGH_CONFIDENCE)
}

impl FormTypeGuesserInterface for RecordingGuesser {
    fn guess_type(&self, class: &str, property: &str) -> Result<Option<Arc<TypeGuess>>, Error> {
        self.call("guessType", class, property);
        Ok(Some(Arc::new(type_guess()?)))
    }

    fn guess_required(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        self.call("guessRequired", class, property);
        Ok(Some(Arc::new(value_guess()?)))
    }

    fn guess_max_length(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        self.call("guessMaxLength", class, property);
        Ok(None)
    }

    fn guess_pattern(&self, class: &str, property: &str) -> Result<Option<Arc<ValueGuess>>, Error> {
        self.call("guessPattern", class, property);
        Ok(None)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[test]
fn testGuessesAreComputedOncePerClassAndProperty() -> Result<(), Error> {
    let guesser = Arc::new(RecordingGuesser::default());
    let chain = FormTypeGuesserChain::new([Arc::clone(&guesser) as FormTypeGuesserRef]);

    let guess = || -> Result<_, Error> {
        Ok((
            chain.guess_type("stdClass", "foo")?,
            chain.guess_required("stdClass", "foo")?,
            chain.guess_max_length("stdClass", "foo")?,
            chain.guess_pattern("stdClass", "foo")?,
        ))
    };

    let first_guesses = guess()?;
    let second_guesses = guess()?;
    chain.guess_type("stdClass", "bar")?;
    chain.guess_type("ArrayObject", "foo")?;

    let calls = guesser
        .calls
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(
        vec![
            ["guessType", "stdClass", "foo"],
            ["guessRequired", "stdClass", "foo"],
            ["guessMaxLength", "stdClass", "foo"],
            ["guessPattern", "stdClass", "foo"],
            ["guessType", "stdClass", "bar"],
            ["guessType", "ArrayObject", "foo"],
        ],
        calls
    );
    let (Some(type_), Some(required), None, None) = &first_guesses else {
        panic!("unexpected guesses: {first_guesses:?}");
    };
    assert_eq!(type_guess()?, **type_);
    assert_eq!(value_guess()?, **required);
    // assertSame(): the same objects
    let (Some(second_type), Some(second_required), None, None) = &second_guesses else {
        panic!("unexpected guesses: {second_guesses:?}");
    };
    assert!(Arc::ptr_eq(type_, second_type));
    assert!(Arc::ptr_eq(required, second_required));
    Ok(())
}
