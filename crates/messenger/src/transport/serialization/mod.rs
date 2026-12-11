//! Port of Symfony\Component\Messenger\Transport\Serialization\SerializerInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Serialization/SerializerInterface.php Transport/Serialization/MessageTypeAwareSerializerInterface.php

#[cfg(feature = "serializer")]
pub mod class_model;
pub mod classes;
#[cfg(feature = "serializer")]
pub mod normalizer;
pub mod php_serializer;
#[cfg(feature = "serializer")]
pub mod serializer;
pub mod signing_serializer;
#[cfg(feature = "serializer")]
pub mod stamp_models;

pub use php_serializer::PhpSerializer;
use php_value::PhpArray;
#[cfg(feature = "serializer")]
pub use serializer::Serializer;
pub use signing_serializer::SigningSerializer;

use crate::Envelope;

/// `Serializer::MESSENGER_SERIALIZATION_CONTEXT`: the context key that
/// marks a messenger (de)serialization.
pub const MESSENGER_SERIALIZATION_CONTEXT: &str = "messenger_serialization";
use crate::exception::Result;

/// `SerializerInterface`: envelopes to and from the arrays a transport
/// stores (`body`, `headers`, ...).
pub trait SerializerInterface: Send + Sync {
    /// `decode($encodedEnvelope)`.
    ///
    /// # Errors
    ///
    /// A `MessageDecodingFailedException` for data it cannot decode.
    fn decode(&self, encoded_envelope: &PhpArray) -> Result<Envelope>;

    /// `encode($envelope)`.
    ///
    /// # Errors
    ///
    /// What the serializer throws.
    fn encode(&self, envelope: &Envelope) -> Result<PhpArray>;

    /// `$serializer instanceof MessageTypeAwareSerializerInterface`: the
    /// serializer as one, if it is one.
    fn as_message_type_aware(&self) -> Option<&dyn MessageTypeAwareSerializerInterface> {
        None
    }
}

/// `MessageTypeAwareSerializerInterface`: a serializer that can tell the
/// class of the carried message from the encoded envelope, without making
/// the payload.
pub trait MessageTypeAwareSerializerInterface: SerializerInterface {
    /// `getMessageType($encodedEnvelope)`: the FQCN of the message, or
    /// `None` when the envelope is not recognizable.
    fn get_message_type(&self, encoded_envelope: &PhpArray) -> Option<String>;
}
