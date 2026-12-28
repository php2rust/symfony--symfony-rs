//! Port of Symfony\Component\Form\ChoiceList\Factory\Cache\ChoiceLoader.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Factory/Cache/ChoiceLoader.php

use std::any::Any;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::callable::Callable;
use crate::choice_list::ChoiceListRef;
use crate::choice_list::factory::cache::abstract_static_option;
use crate::choice_list::loader::{ChoiceLoaderInterface, ChoiceLoaderRef};
use crate::exception::Error;

/// `ChoiceLoader`: a cacheable `choice_loader` option of a form type or
/// type extension.
pub struct ChoiceLoader {
    option: ChoiceLoaderRef,
}

impl std::fmt::Debug for ChoiceLoader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChoiceLoader").finish_non_exhaustive()
    }
}

impl ChoiceLoader {
    /// The class name.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\ChoiceList\\Factory\\Cache\\ChoiceLoader";

    /// `new ChoiceLoader($formType, $option, $vary)`: `form_type` is the
    /// form type or type extension object.
    pub fn new<T: ?Sized>(form_type: &T, option: ChoiceLoaderRef, vary: &Value) -> Self {
        Self {
            option: abstract_static_option::loader(Self::CLASS, form_type, option, vary),
        }
    }

    /// [`ChoiceLoader::new`] for the form type with the id `form_type_id`
    /// ([`object_id`](crate::choice_list::factory::caching_factory_decorator::object_id)):
    /// for an option closure, which cannot keep a reference to the type.
    pub fn for_id(form_type_id: i64, option: ChoiceLoaderRef, vary: &Value) -> Self {
        Self {
            option: abstract_static_option::loader_for_id(Self::CLASS, form_type_id, option, vary),
        }
    }

    /// `getOption()`.
    pub const fn get_option(&self) -> &ChoiceLoaderRef {
        &self.option
    }
}

impl ChoiceLoaderInterface for ChoiceLoader {
    fn load_choice_list(&self, value: Option<&Callable>) -> Result<ChoiceListRef, Error> {
        self.option.load_choice_list(value)
    }

    fn load_choices_for_values(
        &self,
        values: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        self.option.load_choices_for_values(values, value)
    }

    fn load_values_for_choices(
        &self,
        choices: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        self.option.load_values_for_choices(choices, value)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
