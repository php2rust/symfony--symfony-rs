//! `StreamReaderGenerator::generateTypeCheck()`: the check of a decoded
//! JSON value against the type a value transformer function declares, as
//! PHP code ([`code`]) and run ([`accepts`]).
//!
//! Upstream passes by the parameters taken by reference; reflection does
//! not tell them apart here, so they are checked too.
//!
//! Upstream: symfony/json-streamer Read/StreamReaderGenerator.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::Type;

/// The names of a type's parts, in the order `ReflectionUnionType` gives
/// them, or `None` for an intersection type.
fn names(ty: &Type) -> Option<Vec<String>> {
    const ORDER: [&str; 11] = [
        "callable", "object", "array", "string", "int", "float", "bool", "false", "true", "null",
        "",
    ];
    let mut names = Vec::new();
    for member in ty.union_members() {
        let Type::Named(name) = member else {
            return None;
        };
        names.push(name.clone());
    }
    // class names come first
    names.sort_by_key(|name| ORDER.iter().position(|n| n == name).map_or(0, |i| i + 1));
    Some(names)
}

fn named_code(name: &str) -> Option<String> {
    Some(match name {
        "string" | "int" | "bool" | "array" | "object" | "iterable" | "callable" => {
            format!("\\is_{name}($input)")
        }
        // ints are accepted for floats, even with strict types
        "float" => "(\\is_float($input) || \\is_int($input))".to_owned(),
        "true" | "false" | "null" => format!("{name} === $input"),
        _ => return None,
    })
}

/// The check of `$input`; `None` for a type that is not checked.
pub(crate) fn code(ty: &Type) -> Option<String> {
    let names = names(ty)?;
    let checks: Vec<String> = names
        .iter()
        .map(|name| named_code(name))
        .collect::<Option<_>>()?;
    Some(match (names.as_slice(), checks.as_slice()) {
        ([_], [check]) => check.clone(),
        // `?T` is a named type that allows null
        ([_, null], [check, _]) if null == "null" => format!("(null === $input || {check})"),
        _ => format!("({})", checks.join(" || ")),
    })
}

/// Whether `value` passes the check; `None` for a type that is not checked.
pub(crate) fn accepts(ty: &Type, value: &Value) -> Option<bool> {
    let mut accepted = false;
    for name in names(ty)? {
        accepted |= match name.as_str() {
            "string" => matches!(value, Value::String(_)),
            "int" => matches!(value, Value::Int(_)),
            "bool" => matches!(value, Value::Bool(_)),
            // a decoded JSON value is never a `\Traversable`
            "array" | "iterable" => matches!(value, Value::Array(_)),
            "object" => matches!(value, Value::Object(_)),
            "callable" => symfony_php_classes::is_callable(value),
            "float" => matches!(value, Value::Float(_) | Value::Int(_)),
            "true" => matches!(value, Value::Bool(true)),
            "false" => matches!(value, Value::Bool(false)),
            "null" => matches!(value, Value::Null),
            _ => return None,
        };
    }
    Some(accepted)
}
