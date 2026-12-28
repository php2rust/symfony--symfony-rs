//! The compiler passes (feature `dependency-injection`), and the classes a
//! container's registry needs to create them by name.
//!
//! Upstream: none

mod attribute_metadata_pass;
mod constructor_parameters;
mod lazy_component;
mod named_serializer_nested_normalizers_pass;
mod remove_missing_dependencies_pass;
mod serializer_pass;
pub mod service_objects;

pub use attribute_metadata_pass::AttributeMetadataPass;
pub use lazy_component::{LazyComponent, component_of};
pub use named_serializer_nested_normalizers_pass::NamedSerializerNestedNormalizersPass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
pub use remove_missing_dependencies_pass::RemoveMissingDependenciesPass;
pub use serializer_pass::SerializerPass;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::Pass;
use symfony_dependency_injection::exception::{Error, ErrorKind};

const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";

/// `new RuntimeException($message)` of the serializer component.
fn runtime_exception(message: impl Into<String>) -> Error {
    Error::new(
        ErrorKind::Other("Symfony\\Component\\Serializer\\Exception\\RuntimeException".to_owned()),
        message.into(),
    )
}

/// `(array) $value`.
fn as_array(value: &Value) -> PhpArray {
    match value {
        Value::Array(array) => array.clone(),
        Value::Null => PhpArray::new(),
        other => PhpArray::list([other.clone()]),
    }
}

/// `(string) $value`.
fn string_of(value: &Value) -> String {
    match value {
        Value::String(string) => string.to_string_lossy().into_owned(),
        other => php2rs_compatibility_tools::value::ops::to_string(other)
            .map_or_else(|_| String::new(), |s| s.to_string_lossy().into_owned()),
    }
}

/// `array_unique($values)` of strings, as a list.
fn array_unique(values: Vec<String>) -> Vec<String> {
    let mut unique: Vec<String> = Vec::new();
    for value in values {
        if !unique.contains(&value) {
            unique.push(value);
        }
    }
    unique
}

/// Gives `registry` the constructors of [`SerializerPass`],
/// [`NamedSerializerNestedNormalizersPass`], [`AttributeMetadataPass`] and
/// [`RemoveMissingDependenciesPass`],
/// which `FrameworkBundle::build()` creates by class name
/// (`new $class()`), and
/// of the serializer services ([`service_objects`]). A class the registry
/// already has keeps its metadata.
pub fn register_classes(registry: &mut ClassRegistry) {
    if registry.class(COMPILER_PASS_INTERFACE).is_none() {
        registry.add_class(ClassMetadata::interface(COMPILER_PASS_INTERFACE));
    }
    registry.add_implementation(
        ClassMetadata::class(SerializerPass::CLASS)
            .with_interfaces(&[COMPILER_PASS_INTERFACE])
            .with_file("vendor://symfony/serializer/DependencyInjection/SerializerPass.php")
            .with_constructor(|_| Ok(Pass::new(SerializerPass::new()).to_value())),
    );
    registry.add_implementation(
        ClassMetadata::class(NamedSerializerNestedNormalizersPass::CLASS)
            .with_interfaces(&[COMPILER_PASS_INTERFACE])
            .with_file(
                "vendor://symfony/serializer/DependencyInjection/NamedSerializerNestedNormalizersPass.php",
            )
            .with_constructor(|_| {
                Ok(Pass::new(NamedSerializerNestedNormalizersPass::new()).to_value())
            }),
    );
    registry.add_implementation(
        ClassMetadata::class(AttributeMetadataPass::CLASS)
            .with_interfaces(&[COMPILER_PASS_INTERFACE])
            .with_file("vendor://symfony/serializer/DependencyInjection/AttributeMetadataPass.php")
            .with_constructor(|_| Ok(Pass::new(AttributeMetadataPass::new()).to_value())),
    );
    registry.add_implementation(
        ClassMetadata::class(RemoveMissingDependenciesPass::CLASS)
            .with_interfaces(&[COMPILER_PASS_INTERFACE])
            .with_file(
                "vendor://symfony/serializer/DependencyInjection/RemoveMissingDependenciesPass.php",
            )
            .with_constructor(|_| Ok(Pass::new(RemoveMissingDependenciesPass::new()).to_value())),
    );
    service_objects::register_classes(registry);
}
