//! Port of Symfony\Component\Form\Forms.php: the entry point of the form
//! component.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Forms.php

use crate::form_factory_builder::FormFactoryBuilder;
use crate::form_factory_interface::FormFactoryRef;

/// `Forms::createFormFactory()`: a form factory with the default
/// configuration.
pub fn create_form_factory() -> FormFactoryRef {
    create_form_factory_builder().get_form_factory()
}

/// `Forms::createFormFactoryBuilder()`: a form factory builder with the
/// default configuration (the core extension).
pub fn create_form_factory_builder() -> FormFactoryBuilder {
    FormFactoryBuilder::new(true)
}
