//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php: the end of
//! `load()`: what the container autoconfigures (the
//! interfaces it tags and the attributes it reads).
//!
//! The attribute configurators read the attribute's properties
//! (`get_object_vars()`, `$attribute->name`) from the instance its class's
//! constructor in the class registry makes.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::class_metadata::{AttributeMetadata, Reflector};
use symfony_dependency_injection::container_builder::{
    AttributeConfigurator, AttributeConfiguratorReflector,
};
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};
use symfony_http_kernel::attribute::as_targeted_value_resolver::AsTargetedValueResolver;

use super::Ctx;
use super::php::{Classes, get};

/// `registerForAutoconfiguration($interface)->addTag($tag, $attributes)`.
const INTERFACE_TAGS: &[(&str, &str)] = &[
    (
        "Symfony\\Contracts\\Cache\\CallbackInterface",
        "container.reversible",
    ),
    (
        "Symfony\\Component\\HttpKernel\\Controller\\ValueResolverInterface",
        "controller.argument_value_resolver",
    ),
    (
        "Symfony\\Bundle\\FrameworkBundle\\Controller\\AbstractController",
        "controller.service_arguments",
    ),
    (
        "Symfony\\Component\\HttpKernel\\DataCollector\\DataCollectorInterface",
        "data_collector",
    ),
];

/// The interfaces after `FormTypeInterface` (whose tag has attributes).
const INTERFACE_TAGS_AFTER_FORM_TYPE: &[(&str, &str)] = &[
    (
        "Symfony\\Component\\Form\\FormTypeGuesserInterface",
        "form.type_guesser",
    ),
    (
        "Symfony\\Component\\Form\\FormTypeExtensionInterface",
        "form.type_extension",
    ),
    (
        "Symfony\\Component\\HttpKernel\\CacheClearer\\CacheClearerInterface",
        "kernel.cache_clearer",
    ),
    (
        "Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface",
        "kernel.cache_warmer",
    ),
    (
        "Symfony\\Contracts\\Translation\\LocaleAwareInterface",
        "kernel.locale_aware",
    ),
];

/// An attribute configurator.
pub(super) fn configurator(
    body: impl Fn(&Definition, &AttributeMetadata, &Reflector) -> Result<()> + Send + Sync + 'static,
) -> AttributeConfigurator {
    Arc::new(body)
}

/// The reflector types `\ReflectionClass|\ReflectionMethod`.
fn class_or_method() -> AttributeConfiguratorReflector {
    AttributeConfiguratorReflector::Typed(vec![
        "ReflectionClass".to_owned(),
        "ReflectionMethod".to_owned(),
    ])
}

/// `$attribute->$property` of the attribute's instance.
pub(super) fn property(
    classes: &Classes,
    attribute: &AttributeMetadata,
    name: &str,
) -> Result<Value> {
    Ok(get(&classes.attribute_vars(attribute)?, name).clone())
}

/// `$attribute->name ? ['name' => $attribute->name] : []`.
fn name_tag(classes: &Classes, attribute: &AttributeMetadata) -> Result<PhpArray> {
    let name = property(classes, attribute, "name")?;
    Ok(if name.is_truthy() {
        php_array!["name" => name]
    } else {
        PhpArray::new()
    })
}

/// The `container.excluded` tag with its source.
fn excluded(source: &str) -> PhpArray {
    php_array!["source" => source]
}

/// What `load()` does after the sections: the autoconfiguration.
pub(super) fn register(ctx: &Ctx) {
    let classes = ctx.classes.clone();
    let mut c = ctx.c();
    tag_interfaces(&mut c, INTERFACE_TAGS);
    c.register_for_autoconfiguration("Symfony\\Component\\Form\\FormTypeInterface")
        .add_tag(
            "form.type",
            php_array!["csrf_token_id" => "%.form.type_extension.csrf.token_id%"],
        );
    tag_interfaces(&mut c, INTERFACE_TAGS_AFTER_FORM_TYPE);

    c.register_attribute_for_autoconfiguration(
        "Symfony\\Component\\HttpKernel\\Attribute\\AsController",
        configurator(|definition, _, _| {
            definition.add_tag("controller.service_arguments", PhpArray::new());
            Ok(())
        }),
    );
    c.register_attribute_for_autoconfiguration_with_reflector(
        "Symfony\\Component\\Routing\\Attribute\\Route",
        configurator(|definition, _, _| {
            definition
                .add_tag("controller.service_arguments", PhpArray::new())
                .add_tag("routing.controller", PhpArray::new());
            Ok(())
        }),
        class_or_method(),
    );
    let registry = classes.clone();
    c.register_attribute_for_autoconfiguration(
        AsTargetedValueResolver::CLASS,
        configurator(move |definition, attribute, _| {
            definition.add_tag(
                "controller.targeted_value_resolver",
                name_tag(&registry, attribute)?,
            );
            Ok(())
        }),
    );
    let registry = classes;
    c.register_attribute_for_autoconfiguration(
        "Symfony\\Component\\Console\\Attribute\\AsTargetedValueResolver",
        configurator(move |definition, attribute, _| {
            definition.add_tag(
                "console.targeted_value_resolver",
                name_tag(&registry, attribute)?,
            );
            Ok(())
        }),
    );
    for (class, source, tag) in [
        (
            "Doctrine\\ORM\\Mapping\\Entity",
            "because it's a Doctrine entity",
            true,
        ),
        (
            "Doctrine\\ORM\\Mapping\\Embeddable",
            "because it's a Doctrine embeddable",
            false,
        ),
        (
            "Doctrine\\ORM\\Mapping\\MappedSuperclass",
            "because it's a Doctrine mapped superclass",
            true,
        ),
    ] {
        c.register_attribute_for_autoconfiguration(
            class,
            configurator(move |definition, _, _| {
                definition.add_tag("container.excluded", excluded(source));
                if tag {
                    definition.add_tag("doctrine.orm.entity", PhpArray::new());
                }
                Ok(())
            }),
        );
    }
}

/// `registerForAutoconfiguration($interface)->addTag($tag)` for each.
fn tag_interfaces(container: &mut ContainerBuilder, tags: &[(&str, &str)]) {
    for (interface, tag) in tags {
        container
            .register_for_autoconfiguration(interface)
            .add_tag(tag, PhpArray::new());
    }
}
