//! Port of Symfony\Component\Form\Extension\Core\DataMapper\DataMapper.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataMapper/DataMapper.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::data_accessor_interface::DataAccessorRef;
use crate::data_mapper_interface::DataMapperInterface;
use crate::exception::Error;
use crate::extension::core::data_accessor::{
    CallbackAccessor, ChainAccessor, PropertyPathAccessor,
};
use crate::extension::core::data_mapper::constructor_mapper;
use crate::form_interface::FormRef;

/// `DataMapper`: maps the view data to the children through a data
/// accessor (by default the `getter`/`setter` options, then property
/// paths).
pub struct DataMapper {
    data_accessor: DataAccessorRef,
}

impl std::fmt::Debug for DataMapper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DataMapper").finish_non_exhaustive()
    }
}

impl Default for DataMapper {
    fn default() -> Self {
        Self::new(None)
    }
}

/// `$data` is an array or an object.
fn is_array_or_object(data: &Value) -> bool {
    matches!(data, Value::Array(_) | Value::Object(_))
}

impl DataMapper {
    /// `new DataMapper($dataAccessor)`.
    pub fn new(data_accessor: Option<DataAccessorRef>) -> Self {
        Self {
            data_accessor: data_accessor.unwrap_or_else(|| {
                Arc::new(ChainAccessor::new(vec![
                    Arc::new(CallbackAccessor),
                    Arc::new(PropertyPathAccessor::new(None)),
                ]))
            }),
        }
    }

    /// `getDataAccessor()`.
    pub fn get_data_accessor(&self) -> &DataAccessorRef {
        &self.data_accessor
    }
}

impl DataMapperInterface for DataMapper {
    fn map_data_to_forms(&self, data: &Value, forms: &[FormRef]) -> Result<(), Error> {
        let empty = match data {
            Value::Null => true,
            Value::Array(array) => array.is_empty(),
            _ => false,
        };
        if !empty && !is_array_or_object(data) {
            return Err(Error::unexpected_type(data, "object, array or empty"));
        }
        for form in forms {
            let config = form.get_config();
            if !empty && config.get_mapped() && self.data_accessor.is_readable(data, form) {
                form.set_data(self.data_accessor.get_value(data, form)?)?;
            } else {
                form.set_data(config.get_data())?;
            }
        }
        Ok(())
    }

    fn map_forms_to_data(&self, forms: &[FormRef], data: &mut Value) -> Result<(), Error> {
        if matches!(data, Value::Null) {
            return Ok(());
        }
        if !is_array_or_object(data) {
            return Err(Error::unexpected_type(data, "object, array or empty"));
        }
        let forms = if matches!(data, Value::Object(_)) {
            constructor_mapper::map_forms_to_object(forms, data)?
        } else {
            forms.to_vec()
        };
        for form in &forms {
            let config = form.get_config();
            // Write-back is disabled if the form is not synchronized
            // (transformation failed), if the form was not submitted and if
            // the form is disabled (modification not allowed).
            if config.get_mapped()
                && form.is_submitted()
                && form.is_synchronized()
                && !form.is_disabled()
                && self.data_accessor.is_writable(data, form)
            {
                let value = form.get_data()?;
                self.data_accessor.set_value(data, value, form)?;
            }
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
