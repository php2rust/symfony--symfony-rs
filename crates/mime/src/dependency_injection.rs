//! The `DependencyInjection` namespace (feature `dependency-injection`):
//! the compiler pass, and the classes a container's registry needs to
//! create it by name and to create the `mime_types` service
//! ([`mime_types_object`]).
//!
//! Upstream: none

mod add_mime_type_guesser_pass;
pub mod mime_types_object;

pub use add_mime_type_guesser_pass::AddMimeTypeGuesserPass;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::Pass;

const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";

/// Gives `registry` the constructor of [`AddMimeTypeGuesserPass`], which
/// `FrameworkBundle::build()` creates by class name (`new $class()`), and
/// that of `MimeTypes` ([`mime_types_object::construct`]). A class the
/// registry already has keeps its metadata.
pub fn register_classes(registry: &mut ClassRegistry) {
    if registry.class(COMPILER_PASS_INTERFACE).is_none() {
        registry.add_class(ClassMetadata::interface(COMPILER_PASS_INTERFACE));
    }
    registry.add_implementation(
        ClassMetadata::class(AddMimeTypeGuesserPass::CLASS)
            .with_interfaces(&[COMPILER_PASS_INTERFACE])
            .with_file("vendor://symfony/mime/DependencyInjection/AddMimeTypeGuesserPass.php")
            .with_constructor(|_| Ok(Pass::new(AddMimeTypeGuesserPass::new()).to_value())),
    );
    registry.add_implementation(
        ClassMetadata::class(mime_types_object::MIME_TYPES)
            .with_interfaces(&[
                "Symfony\\Component\\Mime\\MimeTypesInterface",
                "Symfony\\Component\\Mime\\MimeTypeGuesserInterface",
            ])
            .with_constructor(mime_types_object::construct),
    );
}
