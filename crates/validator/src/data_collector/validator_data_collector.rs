//! Port of Symfony\Component\Validator\DataCollector\ValidatorDataCollector.php:
//! the `validate()` calls a [`TraceableValidator`] recorded, cloned for
//! the profiler on kernel terminate.
//!
//! The `FormInterface` caster reads the form through its PHP object's
//! methods (`getName()`, `getData()`,
//! `getConfig()->getType()->getInnerType()`): symfony/form depends on this
//! crate, so it cannot be named here. A method the object does not have
//! throws `Error` "Call to undefined method", as PHP would.
//!
//! Upstream: symfony/validator DataCollector/ValidatorDataCollector.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{
    DataCollector, DataCollectorInterface, LateDataCollectorInterface,
};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::collector::ProfiledCollector;
use symfony_http_kernel::template_getters;
use symfony_var_dumper::Data;
use symfony_var_dumper::caster::caster::Caster;
use symfony_var_dumper::caster::class_stub;
use symfony_var_dumper::cloner::abstract_cloner::{CasterFn, caster};

use crate::validator::traceable_validator::TraceableValidator;

/// `ValidatorDataCollector::class`.
pub const CLASS: &str = "Symfony\\Component\\Validator\\DataCollector\\ValidatorDataCollector";

/// `FormInterface::class`.
const FORM_INTERFACE: &str = "Symfony\\Component\\Form\\FormInterface";

/// `ValidatorDataCollector`.
#[derive(Debug, Clone)]
pub struct ValidatorDataCollector {
    base: DataCollector,
    /// `null` in a collector `unserialize()` gives.
    validator: Option<Arc<TraceableValidator>>,
}

impl ValidatorDataCollector {
    /// `new ValidatorDataCollector($validator)`.
    pub fn new(validator: Arc<TraceableValidator>) -> Self {
        let mut collector = Self {
            base: DataCollector::new(),
            validator: Some(validator),
        };
        collector.reset();
        collector
    }

    /// The collector `unserialize()` gives from its `__serialize()` data:
    /// without a validator.
    pub fn from_serialized(data: &PhpArray) -> Self {
        let mut base = DataCollector::new();
        base.unserialize(data);
        Self {
            base,
            validator: None,
        }
    }

    /// `__serialize()`.
    pub fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    fn get(&self, name: &str) -> Value {
        match &self.base.data {
            Value::Array(data) => data.get(&Key::from(name)).cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        }
    }

    fn set(&mut self, name: &str, value: Value) {
        if !matches!(self.base.data, Value::Array(_)) {
            self.base.data = Value::Array(PhpArray::new());
        }
        if let Value::Array(data) = &mut self.base.data {
            data.insert(name, value);
        }
    }

    fn clone_var(&mut self, var: &Value) -> Data {
        self.base.clone_var_with(var, Self::get_casters())
    }

    /// `getCalls()`.
    pub fn get_calls(&self) -> Data {
        Data::from_value(&self.get("calls"))
            .cloned()
            .unwrap_or_else(|| Data::new(Vec::new()))
    }

    /// `getViolationsCount()`.
    pub fn get_violations_count(&self) -> i64 {
        match self.get("violations_count") {
            Value::Int(count) => count,
            _ => 0,
        }
    }

    /// `getCasters()`: the parent's, then one for `\Exception` (no
    /// `previous` or `trace`) and one for `FormInterface`.
    pub fn get_casters() -> Vec<(String, CasterFn)> {
        let mut casters = DataCollector::get_casters();
        casters.push((
            "Exception".to_owned(),
            caster(|_value, mut a, stub, _is_nested, _filter| {
                for k in [b"\0Exception\0previous".as_slice(), b"\0Exception\0trace"] {
                    let key = Key::from_bytes(k);
                    if a.get(&key).is_some_and(|v| !v.is_null()) {
                        a.remove(&key);
                        stub.cut += 1;
                    }
                }
                Ok(a)
            }),
        ));
        casters.push((
            FORM_INTERFACE.to_owned(),
            caster(|form, _a, _stub, _is_nested, _filter| {
                let inner_type =
                    call(&call(&call(form, "getConfig")?, "getType")?, "getInnerType")?;
                let type_class = match &inner_type {
                    Value::Object(object) => object.class().to_owned(),
                    other => other.debug_type(),
                };
                let mut a = PhpArray::new();
                a.insert(virtual_key("name"), call(form, "getName")?);
                a.insert(
                    virtual_key("type_class"),
                    class_stub::new(&type_class).to_value(),
                );
                a.insert(virtual_key("data"), call(form, "getData")?);
                Ok(a)
            }),
        ));
        casters
    }
}

/// `Caster::PREFIX_VIRTUAL.$name`.
fn virtual_key(name: &str) -> Key {
    Key::from_bytes(&[Caster::PREFIX_VIRTUAL.as_bytes(), name.as_bytes()].concat())
}

/// `$object->$method()`.
fn call(object: &Value, method: &str) -> Result<Value, Thrown> {
    let Value::Object(target) = object else {
        return Err(Thrown::new(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                object.debug_type()
            ),
            0,
        ));
    };
    target.call_method(method, &[]).unwrap_or_else(|| {
        Err(Thrown::new(
            "Error",
            format!("Call to undefined method {}::{method}()", target.class()),
            0,
        ))
    })
}

impl DataCollectorInterface for ValidatorDataCollector {
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&Throwable>,
    ) {
        // Everything is collected once, on kernel terminate.
    }

    fn get_name(&self) -> String {
        "validator".to_owned()
    }

    fn reset(&mut self) {
        let calls = self.clone_var(&Value::Array(PhpArray::new()));
        self.base.data = Value::Array(PhpArray::new());
        self.set("calls", calls.to_value());
        self.set("violations_count", Value::Int(0));
    }
}

impl LateDataCollectorInterface for ValidatorDataCollector {
    fn late_collect(&mut self) {
        let Some(validator) = self.validator.clone() else {
            return;
        };
        let collected = validator.get_collected_data();
        let violations_count = collected
            .iter()
            .map(|call| i64::try_from(call.violations.len()).unwrap_or(i64::MAX))
            .sum();
        let calls = self.clone_var(&validator.collected_data_value());
        self.set("calls", calls.to_value());
        self.set("violations_count", Value::Int(violations_count));
    }
}

impl ProfiledCollector for ValidatorDataCollector {
    fn class(&self) -> &str {
        CLASS
    }

    template_getters! { self, _arguments;
        "getCalls" => self.get_calls().to_value(),
        "getViolationsCount" => Value::Int(self.get_violations_count()),
    }

    fn serialize(&self) -> PhpArray {
        Self::serialize(self)
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn late_collect(&mut self) -> bool {
        LateDataCollectorInterface::late_collect(self);
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
