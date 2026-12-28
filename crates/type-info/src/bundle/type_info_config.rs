//! The service definitions of `Resources/config/type_info.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info Resources/config/type_info.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, service, service_locator,
};

const REFLECTION_PARAMETER_TYPE_RESOLVER: &str =
    "Symfony\\Component\\TypeInfo\\TypeResolver\\ReflectionParameterTypeResolver";
const REFLECTION_PROPERTY_TYPE_RESOLVER: &str =
    "Symfony\\Component\\TypeInfo\\TypeResolver\\ReflectionPropertyTypeResolver";
const REFLECTION_RETURN_TYPE_RESOLVER: &str =
    "Symfony\\Component\\TypeInfo\\TypeResolver\\ReflectionReturnTypeResolver";
const REFLECTION_TYPE_RESOLVER: &str =
    "Symfony\\Component\\TypeInfo\\TypeResolver\\ReflectionTypeResolver";
const TYPE_CONTEXT_FACTORY: &str = "Symfony\\Component\\TypeInfo\\TypeContext\\TypeContextFactory";
const TYPE_RESOLVER: &str = "Symfony\\Component\\TypeInfo\\TypeResolver\\TypeResolver";
const TYPE_RESOLVER_INTERFACE: &str =
    "Symfony\\Component\\TypeInfo\\TypeResolver\\TypeResolverInterface";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("type_info.type_context_factory"),
            Some(TYPE_CONTEXT_FACTORY),
        )?
        .args(php_array![
            service("type_info.resolver.string").null_on_invalid(),
            PhpArray::new()
        ])?;
    services.set(Some("type_info.resolver"), Some(TYPE_RESOLVER))?.args(php_array![service_locator(php_array!["ReflectionType" => service("type_info.resolver.reflection_type"), "ReflectionParameter" => service("type_info.resolver.reflection_parameter"), "ReflectionProperty" => service("type_info.resolver.reflection_property"), "ReflectionFunctionAbstract" => service("type_info.resolver.reflection_return")])?])?;
    services.alias(TYPE_RESOLVER_INTERFACE, "type_info.resolver")?;
    services
        .set(
            Some("type_info.resolver.reflection_type"),
            Some(REFLECTION_TYPE_RESOLVER),
        )?
        .args(php_array![service("type_info.type_context_factory")])?;
    services
        .set(
            Some("type_info.resolver.reflection_parameter"),
            Some(REFLECTION_PARAMETER_TYPE_RESOLVER),
        )?
        .args(php_array![
            service("type_info.resolver.reflection_type"),
            service("type_info.type_context_factory")
        ])?;
    services
        .set(
            Some("type_info.resolver.reflection_property"),
            Some(REFLECTION_PROPERTY_TYPE_RESOLVER),
        )?
        .args(php_array![
            service("type_info.resolver.reflection_type"),
            service("type_info.type_context_factory")
        ])?;
    services
        .set(
            Some("type_info.resolver.reflection_return"),
            Some(REFLECTION_RETURN_TYPE_RESOLVER),
        )?
        .args(php_array![
            service("type_info.resolver.reflection_type"),
            service("type_info.type_context_factory")
        ])?;

    Ok(())
}
