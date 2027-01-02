//! The `DependencyInjection` namespace: the compiler passes that register
//! tagged listeners and subscribers on an event dispatcher's definition,
//! and the PHP array functions they use; [`EventDispatcherObject`], a
//! dispatcher as a PHP value; and [`register_classes`], what
//! PHP's autoloader knows of this package's classes, for a container's
//! class registry.
//!
//! Upstream: none

mod add_event_aliases_pass;
mod compile_listeners_pass;
mod event_dispatcher_object;
mod register_listeners_pass;
mod value_events;

use std::sync::Arc;

pub use add_event_aliases_pass::AddEventAliasesPass;
pub use compile_listeners_pass::CompileListenersPass;
pub use event_dispatcher_object::{
    CallableObject, EventDispatcherObject, ListenerResolver, callable_of, dispatcher_of,
    full_dispatcher_of, register_listener_resolver, source_of, subscriber_of,
};
use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{PhpArray, Value};
pub use register_listeners_pass::RegisterListenersPass;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata,
};
use symfony_dependency_injection::compiler::Pass;
use symfony_dependency_injection::{Error, ErrorKind, Result};
pub use value_events::{
    CallWithValue, EventConverter, EventReader, ListenWithEvent, ValueEvent,
    register_event_converter, register_event_reader,
};

use crate::attribute::AsEventListener;
use crate::{CompiledEventDispatcher, ScopedEventDispatcher, SubscribedMethod, Subscription};

const EVENT_DISPATCHER: &str = "Symfony\\Component\\EventDispatcher\\EventDispatcher";
const EVENT_DISPATCHER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventDispatcherInterface";
const EVENT_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";
const CONTRACTS_EVENT_DISPATCHER_INTERFACE: &str =
    "Symfony\\Contracts\\EventDispatcher\\EventDispatcherInterface";
const LISTENER_INTROSPECTION_INTERFACE: &str =
    "Symfony\\Contracts\\EventDispatcher\\ListenerIntrospectionInterface";
const SCOPED_EVENT_DISPATCHER: &str = "Symfony\\Component\\EventDispatcher\\ScopedEventDispatcher";
const PSR_EVENT_DISPATCHER_INTERFACE: &str = "Psr\\EventDispatcher\\EventDispatcherInterface";
const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";

/// `#[\Attribute(\Attribute::TARGET_CLASS | \Attribute::TARGET_METHOD |
/// \Attribute::IS_REPEATABLE)]`.
const AS_EVENT_LISTENER_TARGETS: i64 = 1 | 4 | 64;

/// Declares to `registry` this package's classes that a container build
/// uses, as PHP's autoloader finds them: the dispatcher interfaces, the
/// dispatchers, `EventSubscriberInterface`, the three compiler passes
/// (whose constructors give the pass, for `new $class()`) and
/// `#[AsEventListener]` (whose constructor gives the attribute object).
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, kept in its order"
)]
pub fn register_classes(registry: &mut ClassRegistry) {
    registry.add_class(ClassMetadata::interface(PSR_EVENT_DISPATCHER_INTERFACE));
    registry.add_class(
        ClassMetadata::interface(CONTRACTS_EVENT_DISPATCHER_INTERFACE)
            .with_interfaces(&[PSR_EVENT_DISPATCHER_INTERFACE]),
    );
    registry.add_class(ClassMetadata::interface(LISTENER_INTROSPECTION_INTERFACE));
    registry.add_class(
        ClassMetadata::interface(EVENT_DISPATCHER_INTERFACE).with_interfaces(&[
            CONTRACTS_EVENT_DISPATCHER_INTERFACE,
            LISTENER_INTROSPECTION_INTERFACE,
        ]),
    );
    registry.add_class(
        ClassMetadata::class(EVENT_DISPATCHER)
            .with_interfaces(&[EVENT_DISPATCHER_INTERFACE])
            .with_constructor(|_| Ok(EventDispatcherObject::event_dispatcher().into_value())),
    );
    registry.add_class(
        ClassMetadata::class(CompiledEventDispatcher::CLASS)
            .with_interfaces(&[EVENT_DISPATCHER_INTERFACE])
            .with_constructor(|arguments| {
                let argument = |i: i64, name: &str| {
                    arguments
                        .get(&Key::Int(i))
                        .or_else(|| arguments.get(&Key::from(name)))
                        .cloned()
                        .unwrap_or_default()
                };
                Ok(EventDispatcherObject::compiled(
                    &argument(0, "listeners"),
                    argument(1, "locator"),
                )
                .into_value())
            }),
    );
    registry.add_class(
        ClassMetadata::class(SCOPED_EVENT_DISPATCHER)
            .with_parent(EVENT_DISPATCHER)
            .with_constructor(|arguments| {
                let dispatcher = arguments
                    .get(&Key::Int(0))
                    .or_else(|| arguments.get(&Key::from("dispatcher")))
                    .cloned()
                    .unwrap_or_default();
                let Some(inner) = full_dispatcher_of(&dispatcher) else {
                    return Err(type_error(format!(
                        "{SCOPED_EVENT_DISPATCHER}::__construct(): Argument #1 ($dispatcher) must be of type {CONTRACTS_EVENT_DISPATCHER_INTERFACE}&{LISTENER_INTROSPECTION_INTERFACE}, {} given",
                        dispatcher.value_name()
                    )));
                };
                Ok(EventDispatcherObject::full(
                    SCOPED_EVENT_DISPATCHER,
                    Arc::new(ScopedEventDispatcher::new(inner)),
                )
                .with_parents(&[EVENT_DISPATCHER])
                .into_value())
            }),
    );
    registry.add_class(ClassMetadata::interface(EVENT_SUBSCRIBER_INTERFACE));
    if registry.class(COMPILER_PASS_INTERFACE).is_none() {
        registry.add_class(ClassMetadata::interface(COMPILER_PASS_INTERFACE));
    }
    registry.add_class(
        ClassMetadata::class(RegisterListenersPass::CLASS)
            .with_interfaces(&[COMPILER_PASS_INTERFACE])
            .with_constructor(|_| Ok(Pass::new(RegisterListenersPass::new()).to_value())),
    );
    registry.add_class(
        ClassMetadata::class(CompileListenersPass::CLASS)
            .with_interfaces(&[COMPILER_PASS_INTERFACE])
            .with_constructor(|_| Ok(Pass::new(CompileListenersPass).to_value())),
    );
    registry.add_class(
        ClassMetadata::class(AddEventAliasesPass::CLASS)
            .with_interfaces(&[COMPILER_PASS_INTERFACE])
            .with_constructor(|arguments| {
                let array = |i: i64, name: &str| {
                    arguments
                        .get(&Key::Int(i))
                        .or_else(|| arguments.get(&Key::from(name)))
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default()
                };
                let pass = AddEventAliasesPass::new(
                    array(0, "eventAliases"),
                    array(1, "hotPathEvents"),
                    array(2, "noPreloadEvents"),
                );
                Ok(Pass::new(pass).to_value())
            }),
    );
    let mut attribute =
        ClassMetadata::class(AsEventListener::CLASS).with_constructor(|arguments| {
            let attribute = AsEventListener::from_attribute(&AttributeMetadata {
                class: AsEventListener::CLASS.to_string(),
                arguments: arguments.clone(),
            })?;
            Ok(Value::new_object(GenericObject::new(
                AsEventListener::CLASS,
                attribute.to_vars(),
            )))
        });
    attribute.attributes = vec![AttributeMetadata {
        class: "Attribute".to_string(),
        arguments: PhpArray::list([Value::Int(AS_EVENT_LISTENER_TARGETS)]),
    }];
    registry.add_class(attribute);
}

/// Declares to `registry` that `class` is an event subscriber of `events`
/// (its `getSubscribedEvents()`), for `RegisterListenersPass`.
pub fn declare_subscriber(
    registry: &mut ClassRegistry,
    class: &str,
    events: impl IntoIterator<Item = (&'static str, Subscription)>,
) {
    let mut metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone());
    if !metadata
        .interfaces
        .iter()
        .any(|interface| interface == EVENT_SUBSCRIBER_INTERFACE)
    {
        metadata
            .interfaces
            .push(EVENT_SUBSCRIBER_INTERFACE.to_owned());
    }
    // A class that PHP's reflection described has the method without its
    // answer.
    metadata
        .methods
        .retain(|method| !method.name.eq_ignore_ascii_case("getSubscribedEvents"));
    let events = events
        .into_iter()
        .map(|(event, subscription)| (Key::from(event), subscription_value(&subscription)))
        .collect::<PhpArray>();
    registry.add_class(
        metadata.with_method(
            MethodMetadata::public("getSubscribedEvents")
                .with_static(true)
                .with_return_type("array")
                .with_returns(Value::Array(events)),
        ),
    );
}

/// A subscription as PHP's `getSubscribedEvents()` gives it, for the class
/// metadata that `RegisterListenersPass` reads.
pub fn subscription_value(subscription: &Subscription) -> Value {
    let pair = |method: &str, priority: i64| {
        Value::Array(PhpArray::list([Value::from(method), Value::Int(priority)]))
    };
    let keyed = |subscribed: &SubscribedMethod| {
        let mut params = PhpArray::new();
        params.insert("method", Value::from(subscribed.method));
        if let Some(priority) = subscribed.priority {
            params.insert("priority", Value::Int(priority));
        }
        for (key, names) in [("before", &subscribed.before), ("after", &subscribed.after)] {
            if !names.is_empty() {
                params.insert(
                    key,
                    Value::Array(PhpArray::list(names.iter().map(|&name| Value::from(name)))),
                );
            }
        }
        Value::Array(params)
    };
    match subscription {
        Subscription::Method(method) => Value::from(*method),
        Subscription::Prioritized(method, priority) => pair(method, *priority),
        Subscription::Methods(methods) => Value::Array(PhpArray::list(
            methods
                .iter()
                .map(|(method, priority)| pair(method, *priority)),
        )),
        Subscription::Keyed(method) => keyed(method),
        Subscription::KeyedMethods(methods) => {
            Value::Array(PhpArray::list(methods.iter().map(keyed)))
        }
    }
}

fn type_error(message: String) -> Error {
    Error::new(ErrorKind::Other("TypeError".to_string()), message)
}

/// The array a PHP array function's variadic argument must be.
fn as_array_argument(value: &Value, function: &str, position: usize) -> Result<PhpArray> {
    match value {
        Value::Array(a) => Ok(a.clone()),
        v => Err(type_error(format!(
            "{function}(): Argument #{position} must be of type array, {} given",
            v.value_name()
        ))),
    }
}

/// `array_merge($a, $b)`: string keys overwrite in place, integer keys
/// are renumbered after the others.
fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut merged = PhpArray::new();
    for (key, value) in a.iter().chain(b.iter()) {
        match key {
            Key::Int(_) => {
                let _ = merged.push(value.clone());
            }
            key @ Key::Str(_) => merged.insert(key.clone(), value.clone()),
        }
    }
    merged
}

/// `array_values(array_unique($array))`: the first of the values equal
/// as strings, renumbered.
fn array_unique_values(array: &PhpArray) -> Result<PhpArray> {
    let mut seen: Vec<Vec<u8>> = Vec::new();
    let mut unique = PhpArray::new();
    for value in array.values() {
        let text = match value {
            // "Array to string conversion": compared as "Array".
            Value::Array(_) => b"Array".to_vec(),
            v => match v.to_php_string_or_stringable() {
                Some(s) => s.as_bytes().to_vec(),
                None => {
                    return Err(Error::new(
                        ErrorKind::Other("Error".to_string()),
                        format!(
                            "Object of class {} could not be converted to string",
                            v.debug_type()
                        ),
                    ));
                }
            },
        };
        if !seen.contains(&text) {
            seen.push(text);
            let _ = unique.push(value.clone());
        }
    }
    Ok(unique)
}

/// `array_flip($array)`: values that are not strings or integers are
/// skipped ("Can only flip string and integer values, entry skipped").
fn array_flip(array: &PhpArray) -> PhpArray {
    let mut flipped = PhpArray::new();
    for (key, value) in array.iter() {
        if matches!(value, Value::Int(_) | Value::String(_))
            && let Some(k) = Key::from_value(value)
        {
            flipped.insert(k, Value::from(key.clone()));
        }
    }
    flipped
}

/// `$array[$key]` as `isset()` and `??` read it: `None` for a missing or
/// null entry; an array or object key is a `TypeError`.
fn offset_get<'a>(array: &'a PhpArray, key: &Value) -> Result<Option<&'a Value>> {
    let Some(key) = Key::from_value(key) else {
        return Err(type_error(format!(
            "Cannot access offset of type {} in isset or empty",
            key.debug_type()
        )));
    };
    Ok(array.get(&key).filter(|v| !matches!(v, Value::Null)))
}
