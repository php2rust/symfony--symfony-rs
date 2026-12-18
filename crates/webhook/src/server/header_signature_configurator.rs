//! `HeaderSignatureConfigurator`: the HMAC signature header.
//!
//! Upstream: symfony/webhook Server/HeaderSignatureConfigurator.php

use php_value::{PhpArray, PhpString, Value, ops};
use symfony_http_client::http_options::HttpOptions;
use symfony_remote_event::RemoteEvent;

use super::request_configurator_interface::RequestConfiguratorInterface;
use crate::exception::{Exception, ExceptionClass, Result};
use crate::hash::hash_hmac;

/// `final class HeaderSignatureConfigurator`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeaderSignatureConfigurator {
    algo: String,
    signature_header_name: String,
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
        }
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
        let mut data = format!("{}{}", event.get_name(), event.get_id()).into_bytes();
        data.extend_from_slice(body.as_bytes());
        let mut signature = format!("{}=", self.algo).into_bytes();
        signature.extend(hash_hmac(&self.algo, &data, secret.as_bytes())?);
        headers.insert(
            self.signature_header_name.as_str(),
            Value::String(PhpString::from(signature)),
        );
        options.set_headers(headers);
        Ok(())
    }
}
