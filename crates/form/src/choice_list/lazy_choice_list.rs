//! Port of Symfony\Component\Form\ChoiceList\LazyChoiceList.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/LazyChoiceList.php

use std::any::Any;

use php2rs_compatibility_tools::value::PhpArray;

use crate::callable::Callable;
use crate::choice_list::choice_list_interface::ChoiceListInterface;
use crate::choice_list::loader::ChoiceLoaderRef;
use crate::exception::Error;

/// `LazyChoiceList`: the choices come from a loader when first needed.
#[derive(Clone)]
pub struct LazyChoiceList {
    loader: ChoiceLoaderRef,
    value: Option<Callable>,
}

impl std::fmt::Debug for LazyChoiceList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LazyChoiceList")
            .field("value", &self.value)
            .finish_non_exhaustive()
    }
}

impl LazyChoiceList {
    /// `new LazyChoiceList($loader, $value)`.
    pub fn new(loader: ChoiceLoaderRef, value: Option<Callable>) -> Self {
        Self { loader, value }
    }

    /// The loader.
    pub fn loader(&self) -> &ChoiceLoaderRef {
        &self.loader
    }

    /// The value callable.
    pub const fn value(&self) -> Option<&Callable> {
        self.value.as_ref()
    }
}

impl ChoiceListInterface for LazyChoiceList {
    fn get_choices(&self) -> Result<PhpArray, Error> {
        self.loader
            .load_choice_list(self.value.as_ref())?
            .get_choices()
    }

    fn get_values(&self) -> Result<PhpArray, Error> {
        self.loader
            .load_choice_list(self.value.as_ref())?
            .get_values()
    }

    fn get_structured_values(&self) -> Result<PhpArray, Error> {
        self.loader
            .load_choice_list(self.value.as_ref())?
            .get_structured_values()
    }

    fn get_original_keys(&self) -> Result<PhpArray, Error> {
        self.loader
            .load_choice_list(self.value.as_ref())?
            .get_original_keys()
    }

    fn get_choices_for_values(&self, values: &PhpArray) -> Result<PhpArray, Error> {
        self.loader
            .load_choices_for_values(values, self.value.as_ref())
    }

    fn get_values_for_choices(&self, choices: &PhpArray) -> Result<PhpArray, Error> {
        self.loader
            .load_values_for_choices(choices, self.value.as_ref())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
