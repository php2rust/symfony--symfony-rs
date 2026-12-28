//! Port of Symfony\Component\Form\ChoiceList\Factory\ChoiceListFactoryInterface.php.
//!
//! The `callable` and `mixed` arguments are PHP values, as the choice
//! type passes its options.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Factory/ChoiceListFactoryInterface.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::choice_list::ChoiceListRef;
use crate::choice_list::loader::ChoiceLoaderRef;
use crate::choice_list::view::ChoiceListViewRef;
use crate::exception::Error;

/// A shared choice list factory.
pub type ChoiceListFactoryRef = Arc<dyn ChoiceListFactoryInterface>;

/// The arguments of `createView()` after the list, as PHP values:
/// `null` is [`Value::Null`], a callable is a closure object
/// ([`crate::Callable::to_value`]). The decorators take more than the
/// default factory: property paths (strings) and cache options.
#[derive(Debug, Clone)]
pub struct ViewOptions {
    /// `$preferredChoices`: an array, a callable or `null`.
    pub preferred_choices: Value,
    /// `$label`: a callable, `false` or `null`.
    pub label: Value,
    /// `$index`: a callable or `null`.
    pub index: Value,
    /// `$groupBy`: a callable or `null`.
    pub group_by: Value,
    /// `$attr`: an array, a callable or `null`.
    pub attr: Value,
    /// `$labelTranslationParameters`: an array or a callable (default
    /// `[]`).
    pub label_translation_parameters: Value,
    /// `$duplicatePreferredChoices` (default `true`).
    pub duplicate_preferred_choices: bool,
    /// `$help`: an array, a callable or `null`.
    pub help: Value,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            preferred_choices: Value::Null,
            label: Value::Null,
            index: Value::Null,
            group_by: Value::Null,
            attr: Value::Null,
            label_translation_parameters: Value::from(PhpArray::new()),
            duplicate_preferred_choices: true,
            help: Value::Null,
        }
    }
}

/// `ChoiceListFactoryInterface`: creates choice lists and their views.
pub trait ChoiceListFactoryInterface: Any + Send + Sync {
    /// `createListFromChoices($choices, $value, $filter)`: `$choices` is
    /// an array or a `\Traversable` object.
    ///
    /// # Errors
    ///
    /// A `TypeError` for choices that are not iterable; what the value
    /// callable throws.
    fn create_list_from_choices(
        &self,
        choices: &Value,
        value: &Value,
        filter: &Value,
    ) -> Result<ChoiceListRef, Error>;

    /// `createListFromLoader($loader, $value, $filter)`.
    ///
    /// # Errors
    ///
    /// What creating the list throws.
    fn create_list_from_loader(
        &self,
        loader: ChoiceLoaderRef,
        value: &Value,
        filter: &Value,
    ) -> Result<ChoiceListRef, Error>;

    /// `createView($list, ...)`.
    ///
    /// # Errors
    ///
    /// What loading the list or the callables throw.
    fn create_view(
        &self,
        list: &ChoiceListRef,
        options: &ViewOptions,
    ) -> Result<ChoiceListViewRef, Error>;
}
