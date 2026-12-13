//! The serializer as `RequestPayloadValueResolver`'s
//! `SerializerInterface&DenormalizerInterface`: symfony/http-kernel's
//! resolver cannot depend on this crate (this crate depends on it for its
//! data collector), so it is given a [`PayloadSerializer`] and this module
//! implements it, sorting the serializer's exceptions as the resolver's
//! `catch` blocks do.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{PhpArray, PhpString, Value};
use symfony_http_kernel::request_payload_value_resolver::{
    NotNormalizableError, PayloadError, PayloadSerializer,
};

use crate::SerializerInterface;
use crate::exception::{Class, Error};
use crate::normalizer::DenormalizerInterface;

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
    PayloadError::Other(Arc::new(error))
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
    S: SerializerInterface + DenormalizerInterface + Send + Sync,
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
}
