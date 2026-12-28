//! `HeaderSignatureConfigurator`: the signature header.
//!
//! Upstream: symfony/webhook Server/HeaderSignatureConfigurator.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, ops};
use symfony_http_client::http_options::HttpOptions;
use symfony_remote_event::RemoteEvent;

use super::request_configurator_interface::RequestConfiguratorInterface;
use super::signature_format::SignatureFormat;
use crate::exception::{Exception, ExceptionClass, Result};
use crate::hash::legacy_signature;
use crate::standard_webhooks_signature;

/// `final class HeaderSignatureConfigurator`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeaderSignatureConfigurator {
    algo: String,
    signature_header_name: String,
    format: SignatureFormat,
    timestamp_header_name: String,
}

impl Default for HeaderSignatureConfigurator {
    fn default() -> Self {
        Self::new("sha256", "Webhook-Signature")
    }
}

impl HeaderSignatureConfigurator {
    /// `new HeaderSignatureConfigurator($algo, $signatureHeaderName)`.
    pub fn new(algo: impl Into<String>, signature_header_name: impl Into<String>) -> Self {
        Self {
            algo: algo.into(),
            signature_header_name: signature_header_name.into(),
            format: SignatureFormat::Legacy,
            timestamp_header_name: "Webhook-Timestamp".to_owned(),
        }
    }

    /// The constructor's `$format`.
    #[must_use]
    pub fn with_format(mut self, format: SignatureFormat) -> Self {
        self.format = format;
        self
    }

    /// The constructor's `$timestampHeaderName`.
    #[must_use]
    pub fn with_timestamp_header_name(mut self, name: impl Into<String>) -> Self {
        self.timestamp_header_name = name.into();
        self
    }
}

impl RequestConfiguratorInterface for HeaderSignatureConfigurator {
    fn configure(
        &self,
        event: &RemoteEvent,
        secret: &str,
        options: &mut HttpOptions,
    ) -> Result<()> {
        if secret.is_empty() {
            return Err(Exception::new(
                ExceptionClass::InvalidArgument,
                "A non-empty secret is required.",
            )
            .into());
        }

        let opts = options.to_array();
        let mut headers = match opts.get(&"headers".into()) {
            Some(Value::Array(headers)) => headers.clone(),
            _ => PhpArray::new(),
        };
        let body = match opts.get(&"body".into()) {
            None | Some(Value::Null) => {
                return Err(Exception::new(ExceptionClass::Logic, "The body must be set.").into());
            }
            Some(body) => ops::to_string(body)?,
        };

        let mut signature = Vec::new();
        if SignatureFormat::Standard != self.format {
            signature.extend(legacy_signature(
                &self.algo,
                event.get_name().as_bytes(),
                event.get_id().as_bytes(),
                body.as_bytes(),
                secret,
            )?);
        }
        if SignatureFormat::Legacy != self.format {
            let timestamp = match headers.get(&self.timestamp_header_name.as_str().into()) {
                None | Some(Value::Null) => {
                    return Err(Exception::new(
                        ExceptionClass::Logic,
                        format!(
                            "The \"{}\" header must be set when emitting a Standard Webhooks signature; ensure \"HeadersConfigurator\" runs before this configurator.",
                            self.timestamp_header_name
                        ),
                    )
                    .into());
                }
                Some(timestamp) => ops::to_string(timestamp)?,
            };

            if !signature.is_empty() {
                signature.push(b' ');
            }
            signature.extend(standard_webhooks_signature::sign(
                event.get_id().as_bytes(),
                timestamp.as_bytes(),
                body.as_bytes(),
                secret,
            )?);
        }

        headers.insert(
            self.signature_header_name.as_str(),
            Value::String(PhpString::from(signature)),
        );
        options.set_headers(headers);
        Ok(())
    }
}
