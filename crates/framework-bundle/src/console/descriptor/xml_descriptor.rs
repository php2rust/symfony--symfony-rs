//! Port of Symfony\Bundle\FrameworkBundle\Console\Descriptor\XmlDescriptor.php:
//! the `xml` format, written as `DOMDocument::saveXML()` writes it with
//! `formatOutput` (symfony-console's `xml_writer`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Console/Descriptor/XmlDescriptor.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::descriptor::xml_writer::{Document, Element};
use symfony_console::exception::{ConsoleError, Result};
use symfony_dependency_injection::argument::{
    AbstractArgument, EnvClosureArgument, IteratorArgument, LazyProxyArgument,
    ServiceClosureArgument, ServiceLocatorArgument, TaggedClassMapArgument,
};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::parameter_bag::ParameterBag;
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::{Alias, Definition};
use symfony_event_dispatcher::{EventDispatcherInterface, Listener};
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;

use super::descriptor::{
    CallableDescription, ContainerEnvVar, DescribeOptions, Descriptor, DescriptorOutput, Factory,
    ParameterDeprecationText, Service, aliases_of, all_deprecated, compile, deprecation_logs,
    deprecation_message, deprecation_of, di_error, factory_of, find_definitions_by_tag,
    format_parameter, format_value, get_class_description, get_decoration_stack,
    get_reverse_aliases, get_service_edges, invalid_argument, is_hidden, key_string, log_count,
    log_field, method_calls, object_class, registered_listeners, resolve_priority_service_tags,
    resolve_service_definition, route_class, sort_parameters, sort_service_ids,
    sort_tagged_services_by_priority, sort_tags_by_priority, string,
};

/// `XmlDescriptor`.
#[derive(Debug, Default)]
pub struct XmlDescriptor;

/// `writeDocument($dom)`.
fn write_document(output: &mut DescriptorOutput<'_, '_>, dom: &Document) -> Result<()> {
    output.write(&dom.save_xml(), false)
}

/// `getRouteCollectionDocument($routes, $options)`.
fn get_route_collection_document(
    routes: &RouteCollection,
    options: &DescribeOptions<'_>,
) -> Result<Document> {
    let mut dom = Document::default();
    let mut collection_xml = Element::new("routes");

    let reverse_aliases = get_reverse_aliases(routes);
    for (name, route) in routes.all() {
        let name = name.to_string_lossy();
        let mut route_xml = get_route_document(route, Some(&name), options)?;
        let aliases = aliases_of(&reverse_aliases, &name);
        if options.show_aliases && !aliases.is_empty() {
            let mut aliases_xml = Element::new("aliases");
            for alias in aliases {
                let mut entry = Element::new("alias");
                entry.append_text(alias);
                aliases_xml.append(entry);
            }
            route_xml.append(aliases_xml);
        }

        collection_xml.append(route_xml);
    }

    dom.append(collection_xml);
    Ok(dom)
}

/// `getRouteDocument($route, $name)`: its `<route>` element.
fn get_route_document(
    route: &Route,
    name: Option<&str>,
    options: &DescribeOptions<'_>,
) -> Result<Element> {
    let mut route_xml = Element::new("route");

    // `if ($name)`
    if let Some(name) = name.filter(|n| !n.is_empty() && *n != "0") {
        route_xml.set_attribute("name", name);
    }

    route_xml.set_attribute("class", route_class(options));

    let compiled = compile(route, options)?;
    let mut path_xml = Element::new("path");
    path_xml.set_attribute("regex", &compiled.regex().to_string_lossy());
    path_xml.append_text(&route.path().to_string_lossy());
    route_xml.append(path_xml);

    if !route.host().is_empty() {
        let mut host_xml = Element::new("host");
        host_xml.set_attribute(
            "regex",
            &compiled
                .host_regex()
                .map_or_default(|r| r.to_string_lossy().into_owned()),
        );
        host_xml.append_text(&route.host().to_string_lossy());
        route_xml.append(host_xml);
    }

    for scheme in route.schemes().values() {
        route_xml.append(Element::with_text("scheme", &string(scheme)));
    }

    for method in route.methods().values() {
        route_xml.append(Element::with_text("method", &string(method)));
    }

    if !route.defaults().is_empty() {
        let mut defaults_xml = Element::new("defaults");
        for (attribute, value) in route.defaults() {
            let mut entry = Element::new("default");
            entry.set_attribute("key", &key_string(attribute));
            entry.append_text(&format_value(value));
            defaults_xml.append(entry);
        }
        route_xml.append(defaults_xml);
    }

    let origin_requirements = route.requirements();
    let has_requirements = origin_requirements.iter().any(|(key, _)| {
        let key = key_string(key);
        key != "_scheme" && key != "_method"
    });
    if has_requirements {
        let mut requirements_xml = Element::new("requirements");
        for (attribute, pattern) in origin_requirements {
            let mut entry = Element::new("requirement");
            entry.set_attribute("key", &key_string(attribute));
            entry.append_text(&string(pattern));
            requirements_xml.append(entry);
        }
        route_xml.append(requirements_xml);
    }

    if !route.options().is_empty() {
        let mut options_xml = Element::new("options");
        for (name, value) in route.options() {
            let mut entry = Element::new("option");
            entry.set_attribute("key", &key_string(name));
            entry.append_text(&format_value(value));
            options_xml.append(entry);
        }
        route_xml.append(options_xml);
    }

    if !route.condition().is_empty() {
        route_xml.append(Element::with_text(
            "condition",
            &route.condition().to_string_lossy(),
        ));
    }

    Ok(route_xml)
}

impl Descriptor for XmlDescriptor {
    fn describe_route_collection(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        routes: &RouteCollection,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let dom = get_route_collection_document(routes, options)?;
        write_document(output, &dom)
    }

    fn describe_route(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        route: &Route,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let mut dom = Document::default();
        dom.append(get_route_document(route, options.name, options)?);
        write_document(output, &dom)
    }

    fn describe_container_parameters(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        parameters: &ParameterBag,
        _options: &DescribeOptions<'_>,
    ) -> Result<()> {
        write_document(output, &get_container_parameters_document(parameters))
    }

    fn describe_container_tags(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        container: &mut ContainerBuilder,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let dom = get_container_tags_document(container, options.show_hidden)?;
        write_document(output, &dom)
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

        let dom = get_container_service_document(service, id, container)?;
        write_document(output, &dom)
    }

    fn describe_container_services(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        container: &mut ContainerBuilder,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let dom = get_container_services_document(
            container,
            options.tag,
            options.show_hidden,
            options.filter,
        )?;
        write_document(output, &dom)
    }

    fn describe_container_definition(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        definition: &Definition,
        options: &DescribeOptions<'_>,
        container: Option<&mut ContainerBuilder>,
    ) -> Result<()> {
        let mut dom = Document::default();
        dom.append(get_container_definition_document(
            definition,
            options.id,
            options.omit_tags,
            container,
        )?);
        write_document(output, &dom)
    }

    fn describe_container_alias(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        alias: &Alias,
        options: &DescribeOptions<'_>,
        container: Option<&mut ContainerBuilder>,
    ) -> Result<()> {
        let mut dom = Document::default();
        dom.append(get_container_alias_document(alias, options.id));
        if let Some(container) = container {
            let id = alias.id();
            let definition = container.get_definition(&id).map_err(|e| di_error(&e))?;
            dom.append(get_container_definition_document(
                &definition,
                Some(&id),
                false,
                Some(container),
            )?);
        }

        write_document(output, &dom)
    }

    #[expect(clippy::similar_names, reason = "upstream's variable names")]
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

        let mut dom = Document::default();
        let mut deprecations_xml = Element::new("deprecations");

        let mut remaining_count = 0;
        for log in &logs {
            let mut deprecation_xml = Element::new("deprecation");
            deprecation_xml.set_attribute("count", &log_field(log, "count"));
            deprecation_xml.append(Element::with_text("message", &log_field(log, "message")));
            deprecation_xml.append(Element::with_text("file", &log_field(log, "file")));
            deprecation_xml.append(Element::with_text("line", &log_field(log, "line")));
            deprecations_xml.append(deprecation_xml);
            remaining_count += log_count(log);
        }

        deprecations_xml.set_attribute("remainingCount", &remaining_count.to_string());
        dom.append(deprecations_xml);

        write_document(output, &dom)
    }

    fn describe_container_env_vars(
        &mut self,
        _output: &mut DescriptorOutput<'_, '_>,
        _envs: &[ContainerEnvVar],
        _options: &DescribeOptions<'_>,
    ) -> Result<()> {
        Err(ConsoleError::Logic(
            "Using the XML format to debug environment variables is not supported.".to_owned(),
        ))
    }

    fn describe_event_dispatcher_listeners(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        dispatcher: &dyn EventDispatcherInterface,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        write_document(
            output,
            &get_event_dispatcher_listeners_document(dispatcher, options),
        )
    }

    fn describe_callable(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        callable: &CallableDescription,
        _options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let mut dom = Document::default();
        dom.append(get_callable_document(callable));
        write_document(output, &dom)
    }

    fn describe_container_parameter(
        &mut self,
        output: &mut DescriptorOutput<'_, '_>,
        parameter: &Value,
        deprecation: Option<&ParameterDeprecationText>,
        options: &DescribeOptions<'_>,
    ) -> Result<()> {
        let mut dom = Document::default();
        let mut parameter_xml = Element::new("parameter");

        if let Some(key) = options.parameter {
            parameter_xml.set_attribute("key", key);

            if let Some(deprecation) = deprecation {
                parameter_xml.set_attribute("deprecated", &deprecation.since());
            }
        }

        parameter_xml.append_text(&format_parameter(parameter));
        dom.append(parameter_xml);

        write_document(output, &dom)
    }
}

/// `getContainerParametersDocument($parameters)`.
#[expect(clippy::similar_names, reason = "upstream's variable names")]
fn get_container_parameters_document(parameters: &ParameterBag) -> Document {
    let mut dom = Document::default();
    let mut parameters_xml = Element::new("parameters");

    let deprecated_parameters = all_deprecated(parameters);

    for (key, value) in sort_parameters(parameters) {
        let key = key_string(&key);
        let mut parameter_xml = Element::new("parameter");
        parameter_xml.set_attribute("key", &key);
        parameter_xml.append_text(&format_parameter(&value));

        if let Some(deprecation) = deprecation_of(&deprecated_parameters, &key) {
            parameter_xml.set_attribute("deprecated", &deprecation.since());
        }
        parameters_xml.append(parameter_xml);
    }

    dom.append(parameters_xml);
    dom
}

/// `getContainerTagsDocument($container, $showHidden)`.
fn get_container_tags_document(
    container: &mut ContainerBuilder,
    show_hidden: bool,
) -> Result<Document> {
    let mut dom = Document::default();
    let mut container_xml = Element::new("container");

    for (tag, definitions) in find_definitions_by_tag(container, show_hidden)? {
        let mut tag_xml = Element::new("tag");
        tag_xml.set_attribute("name", &tag);

        for (service_id, definition) in definitions {
            if let Service::Definition(definition) = definition {
                tag_xml.append(get_container_definition_document(
                    &definition,
                    Some(&service_id),
                    true,
                    Some(container),
                )?);
            }
        }
        container_xml.append(tag_xml);
    }

    dom.append(container_xml);
    Ok(dom)
}

/// `getContainerServiceDocument($service, $id, $container)`.
fn get_container_service_document(
    service: &Service,
    id: &str,
    container: Option<&mut ContainerBuilder>,
) -> Result<Document> {
    let mut dom = Document::default();

    match service {
        Service::Alias(alias) => {
            dom.append(get_container_alias_document(alias, Some(id)));
            if let Some(container) = container {
                let alias_id = alias.id();
                let definition = container
                    .get_definition(&alias_id)
                    .map_err(|e| di_error(&e))?;
                dom.append(get_container_definition_document(
                    &definition,
                    Some(&alias_id),
                    false,
                    Some(container),
                )?);
            }
        }
        Service::Definition(definition) => {
            dom.append(get_container_definition_document(
                definition,
                Some(id),
                false,
                container,
            )?);
        }
        Service::Object(object) => {
            let mut service_xml = Element::new("service");
            service_xml.set_attribute("id", id);
            service_xml.set_attribute("class", &object_class(object));
            dom.append(service_xml);
        }
    }

    Ok(dom)
}

/// `getContainerServicesDocument($container, $tag, $showHidden, $filter)`.
fn get_container_services_document(
    container: &mut ContainerBuilder,
    tag: Option<&str>,
    show_hidden: bool,
    filter: Option<&dyn Fn(&str) -> bool>,
) -> Result<Document> {
    let mut dom = Document::default();
    let mut container_xml = Element::new("container");

    let mut service_ids = match tag.filter(|tag| !tag.is_empty() && *tag != "0") {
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
    if let Some(filter) = filter {
        service_ids.retain(|id| filter(id));
    }

    for service_id in service_ids {
        let service = resolve_service_definition(container, &service_id)?;

        if show_hidden ^ is_hidden(&service_id) {
            continue;
        }

        if let Service::Definition(definition) = &service
            && definition.has_tag("container.excluded")
        {
            continue;
        }

        let with_container = matches!(service, Service::Definition(_));
        let service_xml = get_container_service_document(
            &service,
            &service_id,
            if with_container {
                Some(&mut *container)
            } else {
                None
            },
        )?;
        if let Some(first) = service_xml.children.into_iter().next() {
            container_xml.append(first);
        }
    }

    dom.append(container_xml);
    Ok(dom)
}

/// `getContainerDefinitionDocument($definition, $id, $omitTags,
/// $container)`: its `<definition>` element.
#[expect(
    clippy::too_many_lines,
    clippy::similar_names,
    reason = "upstream's method, with its variable names"
)]
fn get_container_definition_document(
    definition: &Definition,
    id: Option<&str>,
    omit_tags: bool,
    mut container: Option<&mut ContainerBuilder>,
) -> Result<Element> {
    let mut service_xml = Element::new("definition");

    if let Some(id) = id.filter(|id| !id.is_empty() && *id != "0") {
        service_xml.set_attribute("id", id);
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
        let mut description_xml = Element::new("description");
        description_xml.append_cdata(&class_description);
        service_xml.append(description_xml);
    }

    service_xml.set_attribute("class", class.as_deref().unwrap_or_default());

    if let Some(factory) = factory_of(definition) {
        let mut factory_xml = Element::new("factory");
        match factory {
            Factory::Service(service, method) => {
                factory_xml.set_attribute("service", &service);
                factory_xml.set_attribute("method", &method);
            }
            Factory::InlineService(class, method) => {
                factory_xml.set_attribute(
                    "service",
                    &format!(
                        "inline factory service ({})",
                        class.as_deref().unwrap_or("not configured")
                    ),
                );
                factory_xml.set_attribute("method", &method);
            }
            Factory::Class(class, method) => {
                factory_xml.set_attribute("class", &class);
                factory_xml.set_attribute("method", &method);
            }
            Factory::Function(function) => factory_xml.set_attribute("function", &function),
        }
        service_xml.append(factory_xml);
    }

    let bool_text = |b: bool| if b { "true" } else { "false" };
    service_xml.set_attribute("public", bool_text(definition.is_public()));
    service_xml.set_attribute("synthetic", bool_text(definition.is_synthetic()));
    service_xml.set_attribute("lazy", bool_text(definition.is_lazy()));
    service_xml.set_attribute("shared", bool_text(definition.is_shared()));
    service_xml.set_attribute("abstract", bool_text(definition.is_abstract()));
    service_xml.set_attribute("autowired", bool_text(definition.is_autowired()));
    service_xml.set_attribute("autoconfigured", bool_text(definition.is_autoconfigured()));
    if definition.is_deprecated() {
        service_xml.set_attribute("deprecated", "true");
        service_xml.set_attribute("deprecation_message", &deprecation_message(definition, id));
    } else {
        service_xml.set_attribute("deprecated", "false");
    }
    service_xml.set_attribute("file", &definition.file().unwrap_or_default());

    let calls = method_calls(definition);
    if !calls.is_empty() {
        let mut calls_xml = Element::new("calls");
        for (method, returns_clone) in calls {
            let mut call_xml = Element::new("call");
            call_xml.set_attribute("method", &method);
            if returns_clone {
                call_xml.set_attribute("returns-clone", "true");
            }
            calls_xml.append(call_xml);
        }
        service_xml.append(calls_xml);
    }

    for node in get_argument_nodes(&definition.arguments(), container.as_deref_mut())? {
        service_xml.append(node);
    }

    if !omit_tags {
        let tags = match container.as_deref_mut() {
            Some(container) => resolve_priority_service_tags(container, definition, None)?,
            None => definition.tags(),
        };
        let tags = sort_tags_by_priority(&tags);
        if !tags.is_empty() {
            let mut tags_xml = Element::new("tags");
            for (tag_name, tag_data) in &tags {
                let Value::Array(tag_data) = tag_data else {
                    continue;
                };
                for parameters in tag_data.values() {
                    let mut tag_xml = Element::new("tag");
                    tag_xml.set_attribute("name", &key_string(tag_name));
                    if let Value::Array(parameters) = parameters {
                        for (name, value) in parameters {
                            let mut parameter_xml = Element::new("parameter");
                            parameter_xml.set_attribute("name", &key_string(name));
                            parameter_xml.append_text(&format_parameter(value));
                            tag_xml.append(parameter_xml);
                        }
                    }
                    tags_xml.append(tag_xml);
                }
            }
            service_xml.append(tags_xml);
        }
    }

    if let (Some(container), Some(id)) = (container, id) {
        let edges = get_service_edges(container, id);
        if !edges.is_empty() {
            let mut usages_xml = Element::new("usages");
            for edge in edges {
                usages_xml.append(Element::with_text("usage", &edge));
            }
            service_xml.append(usages_xml);
        }

        let stack = get_decoration_stack(container, id);
        if stack.len() > 1 {
            let mut stack_xml = Element::new("decoration-stack");
            for item in stack {
                let mut item_xml = Element::new("service");
                item_xml.set_attribute("id", &item.id);
                item_xml.set_attribute("class", &item.class.unwrap_or_default());
                item_xml.set_attribute("priority", &item.priority.to_string());
                stack_xml.append(item_xml);
            }
            service_xml.append(stack_xml);
        }
    }

    Ok(service_xml)
}

/// `getArgumentNodes($arguments, $dom, $container)`.
fn get_argument_nodes(
    arguments: &PhpArray,
    mut container: Option<&mut ContainerBuilder>,
) -> Result<Vec<Element>> {
    let mut nodes = Vec::new();

    for (argument_key, argument) in arguments {
        let mut argument_xml = Element::new("argument");

        if let Key::Str(key) = argument_key {
            argument_xml.set_attribute("key", &key.to_string_lossy());
        }

        let argument = match ServiceClosureArgument::from_value(argument) {
            Some(closure) => closure
                .values()
                .values()
                .next()
                .cloned()
                .unwrap_or(Value::Null),
            None => argument.clone(),
        };

        let iterator = IteratorArgument::from_value(&argument);
        let locator = ServiceLocatorArgument::from_value(&argument);
        if let Some(reference) = Reference::from_value(&argument) {
            argument_xml.set_attribute("type", "service");
            argument_xml.set_attribute("id", reference.id());
        } else if iterator.is_some() || locator.is_some() {
            argument_xml.set_attribute(
                "type",
                if iterator.is_some() {
                    "iterator"
                } else {
                    "service_locator"
                },
            );

            let values = match (&iterator, &locator) {
                (Some(iterator), _) => iterator.values(),
                (None, Some(locator)) => locator.values(),
                (None, None) => PhpArray::new(),
            };
            for child_argument_xml in get_argument_nodes(&values, container.as_deref_mut())? {
                argument_xml.append(child_argument_xml);
            }
        } else if let Some(class_map) = TaggedClassMapArgument::from_value(&argument) {
            argument_xml.set_attribute("type", "tagged_class_map");
            argument_xml.set_attribute("tag", &class_map.tag());

            for child_argument_xml in
                get_argument_nodes(&class_map.values(), container.as_deref_mut())?
            {
                argument_xml.append(child_argument_xml);
            }
        } else if let Some(lazy_proxy) = LazyProxyArgument::from_value(&argument) {
            argument_xml.set_attribute("type", "lazy_proxy");
            argument_xml.set_attribute("id", lazy_proxy.service().id());

            for interface in lazy_proxy.interfaces().values() {
                let mut interface_xml = Element::new("interface");
                interface_xml.append_text(&string(interface));
                argument_xml.append(interface_xml);
            }
        } else if let Some(env_closure) = EnvClosureArgument::from_value(&argument) {
            argument_xml.set_attribute("type", "env_closure");
            if env_closure.is_stringable() {
                argument_xml.set_attribute("stringable", "true");
            }
            if !env_closure.default_value().is_null() {
                argument_xml
                    .set_attribute("default", &format_parameter(env_closure.default_value()));
            }
            argument_xml.append_text(env_closure.value());
        } else if let Some(definition) = Definition::from_value(&argument) {
            argument_xml.append(get_container_definition_document(
                &definition,
                None,
                false,
                container.as_deref_mut(),
            )?);
        } else if let Some(abstract_argument) = AbstractArgument::from_value(&argument) {
            argument_xml.set_attribute("type", "abstract");
            argument_xml.append_text(&abstract_argument.text());
        } else if let Value::Array(array) = &argument {
            argument_xml.set_attribute("type", "collection");

            for child_argument_xml in get_argument_nodes(array, container.as_deref_mut())? {
                argument_xml.append(child_argument_xml);
            }
        } else if matches!(&argument, Value::Object(object) if object.instance_of("UnitEnum")) {
            argument_xml.set_attribute("type", "constant");
            argument_xml.append_text(&format_value(&argument));
        } else {
            argument_xml.append_text(&format_parameter(&argument));
        }

        nodes.push(argument_xml);
    }

    Ok(nodes)
}

/// `getContainerAliasDocument($alias, $id)`: its `<alias>` element.
fn get_container_alias_document(alias: &Alias, id: Option<&str>) -> Element {
    let mut alias_xml = Element::new("alias");

    if let Some(id) = id.filter(|id| !id.is_empty() && *id != "0") {
        alias_xml.set_attribute("id", id);
    }

    alias_xml.set_attribute("service", &alias.id());
    alias_xml.set_attribute("public", if alias.is_public() { "true" } else { "false" });

    alias_xml
}

/// `getEventDispatcherListenersDocument($eventDispatcher, $options)`.
fn get_event_dispatcher_listeners_document(
    dispatcher: &dyn EventDispatcherInterface,
    options: &DescribeOptions<'_>,
) -> Document {
    let mut dom = Document::default();
    let mut event_dispatcher_xml = Element::new("event-dispatcher");

    if let Some(event) = options.event {
        let registered_listeners = dispatcher.get_listeners(event);
        append_event_listener_document(
            dispatcher,
            event,
            &mut event_dispatcher_xml,
            &registered_listeners,
        );
    } else {
        for (event_listened, event_listeners) in registered_listeners(dispatcher, options) {
            let mut event_xml = Element::new("event");
            event_xml.set_attribute("name", &event_listened);

            append_event_listener_document(
                dispatcher,
                &event_listened,
                &mut event_xml,
                &event_listeners,
            );
            event_dispatcher_xml.append(event_xml);
        }
    }

    dom.append(event_dispatcher_xml);
    dom
}

/// `appendEventListenerDocument($eventDispatcher, $event, $element, $eventListeners)`.
fn append_event_listener_document(
    dispatcher: &dyn EventDispatcherInterface,
    event: &str,
    element: &mut Element,
    event_listeners: &[Listener],
) {
    for listener in event_listeners {
        let mut callable_xml = get_callable_document(&CallableDescription::from_listener(listener));
        let priority = dispatcher
            .get_listener_priority(event, listener)
            .map_or_else(String::new, |priority| priority.to_string());
        callable_xml.set_attribute("priority", &priority);

        element.append(callable_xml);
    }
}

/// `getCallableDocument($callable)`: its `callable` element.
fn get_callable_document(callable: &CallableDescription) -> Element {
    let mut callable_xml = Element::new("callable");

    match callable {
        CallableDescription::ObjectMethod { class, method } => {
            callable_xml.set_attribute("type", "function");
            callable_xml.set_attribute("name", method);
            callable_xml.set_attribute("class", class);
        }
        CallableDescription::StaticMethod { class, method } => {
            callable_xml.set_attribute("type", "function");
            if let Some(method) = method.strip_prefix("parent::") {
                callable_xml.set_attribute("name", method);
                callable_xml.set_attribute("class", class);
                callable_xml.set_attribute("static", "true");
                callable_xml.set_attribute("parent", "true");
            } else {
                callable_xml.set_attribute("name", method);
                callable_xml.set_attribute("class", class);
                callable_xml.set_attribute("static", "true");
            }
        }
        CallableDescription::String(callable) => {
            callable_xml.set_attribute("type", "function");
            if let Some((class, name)) = callable.split_once("::") {
                callable_xml.set_attribute("name", name.split("::").next().unwrap_or(name));
                callable_xml.set_attribute("class", class);
                callable_xml.set_attribute("static", "true");
            } else {
                callable_xml.set_attribute("name", callable);
            }
        }
        CallableDescription::Closure {
            name,
            called_class,
            has_this,
        } => {
            callable_xml.set_attribute("type", "closure");
            if let Some(name) = name {
                callable_xml.set_attribute("name", name);
                if let Some(class) = called_class {
                    callable_xml.set_attribute("class", class);
                    if !has_this {
                        callable_xml.set_attribute("static", "true");
                    }
                }
            }
        }
        CallableDescription::Invokable(class) => {
            callable_xml.set_attribute("type", "object");
            callable_xml.set_attribute("name", class);
        }
    }

    callable_xml
}
