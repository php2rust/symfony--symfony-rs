//! Port of Symfony\Component\HttpKernel\DataCollector\DataCollector.php:
//! the state every data collector shares, its `$data` (an array, or the
//! `Data` of a clone), and `cloneVar()`.
//!
//! A collector embeds a [`DataCollector`] and implements
//! [`super::DataCollectorInterface`]. `ReflectionCaster::UNSET_CLOSURE_FILE_INFO`
//! is not among the casters: the reflection caster is not ported.
//!
//! Upstream: symfony/http-kernel DataCollector/DataCollector.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_error_handler::FlattenException;
use symfony_var_dumper::caster::cut_stub;
use symfony_var_dumper::cloner::data;
use symfony_var_dumper::{CasterFn, Data, StubObject, VarCloner, caster};

use super::stopwatch_event_object::is_of_class;

/// `DataCollector`'s `$data` and cloner.
#[derive(Clone)]
pub struct DataCollector {
    /// `array|Data $data`.
    pub data: Value,
    cloner: Option<VarCloner>,
}

impl Default for DataCollector {
    fn default() -> Self {
        Self {
            data: Value::Array(PhpArray::new()),
            cloner: None,
        }
    }
}

impl std::fmt::Debug for DataCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DataCollector")
            .field("data", &self.data)
            .finish_non_exhaustive()
    }
}

impl DataCollector {
    pub fn new() -> Self {
        Self::default()
    }

    /// `cloneVar($var)`: the variable as a serializable `Data`, with
    /// `casters` (`getCasters()` of the collector) added to the cloner the
    /// first time.
    pub fn clone_var_with(&mut self, var: &Value, casters: Vec<(String, CasterFn)>) -> Data {
        if let Some(data) = Data::from_value(var) {
            return data.clone();
        }
        let cloner = self.cloner.get_or_insert_with(|| {
            let mut cloner = VarCloner::default();
            cloner.set_max_items(-1);
            cloner.add_casters(casters);
            cloner
        });
        cloner.clone_var_filtered(var, 0)
    }

    /// `cloneVar($var)` with the default casters.
    pub fn clone_var(&mut self, var: &Value) -> Data {
        self.clone_var_with(var, Self::get_casters())
    }

    /// `getCasters()`: for any object, its properties holding objects
    /// (other than dates, stubs and the previous exception) are cut.
    pub fn get_casters() -> Vec<(String, CasterFn)> {
        vec![(
            "*".to_owned(),
            caster(|v, mut a, _stub, _is_nested, _filter| {
                if StubObject::from_value(v).is_none() {
                    let keys: Vec<(Key, Value)> =
                        a.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                    for (k, v) in keys {
                        let Value::Object(object) = &v else {
                            continue;
                        };
                        let name = k.bytes();
                        if object.instance_of("DateTimeInterface")
                            || matches!(
                                name.as_ref(),
                                b"\0Exception\0previous" | b"\0Error\0previous"
                            )
                            || StubObject::from_value(&v).is_some()
                        {
                            continue;
                        }
                        a.insert(k, cut_stub::new(&v).to_value());
                    }
                }
                Ok(a)
            }),
        )]
    }

    /// `__serialize()`: `['data' => $data]`.
    pub fn serialize(&self) -> PhpArray {
        let mut a = PhpArray::new();
        a.insert("data", self.data.clone());
        a
    }

    /// `__unserialize()`: the data from `data`, or from the protected
    /// property of an older serialization.
    pub fn unserialize(&mut self, data: &PhpArray) {
        self.data = data
            .get(&Key::from("data"))
            .or_else(|| data.get(&Key::from_bytes(b"\0*\0data")))
            .cloned()
            .map_or(Value::Null, |data| restore_data(&data));
    }

    /// `reset()`: `$data` is an empty array again.
    pub fn reset(&mut self) {
        self.data = Value::Array(PhpArray::new());
    }
}

/// `$data` as `unserialize()` makes it with var-dumper's classes loaded:
/// the `Data` and `FlattenException` objects that a storage read back as
/// other objects (an `__PHP_Incomplete_Class` or a generic object) are
/// objects of their class again.
fn restore_data(value: &Value) -> Value {
    match value {
        Value::Array(array) => Value::Array(
            array
                .iter()
                .map(|(key, value)| (key.clone(), restore_data(value)))
                .collect(),
        ),
        Value::Object(object) if object.downcast_ref::<Data>().is_none() => {
            let properties = object.properties();
            let restored = if is_of_class(object, &properties, data::CLASS) {
                Data::from_properties(&properties).map(|data| data.to_value())
            } else {
                flatten_exception(value).map(|exception| Value::new_object((*exception).clone()))
            };
            restored.unwrap_or_else(|| value.clone())
        }
        _ => value.clone(),
    }
}

/// The `FlattenException` that a stored profile holds; `None` for another
/// value, or for data that PHP's typed properties refuse.
fn flatten_exception(value: &Value) -> Option<Arc<FlattenException>> {
    let object = value.as_object()?;
    if let Some(exception) = object.downcast_ref::<FlattenException>() {
        return Some(Arc::new(exception.clone()));
    }
    let properties = object.properties();
    if !is_of_class(object, &properties, FlattenException::CLASS) {
        return None;
    }
    let prefix = format!("\0{}\0", FlattenException::CLASS);
    let properties: Vec<(String, Value)> = properties
        .iter()
        .filter_map(|(key, value)| {
            let key = key.bytes();
            let name = key.strip_prefix(prefix.as_bytes())?;
            Some((String::from_utf8_lossy(name).into_owned(), value.clone()))
        })
        .collect();
    FlattenException::from_serialized_properties(&properties, &flatten_exception)
        .ok()
        .map(Arc::new)
}
