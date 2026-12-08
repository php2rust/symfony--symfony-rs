//! Port of Symfony\Component\Cache\DependencyInjection\CacheCollectorPass.php:
//! wraps each cache pool in a traceable adapter and adds it to the
//! `data_collector.cache` profiler collector.
//!
//! `is_subclass_of($class, TagAwareAdapterInterface::class)` asks the
//! container's class registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache DependencyInjection/CacheCollectorPass.php

use php_value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{
    ContainerBuilder, Definition, InvalidBehavior, Reference, Result,
};

use super::{attribute, first_attributes};

const TAG_AWARE_ADAPTER_INTERFACE: &str =
    "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapterInterface";
const TRACEABLE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\TraceableAdapter";
const TRACEABLE_TAG_AWARE_ADAPTER: &str =
    "Symfony\\Component\\Cache\\Adapter\\TraceableTagAwareAdapter";

/// `class CacheCollectorPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CacheCollectorPass;

impl CacheCollectorPass {
    /// `CacheCollectorPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Cache\\DependencyInjection\\CacheCollectorPass";

    /// `new CacheCollectorPass()`.
    pub const fn new() -> Self {
        Self
    }

    /// `addToCollector($id, $name, $container)`.
    fn add_to_collector(id: &str, name: Value, container: &mut ContainerBuilder) -> Result<()> {
        let definition = container.get_definition(id)?;
        if definition.is_abstract() {
            return Ok(());
        }

        let collector_definition = container.get_definition("data_collector.cache")?;
        let tag_aware = definition.class().is_some_and(|class| {
            let registry = container.class_registry();
            !class.eq_ignore_ascii_case(TAG_AWARE_ADAPTER_INTERFACE)
                && registry.is_a(&class, TAG_AWARE_ADAPTER_INTERFACE)
        });
        let recorder = Definition::new(
            Some(if tag_aware {
                TRACEABLE_TAG_AWARE_ADAPTER
            } else {
                TRACEABLE_ADAPTER
            }),
            PhpArray::new(),
        );
        recorder.set_tags(definition.tags());
        recorder.set_public(definition.is_public());
        let inner_id = format!("{id}.recorder_inner");
        recorder.set_arguments(PhpArray::list([
            Value::from(Reference::new(&inner_id)),
            Value::from(Reference::with_behavior(
                "profiler.is_disabled_state_checker",
                InvalidBehavior::Ignore,
            )),
        ]));

        for call in definition.method_calls().values() {
            let Some(call) = call.as_array() else {
                continue;
            };
            let method = call.get(&Key::Int(0)).and_then(Value::as_string);
            if method.is_none_or(|m| m.as_bytes() != b"setCallbackWrapper") {
                continue;
            }
            let wrapper = call
                .get(&Key::Int(1))
                .and_then(Value::as_array)
                .and_then(|args| args.get(&Key::Int(0)))
                .and_then(Definition::from_value);
            let Some(wrapper) = wrapper else {
                continue;
            };
            let Some(callable) = wrapper
                .arguments()
                .get(&Key::Int(2))
                .and_then(Definition::from_value)
            else {
                continue;
            };
            // `[new Reference($id), 'setCallbackWrapper'] == $factory`.
            if is_callback_wrapper_factory(&callable.factory(), id) {
                callable.set_factory(Value::Array(PhpArray::list([
                    Value::from(Reference::new(&inner_id)),
                    Value::from("setCallbackWrapper"),
                ])));
            }
        }

        definition.set_tags(PhpArray::new());
        definition.set_public(false);

        container.set_definition(&inner_id, definition)?;
        container.set_definition(id, recorder)?;

        // Tell the collector to add the new instance
        collector_definition.add_method_call(
            "addInstance",
            PhpArray::list([name, Value::from(Reference::new(id))]),
            false,
        )?;
        Ok(())
    }
}

/// `[new Reference($id), 'setCallbackWrapper'] == $factory`: a two-entry
/// list of an equal reference and the method name.
fn is_callback_wrapper_factory(factory: &Value, id: &str) -> bool {
    let Some(factory) = factory.as_array() else {
        return false;
    };
    let expected = Reference::new(id);
    factory.len() == 2
        && factory
            .get(&Key::Int(0))
            .and_then(Reference::from_value)
            .is_some_and(|r| *r == expected)
        && factory
            .get(&Key::Int(1))
            .and_then(Value::as_string)
            .is_some_and(|m| m.as_bytes() == b"setCallbackWrapper")
}

impl CompilerPassInterface for CacheCollectorPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("data_collector.cache") {
            return Ok(());
        }

        let tagged = container.find_tagged_service_ids("cache.pool", false)?;
        for (id, attributes) in tagged.iter() {
            // `addToCollector(string $id, string $name, ...)`: a scalar name
            // is coerced to a string.
            let pool_name = attribute(&first_attributes(attributes), "name")
                .and_then(|name| name.to_php_string())
                .map_or_else(|| Value::from(id), Value::String);

            Self::add_to_collector(id, pool_name, container)?;
        }
        Ok(())
    }
}
