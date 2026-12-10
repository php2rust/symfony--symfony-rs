//! Port of Symfony\Component\Form\FormTypeGuesserInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormTypeGuesserInterface.php

use std::any::Any;
use std::sync::Arc;

use crate::exception::Error;
use crate::guess::{TypeGuess, ValueGuess};

/// A shared type guesser.
pub type FormTypeGuesserRef = Arc<dyn FormTypeGuesserInterface>;

/// `FormTypeGuesserInterface`: guesses the form type and options of a
/// class's property.
pub trait FormTypeGuesserInterface: Any + Send + Sync {
    /// `guessType($class, $property)`.
    ///
    /// # Errors
    ///
    /// What the guesser throws.
    fn guess_type(&self, class: &str, property: &str) -> Result<Option<Arc<TypeGuess>>, Error>;

    /// `guessRequired($class, $property)`.
    ///
    /// # Errors
    ///
    /// What the guesser throws.
    fn guess_required(&self, class: &str, property: &str)
    -> Result<Option<Arc<ValueGuess>>, Error>;

    /// `guessMaxLength($class, $property)`.
    ///
    /// # Errors
    ///
    /// What the guesser throws.
    fn guess_max_length(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error>;

    /// `guessPattern($class, $property)`.
    ///
    /// # Errors
    ///
    /// What the guesser throws.
    fn guess_pattern(&self, class: &str, property: &str) -> Result<Option<Arc<ValueGuess>>, Error>;

    /// The guesser as `Any`, for `instanceof`.
    fn as_any(&self) -> &dyn Any;
}
