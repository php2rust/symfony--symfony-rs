//! Port of Symfony\Component\Form\ChoiceList\Loader\AbstractChoiceLoader.php.
//!
//! The abstract class is a trait: a loader gives `loadChoices()` and the
//! cache of its result, and gets the other methods.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Loader/AbstractChoiceLoader.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::callable::Callable;
use crate::choice_list::{ArrayChoiceList, ChoiceListRef};
use crate::exception::Error;
use crate::php::string_cast;

/// The choices an [`AbstractChoiceLoader`] loaded (`$choices`).
pub type LoadedChoices = Mutex<Option<PhpArray>>;

/// `AbstractChoiceLoader`.
pub trait AbstractChoiceLoader: Send + Sync {
    /// `loadChoices()`.
    ///
    /// # Errors
    ///
    /// What loading throws.
    fn load_choices(&self) -> Result<PhpArray, Error>;

    /// Where the loaded choices are kept.
    fn loaded_choices(&self) -> &LoadedChoices;

    /// `loadChoiceList($value)`: the choices are loaded once.
    ///
    /// # Errors
    ///
    /// What loading the choices or the value callable throws.
    fn abstract_load_choice_list(&self, value: Option<&Callable>) -> Result<ChoiceListRef, Error> {
        let cached = self
            .loaded_choices()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let choices = if let Some(choices) = cached {
            choices
        } else {
            let choices = self.load_choices()?;
            *self
                .loaded_choices()
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(choices.clone());
            choices
        };
        Ok(Arc::new(ArrayChoiceList::new(&choices, value.cloned())?))
    }

    /// `loadChoicesForValues($values, $value)`.
    ///
    /// # Errors
    ///
    /// What loading the choices or the value callable throws.
    fn abstract_load_choices_for_values(
        &self,
        values: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        if values.is_empty() {
            return Ok(PhpArray::new());
        }

        self.do_load_choices_for_values(values, value)
    }

    /// `loadValuesForChoices($choices, $value)`.
    ///
    /// # Errors
    ///
    /// What loading the choices or the value callable throws.
    fn abstract_load_values_for_choices(
        &self,
        choices: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        if choices.is_empty() {
            return Ok(PhpArray::new());
        }

        if let Some(value) = value {
            // if a value callback exists, use it
            let mut values = PhpArray::new();
            for (key, item) in choices.iter() {
                values.insert(
                    key.clone(),
                    Value::String(string_cast(&value.call(std::slice::from_ref(item))?)?),
                );
            }
            return Ok(values);
        }

        self.do_load_values_for_choices(choices)
    }

    /// `doLoadChoicesForValues($values, $value)`.
    ///
    /// # Errors
    ///
    /// What loading the choices or the value callable throws.
    fn do_load_choices_for_values(
        &self,
        values: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        self.abstract_load_choice_list(value)?
            .get_choices_for_values(values)
    }

    /// `doLoadValuesForChoices($choices)`.
    ///
    /// # Errors
    ///
    /// What loading the choices throws.
    fn do_load_values_for_choices(&self, choices: &PhpArray) -> Result<PhpArray, Error> {
        self.abstract_load_choice_list(None)?
            .get_values_for_choices(choices)
    }
}
