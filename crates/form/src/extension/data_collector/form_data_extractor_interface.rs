//! Port of Symfony\Component\Form\Extension\DataCollector\FormDataExtractorInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/DataCollector/FormDataExtractorInterface.php

use php2rs_compatibility_tools::value::PhpArray;

use crate::exception::Error;
use crate::form_interface::FormRef;
use crate::form_view::FormViewRef;

/// Extracts arrays of information out of forms.
pub trait FormDataExtractorInterface: Send + Sync {
    /// `extractConfiguration($form)`: the configuration of the form.
    ///
    /// # Errors
    ///
    /// What reading the form's type throws.
    fn extract_configuration(&self, form: &FormRef) -> Result<PhpArray, Error>;

    /// `extractDefaultData($form)`: the default data of the form.
    ///
    /// # Errors
    ///
    /// What reading the form's data throws.
    fn extract_default_data(&self, form: &FormRef) -> Result<PhpArray, Error>;

    /// `extractSubmittedData($form)`: the submitted data of the form.
    ///
    /// # Errors
    ///
    /// What reading the form's data or errors throws.
    fn extract_submitted_data(&self, form: &FormRef) -> Result<PhpArray, Error>;

    /// `extractViewVariables($view)`: the view variables of the form.
    fn extract_view_variables(&self, view: &FormViewRef) -> PhpArray;
}
