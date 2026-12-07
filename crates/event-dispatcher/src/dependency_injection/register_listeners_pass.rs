//! Port of Symfony\Component\EventDispatcher\DependencyInjection\RegisterListenersPass.php:
//! registers the services tagged `kernel.event_listener` and
//! `kernel.event_subscriber` as `addListener()` calls on the event
//! dispatcher's definition.
//!
//! A subscriber's static `getSubscribedEvents()` runs through its class
//! metadata: the method's Rust implementation when it has one, otherwise
//! its recorded return value; a subscriber class with neither is refused.
//! Upstream's `ExtractingEventDispatcher` is [`extract_listeners`]: the
//! listeners `EventDispatcher::addSubscriber()` would add, with the
//! event aliases applied. A priority that is not an `int` is a
//! `TypeError` without PHP's "called in" suffix.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/event-dispatcher DependencyInjection/RegisterListenersPass.php

use std::sync::Arc;

use php_value::array::Key;
use php_value::{PhpArray, PhpString, Value};
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, Reference, Result};
use symfony_deprecation_contracts::trigger_deprecation;

use super::{AddEventAliasesPass, array_flip, offset_get, type_error};

/// `EventSubscriberInterface::class`.
const EVENT_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";

/// `Symfony\Contracts\EventDispatcher\Event::class`.
const EVENT: &str = "Symfony\\Contracts\\EventDispatcher\\Event";

/// `ExtractingEventDispatcher::class`.
const EXTRACTING_EVENT_DISPATCHER: &str =
    "Symfony\\Component\\EventDispatcher\\DependencyInjection\\ExtractingEventDispatcher";

/// The types `ReflectionNamedType::isBuiltin()` is true for.
const BUILTIN: [&str; 15] = [
    "int", "float", "string", "bool", "false", "true", "null", "array", "object", "callable",
    "iterable", "mixed", "void", "never", "resource",
];

/// `RegisterListenersPass`.
#[derive(Debug, Clone, Default)]
pub struct RegisterListenersPass {
    hot_path_events: PhpArray,
    no_preload_events: PhpArray,
}

impl RegisterListenersPass {
    /// `RegisterListenersPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\EventDispatcher\\DependencyInjection\\RegisterListenersPass";

    /// `new RegisterListenersPass()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `setHotPathEvents($hotPathEvents)`, deprecated since Symfony 8.1:
    /// register an [`AddEventAliasesPass`] with the hot-path events
    /// instead.
    pub fn set_hot_path_events(&mut self, hot_path_events: &PhpArray) -> &mut Self {
        trigger_deprecation(
            b"symfony/event-dispatcher",
            b"8.1",
            format!(
                "The \"{}::setHotPathEvents()\" method is deprecated, register an \"{}\" compiler pass with the hot-path events instead.",
                Self::CLASS,
                AddEventAliasesPass::CLASS
            )
            .as_bytes(),
        );
        self.hot_path_events = array_flip(hot_path_events);
        self
    }

    /// `setNoPreloadEvents($noPreloadEvents)`, deprecated since Symfony
    /// 8.1: register an [`AddEventAliasesPass`] with the no-preload
    /// events instead.
    pub fn set_no_preload_events(&mut self, no_preload_events: &PhpArray) -> &mut Self {
        trigger_deprecation(
            b"symfony/event-dispatcher",
            b"8.1",
            format!(
                "The \"{}::setNoPreloadEvents()\" method is deprecated, register an \"{}\" compiler pass with the no-preload events instead.",
                Self::CLASS,
                AddEventAliasesPass::CLASS
            )
            .as_bytes(),
        );
        self.no_preload_events = array_flip(no_preload_events);
        self
    }

    /// `getEventFromTypeDeclaration($container, $id, $method)`: the event
    /// classes the method's first parameter is typed with.
    fn get_event_from_type_declaration(
        container: &mut ContainerBuilder,
        id: &str,
        method: &str,
    ) -> Result<Vec<String>> {
        let missing = || {
            Error::invalid_argument(format!(
                "Service \"{id}\" must define the \"event\" attribute on \"kernel.event_listener\" tags."
            ))
        };
        let class = container.get_definition(id)?.class();
        if class.is_none() {
            return Err(missing());
        }
        let Some(r) = container.get_reflection_class(class.as_deref(), false)? else {
            return Err(missing());
        };
        let registry = container.class_registry();
        let Some((_, m)) = registry.find_method(&r, method) else {
            return Err(missing());
        };
        let Some(declared) = m.parameters.first().and_then(|p| p.type_.as_deref()) else {
            return Err(missing());
        };
        let members = match reflect_type(declared) {
            ReflectedType::Named(name) => vec![Some(name)],
            ReflectedType::Union(members) => members,
            ReflectedType::Intersection => return Err(missing()),
        };

        let names: Vec<String> = members
            .into_iter()
            .flatten()
            .filter(|name| !is_builtin(name) && name != EVENT)
            .collect();
        if names.is_empty() {
            return Err(missing());
        }
        Ok(names)
    }
}

impl CompilerPassInterface for RegisterListenersPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("event_dispatcher") && !container.has_alias("event_dispatcher")
        {
            return Ok(());
        }

        let aliases = if container.has_parameter("event_dispatcher.event_aliases") {
            match container.get_parameter("event_dispatcher.event_aliases")? {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            }
        } else {
            PhpArray::new()
        };

        let mut hot_path_events = self.hot_path_events.clone();
        let mut no_preload_events = self.no_preload_events.clone();

        if container.has_parameter("event_dispatcher.hot_path_events") {
            let events = container.get_parameter("event_dispatcher.hot_path_events")?;
            hot_path_events.union(&array_flip(&flip_argument(&events)?));
        }

        if container.has_parameter("event_dispatcher.no_preload_events") {
            let events = container.get_parameter("event_dispatcher.no_preload_events")?;
            no_preload_events.union(&array_flip(&flip_argument(&events)?));
        }

        let global_dispatcher_definition = container.find_definition("event_dispatcher")?;

        let listeners = container.find_tagged_service_ids("kernel.event_listener", true)?;
        for (id, events) in listeners.iter() {
            let mut no_preload = 0usize;

            let mut resolved_events: Vec<PhpArray> = Vec::new();
            for event in events.values() {
                let mut event = event.as_array().cloned().unwrap_or_default();
                let event_names: Vec<Value> = if offset_get(&event, &Value::from("event"))?
                    .is_none()
                {
                    if container
                        .get_definition(id)?
                        .has_tag("kernel.event_subscriber")
                    {
                        continue;
                    }

                    if offset_get(&event, &Value::from("method"))?.is_none() {
                        event.insert("method", Value::from("__invoke"));
                    }
                    let method = event
                        .get(&Key::from("method"))
                        .cloned()
                        .unwrap_or(Value::Null);
                    let Some(method) = method.to_php_string() else {
                        return Err(type_error(format!(
                            "{}::getEventFromTypeDeclaration(): Argument #3 ($method) must be of type string, {} given",
                            Self::CLASS,
                            method.value_name()
                        )));
                    };
                    Self::get_event_from_type_declaration(container, id, &method.to_string_lossy())?
                        .into_iter()
                        .map(Value::from)
                        .collect()
                } else {
                    vec![
                        event
                            .get(&Key::from("event"))
                            .cloned()
                            .unwrap_or(Value::Null),
                    ]
                };

                for event_name in event_names {
                    let name = offset_get(&aliases, &event_name)?
                        .cloned()
                        .unwrap_or(event_name);
                    event.insert("event", name);
                    resolved_events.push(event.clone());
                }
            }

            for mut event in resolved_events {
                let priority = offset_get(&event, &Value::from("priority"))?
                    .cloned()
                    .unwrap_or(Value::Int(0));
                let event_name = event
                    .get(&Key::from("event"))
                    .cloned()
                    .unwrap_or(Value::Null);

                if offset_get(&event, &Value::from("method"))?.is_none() {
                    let Some(subject) = event_name.to_php_string() else {
                        return Err(type_error(format!(
                            "preg_replace_callback(): Argument #3 ($subject) must be of type array|string, {} given",
                            event_name.value_name()
                        )));
                    };
                    let mut method = listener_method(subject.as_bytes());

                    let class = container.get_definition(id)?.class();
                    if class.is_some()
                        && let Some(r) = container.get_reflection_class(class.as_deref(), false)?
                    {
                        let registry = container.class_registry();
                        if registry.find_method(&r, &method).is_none() {
                            if registry.find_method(&r, "__invoke").is_none() {
                                return Err(Error::invalid_argument(format!(
                                    "None of the \"{method}\" or \"__invoke\" methods exist for the service \"{id}\". Please define the \"method\" attribute on \"kernel.event_listener\" tags."
                                )));
                            }

                            method = "__invoke".to_string();
                        }
                    }
                    event.insert("method", Value::from(method));
                }

                let dispatcher_definition = match offset_get(&event, &Value::from("dispatcher"))? {
                    Some(dispatcher) => container.find_definition(&service_id(dispatcher)?)?,
                    None => global_dispatcher_definition.clone(),
                };

                let method = event
                    .get(&Key::from("method"))
                    .cloned()
                    .unwrap_or(Value::Null);
                dispatcher_definition.add_method_call(
                    "addListener",
                    PhpArray::list([event_name.clone(), listener(id, method), priority]),
                    false,
                )?;

                if offset_get(&hot_path_events, &event_name)?.is_some() {
                    container
                        .get_definition(id)?
                        .add_tag("container.hot_path", PhpArray::new());
                } else if offset_get(&no_preload_events, &event_name)?.is_some() {
                    no_preload += 1;
                }
            }

            if no_preload > 0 && events.len() == no_preload {
                container
                    .get_definition(id)?
                    .add_tag("container.no_preload", PhpArray::new());
            }
        }

        let subscribers = container.find_tagged_service_ids("kernel.event_subscriber", true)?;
        for (id, tags) in subscribers.iter() {
            let def = container.get_definition(id)?;

            // We must assume that the class value has been correctly filled, even if the service is created by a factory
            let class = def.class();

            let Some(r) = container.get_reflection_class(class.as_deref(), true)? else {
                return Err(Error::invalid_argument(format!(
                    "Class \"{}\" used for service \"{id}\" cannot be found.",
                    class.unwrap_or_default()
                )));
            };
            let registry = container.class_registry();
            if r.name
                .trim_start_matches('\\')
                .eq_ignore_ascii_case(EVENT_SUBSCRIBER_INTERFACE)
                || !registry.is_a(&r.name, EVENT_SUBSCRIBER_INTERFACE)
            {
                return Err(Error::invalid_argument(format!(
                    "Service \"{id}\" must implement interface \"{EVENT_SUBSCRIBER_INTERFACE}\"."
                )));
            }

            let mut dispatcher_definitions: Vec<(Key, Definition)> = Vec::new();
            for attributes in tags.values() {
                let attributes = attributes.as_array().cloned().unwrap_or_default();
                let Some(dispatcher) = offset_get(&attributes, &Value::from("dispatcher"))? else {
                    continue;
                };
                let Some(key) = Key::from_value(dispatcher) else {
                    continue;
                };
                if dispatcher_definitions.iter().any(|(k, _)| *k == key) {
                    continue;
                }

                let definition = container.find_definition(&service_id(dispatcher)?)?;
                dispatcher_definitions.push((key, definition));
            }

            if dispatcher_definitions.is_empty() {
                dispatcher_definitions.push((Key::Int(0), global_dispatcher_definition.clone()));
            }

            let mut no_preload = 0usize;
            let listeners = extract_listeners(&registry, &r, &aliases)?;
            for (event_name, method, priority) in &listeners {
                let event_name = Value::from(event_name.clone());
                for (_, dispatcher_definition) in &dispatcher_definitions {
                    dispatcher_definition.add_method_call(
                        "addListener",
                        PhpArray::list([
                            event_name.clone(),
                            listener(id, method.clone()),
                            Value::Int(*priority),
                        ]),
                        false,
                    )?;
                }

                if offset_get(&hot_path_events, &event_name)?.is_some() {
                    container
                        .get_definition(id)?
                        .add_tag("container.hot_path", PhpArray::new());
                } else if offset_get(&no_preload_events, &event_name)?.is_some() {
                    no_preload += 1;
                }
            }
            if no_preload > 0 && listeners.len() == no_preload {
                container
                    .get_definition(id)?
                    .add_tag("container.no_preload", PhpArray::new());
            }
        }

        Ok(())
    }
}

/// `[new ServiceClosureArgument(new Reference($id)), $method]`.
fn listener(id: &str, method: Value) -> Value {
    Value::Array(PhpArray::list([
        ServiceClosureArgument::new(Value::from(Reference::new(id))).to_value(),
        method,
    ]))
}

/// A service id as `findDefinition(string $id)` coerces it.
fn service_id(value: &Value) -> Result<String> {
    value
        .to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
        .ok_or_else(|| {
            type_error(format!(
                "Symfony\\Component\\DependencyInjection\\ContainerBuilder::findDefinition(): Argument #1 ($id) must be of type string, {} given",
                value.value_name()
            ))
        })
}

/// The argument of `array_flip()`.
fn flip_argument(value: &Value) -> Result<PhpArray> {
    match value {
        Value::Array(a) => Ok(a.clone()),
        v => Err(type_error(format!(
            "array_flip(): Argument #1 ($array) must be of type array, {} given",
            v.value_name()
        ))),
    }
}

/// `'on'.preg_replace_callback(['/(?<=\b|_)[a-z]/i', '/[^a-z0-9]/i'],
/// strtoupper, $event)` with the non-alphanumerics then removed: each
/// letter that starts a word or follows `_` is upper-cased.
fn listener_method(event: &[u8]) -> String {
    let is_word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut method = String::from("on");
    for (i, &c) in event.iter().enumerate() {
        if c.is_ascii_alphabetic() {
            let starts_word = i
                .checked_sub(1)
                .is_none_or(|p| !is_word(event[p]) || event[p] == b'_');
            method.push(char::from(if starts_word {
                c.to_ascii_uppercase()
            } else {
                c
            }));
        } else if c.is_ascii_digit() {
            method.push(char::from(c));
        }
    }
    method
}

/// A parameter type, as `\ReflectionParameter::getType()` reflects it.
enum ReflectedType {
    /// A `\ReflectionNamedType` (`Foo`, `?Foo`, `Foo|null`): its name.
    Named(String),
    /// A `\ReflectionUnionType`: each member's name, `None` for a member
    /// that is an intersection.
    Union(Vec<Option<String>>),
    /// A `\ReflectionIntersectionType`.
    Intersection,
}

/// Splits `text` on `|` outside parentheses.
fn split_union(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (i, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '|' if depth == 0 => {
                parts.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

fn type_name(name: &str) -> String {
    name.trim().trim_start_matches('\\').to_string()
}

/// The reflection of a type as PHP prints it.
fn reflect_type(type_: &str) -> ReflectedType {
    let type_ = type_.trim();
    if let Some(name) = type_.strip_prefix('?') {
        return ReflectedType::Named(type_name(name));
    }
    let parts = split_union(type_);
    if parts.len() == 1 {
        if type_.contains('&') {
            return ReflectedType::Intersection;
        }
        return ReflectedType::Named(type_name(type_));
    }
    let is_null = |p: &&str| p.trim().eq_ignore_ascii_case("null");
    if parts.len() == 2
        && parts.iter().any(is_null)
        && let Some(other) = parts.iter().find(|p| !is_null(p))
        && !other.contains('&')
    {
        return ReflectedType::Named(type_name(other));
    }
    ReflectedType::Union(
        parts
            .iter()
            .map(|p| (!p.contains('&')).then(|| type_name(p)))
            .collect(),
    )
}

fn is_builtin(name: &str) -> bool {
    BUILTIN.iter().any(|b| b.eq_ignore_ascii_case(name))
}

/// `ExtractingEventDispatcher`: the `[$eventName, $method, $priority]`
/// listeners `addSubscriber()` adds for the subscriber class, after its
/// `getSubscribedEvents()` keys went through the event aliases.
fn extract_listeners(
    registry: &Arc<ClassRegistry>,
    class: &ClassMetadata,
    aliases: &PhpArray,
) -> Result<Vec<(PhpString, Value, i64)>> {
    let subscribed = registry
        .find_method(class, "getSubscribedEvents")
        .and_then(|(_, m)| match m.implementation {
            Some(implementation) => Some(implementation.call(&PhpArray::new())),
            None => m.returns.map(Ok),
        });
    let subscribed = match subscribed {
        Some(Ok(Value::Array(events))) => events,
        Some(Ok(other)) => {
            return Err(type_error(format!(
                "{}::getSubscribedEvents(): Return value must be of type array, {} returned",
                class.name,
                other.value_name()
            )));
        }
        Some(Err(error)) => return Err(error),
        None => {
            return Err(Error::logic(format!(
                "Calling \"{}::getSubscribedEvents()\" needs PHP code to run, which this build-time port does not do; the class metadata must give its return value.",
                class.name
            )));
        }
    };

    // ExtractingEventDispatcher::getSubscribedEvents()
    let mut events = PhpArray::new();
    for (event_name, params) in subscribed.iter() {
        let event_name = Value::from(event_name.clone());
        let name = offset_get(aliases, &event_name)?
            .cloned()
            .unwrap_or(event_name);
        let Some(key) = Key::from_value(&name) else {
            return Err(type_error(format!(
                "Cannot access offset of type {} on array",
                name.debug_type()
            )));
        };
        events.insert(key, params.clone());
    }

    // EventDispatcher::addSubscriber()
    let mut listeners = Vec::new();
    for (event_name, params) in events.iter() {
        let event_name = Value::from(event_name.clone())
            .to_php_string()
            .unwrap_or_default();
        match params {
            Value::String(_) => listeners.push((event_name, params.clone(), 0)),
            Value::Array(params) => {
                if let Some(method @ Value::String(_)) = params.get(&Key::Int(0)) {
                    let priority = priority(offset_get(params, &Value::Int(1))?)?;
                    listeners.push((event_name, method.clone(), priority));
                } else {
                    for listener in params.values() {
                        let (method, priority) = match listener {
                            Value::Array(listener) => (
                                listener.get(&Key::Int(0)).cloned().unwrap_or(Value::Null),
                                priority(offset_get(listener, &Value::Int(1))?)?,
                            ),
                            // `$listener[0]` and `$listener[1]` of a string are
                            // its first two characters.
                            Value::String(s) => {
                                let bytes = s.as_bytes();
                                let method = Value::from(PhpString::from(
                                    bytes.first().map_or_else(Vec::new, |b| vec![*b]),
                                ));
                                let given =
                                    bytes.get(1).map(|b| Value::from(PhpString::from(vec![*b])));
                                (method, priority(given.as_ref())?)
                            }
                            _ => (Value::Null, 0),
                        };
                        listeners.push((event_name.clone(), method, priority));
                    }
                }
            }
            // `foreach` over a scalar adds nothing.
            _ => {}
        }
    }
    Ok(listeners)
}

/// The `int $priority` of `ExtractingEventDispatcher::addListener()`,
/// coerced as PHP's coercive mode does; `0` when not given.
fn priority(value: Option<&Value>) -> Result<i64> {
    let error = |v: &Value| {
        type_error(format!(
            "{EXTRACTING_EVENT_DISPATCHER}::addListener(): Argument #3 ($priority) must be of type int, {} given",
            v.value_name()
        ))
    };
    match value {
        None => Ok(0),
        Some(Value::Int(i)) => Ok(*i),
        Some(Value::Bool(b)) => Ok(i64::from(*b)),
        #[expect(
            clippy::cast_possible_truncation,
            reason = "PHP truncates a float with a fractional part (deprecated)"
        )]
        Some(Value::Float(f)) if f.is_finite() && f.abs() < 9.2e18 => Ok(f.trunc() as i64),
        Some(v @ Value::String(s)) => {
            let text = s.to_string_lossy();
            let text = text.trim();
            if let Ok(i) = text.parse::<i64>() {
                return Ok(i);
            }
            match text.parse::<f64>() {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "an integral numeric string in range"
                )]
                Ok(f) if f.is_finite() && f.fract() == 0.0 && f.abs() < 9.2e18 => Ok(f as i64),
                _ => Err(error(v)),
            }
        }
        Some(v) => Err(error(v)),
    }
}
