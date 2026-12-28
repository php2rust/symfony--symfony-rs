//! Port of Symfony\Component\Form\Extension\Core\DataAccessor\CallbackAccessor.php.
//!
//! The `getter` and `setter` options are closures ([`Callable`]); a
//! setter gets the data as a value, so it changes objects but not
//! arrays, as a PHP closure whose parameter is not a reference.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataAccessor/CallbackAccessor.php

use std::any::Any;

use php2rs_compatibility_tools::value::Value;

use crate::callable::Callable;
use crate::data_accessor_interface::DataAccessorInterface;
use crate::exception::{Class, Error};
use crate::form_interface::{FormRef, form_object};

/// `CallbackAccessor`: reads and writes through the `getter` and
/// `setter` options.
#[derive(Debug, Default)]
pub struct CallbackAccessor;

/// The option `name` of the form, unless it is `null`.
fn option(form: &FormRef, name: &str) -> Option<Value> {
    match form.get_config().get_option(name, Value::Null) {
        Value::Null => None,
        value => Some(value),
    }
}

/// `($callable)(...$arguments)`.
fn call(callable: &Value, arguments: &[Value]) -> Result<Value, Error> {
    match Callable::from_value(callable) {
        Some(callable) => callable.call(arguments),
        None => Err(Error::php(php2rs_compatibility_tools::value::Thrown::new(
            "Error",
            "Value not callable",
            0,
        ))),
    }
}

impl DataAccessorInterface for CallbackAccessor {
    fn get_value(&self, data: &Value, form: &FormRef) -> Result<Value, Error> {
        let Some(getter) = option(form, "getter") else {
            return Err(Error::new(
                Class::Access,
                "Unable to read from the given form data as no getter is defined.",
            ));
        };
        call(&getter, &[data.clone(), form_object(form)])
    }

    fn set_value(&self, data: &mut Value, value: Value, form: &FormRef) -> Result<(), Error> {
        let _ = value;
        let Some(setter) = option(form, "setter") else {
            return Err(Error::new(
                Class::Access,
                "Unable to write the given value as no setter is defined.",
            ));
        };
        call(
            &setter,
            &[data.clone(), form.get_data()?, form_object(form)],
        )?;
        Ok(())
    }

    fn is_readable(&self, _data: &Value, form: &FormRef) -> bool {
        option(form, "getter").is_some()
    }

    fn is_writable(&self, _data: &Value, form: &FormRef) -> bool {
        option(form, "setter").is_some()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
