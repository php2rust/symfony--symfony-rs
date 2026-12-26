//! Port of Symfony\Component\Messenger\DependencyInjection\MessengerPass:
//! registers the middleware of each bus, the handlers (as
//! `HandlerDescriptor` definitions in a `HandlersLocator` per bus), the
//! receivers, the failure transports of the `messenger:failed:*`
//! commands, the signing serializers, the serialized type names of the
//! messages and the arguments of `debug:messenger`.
//!
//! The handlers' classes are reflected through the container's class
//! registry (`ClassMetadata`): `class_exists()` of a message class is
//! "the registry knows it".
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger DependencyInjection/MessengerPass.php

use std::collections::HashSet;

use php_value::array::Key;
use php_value::{PhpArray, PhpString, Value};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::before_after_sorter::{
    Constraint, Names, constraint_of,
};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, ServiceLocatorTagPass, find_and_sort_tagged_services,
};
use symfony_dependency_injection::exception::Error;
use symfony_dependency_injection::id_map::IdMap;
use symfony_dependency_injection::{
    ContainerBuilder, Definition, InvalidBehavior, Reference, Result,
};

use self::routing::Transports;

mod ordering;
mod routing;

/// `HandlerDescriptor::class`.
const HANDLER_DESCRIPTOR: &str = "Symfony\\Component\\Messenger\\Handler\\HandlerDescriptor";
/// `HandlersLocator::class`.
const HANDLERS_LOCATOR: &str = "Symfony\\Component\\Messenger\\Handler\\HandlersLocator";
/// `TraceableMessageBus::class`.
const TRACEABLE_MESSAGE_BUS: &str = "Symfony\\Component\\Messenger\\TraceableMessageBus";
/// `ReceiverInterface::class`.
const RECEIVER_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Transport\\Receiver\\ReceiverInterface";

/// The types `ReflectionNamedType::isBuiltin()` is true for.
const BUILTIN: [&str; 14] = [
    "int", "float", "string", "bool", "false", "true", "null", "array", "object", "callable",
    "iterable", "mixed", "void", "never",
];

/// One handler of a message: the service (or method wrapper) id and its
/// options.
#[derive(Debug, Clone)]
struct Handler {
    definition_id: String,
    options: PhpArray,
    /// The priority that the tag declares.
    priority: Option<i64>,
    constraint: Constraint,
}

/// `$handlersByBusAndMessage[$bus][$message][$priority][]`, in insertion
/// order.
type ByPriority = Vec<(Value, Vec<Handler>)>;
type ByMessage = Vec<(PhpString, ByPriority)>;
type ByBus = Vec<(String, ByMessage)>;

/// `MessengerPass`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MessengerPass;

impl MessengerPass {
    /// `MessengerPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\DependencyInjection\\MessengerPass";

    /// `new MessengerPass()`.
    pub fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for MessengerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let bus_ids: Vec<String> = container
            .find_tagged_service_ids("messenger.bus", false)?
            .iter()
            .map(|(id, _)| id.to_string())
            .collect();
        let tagged_middleware = ordering::find_tagged_middleware(container, &bus_ids)?;

        for bus_id in &bus_ids {
            let parameter = format!("{bus_id}.middleware");
            if container.has_parameter(&parameter) {
                let mut middleware = container.get_parameter(&parameter)?;

                let tagged = tagged_middleware.get(bus_id);
                let for_all_buses = tagged_middleware.get("*");
                if tagged.is_some() || for_all_buses.is_some() {
                    middleware = ordering::add_tagged_middleware(
                        container,
                        bus_id,
                        &middleware,
                        tagged,
                        for_all_buses,
                    )?;
                }

                register_bus_middleware(container, bus_id, &middleware)?;
                container.get_parameter_bag_mut().remove(&parameter)?;
            }

            if container.has_definition("data_collector.messenger") {
                register_bus_to_collector(container, bus_id)?;
            }
        }

        if container.has_definition("messenger.receiver_locator") {
            register_receivers(container, &bus_ids)?;
        }

        let routing = register_handlers(container, &bus_ids)?;
        register_type_mapping(container)?;
        routing::register_debug_command_routing(
            container,
            routing.configured,
            &routing.handler_transports,
        )?;
        routing::register_debug_command_middleware(container, &bus_ids)
    }
}

fn runtime(message: impl Into<String>) -> Error {
    Error::runtime(message)
}

fn string(value: &Value) -> String {
    php_value::ops::to_string(value)
        .map_or_else(|_| String::new(), |s| s.to_string_lossy().into_owned())
}

fn get(array: &PhpArray, key: &str) -> Option<Value> {
    array.get(&Key::from(key)).cloned()
}

/// `isset($array[$key])`.
fn isset(array: &PhpArray, key: &str) -> bool {
    get(array, key).is_some_and(|v| !v.is_null())
}

/// `array_filter($array)`.
fn array_filter(array: &PhpArray) -> PhpArray {
    let mut filtered = PhpArray::new();
    for (k, v) in array.iter() {
        if v.is_truthy() {
            filtered.insert(k.clone(), v.clone());
        }
    }
    filtered
}

/// `$a += $b`.
fn array_union(a: &mut PhpArray, b: &PhpArray) {
    for (k, v) in b.iter() {
        if !a.contains_key(k) {
            a.insert(k.clone(), v.clone());
        }
    }
}

fn key_value(key: &Key) -> Value {
    match key {
        Key::Int(i) => Value::Int(*i),
        Key::Str(s) => Value::String(s.clone()),
    }
}

fn key_of(value: &Value) -> Key {
    Key::from_value(value).unwrap_or_else(|| Key::from(""))
}

fn list_of_strings(values: &[String]) -> Value {
    Value::Array(PhpArray::list(
        values.iter().map(|v| Value::from(v.as_str())),
    ))
}

/// `implode('", "', $busIds)`.
fn known(bus_ids: &[String]) -> String {
    bus_ids.join("\", \"")
}

/// What `registerHandlers()` collects from the tagged services.
#[derive(Default)]
struct Collector {
    /// The method wrappers and descriptors, by id.
    definitions: Vec<(String, Definition)>,
    by_bus: ByBus,
    /// `$handlerToOriginalServiceIdMapping`.
    original_ids: Vec<(String, String)>,
    /// `$signedMessageTypes`, in order.
    signed: Vec<PhpString>,
    /// `$handlerTransports`: the transports that handlers declare for a
    /// message.
    handler_transports: IdMap<Vec<String>>,
    transports: Transports,
}

/// What the handlers say about the routing of the messages.
struct HandlerRouting {
    /// The configured senders map, when handlers added to it.
    configured: Option<Value>,
    handler_transports: IdMap<Vec<String>>,
}

/// One tag of a handler service, with its class.
struct HandlerTag<'a> {
    service_id: &'a str,
    tag: &'a PhpArray,
    class: &'a ClassMetadata,
}

impl HandlerTag<'_> {
    /// Where the message class comes from, for the error messages.
    fn message_location(&self, method: &str) -> String {
        if isset(self.tag, "handles") {
            "declared in your tag attribute \"handles\"".to_owned()
        } else {
            format!(
                "used as argument type in method \"{}::{method}()\"",
                self.class.name
            )
        }
    }
}

impl Collector {
    fn original(&self, definition_id: &str) -> String {
        self.original_ids
            .iter()
            .find(|(id, _)| id == definition_id)
            .map_or_else(String::new, |(_, service)| service.clone())
    }

    /// The handlers of one `messenger.message_handler` tag.
    fn add_tag(
        &mut self,
        container: &mut ContainerBuilder,
        bus_ids: &[String],
        service_id: &str,
        tag: &PhpArray,
    ) -> Result<()> {
        if let Some(bus) = get(tag, "bus").filter(|b| !b.is_null())
            && !bus_ids
                .iter()
                .any(|id| matches!(&bus, Value::String(s) if s.as_bytes() == id.as_bytes()))
        {
            return Err(runtime(format!(
                "Invalid handler service \"{service_id}\": bus \"{}\" specified on the tag \"messenger.message_handler\" does not exist (known ones are: \"{}\").",
                string(&bus),
                known(bus_ids)
            )));
        }

        let class_name = get_service_class(container, service_id)?;
        let Some(class) = container.get_reflection_class(class_name.as_deref(), true)? else {
            return Err(runtime(format!(
                "Invalid service \"{service_id}\": class \"{}\" does not exist.",
                class_name.unwrap_or_default()
            )));
        };

        let handles: Vec<(Key, Value)> = if isset(tag, "handles") {
            let handles = get(tag, "handles").unwrap_or(Value::Null);
            if isset(tag, "method") {
                vec![(key_of(&handles), get(tag, "method").unwrap_or(Value::Null))]
            } else {
                vec![(Key::Int(0), handles)]
            }
        } else {
            let method = option_string(tag, "method").unwrap_or_else(|| "__invoke".to_owned());
            guess_handled_classes(container, &class, service_id, &method)?
        };

        let handler_buses: Vec<String> = match get(tag, "bus").filter(|b| !b.is_null()) {
            Some(Value::Array(buses)) => buses.values().map(string).collect(),
            Some(bus) => vec![string(&bus)],
            None => bus_ids.to_vec(),
        };

        let handler_tag = HandlerTag {
            service_id,
            tag,
            class: &class,
        };
        let mut message = None;
        for (key, options) in handles {
            message = Some(self.add_handled(
                container,
                bus_ids,
                &handler_tag,
                &handler_buses,
                &key,
                options,
            )?);
        }

        if message.is_none() {
            return Err(runtime(format!(
                "Invalid handler service \"{service_id}\": the list of messages to handle is empty."
            )));
        }
        Ok(())
    }

    /// One `$message => $options` entry of the handled messages; gives
    /// the message.
    fn add_handled(
        &mut self,
        container: &ContainerBuilder,
        bus_ids: &[String],
        handler: &HandlerTag<'_>,
        handler_buses: &[String],
        key: &Key,
        options: Value,
    ) -> Result<Value> {
        let service_id = handler.service_id;
        let (message, options) = match key {
            Key::Int(position) => {
                let Value::String(_) = options else {
                    return Err(runtime(format!(
                        "The handler configuration needs to return an array of messages or an associated array of message and configuration. Found value of type \"{}\" at position \"{position}\" for service \"{service_id}\".",
                        options.debug_type()
                    )));
                };
                (options, Value::Array(PhpArray::new()))
            }
            Key::Str(s) => (Value::String(s.clone()), options),
        };
        let message_name = string(&message);

        let mut options = match options {
            Value::String(method) => {
                let mut array = PhpArray::new();
                array.insert(Key::from("method"), Value::String(method));
                array
            }
            Value::Array(array) => array,
            _ => PhpArray::new(),
        };
        array_union(&mut options, &array_filter(handler.tag));
        for name in ["handles", "before", "after"] {
            options.remove(&Key::from(name));
        }
        self.handler_transport(container, service_id, &message_name, &mut options)?;
        let priority = get(&options, "priority")
            .filter(|p| !p.is_null())
            .unwrap_or(Value::Int(0));
        let method = option_string(&options, "method").unwrap_or_else(|| "__invoke".to_owned());
        let from_transport = option_string(&options, "from_transport").unwrap_or_default();
        let sign = get(&options, "sign").is_some_and(|s| s.is_truthy());

        let buses = if let Some(bus) = get(&options, "bus").filter(|b| !b.is_null()) {
            if !bus_ids
                .iter()
                .any(|id| php_value::compare::loose_equals(&bus, &Value::from(id.as_str())))
            {
                return Err(runtime(format!(
                    "Invalid configuration {} for message \"{message_name}\": bus \"{}\" does not exist.",
                    handler.message_location(&method),
                    string(&bus)
                )));
            }
            vec![string(&bus)]
        } else {
            handler_buses.to_vec()
        };

        if message_name != "*" && !class_or_interface_exists(container, &message_name) {
            return Err(runtime(format!(
                "Invalid handler service \"{service_id}\": class or interface \"{message_name}\" {} not found.",
                handler.message_location(&method)
            )));
        }

        if container
            .class_registry()
            .find_method(handler.class, &method)
            .is_none()
        {
            return Err(runtime(format!(
                "Invalid handler service \"{service_id}\": method \"{}::{method}()\" does not exist.",
                handler.class.name
            )));
        }

        let definition_id = if method != "__invoke" || !from_transport.is_empty() {
            let key = format!(
                "{message_name}:{}:{service_id}:{method}:{from_transport}",
                string(&priority)
            );
            self.method_wrapper(service_id, &method, &key)
        } else {
            service_id.to_owned()
        };

        set_entry(
            &mut self.original_ids,
            &definition_id,
            service_id.to_owned(),
        );

        let message_key = match key_of(&message) {
            Key::Str(s) => s,
            Key::Int(i) => PhpString::from(i.to_string()),
        };
        let priority_key = key_value(&key_of(&priority));
        for bus in &buses {
            let by_message = entry(&mut self.by_bus, bus.clone());
            let by_priority = entry(by_message, message_key.clone());
            entry(by_priority, priority_key.clone()).push(Handler {
                definition_id: definition_id.clone(),
                options: options.clone(),
                priority: option_string(handler.tag, "priority")
                    .map(|priority| php_value::ops::to_int(&Value::from(priority))),
                constraint: constraint_of(handler.tag, Names::default()),
            });
        }

        if sign && message_name != "*" && !self.signed.contains(&message_key) {
            self.signed.push(message_key);
        }
        Ok(message)
    }

    /// The `transport` option of a handler, which becomes its
    /// `from_transport`.
    fn handler_transport(
        &mut self,
        container: &ContainerBuilder,
        service_id: &str,
        message: &str,
        options: &mut PhpArray,
    ) -> Result<()> {
        let Some(transport) = option_string(options, "transport") else {
            return Ok(());
        };
        if let Some(from_transport) = option_string(options, "from_transport")
            && transport != from_transport
        {
            return Err(runtime(format!(
                "Invalid handler service \"{service_id}\": the \"transport\" and \"from_transport\" options of the \"messenger.message_handler\" tag must have the same value, \"{transport}\" and \"{from_transport}\" given."
            )));
        }

        if message == "*" {
            return Err(runtime(format!(
                "Invalid handler service \"{service_id}\": the \"transport\" option cannot be used with \"*\" as message type."
            )));
        }

        if let Some(receivers) = &self.transports.receivers
            && !receivers.contains_key(&transport)
        {
            return Err(runtime(format!(
                "Invalid handler service \"{service_id}\": the \"transport\" option refers to \"{transport}\", which is not a configured transport (known ones are: \"{}\").",
                receivers.keys().collect::<Vec<_>>().join("\", \"")
            )));
        }

        if !container.has_definition("messenger.senders_locator") {
            return Err(runtime(format!(
                "Invalid handler service \"{service_id}\": the \"transport\" option needs the \"messenger.senders_locator\" service, which is not defined."
            )));
        }

        if get(options, "sign").is_some_and(|sign| sign.is_truthy())
            && self.transports.receivers.is_some()
            && self.transports.trusted.get(&transport) != Some(&true)
        {
            return Err(runtime(format!(
                "Invalid handler service \"{service_id}\": it requires a signature, so the \"{transport}\" transport that its \"transport\" option refers to must sign every message; set the \"sign\" option of that transport to true."
            )));
        }

        options.remove(&Key::from("transport"));
        options.insert(Key::from("from_transport"), Value::from(transport.as_str()));
        self.handler_transports
            .get_or_insert_with(message, Vec::new)
            .push(transport);
        Ok(())
    }

    /// `Closure::fromCallable([$service, $method])`, under an id made from
    /// `key`.
    fn method_wrapper(&mut self, service_id: &str, method: &str, key: &str) -> String {
        let wrapper = Definition::new(Some("Closure"), PhpArray::new());
        wrapper
            .add_argument(Value::Array(PhpArray::list([
                Value::from(Reference::new(service_id)),
                Value::from(method),
            ])))
            .set_factory("Closure::fromCallable");
        let hash = ContainerBuilder::hash(&Value::from(key));
        let id = format!(".messenger.method_on_object_wrapper.{hash}");
        set_entry(&mut self.definitions, &id, wrapper);
        id
    }

    /// Merges the priorities (highest first) and aliases the services
    /// that share a name.
    fn merge(&mut self, container: &ContainerBuilder) -> Result<Merged> {
        let mut merged: Merged = Vec::new();
        for (bus, by_message) in std::mem::take(&mut self.by_bus) {
            let mut messages = Vec::new();
            for (message, mut by_priority) in by_message {
                by_priority.sort_by(|(a, _), (b, _)| php_value::ops::compare(b, a));
                let handlers: Vec<Handler> = by_priority.into_iter().flat_map(|(_, h)| h).collect();
                let handlers = ordering::sort_handlers_by_constraints(
                    container,
                    &bus,
                    &message.to_string_lossy(),
                    handlers,
                    |definition_id| self.original(definition_id),
                )?;
                messages.push((message, handlers));
            }
            self.alias(container, &mut messages)?;
            merged.push((bus, messages));
        }
        Ok(merged)
    }

    /// Several services sharing a name cannot be told apart at runtime:
    /// names them after their service id. A message also gets the handlers
    /// of its parents, interfaces and wildcards, deduplicated by name.
    fn alias(
        &self,
        container: &ContainerBuilder,
        messages: &mut [(PhpString, Vec<Handler>)],
    ) -> Result<()> {
        // $messagesByName[$name][$serviceId][] = $message
        let mut by_name: Vec<(String, MessagesByService)> = Vec::new();
        let mut handler_names = Vec::new();
        for (message, handlers) in &*messages {
            for handler in handlers {
                let service_id = self.original(&handler.definition_id);
                let method = option_string(&handler.options, "method")
                    .unwrap_or_else(|| "__invoke".to_owned());
                let name = format!(
                    "{}::{method}",
                    get_service_class(container, &service_id)?.unwrap_or_default()
                );
                entry(entry(&mut by_name, name.clone()), service_id.clone())
                    .push(message.to_string_lossy().into_owned());
                handler_names.push((name, service_id));
            }
        }

        let registry = container.class_registry();
        let mut aliased: HashSet<(&str, &str)> = HashSet::new();
        for (name, by_service) in &by_name {
            for (service_id, handled) in by_service {
                if by_service.iter().any(|(other_id, others)| {
                    service_id != other_id
                        && can_handle_the_same_message(&registry, handled, others)
                }) {
                    aliased.insert((name, service_id));
                }
            }
        }

        let handlers = messages.iter_mut().flat_map(|(_, handlers)| handlers);
        for (handler, (name, service_id)) in handlers.zip(&handler_names) {
            if aliased.contains(&(name.as_str(), service_id.as_str()))
                && !isset(&handler.options, "alias")
            {
                handler
                    .options
                    .insert(Key::from("alias"), Value::from(service_id.as_str()));
            }
        }
        Ok(())
    }

    /// The `HandlerDescriptor` definitions; gives the locator mapping of
    /// each bus.
    fn descriptors(&mut self, merged: &Merged) -> Vec<(String, PhpArray)> {
        let mut locator_mapping = Vec::new();
        for (bus, messages) in merged {
            let mut mapping = PhpArray::new();
            for (message, handlers) in messages {
                let mut descriptors = Vec::new();
                for handler in handlers {
                    let hash = ContainerBuilder::hash(&Value::from(format!(
                        "{bus}:{}:{}",
                        message.to_string_lossy(),
                        handler.definition_id
                    )));
                    let id = format!(".messenger.handler_descriptor.{hash}");
                    let descriptor = Definition::new(
                        Some(HANDLER_DESCRIPTOR),
                        PhpArray::list([
                            Value::from(Reference::new(handler.definition_id.as_str())),
                            Value::Array(handler.options.clone()),
                        ]),
                    );
                    set_entry(&mut self.definitions, &id, descriptor);
                    descriptors.push(Value::from(Reference::new(id.as_str())));
                }
                mapping.insert(
                    key_of(&Value::String(message.clone())),
                    IteratorArgument::new(PhpArray::list(descriptors)).to_value(),
                );
            }
            locator_mapping.push((bus.clone(), mapping));
        }
        locator_mapping
    }
}

/// The handlers of each bus and message, priorities merged.
type Merged = Vec<(String, Vec<(PhpString, Vec<Handler>)>)>;

/// The messages that each service handles.
type MessagesByService = Vec<(String, Vec<String>)>;

/// `canHandleTheSameMessage($messages, $otherMessages)`: an object is an
/// instance of two classes only when one extends the other, while
/// interfaces and wildcards can always meet.
fn can_handle_the_same_message(
    registry: &ClassRegistry,
    messages: &[String],
    other_messages: &[String],
) -> bool {
    // class_exists()
    let is_class = |name: &str| registry.class(name).is_some_and(|c| !c.is_interface());
    messages.iter().any(|message| {
        other_messages.iter().any(|other| {
            !is_class(message)
                || !is_class(other)
                || registry.is_a(message, other)
                || registry.is_a(other, message)
        })
    })
}

fn option_string(array: &PhpArray, key: &str) -> Option<String> {
    get(array, key).filter(|v| !v.is_null()).map(|v| string(&v))
}

fn register_handlers(
    container: &mut ContainerBuilder,
    bus_ids: &[String],
) -> Result<HandlerRouting> {
    let mut collector = Collector {
        transports: Transports::find(container)?,
        ..Collector::default()
    };

    let tagged = container.find_tagged_service_ids("messenger.message_handler", true)?;
    let tagged: Vec<(String, PhpArray)> = tagged
        .iter()
        .map(|(id, tags)| (id.to_string(), tags.clone()))
        .collect();
    for (service_id, tags) in tagged {
        // An option-less tag comes from autoconfiguration; it would defeat
        // the configured ones.
        let configured = tags
            .values()
            .filter(|tag| tag.as_array().is_some_and(|t| !t.is_empty()))
            .cloned()
            .collect::<Vec<_>>();
        let tags: Vec<Value> = if configured.is_empty() {
            tags.values().cloned().collect()
        } else {
            configured
        };

        for tag in tags {
            let tag = tag.as_array().cloned().unwrap_or_default();
            collector.add_tag(container, bus_ids, &service_id, &tag)?;
        }
    }

    let merged = collector.merge(container)?;
    let locator_mapping = collector.descriptors(&merged);
    container.add_definitions(std::mem::take(&mut collector.definitions))?;

    register_signing_serializers(container, &collector.signed)?;
    register_configured_signing_serializers(container, &collector.signed)?;

    let configured = if collector.handler_transports.is_empty() {
        None
    } else {
        Some(routing::add_handler_transports(
            container,
            &collector.handler_transports,
            &collector.transports,
        )?)
    };

    if !collector.signed.is_empty()
        && container.has_definition("messenger.senders_locator")
        && collector.transports.receivers.is_some()
    {
        let signed: Vec<String> = collector
            .signed
            .iter()
            .map(|r#type| r#type.to_string_lossy().into_owned())
            .collect();
        routing::trigger_untrusted_routing_deprecations(
            container,
            &signed,
            &collector.transports.trusted,
        )?;
    }

    for bus in bus_ids {
        let locator_id = format!("{bus}.messenger.handlers_locator");
        let mapping = locator_mapping
            .iter()
            .find(|(b, _)| b == bus)
            .map_or_else(PhpArray::new, |(_, m)| m.clone());
        container
            .register(&locator_id, Some(HANDLERS_LOCATOR))?
            .set_argument(0, Value::Array(mapping));
        let handle_message_id = format!("{bus}.middleware.handle_message");
        if container.has(&handle_message_id) {
            container
                .get_definition(&handle_message_id)?
                .replace_argument(0, Reference::new(locator_id.as_str()))?;
        }
    }

    if container.has_definition("console.command.messenger_debug") {
        register_debug_command(container, bus_ids, &collector, &merged)?;
    }

    Ok(HandlerRouting {
        configured,
        handler_transports: collector.handler_transports,
    })
}

/// The signed message types of the serializers of the transports that do
/// not sign every message; without a signed type, such a serializer is the
/// one that it decorates.
fn register_signing_serializers(
    container: &mut ContainerBuilder,
    signed: &[PhpString],
) -> Result<()> {
    const MESSAGE_TYPES: &str = ".messenger.signing_serializer.message_types";
    if !container.has_definition(MESSAGE_TYPES) {
        return Ok(());
    }

    container.get_definition(MESSAGE_TYPES)?.replace_argument(
        2,
        Value::Array(PhpArray::list(
            signed.iter().map(|m| Value::String(m.clone())),
        )),
    )?;
    if !signed.is_empty() {
        return Ok(());
    }

    let mut decorated = Vec::new();
    for (id, definition) in container.get_definitions().iter() {
        if definition.parent().as_deref() == Some(MESSAGE_TYPES) {
            decorated.push((id.to_owned(), string(&definition.argument(0)?)));
        }
    }
    for (id, serializer_id) in decorated {
        container.set_alias(&id, serializer_id.as_str())?;
    }
    Ok(())
}

/// The signing serializer of the configuration of Symfony 8.1, which this
/// port's `FrameworkBundle` still has: its third argument is a map of the
/// serializers, not an algorithm. Every serializer of the map gets a
/// decorator; without a signed type, there is no signing serializer.
fn register_configured_signing_serializers(
    container: &mut ContainerBuilder,
    signed: &[PhpString],
) -> Result<()> {
    if !container.has_definition("messenger.signing_serializer") {
        return Ok(());
    }
    let signing = container.get_definition("messenger.signing_serializer")?;
    let mapping = match signing.arguments().get(&Key::Int(2)) {
        None | Some(Value::String(_)) => return Ok(()),
        Some(mapping) => mapping.clone(),
    };
    if signed.is_empty() {
        container.remove_definition("messenger.signing_serializer");
        return Ok(());
    }

    signing.replace_argument(
        2,
        Value::Array(PhpArray::list(
            signed.iter().map(|m| Value::String(m.clone())),
        )),
    )?;

    // Transports accept any message type, not only the listed ones, so
    // every serializer is decorated whatever is signed.
    let mut serializer_ids: Vec<String> = Vec::new();
    if let Value::Array(mapping) = mapping {
        for serializers in mapping.values() {
            for serializer in serializers
                .as_array()
                .into_iter()
                .flat_map(PhpArray::values)
            {
                let id = string(serializer);
                if !serializer_ids.contains(&id) {
                    serializer_ids.push(id);
                }
            }
        }
    }
    for serializer_id in serializer_ids {
        let child = Definition::child("messenger.signing_serializer");
        child.set_decorated_service(Some(&serializer_id), None, 0, InvalidBehavior::Exception)?;
        container.set_definition(&format!(".signing.{serializer_id}"), child)?;
    }
    Ok(())
}

/// The handlers of each bus and message, by service id, on
/// `console.command.messenger_debug`.
fn register_debug_command(
    container: &mut ContainerBuilder,
    bus_ids: &[String],
    collector: &Collector,
    merged: &Merged,
) -> Result<()> {
    let mut mapping = PhpArray::new();
    for (bus, messages) in merged {
        let mut by_message = PhpArray::new();
        for (message, handlers) in messages {
            let list = PhpArray::list(handlers.iter().map(|handler| {
                Value::Array(PhpArray::list([
                    Value::from(collector.original(&handler.definition_id).as_str()),
                    Value::Array(handler.options.clone()),
                ]))
            }));
            by_message.insert(key_of(&Value::String(message.clone())), Value::Array(list));
        }
        mapping.insert(key_of(&Value::from(bus.as_str())), Value::Array(by_message));
    }
    for bus in bus_ids {
        let key = key_of(&Value::from(bus.as_str()));
        if !mapping.contains_key(&key) {
            mapping.insert(key, Value::Array(PhpArray::new()));
        }
    }
    container
        .get_definition("console.command.messenger_debug")?
        .replace_argument(0, Value::Array(mapping))?;
    Ok(())
}

/// The entry of `key` in an insertion-ordered map, made when missing.
fn entry<K: PartialEq, V: Default>(map: &mut Vec<(K, V)>, key: K) -> &mut V {
    let index = if let Some(i) = map.iter().position(|(k, _)| *k == key) {
        i
    } else {
        map.push((key, V::default()));
        map.len() - 1
    };
    &mut map[index].1
}

/// `$map[$key] = $value` in an insertion-ordered map.
fn set_entry<V>(map: &mut Vec<(String, V)>, key: &str, value: V) {
    match map.iter_mut().find(|(k, _)| k == key) {
        Some((_, v)) => *v = value,
        None => map.push((key.to_owned(), value)),
    }
}

/// `class_exists($class) || interface_exists($class, false)`.
fn class_or_interface_exists(container: &ContainerBuilder, class: &str) -> bool {
    container.class_registry().class(class).is_some()
}

/// The types of the first parameter of the handler method.
fn guess_handled_classes(
    container: &ContainerBuilder,
    handler_class: &ClassMetadata,
    service_id: &str,
    method_name: &str,
) -> Result<Vec<(Key, Value)>> {
    let class = &handler_class.name;
    let registry = container.class_registry();
    let Some((_, method)) = registry.find_method(handler_class, method_name) else {
        return Err(runtime(format!(
            "Invalid handler service \"{service_id}\": class \"{class}\" must have an \"{method_name}()\" method."
        )));
    };

    let required = method
        .parameters
        .iter()
        .rposition(|p| !p.is_optional && !p.is_variadic)
        .map_or(0, |i| i + 1);
    if required == 0 {
        return Err(runtime(format!(
            "Invalid handler service \"{service_id}\": method \"{class}::{method_name}()\" requires at least one argument, first one being the message it handles."
        )));
    }

    let parameter = &method.parameters[0];
    let name = &parameter.name;
    let Some(declared) = parameter.type_.as_deref() else {
        return Err(runtime(format!(
            "Invalid handler service \"{service_id}\": argument \"${name}\" of method \"{class}::{method_name}()\" must have a type-hint corresponding to the message class it handles."
        )));
    };

    let as_result = |types: Vec<String>| -> Vec<(Key, Value)> {
        if method_name == "__invoke" {
            types
                .into_iter()
                .enumerate()
                .map(|(i, t)| {
                    (
                        Key::Int(i64::try_from(i).unwrap_or(i64::MAX)),
                        Value::from(t),
                    )
                })
                .collect()
        } else {
            types
                .into_iter()
                .map(|t| (key_of(&Value::from(t)), Value::from(method_name)))
                .collect()
        }
    };

    if declared.contains('&') {
        return Err(runtime(format!(
            "Invalid handler service \"{service_id}\": type-hint of argument \"${name}\" in method \"{class}::{method_name}()\" cannot be or contain an intersection type, \"{declared}\" given. Use the \"handles\" tag attribute to define the handled message class instead."
        )));
    }

    if declared.contains('|') {
        let (types, invalid): (Vec<String>, Vec<String>) = declared
            .split('|')
            .map(|t| t.trim_start_matches('\\').to_owned())
            .partition(|t| !is_builtin(t));
        if !types.is_empty() {
            return Ok(as_result(types));
        }
        return Err(runtime(format!(
            "Invalid handler service \"{service_id}\": type-hint of argument \"${name}\" in method \"{class}::{method_name}()\" must be a class , \"{}\" given.",
            invalid.join("|")
        )));
    }

    let named = declared.trim_start_matches('?').trim_start_matches('\\');
    if is_builtin(named) {
        return Err(runtime(format!(
            "Invalid handler service \"{service_id}\": type-hint of argument \"${name}\" in method \"{class}::{method_name}()\" must be a class , \"{named}\" given."
        )));
    }

    Ok(as_result(vec![named.to_owned()]))
}

fn is_builtin(type_: &str) -> bool {
    let lower = type_.to_ascii_lowercase();
    BUILTIN.contains(&lower.as_str())
}

fn register_receivers(container: &mut ContainerBuilder, bus_ids: &[String]) -> Result<()> {
    let mut receiver_mapping: Vec<(String, Reference)> = Vec::new();
    let mut failure_transports = global_failure_transport(container)?;

    // the receivers are walked in tag priority order, so that everything derived from
    // them keeps that order, "messenger:consume --all" included
    let tags_by_id = container.find_tagged_service_ids("messenger.receiver", false)?;
    let mut consumable: Vec<String> = Vec::new();
    let sorted = find_and_sort_tagged_services("messenger.receiver", container, &[])?;
    let registry = container.class_registry();
    for reference in sorted.values().filter_map(Reference::from_value) {
        let id = reference.to_string();
        let tags = tags_by_id.get(&id).cloned().unwrap_or_default();
        let receiver_class = get_service_class(container, &id)?.unwrap_or_default();
        if receiver_class.eq_ignore_ascii_case(RECEIVER_INTERFACE)
            || !registry.is_a(&receiver_class, RECEIVER_INTERFACE)
        {
            return Err(runtime(format!(
                "Invalid receiver \"{id}\": class \"{receiver_class}\" must implement interface \"{RECEIVER_INTERFACE}\"."
            )));
        }

        set_entry(&mut receiver_mapping, &id, Reference::new(id.as_str()));

        for tag in tags.values() {
            let tag = tag.as_array().cloned().unwrap_or_default();
            if let Some(alias) = get(&tag, "alias").filter(|a| !a.is_null()) {
                set_entry(
                    &mut receiver_mapping,
                    &string(&alias),
                    Reference::new(id.as_str()),
                );
                if get(&tag, "is_failure_transport").is_some_and(|f| f.is_truthy()) {
                    failure_transports
                        .insert(key_of(&alias), Value::from(Reference::new(id.as_str())));
                }
            }
            let is_consumable = get(&tag, "is_consumable").filter(|c| !c.is_null());
            if is_consumable.is_none_or(|c| c != Value::Bool(false)) {
                consumable.push(
                    get(&tag, "alias")
                        .filter(|a| !a.is_null())
                        .map_or_else(|| id.clone(), |a| string(&a)),
                );
            }
        }
    }

    // `$receiverNames[(string) $reference] = $name`: the last name of
    // each receiver.
    let mut receiver_names: Vec<(String, String)> = Vec::new();
    for (name, reference) in &receiver_mapping {
        set_entry(&mut receiver_names, &reference.to_string(), name.clone());
    }
    let receiver_names: Vec<String> = receiver_names.into_iter().map(|(_, n)| n).collect();

    set_command_arguments(container, bus_ids, &consumable, &receiver_names)?;

    let mut mapping = PhpArray::new();
    for (name, reference) in &receiver_mapping {
        mapping.insert(
            key_of(&Value::from(name.as_str())),
            Value::from(reference.clone()),
        );
    }
    container
        .get_definition("messenger.receiver_locator")?
        .replace_argument(0, Value::Array(mapping))?;

    let failure_transports_locator =
        ServiceLocatorTagPass::register(container, &failure_transports, None)?;

    for command in [
        "console.command.messenger_failed_messages_retry",
        "console.command.messenger_failed_messages_show",
        "console.command.messenger_failed_messages_remove",
    ] {
        if container.has_definition(command) {
            container
                .get_definition(command)?
                .replace_argument(1, failure_transports_locator.clone())?;
        }
    }

    if container.has_definition("messenger.failed_message_repository") {
        container
            .get_definition("messenger.failed_message_repository")?
            .replace_argument(0, failure_transports_locator)?;
    }

    Ok(())
}

/// The routable bus and the receiver and bus names of the commands.
fn set_command_arguments(
    container: &mut ContainerBuilder,
    bus_ids: &[String],
    consumable: &[String],
    receiver_names: &[String],
) -> Result<()> {
    let mut buses = PhpArray::new();
    for bus_id in bus_ids {
        buses.insert(
            key_of(&Value::from(bus_id.as_str())),
            Value::from(Reference::new(bus_id.as_str())),
        );
    }

    let has_routable_bus = container.has_definition("messenger.routable_message_bus");
    if has_routable_bus {
        let locator = ServiceLocatorTagPass::register(container, &buses, None)?;
        container
            .get_definition("messenger.routable_message_bus")?
            .replace_argument(0, locator)?;
    }

    if container.has_definition("console.command.messenger_consume_messages") {
        let command = container.get_definition("console.command.messenger_consume_messages")?;
        if has_routable_bus {
            command.replace_argument(0, Reference::new("messenger.routable_message_bus"))?;
        }
        command.replace_argument(4, list_of_strings(consumable))?;
        command.replace_argument(6, list_of_strings(bus_ids))?;
    }

    for command in [
        "console.command.messenger_setup_transports",
        "console.command.messenger_stats",
        "console.command.messenger_show",
    ] {
        if container.has_definition(command) {
            container
                .get_definition(command)?
                .replace_argument(1, list_of_strings(receiver_names))?;
        }
    }

    Ok(())
}

/// The global failure transport of `messenger:failed:retry`, when it has
/// one.
fn global_failure_transport(container: &ContainerBuilder) -> Result<PhpArray> {
    let mut failure_transports = PhpArray::new();
    if container.has_definition("console.command.messenger_failed_messages_retry") {
        let command =
            container.get_definition("console.command.messenger_failed_messages_retry")?;
        let global = command.argument(0)?;
        if !global.is_null() {
            let reference = if container.has_alias("messenger.failure_transports.default") {
                Reference::new("messenger.failure_transports.default")
            } else {
                Reference::new(format!("messenger.transport.{}", string(&global)))
            };
            failure_transports.insert(key_of(&global), Value::from(reference));
        }
    }

    Ok(failure_transports)
}

fn register_bus_to_collector(container: &mut ContainerBuilder, bus_id: &str) -> Result<()> {
    let traced_bus_id = format!("debug.traced.{bus_id}");
    let traced = Definition::new(
        Some(TRACEABLE_MESSAGE_BUS),
        PhpArray::list([
            Value::from(Reference::new(format!("{traced_bus_id}.inner"))),
            Value::from(Reference::with_behavior(
                "profiler.is_disabled_state_checker",
                InvalidBehavior::Ignore,
            )),
        ]),
    );
    traced.set_decorated_service(Some(bus_id), None, 0, InvalidBehavior::Exception)?;
    container.set_definition(&traced_bus_id, traced)?;

    container
        .get_definition("data_collector.messenger")?
        .add_method_call(
            "registerBus",
            PhpArray::list([
                Value::from(bus_id),
                Value::from(Reference::new(traced_bus_id.as_str())),
            ]),
            false,
        )?;
    Ok(())
}

fn register_bus_middleware(
    container: &mut ContainerBuilder,
    bus_id: &str,
    middleware_collection: &Value,
) -> Result<()> {
    let mut references: Vec<(String, Reference)> = Vec::new();
    let items: Vec<Value> = middleware_collection
        .as_array()
        .map_or_else(Vec::new, |a| a.values().cloned().collect());
    for item in items {
        let item = item.as_array().cloned().unwrap_or_default();
        let id = get(&item, "id").map_or_else(String::new, |i| string(&i));
        let arguments = get(&item, "arguments")
            .filter(|a| !a.is_null())
            .unwrap_or(Value::Array(PhpArray::new()));
        let mut middleware_id = format!("messenger.middleware.{id}");
        if !container.has(&middleware_id) {
            middleware_id.clone_from(&id);
        }

        if !container.has(&middleware_id) {
            return Err(runtime(format!(
                "Invalid middleware: service \"{id}\" not found."
            )));
        }

        if container.find_definition(&middleware_id)?.is_abstract() {
            let child = Definition::child(&middleware_id);
            child.set_arguments(arguments.as_array().cloned().unwrap_or_default());
            middleware_id = format!("{bus_id}.middleware.{id}");
            if references.iter().any(|(k, _)| *k == middleware_id) {
                middleware_id = format!("{middleware_id}.{}", ContainerBuilder::hash(&arguments));
            }
            container.set_definition(&middleware_id, child)?;
        } else if arguments.as_array().is_some_and(|a| !a.is_empty()) {
            return Err(runtime(format!(
                "Invalid middleware factory \"{id}\": a middleware factory must be an abstract definition."
            )));
        }

        set_entry(
            &mut references,
            &middleware_id,
            Reference::new(middleware_id.as_str()),
        );
    }

    container.get_definition(bus_id)?.replace_argument(
        0,
        IteratorArgument::new(PhpArray::list(
            references.into_iter().map(|(_, r)| Value::from(r)),
        ))
        .to_value(),
    )?;
    Ok(())
}

/// The class of a service, looked up through the parents of a child
/// definition without a class.
fn get_service_class(container: &ContainerBuilder, service_id: &str) -> Result<Option<String>> {
    let mut service_id = service_id.to_owned();
    loop {
        let definition = container.find_definition(&service_id)?;
        if definition.class().is_none()
            && let Some(parent) = definition.parent()
        {
            service_id = parent;
            continue;
        }
        return Ok(definition.class());
    }
}

fn register_type_mapping(container: &mut ContainerBuilder) -> Result<()> {
    if !container.has_definition("messenger.transport.symfony_serializer") {
        return Ok(());
    }

    let tagged = container.find_tagged_resource_ids("messenger.message", false)?;
    let tagged: Vec<(String, PhpArray)> = tagged
        .iter()
        .map(|(id, tags)| (id.to_string(), tags.clone()))
        .collect();

    // A message with no serialized type name is sent under its own class
    // name, so that name is taken even though it never enters the map.
    let mut message_classes: Vec<String> = Vec::new();
    for (id, _) in &tagged {
        let class = container.get_definition(id)?.class().unwrap_or_default();
        message_classes.push(class);
    }

    let mut type_to_class: Vec<(String, String)> = Vec::new();
    for (id, tags) in &tagged {
        let class = container.get_definition(id)?.class().unwrap_or_default();
        for tag in tags.values() {
            let tag = tag.as_array().cloned().unwrap_or_default();
            let aliases = match get(&tag, "serializedTypeNameAliases") {
                None | Some(Value::Null) => PhpArray::new(),
                Some(Value::Array(aliases)) => aliases,
                Some(aliases) => {
                    return Err(runtime(format!(
                        "The \"serializedTypeNameAliases\" attribute of the \"messenger.message\" tag of class \"{class}\" must be an array of strings, \"{}\" given.",
                        aliases.debug_type()
                    )));
                }
            };

            let Some(name) = option_string(&tag, "serializedTypeName") else {
                if !aliases.is_empty() {
                    return Err(runtime(format!(
                        "A serialized type name must be set on class \"{class}\" to use serialized type name aliases."
                    )));
                }
                continue;
            };

            // the aliases come first so that the canonical name wins once the map is flipped for encoding
            for name in aliases.values().map(string).chain([name]) {
                if name != class && message_classes.contains(&name) {
                    return Err(runtime(format!(
                        "The serialized type name \"{name}\" set on class \"{class}\" is the name of another message class, which uses it as its own serialized type."
                    )));
                }
                if let Some((_, mapped)) = type_to_class.iter().find(|(n, _)| *n == name) {
                    return Err(runtime(if *mapped == class {
                        format!(
                            "The serialized type name \"{name}\" is listed more than once on class \"{class}\"."
                        )
                    } else {
                        format!(
                            "The serialized type name \"{name}\" is already mapped to class \"{mapped}\", cannot map it to \"{class}\" as well. Each serialized type must be unique."
                        )
                    }));
                }
                type_to_class.push((name, class.clone()));
            }
        }
    }

    let mut map = PhpArray::new();
    for (name, class) in type_to_class {
        map.insert(
            key_of(&Value::from(name.as_str())),
            Value::from(class.as_str()),
        );
    }
    container
        .get_definition("messenger.transport.symfony_serializer")?
        .set_argument(3, Value::Array(map));
    Ok(())
}
