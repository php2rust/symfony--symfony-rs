//! Port of Symfony\Component\Form\ChoiceList\Loader\ChoiceLoaderInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Loader/ChoiceLoaderInterface.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;

use crate::callable::Callable;
use crate::choice_list::ChoiceListRef;
use crate::exception::Error;

/// A shared choice loader.
pub type ChoiceLoaderRef = Arc<dyn ChoiceLoaderInterface>;

/// `ChoiceLoaderInterface`: loads a choice list, or only the choices or
/// values asked for.
pub trait ChoiceLoaderInterface: Any + Send + Sync {
    /// `loadChoiceList($value)`.
    ///
    /// # Errors
    ///
    /// What loading the choices or the value callable throws.
    fn load_choice_list(&self, value: Option<&Callable>) -> Result<ChoiceListRef, Error>;

    /// `loadChoicesForValues($values, $value)`: keys are kept.
    ///
    /// # Errors
    ///
    /// What loading the choices or the value callable throws.
    fn load_choices_for_values(
        &self,
        values: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error>;

    /// `loadValuesForChoices($choices, $value)`: keys are kept.
    ///
    /// # Errors
    ///
    /// What loading the choices or the value callable throws.
    fn load_values_for_choices(
        &self,
        choices: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error>;

    /// The loader as `Any`, for `instanceof`.
    fn as_any(&self) -> &dyn Any;
}
