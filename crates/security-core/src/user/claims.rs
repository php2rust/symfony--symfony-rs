//! The constructor calls of `OidcUser` and `OAuth2User`:
//! `new OidcUser(...$claims)` binds the claims to the declared parameters
//! as PHP binds arguments (positional ones first, then by name), and
//! collects the others in the variadic `...$additionalClaims`.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::exception::Error;

/// The type of a declared parameter (each nullable).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Type {
    /// `array`.
    Array,
    /// `?string`.
    String,
    /// `string|array|null`.
    StringOrArray,
    /// `?bool`.
    Bool,
    /// `?int`.
    Int,
    /// `?array`.
    NullableArray,
    /// `?\DateTimeInterface`.
    Date,
}

impl Type {
    const fn name(self) -> &'static str {
        match self {
            Self::Array => "array",
            Self::String => "?string",
            Self::StringOrArray => "array|string|null",
            Self::Bool => "?bool",
            Self::Int => "?int",
            Self::NullableArray => "?array",
            Self::Date => "?DateTimeInterface",
        }
    }
}

/// A declared parameter: its name, type and default.
#[derive(Clone, Copy)]
pub(crate) struct Parameter {
    pub name: &'static str,
    pub kind: Type,
    pub default: fn() -> Value,
}

/// The bound arguments: one value per declared parameter, then the
/// variadic's.
pub(crate) struct Bound {
    pub values: Vec<Value>,
    pub additional: PhpArray,
}

/// Binds `$arguments` (int keys positional, string keys named) to the
/// parameters of `$class::__construct()`, coercing scalars as PHP does
/// without `strict_types`.
pub(crate) fn bind(
    class: &str,
    parameters: &[Parameter],
    arguments: &PhpArray,
) -> Result<Bound, Error> {
    let mut values: Vec<Option<Value>> = vec![None; parameters.len()];
    let mut additional = PhpArray::new();
    let mut position = 0;
    let mut named = false;

    for (key, value) in arguments.iter() {
        match key {
            Key::Int(_) => {
                if named {
                    return Err(Error::php(
                        "Error",
                        "Cannot use positional argument after named argument during unpacking",
                    ));
                }
                if position < parameters.len() {
                    values[position] = Some(value.clone());
                } else {
                    additional.push(value.clone()).map_err(|_| {
                        Error::php(
                            "Error",
                            "Cannot add element to the array as the next element is already occupied",
                        )
                    })?;
                }
                position += 1;
            }
            Key::Str(name) => {
                named = true;
                let name = name.to_string_lossy();
                match parameters.iter().position(|p| p.name == name) {
                    Some(index) if values[index].is_some() => {
                        return Err(Error::php(
                            "Error",
                            format!("Named parameter ${name} overwrites previous argument"),
                        ));
                    }
                    Some(index) => values[index] = Some(value.clone()),
                    None => {
                        if additional.contains_key(key) {
                            return Err(Error::php(
                                "Error",
                                format!("Named parameter ${name} overwrites previous argument"),
                            ));
                        }
                        additional.insert(key.clone(), value.clone());
                    }
                }
            }
        }
    }

    let values = parameters
        .iter()
        .zip(values)
        .enumerate()
        .map(|(index, (parameter, value))| match value {
            None => Ok((parameter.default)()),
            Some(value) => coerce(class, index + 1, parameter, &value),
        })
        .collect::<Result<_, _>>()?;
    Ok(Bound { values, additional })
}

/// The argument as the parameter's type takes it, or the `TypeError`.
fn coerce(
    class: &str,
    position: usize,
    parameter: &Parameter,
    value: &Value,
) -> Result<Value, Error> {
    let nullable = parameter.kind != Type::Array;
    let coerced = match (parameter.kind, value) {
        (_, Value::Null) if nullable => Some(value.clone()),
        (Type::Array | Type::NullableArray | Type::StringOrArray, Value::Array(_))
        | (Type::String | Type::StringOrArray, Value::String(_))
        | (Type::Bool, Value::Bool(_))
        | (Type::Int, Value::Int(_)) => Some(value.clone()),
        (Type::String | Type::StringOrArray, Value::Int(_) | Value::Float(_) | Value::Bool(_)) => {
            php2rs_compatibility_tools::value::ops::to_string(value)
                .ok()
                .map(Value::String)
        }
        (Type::String | Type::StringOrArray, Value::Object(object)) if object.is_stringable() => {
            php2rs_compatibility_tools::value::ops::to_string(value)
                .ok()
                .map(Value::String)
        }
        (Type::Bool, Value::Int(_) | Value::Float(_) | Value::String(_)) => {
            Some(Value::Bool(value.is_truthy()))
        }
        (Type::Int, Value::Bool(b)) => Some(Value::Int(i64::from(*b))),
        (Type::Int, Value::Float(f)) if f.fract() == 0.0 => Some(Value::Int(
            php2rs_compatibility_tools::value::ops::float_to_int(*f),
        )),
        (Type::Int, Value::String(s)) => {
            let text = s.to_string_lossy();
            text.trim().parse::<i64>().ok().map(Value::Int)
        }
        (Type::Date, Value::Object(object)) if object.instance_of("DateTimeInterface") => {
            Some(value.clone())
        }
        _ => None,
    };
    coerced.ok_or_else(|| {
        Error::php(
            "TypeError",
            format!(
                "{class}::__construct(): Argument #{position} (${}) must be of type {}, {} given",
                parameter.name,
                parameter.kind.name(),
                value.debug_type()
            ),
        )
    })
}

/// `$this->additionalClaims = $additionalClaims['additionalClaims'] ??
/// $additionalClaims`, a property of type `array`.
pub(crate) fn additional_claims(class: &str, additional: PhpArray) -> Result<PhpArray, Error> {
    match additional.get(&Key::from("additionalClaims")) {
        Some(Value::Array(claims)) => Ok(claims.clone()),
        Some(Value::Null) | None => Ok(additional),
        Some(other) => Err(Error::php(
            "TypeError",
            format!(
                "Cannot assign {} to property {class}::$additionalClaims of type array",
                other.debug_type()
            ),
        )),
    }
}

/// `null`.
pub(crate) const fn null() -> Value {
    Value::Null
}

/// `['ROLE_USER']`.
pub(crate) fn role_user() -> Value {
    Value::Array(PhpArray::list([Value::from("ROLE_USER")]))
}

/// The string of a bound `?string`.
pub(crate) fn string(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.to_string_lossy().into_owned()),
        _ => None,
    }
}

/// The roles of a bound `array $roles`.
pub(crate) fn roles(value: &Value) -> Vec<String> {
    match value {
        Value::Array(roles) => roles
            .values()
            .filter_map(|role| php2rs_compatibility_tools::value::ops::to_string(role).ok())
            .map(|role| role.to_string_lossy().into_owned())
            .collect(),
        _ => Vec::new(),
    }
}

/// The arguments of `new OidcUser(...$claims)` that `OidcUser::fromClaims()`
/// makes of the claims of an OIDC provider.
#[cfg(feature = "string")]
pub(crate) fn from_oidc(given: &PhpArray) -> PhpArray {
    use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, TimeZone};
    use php2rs_compatibility_tools::value::filter::{
        FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOLEAN, filter_var,
    };
    use symfony_string::AbstractString;

    let mut claims = given.clone();
    for (key, value) in given.iter() {
        claims.remove(key);
        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            continue;
        }
        let name = match key {
            Key::Int(index) => index.to_string(),
            Key::Str(name) => name.to_string_lossy().into_owned(),
        };
        let Ok(name) = symfony_string::u(&name).camel() else {
            continue;
        };
        let name = name.to_string();
        if fits(&name, value) {
            claims.insert(name.as_str(), value.clone());
        }
    }

    if let Some(updated_at) = claims.get(&Key::from("updatedAt")).cloned() {
        let timestamp = php2rs_compatibility_tools::value::ops::to_int(&updated_at);
        let date = DateTimeImmutable::from_timestamp(timestamp, 0, TimeZone::Offset(0));
        claims.insert("updatedAt", date.object());
    }

    // a string "false" would cast to true, so only a recognizable boolean is
    // kept, and any other value is dropped
    for flag in ["emailVerified", "phoneNumberVerified"] {
        let Some(value) = claims.get(&Key::from(flag)).cloned() else {
            continue;
        };
        match filter_var(
            &value,
            FILTER_VALIDATE_BOOLEAN,
            &Value::Int(FILTER_NULL_ON_FAILURE),
        ) {
            Ok(value @ Value::Bool(_)) => claims.insert(flag, value),
            _ => {
                claims.remove(&Key::from(flag));
            }
        }
    }
    claims
}

/// Whether the value can be the typed constructor argument of that name.
#[cfg(feature = "string")]
fn fits(name: &str, value: &Value) -> bool {
    let is_scalar = matches!(
        value,
        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
    );
    match name {
        "roles" | "address" | "additionalClaims" => matches!(value, Value::Array(_)),
        "emailVerified" | "phoneNumberVerified" => is_scalar,
        "updatedAt" => match value {
            Value::Int(_) | Value::Float(_) => true,
            Value::String(s) => {
                php2rs_compatibility_tools::value::numeric::is_numeric(s.as_bytes())
            }
            _ => false,
        },
        "userIdentifier" | "sub" | "name" | "givenName" | "familyName" | "middleName"
        | "nickname" | "preferredUsername" | "profile" | "picture" | "website" | "email"
        | "gender" | "birthdate" | "zoneinfo" | "locale" | "phoneNumber" => {
            is_scalar || matches!(value, Value::Object(object) if object.is_stringable())
        }
        _ => true,
    }
}
