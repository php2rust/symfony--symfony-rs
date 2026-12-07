//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\object_mapper.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/object_mapper.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service, tagged_locator,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(
        Some("object_mapper.metadata_factory"),
        Some("Symfony\\Component\\ObjectMapper\\Metadata\\ReflectionObjectMapperMetadataFactory"),
    )?;
    services.alias(
        "Symfony\\Component\\ObjectMapper\\Metadata\\ObjectMapperMetadataFactoryInterface",
        "object_mapper.metadata_factory",
    )?;
    services
        .set(Some("object_mapper.metadata_factory.reverse_class"), Some("Symfony\\Component\\ObjectMapper\\Metadata\\ReverseClassObjectMapperMetadataFactory"))?
        .decorate(Some("object_mapper.metadata_factory"), None, 0, InvalidBehavior::Exception)?
        .args(php_array![service(".inner"), abstract_arg("class_map")])?;
    services
        .set(
            Some("object_mapper"),
            Some("Symfony\\Component\\ObjectMapper\\ObjectMapper"),
        )?
        .args(php_array![
            service("object_mapper.metadata_factory"),
            service("property_accessor").ignore_on_invalid(),
            tagged_locator(
                "object_mapper.transform_callable",
                None,
                PhpArray::new(),
                true
            ),
            tagged_locator(
                "object_mapper.condition_callable",
                None,
                PhpArray::new(),
                true
            ),
        ])?;
    services.alias(
        "Symfony\\Component\\ObjectMapper\\ObjectMapperInterface",
        "object_mapper",
    )?;

    Ok(())
}
