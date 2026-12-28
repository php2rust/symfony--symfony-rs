//! Port of Symfony\Component\Messenger\Transport\Serialization\ClaimCheckSerializer.php:
//! stores oversized encoded envelopes in a cache pool.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Serialization/ClaimCheckSerializer.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, Unserializer, serialize};
use php2rs_compatibility_tools::value::{
    Key, PhpArray, Thrown, Value, error_handler, json, ops, php_array,
};
use psr_cache::{CacheItemInterface as _, CacheItemPoolInterface};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use super::php_serializer::wrap;
use super::{MessageTypeAwareSerializerInterface, SerializerInterface};
use crate::Envelope;
use crate::event_listener::cache_exception;
use crate::exception::{ExceptionClass, MessengerException, Result, Throwable};
use crate::middleware::{decoding_failure, random_id};
use crate::stamp::BusNameStamp;

const HEADER: &str = "X-Symfony-Messenger-Claim-Check";
const TYPE_HEADER: &str = "X-Symfony-Messenger-Claim-Check-Type";
const BUS_HEADER: &str = "X-Symfony-Messenger-Claim-Check-Bus";

/// What the serializer uses of a `CacheItemPoolInterface`: every pool is
/// one.
pub trait ClaimCheckPool: Send + Sync {
    /// `$item = getItem($id)`: its value, when it is a hit.
    ///
    /// # Errors
    ///
    /// What the pool throws.
    fn claim(&self, id: &str) -> Result<Option<Value>>;

    /// `save(getItem($id)->set($data))`.
    ///
    /// # Errors
    ///
    /// What the pool throws.
    fn store(&self, id: &str, data: Value) -> Result<bool>;

    /// `deleteItem($id)`.
    ///
    /// # Errors
    ///
    /// What the pool throws.
    fn remove(&self, id: &str) -> Result<bool>;
}

impl<P: CacheItemPoolInterface + ?Sized> ClaimCheckPool for P {
    fn claim(&self, id: &str) -> Result<Option<Value>> {
        let item = self.get_item(id.as_bytes()).map_err(cache_exception)?;
        Ok(item.is_hit().then(|| item.get()))
    }

    fn store(&self, id: &str, data: Value) -> Result<bool> {
        let mut item = self.get_item(id.as_bytes()).map_err(cache_exception)?;
        item.set(data);
        Ok(self.save(&item))
    }

    fn remove(&self, id: &str) -> Result<bool> {
        self.delete_item(id.as_bytes()).map_err(cache_exception)
    }
}

/// `ClaimCheckSerializer` (final).
///
/// When using a `SigningSerializer`, pass it as the inner serializer.
/// Wrapping this serializer in a `SigningSerializer` would sign only the
/// claim reference. The stored envelope would remain unsigned, allowing a
/// spoofed type header to bypass signature verification.
pub struct ClaimCheckSerializer {
    inner: Arc<dyn SerializerInterface>,
    pool: Arc<dyn ClaimCheckPool>,
    max_size: usize,
}

impl fmt::Debug for ClaimCheckSerializer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClaimCheckSerializer")
            .field("max_size", &self.max_size)
            .finish_non_exhaustive()
    }
}

fn storage_exception(message: impl Into<String>) -> Throwable {
    MessengerException::new(ExceptionClass::ClaimCheckStorage, message.into()).into()
}

/// The `ClaimCheckStorageException` for what the pool threw; the claim
/// check exceptions are kept.
fn storage_failure(message: &str) -> impl Fn(Throwable) -> Throwable + '_ {
    move |e| {
        if e.is_a(ExceptionClass::ClaimCheckStorage.fqcn())
            || e.is_a(ExceptionClass::ClaimCheckNotFound.fqcn())
        {
            return e;
        }
        MessengerException::new(ExceptionClass::ClaimCheckStorage, message)
            .with_previous(e)
            .into()
    }
}

/// `$encodedEnvelope['headers'][$name] ?? null`, when it is a string.
fn header<'a>(encoded_envelope: &'a PhpArray, name: &str) -> Option<&'a Value> {
    match encoded_envelope.get(&"headers".into())? {
        Value::Array(headers) => headers
            .get(&name.into())
            .filter(|value| matches!(value, Value::String(_))),
        _ => None,
    }
}

fn header_string(encoded_envelope: &PhpArray, name: &str) -> Option<String> {
    header(encoded_envelope, name)?
        .to_php_string()
        .map(|value| value.to_string_lossy().into_owned())
}

/// `'1' === ($encodedEnvelope['headers'][self::HEADER] ?? null)`.
fn has_claim_header(encoded_envelope: &PhpArray) -> bool {
    header_string(encoded_envelope, HEADER).as_deref() == Some("1")
}

/// Tells a claim reference apart from a failure to retrieve one that is
/// sent again.
///
/// Such a failure keeps the headers of the reference, and the inner
/// serializer adds a `type` header that a reference never has. The inner
/// serializer decodes it then, with its stamps, and the failure carries the
/// reference to retrieve on replay.
fn is_claim_reference(encoded_envelope: &PhpArray) -> bool {
    has_claim_header(encoded_envelope)
        && !matches!(
            encoded_envelope.get(&"headers".into()),
            Some(Value::Array(headers))
                if headers.get(&"type".into()).is_some_and(|ty| !ty.is_null())
        )
}

/// `getSize($encodedEnvelope)`.
fn size(encoded_envelope: &PhpArray) -> usize {
    let length = |value: &Value| value.to_php_string().map_or(0, |s| s.as_bytes().len());
    let mut size = encoded_envelope.get(&"body".into()).map_or(0, length);
    if let Some(Value::Array(headers)) = encoded_envelope.get(&"headers".into()) {
        for (name, value) in headers.iter() {
            size += name.bytes().len() + length(value);
        }
    }
    size
}

/// `hash('sha256', $data)`.
fn digest(data: &[u8]) -> String {
    use std::fmt::Write as _;

    Sha256::digest(data)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            // writing to a string cannot fail
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// `json_encode(['id' => $id, 'digest' => $digest])`.
fn reference_body(id: &str, digest: &str) -> Result<Value> {
    let reference = Value::Array(php_array! { "id" => id, "digest" => digest });
    match json::encode(&reference, 0, 512) {
        Ok(json::Encoded {
            json: Some(json), ..
        }) => Ok(Value::from(json)),
        _ => Err(Arc::new(Thrown::new(
            "JsonException",
            "Malformed UTF-8 characters, possibly incorrectly encoded",
            5,
        ))),
    }
}

/// `decodeClaim($data)`.
fn decode_claim(data: &[u8]) -> Result<PhpArray> {
    let classes = Classes::new();
    let constants = Registry::default();
    let (decoded, _) =
        error_handler::collect(|| Unserializer::new(&classes, &constants).unserialize(data));
    let invalid = || storage_exception("The claimed envelope is invalid.");
    let Ok(Some(Value::Array(encoded_envelope))) = decoded else {
        return Err(invalid());
    };
    if !matches!(encoded_envelope.get(&"body".into()), Some(Value::String(_))) {
        return Err(invalid());
    }
    match encoded_envelope.get(&"headers".into()) {
        None | Some(Value::Null) => {}
        Some(Value::Array(headers)) => {
            if !headers
                .iter()
                .all(|(name, value)| matches!((name, value), (Key::Str(_), Value::String(_))))
            {
                return Err(invalid());
            }
        }
        Some(_) => return Err(invalid()),
    }

    Ok(encoded_envelope)
}

impl ClaimCheckSerializer {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Transport\\Serialization\\ClaimCheckSerializer";

    /// `new ClaimCheckSerializer($inner, $pool, $maxSize)`: a pool that
    /// keeps claims for the complete lifetime of a message, and the
    /// maximum size of an encoded envelope in bytes.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a size that is not greater than
    /// zero.
    pub fn new(
        inner: Arc<dyn SerializerInterface>,
        pool: Arc<dyn ClaimCheckPool>,
        max_size: i64,
    ) -> Result<Self> {
        match usize::try_from(max_size) {
            Ok(max_size) if max_size > 0 => Ok(Self {
                inner,
                pool,
                max_size,
            }),
            _ => Err(MessengerException::new(
                ExceptionClass::InvalidArgument,
                "The claim check maximum size must be greater than zero.",
            )
            .into()),
        }
    }

    fn store_claim(&self, data: Value) -> Result<String> {
        const MESSAGE: &str = "Unable to store the claim check.";
        let id = random_id().map_err(storage_failure(MESSAGE))?;
        if self
            .pool
            .store(&id, data)
            .map_err(storage_failure(MESSAGE))?
        {
            Ok(id)
        } else {
            Err(storage_exception(MESSAGE))
        }
    }

    fn retrieve_claim(&self, id: &str) -> Result<Vec<u8>> {
        match self
            .pool
            .claim(id)
            .map_err(storage_failure("Unable to retrieve the claim check."))?
        {
            None => Err(MessengerException::claim_check_not_found(id).into()),
            Some(Value::String(data)) => Ok(data.as_bytes().to_vec()),
            Some(_) => Err(storage_exception("The claimed data is invalid.")),
        }
    }

    /// The envelope of a claim reference; the body of `reference` becomes
    /// the one of the claim.
    fn claimed_envelope(
        &self,
        encoded_envelope: &PhpArray,
        reference: &mut PhpArray,
    ) -> Result<PhpArray> {
        let body = encoded_envelope
            .get(&"body".into())
            .map(ops::to_string)
            .transpose()
            .map_err(|thrown| Arc::new(thrown) as Throwable)?
            .unwrap_or_default();
        let claim = json::decode_assoc(body.as_bytes(), 512, false).map_err(|error| {
            Arc::new(Thrown::new("JsonException", error.message(), error.code())) as Throwable
        })?;
        let part = |name: &str| match &claim {
            Value::Array(claim) => match claim.get(&name.into()) {
                Some(Value::String(part)) => Some(part.to_string_lossy().into_owned()),
                _ => None,
            },
            _ => None,
        };
        let (Some(id), Some(expected)) = (part("id"), part("digest")) else {
            return Err(storage_exception("The claim check reference is invalid."));
        };
        reference.insert("body", reference_body(&id, &expected)?);

        let data = self.retrieve_claim(&id)?;
        let actual = digest(&data);
        if actual.len() != expected.len()
            || !bool::from(actual.as_bytes().ct_eq(expected.as_bytes()))
        {
            return Err(storage_exception("The claim check integrity check failed."));
        }

        decode_claim(&data)
    }
}

impl SerializerInterface for ClaimCheckSerializer {
    fn encode(&self, envelope: &Envelope) -> Result<PhpArray> {
        let encoded_envelope = self.inner.encode(envelope)?;
        if size(&encoded_envelope) <= self.max_size {
            return Ok(encoded_envelope);
        }

        // a claim that could not be retrieved is sent again with its
        // reference, which the payload never left
        if decoding_failure(envelope)
            .and_then(MessengerException::encoded_envelope)
            .is_some_and(has_claim_header)
        {
            return Ok(encoded_envelope);
        }

        let data = serialize(&Value::Array(encoded_envelope));
        let digest = digest(data.as_bytes());
        let id = self.store_claim(Value::String(data))?;
        let mut headers = php_array! {
            HEADER => "1",
            TYPE_HEADER => envelope.message_class(),
        };
        // the stamps stay in the claim: a failure to retrieve it still
        // needs the bus of the message
        if let Some(bus_name_stamp) = envelope.last_of::<BusNameStamp>(BusNameStamp::CLASS) {
            headers.insert(
                BUS_HEADER,
                Value::from(bus_name_stamp.get_bus_name().as_str()),
            );
        }
        let mut claim = PhpArray::new();
        claim.insert("body", reference_body(&id, &digest)?);
        claim.insert("headers", Value::Array(headers));

        if size(&claim) > self.max_size {
            // removeClaim(): a failure is ignored
            let _ = self.pool.remove(&id);

            return Err(storage_exception(format!(
                "The claim check reference is larger than the configured maximum size of {} bytes.",
                self.max_size
            )));
        }

        Ok(claim)
    }

    fn decode(&self, encoded_envelope: &PhpArray) -> Result<Envelope> {
        if !is_claim_reference(encoded_envelope) {
            return self.inner.decode(encoded_envelope);
        }

        // nothing signs the reference: its failure keeps only what encode()
        // writes in one, as a failure transport signs the failure and reads
        // back the stamps of its headers or the message of its body
        let mut headers = PhpArray::new();
        if let Some(Value::Array(received)) = encoded_envelope.get(&"headers".into()) {
            for (name, value) in received.iter() {
                if matches!(value, Value::String(_))
                    && [HEADER, TYPE_HEADER, BUS_HEADER]
                        .iter()
                        .any(|own| name.bytes().as_ref() == own.as_bytes())
                {
                    headers.insert(name.clone(), value.clone());
                }
            }
        }
        let mut reference = PhpArray::new();
        reference.insert("body", Value::from("null"));
        reference.insert("headers", Value::Array(headers));
        reference.union(encoded_envelope);
        let bus_name = header_string(encoded_envelope, BUS_HEADER);

        let mut claimed_envelope = match self.claimed_envelope(encoded_envelope, &mut reference) {
            Ok(claimed_envelope) => claimed_envelope,
            Err(e) => {
                let failure = wrap(&reference, e.message(), ops::to_int(&e.code()), Some(e));

                return Ok(match bus_name {
                    Some(bus_name) => failure.with_stamp(BusNameStamp::new(bus_name)),
                    None => failure,
                });
            }
        };

        if let Some(extra) = encoded_envelope
            .get(&"extra".into())
            .filter(|extra| !extra.is_null())
        {
            claimed_envelope.insert("extra", extra.clone());
        }

        let envelope = self.inner.decode(&claimed_envelope)?;

        // nothing signs the reference: the bus it names must be the one of
        // the claimed envelope
        if let Some(bus_name) = bus_name
            && let Some(stamp) = envelope.last_of::<BusNameStamp>(BusNameStamp::CLASS)
            && *stamp.get_bus_name() != bus_name
        {
            return Ok(wrap(
                &reference,
                "The claim check integrity check failed: the reference names another bus than the claimed envelope.",
                0,
                None,
            ));
        }

        Ok(envelope)
    }

    fn as_message_type_aware(&self) -> Option<&dyn MessageTypeAwareSerializerInterface> {
        Some(self)
    }
}

impl MessageTypeAwareSerializerInterface for ClaimCheckSerializer {
    fn get_message_type(
        &self,
        encoded_envelope: &PhpArray,
        trigger_deprecation: bool,
    ) -> Option<String> {
        if trigger_deprecation {
            super::message_type_deprecation(&format!("{}::getMessageType", Self::CLASS));
        }

        if is_claim_reference(encoded_envelope) {
            return header_string(encoded_envelope, TYPE_HEADER);
        }

        self.inner
            .as_message_type_aware()?
            .get_message_type(encoded_envelope, false)
    }
}
