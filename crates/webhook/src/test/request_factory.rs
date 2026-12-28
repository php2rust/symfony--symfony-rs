//! `Test\RequestFactory`: signed webhook requests.
//!
//! Upstream: symfony/webhook Test/RequestFactory.php

use std::fmt;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use symfony_clock::SharedClock;
use symfony_http_foundation::request::{Content, Create, Request};

use crate::exception::{Exception, ExceptionClass, Result};
use crate::hash::legacy_signature;
use crate::server::{NativeJsonPayloadSerializer, PayloadSerializerInterface, SignatureFormat};
use crate::standard_webhooks_signature;

/// Creates the webhook requests that the generic request parser of the
/// component accepts, as a sender would post them.
#[derive(Clone)]
pub struct RequestFactory {
    secrets: Vec<(String, String)>,
    algo: String,
    signature_header_name: String,
    event_header_name: String,
    id_header_name: String,
    timestamp_header_name: String,
    format: SignatureFormat,
    clock: Option<SharedClock>,
}

impl fmt::Debug for RequestFactory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter]
        f.debug_struct("RequestFactory")
            .field("algo", &self.algo)
            .field("format", &self.format)
            .finish_non_exhaustive()
    }
}

impl RequestFactory {
    /// `new RequestFactory($secrets)`: the secret of each routing entry
    /// parsed by the generic request parser, by type.
    pub fn new(secrets: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>) -> Self {
        Self {
            secrets: secrets
                .into_iter()
                .map(|(ty, secret)| (ty.into(), secret.into()))
                .collect(),
            algo: "sha256".to_owned(),
            signature_header_name: "Webhook-Signature".to_owned(),
            event_header_name: "Webhook-Event".to_owned(),
            id_header_name: "Webhook-Id".to_owned(),
            timestamp_header_name: "Webhook-Timestamp".to_owned(),
            format: SignatureFormat::Legacy,
            clock: None,
        }
    }

    /// The constructor's `$algo`.
    #[must_use]
    pub fn with_algo(mut self, algo: impl Into<String>) -> Self {
        self.algo = algo.into();
        self
    }

    /// The constructor's `$signatureHeaderName`, `$eventHeaderName`,
    /// `$idHeaderName` and `$timestampHeaderName`.
    #[must_use]
    pub fn with_header_names(
        mut self,
        signature: impl Into<String>,
        event: impl Into<String>,
        id: impl Into<String>,
        timestamp: impl Into<String>,
    ) -> Self {
        self.signature_header_name = signature.into();
        self.event_header_name = event.into();
        self.id_header_name = id.into();
        self.timestamp_header_name = timestamp.into();
        self
    }

    /// The constructor's `$format`.
    #[must_use]
    pub fn with_format(mut self, format: SignatureFormat) -> Self {
        self.format = format;
        self
    }

    /// The constructor's `$clock`.
    #[must_use]
    pub fn with_clock(mut self, clock: Option<SharedClock>) -> Self {
        self.clock = clock;
        self
    }

    /// `createRequest($uri, $type, $event, $payload, $secret)`: a signed
    /// request that carries an event, with no other headers than the ones a
    /// webhook sender sets.
    ///
    /// `ty` is the routing entry that the request is meant for; the payload
    /// is sent as JSON; `secret` is a secret to sign the request with,
    /// instead of the one of the routing entry.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when the type has no secret, or an empty
    /// one; what `json_encode()` and `Request::create()` throw.
    pub fn create_request(
        &self,
        uri: &str,
        ty: &str,
        event: &str,
        mut payload: PhpArray,
        secret: Option<&str>,
    ) -> Result<Request> {
        let Some((_, own_secret)) = self.secrets.iter().find(|(known, _)| known == ty) else {
            let known = if self.secrets.is_empty() {
                "none".to_owned()
            } else {
                let types: Vec<&str> = self.secrets.iter().map(|(ty, _)| ty.as_str()).collect();
                format!("\"{}\"", types.join("\", \""))
            };
            return Err(Exception::new(
                ExceptionClass::InvalidArgument,
                format!(
                    "Cannot sign webhooks of type \"{ty}\": only the routing entries that use the generic request parser of the Webhook component can be signed ({known}). Create the requests of the other entries by hand."
                ),
            )
            .into());
        };

        let secret = secret.unwrap_or(own_secret);

        if secret.is_empty() {
            return Err(Exception::new(
                ExceptionClass::InvalidArgument,
                format!("A non-empty secret is required to sign webhooks of type \"{ty}\"."),
            )
            .into());
        }

        // the Standard Webhooks signature covers no header, so the event name is sent in the payload, as JsonBodyConfigurator does
        if SignatureFormat::Legacy != self.format {
            payload.insert("type", Value::from(event));
        }

        let id = random_id()?;
        let timestamp = standard_webhooks_signature::timestamp(self.clock.as_ref()).to_string();
        let body = NativeJsonPayloadSerializer.serialize(&payload)?;

        let mut headers: Vec<(&str, PhpString)> = vec![
            ("Content-Type", "application/json".into()),
            (&self.id_header_name, id.as_str().into()),
            (&self.timestamp_header_name, timestamp.as_str().into()),
        ];
        let mut signatures = Vec::new();

        if SignatureFormat::Standard != self.format {
            headers.push((&self.event_header_name, event.into()));
            signatures.push(legacy_signature(
                &self.algo,
                event.as_bytes(),
                id.as_bytes(),
                body.as_bytes(),
                secret,
            )?);
        }

        if SignatureFormat::Legacy != self.format {
            signatures.push(standard_webhooks_signature::sign(
                id.as_bytes(),
                timestamp.as_bytes(),
                body.as_bytes(),
                secret,
            )?);
        }

        headers.push((
            &self.signature_header_name,
            PhpString::from(signatures.join(&b' ')),
        ));

        let mut request = Request::create_with(
            uri,
            Create {
                method: Some(PhpString::from("POST")),
                content: Content::String(body),
                ..Create::default()
            },
        )?;
        request.headers_mut().replace(headers)?;

        Ok(request)
    }
}

/// `bin2hex(random_bytes(16))`.
fn random_id() -> Result<String> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| {
        Thrown::new(
            "Random\\RandomException",
            "Could not gather sufficient random data",
            0,
        )
    })?;
    Ok(format!("{:032x}", u128::from_be_bytes(bytes)))
}
