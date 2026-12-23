//! `Container::getEnv()` for a booted kernel's container, the compiled
//! `ContainerBuilder` (no container is dumped): the processor of the
//! prefix from the `container.env_var_processors_locator` service, else
//! `new EnvVarProcessor($this)`, as the dumped container's
//! `getDynamicParameter()` reads an `%env()%` parameter.
//!
//! The builder is not locked while a processor runs, since the processor
//! (and the loaders it iterates, `secrets.env_var_loader`...) are services
//! of the builder. The values found go to the builder's env cache, where
//! its own `getEnv()` finds them.
//!
//! Upstream: symfony/dependency-injection Container.php

use std::sync::{Arc, Mutex};

use php_value::Value;

use super::{ContainerBuilder, EnvFormat, with_builder};
use crate::container::{ENV_VAR_PROCESSORS_LOCATOR, EnvProcessor, EnvProcessorObject};
use crate::container_interface::{ContainerInterface, InvalidBehavior};
use crate::container_link::Shared;
use crate::exception::{Error, Result};
use crate::object::downcast;
use crate::service_locator::ServiceLocator;

/// `Call to undefined method {class}::{method}()`.
fn undefined_method(class: &str, method: &str) -> Error {
    Error::new(
        crate::exception::ErrorKind::Other("Error".to_owned()),
        format!("Call to undefined method {class}::{method}()"),
    )
}

/// The env vars whose placeholders `value` holds, as the builder's
/// `resolveEnvPlaceholders()` finds them.
pub(super) fn used_envs(builder: &Mutex<ContainerBuilder>, value: &Value) -> Result<Vec<String>> {
    with_builder(builder, |builder| {
        let escaped = builder.parameter_bag.escape_value(value);
        let mut used = Vec::new();
        builder.resolve_env_placeholders(escaped, &EnvFormat::Placeholder, Some(&mut used))?;
        Ok(used)
    })
}

/// `getEnv($name)` through the env var processors, cached in the
/// builder's env cache.
pub(super) fn get_env(builder: &Mutex<ContainerBuilder>, name: &str) -> Result<Value> {
    let env_name = format!("env({name})");
    let this = with_builder(builder, |guard| {
        if let Some(cached) = guard.env_cache.get(name) {
            return Err(Ok(cached.clone()));
        }
        if guard.resolving.contains(&env_name) {
            return Err(Err(Error::parameter_circular_reference(
                guard.resolving.clone(),
            )));
        }
        Ok(guard.shared.as_ref().and_then(Shared::container))
    });
    let this = match this {
        Ok(this) => this,
        Err(done) => return done,
    };
    if this.is_none() {
        // A builder no kernel shares: its own `getEnv()` reads the env.
        return with_builder(builder, |builder| builder.get_env(name));
    }

    let (mut prefix, local_name, has_prefix) = match name.find(':') {
        Some(i) => (&name[..i], &name[i + 1..], true),
        None => ("string", name, false),
    };
    let Some(processor) = processor(builder, prefix)? else {
        // `new EnvVarProcessor($this)`, which reads `$_ENV` and `$_SERVER`:
        // the builder's own `getEnv()` reads them from the kernel's
        // globals, through the resolver the kernel set.
        return with_builder(builder, |builder| builder.get_env(name));
    };
    if !has_prefix {
        prefix = "";
    }

    with_builder(builder, |builder| builder.resolving.push(env_name.clone()));
    let result = processor.get_env(prefix, local_name, &|n: &str| get_env(builder, n));
    with_builder(builder, |builder| builder.unresolve(&env_name));
    let value = result?;
    with_builder(builder, |builder| {
        builder.env_cache.insert(name, value.clone())
    });
    Ok(value)
}

/// `$processors->has($prefix) ? $processors->get($prefix) : null`, the
/// locator being the `container.env_var_processors_locator` service
/// (none: an empty `ServiceLocator`).
fn processor(
    builder: &Mutex<ContainerBuilder>,
    prefix: &str,
) -> Result<Option<Arc<dyn EnvProcessor>>> {
    if !builder.has(ENV_VAR_PROCESSORS_LOCATOR) {
        return Ok(None);
    }
    let processors = builder
        .get(ENV_VAR_PROCESSORS_LOCATOR, InvalidBehavior::Exception)?
        .unwrap_or_default();
    locator_processor(&processors, prefix)
}

/// `$processors->has($prefix) ? $processors->get($prefix) : null` on the
/// `container.env_var_processors_locator` service `processors`.
pub(super) fn locator_processor(
    processors: &Value,
    prefix: &str,
) -> Result<Option<Arc<dyn EnvProcessor>>> {
    let Some(processors) = downcast::<ServiceLocator>(processors) else {
        return Err(undefined_method(&processors.debug_type(), "has"));
    };
    if !processors.has(prefix) {
        return Ok(None);
    }
    let processor = processors.get(prefix)?;
    match downcast::<EnvProcessorObject>(&processor) {
        Some(p) => Ok(Some(p.processor().clone())),
        None => Err(undefined_method(&processor.debug_type(), "getEnv")),
    }
}
