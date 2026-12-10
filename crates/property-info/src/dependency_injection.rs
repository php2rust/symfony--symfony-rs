//! The compiler passes (feature `dependency-injection`), and the classes a
//! container's registry needs to create them by name.
//!
//! Upstream: none

mod property_info_constructor_pass;
mod property_info_pass;
pub mod reflection_extractor_object;

pub use property_info_constructor_pass::PropertyInfoConstructorPass;
pub use property_info_pass::PropertyInfoPass;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::Pass;

const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";

/// Gives `registry` the constructors of [`PropertyInfoPass`] and
/// [`PropertyInfoConstructorPass`], which `FrameworkBundle::build()`
/// creates by class name (`new $class()`), and of the
/// `ReflectionExtractor` service. A class the registry already has keeps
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
    let extractor = registry
        .class(reflection_extractor_object::CLASS)
        .map_or_else(
            || ClassMetadata::class(reflection_extractor_object::CLASS),
            |c| (*c).clone(),
        )
        .with_constructor(reflection_extractor_object::construct);
    registry.add_class(extractor);
}
