//! Port of the Condition namespace of symfony/object-mapper: ready-made
//! `Map::if` conditions. Each is a PHP object (invoked through
//! `__invoke($value, $source, $target)`) and a Rust value.
//!
//! Upstream: none

pub mod class_rule;
pub mod class_rule_condition_callable_interface;
pub mod class_rule_list;
pub mod is_not_null;
pub mod source_class;
pub mod target_class;

pub use class_rule::ClassRule;
pub use class_rule_list::ClassRuleList;
pub use is_not_null::IsNotNull;
use php2rs_compatibility_tools::value::{Object, Thrown, Value};
pub use source_class::SourceClass;
pub use target_class::TargetClass;

/// The `($value, $source, $target)` arguments of a condition, checked as
/// PHP checks `object $source` and `?object $target`.
pub(crate) fn arguments<'a>(
    class: &str,
    arguments: &'a [Value],
) -> Result<(Value, &'a Object, Option<&'a Object>), Thrown> {
    let value = arguments.first().cloned().unwrap_or(Value::Null);
    let source = match arguments.get(1) {
        Some(Value::Object(source)) => source,
        other => {
            return Err(Thrown::new(
                if other.is_none() {
                    "ArgumentCountError"
                } else {
                    "TypeError"
                },
                match other {
                    None => format!(
                        "Too few arguments to function {class}::__invoke(), {} passed and exactly 3 expected",
                        arguments.len()
                    ),
                    Some(v) => format!(
                        "{class}::__invoke(): Argument #2 ($source) must be of type object, {} given",
                        v.value_name()
                    ),
                },
                0,
            ));
        }
    };
    let target = match arguments.get(2) {
        Some(Value::Object(target)) => Some(target),
        Some(Value::Null) => None,
        Some(v) => {
            return Err(Thrown::new(
                "TypeError",
                format!(
                    "{class}::__invoke(): Argument #3 ($target) must be of type ?object, {} given",
                    v.value_name()
                ),
                0,
            ));
        }
        None => {
            return Err(Thrown::new(
                "ArgumentCountError",
                format!(
                    "Too few arguments to function {class}::__invoke(), {} passed and exactly 3 expected",
                    arguments.len()
                ),
                0,
            ));
        }
    };
    Ok((value, source, target))
}

/// A list of class names given as a PHP value (`string|array`).
pub(crate) fn class_names(value: &Value) -> Vec<String> {
    match value {
        Value::Array(list) => list
            .values()
            .filter_map(|v| v.to_php_string().map(|s| s.to_string_lossy().into_owned()))
            .collect(),
        other => other
            .to_php_string()
            .map(|s| s.to_string_lossy().into_owned())
            .into_iter()
            .collect(),
    }
}
