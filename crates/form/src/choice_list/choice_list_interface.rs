//! Port of Symfony\Component\Form\ChoiceList\ChoiceListInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/ChoiceListInterface.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;

use crate::exception::Error;

/// A shared choice list.
pub type ChoiceListRef = Arc<dyn ChoiceListInterface>;

/// `ChoiceListInterface`: a list of choices with unique string values.
/// A lazy list loads its choices on first use, so each method can throw
/// what the loader throws.
pub trait ChoiceListInterface: Any + Send + Sync {
    /// `getChoices()`: the choices by their values.
    ///
    /// # Errors
    ///
    /// What loading the choices throws.
    fn get_choices(&self) -> Result<PhpArray, Error>;

    /// `getValues()`: the values, a list of strings.
    ///
    /// # Errors
    ///
    /// What loading the choices throws.
    fn get_values(&self) -> Result<PhpArray, Error>;

    /// `getStructuredValues()`: the values by the original keys, with the
    /// groups as nested arrays.
    ///
    /// # Errors
    ///
    /// What loading the choices throws.
    fn get_structured_values(&self) -> Result<PhpArray, Error>;

    /// `getOriginalKeys()`: the original keys by the values.
    ///
    /// # Errors
    ///
    /// What loading the choices throws.
    fn get_original_keys(&self) -> Result<PhpArray, Error>;

    /// `getChoicesForValues($values)`: keys are kept; unknown values are
    /// left out.
    ///
    /// # Errors
    ///
    /// What loading the choices throws.
    fn get_choices_for_values(&self, values: &PhpArray) -> Result<PhpArray, Error>;

    /// `getValuesForChoices($choices)`: keys are kept; unknown choices
    /// are left out.
    ///
    /// # Errors
    ///
    /// What loading the choices or the value callback throws.
    fn get_values_for_choices(&self, choices: &PhpArray) -> Result<PhpArray, Error>;

    /// The list as `Any`, for `instanceof`.
    fn as_any(&self) -> &dyn Any;
}
