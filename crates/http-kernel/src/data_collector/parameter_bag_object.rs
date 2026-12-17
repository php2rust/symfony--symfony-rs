//! A `ParameterBag` as the profiler's templates read it: what the request
//! collector's getters return (`collector.requestquery`), with `all()`,
//! `keys()`, `get()`, `has()` and `count()`.
//!
//! Upstream: none

use php_value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_http_foundation::parameter_bag::ParameterBag;

/// `ParameterBag::class`.
pub const CLASS: &str = "Symfony\\Component\\HttpFoundation\\ParameterBag";

/// A `ParameterBag` object.
#[derive(Debug)]
pub struct ParameterBagObject(pub ParameterBag);

impl ParameterBagObject {
    /// The bag as a PHP object.
    pub fn value(bag: ParameterBag) -> Value {
        Value::new_object(Self(bag))
    }
}

/// The key a template gives (`bag.get(key)`).
fn key(arguments: &[Value]) -> String {
    match arguments.first() {
        Some(Value::Int(i)) => i.to_string(),
        Some(value) => value
            .to_php_string()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
        None => String::new(),
    }
}

impl PhpObject for ParameterBagObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CLASS)
            || class.eq_ignore_ascii_case("IteratorAggregate")
            || class.eq_ignore_ascii_case("Traversable")
            || class.eq_ignore_ascii_case("Countable")
    }

    /// `getIterator()`: the parameters.
    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(Ok(self
            .0
            .iter()
            .map(|(k, v)| {
                let key = match k {
                    Key::Int(i) => Value::Int(*i),
                    Key::Str(s) => Value::String(s.clone()),
                };
                (key, v.clone())
            })
            .collect()))
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        Some(Ok(i64::try_from(self.0.count()).unwrap_or(i64::MAX)))
    }

    fn methods(&self) -> Vec<String> {
        ["all", "keys", "get", "has", "count"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "all" => Value::Array(self.0.all().clone()),
            "keys" => Value::Array(PhpArray::list(self.0.keys().into_iter().map(|k| match k {
                Key::Int(i) => Value::Int(i),
                Key::Str(s) => Value::String(s),
            }))),
            "get" => self.0.get(
                &key(arguments),
                arguments.get(1).cloned().unwrap_or_default(),
            ),
            "has" => Value::Bool(self.0.has(&key(arguments))),
            "count" => Value::Int(i64::try_from(self.0.count()).unwrap_or(i64::MAX)),
            _ => return None,
        }))
    }
}
