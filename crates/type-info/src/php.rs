//! PHP's checks on values that `accepts()` and `fromValue()` make:
//! `is_callable()`, `is_iterable()`, `instanceof` and `foreach`.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::object::is_instance;
use php2rs_compatibility_tools::value::{PhpObject, Thrown, Value};

use crate::class_table;

/// `$object instanceof $class`: what the object says of itself, or its
/// class's declaration in the class table.
pub fn instance_of(object: &dyn PhpObject, class: &str) -> bool {
    is_instance(object, class) || class_table::is_a(object.class(), class)
}

fn has_method(object: &dyn PhpObject, method: &str) -> bool {
    object
        .methods()
        .iter()
        .any(|m| m.eq_ignore_ascii_case(method))
        || object.class_info().is_some_and(|c| c.has_method(method))
        || class_has_method(object.class(), method)
}

fn class_has_method(class: &str, method: &str) -> bool {
    class_table::get(class).is_some_and(|e| e.info.has_method(method))
}

/// `is_callable($value)`: a closure, an object with `__invoke()`, a
/// declared function's name, `'Class::method'`, or `[$objectOrClass,
/// 'method']` for a method that exists.
pub fn is_callable(value: &Value) -> bool {
    match value {
        Value::Object(object) => {
            object.class().eq_ignore_ascii_case("Closure") || has_method(&**object, "__invoke")
        }
        Value::String(name) => {
            let name = String::from_utf8_lossy(name.as_bytes());
            match name.split_once("::") {
                Some((class, method)) => class_has_method(class, method),
                None => class_table::function_exists(&name),
            }
        }
        Value::Array(array) if array.len() == 2 && array.is_list() => {
            let mut items = array.values();
            let (Some(target), Some(Value::String(method))) = (items.next(), items.next()) else {
                return false;
            };
            let method = String::from_utf8_lossy(method.as_bytes());
            match target {
                Value::Object(object) => has_method(&**object, &method),
                Value::String(class) => {
                    class_has_method(&String::from_utf8_lossy(class.as_bytes()), &method)
                }
                _ => false,
            }
        }
        _ => false,
    }
}

/// `is_iterable($value)`: an array or a `\Traversable` object.
pub fn is_iterable(value: &Value) -> bool {
    match value {
        Value::Array(_) => true,
        Value::Object(object) => instance_of(&**object, "Traversable"),
        _ => false,
    }
}

/// An array, an `\IteratorAggregate` or an `\ArrayIterator`.
pub fn is_traversable_again(value: &Value) -> bool {
    match value {
        Value::Array(_) => true,
        Value::Object(object) => {
            instance_of(&**object, "IteratorAggregate") || instance_of(&**object, "ArrayIterator")
        }
        _ => false,
    }
}

/// `foreach ($value as $key => $item)`: the pairs of an array or of a
/// `\Traversable` object, or what its iteration threw. Empty for any
/// other value.
pub fn iterate(value: &Value) -> Result<Vec<(Value, Value)>, Thrown> {
    match value {
        Value::Array(array) => Ok(array
            .iter()
            .map(|(k, v)| (k.to_value(), v.clone()))
            .collect()),
        Value::Object(object) => object.traverse().unwrap_or_else(|| Ok(Vec::new())),
        _ => Ok(Vec::new()),
    }
}
