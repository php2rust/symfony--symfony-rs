//! Port of Symfony\Component\Form\Extension\DataCollector\FormDataCollectorInterface.php.
//!
//! The collector is shared by the form listeners, the type proxies and
//! the profiler, so its methods take `&self`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/DataCollector/FormDataCollectorInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::exception::Error;
use crate::form_interface::FormRef;
use crate::form_view::FormViewRef;

/// A shared form data collector.
pub type FormDataCollectorRef = Arc<dyn FormDataCollectorInterface>;

/// Collects and structures information about forms.
pub trait FormDataCollectorInterface: Send + Sync {
    /// `collectConfiguration($form)`: stores configuration data of the
    /// given form and its children.
    ///
    /// # Errors
    ///
    /// What the data extractor throws.
    fn collect_configuration(&self, form: &FormRef) -> Result<(), Error>;

    /// `collectDefaultData($form)`: stores the default data of the given
    /// form and its children.
    ///
    /// # Errors
    ///
    /// What the data extractor throws.
    fn collect_default_data(&self, form: &FormRef) -> Result<(), Error>;

    /// `collectSubmittedData($form)`: stores the submitted data of the
    /// given form and its children.
    ///
    /// # Errors
    ///
    /// What the data extractor throws.
    fn collect_submitted_data(&self, form: &FormRef) -> Result<(), Error>;

    /// `collectViewVariables($view)`: stores the view variables of the
    /// given form view and its children.
    fn collect_view_variables(&self, view: &FormViewRef);

    /// `associateFormWithView($form, $view)`: specifies that the given
    /// objects represent the same conceptual form.
    fn associate_form_with_view(&self, form: &FormRef, view: &FormViewRef);

    /// `buildPreliminaryFormTree($form)`: assembles the data collected
    /// about the given form and its children as a tree-like data
    /// structure.
    fn build_preliminary_form_tree(&self, form: &FormRef);

    /// `buildFinalFormTree($form, $view)`: assembles the data collected
    /// about the given form and its children as a tree-like data
    /// structure, from the view tree.
    fn build_final_form_tree(&self, form: &FormRef, view: &FormViewRef);

    /// `getData()`: the collected data.
    fn get_data(&self) -> Value;
}
