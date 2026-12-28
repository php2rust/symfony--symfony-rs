//! Port of Symfony\Component\Form\FormFactoryInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormFactoryInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::exception::Error;
use crate::form_builder_interface::FormBuilderRef;
use crate::form_interface::FormRef;

/// A shared form factory.
pub type FormFactoryRef = Arc<dyn FormFactoryInterface>;

/// `FormFactoryInterface`: creates forms and builders from type names
/// (class names).
pub trait FormFactoryInterface: Send + Sync {
    /// `create($type, $data, $options)`.
    ///
    /// # Errors
    ///
    /// What resolving the type or building the form throws.
    fn create(&self, type_: &str, data: Value, options: PhpArray) -> Result<FormRef, Error> {
        self.create_builder(type_, data, options)?.get_form()
    }

    /// `createNamed($name, $type, $data, $options)`.
    ///
    /// # Errors
    ///
    /// As [`FormFactoryInterface::create`].
    fn create_named(
        &self,
        name: &str,
        type_: &str,
        data: Value,
        options: PhpArray,
    ) -> Result<FormRef, Error> {
        self.create_named_builder(name, type_, data, options)?
            .get_form()
    }

    /// `createForProperty($class, $property, $data, $options)`.
    ///
    /// # Errors
    ///
    /// As [`FormFactoryInterface::create`].
    fn create_for_property(
        &self,
        class: &str,
        property: &str,
        data: Value,
        options: PhpArray,
    ) -> Result<FormRef, Error> {
        self.create_builder_for_property(class, property, data, options)?
            .get_form()
    }

    /// `createBuilder($type, $data, $options)`.
    ///
    /// # Errors
    ///
    /// As [`FormFactoryInterface::create`].
    fn create_builder(
        &self,
        type_: &str,
        data: Value,
        options: PhpArray,
    ) -> Result<FormBuilderRef, Error>;

    /// `createNamedBuilder($name, $type, $data, $options)`.
    ///
    /// # Errors
    ///
    /// As [`FormFactoryInterface::create`].
    fn create_named_builder(
        &self,
        name: &str,
        type_: &str,
        data: Value,
        options: PhpArray,
    ) -> Result<FormBuilderRef, Error>;

    /// `createBuilderForProperty($class, $property, $data, $options)`.
    ///
    /// # Errors
    ///
    /// As [`FormFactoryInterface::create`].
    fn create_builder_for_property(
        &self,
        class: &str,
        property: &str,
        data: Value,
        options: PhpArray,
    ) -> Result<FormBuilderRef, Error>;
}
