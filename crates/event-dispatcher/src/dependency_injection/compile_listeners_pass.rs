//! Port of Symfony\Component\EventDispatcher\DependencyInjection\CompileListenersPass.php:
//! turns the `addListener` calls of a dispatcher into the map a
//! `CompiledEventDispatcher` takes.
//!
//! This pass runs last, so that the passes reading those calls still find
//! them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/event-dispatcher DependencyInjection/CompileListenersPass.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::argument::{ServiceClosureArgument, ServiceLocatorArgument};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};

use super::EVENT_DISPATCHER;
use crate::CompiledEventDispatcher;

/// `CompileListenersPass`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CompileListenersPass;

impl CompileListenersPass {
    /// `CompileListenersPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\EventDispatcher\\DependencyInjection\\CompileListenersPass";
}

impl CompilerPassInterface for CompileListenersPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let tagged = container.find_tagged_service_ids("event_dispatcher.dispatcher", false)?;
        for id in tagged.keys() {
            let definition = container.get_definition(id)?;
            if definition.is_abstract() {
                continue;
            }
            let Some(dispatcher) = decorated_dispatcher(container, id, &definition)? else {
                continue;
            };
            if !dispatcher.arguments().is_empty() {
                continue;
            }
            let class = match dispatcher.class() {
                Some(class) if !class.is_empty() => container
                    .get_parameter_bag()
                    .resolve_value(&Value::from(class), &[])?,
                _ => Value::Null,
            };
            if class != Value::from(EVENT_DISPATCHER) {
                continue;
            }

            let (listeners, references) = match listeners_of(&definition.method_calls()) {
                Ok(found) => found,
                Err(reason) => {
                    container.log(
                        Self::CLASS,
                        &format!("Not compiling the listeners of \"{id}\": {reason}"),
                    )?;
                    continue;
                }
            };
            if listeners.is_empty() {
                continue;
            }

            dispatcher.set_class(Some(CompiledEventDispatcher::CLASS));
            dispatcher.set_arguments(PhpArray::list([
                Value::Array(listeners),
                ServiceLocatorArgument::new(references).to_value(),
            ]));
            definition.set_method_calls(&PhpArray::new())?;
        }
        Ok(())
    }
}

/// The dispatcher the listeners belong to: when a decorator took the id
/// over, the one it decorates. `None` when it cannot be compiled.
fn decorated_dispatcher(
    container: &mut ContainerBuilder,
    id: &str,
    definition: &Definition,
) -> Result<Option<Definition>> {
    let mut dispatcher = definition.clone();
    while let Some(inner_id) = dispatcher.inner_service_id() {
        if !container.has_definition(&inner_id) {
            return Ok(None);
        }
        dispatcher = container.get_definition(&inner_id)?;
        if let Some(call) = dispatcher.method_calls().values().next() {
            container.log(
                CompileListenersPass::CLASS,
                &format!(
                    "Not compiling the listeners of \"{id}\": \"{}()\" is called on \"{inner_id}\".",
                    method_of(call)
                ),
            )?;
            return Ok(None);
        }
    }
    Ok(Some(dispatcher))
}

/// `$call[0]`.
fn method_of(call: &Value) -> String {
    call.as_array()
        .and_then(|call| call.get(&Key::Int(0)))
        .and_then(Value::to_php_string)
        .map_or_default(|method| method.to_string_lossy().into_owned())
}

/// The listener ids and methods by event, then by descending priority, and
/// the references to the services; or why the calls cannot be compiled.
fn listeners_of(calls: &PhpArray) -> std::result::Result<(PhpArray, PhpArray), String> {
    /// The listeners of one priority.
    type Bucket = (i64, Vec<Value>);
    let mut events: Vec<(Key, Vec<Bucket>)> = Vec::new();
    let mut references = PhpArray::new();

    for call in calls.values() {
        let method = method_of(call);
        if method != "addListener" {
            return Err(format!("\"{method}()\" is called on it."));
        }
        let arguments = call
            .as_array()
            .and_then(|call| call.get(&Key::Int(1)))
            .and_then(Value::as_array);
        let argument = |i: i64| arguments.and_then(|arguments| arguments.get(&Key::Int(i)));

        let service = argument(1).and_then(Value::as_array).and_then(|listener| {
            let reference = ServiceClosureArgument::from_value(listener.get(&Key::Int(0))?)?;
            let method = listener.get(&Key::Int(1))?;
            matches!(method, Value::String(_)).then(|| (reference.value(), method.clone()))
        });
        let (Some(Value::String(event_name)), Some((reference, method))) = (argument(0), service)
        else {
            return Err("one of them is not a lazy service.".to_owned());
        };

        let id = Value::String(reference.to_php_string_or_stringable().unwrap_or_default());
        references.insert(Key::from_value(&id).unwrap_or(Key::Int(0)), reference);

        let event = Key::from_value(&Value::String(event_name.clone())).unwrap_or(Key::Int(0));
        let priority = match argument(2) {
            Some(Value::Int(priority)) => *priority,
            _ => 0,
        };
        let index = events
            .iter()
            .position(|(name, _)| *name == event)
            .unwrap_or_else(|| {
                events.push((event, Vec::new()));
                events.len() - 1
            });
        let buckets = &mut events[index].1;
        let listener = Value::Array(PhpArray::list([id, method]));
        match buckets.iter_mut().find(|(p, _)| *p == priority) {
            Some((_, listeners)) => listeners.push(listener),
            None => buckets.push((priority, vec![listener])),
        }
    }

    let listeners = events
        .into_iter()
        .map(|(event, mut buckets)| {
            // krsort($byPriority)
            buckets.sort_by_key(|(priority, _)| std::cmp::Reverse(*priority));
            let by_priority: PhpArray = buckets
                .into_iter()
                .map(|(priority, listeners)| {
                    (Key::Int(priority), Value::Array(PhpArray::list(listeners)))
                })
                .collect();
            (event, Value::Array(by_priority))
        })
        .collect();
    Ok((listeners, references))
}
