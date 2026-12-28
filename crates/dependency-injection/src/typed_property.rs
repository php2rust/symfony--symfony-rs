//! PHP's typed property assignment (`$object->$name = $value` on a
//! declared, typed property), in coercive typing mode: what
//! `ContainerBuilder::createService()` does when it sets a definition's
//! properties. The value is checked against the property type the class
//! metadata declares, and scalars are converted as PHP converts them;
//! a value the type does not accept is a `TypeError` with PHP's message.
//! Intersection types and `callable` accept any object; a property the
//! metadata does not declare, or declares without a type, accepts any
//! value.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::numeric::{Number, numeric_value};

use crate::class_metadata::{ClassRegistry, PropertyMetadata};
use crate::exception::{Error, ErrorKind, Result};

/// The declared property `$name` of `class` or of one of its parents,
/// with the class that declares it.
fn declared_property(
    classes: &ClassRegistry,
    class: &str,
    name: &str,
) -> Option<(String, PropertyMetadata)> {
    let mut current = classes.class(class);
    while let Some(metadata) = current {
        if let Some(property) = metadata
            .properties
            .iter()
            .find(|p| p.name == name && !p.is_static)
        {
            return Some((metadata.name.clone(), property.clone()));
        }
        current = metadata.parent.as_deref().and_then(|p| classes.class(p));
    }
    None
}

/// `$object->$name = $value` for an object of `class`: the value PHP
/// stores, or the `TypeError` it throws.
pub fn coerce_property_value(
    classes: &ClassRegistry,
    class: &str,
    name: &str,
    value: Value,
) -> Result<Value> {
    let Some((declaring, property)) = declared_property(classes, class, name) else {
        return Ok(value);
    };
    let Some(type_) = property.type_.as_deref() else {
        return Ok(value);
    };
    coerce(classes, &declaring, type_, &value).ok_or_else(|| {
        Error::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "Cannot assign {} to property {declaring}::${name} of type {type_}",
                value.value_name()
            ),
        )
    })
}

/// The members of a type: `?T` is `T|null`.
fn members(type_: &str) -> Vec<&str> {
    match type_.strip_prefix('?') {
        Some(inner) => vec![inner, "null"],
        None => type_.split('|').map(str::trim).collect(),
    }
}

/// Whether `value` is of the type `member` without a conversion.
fn matches(classes: &ClassRegistry, self_class: &str, member: &str, value: &Value) -> bool {
    let member = member.trim_start_matches('\\');
    match member.to_ascii_lowercase().as_str() {
        "mixed" => true,
        "null" => matches!(value, Value::Null),
        "int" => matches!(value, Value::Int(_)),
        "float" => matches!(value, Value::Float(_)),
        "string" => matches!(value, Value::String(_)),
        "bool" => matches!(value, Value::Bool(_)),
        "true" => matches!(value, Value::Bool(true)),
        "false" => matches!(value, Value::Bool(false)),
        "array" => matches!(value, Value::Array(_)),
        "iterable" => {
            matches!(value, Value::Array(_)) || is_instance(classes, value, "Traversable")
        }
        "object" | "callable" => value.as_object().is_some(),
        "self" | "static" => is_instance(classes, value, self_class),
        _ if member.contains('&') => value.as_object().is_some(),
        _ => is_instance(classes, value, member),
    }
}

fn is_instance(classes: &ClassRegistry, value: &Value, class: &str) -> bool {
    value
        .as_object()
        .is_some_and(|object| object.instance_of(class) || classes.is_a(object.class(), class))
}

/// The value a scalar `value` converts to for the scalar type `target`,
/// in coercive mode.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "PHP's int and float conversions"
)]
fn convert(target: &str, value: &Value) -> Option<Value> {
    let float_to_int = |f: f64| {
        // a float that has no int value (INF, NAN, out of range) is refused
        (f.is_finite() && f >= i64::MIN as f64 && f < i64::MAX as f64).then(|| Value::Int(f as i64))
    };
    match (target, value) {
        ("int", Value::Float(f)) => float_to_int(*f),
        ("int", Value::Bool(b)) => Some(Value::Int(i64::from(*b))),
        ("int", Value::String(s)) => match numeric_value(s.as_bytes())? {
            Number::Int(i) => Some(Value::Int(i)),
            Number::Float(f) => float_to_int(f),
        },
        ("float", Value::Int(i)) => Some(Value::Float(*i as f64)),
        ("float", Value::Bool(b)) => Some(Value::Float(if *b { 1.0 } else { 0.0 })),
        ("float", Value::String(s)) => match numeric_value(s.as_bytes())? {
            Number::Int(i) => Some(Value::Float(i as f64)),
            Number::Float(f) => Some(Value::Float(f)),
        },
        ("string", Value::Int(_) | Value::Float(_) | Value::Bool(_)) => {
            value.to_php_string().map(Value::String)
        }
        ("string", Value::Object(object)) if object.is_stringable() => {
            object.to_php_string().map(Value::String)
        }
        ("bool", Value::Int(_) | Value::Float(_) | Value::String(_)) => {
            Some(Value::Bool(value.is_truthy()))
        }
        _ => None,
    }
}

/// The value `value` becomes for `type_`: itself when one member accepts
/// it, else the first scalar member (in PHP's order int, float, string,
/// bool) it converts to; `None` when there is none.
fn coerce(classes: &ClassRegistry, self_class: &str, type_: &str, value: &Value) -> Option<Value> {
    let members = members(type_);
    if members
        .iter()
        .any(|member| matches(classes, self_class, member, value))
    {
        return Some(value.clone());
    }
    if matches!(value, Value::Null | Value::Array(_)) {
        return None;
    }
    let declared = |name: &str| members.iter().any(|m| m.eq_ignore_ascii_case(name));
    ["int", "float", "string", "bool"]
        .into_iter()
        .filter(|target| declared(target))
        .find_map(|target| convert(target, value))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use rstest::{fixture, rstest};

    use super::*;
    use crate::class_metadata::ClassMetadata;

    #[fixture]
    fn classes() -> ClassRegistry {
        let mut classes = ClassRegistry::new();
        let property = |name: &str, type_: &str| PropertyMetadata {
            name: name.to_owned(),
            type_: Some(type_.to_owned()),
            ..PropertyMetadata::default()
        };
        classes.add_class(
            ClassMetadata::class("A")
                .with_property(property("count", "int"))
                .with_property(property("f", "?float"))
                .with_property(property("s", "string"))
                .with_property(property("b", "bool"))
                .with_property(property("u", "int|string"))
                .with_property(property("a", "?A")),
        );
        classes
    }

    /// Recorded with php:8.4.27-cli (`$o->$p = $v; var_dump($o->$p)`).
    #[rstest]
    #[case::numeric_with_spaces("count", Value::from(" 12 "), Value::Int(12))]
    #[case::fraction_to_int("count", Value::Float(1.5), Value::Int(1))]
    #[case::float_string_to_int("count", Value::from("1.5"), Value::Int(1))]
    #[case::exponent_to_int("count", Value::from("1e3"), Value::Int(1000))]
    #[case::bool_to_int("count", Value::Bool(true), Value::Int(1))]
    #[case::string_to_float("f", Value::from("3"), Value::Float(3.0))]
    #[case::int_to_string("s", Value::Int(12), Value::from("12"))]
    #[case::false_to_string("s", Value::Bool(false), Value::from(""))]
    #[case::string_to_bool("b", Value::from("x"), Value::Bool(true))]
    #[case::union_prefers_int("u", Value::Bool(true), Value::Int(1))]
    fn converts(
        classes: ClassRegistry,
        #[case] name: &str,
        #[case] value: Value,
        #[case] expected: Value,
    ) {
        assert!(
            coerce_property_value(&classes, "A", name, value)
                .unwrap()
                .identical(&expected)
        );
    }

    /// Recorded with php:8.4.27-cli.
    #[rstest]
    #[case::non_numeric(
        "count",
        Value::from("not-a-number"),
        "Cannot assign string to property A::$count of type int"
    )]
    #[case::leading_numeric(
        "count",
        Value::from("123abc"),
        "Cannot assign string to property A::$count of type int"
    )]
    #[case::empty_string(
        "count",
        Value::from(""),
        "Cannot assign string to property A::$count of type int"
    )]
    #[case::null(
        "count",
        Value::Null,
        "Cannot assign null to property A::$count of type int"
    )]
    #[case::infinity(
        "count",
        Value::Float(f64::INFINITY),
        "Cannot assign float to property A::$count of type int"
    )]
    #[case::bool_to_class(
        "a",
        Value::Bool(true),
        "Cannot assign true to property A::$a of type ?A"
    )]
    #[case::object_to_class("a", crate::service_object::ServiceObject::new("stdClass").into_value(), "Cannot assign stdClass to property A::$a of type ?A")]
    #[case::array_to_bool(
        "b",
        Value::Array(php2rs_compatibility_tools::value::PhpArray::new()),
        "Cannot assign array to property A::$b of type bool"
    )]
    fn refuses(
        classes: ClassRegistry,
        #[case] name: &str,
        #[case] value: Value,
        #[case] message: &str,
    ) {
        let e = coerce_property_value(&classes, "A", name, value).unwrap_err();
        assert_eq!(message, e.message());
    }
}
