//! Port of Symfony\Bundle\FrameworkBundle\Console\Descriptor\TextDescriptor.php:
//! the `txt` format, as tables.
//!
//! `formatControllerLink()` links a controller to the file and line where
//! reflection finds it. Rust has no PHP reflection, so an application or
//! a test registers where a class method is declared
//! ([`register_method_location`]); a method that is not registered is not
//! found, as for a `\ReflectionException`. Closures and functions have no
//! location, so their text has no link.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Console/Descriptor/TextDescriptor.php

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{PoisonError, RwLock};

use php_value::{PhpArray, Value};
use symfony_console::exception::Result;
use symfony_console::helper::table::{Row, Table};
use symfony_console::helper::table_cell::Cell;
use symfony_error_handler::error_renderer::file_link_formatter::FileLinkFormatter;
use symfony_http_kernel::controller_resolver::ClosureObject;
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;

use super::descriptor::{
    ContainerGetter, DescribeOptions, Descriptor, DescriptorOutput, aliases_of, compile,
    format_value, get_reverse_aliases, invalid_argument, key_string, ksort, route_class, string,
    strings,
};

/// `TextDescriptor::VERB_COLORS`.
const VERB_COLORS: [(&str, &str); 9] = [
    ("ANY", "default"),
    ("GET", "blue"),
    ("QUERY", "blue"),
    ("HEAD", "magenta"),
    ("OPTIONS", "blue"),
    ("POST", "green"),
    ("PUT", "yellow"),
    ("PATCH", "yellow"),
    ("DELETE", "red"),
];

/// Where a method is declared: its file and start line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodLocation {
    pub file: String,
    pub line: i64,
}

static LOCATIONS: RwLock<Option<HashMap<String, MethodLocation>>> = RwLock::new(None);

fn location_key(class: &str, method: &str) -> String {
    format!(
        "{}::{}",
        class.trim_start_matches('\\').to_ascii_lowercase(),
        method.to_ascii_lowercase()
    )
}

/// Records that `class::method()` is declared at `file`:`line`, which
/// `new \ReflectionMethod($class, $method)` finds.
pub fn register_method_location(class: &str, method: &str, file: &str, line: i64) {
    LOCATIONS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(
            location_key(class, method),
            MethodLocation {
                file: file.to_owned(),
                line,
            },
        );
}

/// `new \ReflectionMethod($class, $method)`: `None` is a
/// `\ReflectionException`.
fn reflection_method(class: &str, method: &str) -> Option<MethodLocation> {
    LOCATIONS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()?
        .get(&location_key(class, method))
        .cloned()
}

/// `TextDescriptor`.
#[derive(Debug, Default)]
pub struct TextDescriptor {
    file_link_formatter: Option<FileLinkFormatter>,
}

impl TextDescriptor {
    /// `new TextDescriptor($fileLinkFormatter)`.
    pub fn new(file_link_formatter: Option<FileLinkFormatter>) -> Self {
        Self {
            file_link_formatter,
        }
    }

    /// `formatControllerLink($controller, $anchorText, $getContainer)`.
    fn format_controller_link(
        &mut self,
        controller: &Value,
        anchor_text: &str,
        get_container: Option<ContainerGetter<'_>>,
    ) -> String {
        let Some(file_link_formatter) = self.file_link_formatter.as_mut() else {
            return anchor_text.to_owned();
        };

        let reflected = match controller {
            Value::Array(array) => {
                let mut values = array.values();
                let class = values.next().map_or_default(class_of);
                let method = values.next().map_or_default(string);
                reflection_method(&class, &method)
            }
            Value::Object(object) if object.class().eq_ignore_ascii_case("Closure") => None,
            Value::Object(object) if has_invoke(controller) => {
                reflection_method(object.class(), "__invoke")
            }
            Value::String(s) => {
                let s = s.to_string_lossy();
                s.split_once("::")
                    .and_then(|(class, method)| reflection_method(class, method))
            }
            _ => return anchor_text.to_owned(),
        };

        let location = if let Some(location) = reflected {
            location
        } else {
            // the \ReflectionException
            let controller = match controller {
                Value::Array(array) => array.values().map(string).collect::<Vec<_>>().join("::"),
                other => string(other),
            };
            let (id, method) = match controller.find("::").filter(|&pos| pos > 0) {
                Some(pos) => (&controller[..pos], &controller[pos + 2..]),
                None => (controller.as_str(), "__invoke"),
            };

            let Some(container) = get_container.and_then(|get| get()) else {
                return anchor_text.to_owned();
            };
            if !container.has(id) {
                return anchor_text.to_owned();
            }
            let class = container
                .find_definition(id)
                .ok()
                .and_then(|definition| definition.class())
                .unwrap_or_default();
            match reflection_method(&class, method) {
                Some(location) => location,
                None => return anchor_text.to_owned(),
            }
        };

        match file_link_formatter.format(location.file.as_bytes(), location.line) {
            Some(file_link) => format!("<href={}>{anchor_text}</>", file_link.to_string_lossy()),
            None => anchor_text.to_owned(),
        }
    }
}

/// The class of `$callable[0]`: an object's class, or the string.
fn class_of(value: &Value) -> String {
    match value {
        Value::Object(object) => object.class().to_owned(),
        other => string(other),
    }
}

/// `method_exists($value, '__invoke')`.
fn has_invoke(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object
            .methods()
            .iter()
            .any(|m| m.eq_ignore_ascii_case("__invoke"))
    })
}

/// `formatCallable($callable)`.
fn format_callable(callable: &Value) -> Result<String> {
    match callable {
        Value::Array(array) => {
            let mut values = array.values();
            let class = values.next().map_or_default(class_of);
            let method = values.next().map_or_default(string);
            Ok(format!("{class}::{method}()"))
        }
        Value::String(s) => Ok(format!("{}()", s.to_string_lossy())),
        Value::Object(object) if object.class().eq_ignore_ascii_case("Closure") => {
            let any: std::sync::Arc<dyn std::any::Any + Send + Sync> = object.clone();
            let Ok(closure) = any.downcast::<ClosureObject>() else {
                return Ok("Closure()".to_owned());
            };
            if closure.is_anonymous() {
                return Ok("Closure()".to_owned());
            }
            if let Some(class) = closure.called_class() {
                return Ok(format!("{class}::{}()", closure.name()));
            }
            Ok(format!("{}()", closure.name()))
        }
        Value::Object(object) if has_invoke(callable) => {
            Ok(format!("{}::__invoke()", object.class()))
        }
        _ => Err(invalid_argument("Callable is not describable.".to_owned())),
    }
}

/// `formatMethods($methods)`.
fn format_methods(methods: &PhpArray) -> String {
    let mut methods = strings(methods);
    if methods.is_empty() {
        methods = vec!["ANY".to_owned()];
    }
    methods
        .iter()
        .map(|method| {
            let color = VERB_COLORS
                .iter()
                .find(|(verb, _)| verb == method)
                .map_or("default", |(_, color)| color);
            format!("<fg={color}>{method}</>")
        })
        .collect::<Vec<_>>()
        .join("|")
}

/// `formatRouterConfig($config)`.
fn format_router_config(config: &PhpArray) -> String {
    if config.is_empty() {
        return "NONE".to_owned();
    }

    let mut config_as_string = String::new();
    for (key, value) in ksort(config) {
        let _ = write!(
            config_as_string,
            "\n{}: {}",
            key_string(&key),
            format_value(&value)
        );
    }

    config_as_string.trim_matches(TRIM).to_owned()
}

/// `trim()`'s characters.
const TRIM: &[char] = &[' ', '\t', '\n', '\r', '\0', '\x0B'];

/// A row of `describeRouteCollection()`'s table, before the columns
/// that show nothing are left out.
struct TableRow {
    name: String,
    methods: String,
    scheme: String,
    host: String,
    path: String,
    controller: Option<String>,
    aliases: Option<String>,
}

/// A string cell.
fn cell(text: impl Into<String>) -> Cell {
    Cell::from(text.into())
}

impl Descriptor for TextDescriptor {
    fn describe_route_collection(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        routes: &RouteCollection,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let show_aliases = options.show_aliases;
        let show_controllers = options.show_controllers;
        let raw_output = options.raw_text;

        let reverse_aliases = get_reverse_aliases(routes);
        let mut table_rows = Vec::new();
        let mut should_show_scheme = false;
        let mut should_show_host = false;
        for (name, route) in routes.all() {
            let controller = route.default_value(b"_controller").cloned();

            let scheme = if route.schemes().is_empty() {
                "ANY".to_owned()
            } else {
                strings(route.schemes()).join("|")
            };
            should_show_scheme = should_show_scheme || scheme != "ANY";

            let host = if route.host().is_empty() {
                "ANY".to_owned()
            } else {
                route.host().to_string_lossy().into_owned()
            };
            should_show_host = should_show_host || host != "ANY";

            let name = name.to_string_lossy().into_owned();
            let controller_cell = if show_controllers {
                let truthy = controller.as_ref().is_some_and(Value::is_truthy);
                let controller_text = match &controller {
                    Some(controller) if truthy => format_callable(controller)?,
                    _ => String::new(),
                };
                Some(match &controller {
                    Some(controller) if truthy && !raw_output => {
                        self.format_controller_link(controller, &controller_text, options.container)
                    }
                    _ => controller_text,
                })
            } else {
                None
            };

            table_rows.push(TableRow {
                aliases: show_aliases.then(|| aliases_of(&reverse_aliases, &name).join("|")),
                name,
                methods: format_methods(route.methods()),
                scheme,
                host,
                path: route.path().to_string_lossy().into_owned(),
                controller: controller_cell,
            });
        }

        let mut table_headers = vec![cell("Name"), cell("Method")];
        if should_show_scheme {
            table_headers.push(cell("Scheme"));
        }
        if should_show_host {
            table_headers.push(cell("Host"));
        }
        table_headers.push(cell("Path"));
        if show_controllers {
            table_headers.push(cell("Controller"));
        }
        if show_aliases {
            table_headers.push(cell("Aliases"));
        }

        let rows: Vec<Row> = table_rows
            .into_iter()
            .map(|row| {
                let mut cells = vec![cell(row.name), cell(row.methods)];
                if should_show_scheme {
                    cells.push(cell(row.scheme));
                }
                if should_show_host {
                    cells.push(cell(row.host));
                }
                cells.push(cell(row.path));
                cells.extend(row.controller.map(cell));
                cells.extend(row.aliases.map(cell));
                Row::cells(cells)
            })
            .collect();

        if let Some(io) = output.style() {
            io.table(table_headers, rows)
        } else {
            Table::new(output.output())
                .set_headers(table_headers)
                .set_rows(rows)
                .render()
        }
    }

    fn describe_route(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        route: &Route,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let raw_output = options.raw_text;

        let mut defaults = route.defaults().clone();
        if let Some(controller) = route.default_value(b"_controller") {
            let controller_text = format_callable(controller)?;
            let text = if raw_output {
                controller_text
            } else {
                self.format_controller_link(controller, &controller_text, options.container)
            };
            defaults.insert("_controller", Value::from(text.as_str()));
        }

        let host = !route.host().is_empty();
        let compiled = compile(route, options)?;
        let table_headers = vec![cell("Property"), cell("Value")];
        let mut table_rows = vec![
            Row::cells([cell("Route Name"), cell(options.name.unwrap_or_default())]),
            Row::cells([cell("Path"), cell(route.path().to_string_lossy())]),
            Row::cells([cell("Path Regex"), cell(compiled.regex().to_string_lossy())]),
            Row::cells([
                cell("Host"),
                cell(if host {
                    route.host().to_string_lossy().into_owned()
                } else {
                    "ANY".to_owned()
                }),
            ]),
            Row::cells([
                cell("Host Regex"),
                cell(if host {
                    compiled
                        .host_regex()
                        .map_or_default(|r| r.to_string_lossy().into_owned())
                } else {
                    String::new()
                }),
            ]),
            Row::cells([
                cell("Scheme"),
                cell(if route.schemes().is_empty() {
                    "ANY".to_owned()
                } else {
                    strings(route.schemes()).join("|")
                }),
            ]),
            Row::cells([cell("Method"), cell(format_methods(route.methods()))]),
            Row::cells([
                cell("Requirements"),
                cell(if route.requirements().is_empty() {
                    "NO CUSTOM".to_owned()
                } else {
                    format_router_config(route.requirements())
                }),
            ]),
            Row::cells([cell("Class"), cell(route_class(options))]),
            Row::cells([cell("Defaults"), cell(format_router_config(&defaults))]),
            Row::cells([cell("Options"), cell(format_router_config(route.options()))]),
        ];

        if !route.condition().is_empty() {
            table_rows.push(Row::cells([
                cell("Condition"),
                cell(route.condition().to_string_lossy()),
            ]));
        }

        Table::new(output.output())
            .set_headers(table_headers)
            .set_rows(table_rows)
            .render()
    }
}
