//! The constructors of three `FrameworkBundle` services of
//! `Resources/config/web.php` that need symfony/serializer and
//! symfony/validator, which symfony/http-kernel cannot depend on:
//! `argument_resolver.request_payload` (`RequestPayloadValueResolver`, in
//! place of http-kernel's stand-in),
//! `serialize_controller_result_listener`
//! (`SerializeControllerResultAttributeListener`) and
//! `serializer.denormalizer.uploaded_file`
//! (`UploadedFileDenormalizer`). The serializer and
//! the validator reach them through their crates' `http-kernel` adapters.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::{Error, ErrorKind, Result};
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_http_kernel::request_payload_value_resolver::{
    PayloadSerializer, PayloadValidator, RequestPayloadValueResolver,
};
use symfony_http_kernel::serialize_controller_result_attribute_listener::{
    self as serialize_listener, ResultSerializer, SerializeControllerResultAttributeListener,
};
use symfony_http_kernel::services::{REQUEST_PAYLOAD_VALUE_RESOLVER, argument};
use symfony_http_kernel::throwable_object::register_object_conversion;
use symfony_serializer::Component;
use symfony_serializer::component_object::ComponentObject;
use symfony_serializer::dependency_injection::component_of;
use symfony_serializer::http_kernel::{ComponentAdapter, UploadedFileDenormalizer};
use symfony_translation_contracts::translator_object::TranslatorObject;
use symfony_validator::dependency_injection::validator_services::ValidatorObject;
use symfony_validator::http_kernel::PayloadValidatorAdapter;

/// `SerializerInterface::class`.
const SERIALIZER_INTERFACE: &str = "Symfony\\Component\\Serializer\\SerializerInterface";

/// The `TypeError` of a constructor argument of the wrong type.
fn type_error(class: &str, position: usize, name: &str, type_name: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{position} (${name}) must be of type {type_name}, {} given",
            given.debug_type()
        ),
    )
}

/// The class's metadata in `registry` (or a new one) with `constructor`.
fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// `new RequestPayloadValueResolver($serializer, $validator, $translator,
/// $translationDomain, $expressionLanguage)`. The expression language
/// (`#[MapRequestPayload(validationGroups: new Expression(...))]`) is
/// not given: the container's is no Rust evaluator.
fn request_payload_value_resolver(arguments: &PhpArray) -> Result<Value> {
    let serializer_value = argument(arguments, 0, "serializer");
    let serializer = component_of(&serializer_value)
        .and_then(ComponentAdapter::payload)
        .ok_or_else(|| {
            type_error(
                REQUEST_PAYLOAD_VALUE_RESOLVER,
                1,
                "serializer",
                &format!(
                    "{SERIALIZER_INTERFACE}&Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface"
                ),
                &serializer_value,
            )
        })?;
    let validator = ValidatorObject::validator_of(&argument(arguments, 1, "validator"))
        .map(|validator| Arc::new(PayloadValidatorAdapter(validator)) as Arc<dyn PayloadValidator>);
    let translator = TranslatorObject::of(&argument(arguments, 2, "translator"));
    let domain = argument(arguments, 3, "translationDomain");
    let domain = domain
        .to_php_string()
        .filter(|_| !domain.is_null())
        .map(|d| d.to_string_lossy().into_owned());
    let resolver = RequestPayloadValueResolver::new(
        Arc::new(serializer) as Arc<dyn PayloadSerializer>,
        validator,
        translator,
        domain.as_deref(),
        None,
    );
    Ok(CallableObject::subscriber(Arc::new(resolver)).into_value())
}

/// `new SerializeControllerResultAttributeListener($serializer)`.
fn serialize_controller_result_listener(arguments: &PhpArray) -> Result<Value> {
    let serializer_value = argument(arguments, 0, "serializer");
    let serializer = if serializer_value.is_null() {
        None
    } else {
        let serializer = component_of(&serializer_value)
            .and_then(ComponentAdapter::of)
            .ok_or_else(|| {
                type_error(
                    serialize_listener::CLASS,
                    1,
                    "serializer",
                    &format!("?{SERIALIZER_INTERFACE}"),
                    &serializer_value,
                )
            })?;
        Some(Arc::new(serializer) as Arc<dyn ResultSerializer>)
    };
    Ok(
        CallableObject::subscriber(Arc::new(SerializeControllerResultAttributeListener::new(
            serializer,
        )))
        .into_value(),
    )
}

/// `new UploadedFileDenormalizer()`.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn uploaded_file_denormalizer(_: &PhpArray) -> Result<Value> {
    Ok(ComponentObject::value(
        Arc::new(UploadedFileDenormalizer) as Component
    ))
}

/// Declares to `registry` the three constructors, and registers the PHP
/// objects of the validator's and the serializer's exceptions as the
/// previous ones of a kernel exception (what the serializer's
/// `ProblemNormalizer` reads).
pub fn register_classes(registry: &mut ClassRegistry) {
    register_object_conversion(symfony_validator::http_kernel::throwable_object);
    symfony_validator::http_kernel::register_errors();
    register_object_conversion(symfony_serializer::http_kernel::throwable_object);
    add(
        registry,
        REQUEST_PAYLOAD_VALUE_RESOLVER,
        request_payload_value_resolver,
    );
    add(
        registry,
        serialize_listener::CLASS,
        serialize_controller_result_listener,
    );
    add(
        registry,
        UploadedFileDenormalizer::CLASS,
        uploaded_file_denormalizer,
    );
}
