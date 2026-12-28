//! Port of Symfony\Component\HttpKernel\DependencyInjection\ControllerArgumentValueResolverPass.php:
//! gives the argument resolver its value resolvers by priority, and the
//! named (targeted) ones as a locator; in debug mode with a stopwatch,
//! each is wrapped in a `TraceableValueResolver`.
//!
//! `class_exists(Stopwatch::class)` asks the container's class registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel DependencyInjection/ControllerArgumentValueResolverPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::argument::{IteratorArgument, ServiceLocatorArgument};
use symfony_dependency_injection::class_metadata::ClassKind;
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, TagName, find_and_sort_tagged_services,
};
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

use crate::traceable_value_resolver;

const STOPWATCH: &str = "Symfony\\Component\\Stopwatch\\Stopwatch";
const VALUE_RESOLVER_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ValueResolverInterface";

/// `class ControllerArgumentValueResolverPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ControllerArgumentValueResolverPass;

impl ControllerArgumentValueResolverPass {
    /// `ControllerArgumentValueResolverPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\DependencyInjection\\ControllerArgumentValueResolverPass";

    /// `new ControllerArgumentValueResolverPass()`.
    pub const fn new() -> Self {
        Self
    }
}

/// `new TaggedIteratorArgument($tag, 'name', needsIndexes: true)`.
fn named(tag: &str) -> TagName {
    TagName::Iterator(IteratorArgument::tagged(
        tag,
        Some("name"),
        true,
        Vec::new(),
        true,
    ))
}

/// `(string) $reference`.
fn id_of(reference: &Value) -> String {
    Reference::from_value(reference).map_or_else(String::new, ToString::to_string)
}

/// Each resolver replaced by a `TraceableValueResolver`, or a
/// `TraceableSourceValueResolver`, around it.
fn traced(container: &mut ContainerBuilder, resolvers: &PhpArray) -> Result<PhpArray> {
    let mut out = PhpArray::new();
    for (name, resolver) in resolvers.iter() {
        let id = format!(".debug.value_resolver.{}", id_of(resolver));
        out.insert(name.clone(), Value::from(Reference::new(&id)));
        container
            .register(&id, Some(VALUE_RESOLVER_INTERFACE))?
            .set_factory(Value::Array(PhpArray::list([
                Value::from(traceable_value_resolver::SOURCE_CLASS),
                Value::from("wrap"),
            ])))
            .set_arguments(PhpArray::list([
                resolver.clone(),
                Value::from(Reference::new("debug.stopwatch")),
            ]));
    }
    Ok(out)
}

impl CompilerPassInterface for ControllerArgumentValueResolverPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("argument_resolver") {
            return Ok(());
        }

        let definitions = container.get_definitions().clone();
        let mut named_resolvers = find_and_sort_tagged_services(
            named("controller.targeted_value_resolver"),
            container,
            &[],
        )?;
        let all_resolvers = find_and_sort_tagged_services(
            named("controller.argument_value_resolver"),
            container,
            &[],
        )?;

        let mut resolvers = PhpArray::new();
        for (name, resolver) in all_resolvers.iter() {
            let targeted = definitions
                .get(&id_of(resolver))
                .is_some_and(|d| d.has_tag("controller.targeted_value_resolver"));
            if targeted {
                continue;
            }
            resolvers.insert(name.clone(), resolver.clone());
            if named_resolvers.get(name).is_none_or(Value::is_null) {
                named_resolvers.insert(name.clone(), resolver.clone());
            }
        }

        let stopwatch_exists = container
            .class_registry()
            .class(STOPWATCH)
            .is_some_and(|c| matches!(c.kind, ClassKind::Class | ClassKind::Enum));
        if container.get_parameter("kernel.debug")?.is_truthy()
            && stopwatch_exists
            && container.has("debug.stopwatch")
        {
            resolvers = traced(container, &resolvers)?;
            named_resolvers = traced(container, &named_resolvers)?;
        }

        container
            .get_definition("argument_resolver")?
            .replace_argument(
                1,
                Value::from(IteratorArgument::new(PhpArray::list(
                    resolvers.values().cloned(),
                ))),
            )?
            .set_argument(2, Value::from(ServiceLocatorArgument::new(named_resolvers)));
        Ok(())
    }
}
