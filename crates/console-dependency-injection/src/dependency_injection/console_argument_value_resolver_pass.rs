//! Port of Symfony\Component\Console\DependencyInjection\ConsoleArgumentValueResolverPass.php:
//! gathers the services tagged `console.argument_value_resolver` and
//! `console.targeted_value_resolver` into the `console.argument_resolver`
//! service, wrapped in `TraceableValueResolver`s in debug with a
//! stopwatch.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console DependencyInjection/ConsoleArgumentValueResolverPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::argument::{IteratorArgument, ServiceLocatorArgument};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, find_and_sort_tagged_services,
};
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

use crate::id_of;

const TRACEABLE_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\TraceableValueResolver";

/// `ConsoleArgumentValueResolverPass`.
#[derive(Debug, Clone, Default)]
pub struct ConsoleArgumentValueResolverPass;

impl ConsoleArgumentValueResolverPass {
    /// `ConsoleArgumentValueResolverPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Console\\DependencyInjection\\ConsoleArgumentValueResolverPass";

    /// `new ConsoleArgumentValueResolverPass()`.
    pub fn new() -> Self {
        Self
    }
}

/// `new TaggedIteratorArgument($tag, 'name', needsIndexes: true)`.
fn tagged(tag: &str) -> IteratorArgument {
    IteratorArgument::tagged(tag, Some("name"), true, Vec::new(), true)
}

/// Registers `.debug.console.value_resolver.<id>` for each resolver and
/// gives the references to them.
fn traceable(container: &mut ContainerBuilder, resolvers: &PhpArray) -> Result<PhpArray> {
    let mut traced = PhpArray::new();
    for (name, resolver) in resolvers.iter() {
        let id = format!(".debug.console.value_resolver.{}", id_of(resolver));
        traced.insert(name.clone(), Value::from(Reference::new(id.as_str())));
        container
            .register(&id, Some(TRACEABLE_VALUE_RESOLVER))?
            .set_arguments(PhpArray::list([
                resolver.clone(),
                Value::from(Reference::new("debug.stopwatch")),
            ]));
    }
    Ok(traced)
}

impl CompilerPassInterface for ConsoleArgumentValueResolverPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("console.argument_resolver") {
            return Ok(());
        }

        let definitions = container.get_definitions().clone();
        let mut named_resolvers = find_and_sort_tagged_services(
            tagged("console.targeted_value_resolver"),
            container,
            &[],
        )?;
        let resolvers = find_and_sort_tagged_services(
            tagged("console.argument_value_resolver"),
            container,
            &[],
        )?;

        let mut kept = PhpArray::new();
        for (name, resolver) in resolvers.iter() {
            let targeted = definitions
                .get(&id_of(resolver))
                .is_some_and(|d| d.has_tag("console.targeted_value_resolver"));
            if targeted {
                continue;
            }
            kept.insert(name.clone(), resolver.clone());
            if named_resolvers.get(name).is_none_or(Value::is_null) {
                named_resolvers.insert(name.clone(), resolver.clone());
            }
        }
        let mut resolvers = kept;

        if container.get_parameter("kernel.debug")?.is_truthy() && container.has("debug.stopwatch")
        {
            resolvers = traceable(container, &resolvers)?;
            named_resolvers = traceable(container, &named_resolvers)?;
        }

        let definition = container.get_definition("console.argument_resolver")?;
        definition.replace_argument(
            0,
            IteratorArgument::new(PhpArray::list(resolvers.values().cloned())).to_value(),
        )?;
        definition.set_argument(1, ServiceLocatorArgument::new(named_resolvers).to_value());
        Ok(())
    }
}
