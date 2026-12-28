//! The parts of `MessengerPass` about the routing of the messages: the
//! transports that the handlers declare, the check of the transports that
//! do not sign their messages, and the arguments of `debug:messenger`.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{attribute_argument, find_and_sort_tagged_services};
use symfony_dependency_injection::id_map::IdMap;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};
use symfony_deprecation_contracts::trigger_deprecation;

use super::{get, key_of, list_of_strings, option_string, string};
use crate::handler::MessageClass;
use crate::transport::sender::{AsMessage, AsMessageMap, SendersLocator};

const DEBUG_COMMAND: &str = "console.command.messenger_debug";
const SENDERS_LOCATOR: &str = "messenger.senders_locator";
/// `AsMessage::class`.
const AS_MESSAGE: &str = "Symfony\\Component\\Messenger\\Attribute\\AsMessage";

/// The transports of the `messenger.receiver` tags.
#[derive(Debug, Default)]
pub(super) struct Transports {
    /// The service id of each transport name; `None` without a
    /// `messenger.receiver_locator`.
    pub(super) receivers: Option<IdMap<String>>,
    /// Whether the messages of a transport can be trusted: it signs every
    /// message, or handles them in this process.
    pub(super) trusted: IdMap<bool>,
}

impl Transports {
    pub(super) fn find(container: &mut ContainerBuilder) -> Result<Self> {
        let mut transports = Self::default();
        if !container.has_definition("messenger.receiver_locator") {
            return Ok(transports);
        }

        let mut receivers = IdMap::new();
        let tagged = container.find_tagged_service_ids("messenger.receiver", false)?;
        for (id, tags) in tagged.iter() {
            for tag in tags.values() {
                let tag = tag.as_array().cloned().unwrap_or_default();
                let alias = option_string(&tag, "alias").unwrap_or_else(|| id.to_owned());
                let trusted = get(&tag, "sign").is_some_and(|sign| sign.is_truthy())
                    || get(&tag, "is_consumable") == Some(Value::Bool(false));
                transports.trusted.insert(id, trusted);
                transports.trusted.insert(alias.as_str(), trusted);
                receivers.insert(alias, id.to_owned());
            }
        }
        transports.receivers = Some(receivers);
        Ok(transports)
    }
}

/// `$sendersMap` of the senders locator: the aliases of each message type.
type SendersMap = Vec<(String, Vec<String>)>;

fn text(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}

/// `(array) $value` as strings.
fn strings(value: &Value) -> Vec<String> {
    match value {
        Value::Null => Vec::new(),
        Value::Array(values) => values.values().map(string).collect(),
        value => vec![string(value)],
    }
}

fn senders_map(value: &Value) -> SendersMap {
    value.as_array().map_or_else(Vec::new, |map| {
        map.iter()
            .map(|(r#type, senders)| (text(r#type), strings(senders)))
            .collect()
    })
}

/// A map of lists of names, as an argument of a definition.
fn map_value<'a>(map: impl IntoIterator<Item = (&'a str, &'a Vec<String>)>) -> Value {
    let mut array = PhpArray::new();
    for (key, values) in map {
        array.insert(key_of(&Value::from(key)), list_of_strings(values));
    }
    Value::Array(array)
}

/// A class with its parents and interfaces, as the container knows it.
fn message_class(registry: &ClassRegistry, name: &str) -> MessageClass {
    let Some(metadata) = registry.class(name) else {
        return MessageClass {
            name: name.to_owned(),
            ..MessageClass::default()
        };
    };
    let mut parents: Vec<String> = Vec::new();
    let mut parent = metadata.parent.clone();
    while let Some(name) = parent {
        let name = name.trim_start_matches('\\').to_owned();
        if parents.contains(&name) {
            break;
        }
        parent = registry.class(&name).and_then(|class| class.parent.clone());
        parents.push(name);
    }
    MessageClass {
        name: name.to_owned(),
        parents,
        interfaces: registry.interface_names(&metadata),
    }
}

/// The `#[AsMessage]` attributes of a class.
fn as_messages(registry: &ClassRegistry, class: &ClassMetadata) -> Vec<AsMessage> {
    class
        .attributes
        .iter()
        .filter(|attribute| {
            let class = attribute.class.trim_start_matches('\\');
            class.eq_ignore_ascii_case(AS_MESSAGE) || registry.is_a(class, AS_MESSAGE)
        })
        .map(|attribute| AsMessage {
            transport: attribute_argument(attribute, 0, "transport")
                .map_or_else(Vec::new, |transport| strings(&transport)),
            ..AsMessage::default()
        })
        .collect()
}

/// `SendersLocator::getSenderAliases($class, $sendersMap)` of a class of
/// the container.
fn sender_aliases(registry: &ClassRegistry, class: &str, senders_map: &SendersMap) -> Vec<String> {
    let class = message_class(registry, class);
    let attributes = AsMessageMap(
        class
            .hierarchy()
            .into_iter()
            .filter_map(|name| {
                let metadata = registry.class(&name)?;
                Some((name, as_messages(registry, &metadata)))
            })
            .collect(),
    );
    SendersLocator::get_sender_aliases(&class, senders_map, &attributes)
}

/// Adds the transports that the handlers declare to the map of the senders
/// locator; gives the map of the configuration.
pub(super) fn add_handler_transports(
    container: &mut ContainerBuilder,
    handler_transports: &IdMap<Vec<String>>,
    transports: &Transports,
) -> Result<Value> {
    let definition = container.get_definition(SENDERS_LOCATOR)?;
    let configured = match definition.argument(0)? {
        map @ Value::Array(_) => map,
        _ => Value::Array(PhpArray::new()),
    };
    let mut senders_map = senders_map(&configured);

    for (message, handler_transports) in handler_transports.iter() {
        // a handler transport adds to the routing the message has today, which may come
        // from a parent, an interface, a wildcard or the #[AsMessage] attribute
        let index = if let Some(index) = senders_map.iter().position(|(t, _)| t == message) {
            index
        } else {
            container.get_reflection_class(Some(message), true)?;
            let aliases = sender_aliases(&container.class_registry(), message, &senders_map);
            senders_map.push((message.to_owned(), aliases));
            senders_map.len() - 1
        };

        let senders = &mut senders_map[index].1;
        for transport in handler_transports {
            // the configured routing may name a transport by its service id
            let service_id = transports
                .receivers
                .as_ref()
                .and_then(|receivers| receivers.get(transport))
                .unwrap_or(transport);
            if !senders.contains(transport) && !senders.contains(service_id) {
                senders.push(transport.clone());
            }
        }
    }

    definition.replace_argument(
        0,
        map_value(senders_map.iter().map(|(t, s)| (t.as_str(), s))),
    )?;
    Ok(configured)
}

/// The class of each resource tagged `messenger.message`, with its tags.
fn messages(container: &mut ContainerBuilder) -> Result<Vec<(String, PhpArray)>> {
    let tagged = container.find_tagged_resource_ids("messenger.message", false)?;
    tagged
        .iter()
        .map(|(id, tags)| {
            let class = container.get_definition(id)?.class().unwrap_or_default();
            Ok((class, tags.clone()))
        })
        .collect()
}

/// `triggerUntrustedRoutingDeprecations(...)`.
pub(super) fn trigger_untrusted_routing_deprecations(
    container: &mut ContainerBuilder,
    signed_message_types: &[String],
    trusted_transports: &IdMap<bool>,
) -> Result<()> {
    let argument = container.get_definition(SENDERS_LOCATOR)?.argument(0)?;
    if argument.as_array().is_none() {
        return Ok(());
    }

    // wildcards also match messages that the application never dispatches, so only explicit routes are checked
    let mut senders_map = senders_map(&argument);
    senders_map.retain(|(r#type, _)| !r#type.ends_with('*'));

    let mut classes: Vec<String> = Vec::new();
    let routed = senders_map.iter().map(|(r#type, _)| r#type.clone());
    let tagged = messages(container)?.into_iter().map(|(class, _)| class);
    for class in signed_message_types
        .iter()
        .cloned()
        .chain(routed)
        .chain(tagged)
    {
        if !classes.contains(&class) {
            classes.push(class);
        }
    }

    for class in classes {
        if container
            .get_reflection_class(Some(&class), false)?
            .is_none()
        {
            continue;
        }
        let registry = container.class_registry();
        if !signed_message_types
            .iter()
            .any(|signed| class.eq_ignore_ascii_case(signed) || registry.is_a(&class, signed))
        {
            continue;
        }

        for sender in sender_aliases(&registry, &class, &senders_map) {
            if trusted_transports.get(&sender) == Some(&false) {
                trigger_deprecation(
                    b"symfony/messenger",
                    b"8.2",
                    format!("Routing message \"{class}\" to the \"{sender}\" transport is deprecated. A handler of this message requires a signature, but the transport does not sign every message. Set the \"sign\" option of the transport to true, or the handler will refuse these messages in 9.0.").as_bytes(),
                );
            }
        }
    }
    Ok(())
}

/// `registerDebugCommandRouting($container)`: `configured` is the map of
/// the configuration, when handlers added their transports.
pub(super) fn register_debug_command_routing(
    container: &mut ContainerBuilder,
    configured: Option<Value>,
    handler_transports: &IdMap<Vec<String>>,
) -> Result<()> {
    if !container.has_definition(DEBUG_COMMAND) || !container.has_definition(SENDERS_LOCATOR) {
        return Ok(());
    }

    let senders_map = match configured {
        Some(map) => map,
        None => container.get_definition(SENDERS_LOCATOR)?.argument(0)?,
    };
    let array_or_empty = |value: Value| match value {
        array @ Value::Array(_) => array,
        _ => Value::Array(PhpArray::new()),
    };

    let mut sender_aliases = PhpArray::new();
    let tagged = container.find_tagged_service_ids("messenger.receiver", false)?;
    for (id, tags) in tagged.iter() {
        for tag in tags.values() {
            if let Some(alias) = tag
                .as_array()
                .and_then(|tag| get(tag, "alias"))
                .filter(|alias| !alias.is_null())
            {
                sender_aliases.insert(key_of(&alias), Value::from(id));
            }
        }
    }

    let mut attribute_messages: IdMap<Vec<String>> = IdMap::new();
    for (class, tags) in messages(container)? {
        for tag in tags.values() {
            let transports = tag
                .as_array()
                .and_then(|tag| get(tag, "transport"))
                .map_or_else(Vec::new, |transport| strings(&transport));
            for transport in transports {
                attribute_messages
                    .get_or_insert_with(&class, Vec::new)
                    .push(transport);
            }
        }
    }

    let listener = "messenger.failure.send_failed_message_to_failure_transport_listener";
    let failure_transports = if container.has_definition(listener) {
        let arguments = container.get_definition(listener)?.arguments();
        arguments.get(&Key::Int(2)).cloned().unwrap_or(Value::Null)
    } else {
        Value::Null
    };

    container
        .get_definition(DEBUG_COMMAND)?
        .set_argument(1, array_or_empty(senders_map))
        .set_argument(2, Value::Array(sender_aliases))
        .set_argument(3, map_value(attribute_messages.iter()))
        .set_argument(4, array_or_empty(failure_transports))
        .set_argument(5, map_value(handler_transports.iter()));
    Ok(())
}

/// `registerDebugCommandMiddleware($container, $busIds)`: the id and the
/// class of the middleware of each bus.
pub(super) fn register_debug_command_middleware(
    container: &mut ContainerBuilder,
    bus_ids: &[String],
) -> Result<()> {
    if !container.has_definition(DEBUG_COMMAND) {
        return Ok(());
    }

    let mut middleware_by_bus = PhpArray::new();
    for bus_id in bus_ids {
        let mut rows = Vec::new();

        let arguments = container.get_definition(bus_id)?.arguments();
        let middleware = arguments.get(&Key::Int(0)).cloned().unwrap_or(Value::Null);
        let middleware = match IteratorArgument::from_value(&middleware) {
            Some(tagged) if tagged.is_tagged() => {
                let exclude: &[String] = if tagged.exclude_self() {
                    std::slice::from_ref(bus_id)
                } else {
                    &[]
                };
                find_and_sort_tagged_services(tagged, container, exclude)?
            }
            Some(iterator) => iterator.values(),
            None => middleware.as_array().cloned().unwrap_or_default(),
        };

        for reference in middleware.values().filter_map(Reference::from_value) {
            let id = reference.to_string();
            let class = middleware_class(container, &id)?;
            rows.push(Value::Array(PhpArray::list([
                Value::from(id),
                class.map_or(Value::Null, Value::from),
            ])));
        }
        middleware_by_bus.insert(
            key_of(&Value::from(bus_id.as_str())),
            Value::Array(PhpArray::list(rows)),
        );
    }

    container
        .get_definition(DEBUG_COMMAND)?
        .set_argument("$middleware", Value::Array(middleware_by_bus));
    Ok(())
}

/// The class of a middleware service, looked up through its parents.
fn middleware_class(container: &ContainerBuilder, id: &str) -> Result<Option<String>> {
    let mut id = id.to_owned();
    let mut seen: Vec<String> = Vec::new();
    loop {
        if seen.contains(&id) || !container.has(&id) {
            return Ok(None);
        }
        let definition = container.find_definition(&id)?;
        match definition.parent() {
            Some(parent) if definition.class().is_none_or(|class| class.is_empty()) => {
                seen.push(std::mem::replace(&mut id, parent));
            }
            _ => return Ok(definition.class()),
        }
    }
}
