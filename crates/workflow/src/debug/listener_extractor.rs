//! Port of Symfony\Component\Workflow\Debug\ListenerExtractor.php.
//!
//! The result is upstream's array: `place__<id>` and
//! `transition__<id>`, then the event name, then a list of summaries
//! (`title`, `file`, and `guardExpressions` for a `GuardListener`).
//! Listeners are Rust code, so `file` is always `null` (PHP gives it only
//! for user-defined functions, through the `FileLinkFormatter`), and an
//! anonymous closure's title is a short form of PHP's
//! `(string) new \ReflectionFunction($closure)`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Debug/ListenerExtractor.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value, php_array};
use symfony_event_dispatcher::{Listener, ListenerIntrospectionInterface};

use crate::definition::Definition;
use crate::exception::{Error, Result};
use crate::transition::Transition;

/// `final class ListenerExtractor` (`@internal`).
#[derive(Clone, Default)]
pub struct ListenerExtractor {
    dispatcher: Option<Arc<dyn ListenerIntrospectionInterface>>,
}

impl std::fmt::Debug for ListenerExtractor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListenerExtractor").finish_non_exhaustive()
    }
}

/// `$array[$key][$sub][] = $value`.
fn push(listeners: &mut PhpArray, key: &str, event_name: &str, summary: PhpArray) {
    let mut by_event = match listeners.get(&Key::from(key)) {
        Some(Value::Array(by_event)) => by_event.clone(),
        _ => PhpArray::new(),
    };
    let mut list = match by_event.get(&Key::from(event_name)) {
        Some(Value::Array(list)) => list.clone(),
        _ => PhpArray::new(),
    };
    let _ = list.push(Value::Array(summary));
    by_event.insert(Key::from(event_name), Value::Array(list));
    listeners.insert(Key::from(key), Value::Array(by_event));
}

impl ListenerExtractor {
    /// `new ListenerExtractor($dispatcher)`.
    pub fn new(dispatcher: Option<Arc<dyn ListenerIntrospectionInterface>>) -> Self {
        Self { dispatcher }
    }

    /// `extractListeners($name, $definition)`.
    ///
    /// # Errors
    ///
    /// The upstream `\LogicException` for a `GuardListener` that listens
    /// to a place event.
    pub fn extract_listeners(&self, name: &str, definition: &Definition) -> Result<PhpArray> {
        let Some(dispatcher) = &self.dispatcher else {
            return Ok(PhpArray::new());
        };

        let mut listeners = PhpArray::new();
        for place in definition.places() {
            let mut event_names = Vec::new();
            for sub_event_name in ["leave", "enter", "entered"] {
                event_names.push(format!("workflow.{sub_event_name}"));
                event_names.push(format!("workflow.{name}.{sub_event_name}"));
                event_names.push(format!("workflow.{name}.{sub_event_name}.{place}"));
            }
            // `getPlaces()` is keyed by name.
            let key = format!("place__{place}");
            for event_name in &event_names {
                for listener in dispatcher.get_listeners(event_name) {
                    push(
                        &mut listeners,
                        &key,
                        event_name,
                        summarize_listener(&listener, None)?,
                    );
                }
            }
        }

        for (transition_id, transition) in definition.get_transitions().iter().enumerate() {
            let mut event_names = Vec::new();
            for sub_event_name in ["guard", "transition", "completed", "announce"] {
                event_names.push(format!("workflow.{sub_event_name}"));
                event_names.push(format!("workflow.{name}.{sub_event_name}"));
                event_names.push(format!(
                    "workflow.{name}.{sub_event_name}.{}",
                    transition.get_name()
                ));
            }
            let key = format!("transition__{transition_id}");
            for event_name in &event_names {
                for listener in dispatcher.get_listeners(event_name) {
                    push(
                        &mut listeners,
                        &key,
                        event_name,
                        summarize_listener(&listener, Some((event_name, transition)))?,
                    );
                }
            }
        }

        Ok(listeners)
    }
}

/// `summarizeListener($callable, $eventName, $transition)`.
fn summarize_listener(
    listener: &Listener,
    event: Option<(&str, &Arc<Transition>)>,
) -> Result<PhpArray> {
    #[cfg_attr(
        not(feature = "security"),
        expect(unused_mut, reason = "only a GuardListener adds guard expressions")
    )]
    let mut extra = PhpArray::new();
    let title = match listener {
        Listener::Closure(closure) => match closure.bound_method() {
            Some((class, method)) => format!("{class}::{method}()"),
            None => "Closure [ <user> function {closure} ]".to_owned(),
        },
        Listener::Function(name, _) => format!("{name}()"),
        Listener::Invokable(object) => format!("{}::__invoke()", object.class()),
        Listener::Method(object, method) => {
            #[cfg(feature = "security")]
            if let Some(guard_listener) = object
                .as_ref()
                .downcast_ref::<crate::event_listener::GuardListener>()
            {
                let Some((event_name, transition)) = event else {
                    return Err(Error::thrown(Thrown::new(
                        "LogicException",
                        "Missing event name or transition.",
                        0,
                    )));
                };
                extra.insert(
                    "guardExpressions",
                    Value::Array(extract_guard_expressions(
                        guard_listener,
                        event_name,
                        transition,
                    )),
                );
            }
            format!("{}::{method}()", object.class())
        }
        Listener::Lazy(..) => {
            return Err(Error::thrown(Thrown::new(
                "RuntimeException",
                "Unknown callable type.",
                0,
            )));
        }
    };
    #[cfg(not(feature = "security"))]
    let _ = event;

    let mut summary = php_array!["title" => title, "file" => Value::Null];
    for (key, value) in extra.iter() {
        summary.insert(key.clone(), value.clone());
    }
    Ok(summary)
}

/// `extractGuardExpressions($listener, $eventName, $transition)`.
#[cfg(feature = "security")]
fn extract_guard_expressions(
    listener: &crate::event_listener::GuardListener,
    event_name: &str,
    transition: &Arc<Transition>,
) -> PhpArray {
    use crate::event_listener::Guard;

    let mut expressions = PhpArray::new();
    let configuration = listener
        .configuration()
        .iter()
        .find(|(name, _)| name == event_name);
    for guard in configuration.map_or(&[][..], |(_, guards)| guards.as_slice()) {
        match guard {
            Guard::Transition(guard) => {
                if !Arc::ptr_eq(guard.get_transition(), transition) {
                    continue;
                }
                let _ = expressions.push(Value::from(guard.get_expression()));
            }
            Guard::Expression(expression) => {
                let _ = expressions.push(Value::from(expression.as_str()));
            }
        }
    }
    expressions
}
