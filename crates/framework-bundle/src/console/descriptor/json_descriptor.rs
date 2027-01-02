//! Port of Symfony\Bundle\FrameworkBundle\Console\Descriptor\JsonDescriptor.php:
//! the `json` format. The data is built as PHP arrays and written with
//! `json_encode()` (`php2rs_compatibility_tools::value::json`), so keys, order and escapes are
//! PHP's.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Console/Descriptor/JsonDescriptor.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::json::{self, EncodeFailure, JSON_PRETTY_PRINT};
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_console::exception::{ConsoleError, Result};
use symfony_dependency_injection::argument::{
    AbstractArgument, Argument, EnvClosureArgument, LazyProxyArgument, ServiceClosureArgument,
    TaggedClassMapArgument,
};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::dumper::expression_text;
use symfony_dependency_injection::parameter_bag::ParameterBag;
use symfony_dependency_injection::reference::{Parameter, Reference};
use symfony_dependency_injection::{Alias, Definition};
use symfony_event_dispatcher::{EventDispatcherInterface, Listener};
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;

use super::descriptor::{
    CallableDescription, ContainerEnvVar, DescribeOptions, Descriptor, DescriptorOutput, Factory,
    ParameterDeprecationText, Service, aliases_of, all_deprecated, compile, deprecation_logs,
    deprecation_message, di_error, factory_of, find_definitions_by_tag, get_class_description,
    get_decoration_stack, get_reverse_aliases, get_service_edges, invalid_argument, is_hidden,
    key_string, log_count, method_calls, object_class, registered_listeners,
    resolve_priority_service_tags, resolve_service_definition, route_class, sort_parameters,
    sort_service_ids, sort_tagged_services_by_priority, sort_tags_by_priority, strings,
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

    fn describe_container_parameters(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        parameters: &ParameterBag,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        write_data(
            output,
            sort_parameters_with_deprecations(parameters),
            options,
        )
    }

    fn describe_container_tags(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        container: &mut ContainerBuilder,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let show_hidden = options.show_hidden;
        let mut data = PhpArray::new();

        for (tag, definitions) in find_definitions_by_tag(container, show_hidden)? {
            let mut list = Vec::new();
            for (_, definition) in definitions {
                if let Service::Definition(definition) = definition {
                    list.push(Value::Array(get_container_definition_data(
                        &definition,
                        true,
                        Some(container),
                        options.id,
                    )?));
                }
            }
            data.insert(tag.as_str(), Value::Array(PhpArray::list(list)));
        }

        write_data(output, data, options)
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
                let data = get_container_definition_data(
                    definition,
                    options.omit_tags,
                    container,
                    Some(id),
                )?;
                write_data(output, data, options)
            }
            // writeData() takes an array: PHP throws a TypeError
            Service::Object(_) => Err(ConsoleError::Thrown(Thrown::new(
                "TypeError",
                format!(
                    "{CLASS}::writeData(): Argument #1 ($data) must be of type array, string given"
                ),
                0,
            ))),
        }
    }

    fn describe_container_services(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        container: &mut ContainerBuilder,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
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
        let show_hidden = options.show_hidden;
        let omit_tags = options.omit_tags;
        let mut definitions = PhpArray::new();
        let mut aliases = PhpArray::new();
        let mut services = PhpArray::new();

        if let Some(filter) = options.filter {
            service_ids.retain(|id| filter(id));
        }

        for service_id in service_ids {
            let service = resolve_service_definition(container, &service_id)?;

            if show_hidden ^ is_hidden(&service_id) {
                continue;
            }

            match service {
                Service::Alias(alias) => {
                    aliases.insert(
                        service_id.as_str(),
                        Value::Array(get_container_alias_data(&alias)),
                    );
                }
                Service::Definition(definition) => {
                    if definition.has_tag("container.excluded") {
                        continue;
                    }
                    let data = get_container_definition_data(
                        &definition,
                        omit_tags,
                        Some(container),
                        Some(&service_id),
                    )?;
                    definitions.insert(service_id.as_str(), Value::Array(data));
                }
                Service::Object(object) => {
                    services.insert(
                        service_id.as_str(),
                        Value::from(object_class(&object).as_str()),
                    );
                }
            }
        }

        let mut data = PhpArray::new();
        data.insert("definitions", Value::Array(definitions));
        data.insert("aliases", Value::Array(aliases));
        data.insert("services", Value::Array(services));
        write_data(output, data, options)
    }

    fn describe_container_definition(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        definition: &Definition,
        options: &DescribeOptions<'_>,
        container: Option<&mut ContainerBuilder>,
    ) -> Result<()> {
        let data =
            get_container_definition_data(definition, options.omit_tags, container, options.id)?;
        write_data(output, data, options)
    }

    fn describe_container_alias(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        alias: &Alias,
        options: &DescribeOptions<'_>,
        container: Option<&mut ContainerBuilder>,
    ) -> Result<()> {
        let Some(container) = container else {
            return write_data(output, get_container_alias_data(alias), options);
        };

        let id = alias.id();
        let definition = container.get_definition(&id).map_err(|e| di_error(&e))?;
        let data = PhpArray::list([
            Value::Array(get_container_alias_data(alias)),
            Value::Array(get_container_definition_data(
                &definition,
                options.omit_tags,
                Some(container),
                Some(&id),
            )?),
        ]);
        write_data(
            output,
            data,
            &DescribeOptions {
                id: Some(&id),
                ..*options
            },
        )
    }

    fn describe_container_deprecations(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        container: &mut ContainerBuilder,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let Some(logs) = deprecation_logs(container)? else {
            return Err(runtime_exception(
                "The deprecation file does not exist, please try warming the cache first.",
            ));
        };

        let mut formatted_logs = Vec::new();
        let mut remaining_count = 0;
        for log in &logs {
            let mut formatted = PhpArray::new();
            for key in ["message", "file", "line", "count"] {
                formatted.insert(
                    key,
                    log.get(&Key::from(key)).cloned().unwrap_or(Value::Null),
                );
            }
            formatted_logs.push(Value::Array(formatted));
            remaining_count += log_count(log);
        }

        let mut data = PhpArray::new();
        data.insert("remainingCount", Value::Int(remaining_count));
        data.insert("deprecations", Value::Array(PhpArray::list(formatted_logs)));
        write_data(output, data, options)
    }

    fn describe_container_env_vars(
        &mut self,
        _output: &mut DescriptorOutput<'_, '_>,
        _envs: &[ContainerEnvVar],
        _options: &DescribeOptions<'_>,
    ) -> Result<()> {
        Err(ConsoleError::Logic(
            "Using the JSON format to debug environment variables is not supported.".to_owned(),
        ))
    }

    fn describe_event_dispatcher_listeners(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        dispatcher: &dyn EventDispatcherInterface,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        write_data(
            output,
            get_event_dispatcher_listeners_data(dispatcher, options),
            options,
        )
    }

    fn describe_callable(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        callable: &CallableDescription,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        write_data(output, get_callable_data(callable), options)
    }

    fn describe_container_parameter(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        parameter: &Value,
        deprecation: Option<&ParameterDeprecationText>,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let key = options.parameter.unwrap_or_default();
        let mut data = PhpArray::new();
        data.insert(key, parameter.clone());

        if let Some(deprecation) = deprecation {
            data.insert("_deprecation", Value::from(deprecation.since().as_str()));
        }

        write_data(output, data, options)
    }
}

/// `JsonDescriptor::class`.
const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Console\\Descriptor\\JsonDescriptor";

/// PHP's `RuntimeException` (the console's).
fn runtime_exception(message: &str) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new(
        "Symfony\\Component\\Console\\Exception\\RuntimeException",
        message.to_owned(),
        0,
    ))
}

/// `sortParameters($parameters)`, with the `_deprecations`.
fn sort_parameters_with_deprecations(parameters: &ParameterBag) -> PhpArray {
    let mut sorted_parameters = PhpArray::new();
    for (key, value) in sort_parameters(parameters) {
        sorted_parameters.insert(key, value);
    }

    let deprecated = all_deprecated(parameters);
    if !deprecated.is_empty() {
        let mut deprecations = PhpArray::new();
        for (parameter, deprecation) in &deprecated {
            deprecations.insert(
                parameter.as_str(),
                Value::from(deprecation.since().as_str()),
            );
        }
        sorted_parameters.insert("_deprecations", Value::Array(deprecations));
    }

    sorted_parameters
}

/// `getContainerDefinitionData($definition, $omitTags, $container, $id)`.
#[expect(clippy::too_many_lines, reason = "upstream's method, step by step")]
fn get_container_definition_data(
    definition: &Definition,
    omit_tags: bool,
    mut container: Option<&mut ContainerBuilder>,
    id: Option<&str>,
) -> Result<PhpArray> {
    let class = definition.class();
    let mut data = PhpArray::new();
    data.insert("class", Value::from(class.as_deref().unwrap_or_default()));
    data.insert("public", Value::Bool(definition.is_public()));
    data.insert("synthetic", Value::Bool(definition.is_synthetic()));
    data.insert("lazy", Value::Bool(definition.is_lazy()));
    data.insert("shared", Value::Bool(definition.is_shared()));
    data.insert("abstract", Value::Bool(definition.is_abstract()));
    data.insert("autowire", Value::Bool(definition.is_autowired()));
    data.insert("autoconfigure", Value::Bool(definition.is_autoconfigured()));

    if definition.is_deprecated() {
        data.insert("deprecated", Value::Bool(true));
        data.insert(
            "deprecation_message",
            Value::from(deprecation_message(definition, id).as_str()),
        );
    } else {
        data.insert("deprecated", Value::Bool(false));
    }

    let class_description = get_class_description(
        class.as_deref().unwrap_or_default(),
        container
            .as_deref()
            .map(ContainerBuilder::class_registry)
            .as_deref(),
    );
    if !class_description.is_empty() {
        data.insert("description", Value::from(class_description.as_str()));
    }

    let arguments = describe_value(
        &Value::Array(definition.arguments()),
        omit_tags,
        container.as_deref_mut(),
        id,
    )?;
    data.insert("arguments", arguments);

    data.insert(
        "file",
        definition
            .file()
            .map_or(Value::Null, |file| Value::from(file.as_str())),
    );

    match factory_of(definition) {
        Some(Factory::Service(service, method)) => {
            data.insert("factory_service", Value::from(service.as_str()));
            data.insert("factory_method", Value::from(method.as_str()));
        }
        Some(Factory::InlineService(class, method)) => {
            data.insert(
                "factory_service",
                Value::from(
                    format!(
                        "inline factory service ({})",
                        class.as_deref().unwrap_or("class not configured")
                    )
                    .as_str(),
                ),
            );
            data.insert("factory_method", Value::from(method.as_str()));
        }
        Some(Factory::Class(class, method)) => {
            data.insert("factory_class", Value::from(class.as_str()));
            data.insert("factory_method", Value::from(method.as_str()));
        }
        Some(Factory::Function(function)) => {
            data.insert("factory_function", Value::from(function.as_str()));
        }
        None => {}
    }

    let calls = method_calls(definition);
    if !calls.is_empty() {
        let mut list = Vec::new();
        for (method, _) in calls {
            list.push(Value::from(method.as_str()));
        }
        data.insert("calls", Value::Array(PhpArray::list(list)));
    }

    if !omit_tags {
        let tags = match container.as_deref_mut() {
            Some(container) => resolve_priority_service_tags(container, definition, None)?,
            None => definition.tags(),
        };
        let mut list = Vec::new();
        for (tag_name, tag_data) in &sort_tags_by_priority(&tags) {
            let Value::Array(tag_data) = tag_data else {
                continue;
            };
            for parameters in tag_data.values() {
                let mut tag = PhpArray::new();
                tag.insert("name", Value::from(key_string(tag_name).as_str()));
                tag.insert("parameters", parameters.clone());
                list.push(Value::Array(tag));
            }
        }
        data.insert("tags", Value::Array(PhpArray::list(list)));
    }

    let mut usages = Vec::new();
    if let (Some(container), Some(id)) = (container.as_deref_mut(), id) {
        for usage in get_service_edges(container, id) {
            usages.push(Value::from(usage.as_str()));
        }
    }
    data.insert("usages", Value::Array(PhpArray::list(usages)));

    if let (Some(container), Some(id)) = (container, id.filter(|id| !id.is_empty() && *id != "0")) {
        let decoration_stack = get_decoration_stack(container, id);
        if decoration_stack.len() > 1 {
            let mut list = Vec::new();
            for item in decoration_stack {
                let mut entry = PhpArray::new();
                entry.insert("id", Value::from(item.id.as_str()));
                entry.insert(
                    "class",
                    item.class
                        .map_or(Value::Null, |class| Value::from(class.as_str())),
                );
                entry.insert("priority", Value::Int(item.priority));
                list.push(Value::Array(entry));
            }
            data.insert("decoration_stack", Value::Array(PhpArray::list(list)));
        }
    }

    Ok(data)
}

/// `getContainerAliasData($alias)`.
fn get_container_alias_data(alias: &Alias) -> PhpArray {
    let mut data = PhpArray::new();
    data.insert("service", Value::from(alias.id().as_str()));
    data.insert("public", Value::Bool(alias.is_public()));
    data
}

/// `describeValue($value, $omitTags, $container, $id)`.
fn describe_value(
    value: &Value,
    omit_tags: bool,
    mut container: Option<&mut ContainerBuilder>,
    id: Option<&str>,
) -> Result<Value> {
    if let Value::Array(array) = value {
        let mut data = PhpArray::new();
        for (k, v) in array {
            data.insert(
                k.clone(),
                describe_value(v, omit_tags, container.as_deref_mut(), id)?,
            );
        }
        return Ok(Value::Array(data));
    }

    let value = match ServiceClosureArgument::from_value(value) {
        Some(closure) => closure
            .values()
            .values()
            .next()
            .cloned()
            .unwrap_or(Value::Null),
        None => value.clone(),
    };

    if let Some(reference) = Reference::from_value(&value) {
        let mut data = PhpArray::new();
        data.insert("type", Value::from("service"));
        data.insert("id", Value::from(reference.id()));
        return Ok(Value::Array(data));
    }

    if let Some(parameter) = Parameter::from_value(&value) {
        return Ok(Value::Array(php_array![
            "type" => "parameter",
            "id" => parameter.id()
        ]));
    }

    if let Some(text) = expression_text(&value) {
        return Ok(Value::Array(php_array![
            "type" => "expression",
            "text" => text
        ]));
    }

    if let Some(argument) = AbstractArgument::from_value(&value) {
        let mut data = PhpArray::new();
        data.insert("type", Value::from("abstract"));
        data.insert("text", Value::from(argument.text().as_str()));
        return Ok(Value::Array(data));
    }

    if let Some(class_map) = TaggedClassMapArgument::from_value(&value) {
        return Ok(Value::Array(php_array![
            "type" => "tagged_class_map",
            "tag" => class_map.tag(),
            "map" => class_map.values()
        ]));
    }

    if let Some(lazy_proxy) = LazyProxyArgument::from_value(&value) {
        let mut data = php_array![
            "type" => "lazy_proxy",
            "id" => lazy_proxy.service().id()
        ];
        let interfaces = lazy_proxy.interfaces();
        if !interfaces.is_empty() {
            data.insert("interfaces", Value::Array(interfaces));
        }
        return Ok(Value::Array(data));
    }

    if let Some(env_closure) = EnvClosureArgument::from_value(&value) {
        let mut data = PhpArray::new();
        data.insert("type", Value::from("env_closure"));
        data.insert("value", Value::from(env_closure.value()));
        if !env_closure.default_value().is_null() {
            data.insert("default", env_closure.default_value().clone());
        }
        if env_closure.is_stringable() {
            data.insert("stringable", Value::Bool(true));
        }
        return Ok(Value::Array(data));
    }

    if let Some(argument) = Argument::from_value(&value) {
        return describe_value(&Value::Array(argument.values()), omit_tags, container, id);
    }

    if let Some(definition) = Definition::from_value(&value) {
        return Ok(Value::Array(get_container_definition_data(
            &definition,
            omit_tags,
            container,
            id,
        )?));
    }

    Ok(value)
}

/// `getEventDispatcherListenersData($eventDispatcher, $options)`.
fn get_event_dispatcher_listeners_data(
    dispatcher: &dyn EventDispatcherInterface,
    options: &DescribeOptions<'_>,
) -> PhpArray {
    if let Some(event) = options.event {
        return listeners_data(dispatcher, event, &dispatcher.get_listeners(event));
    }

    let mut data = PhpArray::new();
    for (event_listened, event_listeners) in registered_listeners(dispatcher, options) {
        data.insert(
            event_listened.as_str(),
            Value::Array(listeners_data(
                dispatcher,
                &event_listened,
                &event_listeners,
            )),
        );
    }
    data
}

/// The callable data of an event's listeners, each with its `priority`.
fn listeners_data(
    dispatcher: &dyn EventDispatcherInterface,
    event: &str,
    listeners: &[Listener],
) -> PhpArray {
    PhpArray::list(listeners.iter().map(|listener| {
        let mut l = get_callable_data(&CallableDescription::from_listener(listener));
        l.insert("priority", priority_value(dispatcher, event, listener));
        Value::Array(l)
    }))
}

/// `$eventDispatcher->getListenerPriority($event, $listener)`.
fn priority_value(
    dispatcher: &dyn EventDispatcherInterface,
    event: &str,
    listener: &Listener,
) -> Value {
    dispatcher
        .get_listener_priority(event, listener)
        .map_or(Value::Null, Value::Int)
}

/// `getCallableData($callable)`.
fn get_callable_data(callable: &CallableDescription) -> PhpArray {
    let mut data = PhpArray::new();

    match callable {
        CallableDescription::ObjectMethod { class, method } => {
            data.insert("type", Value::from("function"));
            data.insert("name", Value::from(method.as_str()));
            data.insert("class", Value::from(class.as_str()));
        }
        CallableDescription::StaticMethod { class, method } => {
            data.insert("type", Value::from("function"));
            if let Some(method) = method.strip_prefix("parent::") {
                data.insert("name", Value::from(method));
                data.insert("class", Value::from(class.as_str()));
                data.insert("static", Value::Bool(true));
                data.insert("parent", Value::Bool(true));
            } else {
                data.insert("name", Value::from(method.as_str()));
                data.insert("class", Value::from(class.as_str()));
                data.insert("static", Value::Bool(true));
            }
        }
        CallableDescription::String(callable) => {
            data.insert("type", Value::from("function"));
            if let Some((class, name)) = callable.split_once("::") {
                data.insert("name", Value::from(name.split("::").next().unwrap_or(name)));
                data.insert("class", Value::from(class));
                data.insert("static", Value::Bool(true));
            } else {
                data.insert("name", Value::from(callable.as_str()));
            }
        }
        CallableDescription::Closure {
            name,
            called_class,
            has_this,
        } => {
            data.insert("type", Value::from("closure"));
            if let Some(name) = name {
                data.insert("name", Value::from(name.as_str()));
                if let Some(class) = called_class {
                    data.insert("class", Value::from(class.as_str()));
                    if !has_this {
                        data.insert("static", Value::Bool(true));
                    }
                }
            }
        }
        CallableDescription::Invokable(class) => {
            data.insert("type", Value::from("object"));
            data.insert("name", Value::from(class.as_str()));
        }
    }

    data
}
