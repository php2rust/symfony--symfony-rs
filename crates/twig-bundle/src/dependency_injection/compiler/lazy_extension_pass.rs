//! Port of Symfony\Bundle\TwigBundle\DependencyInjection\Compiler\LazyExtensionPass.php:
//! makes the extensions of the Twig environment lazy, so that their
//! dependencies are created on first use.
//!
//! Reflection reads the container's class registry. A class is taken to be
//! PHP's own (`isInternal()`) when it has no namespace and no file. The
//! ported Twig is newer than 3.31: `supportsRuntimeExtensions()` is true.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle DependencyInjection/Compiler/LazyExtensionPass.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, Visibility};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

const ABSTRACT_EXTENSION: &str = "Twig\\Extension\\AbstractExtension";
const ATTRIBUTE_EXTENSION: &str = "Twig\\Extension\\AttributeExtension";
const GLOBALS_INTERFACE: &str = "Twig\\Extension\\GlobalsInterface";
const ATTRIBUTES: [&str; 3] = [
    "Twig\\Attribute\\AsTwigFunction",
    "Twig\\Attribute\\AsTwigFilter",
    "Twig\\Attribute\\AsTwigTest",
];

/// The methods of `AbstractExtension` that a class must not declare to be
/// registered this way. (`getFunctions()`, `getFilters()` and `getTests()`
/// may be declared: the ported Twig supports runtime extensions.)
const OTHER_METHODS: [&str; 5] = [
    "getTokenParsers",
    "getNodeVisitors",
    "getOperators",
    "getExpressionParsers",
    "getLastModified",
];

/// `final class LazyExtensionPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Default)]
pub struct LazyExtensionPass;

impl LazyExtensionPass {
    /// `LazyExtensionPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\TwigBundle\\DependencyInjection\\Compiler\\LazyExtensionPass";

    /// `new LazyExtensionPass()`.
    pub const fn new() -> Self {
        Self
    }
}

/// `hasReferences($values)`.
fn has_references<'a>(values: impl IntoIterator<Item = &'a Value>) -> bool {
    values.into_iter().any(|value| {
        Reference::from_value(value).is_some()
            || Definition::from_value(value).is_some()
            || value
                .as_array()
                .is_some_and(|array| has_references(array.values()))
    })
}

/// The class and those it extends.
fn hierarchy(registry: &ClassRegistry, class: &Arc<ClassMetadata>) -> Vec<Arc<ClassMetadata>> {
    let mut hierarchy = vec![Arc::clone(class)];
    let mut parent = class.parent.clone();
    while let Some(class) = parent.as_deref().and_then(|parent| registry.class(parent)) {
        parent.clone_from(&class.parent);
        hierarchy.push(class);
    }
    hierarchy
}

/// `declaresOnlyAttributeCallables($r)`: whether the extension can be
/// registered through `AttributeExtension` and created on first call, like
/// a runtime.
fn declares_only_attribute_callables(registry: &ClassRegistry, class: &Arc<ClassMetadata>) -> bool {
    let is_subclass = |parent: &str| class.name != parent && registry.is_a(&class.name, parent);
    if is_subclass(ATTRIBUTE_EXTENSION) {
        return true;
    }

    if !is_subclass(ABSTRACT_EXTENSION) || registry.is_a(&class.name, GLOBALS_INTERFACE) {
        return false;
    }

    let overrides = |method: &str| {
        registry
            .find_method(class, method)
            .is_some_and(|(declaring, _)| declaring != ABSTRACT_EXTENSION)
    };
    if OTHER_METHODS.into_iter().any(overrides) {
        return false;
    }

    let mut seen: Vec<String> = Vec::new();
    for class in hierarchy(registry, class) {
        for method in &class.methods {
            let name = method.name.to_ascii_lowercase();
            if seen.contains(&name) {
                continue;
            }
            seen.push(name);
            if method.visibility == Visibility::Public
                && method.attributes.iter().any(|attribute| {
                    ATTRIBUTES.iter().any(|name| {
                        attribute
                            .class
                            .trim_start_matches('\\')
                            .eq_ignore_ascii_case(name)
                    })
                })
            {
                return true;
            }
        }
    }
    false
}

impl CompilerPassInterface for LazyExtensionPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("twig") {
            return Ok(());
        }

        let registry = container.class_registry();
        let twig = container.get_definition("twig")?;
        let mut calls = twig.method_calls();
        let keys: Vec<Key> = calls.keys().cloned().collect();

        for key in keys {
            let Some(Value::Array(call)) = calls.get_mut(&key) else {
                continue;
            };
            if !matches!(call.get(&Key::Int(0)), Some(Value::String(method)) if method.as_bytes() == b"addExtension")
            {
                continue;
            }
            let Some(Value::Array(arguments)) = call.get_mut(&Key::Int(1)) else {
                continue;
            };
            let Some(id) = arguments
                .get(&Key::Int(0))
                .and_then(Reference::from_value)
                .map(|reference| reference.id().to_owned())
            else {
                continue;
            };
            if !container.has(&id) {
                continue;
            }

            let definition = container.find_definition(&id)?;

            // Keep the laziness that the service declares, including "lazy: false"
            if definition.is_lazy() || definition.changes().iter().any(|change| change == "lazy") {
                continue;
            }

            let Some(class) =
                container.get_reflection_class(definition.class().as_deref(), false)?
            else {
                continue;
            };

            if declares_only_attribute_callables(&registry, &class) {
                let extension = Definition::new(
                    Some(ATTRIBUTE_EXTENSION),
                    PhpArray::list([Value::from(class.name.as_str())]),
                );
                arguments.insert(Key::Int(0), extension.to_value());
                definition.add_tag("twig.runtime", PhpArray::new());

                continue;
            }

            // An extension that doesn't depend on other services is cheaper to create than a lazy object
            let values = [
                Value::Array(definition.arguments()),
                Value::Array(definition.properties()),
                Value::Array(definition.method_calls()),
                definition.configurator(),
            ];
            if !has_references(&values) {
                continue;
            }

            // Twig identifies extensions by class, so the lazy object must be an instance of the declared class.
            // A factory doesn't guarantee that, and PHP cannot make an object lazy when its class inherits an internal one.
            if definition.factory().is_truthy() {
                continue;
            }

            if hierarchy(&registry, &class)
                .iter()
                .any(|class| class.file.is_none() && !class.name.contains('\\'))
            {
                continue;
            }

            definition.set_lazy(true);
        }

        twig.set_method_calls(&calls)?;
        Ok(())
    }
}
