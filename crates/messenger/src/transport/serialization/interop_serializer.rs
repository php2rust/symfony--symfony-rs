//! Port of Symfony\Component\Messenger\Transport\Serialization\InteropSerializer.php:
//! exchanges messages with another application. It sends no stamps, and
//! ignores the stamps of the messages it receives.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Serialization/InteropSerializer.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::php_serializer::wrap;
use super::{
    IdentityStampHeaderMapper, MessageTypeAwareSerializerInterface, SerializerInterface,
    StampHeaderMapperInterface,
};
use crate::Envelope;
use crate::exception::Result;
use crate::middleware::decoding_failure;
use crate::stamp::{
    ErrorDetailsStamp, NON_SENDABLE_STAMP_INTERFACE, ReceivedStamp, RedeliveryStamp,
    SentToFailureTransportStamp, Stamp, stamp_as,
};

const STAMP_HEADER_PREFIX: &str = "X-Message-Stamp-";

/// `self::RETRY_STAMP_HEADERS`: the classes of the stamps that retries
/// need.
const RETRY_STAMPS: [&str; 3] = [
    RedeliveryStamp::CLASS,
    ErrorDetailsStamp::CLASS,
    SentToFailureTransportStamp::CLASS,
];

/// `\Closure(array $encodedEnvelope): ?string`.
type TellType = Arc<dyn Fn(&PhpArray) -> Result<Option<String>> + Send + Sync>;

/// The type of the messages that have no `type` header, or a closure that
/// tells it from their encoded envelope without decoding the body into
/// objects.
#[derive(Clone)]
pub enum MessageType {
    Name(String),
    Closure(TellType),
}

impl From<&str> for MessageType {
    fn from(name: &str) -> Self {
        Self::Name(name.to_owned())
    }
}

impl MessageType {
    /// A closure that tells the type.
    pub fn closure(
        tell: impl Fn(&PhpArray) -> Result<Option<String>> + Send + Sync + 'static,
    ) -> Self {
        Self::Closure(Arc::new(tell))
    }
}

/// `InteropSerializer` (final).
///
/// Stamp header mappers can still send some stamps. A mapper writes these
/// stamps as plain headers, and reads them back from the headers it
/// receives. The messages sent back for retries or to a failure transport
/// keep only the stamps that count their retries and describe their
/// failure.
///
/// Decorate `Serializer`: this class handles the `X-Message-Stamp-*`
/// headers it writes, while `PhpSerializer` keeps the stamps in the body.
/// Combine with `#[AsMessage(serializedTypeName: ...)]` so that both
/// applications agree on the type of the message.
pub struct InteropSerializer {
    inner: Arc<dyn SerializerInterface>,
    message_type: Option<MessageType>,
    stamp_header_mappers: Vec<Arc<dyn StampHeaderMapperInterface>>,
}

impl fmt::Debug for InteropSerializer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InteropSerializer").finish_non_exhaustive()
    }
}

/// Whether `isset(self::RETRY_STAMP_HEADERS[$name])` or `$name` is not the
/// header of a stamp.
fn is_kept(name: &[u8], is_retry: bool) -> bool {
    name.strip_prefix(STAMP_HEADER_PREFIX.as_bytes())
        .is_none_or(|class| is_retry && RETRY_STAMPS.iter().any(|retry| class == retry.as_bytes()))
}

/// Removes the headers of the stamps that are not kept.
fn remove_stamp_headers(encoded_envelope: &mut PhpArray, is_retry: bool) {
    if let Some(Value::Array(headers)) = encoded_envelope.get_mut(&"headers".into()) {
        *headers = headers
            .iter()
            .filter(|(name, _)| is_kept(&name.bytes(), is_retry))
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
    }
}

fn is_set(headers: &PhpArray, name: &str) -> bool {
    headers
        .get(&name.into())
        .is_some_and(|value| !value.is_null())
}

impl InteropSerializer {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Transport\\Serialization\\InteropSerializer";

    /// `new InteropSerializer($inner, $messageType)`, with an
    /// `IdentityStampHeaderMapper`.
    pub fn new(inner: Arc<dyn SerializerInterface>, message_type: Option<MessageType>) -> Self {
        Self {
            inner,
            message_type,
            stamp_header_mappers: vec![Arc::new(IdentityStampHeaderMapper)],
        }
    }

    /// `$stampHeaderMappers`: the first one that maps a header or a stamp
    /// class wins.
    #[must_use]
    pub fn with_stamp_header_mappers(
        mut self,
        stamp_header_mappers: Vec<Arc<dyn StampHeaderMapperInterface>>,
    ) -> Self {
        self.stamp_header_mappers = stamp_header_mappers;
        self
    }

    /// `withMessageType($encodedEnvelope, $isTypeUnknown)`: the encoded
    /// envelope with its type, and whether the closure did not tell it.
    fn with_message_type(&self, encoded_envelope: &PhpArray) -> Result<(PhpArray, bool)> {
        let mut encoded_envelope = encoded_envelope.clone();
        let Some(message_type) = &self.message_type else {
            return Ok((encoded_envelope, false));
        };
        if !matches!(encoded_envelope.get(&"body".into()), Some(Value::String(_))) {
            return Ok((encoded_envelope, false));
        }
        let mut headers = match encoded_envelope.get(&"headers".into()) {
            None | Some(Value::Null) => PhpArray::new(),
            Some(Value::Array(headers)) => headers.clone(),
            Some(_) => return Ok((encoded_envelope, false)),
        };
        match headers.get(&"type".into()) {
            None | Some(Value::Null) => {}
            Some(Value::String(ty)) if ty.as_bytes().is_empty() => {}
            Some(_) => return Ok((encoded_envelope, false)),
        }

        let ty = match message_type {
            MessageType::Name(name) => Some(name.clone()),
            MessageType::Closure(tell) => {
                let mut without_extra = encoded_envelope.clone();
                without_extra.remove(&"extra".into());
                tell(&without_extra)?
            }
        };
        let is_type_unknown = ty.is_none();
        if let Some(ty) = ty {
            headers.insert("type", Value::from(ty));
            encoded_envelope.insert("headers", Value::Array(headers));
        }

        Ok((encoded_envelope, is_type_unknown))
    }
}

impl SerializerInterface for InteropSerializer {
    fn decode(&self, encoded_envelope: &PhpArray) -> Result<Envelope> {
        let headers = match encoded_envelope.get(&"headers".into()) {
            Some(Value::Array(headers)) => headers.clone(),
            _ => PhpArray::new(),
        };
        let (mut encoded_envelope, is_type_unknown) = self.with_message_type(encoded_envelope)?;

        // encode() sends stamps only for retries and failure transports,
        // which always add a RedeliveryStamp. The sender of a message can
        // write the same headers, so only the stamps that retries need are
        // read.
        let is_retry = is_set(
            &headers,
            &format!("{STAMP_HEADER_PREFIX}{}", RedeliveryStamp::CLASS),
        );
        remove_stamp_headers(&mut encoded_envelope, is_retry);

        let mut envelope = self.inner.decode(&encoded_envelope)?;

        if is_type_unknown && let Some(failure) = decoding_failure(&envelope) {
            // the failure keeps the stamps that decoded, so that its
            // retries are counted
            let stamps: Vec<Stamp> = envelope
                .all()
                .iter()
                .flat_map(|(_, stamps)| stamps.iter().cloned())
                .collect();
            let failed = failure.encoded_envelope().cloned().unwrap_or_default();
            envelope = wrap(
                &failed,
                "Encoded envelope does not have a \"type\" header and the message type closure returned null.",
                0,
                None,
            )
            .with(stamps);
        }

        for mapper in &self.stamp_header_mappers {
            // the envelope keeps the stamp classes it already has, from the
            // "X-Message-Stamp-*" headers of a retry or from a previous
            // mapper, and the stamps that are never sent cannot come from a
            // transport
            let stamps: Vec<Stamp> = mapper
                .to_stamps(&headers)
                .into_iter()
                .filter(|stamp| {
                    !stamp.instance_of(NON_SENDABLE_STAMP_INTERFACE)
                        && envelope.last(stamp.class()).is_none()
                })
                .collect();
            envelope = envelope.with(stamps);
        }

        // a negative retry count from the sender would make the message
        // retryable again and again, without any delay
        let is_negative = |stamp: &Stamp| {
            stamp_as::<RedeliveryStamp>(stamp).is_some_and(|stamp| stamp.get_retry_count() < 0)
        };
        let redelivery_stamps = envelope.all_of(RedeliveryStamp::CLASS);
        if redelivery_stamps.iter().any(is_negative) {
            let retries: Vec<Stamp> = redelivery_stamps
                .iter()
                .filter(|stamp| !is_negative(stamp))
                .cloned()
                .collect();
            envelope = envelope.without_all(RedeliveryStamp::CLASS).with(retries);
        }

        Ok(envelope)
    }

    fn encode(&self, envelope: &Envelope) -> Result<PhpArray> {
        let mut encoded = self.inner.encode(envelope)?;

        let sendable = envelope.without_stamps_of_type(NON_SENDABLE_STAMP_INTERFACE);
        for mapper in &self.stamp_header_mappers {
            // the headers of the inner serializer decide how the message is
            // decoded, so a mapper cannot replace them
            let mut headers = match encoded.get(&"headers".into()) {
                Some(Value::Array(headers)) => headers.clone(),
                _ => PhpArray::new(),
            };
            headers.union(&mapper.to_headers(&sendable));
            encoded.insert("headers", Value::Array(headers));
        }

        // retries and failure transports send a received message back with a
        // RedeliveryStamp and need the stamps that count its retries. A
        // received message relayed elsewhere, by an outbox or a scheduler,
        // has no RedeliveryStamp.
        let is_retry = envelope.last(ReceivedStamp::CLASS).is_some()
            && envelope.last(RedeliveryStamp::CLASS).is_some();
        remove_stamp_headers(&mut encoded, is_retry);

        Ok(encoded)
    }

    fn as_message_type_aware(&self) -> Option<&dyn MessageTypeAwareSerializerInterface> {
        Some(self)
    }
}

impl MessageTypeAwareSerializerInterface for InteropSerializer {
    fn get_message_type(
        &self,
        encoded_envelope: &PhpArray,
        trigger_deprecation: bool,
    ) -> Option<String> {
        if trigger_deprecation {
            super::message_type_deprecation(&format!("{}::getMessageType", Self::CLASS));
        }

        let inner = self.inner.as_message_type_aware()?;
        let (encoded_envelope, _) = self.with_message_type(encoded_envelope).ok()?;
        inner.get_message_type(&encoded_envelope, false)
    }
}
