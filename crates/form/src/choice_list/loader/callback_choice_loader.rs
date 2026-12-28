//! Port of Symfony\Component\Form\ChoiceList\Loader\CallbackChoiceLoader.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Loader/CallbackChoiceLoader.php

use std::any::Any;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::callable::Callable;
use crate::choice_list::ChoiceListRef;
use crate::choice_list::loader::abstract_choice_loader::{AbstractChoiceLoader, LoadedChoices};
use crate::choice_list::loader::choice_loader_interface::ChoiceLoaderInterface;
use crate::exception::Error;
use crate::php::iterable_to_array;

/// `CallbackChoiceLoader`: the choices are what a callable returns.
#[derive(Debug)]
pub struct CallbackChoiceLoader {
    callback: Callable,
    choices: LoadedChoices,
}

impl CallbackChoiceLoader {
    /// `new CallbackChoiceLoader($callback)`.
    pub fn new(callback: Callable) -> Self {
        Self {
            callback,
            choices: LoadedChoices::default(),
        }
    }

    /// The callable.
    pub const fn callback(&self) -> &Callable {
        &self.callback
    }
}

impl AbstractChoiceLoader for CallbackChoiceLoader {
    fn load_choices(&self) -> Result<PhpArray, Error> {
        iterable_to_array(&self.callback.call(&[])?)
    }

    fn loaded_choices(&self) -> &LoadedChoices {
        &self.choices
    }
}

impl ChoiceLoaderInterface for CallbackChoiceLoader {
    fn load_choice_list(&self, value: Option<&Callable>) -> Result<ChoiceListRef, Error> {
        self.abstract_load_choice_list(value)
    }

    fn load_choices_for_values(
        &self,
        values: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        self.abstract_load_choices_for_values(values, value)
    }

    fn load_values_for_choices(
        &self,
        choices: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        self.abstract_load_values_for_choices(choices, value)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `static fn () => $choices`.
pub fn returning(choices: Value) -> Callable {
    Callable::new(move |_| Ok(choices.clone()))
}
