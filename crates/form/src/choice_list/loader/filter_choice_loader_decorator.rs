//! Port of Symfony\Component\Form\ChoiceList\Loader\FilterChoiceLoaderDecorator.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Loader/FilterChoiceLoaderDecorator.php

use std::any::Any;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::callable::Callable;
use crate::choice_list::ChoiceListRef;
use crate::choice_list::loader::abstract_choice_loader::{AbstractChoiceLoader, LoadedChoices};
use crate::choice_list::loader::choice_loader_interface::{ChoiceLoaderInterface, ChoiceLoaderRef};
use crate::exception::Error;
use crate::php::array_filter;

/// `FilterChoiceLoaderDecorator`: the decorated loader's choices that a
/// filter accepts.
pub struct FilterChoiceLoaderDecorator {
    decorated_loader: ChoiceLoaderRef,
    filter: Callable,
    choices: LoadedChoices,
}

impl std::fmt::Debug for FilterChoiceLoaderDecorator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FilterChoiceLoaderDecorator")
            .finish_non_exhaustive()
    }
}

impl FilterChoiceLoaderDecorator {
    /// `new FilterChoiceLoaderDecorator($loader, $filter)`.
    pub fn new(loader: ChoiceLoaderRef, filter: Callable) -> Self {
        Self {
            decorated_loader: loader,
            filter,
            choices: LoadedChoices::default(),
        }
    }

    /// The decorated loader.
    pub fn decorated_loader(&self) -> &ChoiceLoaderRef {
        &self.decorated_loader
    }

    /// The filter.
    pub const fn filter(&self) -> &Callable {
        &self.filter
    }
}

impl AbstractChoiceLoader for FilterChoiceLoaderDecorator {
    fn load_choices(&self) -> Result<PhpArray, Error> {
        let list = self.decorated_loader.load_choice_list(None)?;
        let structured_values = list.get_structured_values()?;

        if list
            .get_values()?
            .values()
            .eq_by_identity(structured_values.values())
        {
            // array_combine($list->getOriginalKeys(), $list->getChoices())
            let mut combined = PhpArray::new();
            for (key, choice) in list
                .get_original_keys()?
                .values()
                .zip(list.get_choices()?.values())
            {
                combined.insert(crate::php::array_key(key)?, choice.clone());
            }
            return array_filter(&combined, Some(&self.filter));
        }

        let mut choices = PhpArray::new();
        for (group, values) in structured_values.iter() {
            if let Value::Array(values) = values {
                if !values.is_empty() {
                    let filtered =
                        array_filter(&list.get_choices_for_values(values)?, Some(&self.filter))?;
                    if !filtered.is_empty() {
                        choices.insert(group.clone(), Value::from(filtered));
                    }
                }
                // filter empty groups
                continue;
            }

            let filtered = array_filter(
                &list.get_choices_for_values(&PhpArray::list([values.clone()]))?,
                Some(&self.filter),
            )?;
            if let Some(choice) = filtered.get(&php2rs_compatibility_tools::value::Key::Int(0)) {
                choices.insert(group.clone(), choice.clone());
            }
        }

        Ok(choices)
    }

    fn loaded_choices(&self) -> &LoadedChoices {
        &self.choices
    }
}

/// `array_values($a) === array_values($b)` over two value sequences.
trait EqByIdentity<'a>: Iterator<Item = &'a Value> + Sized {
    fn eq_by_identity(self, other: impl Iterator<Item = &'a Value>) -> bool {
        let mut other = other;
        for a in self {
            match other.next() {
                Some(b) if a.identical(b) => {}
                _ => return false,
            }
        }
        other.next().is_none()
    }
}

impl<'a, I: Iterator<Item = &'a Value>> EqByIdentity<'a> for I {}

impl ChoiceLoaderInterface for FilterChoiceLoaderDecorator {
    fn load_choice_list(&self, value: Option<&Callable>) -> Result<ChoiceListRef, Error> {
        self.abstract_load_choice_list(value)
    }

    fn load_choices_for_values(
        &self,
        values: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        array_filter(
            &self
                .decorated_loader
                .load_choices_for_values(values, value)?,
            Some(&self.filter),
        )
    }

    fn load_values_for_choices(
        &self,
        choices: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        self.decorated_loader
            .load_values_for_choices(&array_filter(choices, Some(&self.filter))?, value)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
