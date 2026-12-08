//! Port of Symfony\Bundle\TwigBundle\DependencyInjection\Compiler\AttributeExtensionPass.php:
//! registers an `AttributeExtension` for each service that declares Twig
//! callables with `#[AsTwigFilter]`, `#[AsTwigFunction]` or
//! `#[AsTwigTest]`.
//!
//! The method's declaring class is asked of the container's class
//! registry: `implementsInterface()` and `isSubclassOf()` are its
//! `is_a()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle DependencyInjection/Compiler/AttributeExtensionPass.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::{AttributeMetadata, ClassRegistry, Reflector};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::container_builder::{
    AttributeConfigurator, AttributeConfiguratorReflector,
};
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, Result};

const TAG: &str = "twig.attribute_extension";

/// `AbstractExtension::class`.
const ABSTRACT_EXTENSION: &str = "Twig\\Extension\\AbstractExtension";
/// `AttributeExtension::class`.
const ATTRIBUTE_EXTENSION: &str = "Twig\\Extension\\AttributeExtension";
/// `ExtensionInterface::class`.
const EXTENSION_INTERFACE: &str = "Twig\\Extension\\ExtensionInterface";

/// `final class AttributeExtensionPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Default)]
pub struct AttributeExtensionPass;

impl AttributeExtensionPass {
    /// `AttributeExtensionPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\TwigBundle\\DependencyInjection\\Compiler\\AttributeExtensionPass";

    /// `new AttributeExtensionPass()`.
    pub const fn new() -> Self {
        Self
    }

    /// `autoconfigureFromAttribute($definition, $attribute, $reflector)`:
    /// tags the service, and as a runtime when the method is not static.
    /// A class that is already a Twig extension is refused.
    pub fn autoconfigure_from_attribute(
        registry: &ClassRegistry,
        definition: &Definition,
        attribute: &AttributeMetadata,
        reflector: &Reflector,
    ) -> Result<()> {
        let Reflector::Method { class, method } = reflector else {
            return Ok(());
        };
        if registry.is_a(&class.name, EXTENSION_INTERFACE) {
            if registry.is_a(&class.name, ABSTRACT_EXTENSION) && class.name != ABSTRACT_EXTENSION {
                return Err(Error::logic(format!(
                    "The class \"{}\" cannot extend \"{ABSTRACT_EXTENSION}\" and use the \"#[{}]\" attribute on method \"{}()\", choose one or the other.",
                    class.name, attribute.class, method.name
                )));
            }
            return Err(Error::logic(format!(
                "The class \"{}\" cannot implement \"{EXTENSION_INTERFACE}\" and use the \"#[{}]\" attribute on method \"{}()\", choose one or the other.",
                class.name, attribute.class, method.name
            )));
        }

        definition.add_tag(TAG, PhpArray::new());

        // The service must be tagged as a runtime to call non-static methods
        if !method.is_static {
            definition.add_tag("twig.runtime", PhpArray::new());
        }
        Ok(())
    }

    /// `AttributeExtensionPass::autoconfigureFromAttribute(...)` as an
    /// attribute configurator, with the registry it asks; its third
    /// parameter is a `\ReflectionMethod`.
    pub fn configurator(
        registry: Arc<ClassRegistry>,
    ) -> (AttributeConfigurator, AttributeConfiguratorReflector) {
        (
            Arc::new(move |definition, attribute, reflector| {
                Self::autoconfigure_from_attribute(&registry, definition, attribute, reflector)
            }),
            AttributeConfiguratorReflector::Typed(vec!["ReflectionMethod".to_owned()]),
        )
    }
}

impl CompilerPassInterface for AttributeExtensionPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        for id in container.find_tagged_service_ids(TAG, true)?.keys() {
            let class = container.get_definition(id)?.class();
            container
                .register(&format!(".twig.extension.{id}"), Some(ATTRIBUTE_EXTENSION))?
                .set_arguments(PhpArray::list([class.map_or(Value::Null, Value::from)]))
                .add_tag("twig.extension", PhpArray::new());
        }
        Ok(())
    }
}
