//! Helpers shared by the normalizer tests: calling a component as a
//! normalizer or denormalizer, keeping a serializer alive, and checking
//! what was thrown.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_serializer::normalizer::ObjectNormalizer;
use php2rs_rustfony_serializer::{Component, Context, Error, Link, Result, Serializer};

/// `$normalizer->normalize($data, $format, $context)`.
pub fn normalize(
    normalizer: &Component,
    data: &Value,
    format: Option<&str>,
    context: &Context,
) -> Result<Value> {
    normalizer
        .as_normalizer()
        .expect("a normalizer")
        .normalize(data, format, context)
}

/// `$denormalizer->denormalize($data, $type, $format, $context)`.
pub fn denormalize(
    denormalizer: &Component,
    data: impl Into<Value>,
    ty: &str,
    format: Option<&str>,
    context: &Context,
) -> Result<Value> {
    denormalizer
        .as_denormalizer()
        .expect("a denormalizer")
        .denormalize(data.into(), ty, format, context)
}

/// `new Serializer($normalizers)`, with each normalizer holding the
/// serializer (PHP's normalizers keep it alive; here the links are
/// strong, so the serializer lives as long as the test).
pub fn serializer(normalizers: Vec<Component>) -> Arc<Serializer> {
    let serializer = Serializer::new(normalizers.clone(), Vec::new(), PhpArray::new()).unwrap();
    let component: Component = serializer.clone();
    for normalizer in normalizers {
        if let Some(aware) = normalizer.as_serializer_aware() {
            aware.set_serializer(Link::Strong(component.clone()));
        }
        if let Some(aware) = normalizer.as_denormalizer_aware() {
            aware.set_denormalizer(Link::Strong(component.clone()));
        }
        if let Some(aware) = normalizer.as_normalizer_aware() {
            aware.set_normalizer(Link::Strong(component.clone()));
        }
    }
    serializer
}

/// An `ObjectNormalizer` as a component.
pub fn component(normalizer: ObjectNormalizer) -> Component {
    Arc::new(normalizer)
}

/// `$this->expectException($class)` (a short name of the component's
/// exceptions, or `\\Class` for any other class) and `expectExceptionMessage($message)`.
#[track_caller]
pub fn expect_error<T: std::fmt::Debug>(
    result: Result<T>,
    class: &str,
    message: Option<&str>,
) -> Error {
    let error = result.expect_err("an exception");
    let full = if class.contains('\\') {
        class.trim_start_matches('\\').to_owned()
    } else {
        format!("Symfony\\Component\\Serializer\\Exception\\{class}")
    };
    assert!(
        error.is_a(&full),
        "expected {full}, got {} ({})",
        error.class_name(),
        error.get_message()
    );
    if let Some(message) = message {
        assert!(
            error.get_message().contains(message),
            "message {:?} does not contain {message:?}",
            error.get_message()
        );
    }
    error
}

/// An empty context.
pub fn ctx() -> Context {
    PhpArray::new()
}
