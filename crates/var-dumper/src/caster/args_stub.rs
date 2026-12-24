//! Port of Symfony\Component\VarDumper\Caster\ArgsStub.php: the arguments
//! of a call, keyed by the names of the parameters they are given to.
//!
//! The parameters come from [`crate::reflection::function`]; a function
//! that was not registered is the `ReflectionException` case (the
//! arguments are listed without names).
//!
//! Upstream: symfony/var-dumper Caster/ArgsStub.php

use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};

use php2rs_compatibility_tools::value::reflection::ParameterKind;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::{cut_stub, enum_stub};
use crate::cloner::stub::{Kind, Stub, StubObject};
use crate::reflection;

/// `ArgsStub::$parameters`: `[$variadic, $params]` per `class::function`.
type Parameters = (String, Vec<String>);

static PARAMETERS: RwLock<Option<HashMap<String, Parameters>>> = RwLock::new(None);

/// `new ArgsStub($args, $function, $class)`.
pub fn new(args: &PhpArray, function: &str, class: Option<&str>) -> Arc<StubObject> {
    let parameters = parameters(function, class);

    let mut values: Vec<(Key, Value)> = args
        .iter()
        .map(|(k, v)| {
            let scalar = matches!(
                v,
                Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
            );
            let v = if scalar || StubObject::from_value(v).is_some() {
                v.clone()
            } else {
                cut_stub::new(v).to_value()
            };
            (k.clone(), v)
        })
        .collect();
    let Some((variadic, mut params)) = parameters else {
        return args_stub(values.into_iter().collect(), false);
    };
    if values.len() < params.len() {
        params.truncate(values.len());
    } else if values.len() > params.len() {
        // array_splice($values, count($params)): the rest, re-indexed
        let rest = values.split_off(params.len());
        let rest = PhpArray::list(rest.into_iter().map(|(_, v)| v));
        // array_splice() renumbers the keys; only the order counts below
        let next = Key::Int(i64::try_from(values.len()).unwrap_or(i64::MAX));
        values.push((next, enum_stub::new(rest, false).to_value()));
        params.push(variadic);
    }
    if params == ["..."] {
        let first = values
            .first()
            .and_then(|(_, v)| StubObject::from_value(v))
            .map(|stub| stub.get().value);
        let first = match first {
            Some(Value::Array(first)) => first,
            _ => PhpArray::new(),
        };
        return args_stub(first, false);
    }
    let combined = params
        .iter()
        .zip(values)
        .map(|(param, (_, v))| (Key::from(param.as_str()), v))
        .collect();
    args_stub(combined, true)
}

fn args_stub(values: PhpArray, dump_keys: bool) -> Arc<StubObject> {
    StubObject::new(
        Kind::ArgsStub(dump_keys),
        Stub {
            value: Value::Array(values),
            ..Stub::default()
        },
    )
}

/// `getParameters()`: `None` when the function is not known.
fn parameters(function: &str, class: Option<&str>) -> Option<Parameters> {
    let key = format!("{}::{function}", class.unwrap_or_default());
    if let Some(found) = PARAMETERS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .and_then(|cache| cache.get(&key))
    {
        return Some(found.clone());
    }
    let function_info = reflection::function(class, function)?;

    let mut variadic = "...".to_owned();
    let mut params = Vec::new();
    for parameter in &function_info.info.parameters {
        let mut k = format!("${}", parameter.name);
        if function_info.is_passed_by_reference(&parameter.name) {
            k = format!("&{k}");
        }
        if parameter.kind == ParameterKind::Variadic {
            variadic.push_str(&k);
        } else {
            params.push(k);
        }
    }
    let found = (variadic, params);
    PARAMETERS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(key, found.clone());
    Some(found)
}
