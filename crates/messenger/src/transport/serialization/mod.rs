//! Port of Symfony\Component\Messenger\Transport\Serialization\SerializerInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Serialization/SerializerInterface.php Transport/Serialization/MessageTypeAwareSerializerInterface.php

pub mod claim_check_serializer;
#[cfg(feature = "serializer")]
pub mod class_model;
pub mod classes;
pub mod interop_serializer;
#[cfg(feature = "serializer")]
pub mod normalizer;
pub mod php_serializer;
#[cfg(feature = "serializer")]
pub mod serializer;
pub mod signing_serializer;
pub mod stamp_header_mapper;
#[cfg(feature = "serializer")]
pub mod stamp_models;

pub use claim_check_serializer::{ClaimCheckPool, ClaimCheckSerializer};
pub use interop_serializer::{InteropSerializer, MessageType};
pub use php_serializer::PhpSerializer;
use php2rs_compatibility_tools::value::PhpArray;
#[cfg(feature = "serializer")]
pub use serializer::Serializer;
pub use signing_serializer::{SigningKeys, SigningSerializer};
pub use stamp_header_mapper::{IdentityStampHeaderMapper, StampHeaderMapperInterface};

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
    /// `getMessageType($encodedEnvelope, $triggerDeprecation)`: the FQCN of
    /// the message, or `None` when the envelope is not recognizable.
    ///
    /// Deprecated since Symfony 8.2, as `SigningSerializer` reads no
    /// message type when it signs every message: a caller passes `true`
    /// for the deprecation notice that PHP triggers by default.
    fn get_message_type(
        &self,
        encoded_envelope: &PhpArray,
        trigger_deprecation: bool,
    ) -> Option<String>;
}

/// The deprecation notice of `getMessageType()`.
fn message_type_deprecation(method: &str) {
    symfony_deprecation_contracts::trigger_deprecation(
        b"symfony/messenger",
        b"8.2",
        format!(
            "The \"{method}()\" method is deprecated, \"{}\" does not need it when it signs every message.",
            SigningSerializer::CLASS
        )
        .as_bytes(),
    );
}
