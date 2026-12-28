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

use php2rs_compatibility_tools::value::{PhpArray, Value};
pub use property_info_constructor_pass::PropertyInfoConstructorPass;
pub use property_info_pass::PropertyInfoPass;
pub use remove_property_info_cache_pass::RemovePropertyInfoCachePass;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::bundle_support::service::{
    add_class, argument, string_argument, type_error,
};
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::Pass;

use crate::cache_warmer::{PROPERTY_INFO_CACHE_WARMER, PropertyInfoCacheWarmer};

const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";

/// The parameters of `PhpStanExtractor::__construct()`: the bundle gives
/// the last two by name.
fn add_php_stan_constructor(registry: &mut ClassRegistry) {
    let class = doc_block_extractor_object::PHP_STAN_EXTRACTOR;
    let parameters = [
        ("mutatorPrefixes", "?array", Value::Null),
        ("accessorPrefixes", "?array", Value::Null),
        ("arrayMutatorPrefixes", "?array", Value::Null),
        ("allowPrivateAccess", "bool", Value::Bool(true)),
        (
            "stringTypeResolver",
            "?Symfony\\Component\\TypeInfo\\TypeResolver\\StringTypeResolver",
            Value::Null,
        ),
        (
            "typeContextFactory",
            "?Symfony\\Component\\TypeInfo\\TypeContext\\TypeContextFactory",
            Value::Null,
        ),
    ]
    .map(|(name, ty, default)| ParameterMetadata::new(name, Some(ty)).with_default(default));
    if let Some(metadata) = registry.class(class) {
        registry.add_class(
            (*metadata).clone().with_method(
                MethodMetadata::public("__construct").with_parameters(parameters.into()),
            ),
        );
    }
}

/// Gives `registry` the constructors of [`PropertyInfoPass`],
/// [`PropertyInfoConstructorPass`] and [`RemovePropertyInfoCachePass`], which `FrameworkBundle::build()`
/// creates by class name (`new $class()`), and of the
/// `ReflectionExtractor`, `PhpStanExtractor`, `PhpDocExtractor`,
/// `PropertyInfoExtractor`, `ConstructorExtractor`,
/// `PropertyInfoCacheExtractor` and `PropertyInfoCacheWarmer` services. A class the registry already has keeps
/// its metadata.
pub fn register_classes(registry: &mut ClassRegistry) {
    // the cached extractor reads the types of the warmed file
    symfony_cache::cache_warmer::register_exported_types();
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
            extractor_objects::construct_property_info_extractor as fn(&PhpArray) -> Value,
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
    add_php_stan_constructor(registry);
    registry.add_implementation(
        ClassMetadata::class(extractor_objects::PROPERTY_INFO_CACHE_EXTRACTOR).with_constructor(
            |arguments| {
                extractor_objects::construct_property_info_cache_extractor(arguments, |pool| {
                    symfony_cache::dependency_injection::pool_of(pool)
                        .map(symfony_cache::adapter::SharedAdapter)
                })
            },
        ),
    );
    add_class(
        registry,
        PROPERTY_INFO_CACHE_WARMER,
        &[symfony_http_kernel::cache_warmer::CACHE_WARMER_INTERFACE],
        construct_property_info_cache_warmer,
    );
}

/// `new PropertyInfoCacheWarmer($extractor, $classes, $phpArrayFile,
/// $classProviders)`.
fn construct_property_info_cache_warmer(arguments: &PhpArray) -> Result<Value> {
    let extractor = argument(arguments, 0, "extractor");
    let Some(extractor) = extractor_objects::PropertyInfoExtractorObject::of(&extractor) else {
        return Err(type_error(
            PROPERTY_INFO_CACHE_WARMER,
            0,
            "extractor",
            "Symfony\\Component\\PropertyInfo\\PropertyInfoExtractorInterface",
            &extractor,
        ));
    };
    let classes = argument(arguments, 1, "classes");
    let classes = classes
        .as_array()
        .into_iter()
        .flat_map(PhpArray::values)
        .filter_map(Value::to_php_string)
        .map(|class| class.to_string_lossy().into_owned())
        .collect();
    let file = string_argument(arguments, 2, "phpArrayFile").unwrap_or_default();
    let providers = match argument(arguments, 3, "classProviders") {
        Value::Null => Value::Array(PhpArray::new()),
        providers => providers,
    };
    Ok(Value::new_object(PropertyInfoCacheWarmer::new(
        extractor, classes, file, providers,
    )))
}
