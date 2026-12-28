//! Port of Symfony\Component\Form\DataAccessorInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form DataAccessorInterface.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::exception::Error;
use crate::form_interface::FormRef;

/// A shared data accessor.
pub type DataAccessorRef = Arc<dyn DataAccessorInterface>;

/// `DataAccessorInterface`: reads and writes a form's value in its
/// parent's view data (an array or an object).
pub trait DataAccessorInterface: Any + Send + Sync {
    /// `getValue($viewData, $form)`.
    ///
    /// # Errors
    ///
    /// `AccessException` when the value cannot be read.
    fn get_value(&self, view_data: &Value, form: &FormRef) -> Result<Value, Error>;

    /// `setValue(&$viewData, $value, $form)`.
    ///
    /// # Errors
    ///
    /// `AccessException` when the value cannot be written.
    fn set_value(&self, view_data: &mut Value, value: Value, form: &FormRef) -> Result<(), Error>;

    /// `isReadable($viewData, $form)`.
    fn is_readable(&self, view_data: &Value, form: &FormRef) -> bool;

    /// `isWritable($viewData, $form)`.
    fn is_writable(&self, view_data: &Value, form: &FormRef) -> bool;

    /// The accessor as `Any`, for `instanceof`.
    fn as_any(&self) -> &dyn Any;
}
