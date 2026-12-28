//! Default values, and the properties that a class always has.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema SchemaGenerator.php

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::reflection::{ParameterInfo, ParameterKind, Type};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_type_info::class_table::{self, ClassKind};
use symfony_type_info::reflection::named;

use crate::array::has_type;
use crate::class_schema_resolver::native_class_schema_resolver::enum_value;
use crate::schema::array_object;

/// `\in_array($property, getMandatoryConstructorArguments($class))`: the
/// serializer cannot instantiate the class without these arguments: it
/// passes null to nullable ones and bypasses non-public constructors.
pub(super) fn is_mandatory_constructor_argument(class: &str, property: &str) -> bool {
    class_table::get(class).is_some_and(|entry| {
        entry
            .info
            .constructor()
            .filter(|constructor| constructor.is_public())
            .is_some_and(|constructor| {
                constructor.parameters.iter().any(|parameter| {
                    parameter.name == property
                        && parameter.default.is_none()
                        && parameter.kind != ParameterKind::Variadic
                        && !parameter.ty.as_ref().is_some_and(Type::allows_null)
                })
            })
    })
}

/// `isAlwaysInitialized($class, $property)`: whether a property is always
/// part of the normalized data: accessors and properties that have a
/// default value or are set by the constructor.
pub(super) fn is_always_initialized(class: &str, property: &str) -> bool {
    let Some(entry) = class_table::get(class) else {
        return true;
    };
    let Some(info) = entry.info.get_property(property) else {
        return true;
    };

    is_promoted(&info.class, property)
        || info.default.is_some()
        || info.ty.is_none()
        || entry
            .info
            .constructor()
            .is_some_and(|constructor| constructor.parameters.iter().any(|p| p.name == property))
}

/// `$reflection->isPromoted()` in the class that declares the property.
fn is_promoted(declaring_class: &str, property: &str) -> bool {
    class_table::get(declaring_class).is_some_and(|entry| {
        entry
            .source
            .promoted_properties
            .iter()
            .any(|promoted| promoted == property)
    })
}

/// `getDefaultValue($class, $property)`.
pub(super) fn property_default(class: &str, property: &str) -> Option<Value> {
    let entry = class_table::get(class)?;
    let info = entry.info.get_property(property)?;

    if is_promoted(&info.class, property) {
        let declaring_class = class_table::get(&info.class)?;
        return declaring_class
            .info
            .constructor()?
            .parameters
            .iter()
            .find(|parameter| parameter.name == property)
            .and_then(parameter_default);
    }

    info.default.clone()
}

/// The default value of a parameter that can be described.
pub(super) fn parameter_default(parameter: &ParameterInfo) -> Option<Value> {
    parameter
        .default
        .clone()
        .filter(|_| can_describe_default_value(parameter.ty.as_ref()))
}

/// `canDescribeDefaultValue($type)`: whether a default value of this type
/// can be described. Objects other than enums cannot, and getting them
/// would run their constructor.
fn can_describe_default_value(ty: Option<&Type>) -> bool {
    let Some(ty) = ty else {
        return true;
    };
    if let Some((name, _)) = named(ty) {
        return if Type::Named(name.to_owned()).is_builtin() {
            !name.eq_ignore_ascii_case("object")
        } else {
            class_table::get(name).is_some_and(|entry| matches!(entry.kind, ClassKind::Enum { .. }))
        };
    }

    match ty {
        Type::Union(types) => types.iter().any(|ty| can_describe_default_value(Some(ty))),
        _ => false,
    }
}

/// `normalizeDefaultValue($value, $schema)`: an empty array is a JSON array
/// for lists and a JSON object for maps, so it is only described when the
/// schema tells which one. `None` for a default value of null or one that
/// cannot be described.
pub(super) fn normalize(value: &Value, schema: &PhpArray) -> Option<Value> {
    if matches!(value, Value::Array(array) if array.is_empty()) {
        return if has_type(schema, "array") {
            Some(PhpArray::new().into())
        } else if has_type(schema, "object") {
            Some(array_object(PhpArray::new()))
        } else {
            None
        };
    }

    (!value.is_null() && is_encodable(value)).then(|| normalize_enums(value))
}

/// `isEncodableDefaultValue($value)`.
fn is_encodable(value: &Value) -> bool {
    match value {
        Value::Object(object) => object.downcast_ref::<EnumCase>().is_some(),
        Value::Array(array) => array.values().all(is_encodable),
        Value::Float(float) => float.is_finite(),
        Value::String(text) => std::str::from_utf8(text.as_bytes()).is_ok(),
        _ => true,
    }
}

/// `normalizeEnums($value)`.
fn normalize_enums(value: &Value) -> Value {
    match value {
        Value::Object(case) => enum_value(case),
        Value::Array(array) => array
            .iter()
            .map(|(key, value)| (key.clone(), normalize_enums(value)))
            .collect::<PhpArray>()
            .into(),
        value => value.clone(),
    }
}
