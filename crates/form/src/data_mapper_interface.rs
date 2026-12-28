//! Port of Symfony\Component\Form\DataMapperInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form DataMapperInterface.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::exception::Error;
use crate::form_interface::FormRef;

/// A shared data mapper.
pub type DataMapperRef = Arc<dyn DataMapperInterface>;

/// `DataMapperInterface`: maps a compound form's view data to its
/// children and back. `forms` is what PHP iterates: the children, with
/// the children of `inherit_data` children in their place.
pub trait DataMapperInterface: Any + Send + Sync {
    /// `mapDataToForms($viewData, $forms)`.
    ///
    /// # Errors
    ///
    /// `UnexpectedTypeException` for data that is not an array, an object
    /// or empty; what reading the data or setting a child's data throws.
    fn map_data_to_forms(&self, view_data: &Value, forms: &[FormRef]) -> Result<(), Error>;

    /// `mapFormsToData($forms, &$viewData)`.
    ///
    /// # Errors
    ///
    /// `UnexpectedTypeException` for data that is not an array, an object
    /// or null; what writing the data throws.
    fn map_forms_to_data(&self, forms: &[FormRef], view_data: &mut Value) -> Result<(), Error>;

    /// The mapper as `Any`, for `instanceof`.
    fn as_any(&self) -> &dyn Any;
}
