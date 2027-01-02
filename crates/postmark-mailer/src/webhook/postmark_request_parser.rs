//! Port of Symfony\Component\Mailer\Bridge\Postmark\Webhook\PostmarkRequestParser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/postmark-mailer Webhook/PostmarkRequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, base64};
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_matcher::ips_request_matcher::IpsRequestMatcher;
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_mailer::transport::api_support::at;
use symfony_remote_event::PayloadConverterInterface;
use symfony_webhook::client::{AbstractRequestParser, Parsed};
use symfony_webhook::hash::hash_equals;
use symfony_webhook::{Exception, Result};

use crate::remote_event::PostmarkPayloadConverter;

/// `final class PostmarkRequestParser extends AbstractRequestParser`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PostmarkRequestParser {
    converter: PostmarkPayloadConverter,
    allowed_ips: Vec<String>,
}

impl Default for PostmarkRequestParser {
    fn default() -> Self {
        Self::new(PostmarkPayloadConverter)
    }
}

impl PostmarkRequestParser {
    /// `PROVIDER_IPS`: see
    /// <https://postmarkapp.com/support/article/800-ips-for-firewalls#webhooks>.
    pub const PROVIDER_IPS: [&'static str; 4] = [
        "3.134.147.250",
        "50.31.156.6",
        "50.31.156.77",
        "18.217.206.57",
    ];

    /// `new PostmarkRequestParser($converter)`: the webhooks are accepted
    /// from [`Self::PROVIDER_IPS`].
    #[must_use]
    pub fn new(converter: PostmarkPayloadConverter) -> Self {
        Self::with_allowed_ips(converter, Self::PROVIDER_IPS)
    }

    /// `new PostmarkRequestParser($converter, $allowedIPs)`.
    #[must_use]
    pub fn with_allowed_ips<T: Into<String>>(
        converter: PostmarkPayloadConverter,
        allowed_ips: impl IntoIterator<Item = T>,
    ) -> Self {
        Self {
            converter,
            allowed_ips: allowed_ips.into_iter().map(Into::into).collect(),
        }
    }
}

impl AbstractRequestParser for PostmarkRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["POST"])) as Arc<dyn RequestMatcherInterface>,
            Arc::new(IpsRequestMatcher::new(&self.allowed_ips)),
            Arc::new(IsJsonRequestMatcher),
        ]))
    }

    fn do_parse(&self, request: &mut Request, secret: &str) -> Result<Option<Parsed>> {
        if !secret.is_empty() && secret != "0" {
            let mut expected = b"Basic ".to_vec();
            expected.extend_from_slice(base64::encode(secret.as_bytes()).as_bytes());
            let authorization = request
                .headers()
                .get("Authorization", Some(""))
                .unwrap_or_default();
            if !hash_equals(&expected, authorization.as_bytes()) {
                return Err(Exception::reject(403, "Invalid credentials.").into());
            }
        }

        let payload = request.to_array()?;
        let isset = |key: &str| !at(&payload, key).is_null();
        let is_subscription_change = matches!(at(&payload, "RecordType"), Value::String(record_type) if record_type.as_bytes() == b"SubscriptionChange");
        if !isset("RecordType")
            || (!is_subscription_change && !isset("MessageID"))
            || !(isset("Recipient") || isset("Email"))
        {
            return Err(Exception::reject(406, "Payload is malformed.").into());
        }

        match self.converter.convert(&payload) {
            Ok(event) => Ok(Some(Parsed::Event(event))),
            Err(e) => Err(Exception::reject(406, e.message())
                .with_previous(Arc::new(e))
                .into()),
        }
    }
}
