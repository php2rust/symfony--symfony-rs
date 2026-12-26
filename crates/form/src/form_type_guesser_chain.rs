//! Port of Symfony\Component\Form\FormTypeGuesserChain.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormTypeGuesserChain.php

use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use crate::exception::Error;
use crate::form_type_guesser_interface::{FormTypeGuesserInterface, FormTypeGuesserRef};
use crate::guess::{Guess, TypeGuess, ValueGuess, get_best_guess};

/// `FormTypeGuesserChain`: the best guess of several guessers.
pub struct FormTypeGuesserChain {
    guessers: Vec<FormTypeGuesserRef>,
    /// `$guesses`: the best guesses that were already made.
    type_guesses: Memo<TypeGuess>,
    required_guesses: Memo<ValueGuess>,
    max_length_guesses: Memo<ValueGuess>,
    pattern_guesses: Memo<ValueGuess>,
}

/// The guesses by class and property.
type Memo<G> = Mutex<HashMap<(String, String), Option<Arc<G>>>>;

impl std::fmt::Debug for FormTypeGuesserChain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormTypeGuesserChain")
            .field("guessers", &self.guessers.len())
            .finish_non_exhaustive()
    }
}

impl FormTypeGuesserChain {
    /// `new FormTypeGuesserChain($guessers)`: the guessers of a chain
    /// are taken in its place.
    pub fn new(guessers: impl IntoIterator<Item = FormTypeGuesserRef>) -> Self {
        let mut flat = Vec::new();
        for guesser in guessers {
            if let Some(chain) = guesser.as_any().downcast_ref::<Self>() {
                flat.extend(chain.guessers.iter().cloned());
            } else {
                flat.push(guesser);
            }
        }
        Self {
            guessers: flat,
            type_guesses: Mutex::default(),
            required_guesses: Mutex::default(),
            max_length_guesses: Mutex::default(),
            pattern_guesses: Mutex::default(),
        }
    }

    /// The guessers, in order.
    pub fn guessers(&self) -> &[FormTypeGuesserRef] {
        &self.guessers
    }

    /// `guess($closure)`: the best of the guessers' guesses, kept for the
    /// next call.
    fn guess<G: Guess>(
        &self,
        memo: &Memo<G>,
        class: &str,
        property: &str,
        closure: impl Fn(&dyn FormTypeGuesserInterface) -> Result<Option<Arc<G>>, Error>,
    ) -> Result<Option<Arc<G>>, Error> {
        let key = (class.to_owned(), property.to_owned());
        if let Some(guess) = memo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
        {
            return Ok(guess.clone());
        }
        let mut guesses = Vec::new();
        for guesser in &self.guessers {
            if let Some(guess) = closure(&**guesser)? {
                guesses.push(guess);
            }
        }
        let best = get_best_guess(&guesses);
        memo.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, best.clone());
        Ok(best)
    }
}

impl FormTypeGuesserInterface for FormTypeGuesserChain {
    fn guess_type(&self, class: &str, property: &str) -> Result<Option<Arc<TypeGuess>>, Error> {
        self.guess(&self.type_guesses, class, property, |guesser| {
            guesser.guess_type(class, property)
        })
    }

    fn guess_required(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        self.guess(&self.required_guesses, class, property, |guesser| {
            guesser.guess_required(class, property)
        })
    }

    fn guess_max_length(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        self.guess(&self.max_length_guesses, class, property, |guesser| {
            guesser.guess_max_length(class, property)
        })
    }

    fn guess_pattern(&self, class: &str, property: &str) -> Result<Option<Arc<ValueGuess>>, Error> {
        self.guess(&self.pattern_guesses, class, property, |guesser| {
            guesser.guess_pattern(class, property)
        })
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
