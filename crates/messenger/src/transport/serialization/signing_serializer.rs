//! Port of Symfony\Component\Messenger\Transport\Serialization\SigningSerializer.php:
//! an HMAC over the body and the headers that describe the message, for
//! the message types that must be signed.
//!
//! `hash_hmac()` takes PHP's cryptographic algorithms that `RustCrypto`
//! gives here (`md5`, `sha1`, the SHA-2 family); another name throws the
//! `\ValueError` PHP throws for an unknown one. The writes into the
//! `headers` of the encoded array follow PHP's rules for a value that is
//! not an array (tests/data/signing.json).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Serialization/SigningSerializer.php

use std::fmt;
use std::sync::Arc;

use hmac::{Hmac, KeyInit, Mac};
use php_value::array::Key;
use php_value::error_handler::{self, ErrorLevel};
use php_value::serialize::serialize;
use php_value::value::Object;
use php_value::{PhpArray, PhpString, Thrown, Value, ops};
use subtle::ConstantTimeEq;

use super::php_serializer::wrap;
use super::{SerializerInterface, classes};
use crate::Envelope;
use crate::exception::{ExceptionClass, MessengerException, Result, Throwable};

const STAMP_HEADER_PREFIX: &[u8] = b"X-Message-Stamp-";

/// Tells apart a signature that covers the headers from an older one that
/// covers the body alone. HMACs are written in lowercase hexadecimal, so
/// no older signature can ever start with this marker. The marker also
/// derives the key of the newer scheme, so that a signature stripped of
/// it cannot be replayed as a body-only signature over its own payload.
const SIGNATURE_MARKER: &str = "v2:";

const BODY_SIGN: &str = "Body-Sign";
const SIGN_ALGO: &str = "Sign-Algo";

/// `SigningSerializer` (final).
pub struct SigningSerializer {
    inner: Arc<dyn SerializerInterface>,
    /// A string, or a `\Stringable` that gives it when it is used.
    signing_key: Value,
    signed_message_types: Vec<String>,
    algorithm: String,
}

impl fmt::Debug for SigningSerializer {
    // #[\SensitiveParameter]: the key is not shown.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SigningSerializer")
            .field("signed_message_types", &self.signed_message_types)
            .field("algorithm", &self.algorithm)
            .finish_non_exhaustive()
    }
}

/// What the decoding stopped on: a signature problem, which becomes a
/// decoding failure, or what something else threw.
enum Stop {
    InvalidSignature(String),
    Thrown(Throwable),
}

impl From<Throwable> for Stop {
    fn from(throwable: Throwable) -> Self {
        Self::Thrown(throwable)
    }
}

impl From<Thrown> for Stop {
    fn from(thrown: Thrown) -> Self {
        Self::Thrown(Arc::new(thrown))
    }
}

impl SigningSerializer {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Transport\\Serialization\\SigningSerializer";

    /// `new SigningSerializer($inner, $signingKey, $signedMessageTypes,
    /// $algorithm)`; the algorithm is `sha256` by default.
    pub fn new(
        inner: Arc<dyn SerializerInterface>,
        signing_key: impl Into<PhpString>,
        signed_message_types: Vec<String>,
        algorithm: Option<&str>,
    ) -> Self {
        Self {
            inner,
            signing_key: Value::String(signing_key.into()),
            signed_message_types,
            algorithm: algorithm.unwrap_or("sha256").to_owned(),
        }
    }

    /// The serializer with a `\Stringable` for `$signingKey` (a
    /// `LazyString`), which is read at each use only.
    #[must_use]
    pub fn with_stringable_key(mut self, signing_key: Object) -> Self {
        self.signing_key = Value::Object(signing_key);
        self
    }

    fn should_sign(&self, r#type: &str) -> std::result::Result<bool, Thrown> {
        for signed_type in &self.signed_message_types {
            if classes::is_a(r#type, signed_type)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn has_valid_signature(
        &self,
        encoded_envelope: &PhpArray,
    ) -> std::result::Result<bool, Thrown> {
        let sign = headers_of(encoded_envelope).and_then(|headers| headers.get(&BODY_SIGN.into()));
        let body = encoded_envelope
            .get(&"body".into())
            .cloned()
            .unwrap_or_else(|| Value::from(""));
        let (Some(Value::String(sign)), Value::String(body)) = (sign, &body) else {
            return Ok(false);
        };
        // signatures written before the headers were covered carry no
        // marker and authenticate the body alone
        let body_only = !sign.as_bytes().starts_with(SIGNATURE_MARKER.as_bytes());
        let mut expected = Vec::new();
        if body_only {
            expected.extend(hash_hmac(
                &self.algorithm,
                body.as_bytes(),
                &self.signing_key(true)?,
            )?);
        } else {
            expected.extend_from_slice(SIGNATURE_MARKER.as_bytes());
            expected.extend(hash_hmac(
                &self.algorithm,
                &signed_payload(encoded_envelope),
                &self.signing_key(false)?,
            )?);
        }
        Ok(hash_equals(&expected, sign.as_bytes()))
    }

    /// `hasValidSignature($failure->encodedEnvelope)`.
    fn carries_valid_signature(
        &self,
        failure: &MessengerException,
    ) -> std::result::Result<bool, Thrown> {
        failure
            .encoded_envelope()
            .map_or(Ok(false), |encoded| self.has_valid_signature(encoded))
    }

    fn signing_key(&self, body_only: bool) -> std::result::Result<Vec<u8>, Thrown> {
        let signing_key = ops::to_string(&self.signing_key)?;
        if body_only {
            Ok(signing_key.as_bytes().to_vec())
        } else {
            hash_hmac(
                &self.algorithm,
                SIGNATURE_MARKER.as_bytes(),
                signing_key.as_bytes(),
            )
        }
    }

    /// The signature `encode()` adds to what the inner serializer gave.
    fn sign(&self, envelope: &Envelope, encoded: &mut PhpArray) -> std::result::Result<(), Thrown> {
        let sign = if let Some(failure) = decoding_failure(envelope) {
            // the inner serializer can send the failed envelope again as it
            // is: sign it only when it was signed with this key
            unset_headers(encoded, &[BODY_SIGN, SIGN_ALGO])?;
            self.carries_valid_signature(failure)?
        } else {
            self.should_sign(envelope.message_class())?
        };

        if sign {
            let mut signature = SIGNATURE_MARKER.as_bytes().to_vec();
            signature.extend(hash_hmac(
                &self.algorithm,
                &signed_payload(encoded),
                &self.signing_key(false)?,
            )?);
            set_header(encoded, BODY_SIGN, Value::String(signature.into()))?;
            set_header(encoded, SIGN_ALGO, Value::from(self.algorithm.as_str()))?;
        }
        Ok(())
    }

    fn try_decode(
        &self,
        encoded_envelope: &PhpArray,
        sign: Option<&PhpString>,
    ) -> std::result::Result<Envelope, Stop> {
        if self.has_valid_signature(encoded_envelope)? {
            // A valid signature authenticates the message whatever its
            // type: decode it without peeking. The algorithm is implied by
            // the HMAC itself, so the "Sign-Algo" header isn't consulted
            // here.
            let mut verified = encoded_envelope.clone();
            unset_headers(&mut verified, &[BODY_SIGN, SIGN_ALGO])?;
            let envelope = self.inner.decode(&verified)?;
            let failure = decoding_failure(&envelope);
            let Some(failure) = failure else {
                return Ok(envelope);
            };
            if self.carries_valid_signature(failure)? {
                return Ok(envelope);
            }
            // the failed envelope is decoded again later, so it must keep
            // its signature
            let stamps: Vec<_> = envelope
                .all()
                .iter()
                .flat_map(|(_, stamps)| stamps.iter().cloned())
                .collect();
            return Ok(wrap(
                encoded_envelope,
                failure.message.clone(),
                failure.code,
                failure.previous.clone(),
            )
            .with(stamps));
        }

        let mut envelope = None;
        let mut r#type = if let Some(aware) = self.inner.as_message_type_aware() {
            aware.get_message_type(encoded_envelope).ok_or_else(|| {
                Stop::InvalidSignature(
                    "The message could not be verified and its type could not be determined; refusing to decode it."
                        .to_owned(),
                )
            })?
        } else {
            let decoded = self.inner.decode(encoded_envelope)?;
            let class = decoded.message_class().to_owned();
            envelope = Some(decoded);
            class
        };

        if !self.should_sign(&r#type)? {
            let envelope = match envelope {
                Some(envelope) => envelope,
                None => self.inner.decode(encoded_envelope)?,
            };
            // encode() signs a failure that carries a signed envelope. An
            // unsigned one is forged: it would attach unverified stamps to
            // that envelope.
            if let Some(failure) = decoding_failure(&envelope)
                && self.carries_valid_signature(failure)?
            {
                return Err(Stop::InvalidSignature(
                    "The message is an unsigned decoding failure that carries a signed envelope; refusing to decode it."
                        .to_owned(),
                ));
            }
            // the class of the decoded message is checked too, as it can
            // differ from the type read before decoding
            envelope.message_class().clone_into(&mut r#type);
            if !self.should_sign(&r#type)? {
                return Ok(envelope);
            }
        }

        if sign.is_none() {
            return Err(Stop::InvalidSignature(format!(
                "Message \"{type}\" requires a signature but none was found."
            )));
        }

        let algo = headers_of(encoded_envelope)
            .and_then(|headers| headers.get(&SIGN_ALGO.into()))
            .filter(|algo| !matches!(algo, Value::Null))
            .cloned()
            .unwrap_or_else(|| Value::from(self.algorithm.as_str()));
        if let Value::String(algo) = algo
            && algo.as_bytes() != self.algorithm.as_bytes()
        {
            return Err(Stop::InvalidSignature(format!(
                "Expected \"{}\" signature algorithm for message \"{type}\", \"{}\" given.",
                self.algorithm,
                algo.to_string_lossy()
            )));
        }

        Err(Stop::InvalidSignature(format!(
            "Invalid signature for message \"{type}\"."
        )))
    }
}

impl SerializerInterface for SigningSerializer {
    fn encode(&self, envelope: &Envelope) -> Result<PhpArray> {
        let mut encoded = self.inner.encode(envelope)?;

        if self.signed_message_types.is_empty() {
            return Ok(encoded);
        }

        self.sign(envelope, &mut encoded)
            .map_err(|thrown| Arc::new(thrown) as Throwable)?;
        Ok(encoded)
    }

    fn decode(&self, encoded_envelope: &PhpArray) -> Result<Envelope> {
        // no message type requires signing: act as a pass-through for the
        // inner serializer
        if self.signed_message_types.is_empty() {
            return self.inner.decode(encoded_envelope);
        }

        let sign = match headers_of(encoded_envelope).and_then(|h| h.get(&BODY_SIGN.into())) {
            Some(Value::String(sign)) => Some(sign.clone()),
            _ => None,
        };

        match self.try_decode(encoded_envelope, sign.as_ref()) {
            Ok(envelope) => Ok(envelope),
            Err(Stop::InvalidSignature(message)) => {
                let exception = MessengerException::new(
                    ExceptionClass::InvalidMessageSignature,
                    message.clone(),
                );
                Ok(wrap(
                    encoded_envelope,
                    message,
                    0,
                    Some(Arc::new(exception) as Throwable),
                ))
            }
            Err(Stop::Thrown(thrown))
                if thrown.is_a(ExceptionClass::InvalidMessageSignature.fqcn()) =>
            {
                let code = ops::to_int(&thrown.code());
                Ok(wrap(encoded_envelope, thrown.message(), code, Some(thrown)))
            }
            Err(Stop::Thrown(thrown)) => {
                // returning what the inner serializer throws would lose the
                // stamps that count its retries
                if thrown.is_a(ExceptionClass::MessageDecodingFailed(PhpArray::new()).fqcn()) {
                    return Err(thrown);
                }
                let exception = MessengerException::new(
                    ExceptionClass::MessageDecodingFailed(PhpArray::new()),
                    thrown.message(),
                )
                .with_code(ops::to_int(&thrown.code()))
                .with_previous(thrown);
                Err(Arc::new(exception))
            }
        }
    }
}

/// The message of the envelope, if it is a `MessageDecodingFailedException`.
fn decoding_failure(envelope: &Envelope) -> Option<&MessengerException> {
    envelope
        .get_message()
        .downcast_ref::<MessengerException>()
        .filter(|exception| matches!(exception.class, ExceptionClass::MessageDecodingFailed(_)))
}

/// `$encodedEnvelope['headers']`, when it is an array.
fn headers_of(encoded_envelope: &PhpArray) -> Option<&PhpArray> {
    match encoded_envelope.get(&"headers".into()) {
        Some(Value::Array(headers)) => Some(headers),
        _ => None,
    }
}

/// `unset($encoded['headers'][$name], ...)`, with PHP's errors for a
/// `headers` value that is not an array.
fn unset_headers(encoded: &mut PhpArray, names: &[&str]) -> std::result::Result<(), Thrown> {
    let key = Key::from("headers");
    for name in names {
        match encoded.get_mut(&key) {
            None | Some(Value::Null) => {}
            Some(Value::Array(headers)) => {
                headers.remove(&(*name).into());
            }
            Some(Value::Bool(false)) => {
                error_handler::trigger(
                    ErrorLevel::Deprecated,
                    "Automatic conversion of false to array is deprecated",
                )?;
            }
            Some(Value::String(_)) => {
                return Err(Thrown::new("Error", "Cannot unset string offsets", 0));
            }
            Some(Value::Object(object)) => {
                return Err(Thrown::new(
                    "Error",
                    format!("Cannot use object of type {} as array", object.class()),
                    0,
                ));
            }
            Some(_) => {
                return Err(Thrown::new(
                    "Error",
                    "Cannot unset offset in a non-array variable",
                    0,
                ));
            }
        }
    }
    Ok(())
}

/// `$encoded['headers'][$name] = $value`, with PHP's errors for a
/// `headers` value that is not an array.
fn set_header(encoded: &mut PhpArray, name: &str, value: Value) -> std::result::Result<(), Thrown> {
    let key = Key::from("headers");
    match encoded.get_mut(&key) {
        Some(Value::Array(headers)) => {
            headers.insert(name, value);
            return Ok(());
        }
        None | Some(Value::Null) => {}
        Some(Value::Bool(false)) => {
            error_handler::trigger(
                ErrorLevel::Deprecated,
                "Automatic conversion of false to array is deprecated",
            )?;
        }
        Some(Value::String(_)) => {
            return Err(Thrown::new(
                "TypeError",
                "Cannot access offset of type string on string",
                0,
            ));
        }
        Some(Value::Object(object)) => {
            return Err(Thrown::new(
                "Error",
                format!("Cannot use object of type {} as array", object.class()),
                0,
            ));
        }
        Some(_) => {
            return Err(Thrown::new(
                "Error",
                "Cannot use a scalar value as an array",
                0,
            ));
        }
    }
    let mut headers = PhpArray::new();
    headers.insert(name, value);
    encoded.insert(key, Value::Array(headers));
    Ok(())
}

/// `getSignedPayload()`: the payload the signature covers: the body, plus
/// the headers that decide how the body is turned into an envelope.
/// Transports add headers of their own, so signing every header would
/// break as soon as one of them does.
fn signed_payload(encoded_envelope: &PhpArray) -> Vec<u8> {
    let mut headers: Vec<(Key, Value)> =
        headers_of(encoded_envelope).map_or_else(Vec::new, |headers| {
            headers
                .iter()
                .filter(|(name, _)| match name {
                    Key::Str(name) => {
                        name.as_bytes() == b"type"
                            || name.as_bytes().starts_with(STAMP_HEADER_PREFIX)
                    }
                    Key::Int(_) => false,
                })
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect()
        });

    // transports are free to reorder headers, so the order must not matter
    // (ksort($headers, SORT_STRING): the names as bytes)
    headers.sort_by(|(a, _), (b, _)| a.bytes().cmp(&b.bytes()));
    let mut sorted = PhpArray::new();
    for (name, value) in headers {
        sorted.insert(name, value);
    }

    // serialize() gives an unambiguous encoding of the pair; it is never
    // read back
    let body = encoded_envelope
        .get(&"body".into())
        .cloned()
        .unwrap_or_else(|| Value::from(""));
    serialize(&Value::Array(PhpArray::list([body, Value::Array(sorted)])))
        .as_bytes()
        .to_vec()
}

/// `hash_hmac($algo, $data, $key)`: lowercase hexadecimal.
fn hash_hmac(algo: &str, data: &[u8], key: &[u8]) -> std::result::Result<Vec<u8>, Thrown> {
    fn mac<M: Mac + KeyInit>(data: &[u8], key: &[u8]) -> Vec<u8> {
        // HMAC takes keys of any length.
        let Ok(mut mac) = <M as KeyInit>::new_from_slice(key) else {
            return Vec::new();
        };
        mac.update(data);
        mac.finalize().into_bytes().to_vec()
    }
    let raw = match algo.to_ascii_lowercase().as_str() {
        "md5" => mac::<Hmac<md5::Md5>>(data, key),
        "sha1" => mac::<Hmac<sha1::Sha1>>(data, key),
        "sha224" => mac::<Hmac<sha2::Sha224>>(data, key),
        "sha256" => mac::<Hmac<sha2::Sha256>>(data, key),
        "sha384" => mac::<Hmac<sha2::Sha384>>(data, key),
        "sha512/224" => mac::<Hmac<sha2::Sha512_224>>(data, key),
        "sha512/256" => mac::<Hmac<sha2::Sha512_256>>(data, key),
        "sha512" => mac::<Hmac<sha2::Sha512>>(data, key),
        _ => {
            return Err(Thrown::new(
                "ValueError",
                "hash_hmac(): Argument #1 ($algo) must be a valid cryptographic hashing algorithm",
                0,
            ));
        }
    };
    let mut hex = Vec::with_capacity(raw.len() * 2);
    for byte in raw {
        hex.extend_from_slice(format!("{byte:02x}").as_bytes());
    }
    Ok(hex)
}

/// `hash_equals($known, $user)`: compares in constant time.
fn hash_equals(known: &[u8], user: &[u8]) -> bool {
    known.len() == user.len() && bool::from(known.ct_eq(user))
}
