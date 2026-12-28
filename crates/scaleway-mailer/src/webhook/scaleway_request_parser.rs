//! Port of Symfony\Component\Mailer\Bridge\Scaleway\Webhook\ScalewayRequestParser.php.
//!
//! The `LogicException` for a missing `HttpClient` component does not occur:
//! the component is always there.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scaleway-mailer Webhook/ScalewayRequestParser.php

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_cache_contracts::{CacheInterface, Throwable};
use symfony_http_client::{HttpClient, HttpClientInterface};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_mailer::exception::Error as MailerError;
use symfony_mailer::transport::api_support::at;
use symfony_remote_event::PayloadConverterInterface;
use symfony_webhook::client::{AbstractRequestParser, Parsed, RequestClock, SharedClock};
use symfony_webhook::hash::hash_equals;
use symfony_webhook::{Error, Exception, Result};

use super::certificate::{self, Algorithm};
use crate::remote_event::ScalewayPayloadConverter;

/// `Symfony\Component\Mailer\Exception\InvalidArgumentException`.
const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException";

/// `Symfony\Component\HttpFoundation\Exception\JsonException`.
const JSON_EXCEPTION: &str = "Symfony\\Component\\HttpFoundation\\Exception\\JsonException";

const TIMESTAMP_FORMAT: &str = "Y-m-d\\TH:i:s.v\\Z";

/// Retried deliveries keep the timestamp of the original publication.
const TIMESTAMP_TOLERANCE: u64 = 8 * 3600;

/// `__DIR__.'/../Resources/sns-trust-chain.pem'`.
const TRUST_CHAIN: &[u8] = include_bytes!("../../resources/sns-trust-chain.pem");

/// What the parser does with its `CacheInterface $cache`: a cache with any
/// type of item (see [`ScalewayRequestParser::with_cache`]).
pub trait CertificateCache: Send + Sync {
    /// `$cache->get($key, $fetch)`.
    ///
    /// # Errors
    ///
    /// What `fetch` or the cache throws.
    fn get(
        &self,
        key: &[u8],
        fetch: &mut dyn FnMut() -> std::result::Result<Value, Throwable>,
    ) -> std::result::Result<Value, Throwable>;

    /// `$cache->delete($key)`.
    ///
    /// # Errors
    ///
    /// What the cache throws.
    fn delete(&self, key: &[u8]) -> std::result::Result<bool, Throwable>;
}

/// A `CacheInterface` as a [`CertificateCache`].
struct Cache<C: ?Sized>(Arc<C>);

impl<C: CacheInterface + ?Sized> CertificateCache for Cache<C> {
    fn get(
        &self,
        key: &[u8],
        fetch: &mut dyn FnMut() -> std::result::Result<Value, Throwable>,
    ) -> std::result::Result<Value, Throwable> {
        self.0
            .get(key, &mut |_, _| fetch(), None, &mut PhpArray::new())
    }

    fn delete(&self, key: &[u8]) -> std::result::Result<bool, Throwable> {
        self.0.delete(key)
    }
}

/// `final class ScalewayRequestParser extends AbstractRequestParser`:
/// parses SNS-style webhook notifications sent by Scaleway Topics and
/// Events.
///
/// Messages are signed with a certificate referenced by their
/// `SigningCertURL` field. That certificate is only trusted after being
/// validated against the Scaleway CA trust chain bundled with this crate.
///
/// See <https://www.scaleway.com/en/docs/topics-and-events/reference-content/verifying-webhooks/>.
#[derive(Clone, Default)]
pub struct ScalewayRequestParser {
    converter: ScalewayPayloadConverter,
    http_client: Option<Arc<dyn HttpClientInterface>>,
    cache: Option<Arc<dyn CertificateCache>>,
    trust_chain: Option<PathBuf>,
    clock: RequestClock,
}

impl fmt::Debug for ScalewayRequestParser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScalewayRequestParser")
            .field("converter", &self.converter)
            .field("trust_chain", &self.trust_chain)
            .field("clock", &self.clock)
            .finish_non_exhaustive()
    }
}

/// `new RejectWebhookException(406, $message)`.
fn reject(message: impl Into<String>) -> Error {
    Exception::reject(406, message).into()
}

/// `$payload[$key]`, a string.
fn string<'a>(payload: &'a PhpArray, key: &str) -> Option<&'a [u8]> {
    match at(payload, key) {
        Value::String(string) => Some(string.as_bytes()),
        _ => None,
    }
}

/// `SIGNED_KEYS[$type]`.
fn signed_keys(message_type: &[u8]) -> Option<&'static [&'static str]> {
    match message_type {
        b"Notification" => Some(&[
            "Message",
            "MessageId",
            "Subject",
            "Timestamp",
            "TopicArn",
            "Type",
        ]),
        b"SubscriptionConfirmation" | b"UnsubscribeConfirmation" => Some(&[
            "Message",
            "MessageId",
            "SubscribeURL",
            "Timestamp",
            "Token",
            "TopicArn",
            "Type",
        ]),
        _ => None,
    }
}

/// `preg_match('{^https://messaging\.s3\.[a-z]{2}-[a-z]{3}\.scw\.cloud/}i', $url)`.
fn is_signing_cert_url(url: &[u8]) -> bool {
    const PATTERN: &[u8] = b"https://messaging.s3.??-???.scw.cloud/";
    url.len() >= PATTERN.len()
        && PATTERN.iter().zip(url).all(|(&expected, &byte)| {
            if expected == b'?' {
                byte.is_ascii_alphabetic()
            } else {
                byte.eq_ignore_ascii_case(&expected)
            }
        })
}

/// An exception that came through the cache: the parser's own one, or the
/// cache's.
fn cache_error(error: &Throwable) -> Error {
    error.downcast_ref::<Error>().cloned().unwrap_or_else(|| {
        Error::bridge(
            "Psr\\Cache\\CacheException",
            error.to_string(),
            CacheError(Arc::clone(error)),
        )
    })
}

/// What the cache threw.
#[derive(Debug)]
struct CacheError(Throwable);

impl fmt::Display for CacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for CacheError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.0.as_ref())
    }
}

impl ScalewayRequestParser {
    /// `new ScalewayRequestParser($converter, $httpClient)`: without a
    /// client, `HttpClient::create()`.
    #[must_use]
    pub fn new(
        converter: ScalewayPayloadConverter,
        http_client: Option<Arc<dyn HttpClientInterface>>,
    ) -> Self {
        Self {
            converter,
            http_client,
            ..Self::default()
        }
    }

    /// The `$cache` argument: caches the signing certificates to avoid
    /// fetching them on every request.
    #[must_use]
    pub fn with_cache<C: CacheInterface + ?Sized + 'static>(mut self, cache: Arc<C>) -> Self {
        self.cache = Some(Arc::new(Cache(cache)));
        self
    }

    /// The `$trustChain` argument: the path to a PEM file with the CA
    /// certificates that must have issued the signing certificate, in place
    /// of the bundled ones.
    #[must_use]
    pub fn with_trust_chain(mut self, trust_chain: impl Into<PathBuf>) -> Self {
        self.trust_chain = Some(trust_chain.into());
        self
    }

    /// The `$clock` argument: the clock that a timestamp is compared with,
    /// in place of the system's time.
    #[must_use]
    pub fn with_clock(mut self, clock: SharedClock) -> Self {
        self.clock = clock.into();
        self
    }

    /// `verifySignature($payload)`.
    fn verify_signature(&self, payload: &PhpArray) -> Result<()> {
        let text = |key| string(payload, key).unwrap_or_default();
        let message_type = text("Type");
        let Some(keys) = signed_keys(message_type) else {
            return Err(reject(format!(
                "Unsupported message type \"{}\".",
                String::from_utf8_lossy(message_type)
            )));
        };

        let version = text("SignatureVersion");
        let algorithm = match version {
            b"1" => Algorithm::Sha1,
            b"2" => Algorithm::Sha256,
            _ => {
                return Err(reject(format!(
                    "Unsupported signature version \"{}\".",
                    String::from_utf8_lossy(version)
                )));
            }
        };

        let signature = php2rs_compatibility_tools::value::base64::decode_strict(text("Signature"))
            .ok_or_else(|| reject("Signature is invalid."))?;

        let mut signed = Vec::new();
        for key in keys {
            if at(payload, key).is_null() {
                continue;
            }
            let value = string(payload, key).ok_or_else(|| reject("Payload is malformed."))?;
            signed.extend_from_slice(key.as_bytes());
            signed.push(b'\n');
            signed.extend_from_slice(value);
            signed.push(b'\n');
        }

        let cert_url = text("SigningCertURL");
        if !is_signing_cert_url(cert_url) {
            return Err(reject(
                "The signing certificate URL must point to Scaleway over HTTPS.",
            ));
        }

        let verify = |certificate: &[u8]| self.verify(certificate, &signed, &signature, algorithm);
        let Some(cache) = &self.cache else {
            return if verify(&self.fetch_certificate(cert_url)?) {
                Ok(())
            } else {
                Err(reject("Signature is invalid."))
            };
        };

        let key = format!(
            "scaleway_sns_cert.{:032x}",
            twox_hash::XxHash3_128::oneshot(cert_url)
        );
        // the certificate, and whether the cache had it
        let get = || -> Result<(Vec<u8>, bool)> {
            let mut from_cache = true;
            let certificate = cache
                .get(key.as_bytes(), &mut || {
                    from_cache = false;
                    self.fetch_certificate(cert_url)
                        .map(Value::string)
                        .map_err(|error| Arc::new(error) as Throwable)
                })
                .map_err(|error| cache_error(&error))?;
            let certificate = match certificate {
                Value::String(certificate) => certificate.as_bytes().to_vec(),
                _ => Vec::new(),
            };
            Ok((certificate, from_cache))
        };

        let (certificate, from_cache) = get()?;
        if verify(&certificate) {
            return Ok(());
        }
        if from_cache {
            // the certificate might have been rotated since it was cached;
            // retry with a fresh one
            cache
                .delete(key.as_bytes())
                .map_err(|error| cache_error(&error))?;
            if verify(&get()?.0) {
                return Ok(());
            }
        }

        Err(reject("Signature is invalid."))
    }

    /// `verify($certificate, $signedString, $signature, $algo)`.
    fn verify(
        &self,
        certificate: &[u8],
        signed: &[u8],
        signature: &[u8],
        algorithm: Algorithm,
    ) -> bool {
        let file;
        let trust_chain = match &self.trust_chain {
            None => TRUST_CHAIN,
            Some(path) => match std::fs::read(path) {
                Ok(bytes) => {
                    file = bytes;
                    file.as_slice()
                }
                Err(_) => return false,
            },
        };
        certificate::verify(
            certificate,
            trust_chain,
            SystemTime::now(),
            signed,
            signature,
            algorithm,
        )
    }

    /// `fetchCertificate($url)`.
    fn fetch_certificate(&self, url: &[u8]) -> Result<Vec<u8>> {
        self.fetch(url, "Unable to fetch the signing certificate.")
    }

    /// `confirmSubscription($url)`.
    fn confirm_subscription(&self, url: &[u8]) -> Result<()> {
        let https = php2rs_compatibility_tools::value::url::parse_url(url)
            .and_then(|url| url.scheme)
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case(b"https"));
        if !https {
            return Err(reject("The subscription confirmation URL must use HTTPS."));
        }
        self.fetch(url, "Unable to confirm the subscription.")?;
        Ok(())
    }

    /// `$this->getHttpClient()->request('GET', $url)->getContent()`; an
    /// exception of the client becomes a `RejectWebhookException` with
    /// `message`.
    fn fetch(&self, url: &[u8], message: &str) -> Result<Vec<u8>> {
        let rejected =
            |error| Error::from(Exception::reject(406, message).with_previous(Arc::new(error)));
        let response = match &self.http_client {
            Some(client) => client.request("GET", url, PhpArray::new()),
            None => {
                HttpClient::create(PhpArray::new(), 6, 50)?.request("GET", url, PhpArray::new())
            }
        }
        .map_err(rejected)?;
        let content = response.get_content(true).map_err(rejected)?;
        Ok(content.as_bytes().to_vec())
    }
}

impl AbstractRequestParser for ScalewayRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(MethodRequestMatcher::new(["POST"]))
    }

    fn do_parse(&self, request: &mut Request, secret: &str) -> Result<Option<Parsed>> {
        if secret.is_empty() || secret == "0" {
            let message = "A non-empty secret is required.";
            return Err(Error::bridge(
                INVALID_ARGUMENT_EXCEPTION,
                message,
                MailerError::invalid_argument(message),
            ));
        }

        let payload = request.to_array().map_err(|error| {
            if error.is_a(JSON_EXCEPTION) {
                reject("Payload is malformed.")
            } else {
                error.into()
            }
        })?;

        for key in [
            "Type",
            "MessageId",
            "TopicArn",
            "Timestamp",
            "Signature",
            "SignatureVersion",
            "SigningCertURL",
        ] {
            if string(&payload, key).is_none() {
                return Err(reject("Payload is malformed."));
            }
        }
        let text = |key| string(&payload, key).unwrap_or_default();

        if !hash_equals(secret.as_bytes(), text("TopicArn")) {
            return Err(reject("Topic ARN does not match the expected value."));
        }

        let timestamp = DateTimeImmutable::create_from_format(
            TIMESTAMP_FORMAT,
            &String::from_utf8_lossy(text("Timestamp")),
            Some(&DateTimeZone::utc()),
        )
        .map_err(|_| reject("Payload is malformed."))?;

        if self.clock.time().abs_diff(timestamp.get_timestamp()) > TIMESTAMP_TOLERANCE {
            return Err(reject("Timestamp is outside the allowed time window."));
        }

        self.verify_signature(&payload)?;

        match text("Type") {
            b"SubscriptionConfirmation" => {
                self.confirm_subscription(text("SubscribeURL"))?;
                return Ok(None);
            }
            b"UnsubscribeConfirmation" => return Ok(None),
            _ => {}
        }

        let message = match php2rs_compatibility_tools::value::json::decode_assoc(
            text("Message"),
            512,
            false,
        ) {
            Ok(Value::Array(message)) if !at(&message, "type").is_null() => message,
            _ => return Err(reject("Payload is malformed.")),
        };

        match self.converter.convert(&message) {
            Ok(event) => Ok(Some(Parsed::Event(event))),
            Err(e) => Err(Exception::reject(406, e.message())
                .with_previous(Arc::new(e))
                .into()),
        }
    }
}
