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

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::dumper::Dumper;
use symfony_console::helper::table::{Row, Table};
use symfony_console::helper::table_cell::{Cell, CellOption, TableCell};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::argument::{
    AbstractArgument, EnvClosureArgument, IteratorArgument, LazyProxyArgument,
    ServiceClosureArgument, ServiceLocatorArgument, TaggedClassMapArgument,
};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::parameter_bag::ParameterBag;
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::{Alias, Definition};
use symfony_error_handler::error_renderer::file_link_formatter::FileLinkFormatter;
use symfony_event_dispatcher::{EventDispatcherInterface, Listener};
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;

use super::descriptor::{
    CallableDescription, ContainerEnvVar, ContainerGetter, DescribeOptions, Descriptor,
    DescriptorOutput, Factory, ParameterDeprecationText, Service, aliases_of, all_deprecated,
    compile, deprecation_logs, deprecation_of, di_error, factory_of, find_definitions_by_tag,
    format_parameter, format_value, get_class_description, get_decoration_stack,
    get_reverse_aliases, get_service_edges, invalid_argument, is_hidden, key_string, ksort,
    log_count, log_field, method_calls, object_class, registered_listeners,
    resolve_priority_service_tags, resolve_service_definition, route_class, sort_by_priority,
    sort_parameters, sort_service_ids, sort_tagged_services_by_priority, string, strings,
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
    CallableDescription::from_value(callable).map(|callable| format_callable_description(&callable))
}

/// `formatCallable($callable)`, from what is read of the callable.
fn format_callable_description(callable: &CallableDescription) -> String {
    match callable {
        CallableDescription::ObjectMethod { class, method }
        | CallableDescription::StaticMethod { class, method } => format!("{class}::{method}()"),
        CallableDescription::String(s) => format!("{s}()"),
        CallableDescription::Closure { name: None, .. } => "Closure()".to_owned(),
        CallableDescription::Closure {
            name: Some(name),
            called_class: Some(class),
            ..
        } => format!("{class}::{name}()"),
        CallableDescription::Closure {
            name: Some(name), ..
        } => format!("{name}()"),
        CallableDescription::Invokable(class) => format!("{class}::__invoke()"),
    }
}

/// `renderEventListenerTable($eventDispatcher, $event, $eventListeners, $io)`.
fn render_event_listener_table(
    dispatcher: &dyn EventDispatcherInterface,
    event: &str,
    event_listeners: &[Listener],
    io: &mut SymfonyStyle<'_>,
) -> Result<()> {
    let table_headers = vec![cell("Order"), cell("Callable"), cell("Priority")];
    let table_rows = event_listeners
        .iter()
        .enumerate()
        .map(|(order, listener)| {
            let priority = dispatcher
                .get_listener_priority(event, listener)
                .map_or_else(String::new, |priority| priority.to_string());
            Row::cells([
                cell(format!("#{}", order + 1)),
                cell(format_callable_description(
                    &CallableDescription::from_listener(listener),
                )),
                cell(priority),
            ])
        })
        .collect();

    io.table(table_headers, table_rows)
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

/// `formatParameter($value)`: the parent's text, escaped.
fn parameter_text(value: &Value) -> String {
    OutputFormatter::escape(&format_parameter(value))
}

/// `formatRouterConfig($config, $controllerText)`.
fn format_router_config(config: &PhpArray, controller_text: Option<&str>) -> String {
    if config.is_empty() {
        return "NONE".to_owned();
    }

    let mut config_as_string = String::new();
    for (key, value) in ksort(config) {
        let key = key_string(&key);
        let value = match controller_text {
            Some(controller_text) if key == "_controller" => controller_text.to_owned(),
            _ => OutputFormatter::escape(&format_value(&value)),
        };
        let _ = write!(config_as_string, "\n{key}: {value}");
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

        let controller = route
            .default_value(b"_controller")
            .filter(|controller| !controller.is_null());
        let controller_text = match controller {
            Some(controller) => {
                let controller_text = format_callable(controller)?;
                Some(if raw_output {
                    controller_text
                } else {
                    self.format_controller_link(controller, &controller_text, options.container)
                })
            }
            None => None,
        };

        let host = !route.host().is_empty();
        let compiled = compile(route, options)?;
        let table_headers = vec![cell("Property"), cell("Value")];
        let mut table_rows = vec![
            Row::cells([cell("Route Name"), cell(options.name.unwrap_or_default())]),
            Row::cells([cell("Path"), cell(route.path().to_string_lossy())]),
            Row::cells([
                cell("Path Regex"),
                cell(OutputFormatter::escape(&compiled.regex().to_string_lossy())),
            ]),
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
                        .map_or_default(|r| OutputFormatter::escape(&r.to_string_lossy()))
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
                    format_router_config(route.requirements(), None)
                }),
            ]),
            Row::cells([cell("Class"), cell(route_class(options))]),
            Row::cells([
                cell("Defaults"),
                cell(format_router_config(
                    route.defaults(),
                    controller_text.as_deref(),
                )),
            ]),
            Row::cells([
                cell("Options"),
                cell(format_router_config(route.options(), None)),
            ]),
        ];

        if !route.condition().is_empty() {
            table_rows.push(Row::cells([
                cell("Condition"),
                cell(OutputFormatter::escape(
                    &route.condition().to_string_lossy(),
                )),
            ]));
        }

        Table::new(output.output())
            .set_headers(table_headers)
            .set_rows(table_rows)
            .render()
    }

    fn describe_container_parameters(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        parameters: &ParameterBag,
        _options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let table_headers = vec![cell("Parameter"), cell("Value")];

        let deprecated_parameters = all_deprecated(parameters);

        let mut table_rows = Vec::new();
        for (parameter, value) in sort_parameters(parameters) {
            let parameter = key_string(&parameter);
            table_rows.push(Row::cells([
                cell(parameter.as_str()),
                cell(parameter_text(&value)),
            ]));

            if let Some(deprecation) = deprecation_of(&deprecated_parameters, &parameter) {
                table_rows.push(deprecation_row(deprecation)?);
            }
        }

        let io = io(output)?;
        io.title("Symfony Container Parameters")?;
        io.table(table_headers, table_rows)
    }

    fn describe_container_tags(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        container: &mut ContainerBuilder,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let show_hidden = options.show_hidden;

        let io = io(output)?;
        if show_hidden {
            io.title("Symfony Container Hidden Tags")?;
        } else {
            io.title("Symfony Container Tags")?;
        }

        for (tag, definitions) in find_definitions_by_tag(container, show_hidden)? {
            io.section(&format!("\"{tag}\" tag"))?;
            let ids: Vec<&str> = definitions.iter().map(|(id, _)| id.as_str()).collect();
            io.listing(&ids)?;
        }
        Ok(())
    }

    fn describe_container_service(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        service: &Service,
        options: &DescribeOptions<'_>,
        container: Option<&mut ContainerBuilder>,
    ) -> Result<()> {
        let Some(id) = options.id else {
            return Err(invalid_argument(
                "An \"id\" option must be provided.".to_owned(),
            ));
        };

        match service {
            Service::Alias(alias) => {
                self.describe_container_alias(output, alias, options, container)
            }
            Service::Definition(definition) => {
                self.describe_container_definition(output, definition, options, container)
            }
            Service::Object(object) => {
                let io = io(output)?;
                io.title(&format!("Information for Service \"<info>{id}</info>\""))?;
                io.table(
                    vec![cell("Service ID"), cell("Class")],
                    vec![Row::cells([cell(id), cell(object_class(object))])],
                )
            }
        }
    }

    #[expect(clippy::too_many_lines, reason = "upstream's method, step by step")]
    fn describe_container_services(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        container: &mut ContainerBuilder,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let show_hidden = options.show_hidden;
        let show_tag = options.tag.filter(|tag| truthy(tag));

        let mut title = if show_hidden {
            "Symfony Container Hidden Services".to_owned()
        } else {
            "Symfony Container Services".to_owned()
        };

        if let Some(tag) = show_tag {
            let _ = write!(title, " Tagged with \"{tag}\" Tag");
        }

        io(output)?.title(&title)?;

        let mut services: Vec<(String, PhpArray)> = Vec::new();
        let mut service_ids = if let Some(tag) = show_tag {
            let ids: Vec<String> = container
                .find_tagged_service_ids(tag, false)
                .map_err(|e| di_error(&e))?
                .keys()
                .map(ToString::to_string)
                .collect();
            for service_id in ids {
                let definition = container
                    .get_definition(&service_id)
                    .map_err(|e| di_error(&e))?;
                let tags = resolve_priority_service_tags(container, &definition, Some(tag))?;
                services.push((service_id, tags));
            }
            sort_tagged_services_by_priority(&services)
        } else {
            sort_service_ids(container.get_service_ids())
        };
        // the tag attribute names, in the order they come
        let mut max_tags: Vec<String> = Vec::new();

        if let Some(filter) = options.filter {
            service_ids.retain(|id| filter(id));
        }

        let tags_of = |services: &[(String, PhpArray)], id: &str| -> PhpArray {
            services
                .iter()
                .find(|(s, _)| s == id)
                .map_or_default(|(_, tags)| tags.clone())
        };

        let mut kept = Vec::new();
        for service_id in service_ids {
            let definition = resolve_service_definition(container, &service_id)?;

            // filter out hidden services unless shown explicitly
            if show_hidden ^ is_hidden(&service_id) {
                continue;
            }

            if let Service::Definition(definition) = &definition {
                if definition.has_tag("container.excluded") {
                    continue;
                }
                if show_tag.is_some() {
                    for tag in tags_of(&services, &service_id).values() {
                        if let Value::Array(tag) = tag {
                            for key in tag.keys() {
                                let key = key_string(key);
                                if !max_tags.contains(&key) {
                                    max_tags.push(key);
                                }
                            }
                        }
                    }
                }
            }
            kept.push(service_id);
        }

        let tags_count = max_tags.len();

        let mut table_headers = vec![cell("Service ID")];
        table_headers.extend(max_tags.iter().map(|name| cell(name.as_str())));
        table_headers.push(cell("Class name"));
        let mut table_rows = Vec::new();
        let raw_output = options.raw_text;
        for service_id in kept {
            let definition = resolve_service_definition(container, &service_id)?;

            let styled_service_id = if raw_output {
                service_id.clone()
            } else {
                format!(
                    "<fg=cyan>{}</fg=cyan>",
                    OutputFormatter::escape(&service_id)
                )
            };
            match &definition {
                Service::Definition(definition) => {
                    if show_tag.is_some() {
                        let tags = sort_by_priority(&tags_of(&services, &service_id));
                        for (key, tag) in &tags {
                            let mut row = Vec::new();
                            if *key == Key::Int(0) {
                                row.push(cell(service_id.as_str()));
                            } else {
                                row.push(cell(" (same service as previous, another tag)"));
                            }
                            for tag_name in &max_tags {
                                let tag_value = match tag {
                                    Value::Array(tag) => tag.get(&Key::from(tag_name.as_str())),
                                    _ => None,
                                };
                                row.push(cell(tag_value.map_or_default(parameter_text)));
                            }
                            if *key == Key::Int(0) {
                                row.push(class_cell(definition.class()));
                            } else {
                                row.push(cell(""));
                            }
                            table_rows.push(Row::cells(row));
                        }
                    } else {
                        table_rows.push(Row::cells([
                            cell(styled_service_id),
                            class_cell(definition.class()),
                        ]));
                    }
                }
                Service::Alias(alias) => {
                    let mut row = vec![
                        cell(styled_service_id),
                        cell(format!("alias for \"{}\"", alias.id())),
                    ];
                    row.extend((0..tags_count).map(|_| cell("")));
                    table_rows.push(Row::cells(row));
                }
                Service::Object(object) => {
                    let mut row = vec![cell(styled_service_id), cell(object_class(object))];
                    row.extend((0..tags_count).map(|_| cell("")));
                    table_rows.push(Row::cells(row));
                }
            }
        }

        io(output)?.table(table_headers, table_rows)
    }

    #[expect(clippy::too_many_lines, reason = "upstream's method, step by step")]
    fn describe_container_definition(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        definition: &Definition,
        options: &DescribeOptions<'_>,
        mut container: Option<&mut ContainerBuilder>,
    ) -> Result<()> {
        if let Some(id) = options.id {
            io(output)?.title(&format!("Information for Service \"<info>{id}</info>\""))?;
        }

        let class = definition.class();
        let class_description = get_class_description(
            class.as_deref().unwrap_or_default(),
            container
                .as_deref()
                .map(ContainerBuilder::class_registry)
                .as_deref(),
        );
        if !class_description.is_empty() {
            io(output)?.text(&[&format!("{class_description}\n")])?;
        }

        let table_headers = vec![cell("Option"), cell("Value")];

        let mut table_rows = vec![
            Row::cells([cell("Service ID"), cell(options.id.unwrap_or("-"))]),
            Row::cells([
                cell("Class"),
                cell(class.as_deref().filter(|c| truthy(c)).unwrap_or("-")),
            ]),
        ];

        let tags = if options.omit_tags {
            PhpArray::new()
        } else if let Some(container) = container.as_deref_mut() {
            resolve_priority_service_tags(container, definition, None)?
        } else {
            definition.tags()
        };
        let tag_information = if tags.is_empty() {
            "-".to_owned()
        } else {
            let mut tag_information = Vec::new();
            for (tag_name, tag_data) in &tags {
                let tag_name = key_string(tag_name);
                let Value::Array(tag_data) = tag_data else {
                    continue;
                };
                for tag_parameters in tag_data.values() {
                    let parameters: Vec<String> = match tag_parameters {
                        Value::Array(parameters) => parameters
                            .iter()
                            .map(|(key, value)| {
                                format!(
                                    "<info>{}</info>: {}",
                                    key_string(key),
                                    parameter_text(value)
                                )
                            })
                            .collect(),
                        _ => Vec::new(),
                    };
                    let parameters = parameters.join(", ");

                    if parameters.is_empty() {
                        tag_information.push(tag_name.clone());
                    } else {
                        tag_information.push(format!("{tag_name} ({parameters})"));
                    }
                }
            }
            tag_information.join("\n")
        };
        table_rows.push(Row::cells([cell("Tags"), cell(tag_information)]));

        let calls = method_calls(definition);
        if !calls.is_empty() {
            let call_information: Vec<String> =
                calls.into_iter().map(|(method, _)| method).collect();
            table_rows.push(Row::cells([
                cell("Calls"),
                cell(call_information.join(", ")),
            ]));
        }

        let yes_no = |b: bool| cell(if b { "yes" } else { "no" });
        table_rows.push(Row::cells([cell("Public"), yes_no(definition.is_public())]));
        table_rows.push(Row::cells([
            cell("Synthetic"),
            yes_no(definition.is_synthetic()),
        ]));
        table_rows.push(Row::cells([cell("Lazy"), yes_no(definition.is_lazy())]));
        table_rows.push(Row::cells([cell("Shared"), yes_no(definition.is_shared())]));
        table_rows.push(Row::cells([
            cell("Abstract"),
            yes_no(definition.is_abstract()),
        ]));
        table_rows.push(Row::cells([
            cell("Autowired"),
            yes_no(definition.is_autowired()),
        ]));
        table_rows.push(Row::cells([
            cell("Autoconfigured"),
            yes_no(definition.is_autoconfigured()),
        ]));

        if let Some(file) = definition.file().filter(|f| truthy(f)) {
            table_rows.push(Row::cells([cell("Required File"), cell(file)]));
        }

        match factory_of(definition) {
            Some(Factory::Service(service, method)) => {
                table_rows.push(Row::cells([cell("Factory Service"), cell(service)]));
                table_rows.push(Row::cells([cell("Factory Method"), cell(method)]));
            }
            Some(Factory::InlineService(class, method)) => {
                table_rows.push(Row::cells([
                    cell("Factory Service"),
                    cell(format!(
                        "inline factory service ({})",
                        class.as_deref().unwrap_or("class not configured")
                    )),
                ]));
                table_rows.push(Row::cells([cell("Factory Method"), cell(method)]));
            }
            Some(Factory::Class(class, method)) => {
                table_rows.push(Row::cells([cell("Factory Class"), cell(class)]));
                table_rows.push(Row::cells([cell("Factory Method"), cell(method)]));
            }
            Some(Factory::Function(function)) => {
                table_rows.push(Row::cells([cell("Factory Function"), cell(function)]));
            }
            None => {}
        }

        let arguments = definition.arguments();
        if !arguments.is_empty() {
            let arguments_information = format_arguments(&arguments, options.is_debug);

            table_rows.push(Row::cells([
                cell("Arguments"),
                cell(arguments_information.join("\n")),
            ]));
        }

        let in_edges = match (container.as_deref_mut(), options.id) {
            (Some(container), Some(id)) => get_service_edges(container, id),
            _ => Vec::new(),
        };
        table_rows.push(Row::cells([
            cell("Usages"),
            cell(if in_edges.is_empty() {
                "none".to_owned()
            } else {
                in_edges.join("\n")
            }),
        ]));

        io(output)?.table(table_headers, table_rows)?;

        if let (Some(id), Some(container)) = (options.id, container) {
            let stack = get_decoration_stack(container, id);

            if stack.len() > 1 {
                let io = io(output)?;
                io.section("Decoration Stack")?;
                io.table(
                    vec![cell("ID"), cell("Class"), cell("Priority")],
                    stack
                        .into_iter()
                        .map(|item| {
                            Row::cells([
                                cell(item.id),
                                class_cell(item.class),
                                Cell::Value(Value::Int(item.priority)),
                            ])
                        })
                        .collect(),
                )?;
            }
        }
        Ok(())
    }

    fn describe_container_deprecations(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        container: &mut ContainerBuilder,
        _options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let Some(logs) = deprecation_logs(container)? else {
            return io(output)?.warning(&[
                "The deprecation file does not exist, please try warming the cache first.",
            ]);
        };
        if logs.is_empty() {
            return io(output)?.success(&["There are no deprecations in the logs!"]);
        }

        let mut formatted_logs = Vec::new();
        let mut remaining_count = 0;
        for log in &logs {
            formatted_logs.push(format!(
                "{}x: {}\n      in {}:{}",
                log_field(log, "count"),
                log_field(log, "message"),
                log_field(log, "file"),
                log_field(log, "line")
            ));
            remaining_count += log_count(log);
        }
        let io = io(output)?;
        io.title(&format!("Remaining deprecations ({remaining_count})"))?;
        let formatted_logs: Vec<&str> = formatted_logs.iter().map(String::as_str).collect();
        io.listing(&formatted_logs)
    }

    fn describe_container_alias(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        alias: &Alias,
        options: &DescribeOptions<'_>,
        container: Option<&mut ContainerBuilder>,
    ) -> Result<()> {
        let id = alias.id();
        if alias.is_public() {
            io(output)?.comment(&[&format!(
                "This service is a <info>public</info> alias for the service <info>{id}</info>"
            )])?;
        } else {
            io(output)?.comment(&[&format!(
                "This service is a <comment>private</comment> alias for the service <info>{id}</info>"
            )])?;
        }

        let Some(container) = container else {
            return Ok(());
        };

        let definition = container.get_definition(&id).map_err(|e| di_error(&e))?;
        self.describe_container_definition(
            output,
            &definition,
            &DescribeOptions {
                id: Some(&id),
                ..*options
            },
            Some(container),
        )
    }

    #[expect(
        clippy::too_many_lines,
        reason = "upstream's describeContainerEnvVars()"
    )]
    fn describe_container_env_vars(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        envs: &[ContainerEnvVar],
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let mut dump = Dumper::new(output.output());
        let io = io(output)?;
        io.title("Symfony Container Environment Variables")?;

        if let Some(name) = options.name {
            io.comment(&[&format!(
                "Displaying detailed environment variable usage matching {name}"
            )])?;

            let needle = name.to_ascii_lowercase();
            let mut matches = false;
            for env in envs {
                if name == env.name || env.name.to_ascii_lowercase().contains(&needle) {
                    matches = true;
                    io.section(&format!("%env({}:{})%", env.processor, env.name))?;
                    let processed = if env.default_available || env.runtime_available {
                        OutputFormatter::escape(&dump.dump(&env.processed_value))
                    } else {
                        "n/a".to_owned()
                    };
                    io.table(
                        Vec::new(),
                        vec![
                            Row::cells([
                                cell("<info>Default value</>"),
                                cell(available_dump(
                                    &mut dump,
                                    env.default_available,
                                    &env.default_value,
                                )),
                            ]),
                            Row::cells([
                                cell("<info>Real value</>"),
                                cell(available_dump(
                                    &mut dump,
                                    env.runtime_available,
                                    &env.runtime_value,
                                )),
                            ]),
                            Row::cells([cell("<info>Processed value</>"), cell(processed)]),
                            Row::cells([cell("<info>Used</>"), cell(yes_or_no(env.used))]),
                            Row::cells([cell("<info>Inlined</>"), cell(yes_or_no(env.inlined))]),
                        ],
                    )?;
                }
            }

            if matches {
                io.comment(&["Note real values might be different between web and CLI."])?;
            } else {
                io.block(
                    &["None of the environment variables match this name."],
                    None,
                    None,
                    " ",
                    false,
                    true,
                )?;
            }

            return Ok(());
        }

        if envs.is_empty() {
            return io.block(
                &["No environment variables are being used."],
                None,
                None,
                " ",
                false,
                true,
            );
        }

        let mut has_inlined = false;
        let mut names: Vec<&str> = Vec::new();
        let mut rows = Vec::new();
        let mut missing: Vec<&str> = Vec::new();
        for env in envs {
            if names.contains(&env.name.as_str()) {
                continue;
            }
            names.push(&env.name);
            let same_name = || envs.iter().filter(|other| other.name == env.name);
            let is_inlined = same_name().any(|other| other.inlined);
            has_inlined |= is_inlined;

            rows.push(Row::cells([
                cell(env.name.as_str()),
                cell(available_dump(
                    &mut dump,
                    env.default_available,
                    &env.default_value,
                )),
                cell(available_dump(
                    &mut dump,
                    env.runtime_available,
                    &env.runtime_value,
                )),
                cell(yes_or_no(same_name().any(|other| other.used))),
                cell(yes_or_no(is_inlined)),
            ]));
            // the "default" processor carries the fallback, so an unset variable is not missing
            if !env.default_available
                && !env.runtime_available
                && !env.processor.split(':').any(|p| p == "default")
                && !missing.contains(&env.name.as_str())
            {
                missing.push(&env.name);
            }
        }

        io.table(
            ["Name", "Default value", "Real value", "Used", "Inlined"]
                .map(cell)
                .to_vec(),
            rows,
        )?;
        io.comment(&["Note real values might be different between web and CLI."])?;
        if has_inlined {
            io.comment(&["Inlined variables were read in at least one place when the container was compiled, so the container must be rebuilt for a new value to apply."])?;
        }

        if !missing.is_empty() {
            io.warning(&["The following variables are missing:"])?;
            io.listing(&missing)?;
        }

        Ok(())
    }

    fn describe_event_dispatcher_listeners(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        dispatcher: &dyn EventDispatcherInterface,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let mut title = "Registered Listeners".to_owned();

        if let Some(dispatcher_service_name) = options.dispatcher_service_name {
            let _ = write!(title, " of Event Dispatcher \"{dispatcher_service_name}\"");
        }

        let io = io(output)?;
        if let Some(event) = options.event {
            let _ = write!(title, " for \"{event}\" Event");
            let registered_listeners = dispatcher.get_listeners(event);
            io.title(&title)?;
            render_event_listener_table(dispatcher, event, &registered_listeners, io)
        } else {
            title.push_str(" Grouped by Event");
            let registered_listeners = registered_listeners(dispatcher, options);
            io.title(&title)?;
            for (event_listened, event_listeners) in registered_listeners {
                io.section(&format!("\"{event_listened}\" event"))?;
                render_event_listener_table(dispatcher, &event_listened, &event_listeners, io)?;
            }
            Ok(())
        }
    }

    fn describe_callable(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        callable: &CallableDescription,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        write_text(output, &format_callable_description(callable), options)
    }

    fn describe_container_parameter(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        parameter: &Value,
        deprecation: Option<&ParameterDeprecationText>,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let parameter_name = options.parameter.unwrap_or_default();
        let mut rows = vec![Row::cells([
            cell(parameter_name),
            cell(parameter_text(parameter)),
        ])];

        if let Some(deprecation) = deprecation {
            rows.push(deprecation_row(deprecation)?);
        }

        io(output)?.table(vec![cell("Parameter"), cell("Value")], rows)
    }
}

/// `$dump($value)` when the value is available, else `n/a`.
fn available_dump(dump: &mut Dumper, available: bool, value: &Value) -> String {
    if available {
        OutputFormatter::escape(&dump.dump(value))
    } else {
        "n/a".to_owned()
    }
}

/// `$options['output']`: the `SymfonyStyle` the `txt` format writes the
/// container with.
/// `writeText($content, $options)`.
fn write_text(
    output: &mut DescriptorOutput<'_, '_>,
    content: &str,
    options: &DescribeOptions<'_>,
) -> Result<()> {
    let content = if options.raw_text {
        symfony_console::php::strip_tags(content)
    } else {
        content.to_owned()
    };
    output.write(&content, options.raw_output.is_none_or(|raw| !raw))
}

fn io<'o, 's>(output: &'o mut DescriptorOutput<'_, 's>) -> Result<&'o mut SymfonyStyle<'s>> {
    output.style().ok_or_else(|| {
        ConsoleError::Thrown(Thrown::new(
            "Error",
            "Call to a member function table() on null".to_owned(),
            0,
        ))
    })
}

/// A PHP truthy string: not `''` and not `'0'`.
fn truthy(s: &str) -> bool {
    !s.is_empty() && s != "0"
}

/// A class name cell: `null` when the definition has no class.
fn class_cell(class: Option<String>) -> Cell {
    class.map_or_else(Cell::null, cell)
}

/// The row `new TableCell('<comment>(Since …)</comment>', ['colspan' => 2])`.
fn deprecation_row(deprecation: &ParameterDeprecationText) -> Result<Row> {
    let deprecation = TableCell::with_options(
        format!("<comment>({})</comment>", deprecation.since()),
        &[("colspan", CellOption::Int(2))],
    )?;
    Ok(Row::cells([Cell::Table(deprecation)]))
}

/// `formatLazyProxyArgument($argument)`.
fn format_lazy_proxy_argument(argument: &LazyProxyArgument) -> String {
    let interfaces: Vec<String> = argument.interfaces().values().map(string).collect();
    format!(
        "Lazy Proxy for Service({}){}",
        argument.service().id(),
        if interfaces.is_empty() {
            String::new()
        } else {
            format!(" implementing \"{}\"", interfaces.join("\", \""))
        }
    )
}

/// `yes` or `no`.
const fn yes_or_no(yes: bool) -> &'static str {
    if yes { "yes" } else { "no" }
}

/// `formatArguments($arguments, $options)`.
fn format_arguments(arguments: &PhpArray, is_debug: bool) -> Vec<String> {
    arguments
        .values()
        .flat_map(|argument| argument_information(argument, is_debug))
        .collect()
}

/// The lines of `formatArguments()` for one argument.
fn argument_information(argument: &Value, is_debug: bool) -> Vec<String> {
    let argument = match ServiceClosureArgument::from_value(argument) {
        Some(closure) => closure
            .values()
            .values()
            .next()
            .cloned()
            .unwrap_or(Value::Null),
        None => argument.clone(),
    };

    if let Some(reference) = Reference::from_value(&argument) {
        return vec![format!("Service({})", reference.id())];
    }
    if let Some(iterator) = IteratorArgument::from_value(&argument) {
        let values = iterator.values();
        let mut lines = vec![if let Some(tag) = iterator.tag() {
            format!(
                "Tagged Iterator for \"{tag}\"{}",
                if is_debug {
                    String::new()
                } else {
                    format!(" ({} element(s))", values.len())
                }
            )
        } else {
            format!("Iterator ({} element(s))", values.len())
        }];

        let information = format_arguments(&values, is_debug);
        lines.extend(information.iter().map(|line| format!("- {line}")));
        return lines;
    }
    if let Some(class_map) = TaggedClassMapArgument::from_value(&argument) {
        let values = class_map.values();
        let count = if is_debug {
            String::new()
        } else {
            format!(" ({} element(s))", values.len())
        };
        let mut lines = vec![format!(
            "Tagged class map for \"{}\"{count}",
            class_map.tag()
        )];

        for (key, class) in values.iter() {
            lines.push(format!(
                "- {} => {}",
                string(&key.to_value()),
                string(class)
            ));
        }
        return lines;
    }
    if let Some(lazy_proxy) = LazyProxyArgument::from_value(&argument) {
        return vec![format_lazy_proxy_argument(&lazy_proxy)];
    }
    if let Some(locator) = ServiceLocatorArgument::from_value(&argument) {
        return vec![format!(
            "Service locator ({} element(s))",
            locator.values().len()
        )];
    }
    if let Some(env_closure) = EnvClosureArgument::from_value(&argument) {
        let default = env_closure.default_value();
        return vec![format!(
            "{} ({}{})",
            if env_closure.is_stringable() {
                "Stringable env closure"
            } else {
                "Env closure"
            },
            env_closure.value(),
            if default.is_null() {
                String::new()
            } else {
                format!(", default: {}", parameter_text(default))
            }
        )];
    }
    if Definition::from_value(&argument).is_some() {
        return vec!["Inlined Service".to_owned()];
    }
    if let Value::Object(object) = &argument
        && object.instance_of("UnitEnum")
    {
        return vec![format_value(&argument)];
    }
    if let Some(abstract_argument) = AbstractArgument::from_value(&argument) {
        return vec![format!("Abstract argument ({})", abstract_argument.text())];
    }
    match &argument {
        Value::Array(array) => vec![format!("Array ({} element(s))", array.len())],
        other => vec![parameter_text(other)],
    }
}
