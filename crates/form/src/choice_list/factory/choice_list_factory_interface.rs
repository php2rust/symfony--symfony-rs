//! Port of Symfony\Component\Form\ChoiceList\Factory\ChoiceListFactoryInterface.php.
//!
//! PHP's union-typed arguments are enums; `null` is `None`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Factory/ChoiceListFactoryInterface.php

use std::any::Any;
use std::sync::Arc;

use php_value::{PhpArray, Value};

use crate::callable::Callable;
use crate::choice_list::loader::ChoiceLoaderRef;
use crate::choice_list::view::ChoiceListView;
use crate::choice_list::{ChoiceListInterface, ChoiceListRef};
use crate::exception::Error;

/// A shared choice list factory.
pub type ChoiceListFactoryRef = Arc<dyn ChoiceListFactoryInterface>;

/// `array|callable` `$preferredChoices`.
#[derive(Debug, Clone)]
pub enum PreferredChoices {
    /// The preferred choices.
    Array(PhpArray),
    /// `$preferred($choice, $key, $value)`: anything but `false` is
    /// preferred, and orders the preferred views.
    Callable(Callable),
}

/// `callable|false` `$label`.
#[derive(Debug, Clone)]
pub enum LabelOption {
    /// `false`: no labels.
    False,
    /// `$label($choice, $key, $value)`.
    Callable(Callable),
}

/// `array|callable` `$attr` and `$labelTranslationParameters`.
#[derive(Debug, Clone)]
pub enum MapOption {
    /// Arrays by the choices' original keys.
    Array(PhpArray),
    /// `$attr($choice, $key, $value)`.
    Callable(Callable),
}

impl Default for MapOption {
    fn default() -> Self {
        Self::Array(PhpArray::new())
    }
}

/// The arguments of `createView()` after the list.
#[derive(Debug, Clone)]
pub struct ViewOptions {
    /// `$preferredChoices`.
    pub preferred_choices: Option<PreferredChoices>,
    /// `$label`.
    pub label: Option<LabelOption>,
    /// `$index`.
    pub index: Option<Callable>,
    /// `$groupBy`.
    pub group_by: Option<Callable>,
    /// `$attr`.
    pub attr: Option<MapOption>,
    /// `$labelTranslationParameters` (default `[]`).
    pub label_translation_parameters: MapOption,
    /// `$duplicatePreferredChoices` (default `true`).
    pub duplicate_preferred_choices: bool,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            preferred_choices: None,
            label: None,
            index: None,
            group_by: None,
            attr: None,
            label_translation_parameters: MapOption::default(),
            duplicate_preferred_choices: true,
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
        value: Option<Callable>,
        filter: Option<Callable>,
    ) -> Result<ChoiceListRef, Error>;

    /// `createListFromLoader($loader, $value, $filter)`.
    ///
    /// # Errors
    ///
    /// What creating the list throws.
    fn create_list_from_loader(
        &self,
        loader: ChoiceLoaderRef,
        value: Option<Callable>,
        filter: Option<Callable>,
    ) -> Result<ChoiceListRef, Error>;

    /// `createView($list, ...)`.
    ///
    /// # Errors
    ///
    /// What loading the list or the callables throw.
    fn create_view(
        &self,
        list: &dyn ChoiceListInterface,
        options: &ViewOptions,
    ) -> Result<ChoiceListView, Error>;
}
