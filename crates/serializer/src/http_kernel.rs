//! The serializer as `RequestPayloadValueResolver`'s
//! `SerializerInterface&DenormalizerInterface` and as
//! `SerializeControllerResultAttributeListener`'s `SerializerInterface`:
//! symfony/http-kernel cannot depend on this crate (this crate depends on
//! it for its data collector), so it is given a [`PayloadSerializer`] and a
//! [`ResultSerializer`], and this module implements them, sorting the
//! serializer's exceptions as their `catch` blocks do.
//!
//! Upstream: none

mod uploaded_file_denormalizer;

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::Type;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_http_kernel::request_payload_value_resolver::{
    NotNormalizableError, PayloadError, PayloadSerializer, UnexpectedData,
};
use symfony_http_kernel::serialize_controller_result_attribute_listener::{
    ResultSerializer, SerializeError,
};

pub use self::uploaded_file_denormalizer::UploadedFileDenormalizer;
pub(crate) use self::uploaded_file_denormalizer::declare_reference_class;
use crate::exception::{Class, Error};
use crate::normalizer::DenormalizerInterface;
use crate::{SerializerComponent, SerializerInterface, php};

const NAMESPACE: &str = "Symfony\\Component\\Serializer\\Exception\\";

/// What the serializer threw, as the resolver's `catch` blocks see it.
pub fn payload_error(error: Error) -> PayloadError {
    let is_a = |short: &str| error.is_a(&format!("{NAMESPACE}{short}"));
    if let Class::PartialDenormalization(partial) = &error.class {
        let errors = partial
            .not_normalizable_errors
            .iter()
            .map(|e| {
                let (path, expected_types, can_use_message_for_user) = match &e.class {
                    Class::NotNormalizableValue(n) => (
                        n.path.clone(),
                        n.expected_types.clone(),
                        n.use_message_for_user,
                    ),
                    _ => (None, None, false),
                };
                NotNormalizableError {
                    message: PhpString::from(e.message.as_str()),
                    path,
                    expected_types,
                    can_use_message_for_user,
                }
            })
            .collect();
        let extra_attributes =
            partial
                .extra_attributes_error
                .as_ref()
                .and_then(|e| match &e.class {
                    Class::ExtraAttributes { extra_attributes } => Some(extra_attributes.clone()),
                    _ => None,
                });
        let data = partial.data.clone();
        return PayloadError::PartialDenormalization {
            data,
            errors,
            extra_attributes,
            error: Arc::new(error),
        };
    }
    if let Class::UnexpectedProperty { property } = &error.class {
        let property = property.clone();
        return PayloadError::UnexpectedProperty {
            property,
            error: Arc::new(error),
        };
    }
    if is_a("UnsupportedFormatException") {
        return PayloadError::UnsupportedFormat(Arc::new(error));
    }
    if is_a("NotEncodableValueException") {
        return PayloadError::NotEncodableValue(Arc::new(error));
    }
    if is_a("InvalidArgumentException") {
        return PayloadError::InvalidArgument(Arc::new(error));
    }
    if is_a("NotNormalizableValueException") {
        return PayloadError::NotNormalizable(Arc::new(error));
    }
    PayloadError::Other(Arc::new(error))
}

/// `PartialDenormalizationException` of one value of another type.
fn unexpected_data_type(unexpected: &UnexpectedData) -> PayloadError {
    let mut error = Error::for_unexpected_data_type(
        unexpected.message.as_str(),
        &unexpected.data,
        &[unexpected.expected_type],
        unexpected.path.as_deref(),
        true,
    );
    let previous = unexpected.previous.as_ref();
    if let Some(previous) = previous.and_then(|previous| previous.downcast_ref::<Error>()) {
        error.previous = Some(Box::new(previous.clone()));
    }
    payload_error(Error::partial_denormalization(
        Value::Null,
        vec![error],
        &[],
    ))
}

/// The names in the native type of a property: the named type, or those
/// of a union.
fn native_type_names(class: &str, property: &str) -> Vec<String> {
    let class = php::class_info(class);
    let property = class
        .as_ref()
        .and_then(|class| class.get_property(property));
    match property.and_then(|property| property.ty.as_ref()) {
        Some(Type::Named(name)) => vec![name.clone()],
        Some(Type::Union(types)) => types
            .iter()
            .filter_map(|ty| match ty {
                Type::Named(name) => Some(name.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `$serializer instanceof DecoderInterface &&
/// $serializer->supportsDecoding($format)`.
fn supports_decoding(serializer: &dyn SerializerComponent, format: &str) -> bool {
    serializer
        .as_decoder()
        .is_some_and(|decoder| decoder.supports_decoding(format, &PhpArray::new()))
}

/// `$serializer->decode($data, $format, $context)` of a
/// `DecoderInterface`.
fn decode(
    serializer: &dyn SerializerComponent,
    data: &PhpString,
    format: &str,
    context: &PhpArray,
) -> Result<Option<Value>, PayloadError> {
    serializer
        .as_decoder()
        .map(|decoder| decoder.decode(data.as_bytes(), format, context))
        .transpose()
        .map_err(payload_error)
}

/// A serializer as the resolver's serializer.
#[derive(Clone)]
pub struct PayloadSerializerAdapter<S>(pub Arc<S>);

impl<S> std::fmt::Debug for PayloadSerializerAdapter<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PayloadSerializerAdapter")
    }
}

impl<S> PayloadSerializer for PayloadSerializerAdapter<S>
where
    S: SerializerInterface + DenormalizerInterface + SerializerComponent + Send + Sync,
{
    fn denormalize(
        &self,
        data: &Value,
        type_: &str,
        format: Option<&str>,
        context: &PhpArray,
    ) -> Result<Value, PayloadError> {
        self.0
            .denormalize(data.clone(), type_, format, context)
            .map_err(payload_error)
    }

    fn deserialize(
        &self,
        data: &PhpString,
        type_: &str,
        format: &str,
        context: &PhpArray,
    ) -> Result<Value, PayloadError> {
        self.0
            .deserialize(&Value::String(data.clone()), type_, format, context)
            .map_err(payload_error)
    }

    fn supports_decoding(&self, format: &str) -> bool {
        supports_decoding(self.0.as_ref(), format)
    }

    fn decode(
        &self,
        data: &PhpString,
        format: &str,
        context: &PhpArray,
    ) -> Result<Option<Value>, PayloadError> {
        decode(self.0.as_ref(), data, format, context)
    }

    fn unexpected_data_type(&self, error: UnexpectedData) -> PayloadError {
        unexpected_data_type(&error)
    }

    fn native_type_names(&self, class: &str, property: &str) -> Vec<String> {
        native_type_names(class, property)
    }
}

/// A serializer as the listener's serializer.
pub struct ResultSerializerAdapter<S: ?Sized>(pub Arc<S>);

impl<S: ?Sized> std::fmt::Debug for ResultSerializerAdapter<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ResultSerializerAdapter")
    }
}

impl<S: SerializerInterface + ?Sized> ResultSerializer for ResultSerializerAdapter<S> {
    fn serialize(
        &self,
        data: &Value,
        format: &str,
        context: &PhpArray,
    ) -> Result<PhpString, SerializeError> {
        self.0
            .serialize(data, format, context)
            .map_err(serialize_error)
    }
}

/// What the serializer threw, as the listener's `catch` block sees it.
pub fn serialize_error(error: Error) -> SerializeError {
    if error.is_a(&format!("{NAMESPACE}UnsupportedFormatException")) {
        let previous = error
            .previous
            .map(|previous| Arc::new(*previous) as symfony_http_kernel::exception::Throwable);
        return SerializeError::UnsupportedFormat { previous };
    }
    SerializeError::Other(Arc::new(error))
}

/// A component (the `serializer` service) as the resolver's and the
/// listener's serializer: [`ComponentAdapter::of`] checks that it is a
/// `SerializerInterface` (and a `DenormalizerInterface` for
/// [`ComponentAdapter::payload`]), as the constructors' parameter types
/// do.
#[derive(Clone)]
pub struct ComponentAdapter(crate::Component);

impl std::fmt::Debug for ComponentAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ComponentAdapter")
    }
}

impl ComponentAdapter {
    /// The component as a `SerializerInterface`, if it is one.
    #[must_use]
    pub fn of(component: crate::Component) -> Option<Self> {
        component
            .as_serializer()
            .is_some()
            .then_some(Self(component))
    }

    /// The component as a `SerializerInterface&DenormalizerInterface`, if
    /// it is one.
    #[must_use]
    pub fn payload(component: crate::Component) -> Option<Self> {
        Self::of(component).filter(|adapter| adapter.0.as_denormalizer().is_some())
    }

    fn serializer(&self) -> &dyn SerializerInterface {
        self.0
            .as_serializer()
            .unwrap_or_else(|| unreachable!("checked by ComponentAdapter::of"))
    }
}

impl PayloadSerializer for ComponentAdapter {
    fn denormalize(
        &self,
        data: &Value,
        type_: &str,
        format: Option<&str>,
        context: &PhpArray,
    ) -> Result<Value, PayloadError> {
        self.0
            .as_denormalizer()
            .unwrap_or_else(|| unreachable!("checked by ComponentAdapter::payload"))
            .denormalize(data.clone(), type_, format, context)
            .map_err(payload_error)
    }

    fn deserialize(
        &self,
        data: &PhpString,
        type_: &str,
        format: &str,
        context: &PhpArray,
    ) -> Result<Value, PayloadError> {
        self.serializer()
            .deserialize(&Value::String(data.clone()), type_, format, context)
            .map_err(payload_error)
    }

    fn supports_decoding(&self, format: &str) -> bool {
        supports_decoding(self.0.as_ref(), format)
    }

    fn decode(
        &self,
        data: &PhpString,
        format: &str,
        context: &PhpArray,
    ) -> Result<Option<Value>, PayloadError> {
        decode(self.0.as_ref(), data, format, context)
    }

    fn unexpected_data_type(&self, error: UnexpectedData) -> PayloadError {
        unexpected_data_type(&error)
    }

    fn native_type_names(&self, class: &str, property: &str) -> Vec<String> {
        native_type_names(class, property)
    }
}

impl ResultSerializer for ComponentAdapter {
    fn serialize(
        &self,
        data: &Value,
        format: &str,
        context: &PhpArray,
    ) -> Result<PhpString, SerializeError> {
        self.serializer()
            .serialize(data, format, context)
            .map_err(serialize_error)
    }
}

/// A kernel throwable as a PHP object, when it is one of the serializer's
/// exceptions (for
/// `symfony_http_kernel::throwable_object::register_object_conversion`).
pub fn throwable_object(throwable: &symfony_http_kernel::exception::Throwable) -> Option<Value> {
    throwable
        .downcast_ref::<Error>()
        .map(|error| crate::exception::ErrorObject::value(error.clone()))
}
