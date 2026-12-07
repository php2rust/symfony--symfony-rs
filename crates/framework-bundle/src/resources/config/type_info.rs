//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\type_info.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/type_info.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, service, service_locator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    // type context
    services
        .set(
            Some("type_info.type_context_factory"),
            Some("Symfony\\Component\\TypeInfo\\TypeContext\\TypeContextFactory"),
        )?
        .args(php_array![
            service("type_info.resolver.string").null_on_invalid(),
            PhpArray::new(),
        ])?;
    // type resolvers
    services
        .set(
            Some("type_info.resolver"),
            Some("Symfony\\Component\\TypeInfo\\TypeResolver\\TypeResolver"),
        )?
        .args(php_array![service_locator(php_array![
            "ReflectionType" => service("type_info.resolver.reflection_type"),
            "ReflectionParameter" => service("type_info.resolver.reflection_parameter"),
            "ReflectionProperty" => service("type_info.resolver.reflection_property"),
            "ReflectionFunctionAbstract" => service("type_info.resolver.reflection_return"),
        ])?,])?;
    services.alias(
        "Symfony\\Component\\TypeInfo\\TypeResolver\\TypeResolverInterface",
        "type_info.resolver",
    )?;
    services
        .set(
            Some("type_info.resolver.reflection_type"),
            Some("Symfony\\Component\\TypeInfo\\TypeResolver\\ReflectionTypeResolver"),
        )?
        .args(php_array![service("type_info.type_context_factory")])?;
    services
        .set(
            Some("type_info.resolver.reflection_parameter"),
            Some("Symfony\\Component\\TypeInfo\\TypeResolver\\ReflectionParameterTypeResolver"),
        )?
        .args(php_array![
            service("type_info.resolver.reflection_type"),
            service("type_info.type_context_factory"),
        ])?;
    services
        .set(
            Some("type_info.resolver.reflection_property"),
            Some("Symfony\\Component\\TypeInfo\\TypeResolver\\ReflectionPropertyTypeResolver"),
        )?
        .args(php_array![
            service("type_info.resolver.reflection_type"),
            service("type_info.type_context_factory"),
        ])?;
    services
        .set(
            Some("type_info.resolver.reflection_return"),
            Some("Symfony\\Component\\TypeInfo\\TypeResolver\\ReflectionReturnTypeResolver"),
        )?
        .args(php_array![
            service("type_info.resolver.reflection_type"),
            service("type_info.type_context_factory"),
        ])?;

    Ok(())
}
