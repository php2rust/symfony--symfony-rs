//! Port of Symfony\Component\Form\ChoiceList\Loader\LazyChoiceLoader.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Loader/LazyChoiceLoader.php

use std::any::Any;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::PhpArray;

use crate::callable::Callable;
use crate::choice_list::loader::choice_loader_interface::{ChoiceLoaderInterface, ChoiceLoaderRef};
use crate::choice_list::{ArrayChoiceList, ChoiceListRef};
use crate::exception::Error;

/// `LazyChoiceLoader`: the list holds only the choices that were asked
/// for last.
pub struct LazyChoiceLoader {
    loader: ChoiceLoaderRef,
    choice_list: Mutex<Option<ChoiceListRef>>,
}

impl std::fmt::Debug for LazyChoiceLoader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LazyChoiceLoader").finish_non_exhaustive()
    }
}

impl LazyChoiceLoader {
    /// `new LazyChoiceLoader($loader)`.
    pub fn new(loader: ChoiceLoaderRef) -> Self {
        Self {
            loader,
            choice_list: Mutex::new(None),
        }
    }

    fn choice_list(&self) -> Option<ChoiceListRef> {
        self.choice_list
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set_choice_list(&self, list: ChoiceListRef) {
        *self
            .choice_list
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(list);
    }
}

impl ChoiceLoaderInterface for LazyChoiceLoader {
    fn load_choice_list(&self, value: Option<&Callable>) -> Result<ChoiceListRef, Error> {
        if let Some(list) = self.choice_list() {
            return Ok(list);
        }
        let list: ChoiceListRef = Arc::new(ArrayChoiceList::new(&PhpArray::new(), value.cloned())?);
        self.set_choice_list(list.clone());
        Ok(list)
    }

    fn load_choices_for_values(
        &self,
        values: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        let choices = self.loader.load_choices_for_values(values, value)?;
        self.set_choice_list(Arc::new(ArrayChoiceList::new(&choices, value.cloned())?));

        Ok(choices)
    }

    fn load_values_for_choices(
        &self,
        choices: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        let values = self.loader.load_values_for_choices(choices, value)?;

        let known = match self.choice_list() {
            Some(list) => Some(list.get_values_for_choices(choices)?),
            None => None,
        };
        // `!==` on arrays: the same pairs, in the same order, identical.
        let same = known.is_some_and(|known| {
            known.len() == values.len()
                && known
                    .iter()
                    .zip(values.iter())
                    .all(|((ka, va), (kb, vb))| ka == kb && va.identical(vb))
        });
        if !same {
            self.load_choices_for_values(&values, value)?;
        }

        Ok(values)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
