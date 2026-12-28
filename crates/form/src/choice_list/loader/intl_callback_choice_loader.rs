//! Port of Symfony\Component\Form\ChoiceList\Loader\IntlCallbackChoiceLoader.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Loader/IntlCallbackChoiceLoader.php

use std::any::Any;

use php2rs_compatibility_tools::value::PhpArray;

use crate::callable::Callable;
use crate::choice_list::ChoiceListRef;
use crate::choice_list::loader::abstract_choice_loader::{AbstractChoiceLoader, LoadedChoices};
use crate::choice_list::loader::choice_loader_interface::ChoiceLoaderInterface;
use crate::exception::Error;
use crate::php::{array_filter, iterable_to_array};

/// `IntlCallbackChoiceLoader`: a callback loader for the intl choice
/// types, whose choices are their own values.
#[derive(Debug)]
pub struct IntlCallbackChoiceLoader {
    callback: Callable,
    choices: LoadedChoices,
}

impl IntlCallbackChoiceLoader {
    /// `new IntlCallbackChoiceLoader($callback)`.
    pub fn new(callback: Callable) -> Self {
        Self {
            callback,
            choices: LoadedChoices::default(),
        }
    }
}

impl AbstractChoiceLoader for IntlCallbackChoiceLoader {
    fn load_choices(&self) -> Result<PhpArray, Error> {
        iterable_to_array(&self.callback.call(&[])?)
    }

    fn loaded_choices(&self) -> &LoadedChoices {
        &self.choices
    }
}

impl ChoiceLoaderInterface for IntlCallbackChoiceLoader {
    fn load_choice_list(&self, value: Option<&Callable>) -> Result<ChoiceListRef, Error> {
        self.abstract_load_choice_list(value)
    }

    fn load_choices_for_values(
        &self,
        values: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        self.abstract_load_choices_for_values(&array_filter(values, None)?, value)
    }

    fn load_values_for_choices(
        &self,
        choices: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        let choices = array_filter(choices, None)?;

        // If no callable is set, choices are the same as values
        if value.is_none() {
            return Ok(choices);
        }

        self.abstract_load_values_for_choices(&choices, value)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
