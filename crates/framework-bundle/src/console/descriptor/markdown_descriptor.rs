//! Port of Symfony\Bundle\FrameworkBundle\Console\Descriptor\MarkdownDescriptor.php:
//! the `md` format.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Console/Descriptor/MarkdownDescriptor.php

use std::fmt::Write as _;

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::exception::{ConsoleError, Result};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::parameter_bag::ParameterBag;
use symfony_dependency_injection::{Alias, Definition};
use symfony_event_dispatcher::{EventDispatcherInterface, Listener};
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;

use super::descriptor::{
    CallableDescription, ContainerEnvVar, DescribeOptions, Descriptor, DescriptorOutput, Factory,
    ParameterDeprecationText, Service, aliases_of, all_deprecated, compile, deprecation_logs,
    deprecation_message, deprecation_of, di_error, factory_of, find_definitions_by_tag,
    format_parameter, format_value, get_class_description, get_decoration_stack,
    get_reverse_aliases, get_service_edges, invalid_argument, is_hidden, key_string, ksort,
    log_count, log_field, method_calls, object_class, registered_listeners,
    resolve_priority_service_tags, resolve_service_definition, route_class, sort_parameters,
    sort_service_ids, sort_tagged_services_by_priority, sort_tags_by_priority, string, strings,
};

/// `MarkdownDescriptor`.
#[derive(Debug, Default)]
pub struct MarkdownDescriptor;

/// `formatRouterConfig($array)`.
fn format_router_config(array: &PhpArray) -> String {
    if array.is_empty() {
        return "NONE".to_owned();
    }

    let mut string = String::new();
    for (name, value) in ksort(array) {
        let _ = write!(
            string,
            "\n    - `{}`: {}",
            key_string(&name),
            format_value(&value)
        );
    }

    string
}

impl Descriptor for MarkdownDescriptor {
    fn describe_route_collection(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        routes: &RouteCollection,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let reverse_aliases = get_reverse_aliases(routes);
        let mut first = true;
        for (name, route) in routes.all() {
            if first {
                first = false;
            } else {
                output.write("\n\n", false)?;
            }
            let name = name.to_string_lossy();
            // ['name' => $name]
            let route_options = DescribeOptions {
                name: Some(&name),
                route_subclass: options.route_subclass,
                ..DescribeOptions::default()
            };
            self.describe_route(output, route, &route_options)?;
            let aliases = aliases_of(&reverse_aliases, &name);
            if options.show_aliases && !aliases.is_empty() {
                output.write(
                    &format!(
                        "- Aliases: \n{}",
                        aliases
                            .iter()
                            .map(|alias| format!("    - {alias}"))
                            .collect::<Vec<_>>()
                            .join("\n")
                    ),
                    false,
                )?;
            }
        }
        output.write("\n", false)
    }

    fn describe_route(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        route: &Route,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let compiled = compile(route, options)?;
        let host = !route.host().is_empty();
        let joined = |array: &PhpArray| {
            if array.is_empty() {
                "ANY".to_owned()
            } else {
                strings(array).join("|")
            }
        };
        let mut text = format!(
            "- Path: {}\n- Path Regex: {}\n- Host: {}\n- Host Regex: {}\n- Scheme: {}\n- Method: {}\n- Class: {}\n- Defaults: {}\n- Requirements: {}\n- Options: {}",
            route.path().to_string_lossy(),
            compiled.regex().to_string_lossy(),
            if host {
                route.host().to_string_lossy().into_owned()
            } else {
                "ANY".to_owned()
            },
            if host {
                compiled
                    .host_regex()
                    .map_or_default(|r| r.to_string_lossy().into_owned())
            } else {
                String::new()
            },
            joined(route.schemes()),
            joined(route.methods()),
            route_class(options),
            format_router_config(route.defaults()),
            if route.requirements().is_empty() {
                "NO CUSTOM".to_owned()
            } else {
                format_router_config(route.requirements())
            },
            format_router_config(route.options()),
        );

        if !route.condition().is_empty() {
            let _ = write!(
                text,
                "\n- Condition: {}",
                route.condition().to_string_lossy()
            );
        }

        match options.name {
            Some(name) => output.write(
                &format!("{name}\n{}\n\n{text}", "-".repeat(name.len())),
                false,
            )?,
            None => output.write(&text, false)?,
        }
        output.write("\n", false)
    }

    fn describe_container_parameters(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        parameters: &ParameterBag,
        _options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let deprecated_parameters = all_deprecated(parameters);

        output.write("Container parameters\n====================\n", false)?;
        for (key, value) in sort_parameters(parameters) {
            let key = key_string(&key);
            output.write(
                &format!(
                    "\n- `{key}`: `{}`{}",
                    format_parameter(&value),
                    deprecation_of(&deprecated_parameters, &key)
                        .map_or_default(|deprecation| format!(" *{}*", deprecation.since()))
                ),
                false,
            )?;
        }
        Ok(())
    }

    fn describe_container_tags(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        container: &mut ContainerBuilder,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let show_hidden = options.show_hidden;
        output.write("Container tags\n==============", false)?;

        for (tag, definitions) in find_definitions_by_tag(container, show_hidden)? {
            output.write(&format!("\n\n{tag}\n{}", "-".repeat(tag.len())), false)?;
            for (service_id, definition) in definitions {
                output.write("\n\n", false)?;
                if let Service::Definition(definition) = definition {
                    self.describe_container_definition(
                        output,
                        &definition,
                        &DescribeOptions {
                            omit_tags: true,
                            id: Some(&service_id),
                            ..DescribeOptions::default()
                        },
                        Some(container),
                    )?;
                }
            }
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
                output.write(&format!("**`{id}`:** `{}`", object_class(object)), false)
            }
        }
    }

    fn describe_container_deprecations(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        container: &mut ContainerBuilder,
        _options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let Some(logs) = deprecation_logs(container)? else {
            return Err(ConsoleError::Thrown(Thrown::new(
                "Symfony\\Component\\Console\\Exception\\RuntimeException",
                "The deprecation file does not exist, please try warming the cache first."
                    .to_owned(),
                0,
            )));
        };
        if logs.is_empty() {
            return output.write("## There are no deprecations in the logs!\n", false);
        }

        let mut formatted_logs = Vec::new();
        let mut remaining_count = 0;
        for log in &logs {
            formatted_logs.push(format!(
                "- {}x: \"{}\" in {}:{}\n",
                log_field(log, "count"),
                log_field(log, "message"),
                log_field(log, "file"),
                log_field(log, "line")
            ));
            remaining_count += log_count(log);
        }

        output.write(
            &format!("## Remaining deprecations ({remaining_count})\n\n"),
            false,
        )?;
        for formatted_log in formatted_logs {
            output.write(&formatted_log, false)?;
        }
        Ok(())
    }

    fn describe_container_services(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        container: &mut ContainerBuilder,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let show_hidden = options.show_hidden;

        let mut title = if show_hidden {
            "Hidden services".to_owned()
        } else {
            "Services".to_owned()
        };
        if let Some(tag) = options.tag {
            let _ = write!(title, " with tag `{tag}`");
        }
        output.write(&format!("{title}\n{}", "=".repeat(title.len())), false)?;

        let mut service_ids = match options.tag.filter(|tag| !tag.is_empty() && *tag != "0") {
            Some(tag) => {
                let tagged: Vec<(String, PhpArray)> = container
                    .find_tagged_service_ids(tag, false)
                    .map_err(|e| di_error(&e))?
                    .iter()
                    .map(|(id, tags)| (id.to_string(), tags.clone()))
                    .collect();
                sort_tagged_services_by_priority(&tagged)
            }
            None => sort_service_ids(container.get_service_ids()),
        };
        let mut definitions = Vec::new();
        let mut aliases = Vec::new();
        let mut services = Vec::new();

        if let Some(filter) = options.filter {
            service_ids.retain(|id| filter(id));
        }

        for service_id in service_ids {
            let service = resolve_service_definition(container, &service_id)?;

            if show_hidden ^ is_hidden(&service_id) {
                continue;
            }

            match service {
                Service::Alias(alias) => aliases.push((service_id, alias)),
                Service::Definition(definition) => {
                    if definition.has_tag("container.excluded") {
                        continue;
                    }
                    definitions.push((service_id, definition));
                }
                Service::Object(object) => services.push((service_id, object)),
            }
        }

        if !definitions.is_empty() {
            output.write("\n\nDefinitions\n-----------\n", false)?;
            for (id, service) in definitions {
                output.write("\n", false)?;
                self.describe_container_definition(
                    output,
                    &service,
                    &DescribeOptions {
                        id: Some(&id),
                        ..DescribeOptions::default()
                    },
                    Some(container),
                )?;
            }
        }

        if !aliases.is_empty() {
            output.write("\n\nAliases\n-------\n", false)?;
            for (id, service) in aliases {
                output.write("\n", false)?;
                self.describe_container_alias(
                    output,
                    &service,
                    &DescribeOptions {
                        id: Some(&id),
                        ..DescribeOptions::default()
                    },
                    None,
                )?;
            }
        }

        if !services.is_empty() {
            output.write("\n\nServices\n--------\n", false)?;
            for (id, service) in services {
                output.write("\n", false)?;
                output.write(&format!("- `{id}`: `{}`", object_class(&service)), false)?;
            }
        }
        Ok(())
    }

    #[expect(clippy::too_many_lines, reason = "upstream's method, step by step")]
    fn describe_container_definition(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        definition: &Definition,
        options: &DescribeOptions<'_>,
        mut container: Option<&mut ContainerBuilder>,
    ) -> Result<()> {
        let mut text = String::new();

        let class = definition.class();
        let class_description = get_class_description(
            class.as_deref().unwrap_or_default(),
            container
                .as_deref()
                .map(ContainerBuilder::class_registry)
                .as_deref(),
        );
        if !class_description.is_empty() {
            let _ = writeln!(text, "- Description: `{class_description}`");
        }

        let yes_no = |b: bool| if b { "yes" } else { "no" };
        let _ = write!(
            text,
            "- Class: `{}`\n- Public: {}\n- Synthetic: {}\n- Lazy: {}\n- Shared: {}\n- Abstract: {}\n- Autowired: {}\n- Autoconfigured: {}",
            class.as_deref().unwrap_or_default(),
            yes_no(definition.is_public()),
            yes_no(definition.is_synthetic()),
            yes_no(definition.is_lazy()),
            yes_no(definition.is_shared()),
            yes_no(definition.is_abstract()),
            yes_no(definition.is_autowired()),
            yes_no(definition.is_autoconfigured()),
        );

        if definition.is_deprecated() {
            text.push_str("\n- Deprecated: yes");
            let _ = write!(
                text,
                "\n- Deprecation message: {}",
                deprecation_message(definition, options.id)
            );
        } else {
            text.push_str("\n- Deprecated: no");
        }

        let _ = write!(
            text,
            "\n- Arguments: {}",
            yes_no(!definition.arguments().is_empty())
        );

        if let Some(file) = definition.file().filter(|f| !f.is_empty() && f != "0") {
            let _ = write!(text, "\n- File: `{file}`");
        }

        match factory_of(definition) {
            Some(Factory::Service(service, method)) => {
                let _ = write!(text, "\n- Factory Service: `{service}`");
                let _ = write!(text, "\n- Factory Method: `{method}`");
            }
            Some(Factory::InlineService(class, method)) => {
                let _ = write!(
                    text,
                    "\n- Factory Service: inline factory service ({})",
                    class
                        .filter(|c| !c.is_empty() && c != "0")
                        .map_or_else(|| "not configured".to_owned(), |c| format!("`{c}`"))
                );
                let _ = write!(text, "\n- Factory Method: `{method}`");
            }
            Some(Factory::Class(class, method)) => {
                let _ = write!(text, "\n- Factory Class: `{class}`");
                let _ = write!(text, "\n- Factory Method: `{method}`");
            }
            Some(Factory::Function(function)) => {
                let _ = write!(text, "\n- Factory Function: `{function}`");
            }
            None => {}
        }

        for (method, _) in method_calls(definition) {
            let _ = write!(text, "\n- Call: `{method}`");
        }

        if !options.omit_tags {
            let tags = match container.as_deref_mut() {
                Some(container) => resolve_priority_service_tags(container, definition, None)?,
                None => definition.tags(),
            };
            for (tag_name, tag_data) in &sort_tags_by_priority(&tags) {
                let Value::Array(tag_data) = tag_data else {
                    continue;
                };
                for parameters in tag_data.values() {
                    let _ = write!(text, "\n- Tag: `{}`", key_string(tag_name));
                    if let Value::Array(parameters) = parameters {
                        for (name, value) in parameters {
                            let value = match value {
                                Value::Array(_) => format_parameter(value),
                                other => string(other),
                            };
                            let _ = write!(text, "\n    - {}: {value}", ucfirst(&key_string(name)));
                        }
                    }
                }
            }
        }

        let in_edges = match (container.as_deref_mut(), options.id) {
            (Some(container), Some(id)) => get_service_edges(container, id),
            _ => Vec::new(),
        };
        let _ = write!(
            text,
            "\n- Usages: {}",
            if in_edges.is_empty() {
                "none".to_owned()
            } else {
                in_edges.join(", ")
            }
        );

        if let (Some(id), Some(container)) = (options.id, container) {
            let stack = get_decoration_stack(container, id);
            if stack.len() > 1 {
                text.push_str("\n- Decoration Stack:\n");
                for item in stack {
                    let _ = writeln!(
                        text,
                        "  - Id: `{}`\n    Class: `{}`\n    Priority: {}",
                        item.id,
                        item.class.unwrap_or_default(),
                        item.priority
                    );
                }
            }
        }

        match options.id {
            Some(id) => output.write(&format!("### {id}\n\n{text}\n"), false),
            None => output.write(&text, false),
        }
    }

    fn describe_container_alias(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        alias: &Alias,
        options: &DescribeOptions<'_>,
        container: Option<&mut ContainerBuilder>,
    ) -> Result<()> {
        let alias_id = alias.id();
        let text = format!(
            "- Service: `{alias_id}`\n- Public: {}",
            if alias.is_public() { "yes" } else { "no" }
        );

        let Some(id) = options.id else {
            return output.write(&text, false);
        };

        output.write(&format!("### {id}\n\n{text}\n"), false)?;

        let Some(container) = container else {
            return Ok(());
        };

        output.write("\n", false)?;
        let definition = container
            .get_definition(&alias_id)
            .map_err(|e| di_error(&e))?;
        self.describe_container_definition(
            output,
            &definition,
            &DescribeOptions {
                id: Some(&alias_id),
                ..*options
            },
            Some(container),
        )
    }

    fn describe_container_env_vars(
        &mut self,
        _output: &mut DescriptorOutput<'_, '_>,
        _envs: &[ContainerEnvVar],
        _options: &DescribeOptions<'_>,
    ) -> Result<()> {
        Err(ConsoleError::Logic(
            "Using the markdown format to debug environment variables is not supported.".to_owned(),
        ))
    }

    fn describe_event_dispatcher_listeners(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        dispatcher: &dyn EventDispatcherInterface,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let mut title = "Registered listeners".to_owned();

        if let Some(dispatcher_service_name) = options.dispatcher_service_name {
            let _ = write!(title, " of event dispatcher \"{dispatcher_service_name}\"");
        }

        if let Some(event) = options.event {
            let _ = write!(title, " for event `{event}` ordered by descending priority");
            output.write(&format!("# {title}\n"), false)?;
            for (order, listener) in dispatcher.get_listeners(event).iter().enumerate() {
                output.write(&format!("\n## Listener {}\n", order + 1), false)?;
                self.describe_callable(
                    output,
                    &CallableDescription::from_listener(listener),
                    &DescribeOptions::default(),
                )?;
                output.write(
                    &format!("- Priority: `{}`\n", priority(dispatcher, event, listener)),
                    false,
                )?;
            }
        } else {
            let registered_listeners = registered_listeners(dispatcher, options);
            output.write(&format!("# {title}\n"), false)?;
            for (event_listened, event_listeners) in registered_listeners {
                output.write(&format!("\n## {event_listened}\n"), false)?;

                for (order, event_listener) in event_listeners.iter().enumerate() {
                    output.write(&format!("\n### Listener {}\n", order + 1), false)?;
                    self.describe_callable(
                        output,
                        &CallableDescription::from_listener(event_listener),
                        &DescribeOptions::default(),
                    )?;
                    output.write(
                        &format!(
                            "- Priority: `{}`\n",
                            priority(dispatcher, &event_listened, event_listener)
                        ),
                        false,
                    )?;
                }
            }
        }
        Ok(())
    }

    fn describe_callable(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        callable: &CallableDescription,
        _options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let mut string = String::new();

        match callable {
            CallableDescription::ObjectMethod { class, method } => {
                string.push_str("\n- Type: `function`");
                let _ = write!(string, "\n- Name: `{method}`");
                let _ = write!(string, "\n- Class: `{class}`");
            }
            CallableDescription::StaticMethod { class, method } => {
                string.push_str("\n- Type: `function`");
                if let Some(method) = method.strip_prefix("parent::") {
                    let _ = write!(string, "\n- Name: `{method}`");
                    let _ = write!(string, "\n- Class: `{class}`");
                    string.push_str("\n- Static: yes");
                    string.push_str("\n- Parent: yes");
                } else {
                    let _ = write!(string, "\n- Name: `{method}`");
                    let _ = write!(string, "\n- Class: `{class}`");
                    string.push_str("\n- Static: yes");
                }
            }
            CallableDescription::String(callable) => {
                string.push_str("\n- Type: `function`");
                if let Some((class, name)) = callable.split_once("::") {
                    let name = name.split("::").next().unwrap_or(name);
                    let _ = write!(string, "\n- Name: `{name}`");
                    let _ = write!(string, "\n- Class: `{class}`");
                    string.push_str("\n- Static: yes");
                } else {
                    let _ = write!(string, "\n- Name: `{callable}`");
                }
            }
            CallableDescription::Closure {
                name,
                called_class,
                has_this,
            } => {
                string.push_str("\n- Type: `closure`");
                if let Some(name) = name {
                    let _ = write!(string, "\n- Name: `{name}`");
                    if let Some(class) = called_class {
                        let _ = write!(string, "\n- Class: `{class}`");
                        if !has_this {
                            string.push_str("\n- Static: yes");
                        }
                    }
                }
            }
            CallableDescription::Invokable(class) => {
                string.push_str("\n- Type: `object`");
                let _ = write!(string, "\n- Name: `{class}`");
            }
        }

        output.write(&format!("{string}\n"), false)
    }

    fn describe_container_parameter(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        parameter: &Value,
        deprecation: Option<&ParameterDeprecationText>,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        if let Some(name) = options.parameter {
            output.write(
                &format!(
                    "{name}\n{}\n\n{}{}",
                    "=".repeat(name.len()),
                    format_parameter(parameter),
                    deprecation
                        .map_or_default(|deprecation| format!("\n\n*{}*", deprecation.since()))
                ),
                false,
            )
        } else {
            output.write(&string(parameter), false)
        }
    }
}

/// `ucfirst($string)`: the first byte in upper case (ASCII).
fn ucfirst(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

/// `sprintf('%d', $eventDispatcher->getListenerPriority($event, $listener))`.
fn priority(dispatcher: &dyn EventDispatcherInterface, event: &str, listener: &Listener) -> i64 {
    dispatcher
        .get_listener_priority(event, listener)
        .unwrap_or_default()
}
