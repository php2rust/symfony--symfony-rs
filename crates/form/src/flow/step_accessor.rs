//! Port of Symfony\Component\Form\Flow\StepAccessor\StepAccessorInterface.php
//! and PropertyPathStepAccessor.php.
//!
//! An accessor is a PHP object in the options (`step_accessor`): a
//! [`StepAccessorObject`] over the shared accessor.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Flow/StepAccessor/StepAccessorInterface.php Flow/StepAccessor/PropertyPathStepAccessor.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_property_access::PropertyPath;
use symfony_property_access::property_accessor::PropertyAccessorInterface;

use crate::choice_list::factory::property_access_decorator::PropertyAccessorRef;
use crate::exception::Error;

/// `StepAccessorInterface::class`.
pub const INTERFACE: &str = "Symfony\\Component\\Form\\Flow\\StepAccessor\\StepAccessorInterface";
/// `PropertyPathStepAccessor::class`.
pub const PROPERTY_PATH_CLASS: &str =
    "Symfony\\Component\\Form\\Flow\\StepAccessor\\PropertyPathStepAccessor";

/// `StepAccessorInterface`: reads and writes the current step in the
/// flow's data.
pub trait StepAccessorInterface: Send + Sync {
    /// `getStep($data, $default)`.
    ///
    /// # Errors
    ///
    /// What reading the data throws.
    fn get_step(&self, data: &Value, default: Option<&str>) -> Result<Option<String>, Error>;

    /// `setStep(&$data, $step)`.
    ///
    /// # Errors
    ///
    /// What writing the data throws.
    fn set_step(&self, data: &mut Value, step: &str) -> Result<(), Error>;

    /// The class name.
    fn class(&self) -> &'static str;
}

/// A shared step accessor.
pub type StepAccessorRef = Arc<dyn StepAccessorInterface>;

/// A property access error as this component's error.
fn access_error(error: &symfony_property_access::exception::Error) -> Error {
    Error::php(error.to_thrown())
}

/// `PropertyPathStepAccessor`: the step at a property path of the data.
pub struct PropertyPathStepAccessor {
    property_accessor: PropertyAccessorRef,
    property_path: PropertyPath,
}

impl std::fmt::Debug for PropertyPathStepAccessor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PropertyPathStepAccessor")
            .field("property_path", &self.property_path)
            .finish_non_exhaustive()
    }
}

impl PropertyPathStepAccessor {
    /// `new PropertyPathStepAccessor($propertyAccessor, $propertyPath)`.
    pub fn new(property_accessor: PropertyAccessorRef, property_path: PropertyPath) -> Self {
        Self {
            property_accessor,
            property_path,
        }
    }
}

impl StepAccessorInterface for PropertyPathStepAccessor {
    fn get_step(&self, data: &Value, default: Option<&str>) -> Result<Option<String>, Error> {
        let step = self
            .property_accessor
            .get_value(data, (&self.property_path).into())
            .map_err(|e| access_error(&e))?;
        if !step.is_truthy() {
            return Ok(default.map(str::to_owned));
        }
        Ok(step
            .to_php_string()
            .map(|step| step.to_string_lossy().into_owned()))
    }

    fn set_step(&self, data: &mut Value, step: &str) -> Result<(), Error> {
        self.property_accessor
            .set_value(data, (&self.property_path).into(), Value::from(step))
            .map_err(|e| access_error(&e))
    }

    fn class(&self) -> &'static str {
        PROPERTY_PATH_CLASS
    }
}

/// A step accessor as a PHP object.
#[derive(Clone)]
pub struct StepAccessorObject(pub StepAccessorRef);

impl std::fmt::Debug for StepAccessorObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("StepAccessorObject")
            .field(&self.0.class())
            .finish()
    }
}

impl StepAccessorObject {
    /// The accessor as a PHP value.
    pub fn value(accessor: StepAccessorRef) -> Value {
        Value::new_object(Self(accessor))
    }

    /// The accessor a value holds.
    pub fn of(value: &Value) -> Option<StepAccessorRef> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.0))
    }
}

impl PhpObject for StepAccessorObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(INTERFACE) || class.eq_ignore_ascii_case(self.0.class())
    }
}
