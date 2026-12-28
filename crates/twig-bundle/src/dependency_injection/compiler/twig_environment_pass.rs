//! Port of Symfony\Bundle\TwigBundle\DependencyInjection\Compiler\TwigEnvironmentPass.php:
//! adds the `twig.extension` services to the environment, by priority,
//! the Twig bridge's first, before the environment's other method calls.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle DependencyInjection/Compiler/TwigEnvironmentPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, find_and_sort_tagged_services,
};
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `class TwigEnvironmentPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Default)]
pub struct TwigEnvironmentPass;

impl TwigEnvironmentPass {
    /// `TwigEnvironmentPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\TwigBundle\\DependencyInjection\\Compiler\\TwigEnvironmentPass";

    /// `new TwigEnvironmentPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for TwigEnvironmentPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("twig") {
            return Ok(());
        }

        let definition = container.get_definition("twig")?;

        // Extensions must always be registered before everything else.
        // For instance, global variable definitions must be registered
        // afterward. If not, the globals from the extensions will never
        // be registered.
        let current_method_calls = definition.method_calls();
        let mut twig_bridge_extensions_method_calls = Vec::new();
        let mut others_extensions_method_calls = Vec::new();
        for extension in find_and_sort_tagged_services("twig.extension", container, &[])?.values() {
            let method_call = Value::Array(PhpArray::list([
                Value::from("addExtension"),
                Value::Array(PhpArray::list([extension.clone()])),
            ]));
            let id =
                Reference::from_value(extension).map_or_else(String::new, |r| r.id().to_owned());
            let extension_class = container.get_definition(&id)?.class();

            if extension_class.is_some_and(|c| c.starts_with("Symfony\\Bridge\\Twig\\Extension")) {
                twig_bridge_extensions_method_calls.push(method_call);
            } else {
                others_extensions_method_calls.push(method_call);
            }
        }

        if !twig_bridge_extensions_method_calls.is_empty()
            || !others_extensions_method_calls.is_empty()
        {
            let calls = PhpArray::list(
                twig_bridge_extensions_method_calls
                    .into_iter()
                    .chain(others_extensions_method_calls)
                    .chain(current_method_calls.values().cloned()),
            );
            definition.set_method_calls(&calls)?;
        }
        Ok(())
    }
}
