//! Port of Symfony\Bundle\FrameworkBundle\Command\BuildDebugContainerTrait.php:
//! the container builder of the debug commands, built again from the
//! kernel.
//!
//! The container is always built again as when the dumped one is not
//! fresh: the bundles are initialized again, the container is built and
//! compiled without the removing passes. A Rust `ContainerBuilder` has no
//! serialized form, so the `.ser` file that `ContainerBuilderDebugDumpPass`
//! writes next to the XML dump does not exist. When upstream would read
//! it (a debug kernel whose dump is fresh), the built container is given
//! what that file holds instead: the definitions and aliases with their
//! env placeholders written back as `%env(NAME)%`, and the parameters so
//! written in a new `EnvPlaceholderParameterBag`. The
//! builder is the same as the one the dump pass saw: the pass is the last
//! one before the removing passes, which are not run here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/BuildDebugContainerTrait.php

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::config_cache::{ConfigCache, ConfigCacheInterface};
use symfony_console::exception::{ConsoleError, Result};
use symfony_dependency_injection::compiler::{CompilerPassInterface, ResolveEnvPlaceholdersPass};
use symfony_dependency_injection::container_builder::{ContainerBuilder, EnvFormat};
use symfony_dependency_injection::loader::{SharedContainer, lock};
use symfony_dependency_injection::parameter_bag::{ParameterBag, escape_value, unescape_value};
use symfony_http_kernel::kernel::KernelInterface;

use super::di_error;
use crate::dependency_injection::compiler::ContainerBuilderDebugDumpPass;

/// `trait BuildDebugContainerTrait`: its `$container`.
#[derive(Default)]
pub struct BuildDebugContainer {
    container: Option<SharedContainer>,
}

impl std::fmt::Debug for BuildDebugContainer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BuildDebugContainer")
            .field("built", &self.container.is_some())
            .finish()
    }
}

/// PHP's `\Error` for a kernel method that `kernel` does not have.
fn undefined_method(method: &str) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new(
        "Error",
        format!("Call to undefined method {method}()"),
        0,
    ))
}

impl BuildDebugContainer {
    /// `getContainerBuilder($kernel)`: the container builder, built and
    /// compiled once (`initializeBundles()`, `buildContainer()`, no
    /// removing passes, `compile()`).
    pub fn get_container_builder(
        &mut self,
        kernel: &dyn KernelInterface,
    ) -> Result<SharedContainer> {
        if let Some(container) = &self.container {
            return Ok(container.clone());
        }

        let dumped = is_dump_fresh(kernel)?;

        kernel
            .initialize_bundles()
            .ok_or_else(|| undefined_method("initializeBundles"))?
            .map_err(|e| di_error(&e))?;
        let container = kernel
            .build_container()
            .ok_or_else(|| undefined_method("buildContainer"))?
            .map_err(|e| di_error(&e))?;
        {
            let mut builder = lock(&container);
            builder
                .get_compiler_pass_config()
                .set_removing_passes(Vec::new());
            builder
                .get_compiler_pass_config()
                .set_after_removing_passes(Vec::new());
            builder.compile(false).map_err(|e| di_error(&e))?;
            if dumped {
                as_serialized_dump(&mut builder).map_err(|e| di_error(&e))?;
                unescape_parameters(&mut builder).map_err(|e| di_error(&e))?;
            }
        }

        self.container = Some(container.clone());
        Ok(container)
    }
}

/// `$kernel->isDebug() ? $kernel->getContainer()->getParameter('debug.container.dump')
/// : false`, and `(new ConfigCache($file, true))->isFresh()`.
pub(super) fn is_dump_fresh(kernel: &dyn KernelInterface) -> Result<bool> {
    if !kernel.is_debug() {
        return Ok(false);
    }
    let container = kernel.get_container().map_err(|e| di_error(&e))?;
    let file = container
        .get_parameter("debug.container.dump")
        .map_err(|e| di_error(&e))?;
    if !file.is_truthy() {
        return Ok(false);
    }
    let file = file
        .to_php_string()
        .map_or_else(Vec::new, |s| s.as_bytes().to_vec());
    ConfigCache::new(&file, true, None, None)
        .is_fresh()
        .map_err(|e| ConsoleError::Thrown(Thrown::new("RuntimeException", e.to_string(), 0)))
}

/// What `ContainerBuilderDebugDumpPass` serializes, given to the builder:
/// `(new ResolveEnvPlaceholdersPass(null))->process($dump)`, then a new
/// `EnvPlaceholderParameterBag` of the parameters, escaped, with their
/// env placeholders as `%env(NAME)%`.
pub(super) fn as_serialized_dump(
    builder: &mut ContainerBuilder,
) -> symfony_dependency_injection::Result<()> {
    ResolveEnvPlaceholdersPass::new(EnvFormat::Placeholder).process(builder)?;

    let all = builder.get_parameter_bag().all().clone();
    let escaped = escape_parameters(&all);
    let parameters =
        builder.resolve_env_placeholders(Value::Array(escaped), &EnvFormat::Placeholder, None)?;
    let parameters = match parameters {
        Value::Array(parameters) => parameters,
        _ => PhpArray::new(),
    };
    *builder.get_parameter_bag_mut() = ParameterBag::env_placeholder(&parameters)?;
    let autoconfiguration = ContainerBuilderDebugDumpPass::get_autoconfiguration(builder);
    builder.set_parameter(
        ContainerBuilderDebugDumpPass::AUTOCONFIGURATION,
        escape_parameters(&autoconfiguration),
    )
}

/// `$parameterBag->add($parameterBag->unescapeValue($dumpedContainer->
/// getParameterBag()->all()))` in the cleared bag.
fn unescape_parameters(builder: &mut ContainerBuilder) -> symfony_dependency_injection::Result<()> {
    let all = Value::Array(builder.get_parameter_bag().all().clone());
    if let Value::Array(parameters) = unescape_value(&all) {
        *builder.get_parameter_bag_mut() = ParameterBag::env_placeholder(&parameters)?;
    }
    Ok(())
}

/// `escapeParameters($parameters)`.
fn escape_parameters(parameters: &PhpArray) -> PhpArray {
    let mut params = PhpArray::new();
    for (k, v) in parameters {
        let value = match v {
            Value::Array(array) => Value::Array(escape_parameters(array)),
            Value::String(_) => escape_value(v),
            other => other.clone(),
        };
        params.insert(k.clone(), value);
    }
    params
}
