//! Port of symfony/json-streamer DependencyInjection/TransformerPass.php.
//!
//! `$class::getValueObjectClassName()` is the static method the class
//! registry has for the class (see [`super::services`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer DependencyInjection/TransformerPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::argument::ServiceLocatorArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Error, Reference, Result};

use super::{PROPERTY_VALUE_TRANSFORMER_INTERFACE, VALUE_OBJECT_TRANSFORMER_INTERFACE};

/// Gives the transformers to the stream reader, the stream writer and
/// the cache warmer.
#[derive(Debug, Clone, Copy, Default)]
pub struct TransformerPass;

impl TransformerPass {
    /// `TransformerPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\JsonStreamer\\DependencyInjection\\TransformerPass";

    /// `new TransformerPass()`.
    pub const fn new() -> Self {
        Self
    }
}

/// `$container->getParameterBag()->resolveValue($definition->getClass())`
/// when it is a string that `is_a()` `interface`.
fn transformer_class(
    container: &ContainerBuilder,
    id: &str,
    tag: &str,
    interface: &str,
) -> Result<String> {
    let class = match container.get_definition(id)?.class() {
        Some(class) => container
            .get_parameter_bag()
            .resolve_value(&Value::from(class.as_str()), &[])?,
        None => Value::Null,
    };
    let class = match class {
        Value::String(class) => Some(class.to_string_lossy().into_owned()),
        _ => None,
    };
    match class {
        Some(class) if container.class_registry().is_a(&class, interface) => Ok(class),
        _ => Err(Error::invalid_argument(format!(
            "The service \"{id}\" tagged \"{tag}\" must implement \"{interface}\"."
        ))),
    }
}

/// `$class::getValueObjectClassName()`.
fn value_object_class_name(container: &ContainerBuilder, class: &str) -> Result<Value> {
    let registry = container.class_registry();
    let method = registry
        .class(class)
        .and_then(|metadata| registry.find_method(&metadata, "getValueObjectClassName"));
    match method {
        Some((_, method)) if method.returns.is_some() => Ok(method.returns.unwrap_or_default()),
        Some((_, method)) if method.implementation.is_some() => method
            .implementation
            .as_ref()
            .map_or_else(|| Ok(Value::Null), |f| f.call(&PhpArray::new())),
        _ => Err(Error::logic(format!(
            "Calling \"{class}::getValueObjectClassName()\" needs PHP code to run, which this build-time port does not do; the class metadata must give what it returns."
        ))),
    }
}

impl CompilerPassInterface for TransformerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("json_streamer.stream_writer") {
            return Ok(());
        }
        let mut map = PhpArray::new();
        let tag = "json_streamer.property_value_transformer";
        for (id, _) in container.find_tagged_service_ids(tag, true)?.iter() {
            transformer_class(container, id, tag, PROPERTY_VALUE_TRANSFORMER_INTERFACE)?;
            map.insert(Key::from(id), Value::from(Reference::new(id)));
        }
        let tag = "json_streamer.value_object_transformer";
        for (id, _) in container.find_tagged_service_ids(tag, true)?.iter() {
            let class = transformer_class(container, id, tag, VALUE_OBJECT_TRANSFORMER_INTERFACE)?;
            let key = value_object_class_name(container, &class)?;
            let key = key.to_php_string().map_or_else(|| Key::from(""), Key::from);
            map.insert(key, Value::from(Reference::new(id)));
        }
        let transformers = Value::from(ServiceLocatorArgument::new(map));
        container
            .get_definition("json_streamer.stream_reader")?
            .replace_argument(0, transformers.clone())?;
        container
            .get_definition("json_streamer.stream_writer")?
            .replace_argument(0, transformers.clone())?;
        let cache_warmer = ".json_streamer.cache_warmer.streamer";
        if container.has_definition(cache_warmer) {
            container
                .get_definition(cache_warmer)?
                .set_argument(7, transformers);
        }
        Ok(())
    }
}
