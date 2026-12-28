//! `RequestParser`: the webhooks this component's own `Transport` sends,
//! signed with an HMAC of the event name, id and body, or as the Standard
//! Webhooks specification tells.
//!
//! Upstream: symfony/webhook Client/RequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_clock::SharedClock;
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::header_bag::HeaderBag;
use symfony_http_foundation::request::{ContentValue, Request};
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_remote_event::RemoteEvent;

use super::abstract_request_parser::AbstractRequestParser;
use super::request_parser_interface::Parsed;
use crate::exception::{Exception, ExceptionClass, Result};
use crate::hash::{hash_equals, legacy_signature};
use crate::server::SignatureFormat;
use crate::standard_webhooks_signature;

/// `RequestParser`.
#[derive(Clone, Debug)]
pub struct RequestParser {
    algo: String,
    signature_header_name: String,
    event_header_name: String,
    id_header_name: String,
    timestamp_header_name: String,
    format: SignatureFormat,
    timestamp_tolerance: i64,
    clock: Option<SharedClock>,
}

impl Default for RequestParser {
    fn default() -> Self {
        Self::new("sha256", "Webhook-Signature", "Webhook-Event", "Webhook-Id")
    }
}

impl RequestParser {
    /// `new RequestParser($algo, $signatureHeaderName, $eventHeaderName,
    /// $idHeaderName)`; [`RequestParser::default`] for the defaults.
    pub fn new(
        algo: impl Into<String>,
        signature_header_name: impl Into<String>,
        event_header_name: impl Into<String>,
        id_header_name: impl Into<String>,
    ) -> Self {
        Self {
            algo: algo.into(),
            signature_header_name: signature_header_name.into(),
            event_header_name: event_header_name.into(),
            id_header_name: id_header_name.into(),
            timestamp_header_name: "Webhook-Timestamp".to_owned(),
            format: SignatureFormat::Legacy,
            timestamp_tolerance: 300,
            clock: None,
        }
    }

    /// The constructor's `$timestampHeaderName`.
    #[must_use]
    pub fn with_timestamp_header_name(mut self, name: impl Into<String>) -> Self {
        self.timestamp_header_name = name.into();
        self
    }

    /// The constructor's `$format`.
    #[must_use]
    pub fn with_format(mut self, format: SignatureFormat) -> Self {
        self.format = format;
        self
    }

    /// The constructor's `$timestampTolerance`, in seconds; zero accepts any
    /// timestamp.
    #[must_use]
    pub fn with_timestamp_tolerance(mut self, seconds: i64) -> Self {
        self.timestamp_tolerance = seconds;
        self
    }

    /// The constructor's `$clock`.
    #[must_use]
    pub fn with_clock(mut self, clock: Option<SharedClock>) -> Self {
        self.clock = clock;
        self
    }

    /// `verifySignature($headers, $body, $secret)`: the scheme of the entry
    /// that authenticated the request.
    fn verify_signature(
        &self,
        headers: &HeaderBag,
        body: &[u8],
        secret: &str,
    ) -> Result<SignatureFormat> {
        // the header may carry several whitespace-separated entries, one per secret during a
        // rotation; each expectation is computed once so that the number of entries a request
        // can carry does not drive the CPU cost of rejecting it
        let signature = header(headers, &self.signature_header_name);
        let matches = |expected: &[u8]| {
            signature
                .as_bytes()
                .split(|byte| b" \t\n\r\x0b\x0c".contains(byte))
                .filter(|candidate| !candidate.is_empty())
                .any(|candidate| hash_equals(expected, candidate))
        };
        let id = header(headers, &self.id_header_name);

        // the Standard Webhooks entry comes first, so that a request carrying both is replay-bounded
        if SignatureFormat::Legacy != self.format
            && let Some(timestamp) = headers.get(&self.timestamp_header_name, None)
            && matches(&standard_webhooks_signature::sign(
                id.as_bytes(),
                timestamp.as_bytes(),
                body,
                secret,
            )?)
        {
            self.check_timestamp(timestamp.as_bytes())?;

            return Ok(SignatureFormat::Standard);
        }

        if SignatureFormat::Standard != self.format
            && let Some(event) = headers.get(&self.event_header_name, None)
            && matches(&legacy_signature(
                &self.algo,
                event.as_bytes(),
                id.as_bytes(),
                body,
                secret,
            )?)
        {
            return Ok(SignatureFormat::Legacy);
        }

        Err(Exception::reject(406, "Signature is wrong.").into())
    }

    fn check_timestamp(&self, timestamp: &[u8]) -> Result<()> {
        if 0 >= self.timestamp_tolerance {
            return Ok(());
        }

        let now = standard_webhooks_signature::timestamp(self.clock.as_ref());

        // a value PHP cannot read as an integer is not a timestamp we can bound
        if read_timestamp(timestamp).is_none_or(|timestamp| {
            now.abs_diff(timestamp) > self.timestamp_tolerance.unsigned_abs()
        }) {
            return Err(Exception::reject(
                406,
                format!(
                    "The \"{}\" HTTP request header is outside the accepted window.",
                    self.timestamp_header_name
                ),
            )
            .into());
        }
        Ok(())
    }
}

/// `(int) $timestamp`, for digits after an optional minus sign. PHP gives
/// its largest or smallest int for more digits than an int has.
fn read_timestamp(timestamp: &[u8]) -> Option<i64> {
    let digits = timestamp.strip_prefix(b"-").unwrap_or(timestamp);
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let limit = if digits.len() == timestamp.len() {
        i64::MAX
    } else {
        i64::MIN
    };
    Some(str::from_utf8(timestamp).ok()?.parse().unwrap_or(limit))
}

/// `eventName($payload)`.
fn event_name(payload: &PhpArray) -> Result<PhpString> {
    match payload.get(&"type".into()) {
        Some(Value::String(name)) => Ok(name.clone()),
        _ => Err(Exception::reject(
            406,
            "The payload is missing the \"type\" key holding the event name.",
        )
        .into()),
    }
}

/// `$headers->get($name)`, `''` for `null`.
fn header(headers: &HeaderBag, name: &str) -> PhpString {
    headers.get(name, None).unwrap_or_default()
}

impl AbstractRequestParser for RequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["POST"])) as Arc<dyn RequestMatcherInterface>,
            Arc::new(IsJsonRequestMatcher),
        ]))
    }

    fn do_parse(&self, request: &mut Request, secret: &str) -> Result<Option<Parsed>> {
        if secret.is_empty() {
            return Err(Exception::new(
                ExceptionClass::InvalidArgument,
                "A non-empty secret is required.",
            )
            .into());
        }

        let mut required = vec![&self.signature_header_name, &self.id_header_name];
        match self.format {
            SignatureFormat::Legacy => required.push(&self.event_header_name),
            SignatureFormat::Standard => required.push(&self.timestamp_header_name),
            SignatureFormat::Transitional => {}
        }

        for header in required {
            if !request.headers().has(header) {
                return Err(Exception::reject(
                    406,
                    format!("Missing \"{header}\" HTTP request signature header."),
                )
                .into());
            }
        }

        let body = match request.get_content(false)? {
            ContentValue::String(body) => body,
            ContentValue::Resource(stream) => PhpString::from(stream.contents()),
        };
        let verified = self.verify_signature(request.headers(), body.as_bytes(), secret)?;
        let payload = request.to_array()?;

        let name = if SignatureFormat::Standard == verified {
            event_name(&payload)?
        } else {
            header(request.headers(), &self.event_header_name)
        };
        let id = header(request.headers(), &self.id_header_name);
        Ok(Some(Parsed::from(RemoteEvent::new(
            String::from_utf8_lossy(name.as_bytes()),
            String::from_utf8_lossy(id.as_bytes()),
            payload,
        ))))
    }
}
