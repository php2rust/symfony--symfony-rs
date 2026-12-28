//! Port of Symfony\Component\Mailer\Bridge\Brevo\Webhook\BrevoRequestParser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/brevo-mailer Webhook/BrevoRequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, base64};
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_matcher::ips_request_matcher::IpsRequestMatcher;
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_mailer::transport::api_support::get;
use symfony_remote_event::PayloadConverterInterface;
use symfony_webhook::client::{AbstractRequestParser, Parsed};
use symfony_webhook::hash::hash_equals;
use symfony_webhook::{Exception, Result};

use crate::remote_event::BrevoPayloadConverter;

/// `final class BrevoRequestParser extends AbstractRequestParser`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrevoRequestParser {
    converter: BrevoPayloadConverter,
    allowed_ips: Vec<String>,
}

impl Default for BrevoRequestParser {
    fn default() -> Self {
        Self::new(BrevoPayloadConverter, Self::PROVIDER_IPS)
    }
}

/// `isset($array[$key])`: set and not `null`.
fn isset(value: &Value, key: &str) -> bool {
    !get(value, key).is_null()
}

impl BrevoRequestParser {
    /// `PROVIDER_IPS`.
    // https://help.brevo.com/hc/en-us/articles/15127404548498-Brevo-IP-ranges-List-of-publicly-exposed-services
    pub const PROVIDER_IPS: [&'static str; 2] = ["1.179.112.0/20", "172.246.240.0/20"];

    /// `new BrevoRequestParser($converter, $allowedIPs)`
    /// ([`BrevoRequestParser::default`] for `PROVIDER_IPS`).
    #[must_use]
    pub fn new<T: Into<String>>(
        converter: BrevoPayloadConverter,
        allowed_ips: impl IntoIterator<Item = T>,
    ) -> Self {
        Self {
            converter,
            allowed_ips: allowed_ips.into_iter().map(Into::into).collect(),
        }
    }
}

impl AbstractRequestParser for BrevoRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["POST"])) as Arc<dyn RequestMatcherInterface>,
            Arc::new(IsJsonRequestMatcher),
            Arc::new(IpsRequestMatcher::new(&self.allowed_ips)),
        ]))
    }

    fn do_parse(&self, request: &mut Request, secret: &str) -> Result<Option<Parsed>> {
        if !secret.is_empty() && secret != "0" {
            let expected = format!("Basic {}", base64::encode(secret.as_bytes()));
            let authorization = request
                .headers()
                .get("Authorization", None)
                .unwrap_or_default();
            if !hash_equals(expected.as_bytes(), authorization.as_bytes()) {
                return Err(Exception::reject(403, "Invalid credentials.").into());
            }
        }

        let content = request.to_array()?;
        let value = Value::Array(content.clone());
        if !isset(&value, "event")
            || !isset(&value, "email")
            || (!isset(&value, "message-id") && !isset(&value, "camp_id"))
            || !isset(&value, "ts_event")
        {
            return Err(Exception::reject(406, "Payload is malformed.").into());
        }

        match self.converter.convert(&content) {
            Ok(event) => Ok(Some(Parsed::Event(event))),
            Err(e) => Err(Exception::reject(406, e.message())
                .with_previous(Arc::new(e))
                .into()),
        }
    }
}
