//! The compiler passes (feature `dependency-injection`), and the classes a
//! container's registry needs to create them by name.
//!
//! Upstream: none

pub mod doc_block_extractor_object;
pub mod extractor_objects;
pub mod extractor_service;
mod property_info_constructor_pass;
mod property_info_pass;
pub mod reflection_extractor_object;
mod remove_property_info_cache_pass;

pub use property_info_constructor_pass::PropertyInfoConstructorPass;
pub use property_info_pass::PropertyInfoPass;
pub use remove_property_info_cache_pass::RemovePropertyInfoCachePass;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::Pass;

const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";

/// Gives `registry` the constructors of [`PropertyInfoPass`],
/// [`PropertyInfoConstructorPass`] and [`RemovePropertyInfoCachePass`], which `FrameworkBundle::build()`
/// creates by class name (`new $class()`), and of the
/// `ReflectionExtractor`, `PhpStanExtractor`, `PhpDocExtractor`,
/// `PropertyInfoExtractor` and `ConstructorExtractor` services. A class the registry already has keeps
/// its metadata.
pub fn register_classes(registry: &mut ClassRegistry) {
    if registry.class(COMPILER_PASS_INTERFACE).is_none() {
        registry.add_class(ClassMetadata::interface(COMPILER_PASS_INTERFACE));
    }
    registry.add_implementation(
        ClassMetadata::class(PropertyInfoPass::CLASS)
            .with_interfaces(&[COMPILER_PASS_INTERFACE])
            .with_file("vendor://symfony/property-info/DependencyInjection/PropertyInfoPass.php")
            .with_constructor(|_| Ok(Pass::new(PropertyInfoPass::new()).to_value())),
    );
    registry.add_implementation(
        ClassMetadata::class(PropertyInfoConstructorPass::CLASS)
            .with_interfaces(&[COMPILER_PASS_INTERFACE])
            .with_file(
                "vendor://symfony/property-info/DependencyInjection/PropertyInfoConstructorPass.php",
            )
            .with_constructor(|_| Ok(Pass::new(PropertyInfoConstructorPass::new()).to_value())),
    );
    registry.add_implementation(
        ClassMetadata::class(RemovePropertyInfoCachePass::CLASS)
            .with_interfaces(&[COMPILER_PASS_INTERFACE])
            .with_file(
                "vendor://symfony/property-info/DependencyInjection/RemovePropertyInfoCachePass.php",
            )
            .with_constructor(|_| Ok(Pass::new(RemovePropertyInfoCachePass::new()).to_value())),
    );
    let extractor = registry
        .class(reflection_extractor_object::CLASS)
        .map_or_else(
            || ClassMetadata::class(reflection_extractor_object::CLASS),
            |c| (*c).clone(),
        )
        .with_constructor(reflection_extractor_object::construct);
    registry.add_class(extractor);
    for (class, construct) in [
        (
            extractor_objects::PROPERTY_INFO_EXTRACTOR,
            extractor_objects::construct_property_info_extractor
                as fn(&php_value::PhpArray) -> php_value::Value,
        ),
        (
            extractor_objects::CONSTRUCTOR_EXTRACTOR,
            extractor_objects::construct_constructor_extractor,
        ),
        (
            doc_block_extractor_object::PHP_STAN_EXTRACTOR,
            doc_block_extractor_object::construct_php_stan_extractor,
        ),
        (
            doc_block_extractor_object::PHP_DOC_EXTRACTOR,
            doc_block_extractor_object::construct_php_doc_extractor,
        ),
    ] {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(move |arguments| Ok(construct(arguments)));
        registry.add_class(metadata);
    }
}
