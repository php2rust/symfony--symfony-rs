//! Port of Symfony\Component\Routing\Attribute\Route.php: the
//! `#[Route]` attribute of a controller class or method.
//!
//! PHP builds the attribute with `ReflectionAttribute::newInstance()`
//! from the arguments written in the attribute. [`Route::from_arguments`]
//! does that from the recorded arguments (positional ones under integer
//! keys, named ones under their names), with PHP's errors for an unknown
//! or repeated named parameter and for a value of the wrong type
//! (coercive typing mode).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Attribute/Route.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use super::deprecated_alias::DeprecatedAlias;
use crate::exception::{Class, Error};

/// One of `$aliases`: a name, or a `DeprecatedAlias`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteAlias {
    /// A plain alias name.
    Name(PhpString),
    /// `new DeprecatedAlias(...)`.
    Deprecated(DeprecatedAlias),
}

/// `$path`: `string|array<string,string>|null`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum RoutePath {
    /// No path.
    #[default]
    None,
    /// One path.
    Path(PhpString),
    /// A path per locale.
    Localized(PhpArray),
}

/// `Symfony\Component\Routing\Attribute\Route`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Route {
    pub path: RoutePath,
    pub name: Option<PhpString>,
    pub requirements: PhpArray,
    pub options: PhpArray,
    pub defaults: PhpArray,
    pub host: Option<PhpString>,
    pub methods: Vec<Value>,
    pub schemes: Vec<Value>,
    pub condition: Option<PhpString>,
    pub priority: Option<i64>,
    pub envs: Vec<Value>,
    pub aliases: Vec<RouteAlias>,
}

/// The constructor's parameters, in order.
const PARAMETERS: [&str; 17] = [
    "path",
    "name",
    "requirements",
    "options",
    "defaults",
    "host",
    "methods",
    "schemes",
    "condition",
    "priority",
    "locale",
    "format",
    "utf8",
    "stateless",
    "firewall",
    "env",
    "alias",
];

/// The constructor's arguments: what `new Route(...)` takes.
#[derive(Debug, Clone, Default)]
pub struct RouteArguments {
    pub path: RoutePath,
    pub name: Option<PhpString>,
    pub requirements: PhpArray,
    pub options: PhpArray,
    pub defaults: PhpArray,
    pub host: Option<PhpString>,
    /// `array|string`.
    pub methods: Value,
    /// `array|string`.
    pub schemes: Value,
    pub condition: Option<PhpString>,
    pub priority: Option<i64>,
    pub locale: Option<PhpString>,
    pub format: Option<PhpString>,
    pub utf8: Option<bool>,
    pub stateless: Option<bool>,
    /// The firewall name to use for matching this route.
    pub firewall: Option<PhpString>,
    /// `string|array|null`.
    pub env: Value,
    /// `string|DeprecatedAlias|array`.
    pub alias: Value,
}

impl Route {
    /// `Route::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Routing\\Attribute\\Route";

    /// `new Route(...)`.
    #[must_use]
    pub fn new(arguments: RouteArguments) -> Self {
        let mut route = Self {
            path: arguments.path,
            name: arguments.name,
            requirements: arguments.requirements,
            options: arguments.options,
            defaults: arguments.defaults,
            host: arguments.host,
            methods: array_cast(arguments.methods),
            schemes: array_cast(arguments.schemes),
            condition: arguments.condition,
            priority: arguments.priority,
            envs: array_cast(arguments.env),
            aliases: Vec::new(),
        };
        route.aliases = match arguments.alias {
            Value::Array(aliases) => aliases.iter().map(|(_, v)| alias_of(v)).collect(),
            alias => vec![alias_of(&alias)],
        };
        if let Some(locale) = arguments.locale {
            route.defaults.insert("_locale", Value::String(locale));
        }
        if let Some(format) = arguments.format {
            route.defaults.insert("_format", Value::String(format));
        }
        if let Some(utf8) = arguments.utf8 {
            route.options.insert("utf8", Value::Bool(utf8));
        }
        if let Some(stateless) = arguments.stateless {
            route.defaults.insert("_stateless", Value::Bool(stateless));
        }
        if let Some(firewall) = arguments.firewall {
            route.defaults.insert("_firewall", Value::String(firewall));
        }
        route
    }

    /// `new Route(...$arguments)` of an attribute's arguments.
    ///
    /// # Errors
    ///
    /// PHP's `Error` for an unknown named parameter or one that
    /// overwrites a positional argument, its `TypeError` for a value of
    /// the wrong type.
    pub fn from_arguments(arguments: &PhpArray) -> Result<Self, Error> {
        let bound = bind(&PARAMETERS, arguments)?;
        let mut route = RouteArguments {
            methods: Value::Array(PhpArray::new()),
            schemes: Value::Array(PhpArray::new()),
            alias: Value::Array(PhpArray::new()),
            ..RouteArguments::default()
        };
        let function = format!("{}::__construct", Self::CLASS);
        let argument = |position: usize| Parameter {
            function: &function,
            position,
            name: PARAMETERS[position],
        };
        for (position, value) in bound.into_iter().enumerate() {
            let Some(value) = value else { continue };
            let p = argument(position);
            match position {
                0 => {
                    route.path = match value {
                        Value::Null => RoutePath::None,
                        Value::Array(paths) => RoutePath::Localized(paths),
                        other => RoutePath::Path(p.string(&other, "array|string|null")?),
                    };
                }
                1 => route.name = p.nullable_string(&value)?,
                2 => route.requirements = p.array(value)?,
                3 => route.options = p.array(value)?,
                4 => route.defaults = p.array(value)?,
                5 => route.host = p.nullable_string(&value)?,
                6 => route.methods = p.array_or_string(value)?,
                7 => route.schemes = p.array_or_string(value)?,
                8 => route.condition = p.nullable_string(&value)?,
                9 => route.priority = p.nullable_int(&value)?,
                10 => route.locale = p.nullable_string(&value)?,
                11 => route.format = p.nullable_string(&value)?,
                12 => route.utf8 = p.nullable_bool(&value)?,
                13 => route.stateless = p.nullable_bool(&value)?,
                14 => route.firewall = p.nullable_string(&value)?,
                15 => {
                    route.env = match value {
                        Value::Null => Value::Null,
                        other => p.array_or_string(other)?,
                    };
                }
                _ => {
                    route.alias = match value {
                        Value::Array(_) => value,
                        Value::Object(ref object) if object.class() == DeprecatedAlias::CLASS => {
                            value
                        }
                        other => Value::String(p.string(
                            &other,
                            "Symfony\\Component\\Routing\\Attribute\\DeprecatedAlias|array|string",
                        )?),
                    };
                }
            }
        }
        Ok(Self::new(route))
    }
}

/// `(array) $value`.
fn array_cast(value: Value) -> Vec<Value> {
    match value {
        Value::Null => Vec::new(),
        Value::Array(items) => items.iter().map(|(_, v)| v.clone()).collect(),
        other => vec![other],
    }
}

/// An `$aliases` entry: a `DeprecatedAlias` object, or a name.
fn alias_of(value: &Value) -> RouteAlias {
    match DeprecatedAlias::of(value) {
        Some(alias) => RouteAlias::Deprecated(alias),
        None => RouteAlias::Name(crate::attribute::string_value(value)),
    }
}

/// Binds the arguments of a call to `parameters` as PHP does: positional
/// arguments first, then named ones.
///
/// # Errors
///
/// PHP's `Error` for an unknown named parameter, or one already given.
pub(crate) fn bind(parameters: &[&str], arguments: &PhpArray) -> Result<Vec<Option<Value>>, Error> {
    let mut bound: Vec<Option<Value>> = vec![None; parameters.len()];
    for (key, value) in arguments.iter() {
        let position = match key {
            Key::Int(i) => usize::try_from(*i).ok().filter(|i| *i < parameters.len()),
            Key::Str(name) => {
                let name = String::from_utf8_lossy(name.as_bytes()).into_owned();
                let Some(position) = parameters.iter().position(|p| *p == name) else {
                    return Err(Error::new(
                        Class::PhpError,
                        format!("Unknown named parameter ${name}"),
                    ));
                };
                if bound[position].is_some() {
                    return Err(Error::new(
                        Class::PhpError,
                        format!("Named parameter ${name} overwrites previous argument"),
                    ));
                }
                Some(position)
            }
        };
        // Extra positional arguments are ignored by a non-variadic
        // constructor.
        if let Some(position) = position {
            bound[position] = Some(value.clone());
        }
    }
    Ok(bound)
}

/// A typed parameter, for PHP's `TypeError`s (coercive mode).
pub(crate) struct Parameter<'a> {
    pub function: &'a str,
    pub position: usize,
    pub name: &'a str,
}

impl Parameter<'_> {
    fn type_error(&self, expected: &str, value: &Value) -> Error {
        Error::new(
            Class::PhpTypeError,
            format!(
                "{}(): Argument #{} (${}) must be of type {expected}, {} given",
                self.function,
                self.position + 1,
                self.name,
                value.debug_type()
            ),
        )
    }

    /// A `string` parameter: a scalar is converted.
    pub(crate) fn string(&self, value: &Value, expected: &str) -> Result<PhpString, Error> {
        match value {
            Value::String(s) => Ok(s.clone()),
            Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
                Ok(crate::attribute::string_value(value))
            }
            other => Err(self.type_error(expected, other)),
        }
    }

    /// A `?string` parameter.
    pub(crate) fn nullable_string(&self, value: &Value) -> Result<Option<PhpString>, Error> {
        match value {
            Value::Null => Ok(None),
            other => self.string(other, "?string").map(Some),
        }
    }

    /// An `array` parameter.
    pub(crate) fn array(&self, value: Value) -> Result<PhpArray, Error> {
        match value {
            Value::Array(a) => Ok(a),
            other => Err(self.type_error("array", &other)),
        }
    }

    /// An `array|string` parameter.
    fn array_or_string(&self, value: Value) -> Result<Value, Error> {
        match value {
            Value::Array(_) => Ok(value),
            other => self.string(&other, "array|string").map(Value::String),
        }
    }

    /// A `?int` parameter: an integral float or numeric string is
    /// converted, a bool too.
    fn nullable_int(&self, value: &Value) -> Result<Option<i64>, Error> {
        match value {
            Value::Null => Ok(None),
            Value::Int(i) => Ok(Some(*i)),
            Value::Bool(b) => Ok(Some(i64::from(*b))),
            #[expect(
                clippy::cast_possible_truncation,
                reason = "only integral floats in range get here"
            )]
            Value::Float(f) if f.fract() == 0.0 && f.abs() < 9.2e18 => Ok(Some(*f as i64)),
            Value::String(s) => std::str::from_utf8(s.as_bytes())
                .ok()
                .and_then(|s| s.trim_start().parse::<i64>().ok())
                .map(Some)
                .ok_or_else(|| self.type_error("?int", value)),
            other => Err(self.type_error("?int", other)),
        }
    }

    /// A `?bool` parameter: a scalar is converted.
    fn nullable_bool(&self, value: &Value) -> Result<Option<bool>, Error> {
        match value {
            Value::Null => Ok(None),
            Value::Bool(b) => Ok(Some(*b)),
            Value::Int(_) | Value::Float(_) | Value::String(_) => Ok(Some(value.is_truthy())),
            other => Err(self.type_error("?bool", other)),
        }
    }
}
