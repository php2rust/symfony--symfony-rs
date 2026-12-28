//! Port of Symfony\Component\Messenger\Stamp\TrustStamp.php and
//! UnverifiedDecodingFailureStamp.php: whether the content of an envelope
//! can be trusted.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Stamp/TrustStamp.php Stamp/UnverifiedDecodingFailureStamp.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use super::simple::assign;
use super::{ReceivedStamp, Stamp, StampInterface, private_properties, stamp_instance_of};
use crate::Envelope;
use crate::handler::HandlersLocator;
use crate::transport::serialization::classes::{declared, to_stamp, type_error, uninitialized};

/// `TrustStamp` (final): the envelope was created in this process, or its
/// signature was verified on receipt. Only a stamp from
/// [`TrustStamp::trusted()`] counts: one that is unserialized or
/// denormalized from a message does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustStamp {
    /// Whether the instance is in PHP's `$trusted` map; not a property.
    trusted: bool,
}

impl TrustStamp {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Stamp\\TrustStamp";

    /// `TrustStamp::trusted()`.
    pub const fn trusted() -> Self {
        Self { trusted: true }
    }

    /// `TrustStamp::untrusted()`: for an envelope that loses the
    /// `ReceivedStamp` that tells it came from a transport.
    pub const fn untrusted() -> Self {
        Self { trusted: false }
    }

    /// `isTrusted()`.
    pub const fn is_trusted(&self) -> bool {
        self.trusted
    }

    /// `$envelope->last(TrustStamp::class)?->isTrusted()`.
    pub(crate) fn last_is_trusted(envelope: &Envelope) -> bool {
        envelope
            .last_of::<Self>(Self::CLASS)
            .is_some_and(|stamp| stamp.is_trusted())
    }

    /// `TrustStamp::isEnvelopeTrusted($envelope)`: its last `TrustStamp`
    /// decides; without one, an envelope that no transport delivered was
    /// dispatched in this process.
    pub fn is_envelope_trusted(envelope: &Envelope) -> bool {
        envelope.last_of::<Self>(Self::CLASS).map_or_else(
            || envelope.last(ReceivedStamp::CLASS).is_none(),
            |stamp| stamp.is_trusted(),
        )
    }

    /// The stamp `unserialize()` rebuilds: never a trusted one.
    ///
    /// # Errors
    ///
    /// None: the class has no properties.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "the signature of a stamp's builder"
    )]
    pub const fn from_properties(_properties: &PhpArray) -> Result<Self, Thrown> {
        Ok(Self::untrusted())
    }
}

impl PhpObject for TrustStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        stamp_instance_of(class, true)
    }
}

impl StampInterface for TrustStamp {}

/// `UnverifiedDecodingFailureStamp` (final, internal): a decoding failure
/// whose signature could not be verified, with the stamps it was decoded
/// with and the message types that require a signature.
#[derive(Debug, Clone)]
pub struct UnverifiedDecodingFailureStamp {
    pub stamps: Vec<Stamp>,
    signed_message_types: Vec<String>,
}

impl UnverifiedDecodingFailureStamp {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Stamp\\UnverifiedDecodingFailureStamp";

    /// `new UnverifiedDecodingFailureStamp($stamps, $signedMessageTypes)`.
    pub const fn new(stamps: Vec<Stamp>, signed_message_types: Vec<String>) -> Self {
        Self {
            stamps,
            signed_message_types,
        }
    }

    /// `requiresSignature($message)`.
    pub fn requires_signature(&self, message: &Object) -> bool {
        self.signed_message_types
            .iter()
            .any(|r#type| HandlersLocator::is_instance(message, r#type))
    }

    /// The stamp `unserialize()` rebuilds from its properties.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for a property of another type, and an `Error`
    /// for one the data did not set.
    pub fn from_properties(properties: &PhpArray) -> Result<Self, Thrown> {
        let (mut stamps, mut types) = (None, None);
        for (name, value) in declared(properties, Self::CLASS) {
            match name.as_str() {
                "stamps" => {
                    let list: PhpArray = assign(Self::CLASS, "stamps", &value)?;
                    stamps = Some(
                        list.values()
                            .map(|value| match value {
                                Value::Object(object) => to_stamp(object),
                                _ => None,
                            })
                            .collect::<Option<Vec<Stamp>>>()
                            .ok_or_else(|| type_error(Self::CLASS, "stamps", "array", &value))?,
                    );
                }
                "signedMessageTypes" => {
                    types = Some(assign(Self::CLASS, "signedMessageTypes", &value)?);
                }
                _ => {}
            }
        }
        Ok(Self {
            stamps: stamps.ok_or_else(|| uninitialized(Self::CLASS, "stamps"))?,
            signed_message_types: types
                .ok_or_else(|| uninitialized(Self::CLASS, "signedMessageTypes"))?,
        })
    }
}

impl PhpObject for UnverifiedDecodingFailureStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            "stamps",
            Value::Array(PhpArray::list(
                self.stamps
                    .iter()
                    .map(|stamp| Value::Object(Arc::clone(stamp) as Object)),
            )),
        );
        for (name, value) in &private_properties(
            Self::CLASS,
            vec![(
                "signedMessageTypes",
                Value::Array(PhpArray::list(
                    self.signed_message_types
                        .iter()
                        .map(|r#type| Value::from(r#type.as_str())),
                )),
            )],
        ) {
            properties.insert(name.clone(), value.clone());
        }
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        stamp_instance_of(class, true)
    }
}

impl StampInterface for UnverifiedDecodingFailureStamp {}
