//! Port of Symfony\Component\HttpKernel\Controller\ArgumentResolver\QueryParameterValueResolver.php
//! and Attribute/MapQueryParameter.php: a controller argument from a
//! query parameter, filtered with `filter_var()` by the argument's type
//! (`array`, `string`, `int`, `float`, `bool` or a backed enum).
//!
//! `filter_var()` is php-value's, which has no `FILTER_VALIDATE_FLOAT` and
//! no `FILTER_VALIDATE_REGEXP`: those two are done here (see
//! [`filter_value`]), checked against PHP 8.4.27. Their other options and
//! flags (`decimal`, `min_range`, `FILTER_FLAG_ALLOW_THOUSAND`, ...) are
//! refused with a `\LogicException`, never approximated; so are the
//! filters and options php-value refuses.
//!
//! Enums are declared in a [`Registry`] the resolver is given (PHP knows
//! them all); the backing type is the type of the cases' values.
//! A uid argument type is one of symfony/uid's classes, or an
//! application's subclass of one declared in the `DependencyInjection`
//! class registry given to [`QueryParameterValueResolver::with_uid_classes`]
//! (see [`UidValueResolver`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Controller/ArgumentResolver/QueryParameterValueResolver.php Attribute/MapQueryParameter.php

use std::sync::Arc;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::filter::{
    FILTER_DEFAULT, FILTER_NULL_ON_FAILURE, FILTER_REQUIRE_ARRAY, FILTER_REQUIRE_SCALAR,
    FILTER_VALIDATE_BOOL, FILTER_VALIDATE_FLOAT, FILTER_VALIDATE_INT, FILTER_VALIDATE_REGEXP,
    FilterError, filter_var,
};
use php2rs_compatibility_tools::value::object::{EnumCase, backed_enum_from};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_http_foundation::request_stack::RequestHandle;

use crate::argument_resolver::{VALUE_RESOLVER_CLASS, ValueResolverInterface};
use crate::controller_metadata::ArgumentMetadata;
use crate::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};
use crate::uid_value_resolver::{self, UidClass, UidValue, UidValueResolver};
use crate::value_resolver::near_miss;

/// `#[MapQueryParameter($name, $filter, $flags, $options, $resolver,
/// $validationFailedStatusCode)]`.
#[derive(Debug, Clone, PartialEq)]
pub struct MapQueryParameter {
    /// The name of the query parameter; `None` takes the argument's name.
    pub name: Option<PhpString>,
    /// The filter to pass to `filter_var()`; `None` deduces it from the
    /// type.
    pub filter: Option<i64>,
    /// `FILTER_FLAG_*` and `FILTER_NULL_ON_FAILURE`.
    pub flags: i64,
    /// The filter's options (`regexp`, `min_range`, ...).
    pub options: PhpArray,
    /// The class name of the resolver to use.
    pub resolver: String,
    /// The HTTP code to return if the validation fails.
    pub validation_failed_status_code: i64,
}

impl Default for MapQueryParameter {
    fn default() -> Self {
        Self {
            name: None,
            filter: None,
            flags: 0,
            options: PhpArray::new(),
            resolver: QueryParameterValueResolver::CLASS.to_owned(),
            validation_failed_status_code: 404,
        }
    }
}

impl MapQueryParameter {
    /// `Symfony\Component\HttpKernel\Attribute\MapQueryParameter`.
    pub const CLASS: &'static str = "Symfony\\Component\\HttpKernel\\Attribute\\MapQueryParameter";

    /// `new MapQueryParameter()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// As an attribute object.
    pub fn object(self) -> Value {
        Value::Object(Arc::new(self))
    }
}

impl php2rs_compatibility_tools::value::PhpObject for MapQueryParameter {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("resolver", Value::string(self.resolver.as_str()));
        properties.insert("disabled", Value::Bool(false));
        properties.insert("name", self.name.clone().map_or(Value::Null, Value::String));
        properties.insert("filter", self.filter.map_or(Value::Null, Value::Int));
        properties.insert("flags", Value::Int(self.flags));
        properties.insert("options", Value::Array(self.options.clone()));
        properties.insert(
            "validationFailedStatusCode",
            Value::Int(self.validation_failed_status_code),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(Self::CLASS) || class.eq_ignore_ascii_case(VALUE_RESOLVER_CLASS)
    }
}

/// The attribute, from the ported struct or another object's properties.
fn attribute_of(attribute: &Value) -> MapQueryParameter {
    let Value::Object(o) = attribute else {
        return MapQueryParameter::default();
    };
    if let Some(a) = o.downcast_ref::<MapQueryParameter>() {
        return a.clone();
    }
    let properties = o.properties();
    let get = |name: &str| properties.get(&Key::from(name));
    let int = |name: &str| match get(name) {
        Some(Value::Int(i)) => Some(*i),
        _ => None,
    };
    MapQueryParameter {
        name: get("name").and_then(Value::to_php_string),
        filter: int("filter"),
        flags: int("flags").unwrap_or(0),
        options: match get("options") {
            Some(Value::Array(options)) => options.clone(),
            _ => PhpArray::new(),
        },
        validation_failed_status_code: int("validationFailedStatusCode").unwrap_or(404),
        ..MapQueryParameter::default()
    }
}

/// `QueryParameterValueResolver`.
#[derive(Debug, Clone, Default)]
pub struct QueryParameterValueResolver {
    enums: Arc<Registry>,
    uids: UidValueResolver,
}

impl QueryParameterValueResolver {
    /// The class name.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\QueryParameterValueResolver";

    /// `new QueryParameterValueResolver()`, knowing the enums declared in
    /// `enums`.
    pub fn new(enums: Arc<Registry>) -> Self {
        Self {
            enums,
            uids: UidValueResolver::new(),
        }
    }

    /// The resolver, also knowing the application's uid classes declared
    /// in `classes`.
    #[must_use]
    pub fn with_uid_classes(
        mut self,
        classes: Option<Arc<symfony_dependency_injection::class_metadata::ClassRegistry>>,
    ) -> Self {
        self.uids = UidValueResolver::with_classes(classes);
        self
    }

    /// The filter the argument's type calls for, and the enum type for a
    /// backed enum.
    fn filter_for<'a>(
        &self,
        argument: &ArgumentMetadata,
        type_name: Option<&'a str>,
        attribute: &MapQueryParameter,
    ) -> Result<(i64, Option<&'a str>), Throwable> {
        let mut enum_type = None;
        let filter = match type_name {
            Some("array") => FILTER_DEFAULT,
            Some("string") => {
                if attribute.options.get(&Key::from("regexp")).is_some() {
                    FILTER_VALIDATE_REGEXP
                } else {
                    FILTER_DEFAULT
                }
            }
            Some("int") => FILTER_VALIDATE_INT,
            Some("float") => FILTER_VALIDATE_FLOAT,
            Some("bool") => FILTER_VALIDATE_BOOL,
            other => {
                let backing = other.and_then(|t| self.backing_type(t));
                enum_type = backing.and(other);
                match backing {
                    Some("int") => FILTER_VALIDATE_INT,
                    Some(_) => FILTER_DEFAULT,
                    None => {
                        return Err(PhpException::new(
                            PhpClass::LogicException,
                            format!(
                                "#[MapQueryParameter] cannot be used on controller argument \"{}${}\" of type \"{}\"; one of array, string, int, float, bool, uid or \\BackedEnum should be used.",
                                if argument.is_variadic() { "..." } else { "" },
                                argument.get_name(),
                                other.unwrap_or("mixed")
                            ),
                        )
                        .throwable());
                    }
                }
            }
        };
        Ok((filter, enum_type))
    }

    /// `isStaged()`: whether the value of the argument is left to the
    /// resolvers that follow.
    fn is_staged(&self, argument: &ArgumentMetadata) -> bool {
        argument.get_type().is_some_and(|type_name| {
            !argument.is_variadic()
                && argument.has_class_type()
                && self.uids.uid_class(type_name).is_none()
                && self.backing_type(type_name).is_none()
        })
    }

    /// `$type::from()` of a backed enum's values and
    /// `$uidType::fromString()` of a uid's (`null` when not one).
    fn convert(
        &self,
        mut value: Value,
        enum_type: Option<&str>,
        uid_type: Option<&UidClass>,
    ) -> Result<Value, Throwable> {
        if let Some(enum_type) = enum_type
            && !value.is_null()
        {
            let cases = self.enums.cases(enum_type).unwrap_or_default();
            let int = self.backing_type(enum_type) == Some("int");
            let enum_from = |value: &Value| enum_from(enum_type, cases, value, int);
            value = match value {
                Value::Array(array) => {
                    let mut mapped = PhpArray::new();
                    for (key, item) in array.iter() {
                        mapped.insert(key.clone(), enum_from(item));
                    }
                    Value::Array(mapped)
                }
                scalar => enum_from(&scalar),
            };
        }

        if let Some(uid_type) = uid_type {
            value = uid_from(uid_type, value)?;
        }

        Ok(value)
    }

    /// `(new \ReflectionEnum($type))->getBackingType()->getName()` when
    /// `$type` is a backed enum.
    fn backing_type(&self, type_name: &str) -> Option<&'static str> {
        self.enums.cases(type_name)?.iter().find_map(|case| {
            match case.downcast_ref::<EnumCase>()?.value()? {
                Value::Int(_) => Some("int"),
                Value::String(_) => Some("string"),
                _ => None,
            }
        })
    }
}

/// `$argument->hasDefaultValue() ? $argument->getDefaultValue() : null`.
pub(crate) fn missing_value(argument: &ArgumentMetadata) -> Result<Value, Throwable> {
    if argument.has_default_value() {
        argument.get_default_value()
    } else {
        Ok(Value::Null)
    }
}

/// `$type::from($value)`, or `null` for another type or a `\ValueError`. A
/// string for an `int` enum is read as `FILTER_VALIDATE_INT` does.
fn enum_from(
    type_name: &str,
    cases: &[php2rs_compatibility_tools::value::value::Object],
    value: &Value,
    int: bool,
) -> Value {
    let filtered;
    let value = if int && matches!(value, Value::String(_)) {
        filtered = filter_var(
            value,
            FILTER_VALIDATE_INT,
            &Value::Int(FILTER_NULL_ON_FAILURE),
        )
        .unwrap_or(Value::Null);
        &filtered
    } else {
        value
    };
    if !matches!(value, Value::Int(_) | Value::String(_)) {
        return Value::Null;
    }
    match backed_enum_from(type_name, cases, value) {
        Some(Ok(case)) => Value::Object(case),
        _ => Value::Null,
    }
}

/// `is_array($value) ? array_map($uidFrom, $value) : $uidFrom($value)`:
/// `$uidType::fromString()`, or `null` for a value that is not a string or
/// not a uid.
fn uid_from(uid_type: &UidClass, value: Value) -> Result<Value, Throwable> {
    let from = |value: &Value| {
        let Value::String(text) = value else {
            return Ok(Value::Null);
        };
        match uid_value_resolver::from_string(uid_type, text.as_bytes()) {
            Ok(uid) => Ok(UidValue::value(uid)),
            // a class that cannot make a uid
            Err(e) if e.downcast_ref::<PhpException>().is_some() => Err(e),
            Err(_) => Ok(Value::Null),
        }
    };
    let Value::Array(array) = value else {
        return from(&value);
    };
    let mut mapped = PhpArray::new();
    for (key, item) in array.iter() {
        mapped.insert(key.clone(), from(item)?);
    }
    Ok(Value::Array(mapped))
}

/// `(array) $value`.
fn to_array(value: Value) -> PhpArray {
    match value {
        Value::Array(array) => array,
        Value::Null => PhpArray::new(),
        other => PhpArray::list([other]),
    }
}

fn not_ported(what: impl std::fmt::Display) -> Throwable {
    PhpException::new(
        PhpClass::LogicException,
        format!("filter_var() with {what} is not ported."),
    )
    .throwable()
}

/// `filter_var($value, $filter, ['flags' => $flags, 'options' =>
/// $options])`, with `FILTER_NULL_ON_FAILURE` set, as the resolver calls
/// it.
fn filter_value(
    value: &Value,
    filter: i64,
    flags: i64,
    options: &PhpArray,
) -> Result<Value, Throwable> {
    let own = match filter {
        FILTER_VALIDATE_FLOAT => Own::Float,
        FILTER_VALIDATE_REGEXP => {
            let pattern = match options.get(&Key::from("regexp")) {
                Some(pattern) => pattern.to_php_string_or_stringable().unwrap_or_default(),
                None => {
                    return Err(PhpException::new(
                        PhpClass::ValueError,
                        "filter_var(): \"regexp\" option is missing",
                    )
                    .throwable());
                }
            };
            // PHP warns and fails every value for a pattern that does not
            // compile.
            Own::Regexp(Pcre::new(pattern.as_bytes()).ok().map(Box::new))
        }
        _ => {
            let mut arguments = PhpArray::new();
            arguments.insert("flags", Value::Int(flags));
            arguments.insert("options", Value::Array(options.clone()));
            return filter_var(value, filter, &Value::Array(arguments)).map_err(
                |error| -> Throwable {
                    match error {
                        FilterError::Thrown(thrown) => Arc::new(thrown),
                        FilterError::Unsupported(unsupported) => not_ported(unsupported),
                    }
                },
            );
        }
    };
    let known_options: &[&str] = match own {
        Own::Float => &[],
        Own::Regexp(_) => &["regexp"],
    };
    if let Some((key, _)) = options.iter().find(|(key, _)| {
        !key.as_str().is_some_and(|k| {
            known_options
                .iter()
                .any(|known| k.as_bytes() == known.as_bytes())
        })
    }) {
        return Err(not_ported(format_args!(
            "the {:?} option",
            key.to_value().to_php_string().unwrap_or_default()
        )));
    }
    let shape = FILTER_REQUIRE_ARRAY | FILTER_REQUIRE_SCALAR | FILTER_NULL_ON_FAILURE;
    if flags & !shape != 0 {
        return Err(not_ported(format_args!("flags {}", flags & !shape)));
    }
    Ok(match value {
        Value::Array(array) if flags & FILTER_REQUIRE_ARRAY != 0 => Value::Array(own.walk(array)),
        Value::Array(_) => Value::Null,
        _ if flags & FILTER_REQUIRE_ARRAY != 0 => Value::Null,
        scalar => own.scalar(scalar),
    })
}

/// The filters done here.
enum Own {
    Float,
    /// `None`: the pattern did not compile.
    Regexp(Option<Box<Pcre>>),
}

impl Own {
    fn walk(&self, array: &PhpArray) -> PhpArray {
        let mut out = PhpArray::new();
        for (key, item) in array.iter() {
            let filtered = match item {
                Value::Array(inner) => Value::Array(self.walk(inner)),
                scalar => self.scalar(scalar),
            };
            out.insert(key.clone(), filtered);
        }
        out
    }

    fn scalar(&self, value: &Value) -> Value {
        let Some(text) = value.to_php_string_or_stringable() else {
            return Value::Null;
        };
        match self {
            Self::Float => validate_float(text.as_bytes()).map_or(Value::Null, Value::Float),
            Self::Regexp(pattern) => match pattern.as_ref().map(|p| p.is_match(text.as_bytes())) {
                Some(Ok(true)) => Value::String(text),
                _ => Value::Null,
            },
        }
    }
}

/// `FILTER_VALIDATE_FLOAT` without flags or options: spaces, tabs, `\n`,
/// `\r` and `\v` around; a sign; digits with at most one `.` and at least
/// one digit; an exponent with digits; a finite result (PHP 8.4.27:
/// `'1.'`, `'.5'`, `'+2'` and `' 3.5 '` pass, `'.'`, `'1e'`, `'1,000'`,
/// `'INF'` and `'1e999'` fail; `'-0'` is `0.0`).
fn validate_float(bytes: &[u8]) -> Option<f64> {
    let is_space = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\x0B');
    let start = bytes.iter().position(|b| !is_space(b))?;
    let end = bytes.iter().rposition(|b| !is_space(b))? + 1;
    let text = &bytes[start..end];
    let mut i = usize::from(matches!(text.first(), Some(b'+' | b'-')));
    let digits = |from: usize| {
        text[from..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    let integer = digits(i);
    i += integer;
    let mut fraction = 0;
    if text.get(i) == Some(&b'.') {
        fraction = digits(i + 1);
        i += 1 + fraction;
    }
    if integer + fraction == 0 {
        return None;
    }
    if matches!(text.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(text.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let exponent = digits(i);
        if exponent == 0 {
            return None;
        }
        i += exponent;
    }
    if i != text.len() {
        return None;
    }
    let parsed: f64 = std::str::from_utf8(text).ok()?.parse().ok()?;
    if !parsed.is_finite() {
        return None;
    }
    Some(if parsed == 0.0 { 0.0 } else { parsed })
}

fn invalid(code: i64, name: &str) -> Throwable {
    HttpException::from_status_code(
        code,
        HttpArgs::message(format!("Invalid query parameter \"{name}\".")),
    )
    .throwable()
}

impl ValueResolverInterface for QueryParameterValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn is_source(&self) -> bool {
        true
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        let Some(attribute) = argument
            .get_attributes_of_type(MapQueryParameter::CLASS, 0)
            .into_iter()
            .next()
        else {
            return Ok(Vec::new());
        };
        let attribute = attribute_of(&attribute);

        let name = attribute
            .name
            .clone()
            .unwrap_or_else(|| PhpString::from(argument.get_name()));
        let name_str = name.to_string_lossy().into_owned();
        let validation_failed_code = attribute.validation_failed_status_code;

        let Some(mut value) =
            request.with(|r| r.query().all().get(&Key::from(name.clone())).cloned())
        else {
            if argument.is_nullable() || argument.has_default_value() {
                // don't let the next resolvers look for a value elsewhere, as EntityValueResolver does with the "id" attribute
                return if self.is_staged(argument) {
                    Ok(vec![missing_value(argument)?])
                } else {
                    Ok(Vec::new())
                };
            }

            return Err(HttpException::from_status_code(
                validation_failed_code,
                HttpArgs::message(format!("Missing query parameter \"{name_str}\".")),
            )
            .throwable());
        };
        let type_name = argument.get_type();
        let null_on_failure = attribute.flags & FILTER_NULL_ON_FAILURE != 0;

        if attribute.filter.is_none() && type_name == Some("array") {
            if !argument.is_variadic() {
                return Ok(vec![Value::Array(to_array(value))]);
            }

            let array = to_array(value);
            let filtered: Vec<Value> = array
                .iter()
                .map(|(_, v)| v)
                .filter(|v| matches!(v, Value::Array(_)))
                .cloned()
                .collect();

            if !Value::Array(PhpArray::list(filtered.iter().cloned()))
                .identical(&Value::Array(array))
                && !null_on_failure
            {
                return Err(invalid(validation_failed_code, &name_str));
            }

            return Ok(filtered);
        }

        let mut flags = attribute.flags | FILTER_NULL_ON_FAILURE;

        if type_name == Some("array") || argument.is_variadic() {
            value = Value::Array(to_array(value));
            flags |= FILTER_REQUIRE_ARRAY;
        } else {
            flags |= FILTER_REQUIRE_SCALAR;
        }

        // `is_subclass_of($type, AbstractUid::class)`: the filter of
        // `'uid'`.
        let uid_type = type_name.and_then(|t| self.uids.uid_class(t));

        if let Some(type_name) = type_name
            && self.is_staged(argument)
        {
            if matches!(value, Value::Array(_)) {
                return Err(invalid(validation_failed_code, &name_str));
            }

            // Stage the raw value under the argument name so that a resolver
            // able to build this type, such as DateTimeValueResolver or
            // EntityValueResolver, picks it up from the attributes.
            request.with_mut(|r| r.attributes_mut().set(argument.get_name(), value));

            return Err(near_miss(format!(
                "#[MapQueryParameter] cannot build controller argument \"${}\" of type \"{type_name}\" by itself; no resolver converted the staged value.",
                argument.get_name()
            )));
        }
        let (filter, enum_type) = if uid_type.is_some() {
            (FILTER_DEFAULT, None)
        } else {
            self.filter_for(argument, type_name, &attribute)?
        };

        let value = filter_value(
            &value,
            attribute.filter.unwrap_or(filter),
            flags,
            &attribute.options,
        )?;

        let value = self.convert(value, enum_type, uid_type.as_ref())?;

        if value.is_null() && !null_on_failure {
            return Err(invalid(validation_failed_code, &name_str));
        }

        let Value::Array(array) = value else {
            return Ok(vec![value]);
        };

        let kept = array.iter().filter(|(_, v)| !v.is_null());
        let filtered = if argument.is_variadic() {
            PhpArray::list(kept.map(|(_, v)| v.clone()))
        } else {
            let mut filtered = PhpArray::new();
            for (key, item) in kept {
                filtered.insert(key.clone(), item.clone());
            }
            filtered
        };

        if !Value::Array(filtered.clone()).identical(&Value::Array(array)) && !null_on_failure {
            return Err(invalid(validation_failed_code, &name_str));
        }

        Ok(if argument.is_variadic() {
            filtered.iter().map(|(_, v)| v.clone()).collect()
        } else {
            vec![Value::Array(filtered)]
        })
    }
}
