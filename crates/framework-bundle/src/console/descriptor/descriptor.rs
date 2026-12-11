//! Port of Symfony\Bundle\FrameworkBundle\Console\Descriptor\Descriptor.php:
//! the dispatch on the described object, and the helpers the formats
//! share.
//!
//! Only routes and route collections are ported: the container, its
//! parameters, the event dispatcher and callables are not describable
//! yet, so [`Describable`] has no variant for them.
//!
//! A PHP subclass of `Route` gives its own class name and `compile()`.
//! A Rust `Route` has no subclass, so the options carry a
//! [`RouteSubclass`] for the routes being described.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Console/Descriptor/Descriptor.php

use std::sync::Arc;

use php_value::array::Key;
use php_value::ops::compare;
use php_value::value::Thrown;
use php_value::{PhpArray, Value};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::output::output::{OUTPUT_NORMAL, OUTPUT_RAW, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_routing::compiled_route::CompiledRoute;
use symfony_routing::route::{self, Route};
use symfony_routing::route_collection::RouteCollection;

/// What a descriptor describes.
#[derive(Debug, Clone, Copy)]
pub enum Describable<'a> {
    /// `RouteCollection`.
    RouteCollection(&'a RouteCollection),
    /// `Route`.
    Route(&'a Route),
}

/// A subclass of `Route`: its class name and its `compile()`.
pub trait RouteSubclass {
    /// `$route::class`.
    fn class(&self) -> &str;

    /// `$route->compile()`.
    fn compile(&self, route: &Route) -> Result<CompiledRoute>;
}

/// `$container`: the closure that builds the debug container.
pub type ContainerGetter<'a> = &'a dyn Fn() -> Option<Arc<ContainerBuilder>>;

/// The `$options` of `describe()`.
#[derive(Clone, Copy, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's options array, with its flags"
)]
pub struct DescribeOptions<'a> {
    /// `format` (the helper's; `txt` by default).
    pub format: &'a str,
    /// `raw_text`.
    pub raw_text: bool,
    /// `raw_output`, when set.
    pub raw_output: Option<bool>,
    /// `name`.
    pub name: Option<&'a str>,
    /// `show_controllers`.
    pub show_controllers: bool,
    /// `show_aliases`.
    pub show_aliases: bool,
    /// `method` (`''` or `null` is no filter).
    pub method: &'a str,
    /// `sort`.
    pub sort: Option<&'a str>,
    /// `container`.
    pub container: Option<ContainerGetter<'a>>,
    /// `json_encoding`.
    pub json_encoding: i64,
    /// The class of the described routes, when not `Route`.
    pub route_subclass: Option<&'a dyn RouteSubclass>,
}

/// The output a descriptor writes to, and the `output` option.
pub enum DescriptorOutput<'o, 's> {
    /// An output, without the `output` option.
    Output(&'o mut dyn OutputInterface),
    /// An output, and the `output` option: a `SymfonyStyle` over it.
    WithStyle(&'o mut SymfonyStyle<'s>),
    /// A `SymfonyStyle`, which is also the `output` option (a command
    /// passes its `$io` as both).
    Style(&'o mut SymfonyStyle<'s>),
}

impl<'s> DescriptorOutput<'_, 's> {
    /// `$this->getOutput()`.
    pub fn output(&mut self) -> &mut dyn OutputInterface {
        match self {
            Self::Output(output) => &mut **output,
            Self::WithStyle(io) => io.output(),
            Self::Style(io) => &mut **io,
        }
    }

    /// `$options['output']`, when set.
    pub fn style(&mut self) -> Option<&mut SymfonyStyle<'s>> {
        match self {
            Self::Output(_) => None,
            Self::WithStyle(io) | Self::Style(io) => Some(&mut **io),
        }
    }

    /// `write($content, $decorated)`.
    pub fn write(&mut self, content: &str, decorated: bool) -> Result<()> {
        self.output().write_messages(
            &[content],
            false,
            if decorated { OUTPUT_NORMAL } else { OUTPUT_RAW },
        )
    }
}

/// `abstract class Descriptor`: what each format describes.
pub trait Descriptor {
    /// `describeRouteCollection($routes, $options)`.
    fn describe_route_collection(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        routes: &RouteCollection,
        options: &DescribeOptions<'_>,
    ) -> Result<()>;

    /// `describeRoute($route, $options)`.
    fn describe_route(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        route: &Route,
        options: &DescribeOptions<'_>,
    ) -> Result<()>;
}

/// `describe($output, $object, $options)`.
pub fn describe<D: Descriptor + ?Sized>(
    descriptor: &mut D,
    output: &mut DescriptorOutput<'_, '_>,
    object: Describable<'_>,
    options: &DescribeOptions<'_>,
) -> Result<()> {
    match object {
        Describable::RouteCollection(routes) => {
            let routes = sort_route_collection(
                filter_routes_by_http_method(routes, options.method),
                options.sort,
            )?;
            descriptor.describe_route_collection(output, &routes, options)
        }
        Describable::Route(route) => descriptor.describe_route(output, route, options),
    }
}

/// `$route::class`.
pub fn route_class<'a>(options: &DescribeOptions<'a>) -> &'a str {
    options
        .route_subclass
        .map_or(route::CLASS, |subclass| subclass.class())
}

/// `$route->compile()`.
pub fn compile(route: &Route, options: &DescribeOptions<'_>) -> Result<CompiledRoute> {
    if let Some(subclass) = options.route_subclass {
        return subclass.compile(route);
    }
    let mut route = route.clone();
    route.compile().cloned().map_err(|e| {
        ConsoleError::Thrown(Thrown::new(
            e.class().name(),
            e.message().to_string_lossy().into_owned(),
            0,
        ))
    })
}

/// `$route->getMethods()` or `getSchemes()` as strings.
pub fn strings(array: &PhpArray) -> Vec<String> {
    array.values().map(string).collect()
}

/// `(string) $value` of a string.
pub fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `formatValue($value)`.
pub fn format_value(value: &Value) -> String {
    if let Value::Object(object) = value {
        if object.instance_of("UnitEnum") {
            // ltrim(var_export($value, true), '\\')
            let name = object
                .properties()
                .get(&Key::from("name"))
                .map_or_default(string);
            return format!("{}::{name}", object.class().trim_start_matches('\\'));
        }
        return format!("object({})", object.class());
    }
    if let Value::String(s) = value {
        return s.to_string_lossy().into_owned();
    }

    // preg_replace("/\n\s*/s", '', var_export($value, true))
    let exported = symfony_console::php::var_export(value);
    let mut out = String::with_capacity(exported.len());
    let mut chars = exported.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\n' {
            while chars
                .peek()
                .is_some_and(|c| matches!(c, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r'))
            {
                chars.next();
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// `ksort($array)`: the entries by key, as PHP 8 compares them.
pub fn ksort(array: &PhpArray) -> Vec<(Key, Value)> {
    let mut entries: Vec<(Key, Value)> =
        array.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    entries.sort_by(|(a, _), (b, _)| compare(&key_value(a), &key_value(b)));
    entries
}

fn key_value(key: &Key) -> Value {
    match key {
        Key::Int(i) => Value::Int(*i),
        Key::Str(s) => Value::String(s.clone()),
    }
}

/// A key as a string.
pub fn key_string(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}

/// `getReverseAliases($routes)`: for each route, the aliases of it.
pub fn get_reverse_aliases(routes: &RouteCollection) -> Vec<(String, Vec<String>)> {
    let mut reverse: Vec<(String, Vec<String>)> = Vec::new();
    for (name, alias) in routes.aliases() {
        let id = alias.id().to_string_lossy().into_owned();
        let name = name.to_string_lossy().into_owned();
        match reverse.iter_mut().find(|(k, _)| *k == id) {
            Some((_, names)) => names.push(name),
            None => reverse.push((id, vec![name])),
        }
    }
    reverse
}

/// The aliases of the route `name`.
pub fn aliases_of<'a>(reverse: &'a [(String, Vec<String>)], name: &str) -> &'a [String] {
    reverse
        .iter()
        .find(|(id, _)| id == name)
        .map_or(&[], |(_, names)| names.as_slice())
}

/// `filterRoutesByHttpMethod($routes, $method)`.
fn filter_routes_by_http_method(routes: &RouteCollection, method: &str) -> RouteCollection {
    let mut filtered = routes.clone();
    // `!$method`: '' and '0'
    if method.is_empty() || method == "0" {
        return filtered;
    }
    let removed: Vec<Vec<u8>> = routes
        .all()
        .into_iter()
        .filter(|(_, route)| {
            !route.methods().is_empty() && !strings(route.methods()).iter().any(|m| m == method)
        })
        .map(|(name, _)| name.as_bytes().to_vec())
        .collect();
    for name in removed {
        filtered.remove(&name);
    }
    filtered
}

/// A sort column's value of a route: its name, the route, and how
/// methods and schemes are joined.
type SortValue = fn(&str, &Route, &dyn Fn(&PhpArray) -> String) -> String;

/// `sortRouteCollection($routes, $sort)`.
fn sort_route_collection(routes: RouteCollection, sort: Option<&str>) -> Result<RouteCollection> {
    let Some(sort) = sort else {
        return Ok(routes);
    };

    let sort = sort.to_ascii_lowercase();
    let joined = |array: &PhpArray| strings(array).join("|").to_ascii_lowercase();
    let get_sort_value: SortValue = match sort.as_str() {
        "name" => |name, _, _| name.to_ascii_lowercase(),
        "path" => |_, route, _| route.path().to_string_lossy().to_ascii_lowercase(),
        "method" => |_, route, joined| joined(route.methods()),
        "scheme" => |_, route, joined| joined(route.schemes()),
        "host" => |_, route, _| route.host().to_string_lossy().to_ascii_lowercase(),
        _ => {
            return Err(invalid_argument(format!(
                "The sort column \"{sort}\" is not supported."
            )));
        }
    };

    let mut sort_values: Vec<(String, Value)> = routes
        .all()
        .into_iter()
        .map(|(name, route)| {
            let name = name.to_string_lossy().into_owned();
            let value = get_sort_value(&name, route, &joined);
            (name, Value::from(value.as_str()))
        })
        .collect();
    // asort(): stable, values compared as PHP does
    sort_values.sort_by(|(_, a), (_, b)| compare(a, b));

    let mut sorted = RouteCollection::new();
    for (name, _) in &sort_values {
        if let Ok(Some(route)) = routes.get(name.as_bytes()) {
            sorted.add(name.as_str(), route.clone(), 0);
        }
    }

    for (alias_name, alias) in routes.aliases() {
        let new_alias = sorted
            .add_alias(alias_name.as_bytes(), alias.id().as_bytes())
            .map_err(|e| routing_error(&e))?;
        if alias.is_deprecated()
            && let Some(deprecation) = alias.deprecation(alias_name.as_bytes())
        {
            let message = deprecation
                .message
                .to_string_lossy()
                .replace(alias_name.to_string_lossy().as_ref(), "%alias_id%");
            new_alias
                .set_deprecated(deprecation.package, deprecation.version, message)
                .map_err(|e| routing_error(&e))?;
        }
    }

    Ok(sorted)
}

/// A routing exception as PHP throws it.
fn routing_error(error: &symfony_routing::exception::Error) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new(
        error.class().name(),
        error.message().to_string_lossy().into_owned(),
        0,
    ))
}

/// PHP's `\InvalidArgumentException`.
pub fn invalid_argument(message: String) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new("InvalidArgumentException", message, 0))
}
