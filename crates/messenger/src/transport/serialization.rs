//! Port of Symfony\Component\Messenger\Transport\Serialization\SerializerInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Serialization/SerializerInterface.php

use php_value::PhpArray;

use crate::Envelope;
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
}
