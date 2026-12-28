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
//! event aliases applied. The `TypeError` of an entry that is not an array
//! has no "called in" suffix.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/event-dispatcher DependencyInjection/RegisterListenersPass.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::compiler::before_after_sorter::{
    BeforeAfterSorter, Constraint, Names, constraint_of, follow_aliases, prefixed_error,
    trigger_alias_deprecation,
};
use symfony_dependency_injection::id_map::IdMap;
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
        let mut calls: Vec<Call> = Vec::new();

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
                let priority = offset_get(&event, &Value::from("priority"))?.cloned();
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
                calls.push(Call {
                    dispatcher: dispatcher_definition,
                    id: id.to_owned(),
                    event: event_name.clone(),
                    method,
                    emitted: priority.clone().unwrap_or(Value::Int(0)),
                    constraint: constraint_of(&event, Names::default()),
                    declared: priority,
                });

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
            for subscribed in &listeners {
                let event_name = subscribed.event.clone();
                for (_, dispatcher_definition) in &dispatcher_definitions {
                    calls.push(Call {
                        dispatcher: dispatcher_definition.clone(),
                        id: id.to_owned(),
                        event: event_name.clone(),
                        method: subscribed.method.clone(),
                        emitted: subscribed.priority.clone().unwrap_or(Value::Int(0)),
                        constraint: subscribed.constraint.clone(),
                        declared: subscribed.priority.clone(),
                    });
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

        add_listener_calls(container, calls)
    }
}

/// An `addListener()` call to write on a dispatcher's definition.
#[derive(Clone)]
struct Call {
    dispatcher: Definition,
    /// The listener's service id.
    id: String,
    event: Value,
    method: Value,
    /// The priority the call gives.
    emitted: Value,
    constraint: Constraint,
    /// The priority the listener declares.
    declared: Option<Value>,
}

impl Call {
    fn method(&self) -> String {
        text(&self.method)
    }
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `addListenerCalls($container, $calls)`.
fn add_listener_calls(container: &mut ContainerBuilder, mut calls: Vec<Call>) -> Result<()> {
    // the calls of each dispatcher and event
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, call) in calls.iter().enumerate() {
        let group = groups.iter_mut().find(|group| {
            let first = &calls[group[0]];
            first.dispatcher.ptr_eq(&call.dispatcher) && text(&first.event) == text(&call.event)
        });
        match group {
            Some(group) => group.push(i),
            None => groups.push(vec![i]),
        }
    }

    for group in groups {
        for (i, call) in sort_by_constraints(container, &calls, &group)?
            .into_iter()
            .enumerate()
        {
            calls[group[i]] = call;
        }
    }

    for call in calls {
        call.dispatcher.add_method_call(
            "addListener",
            PhpArray::list([
                call.event,
                Value::Array(PhpArray::list([
                    ServiceClosureArgument::new(Value::from(Reference::new(&call.id))).to_value(),
                    call.method,
                ])),
                call.emitted,
            ]),
            false,
        )?;
    }
    Ok(())
}

/// Rejects a `service::method` target naming a method the service does not
/// listen to (`checkTargetMethods()`).
///
/// A target whose service part is absent stays ignored: the package
/// declaring it may not be installed. One that is present has to name a
/// real listener, otherwise the constraint would silently do nothing.
fn check_target_methods(
    constraints: &IdMap<Constraint>,
    aliases: &IdMap<Vec<String>>,
    event: &str,
) -> Result<()> {
    for (key, constraint) in constraints.iter() {
        for (direction, targets) in directions(constraint) {
            for target in targets {
                if !aliases.contains_key(target)
                    && let Some((service, method)) = target.rsplit_once("::")
                    && aliases.contains_key(service)
                {
                    return Err(Error::invalid_argument(format!(
                        "Invalid \"{direction}\" constraint on listener \"{key}\": \"{service}\" does not listen to event \"{event}\" with method \"{method}\"."
                    )));
                }
            }
        }
    }
    Ok(())
}

fn directions(constraint: &Constraint) -> [(&'static str, &Vec<String>); 2] {
    [("before", &constraint.before), ("after", &constraint.after)]
}

/// Reorders the calls listening to one event on one dispatcher so that
/// their `before` and `after` constraints are met (`sortByConstraints()`);
/// none when the group has no constraint to apply.
///
/// The run-time order is (priority DESC, insertion ASC), so the constraints
/// are turned into an insertion order. A declared priority is never
/// changed; a listener without one takes the priority its place needs.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, kept in its order"
)]
fn sort_by_constraints(
    container: &mut ContainerBuilder,
    calls: &[Call],
    group: &[usize],
) -> Result<Vec<Call>> {
    if group.iter().all(|&i| calls[i].constraint.is_empty()) {
        return Ok(Vec::new());
    }

    let event = text(&calls[group[0]].event);
    let mut seed = group.to_vec();
    seed.sort_by_key(|&i| std::cmp::Reverse(int(&calls[i].emitted)));

    let mut indexes: IdMap<usize> = IdMap::new();
    let mut priorities: IdMap<Option<i64>> = IdMap::new();
    let mut keys_by_id: IdMap<Vec<String>> = IdMap::new();
    let mut keys_by_class: IdMap<Vec<String>> = IdMap::new();
    let mut constraints: IdMap<Constraint> = IdMap::new();

    for &i in &seed {
        let call = &calls[i];
        let (id, method) = (&call.id, call.method());

        // keys show up in error messages: the service id, then
        // "id::method", then a counter for a repeated method
        let mut key = id.clone();
        let mut n = 0;
        while indexes.contains_key(&key) {
            key = match n {
                0 => format!("{id}::{method}"),
                n => format!("{id}::{method}#{n}"),
            };
            n += 1;
        }

        keys_by_id
            .get_or_insert_with(id, Vec::new)
            .push(key.clone());
        keys_by_id
            .get_or_insert_with(&format!("{id}::{method}"), Vec::new)
            .push(key.clone());
        indexes.insert(key.as_str(), i);
        priorities.insert(key.as_str(), call.declared.as_ref().map(int));

        if !call.constraint.is_empty() {
            constraints.insert(key.as_str(), call.constraint.clone());
        }

        let class = container.get_definition(id)?.class();
        let class = container
            .get_parameter_bag()
            .resolve_value(&class.map_or(Value::Null, Value::from), &[])?;
        let class = text(&class);
        if !class.is_empty() && class != "0" {
            keys_by_class
                .get_or_insert_with(&class, Vec::new)
                .push(key.clone());
            keys_by_class
                .get_or_insert_with(&format!("{class}::{method}"), Vec::new)
                .push(key);
        }
    }

    // a service id always designates its own registrations, whatever class
    // it shares a name with
    let mut aliases = keys_by_id.clone();
    aliases.union(&keys_by_class);

    // a container alias designates the registrations of the service it
    // points to
    for (key, constraint) in constraints.iter() {
        for (direction, targets) in directions(constraint) {
            for target in targets {
                let service = target
                    .rsplit_once("::")
                    .map_or(target.as_str(), |(service, _)| service);
                if !container.has_alias(service) {
                    continue;
                }
                if let Some(&i) = indexes.get(key) {
                    trigger_alias_deprecation(container, service, direction, &calls[i].id)?;
                }

                let id = follow_aliases(container, service)?;
                if id == service {
                    continue;
                }
                let Some(keys) = keys_by_id.get(&id) else {
                    continue;
                };
                aliases.insert(service, keys.clone());
                if let Some(method) = target.strip_prefix(service).filter(|m| !m.is_empty())
                    && let Some(keys) = keys_by_id.get(&format!("{id}{method}"))
                {
                    aliases.insert(target.as_str(), keys.clone());
                }
            }
        }
    }

    check_target_methods(&constraints, &aliases, &event)?;

    let resolved = BeforeAfterSorter::sort_with_priorities(
        &priorities,
        &constraints,
        &aliases,
        Names::default(),
    )
    .map_err(|e| {
        prefixed_error(
            &format!("Cannot order the listeners of event \"{event}\": "),
            e,
        )
    })?;

    let mut sorted = Vec::with_capacity(resolved.len());
    let mut untouched = true;
    for ((key, priority), seed_key) in resolved.iter().zip(priorities.keys()) {
        let Some(&i) = indexes.get(key) else {
            continue;
        };
        let call = &calls[i];
        let priority = Value::Int(*priority);
        untouched = untouched && key == seed_key && priority == call.emitted;
        sorted.push(Call {
            emitted: priority,
            ..call.clone()
        });
    }

    // when nothing moved and no priority changed, leave the calls exactly
    // as they were emitted
    Ok(if untouched { Vec::new() } else { sorted })
}

/// A priority as an integer, to compare it.
fn int(value: &Value) -> i64 {
    match value {
        Value::Int(i) => *i,
        Value::Bool(b) => i64::from(*b),
        #[expect(
            clippy::cast_possible_truncation,
            reason = "PHP truncates a float, as `as` does"
        )]
        Value::Float(f) => *f as i64,
        value => text(value).trim().parse().unwrap_or(0),
    }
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

/// A listener `ExtractingEventDispatcher` records for a subscriber.
struct Subscribed {
    /// The array key: an integer for an integer-like name.
    event: Value,
    method: Value,
    /// `None` when not declared.
    priority: Option<Value>,
    constraint: Constraint,
}

/// `ExtractingEventDispatcher`: the listeners of the subscriber class, after
/// its `getSubscribedEvents()` keys went through the event aliases.
fn extract_listeners(
    registry: &Arc<ClassRegistry>,
    class: &ClassMetadata,
    aliases: &PhpArray,
) -> Result<Vec<Subscribed>> {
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

    // ExtractingEventDispatcher::addSubscriber()
    let mut listeners = Vec::new();
    for (event_name, params) in events.iter() {
        let event = Value::from(event_name.clone());
        match params {
            Value::String(_) => listeners.push(Subscribed {
                event,
                method: params.clone(),
                priority: None,
                constraint: Constraint::default(),
            }),
            Value::Array(params)
                if offset_get(params, &Value::from("method"))?.is_some()
                    || matches!(params.get(&Key::Int(0)), Some(Value::String(_))) =>
            {
                listeners.push(subscribed_listener(event, params)?);
            }
            Value::Array(params) => {
                for listener in params.values() {
                    let Value::Array(listener) = listener else {
                        return Err(type_error(format!(
                            "{EXTRACTING_EVENT_DISPATCHER}::getConstraints(): Argument #1 ($params) must be of type array, {} given",
                            listener.value_name()
                        )));
                    };
                    listeners.push(subscribed_listener(event.clone(), listener)?);
                }
            }
            // `foreach` over a scalar adds nothing.
            _ => {}
        }
    }
    Ok(listeners)
}

/// One listener: `['method' => ..., 'priority' => ..., 'before' => ...,
/// 'after' => ...]` or `[$method, $priority]`.
fn subscribed_listener(event: Value, params: &PhpArray) -> Result<Subscribed> {
    let of = |key: &str, position: i64| -> Result<Option<Value>> {
        Ok(match offset_get(params, &Value::from(key))? {
            Some(value) => Some(value.clone()),
            None => offset_get(params, &Value::Int(position))?.cloned(),
        })
    };
    Ok(Subscribed {
        event,
        method: of("method", 0)?.unwrap_or(Value::Null),
        priority: of("priority", 1)?,
        constraint: constraint_of(params, Names::default()),
    })
}
