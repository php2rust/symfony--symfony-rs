//! Port of Symfony\Component\Form\Extension\Core\DataAccessor\PropertyPathAccessor.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataAccessor/PropertyPathAccessor.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Thrown, Value};
use symfony_property_access::exception::Error as AccessError;
use symfony_property_access::property_path_builder::PathArg;
use symfony_property_access::{PropertyAccess, PropertyPath};

use crate::choice_list::factory::property_access_decorator::PropertyAccessorRef;
use crate::data_accessor_interface::DataAccessorInterface;
use crate::data_mapper_interface::DataMapperRef;
use crate::exception::{Class, Error};
use crate::extension::core::data_mapper::DataMapper;
use crate::form_interface::FormRef;

/// The property-access exception classes the accessor checks.
const NAMESPACE: &str = "Symfony\\Component\\PropertyAccess\\Exception\\";

/// `PropertyPathAccessor`: reads and writes the form's property path
/// with the property accessor.
pub struct PropertyPathAccessor {
    property_accessor: PropertyAccessorRef,
}

impl std::fmt::Debug for PropertyPathAccessor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PropertyPathAccessor")
            .finish_non_exhaustive()
    }
}

/// A property-access error as this component's error.
fn access_error(error: &AccessError) -> Error {
    Error::php(error.to_thrown())
}

impl PropertyPathAccessor {
    /// `new PropertyPathAccessor($propertyAccessor)`.
    pub fn new(property_accessor: Option<PropertyAccessorRef>) -> Self {
        Self {
            property_accessor: property_accessor
                .unwrap_or_else(|| Arc::new(PropertyAccess::create_property_accessor())),
        }
    }

    /// `getPropertyValue($data, $propertyPath)`.
    fn get_property_value(&self, data: &Value, path: &PropertyPath) -> Result<Value, Error> {
        match self.property_accessor.get_value(data, PathArg::Path(path)) {
            Ok(value) => Ok(value),
            Err(e) => {
                let access = e.is_a(&format!("{NAMESPACE}AccessException"));
                if access
                    && matches!(data, Value::Array(_))
                    && e.is_a(&format!("{NAMESPACE}NoSuchIndexException"))
                {
                    return Ok(Value::Null);
                }
                if !access || !e.is_a(&format!("{NAMESPACE}UninitializedPropertyException")) {
                    return Err(access_error(&e));
                }
                Ok(Value::Null)
            }
        }
    }

    /// `getDataMapper($form)`: the form's data mapper, or its nearest
    /// parent's.
    fn data_mapper(form: &FormRef) -> Option<DataMapperRef> {
        let mut form = Some(Arc::clone(form));
        while let Some(current) = form {
            if let Some(mapper) = current.get_config().get_data_mapper() {
                return Some(mapper);
            }
            form = current.get_parent();
        }
        None
    }
}

impl DataAccessorInterface for PropertyPathAccessor {
    fn get_value(&self, data: &Value, form: &FormRef) -> Result<Value, Error> {
        let Some(path) = form.get_property_path() else {
            return Err(Error::new(
                Class::Access,
                "Unable to read from the given form data as no property path is defined.",
            ));
        };
        self.get_property_value(data, &path)
    }

    fn set_value(&self, data: &mut Value, value: Value, form: &FormRef) -> Result<(), Error> {
        let Some(path) = form.get_property_path() else {
            return Err(Error::new(
                Class::Access,
                "Unable to write the given value as no property path is defined.",
            ));
        };

        let current = |data: &Value| -> Result<Value, Error> {
            if let Some(mapper) = Self::data_mapper(form)
                && let Some(mapper) = mapper.as_any().downcast_ref::<DataMapper>()
            {
                return mapper.get_data_accessor().get_value(data, form);
            }
            self.get_property_value(data, &path)
        };

        // If the field is of type DateTimeInterface and the data is the
        // same skip the update to keep the original object hash.
        if crate::php::instance_of(&value, "DateTimeInterface")
            && php2rs_compatibility_tools::value::compare::loose_equals(&value, &current(data)?)
        {
            return Ok(());
        }

        // If the data is identical to the value in $data, we are dealing
        // with a reference.
        if (!matches!(data, Value::Object(_))
            || !form.get_config().get_by_reference()
            || !value.identical(&current(data)?))
            && let Err(e) = self
                .property_accessor
                .set_value(data, PathArg::Path(&path), value)
        {
            if e.is_a(&format!("{NAMESPACE}NoSuchPropertyException")) {
                let mut thrown = Thrown::new(
                    e.class_name(),
                    format!(
                        "{} Make the property public, add a setter, or set the \"mapped\" field option in the form type to be false.",
                        e.to_thrown().message.to_string_lossy()
                    ),
                    0,
                );
                thrown.previous = Some(Box::new(e.to_thrown()));
                return Err(Error::php(thrown));
            }
            return Err(access_error(&e));
        }
        Ok(())
    }

    fn is_readable(&self, _data: &Value, form: &FormRef) -> bool {
        form.get_property_path().is_some()
    }

    fn is_writable(&self, _data: &Value, form: &FormRef) -> bool {
        form.get_property_path().is_some()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
