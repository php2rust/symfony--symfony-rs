//! Port of Symfony\Component\Mailer\Bridge\Sendgrid\Webhook\SendgridRequestParser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sendgrid-mailer Webhook/SendgridRequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value, base64, ops};
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::request::{ContentValue, Request};
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_mailer::exception::Error as MailerError;
use symfony_mailer::transport::api_support::get;
use symfony_remote_event::PayloadConverterInterface;
use symfony_webhook::client::{AbstractRequestParser, Parsed, RequestClock, SharedClock};
use symfony_webhook::{Error, Exception, Result};

use crate::remote_event::SendgridPayloadConverter;

/// `Symfony\Component\Mailer\Exception\InvalidArgumentException`.
const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException";

/// `TIMESTAMP_TOLERANCE`.
const TIMESTAMP_TOLERANCE: i64 = 300;

const SIGNATURE_HEADER: &str = "X-Twilio-Email-Event-Webhook-Signature";
const TIMESTAMP_HEADER: &str = "X-Twilio-Email-Event-Webhook-Timestamp";

/// `final class SendgridRequestParser extends AbstractRequestParser`.
#[derive(Clone, Debug, Default)]
pub struct SendgridRequestParser {
    converter: SendgridPayloadConverter,
    clock: RequestClock,
}

/// `(bool) $string`.
fn truthy(value: &str) -> bool {
    !value.is_empty() && value != "0"
}

/// The public key `openssl_pkey_get_public()` reads from a PEM.
enum PublicKey {
    Rsa(rsa::PublicKey),
    P256(p256::PublicKey),
}

impl PublicKey {
    /// `openssl_pkey_get_public("-----BEGIN PUBLIC KEY-----\n".chunk_split($secret, 64, "\n")."-----END PUBLIC KEY-----\n")`:
    /// the base64 DER `SubjectPublicKeyInfo` of an RSA or EC P-256 key
    /// (the key types the port reads), `None` when it is not one.
    fn from_secret(secret: &str) -> Option<Self> {
        use p256::pkcs8::DecodePublicKey as _;

        let der = base64::decode_strict(secret.as_bytes())?;
        if let Some(key) = Self::rsa(&der) {
            return Some(Self::Rsa(key));
        }
        p256::PublicKey::from_public_key_der(&der)
            .ok()
            .map(Self::P256)
    }

    /// An RSA `SubjectPublicKeyInfo`. The `rsa` crate's own decoder
    /// refuses moduli under 1024 bits, which OpenSSL reads (sendgrid-php's
    /// test key has 1023), so the size limits are OpenSSL's: none below,
    /// `OPENSSL_RSA_MAX_MODULUS_BITS` (16384) above.
    fn rsa(der: &[u8]) -> Option<rsa::PublicKey> {
        use rsa::pkcs8::der::Decode as _;

        let spki = rsa::pkcs8::SubjectPublicKeyInfoRef::from_der(der).ok()?;
        if spki.algorithm.oid != rsa::pkcs1::ALGORITHM_OID {
            return None;
        }
        let key =
            rsa::pkcs1::RsaPublicKeyRef::from_der(spki.subject_public_key.as_bytes()?).ok()?;
        let n = rsa::BoxedUint::from_be_slice_vartime(key.modulus.as_bytes());
        let e = rsa::BoxedUint::from_be_slice_vartime(key.public_exponent.as_bytes());
        rsa::PublicKey::new_with_size_limits(n, e, 0..=16384).ok()
    }

    /// `1 === openssl_verify($data, $signature, $publicKey,
    /// \OPENSSL_ALGO_SHA256)`.
    fn verify(&self, data: &[u8], signature: &[u8]) -> bool {
        match self {
            Self::Rsa(key) => {
                use rsa::signature::Verifier as _;
                let key = rsa::pkcs1v15::VerifyingKey::<sha2::Sha256>::new(key.clone());
                rsa::pkcs1v15::Signature::try_from(signature)
                    .is_ok_and(|signature| key.verify(data, &signature).is_ok())
            }
            Self::P256(key) => {
                use p256::ecdsa::signature::Verifier as _;
                let key = p256::ecdsa::VerifyingKey::from(key);
                p256::ecdsa::Signature::from_der(signature)
                    .is_ok_and(|signature| key.verify(data, &signature).is_ok())
            }
        }
    }
}

impl SendgridRequestParser {
    /// `new SendgridRequestParser($converter)`.
    #[must_use]
    pub const fn new(converter: SendgridPayloadConverter) -> Self {
        Self {
            converter,
            clock: RequestClock::SYSTEM,
        }
    }

    /// The `$clock` argument: the clock that a timestamp is compared with,
    /// in place of the system's time.
    #[must_use]
    pub fn with_clock(mut self, clock: SharedClock) -> Self {
        self.clock = clock.into();
        self
    }

    /// `validateSignature($signature, $timestamp, $payload, $secret)`:
    /// verify signed event webhook requests.
    ///
    /// See <https://docs.sendgrid.com/for-developers/tracking-events/getting-started-event-webhook-security-features>.
    fn validate_signature(
        signature: &str,
        timestamp: &str,
        payload: &[u8],
        secret: &str,
    ) -> Result<()> {
        if !truthy(secret) {
            let message = "A non-empty secret is required.";
            return Err(Error::bridge(
                INVALID_ARGUMENT_EXCEPTION,
                message,
                MailerError::invalid_argument(message),
            ));
        }

        let mut timestamped_payload = timestamp.as_bytes().to_vec();
        timestamped_payload.extend_from_slice(payload);

        // Sendgrid provides the verification key as base64-encoded DER data. Openssl wants a PEM format, which is a multiline version of the base64 data.
        let Some(public_key) = PublicKey::from_secret(secret) else {
            return Err(Exception::reject(406, "Public key is wrong.").into());
        };

        if !public_key.verify(&timestamped_payload, &base64::decode(signature.as_bytes())) {
            return Err(Exception::reject(406, "Signature is wrong.").into());
        }
        Ok(())
    }
}

impl AbstractRequestParser for SendgridRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["POST"])) as Arc<dyn RequestMatcherInterface>,
            Arc::new(IsJsonRequestMatcher),
        ]))
    }

    fn do_parse(&self, request: &mut Request, secret: &str) -> Result<Option<Parsed>> {
        if truthy(secret) {
            let signature = request
                .headers()
                .get(SIGNATURE_HEADER, None)
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let timestamp = request
                .headers()
                .get(TIMESTAMP_HEADER, None)
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            if !truthy(&signature) || !truthy(&timestamp) {
                return Err(Exception::reject(406, "Signature is required.").into());
            }

            let sent_at = ops::to_int(&Value::from(timestamp.as_str()));
            if (self.clock.time() - sent_at).abs() > TIMESTAMP_TOLERANCE {
                return Err(Exception::reject(
                    406,
                    "Timestamp is outside the allowed time window.",
                )
                .into());
            }

            let content = match request.get_content(false)? {
                ContentValue::String(body) => body,
                ContentValue::Resource(stream) => PhpString::from(stream.contents()),
            };
            Self::validate_signature(&signature, &timestamp, content.as_bytes(), secret)?;
        }

        let content = request.to_array()?;
        let first = get(&Value::Array(content.clone()), 0).clone();
        if ["email", "timestamp", "event", "sg_event_id"]
            .iter()
            .any(|key| get(&first, *key).is_null())
        {
            return Err(Exception::reject(406, "Payload is malformed.").into());
        }

        let mut exception = None;
        let mut events = Vec::with_capacity(content.len());
        for (_, payload) in content.iter() {
            // array_map() of convert(array $payload): a TypeError otherwise
            let Value::Array(payload) = payload else {
                return Err(Exception::reject(406, "Payload is malformed.").into());
            };
            match self.converter.convert(payload) {
                Ok(event) => events.push(event),
                Err(e) => exception = exception.or(Some(e)),
            }
        }
        if events.is_empty()
            && let Some(e) = exception
        {
            return Err(Exception::reject(406, e.message())
                .with_previous(Arc::new(e))
                .into());
        }

        Ok(Some(Parsed::List(events)))
    }
}
