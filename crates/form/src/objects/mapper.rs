//! Data mappers as PHP objects, and those of an application's own classes.
//!
//! PHP's `mapFormsToData($forms, &$viewData)` changes its second argument.
//! A call by name cannot do this, so here the method gives the changed
//! `$viewData` back. An own mapper that gives `null` changed the object
//! that it got, or nothing.
//!
//! Upstream: none

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::ArrayIterator;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value};

use super::{Arguments, Called, call_own, is_one_of, type_error};
use crate::data_mapper_interface::{DataMapperInterface, DataMapperRef};
use crate::exception::Error;
use crate::form_interface::{FormRef, form_object, form_of};

/// `DataMapperInterface::class`.
pub const INTERFACE: &str = "Symfony\\Component\\Form\\DataMapperInterface";
/// `DataMapper::class`.
pub const DATA_MAPPER: &str = "Symfony\\Component\\Form\\Extension\\Core\\DataMapper\\DataMapper";

/// A data mapper of this port as a PHP object.
#[derive(Clone)]
pub struct MapperObject {
    class: &'static str,
    mapper: DataMapperRef,
}

impl fmt::Debug for MapperObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MapperObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl PhpObject for MapperObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[INTERFACE])
    }

    fn methods(&self) -> Vec<String> {
        ["mapDataToForms", "mapFormsToData"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Called {
        let arguments = Arguments(arguments);
        let (method, data, forms) = match name.to_ascii_lowercase().as_str() {
            "mapdatatoforms" => ("mapDataToForms", 0, 1),
            "mapformstodata" => ("mapFormsToData", 1, 0),
            _ => return None,
        };
        let method = format!("{}::{method}", self.class);
        let Some(forms) = forms_of(&arguments.get(forms)) else {
            let given = arguments.get(forms);
            return Some(Err(type_error(
                &method,
                (forms, "forms"),
                "Traversable",
                &given,
            )));
        };
        let mut data_value = arguments.get(data);
        let mapped = if data == 0 {
            self.mapper
                .map_data_to_forms(&data_value, &forms)
                .map(|()| Value::Null)
        } else {
            self.mapper
                .map_forms_to_data(&forms, &mut data_value)
                .map(|()| data_value)
        };
        Some(mapped.map_err(|error| error.to_thrown()))
    }
}

/// The forms of an iterable value.
fn forms_of(value: &Value) -> Option<Vec<FormRef>> {
    match value {
        Value::Array(forms) => forms.values().map(form_of).collect(),
        Value::Object(forms) => {
            let forms = forms.traverse()?.ok()?;
            forms.iter().map(|(_, form)| form_of(form)).collect()
        }
        _ => None,
    }
}

/// `mapper`, of the class `class`, as a PHP value. One of an application is
/// the object that the application made.
pub fn mapper_value(class: &'static str, mapper: &DataMapperRef) -> Value {
    if let Some(own) = mapper.as_any().downcast_ref::<OwnMapper>() {
        return Value::Object(own.0.clone());
    }
    Value::new_object(MapperObject {
        class,
        mapper: Arc::clone(mapper),
    })
}

/// The data mapper that a PHP value holds, or the object of an
/// application's own class.
pub fn mapper_of(value: &Value) -> Option<DataMapperRef> {
    let object = value.as_object()?;
    if let Some(object) = object.downcast_ref::<MapperObject>() {
        return Some(Arc::clone(&object.mapper));
    }
    object
        .instance_of(INTERFACE)
        .then(|| Arc::new(OwnMapper(object.clone())) as DataMapperRef)
}

/// A data mapper of an application's own class.
struct OwnMapper(Object);

impl OwnMapper {
    fn call(&self, method: &str, arguments: &[Value]) -> Result<Value, Error> {
        call_own(&self.0, method, arguments)?.ok_or_else(|| {
            let message = format!("Call to undefined method {}::{method}()", self.0.class());
            Error::from(Thrown::new("Error", message, 0))
        })
    }
}

/// `$forms`, as PHP gives them to a mapper: an iterator with their names.
fn iterator(forms: &[FormRef]) -> Value {
    let mut children = PhpArray::new();
    for form in forms {
        let name = form.get_name();
        children.insert(Key::from_bytes(name.as_bytes()), form_object(form));
    }
    Value::new_object(ArrayIterator::with_flags(children, 0))
}

impl DataMapperInterface for OwnMapper {
    fn map_data_to_forms(&self, view_data: &Value, forms: &[FormRef]) -> Result<(), Error> {
        self.call("mapDataToForms", &[view_data.clone(), iterator(forms)])
            .map(drop)
    }

    fn map_forms_to_data(&self, forms: &[FormRef], view_data: &mut Value) -> Result<(), Error> {
        let arguments = [iterator(forms), view_data.clone()];
        let changed = self.call("mapFormsToData", &arguments)?;
        if !changed.is_null() {
            *view_data = changed;
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
