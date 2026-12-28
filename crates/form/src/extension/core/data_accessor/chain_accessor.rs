//! Port of Symfony\Component\Form\Extension\Core\DataAccessor\ChainAccessor.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataAccessor/ChainAccessor.php

use std::any::Any;

use php2rs_compatibility_tools::value::Value;

use crate::data_accessor_interface::{DataAccessorInterface, DataAccessorRef};
use crate::exception::{Class, Error};
use crate::form_interface::FormRef;

/// `ChainAccessor`: the first accessor that can read (or write) does.
pub struct ChainAccessor {
    accessors: Vec<DataAccessorRef>,
}

impl std::fmt::Debug for ChainAccessor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChainAccessor").finish_non_exhaustive()
    }
}

impl ChainAccessor {
    /// `new ChainAccessor($accessors)`.
    pub fn new(accessors: Vec<DataAccessorRef>) -> Self {
        Self { accessors }
    }
}

impl DataAccessorInterface for ChainAccessor {
    fn get_value(&self, data: &Value, form: &FormRef) -> Result<Value, Error> {
        match self.accessors.iter().find(|a| a.is_readable(data, form)) {
            Some(accessor) => accessor.get_value(data, form),
            None => Err(Error::new(
                Class::Access,
                "Unable to read from the given form data as no accessor in the chain is able to read the data.",
            )),
        }
    }

    fn set_value(&self, data: &mut Value, value: Value, form: &FormRef) -> Result<(), Error> {
        match self.accessors.iter().find(|a| a.is_writable(data, form)) {
            Some(accessor) => accessor.set_value(data, value, form),
            None => Err(Error::new(
                Class::Access,
                "Unable to write the given value as no accessor in the chain is able to set the data.",
            )),
        }
    }

    fn is_readable(&self, data: &Value, form: &FormRef) -> bool {
        self.accessors.iter().any(|a| a.is_readable(data, form))
    }

    fn is_writable(&self, data: &Value, form: &FormRef) -> bool {
        self.accessors.iter().any(|a| a.is_writable(data, form))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
