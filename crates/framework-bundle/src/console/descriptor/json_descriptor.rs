//! Port of Symfony\Bundle\FrameworkBundle\Console\Descriptor\JsonDescriptor.php:
//! the `json` format. The data is built as PHP arrays and written with
//! `json_encode()` (`php_value::json`), so keys, order and escapes are
//! PHP's.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Console/Descriptor/JsonDescriptor.php

use php_value::json::{self, EncodeFailure, JSON_PRETTY_PRINT};
use php_value::value::Thrown;
use php_value::{PhpArray, Value};
use symfony_console::exception::{ConsoleError, Result};
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;

use super::descriptor::{
    DescribeOptions, Descriptor, DescriptorOutput, aliases_of, compile, get_reverse_aliases,
    route_class, strings,
};

/// `JsonDescriptor`.
#[derive(Debug, Default)]
pub struct JsonDescriptor;

/// `writeData($data, $options)`.
fn write_data(
    output: &mut DescriptorOutput<'_, '_>,
    data: PhpArray,
    options: &DescribeOptions<'_>,
) -> Result<()> {
    let flags = options.json_encoding;

    // enums are written as `Class::CASE`
    let data = enums_as_names(Value::Array(data));

    let json = match json::encode(&data, flags | JSON_PRETTY_PRINT, 512) {
        Ok(encoded) => encoded.json.unwrap_or_default(),
        Err(EncodeFailure::Json { error, .. }) => {
            return Err(ConsoleError::Thrown(Thrown::new(
                "JsonException",
                error.message(),
                error.code(),
            )));
        }
        Err(EncodeFailure::Thrown(thrown)) => return Err(ConsoleError::Thrown(thrown)),
    };
    output.write(&format!("{json}\n"), false)
}

/// `array_walk_recursive()` replacing each `\UnitEnum` with
/// `ltrim(var_export($value, true), '\\')`.
fn enums_as_names(value: Value) -> Value {
    match value {
        Value::Array(array) => {
            let mut walked = PhpArray::new();
            for (key, value) in &array {
                walked.insert(key.clone(), enums_as_names(value.clone()));
            }
            Value::Array(walked)
        }
        Value::Object(ref object) if object.instance_of("UnitEnum") => {
            Value::from(super::descriptor::format_value(&value).as_str())
        }
        other => other,
    }
}

/// `getRouteData($route)`.
fn get_route_data(route: &Route, options: &DescribeOptions<'_>) -> Result<PhpArray> {
    let compiled = compile(route, options)?;
    let host = !route.host().is_empty();
    let joined = |array: &PhpArray| {
        if array.is_empty() {
            Value::from("ANY")
        } else {
            Value::from(strings(array).join("|").as_str())
        }
    };

    let mut data = PhpArray::new();
    data.insert("path", Value::String(route.path().clone()));
    data.insert("pathRegex", Value::String(compiled.regex().clone()));
    data.insert(
        "host",
        if host {
            Value::String(route.host().clone())
        } else {
            Value::from("ANY")
        },
    );
    data.insert(
        "hostRegex",
        if host {
            compiled
                .host_regex()
                .map_or(Value::Null, |r| Value::String(r.clone()))
        } else {
            Value::from("")
        },
    );
    data.insert("scheme", joined(route.schemes()));
    data.insert("method", joined(route.methods()));
    data.insert("class", Value::from(route_class(options)));
    data.insert("defaults", Value::Array(route.defaults().clone()));
    data.insert(
        "requirements",
        if route.requirements().is_empty() {
            Value::from("NO CUSTOM")
        } else {
            Value::Array(route.requirements().clone())
        },
    );
    data.insert("options", Value::Array(route.options().clone()));

    if !route.condition().is_empty() {
        data.insert("condition", Value::String(route.condition().clone()));
    }

    Ok(data)
}

impl Descriptor for JsonDescriptor {
    fn describe_route_collection(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        routes: &RouteCollection,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let reverse_aliases = get_reverse_aliases(routes);
        let mut data = PhpArray::new();
        for (name, route) in routes.all() {
            let mut route_data = get_route_data(route, options)?;
            let aliases = aliases_of(&reverse_aliases, &name.to_string_lossy());
            if options.show_aliases && !aliases.is_empty() {
                route_data.insert(
                    "aliases",
                    Value::Array(PhpArray::list(
                        aliases.iter().map(|a| Value::from(a.as_str())),
                    )),
                );
            }
            data.insert(name.clone(), Value::Array(route_data));
        }

        write_data(output, data, options)
    }

    fn describe_route(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        route: &Route,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let data = get_route_data(route, options)?;
        write_data(output, data, options)
    }
}
