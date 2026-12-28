//! Port of Symfony\Component\Messenger\Transport\Serialization\SigningSerializer.php:
//! an HMAC over the body and the headers of a message.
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
use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::error_handler::{self, ErrorLevel};
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::value::Object;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value, json, ops};
use subtle::ConstantTimeEq;

use super::php_serializer::wrap;
use super::{SerializerInterface, classes};
use crate::Envelope;
use crate::exception::{ExceptionClass, MessengerException, Result, Throwable};
use crate::middleware::decoding_failure;
use crate::stamp::{Stamp, TrustStamp, UnverifiedDecodingFailureStamp, stamp};

const STAMP_HEADER_PREFIX: &[u8] = b"X-Message-Stamp-";

/// Tells apart a signature that covers the headers from an older one that
/// covers the body alone. HMACs are written in lowercase hexadecimal, so
/// no older signature can ever start with this marker. The marker also
/// derives the key of the newer scheme, so that a signature stripped of
/// it cannot be replayed as a body-only signature over its own payload.
const SIGNATURE_MARKER: &str = "v2:";

/// Marks a message that is signed although nothing verified it: the
/// signature covers this header, so that adding or removing it breaks the
/// signature.
const UNVERIFIED_HEADER: &str = "Sign-Trust";

/// Lists the headers the signature covers, in addition to the headers that
/// describe the message ("type", "Sign-Trust" and the stamps), which are
/// signed whenever present. Transports add headers of their own, so the
/// other headers that are not listed are dropped instead of breaking the
/// signature. Without other headers to sign, the list is left out, so that
/// the message is signed as before the list existed.
const SIGNED_HEADERS: &str = "Sign-Headers";

/// Never signed: `AmqpSender` moves it to a property of the AMQP message,
/// and the serializers read the format from their configuration instead.
const CONTENT_TYPE_HEADER: &str = "Content-Type";

const BODY_SIGN: &str = "Body-Sign";
const SIGN_ALGO: &str = "Sign-Algo";

/// `string|\Stringable|non-empty-list<string|\Stringable> $signingKey`:
/// the key, or the keys to rotate it. The first one signs, all of them
/// verify. A `\Stringable` (a `LazyString`) is read at each use only.
#[derive(Clone)]
pub struct SigningKeys(Vec<Value>);

impl fmt::Debug for SigningKeys {
    // #[\SensitiveParameter]: the keys are not shown.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SigningKeys").finish_non_exhaustive()
    }
}

impl From<&str> for SigningKeys {
    fn from(key: &str) -> Self {
        Self(vec![Value::from(key)])
    }
}

impl From<PhpString> for SigningKeys {
    fn from(key: PhpString) -> Self {
        Self(vec![Value::String(key)])
    }
}

impl From<Object> for SigningKeys {
    fn from(key: Object) -> Self {
        Self(vec![Value::Object(key)])
    }
}

impl From<Vec<Value>> for SigningKeys {
    fn from(keys: Vec<Value>) -> Self {
        Self(keys)
    }
}

impl From<&PhpArray> for SigningKeys {
    fn from(keys: &PhpArray) -> Self {
        Self(keys.values().cloned().collect())
    }
}

/// `SigningSerializer` (final): signs every message, and refuses a message
/// without a valid signature before reading it.
pub struct SigningSerializer {
    inner: Arc<dyn SerializerInterface>,
    signing_keys: SigningKeys,
    algorithm: String,
    accept_unverified: bool,
    /// The message types that require a signature, when not every message
    /// is signed.
    signed_message_types: Option<Vec<String>>,
}

impl fmt::Debug for SigningSerializer {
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

fn throwable(thrown: Thrown) -> Throwable {
    Arc::new(thrown)
}

fn invalid_argument(message: &str) -> Throwable {
    MessengerException::new(ExceptionClass::InvalidArgument, message).into()
}

/// `str_starts_with($sign, self::SIGNATURE_MARKER)`.
fn covers_headers(sign: &PhpString) -> bool {
    sign.as_bytes().starts_with(SIGNATURE_MARKER.as_bytes())
}

/// `array_merge(...array_values($envelope->all()))`.
fn stamps_of(envelope: &Envelope) -> Vec<Stamp> {
    envelope
        .all()
        .iter()
        .flat_map(|(_, stamps)| stamps.iter().cloned())
        .collect()
}

impl SigningSerializer {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Transport\\Serialization\\SigningSerializer";

    /// `new SigningSerializer($inner, $signingKey, $algorithm,
    /// $acceptUnverified)`; the algorithm is `sha256` by default.
    /// `$acceptUnverified` is whether to accept the messages signed as
    /// unverified, as the serializer of a failure transport does.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` without a key, or for an empty one.
    pub fn new(
        inner: Arc<dyn SerializerInterface>,
        signing_key: impl Into<SigningKeys>,
        algorithm: Option<&str>,
        accept_unverified: bool,
    ) -> Result<Self> {
        let signing_keys = signing_key.into();
        if signing_keys.0.is_empty() {
            return Err(invalid_argument("At least one signing key is required."));
        }

        // a lazy key is not resolved here, signing_key() checks it once
        // resolved
        if signing_keys
            .0
            .iter()
            .any(|key| matches!(key, Value::String(key) if key.as_bytes().is_empty()))
        {
            return Err(invalid_argument("A non-empty signing key is required."));
        }

        Ok(Self {
            inner,
            signing_keys,
            algorithm: algorithm.unwrap_or("sha256").to_owned(),
            accept_unverified,
            signed_message_types: None,
        })
    }

    /// `new SigningSerializer($inner, $signingKey, $signedMessageTypes,
    /// $algorithm)`: the constructor before Symfony 8.2, which triggers a
    /// deprecation notice.
    ///
    /// # Errors
    ///
    /// Those of [`new()`](Self::new).
    pub fn with_signed_message_types(
        inner: Arc<dyn SerializerInterface>,
        signing_key: impl Into<SigningKeys>,
        signed_message_types: Vec<String>,
        algorithm: Option<&str>,
    ) -> Result<Self> {
        let serializer =
            Self::for_message_types(inner, signing_key, signed_message_types, algorithm)?;
        symfony_deprecation_contracts::trigger_deprecation(
            b"symfony/messenger",
            b"8.2",
            format!(
                "Passing a list of message types to \"{}::__construct()\" is deprecated, pass the algorithm instead to sign every message.",
                Self::CLASS
            )
            .as_bytes(),
        );
        Ok(serializer)
    }

    /// `SigningSerializer::forMessageTypes($inner, $signingKey,
    /// $signedMessageTypes, $algorithm)` (internal): signs only the
    /// messages of the given types, for the transports that do not sign
    /// every message.
    ///
    /// # Errors
    ///
    /// Those of [`new()`](Self::new).
    pub fn for_message_types(
        inner: Arc<dyn SerializerInterface>,
        signing_key: impl Into<SigningKeys>,
        signed_message_types: Vec<String>,
        algorithm: Option<&str>,
    ) -> Result<Self> {
        let mut serializer = Self::new(inner, signing_key, algorithm, false)?;
        serializer.signed_message_types = Some(signed_message_types);
        Ok(serializer)
    }

    fn should_sign(&self, r#type: &str) -> Result<bool> {
        for signed_type in self.signed_message_types.iter().flatten() {
            if classes::is_a(r#type, signed_type).map_err(throwable)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn has_valid_signature(
        &self,
        encoded_envelope: &PhpArray,
        accept_body_only: bool,
    ) -> Result<bool> {
        let sign = headers_of(encoded_envelope).and_then(|headers| headers.get(&BODY_SIGN.into()));
        let body = encoded_envelope
            .get(&"body".into())
            .filter(|body| !body.is_null())
            .cloned()
            .unwrap_or_else(|| Value::from(""));
        let (Some(Value::String(sign)), Value::String(body)) = (sign, &body) else {
            return Ok(false);
        };

        // signatures written before the headers were covered carry no
        // marker and authenticate the body alone
        let body_only = !covers_headers(sign);
        if body_only && !accept_body_only {
            return Ok(false);
        }

        let payload = if body_only {
            body.as_bytes().to_vec()
        } else {
            match signed_payload(encoded_envelope) {
                Some(payload) => payload,
                None => return Ok(false),
            }
        };

        for key in &self.signing_keys.0 {
            let mut expected = Vec::new();
            if !body_only {
                expected.extend_from_slice(SIGNATURE_MARKER.as_bytes());
            }
            expected.extend(
                hash_hmac(
                    &self.algorithm,
                    &payload,
                    &self.signing_key(key, body_only)?,
                )
                .map_err(throwable)?,
            );
            if hash_equals(&expected, sign.as_bytes()) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `hasValidSignature($failure->encodedEnvelope, $acceptBodyOnly)`.
    fn carries_valid_signature(
        &self,
        failure: &MessengerException,
        accept_body_only: bool,
    ) -> Result<bool> {
        failure.encoded_envelope().map_or(Ok(false), |encoded| {
            self.has_valid_signature(encoded, accept_body_only)
        })
    }

    fn signing_key(&self, key: &Value, body_only: bool) -> Result<Vec<u8>> {
        let key = ops::to_string(key).map_err(throwable)?;
        if key.as_bytes().is_empty() {
            return Err(invalid_argument("A non-empty signing key is required."));
        }

        if body_only {
            Ok(key.as_bytes().to_vec())
        } else {
            hash_hmac(&self.algorithm, SIGNATURE_MARKER.as_bytes(), key.as_bytes())
                .map_err(throwable)
        }
    }

    /// The signature `encode()` adds to what the inner serializer gave.
    fn sign(&self, envelope: &Envelope, encoded: &mut PhpArray) -> Result<()> {
        let sign_all = self.signed_message_types.is_none();
        let mut trusted = TrustStamp::is_envelope_trusted(envelope);

        let sign = if let Some(failure) = decoding_failure(envelope) {
            // the inner serializer can send the failed envelope again as it
            // is: it must have been signed with one of the keys, and not as
            // unverified
            unset_headers(
                encoded,
                &[BODY_SIGN, SIGN_ALGO, UNVERIFIED_HEADER, SIGNED_HEADERS],
            )
            .map_err(throwable)?;
            trusted = trusted
                && self.carries_valid_signature(failure, false)?
                && !failure.encoded_envelope().is_some_and(is_unverified);
            // a message refused for its signature stays refused: signing its
            // failure, even as unverified, would let a failure transport
            // accept it
            let refused = failure.previous.as_ref().is_some_and(|previous| {
                previous.is_a(ExceptionClass::InvalidMessageSignature.fqcn())
            });
            !refused && (sign_all || self.carries_valid_signature(failure, true)?)
        } else if sign_all {
            true
        } else if self.should_sign(envelope.message_class())? {
            trigger_signed_message_type_deprecation(envelope.message_class());
            true
        } else {
            false
        };
        if !sign {
            return Ok(());
        }

        if trusted {
            unset_headers(encoded, &[UNVERIFIED_HEADER]).map_err(throwable)?;
        } else {
            set_header(encoded, UNVERIFIED_HEADER, Value::from("unverified")).map_err(throwable)?;
        }

        unset_headers(encoded, &[SIGNED_HEADERS]).map_err(throwable)?;
        let names: Vec<Value> = headers_of(encoded)
            .into_iter()
            .flat_map(PhpArray::iter)
            .map(|(name, _)| name.bytes().into_owned())
            .filter(|name| {
                name.as_slice() != CONTENT_TYPE_HEADER.as_bytes() && !describes_the_message(name)
            })
            .map(Value::string)
            .collect();
        if !names.is_empty() {
            let list = json_encode(&Value::Array(PhpArray::list(names)))?;
            set_header(encoded, SIGNED_HEADERS, Value::from(list)).map_err(throwable)?;
        }

        let mut signature = SIGNATURE_MARKER.as_bytes().to_vec();
        signature.extend(
            hash_hmac(
                &self.algorithm,
                &signed_payload(encoded).unwrap_or_default(),
                &self.signing_key(&self.signing_keys.0[0], false)?,
            )
            .map_err(throwable)?,
        );
        set_header(encoded, BODY_SIGN, Value::String(signature.into())).map_err(throwable)?;
        set_header(encoded, SIGN_ALGO, Value::from(self.algorithm.as_str())).map_err(throwable)
    }

    /// The part of `decode()` inside `try`. The headers that a signature
    /// does not cover are removed from `encoded_envelope`.
    fn try_decode(
        &self,
        encoded_envelope: &mut PhpArray,
        sign: Option<&PhpString>,
    ) -> std::result::Result<Envelope, Stop> {
        let sign_all = self.signed_message_types.is_none();
        let signed = self.has_valid_signature(encoded_envelope, !sign_all)?;
        let signed_envelope = if signed {
            if sign.is_some_and(covers_headers) {
                // the inner serializer only gets the signed headers, and so
                // does a decode failure, as a failure transport signs it
                // again
                keep_signed_headers(encoded_envelope);
            }

            // The algorithm is implied by the HMAC itself, so the
            // "Sign-Algo" header isn't consulted here.
            let mut verified = encoded_envelope.clone();
            unset_headers(
                &mut verified,
                &[BODY_SIGN, SIGN_ALGO, UNVERIFIED_HEADER, SIGNED_HEADERS],
            )
            .map_err(throwable)?;
            Some(verified)
        } else {
            None
        };

        if let Some(signed_envelope) = &signed_envelope
            && !is_unverified(encoded_envelope)
        {
            return Ok(self.decode_verified(encoded_envelope, signed_envelope, sign)?);
        }

        if sign_all {
            let Some(signed_envelope) = signed_envelope.filter(|_| self.accept_unverified) else {
                // nothing that the signature does not cover is read: neither
                // the type of the message nor its stamps
                return Err(Stop::InvalidSignature(self.refusal(
                    encoded_envelope,
                    signed,
                    sign,
                )));
            };

            // the type of a message signed as unverified is not read, as the
            // handlers that require a signature refuse such a message
            let envelope = self.inner.decode(&signed_envelope)?;
            if decoding_failure(&envelope).is_none() {
                return Ok(envelope.with_stamp(TrustStamp::untrusted()));
            }

            // a claim reference it carries is verified only once retrieved:
            // the stamps of this failure must not reach the signed message
            // it resolves to
            let stamps = stamps_of(&envelope);
            return Ok(envelope.with([
                stamp(UnverifiedDecodingFailureStamp::new(stamps, Vec::new())),
                stamp(TrustStamp::untrusted()),
            ]));
        }

        self.decode_unverified(encoded_envelope, signed_envelope.as_ref(), sign)
    }

    /// The decoding of a message with a valid signature, which is not
    /// signed as unverified.
    fn decode_verified(
        &self,
        encoded_envelope: &PhpArray,
        signed_envelope: &PhpArray,
        sign: Option<&PhpString>,
    ) -> Result<Envelope> {
        let sign_all = self.signed_message_types.is_none();
        // a body-only signature leaves the headers unverified
        let trust: Vec<Stamp> = if sign.is_some_and(covers_headers) {
            vec![stamp(TrustStamp::trusted())]
        } else {
            Vec::new()
        };

        // A valid signature authenticates the message whatever its type:
        // decode it without peeking.
        let envelope = match self.inner.decode(signed_envelope) {
            Ok(envelope) => envelope,
            Err(e) => {
                // the stamps that count the retries are lost when the inner
                // serializer throws, so the failure should not be retried
                let code = ops::to_int(&e.code());
                let message = e.message();
                let previous = MessengerException::new(
                    ExceptionClass::UnrecoverableMessageHandling,
                    message.clone(),
                )
                .with_code(code)
                .with_previous(e);
                return Ok(wrap(encoded_envelope, message, code, Some(previous.into())).with(trust));
            }
        };

        if let Some(failure) = decoding_failure(&envelope)
            && !self.carries_valid_signature(failure, !sign_all)?
        {
            // the failed envelope is decoded again later, so it must keep
            // its signature
            return Ok(wrap(
                encoded_envelope,
                failure.message.clone(),
                failure.code,
                failure.previous.clone(),
            )
            .with(stamps_of(&envelope))
            .with(trust));
        }

        if !sign_all && self.should_sign(envelope.message_class())? {
            trigger_signed_message_type_deprecation(envelope.message_class());
        }

        Ok(envelope.with(trust))
    }

    /// Why a serializer that signs every message refuses one.
    fn refusal(
        &self,
        encoded_envelope: &PhpArray,
        signed: bool,
        sign: Option<&PhpString>,
    ) -> String {
        if signed {
            return "The message is signed as unverified: only a failure transport accepts it."
                .to_owned();
        }
        let Some(sign) = sign else {
            return "The message requires a signature but none was found.".to_owned();
        };
        if !covers_headers(sign) {
            return "The signature of the message does not cover its headers.".to_owned();
        }
        match self.other_algorithm(encoded_envelope) {
            Some(algo) => format!(
                "Expected \"{}\" signature algorithm, \"{algo}\" given.",
                self.algorithm
            ),
            None => "Invalid message signature.".to_owned(),
        }
    }

    /// The `Sign-Algo` header, when it is a string that names another
    /// algorithm.
    fn other_algorithm(&self, encoded_envelope: &PhpArray) -> Option<String> {
        match headers_of(encoded_envelope)?.get(&SIGN_ALGO.into())? {
            Value::String(algo) if algo.as_bytes() != self.algorithm.as_bytes() => {
                Some(algo.to_string_lossy().into_owned())
            }
            _ => None,
        }
    }

    /// The decoding of a message that nothing verified, by a serializer
    /// that signs only some message types.
    fn decode_unverified(
        &self,
        encoded_envelope: &PhpArray,
        signed_envelope: Option<&PhpArray>,
        sign: Option<&PhpString>,
    ) -> std::result::Result<Envelope, Stop> {
        let signed = signed_envelope.is_some();
        // a message signed as unverified is read like an unsigned one: the
        // signature only tells that this key signed it as such
        let unverified_envelope = signed_envelope.unwrap_or(encoded_envelope);
        let mut envelope = None;
        let mut r#type = if let Some(aware) = self.inner.as_message_type_aware() {
            aware
                .get_message_type(unverified_envelope, false)
                .ok_or_else(|| {
                    Stop::InvalidSignature(
                        "The message could not be verified and its type could not be determined; refusing to decode it."
                            .to_owned(),
                    )
                })?
        } else {
            let decoded = self.inner.decode(unverified_envelope)?;
            let class = decoded.message_class().to_owned();
            envelope = Some(decoded);
            class
        };

        if !self.should_sign(&r#type)? {
            let envelope = match envelope {
                Some(envelope) => envelope,
                None => self.inner.decode(unverified_envelope)?,
            };
            let trust: Vec<Stamp> = if signed {
                vec![stamp(TrustStamp::untrusted())]
            } else {
                Vec::new()
            };

            if let Some(failure) = decoding_failure(&envelope) {
                // encode() signs a failure that carries a signed envelope. An
                // unsigned one is forged: it would attach unverified stamps
                // to that envelope.
                if !signed && self.carries_valid_signature(failure, true)? {
                    return Err(Stop::InvalidSignature(
                        "The message is an unsigned decoding failure that carries a signed envelope; refusing to decode it."
                            .to_owned(),
                    ));
                }

                // a claim reference it carries is verified only once
                // retrieved: the stamps of this failure must not reach the
                // signed message it resolves to
                let stamps = stamps_of(&envelope);
                let types = self.signed_message_types.clone().unwrap_or_default();
                return Ok(envelope
                    .with_stamp(UnverifiedDecodingFailureStamp::new(stamps, types))
                    .with(trust));
            }

            // the class of the decoded message is checked too, as it can
            // differ from the type read before decoding
            envelope.message_class().clone_into(&mut r#type);
            if !self.should_sign(&r#type)? {
                return Ok(envelope.with(trust));
            }
        }

        if signed {
            return Err(Stop::InvalidSignature(format!(
                "Message \"{type}\" requires a verified signature, but it is signed as unverified."
            )));
        }

        // !$sign
        if sign.is_none_or(|sign| matches!(sign.as_bytes(), b"" | b"0")) {
            return Err(Stop::InvalidSignature(format!(
                "Message \"{type}\" requires a signature but none was found."
            )));
        }

        if let Some(algo) = self.other_algorithm(encoded_envelope) {
            return Err(Stop::InvalidSignature(format!(
                "Expected \"{}\" signature algorithm for message \"{type}\", \"{algo}\" given.",
                self.algorithm
            )));
        }

        Err(Stop::InvalidSignature(format!(
            "Invalid signature for message \"{type}\"."
        )))
    }
}

fn trigger_signed_message_type_deprecation(r#type: &str) {
    symfony_deprecation_contracts::trigger_deprecation(
        b"symfony/messenger",
        b"8.2",
        format!(
            "Signing only the messages that require a signature, such as \"{type}\", is deprecated. Set the \"sign\" option of their transport to sign every message. In 9.0, their handlers will refuse the messages of transports that do not sign every message."
        )
        .as_bytes(),
    );
}

/// `json_encode($names, \JSON_THROW_ON_ERROR | \JSON_UNESCAPED_SLASHES |
/// \JSON_UNESCAPED_UNICODE)`.
fn json_encode(value: &Value) -> Result<String> {
    let encoded = json::encode(
        value,
        json::JSON_UNESCAPED_SLASHES | json::JSON_UNESCAPED_UNICODE,
        512,
    );
    match encoded {
        Ok(json::Encoded {
            json: Some(json), ..
        }) => Ok(json),
        Ok(json::Encoded { error, .. }) => {
            let (message, code) = error.map_or(("", 0), |error| (error.message(), error.code()));
            Err(throwable(Thrown::new("JsonException", message, code)))
        }
        Err(json::EncodeFailure::Json { error, .. }) => Err(throwable(Thrown::new(
            "JsonException",
            error.message(),
            error.code(),
        ))),
        Err(json::EncodeFailure::Thrown(thrown)) => Err(throwable(thrown)),
    }
}

impl SerializerInterface for SigningSerializer {
    fn encode(&self, envelope: &Envelope) -> Result<PhpArray> {
        let mut encoded = self.inner.encode(envelope)?;

        if self.signs_nothing() {
            return Ok(encoded);
        }

        self.sign(envelope, &mut encoded)?;
        Ok(encoded)
    }

    fn decode(&self, encoded_envelope: &PhpArray) -> Result<Envelope> {
        // no message type requires signing: act as a pass-through for the
        // inner serializer
        if self.signs_nothing() {
            return self.inner.decode(encoded_envelope);
        }

        let sign = match headers_of(encoded_envelope).and_then(|h| h.get(&BODY_SIGN.into())) {
            Some(Value::String(sign)) => Some(sign.clone()),
            _ => None,
        };

        let mut encoded_envelope = encoded_envelope.clone();
        match self.try_decode(&mut encoded_envelope, sign.as_ref()) {
            Ok(envelope) => Ok(envelope),
            Err(Stop::InvalidSignature(message)) => {
                let exception = MessengerException::new(
                    ExceptionClass::InvalidMessageSignature,
                    message.clone(),
                );
                Ok(wrap(
                    &encoded_envelope,
                    message,
                    0,
                    Some(Arc::new(exception) as Throwable),
                ))
            }
            Err(Stop::Thrown(thrown))
                if thrown.is_a(ExceptionClass::InvalidMessageSignature.fqcn()) =>
            {
                let code = ops::to_int(&thrown.code());
                Ok(wrap(
                    &encoded_envelope,
                    thrown.message(),
                    code,
                    Some(thrown),
                ))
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

impl SigningSerializer {
    /// `[] === $this->signedMessageTypes`.
    fn signs_nothing(&self) -> bool {
        self.signed_message_types
            .as_ref()
            .is_some_and(Vec::is_empty)
    }
}

/// `isset($encodedEnvelope['headers'][self::UNVERIFIED_HEADER])`.
fn is_unverified(encoded_envelope: &PhpArray) -> bool {
    headers_of(encoded_envelope)
        .and_then(|headers| headers.get(&UNVERIFIED_HEADER.into()))
        .is_some_and(|value| !value.is_null())
}

/// Keeps the headers that the signature covers, the signature itself and
/// the content type.
fn keep_signed_headers(encoded_envelope: &mut PhpArray) {
    let Some(covered) = signed_headers(encoded_envelope) else {
        return;
    };
    let Some(Value::Array(headers)) = encoded_envelope.get_mut(&"headers".into()) else {
        return;
    };
    let mut kept = PhpArray::new();
    for (name, value) in headers.iter() {
        let is_own = [BODY_SIGN, SIGN_ALGO, CONTENT_TYPE_HEADER]
            .iter()
            .any(|own| name.bytes().as_ref() == own.as_bytes());
        if is_own || covered.contains_key(name) {
            kept.insert(name.clone(), value.clone());
        }
    }
    *headers = kept;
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

/// `getSignedPayload()`: the body and the signed headers as the payload
/// the signature covers, or `None` when a signed header is missing.
fn signed_payload(encoded_envelope: &PhpArray) -> Option<Vec<u8>> {
    let mut headers: Vec<(Key, Value)> = signed_headers(encoded_envelope)?
        .iter()
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();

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
        .filter(|body| !body.is_null())
        .cloned()
        .unwrap_or_else(|| Value::from(""));
    Some(
        serialize(&Value::Array(PhpArray::list([body, Value::Array(sorted)])))
            .as_bytes()
            .to_vec(),
    )
}

/// `getSignedHeaders()`: the headers that a signature covering the headers
/// covers, or `None` when a listed header is missing.
///
/// The headers that describe the message are signed whenever present.
/// Adding such a header breaks the signature, as before the list existed.
/// The list itself is signed, so that a signature with a list never
/// matches a signature without a list.
fn signed_headers(encoded_envelope: &PhpArray) -> Option<PhpArray> {
    let Some(headers) = headers_of(encoded_envelope) else {
        return Some(PhpArray::new());
    };
    let mut signed: PhpArray = headers
        .iter()
        .filter(|(name, _)| describes_the_message(&name.bytes()))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    let Some(list) = headers.get(&SIGNED_HEADERS.into()) else {
        return Some(signed);
    };

    let Value::String(names) = list else {
        return None;
    };
    let Ok(Value::Array(names)) = json::decode_assoc(names.as_bytes(), 2, false) else {
        return None;
    };
    if !names.is_list() {
        return None;
    }

    signed.insert(SIGNED_HEADERS, list.clone());
    for name in names.values() {
        let Value::String(name) = name else {
            return None;
        };
        let name = Key::from_bytes(name.as_bytes());
        let value = headers.get(&name)?.clone();
        signed.insert(name, value);
    }

    Some(signed)
}

/// `describesTheMessage($name)`.
fn describes_the_message(name: &[u8]) -> bool {
    name == b"type" || name == UNVERIFIED_HEADER.as_bytes() || name.starts_with(STAMP_HEADER_PREFIX)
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
