//! Port of Symfony\Component\Mailer\Bridge\TurboSmtp\Webhook\TurboSmtpRequestParser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/turbo-smtp-mailer Webhook/TurboSmtpRequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::base64;
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_mailer::transport::api_support::at;
use symfony_remote_event::PayloadConverterInterface;
use symfony_webhook::client::{AbstractRequestParser, Parsed};
use symfony_webhook::hash::hash_equals;
use symfony_webhook::{Exception, Result};

use crate::remote_event::TurboSmtpPayloadConverter;

/// `final class TurboSmtpRequestParser extends AbstractRequestParser`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TurboSmtpRequestParser {
    converter: TurboSmtpPayloadConverter,
}

impl TurboSmtpRequestParser {
    /// `new TurboSmtpRequestParser($converter)`.
    #[must_use]
    pub const fn new(converter: TurboSmtpPayloadConverter) -> Self {
        Self { converter }
    }
}

impl AbstractRequestParser for TurboSmtpRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["POST"])) as Arc<dyn RequestMatcherInterface>,
            Arc::new(IsJsonRequestMatcher),
        ]))
    }

    fn do_parse(&self, request: &mut Request, secret: &str) -> Result<Option<Parsed>> {
        if !secret.is_empty() && secret != "0" {
            let expected = format!("Basic {}", base64::encode(secret.as_bytes()));
            let given = request
                .headers()
                .get("Authorization", None)
                .unwrap_or_default();
            if !hash_equals(expected.as_bytes(), given.as_bytes()) {
                return Err(Exception::reject(403, "Invalid credentials.").into());
            }
        }

        let payload = request.to_array()?;
        if ["status", "mid", "email"]
            .iter()
            .any(|key| at(&payload, key).is_null())
            || at(&payload, "Timestamp").is_null() && at(&payload, "timestamp").is_null()
        {
            return Err(Exception::reject(406, "Payload is malformed.").into());
        }

        match self.converter.convert(&payload) {
            Ok(event) => Ok(Some(event.into())),
            Err(e) => Err(Exception::reject(406, e.message())
                .with_previous(Arc::new(e))
                .into()),
        }
    }
}
