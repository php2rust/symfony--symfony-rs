//! Port of Symfony\Component\Notifier\Bridge\Smsbox\Webhook\SmsboxRequestParser.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/smsbox-notifier Webhook/SmsboxRequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_matcher::ips_request_matcher::IpsRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_http_foundation::response::Response;
use symfony_remote_event::Event;
use symfony_remote_event::event::SmsEvent;
use symfony_webhook::client::{AbstractRequestParser, Parsed};
use symfony_webhook::{Exception, Result};

/// `final class SmsboxRequestParser extends AbstractRequestParser`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmsboxRequestParser {
    allowed_ips: Vec<String>,
}

impl Default for SmsboxRequestParser {
    fn default() -> Self {
        Self::new(Self::PROVIDER_IPS)
    }
}

/// `(string) $value`.
fn string(value: &Value) -> String {
    php2rs_compatibility_tools::value::ops::to_string(value)
        .map_or_default(|value| value.to_string_lossy().into_owned())
}

impl SmsboxRequestParser {
    /// `PROVIDER_IPS`: see
    /// <https://www.smsbox.net/en/tools-development#doc-sms-accusees>.
    pub const PROVIDER_IPS: [&'static str; 6] = [
        "37.59.198.135",
        "178.33.185.51",
        "54.36.93.79",
        "54.36.93.80",
        "62.4.31.47",
        "62.4.31.48",
    ];

    /// `new SmsboxRequestParser($allowedIPs)`.
    #[must_use]
    pub fn new<T: AsRef<str>>(allowed_ips: impl IntoIterator<Item = T>) -> Self {
        Self {
            allowed_ips: allowed_ips
                .into_iter()
                .map(|ip| ip.as_ref().to_owned())
                .collect(),
        }
    }
}

impl AbstractRequestParser for SmsboxRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["GET"])) as Arc<dyn RequestMatcherInterface>,
            Arc::new(IpsRequestMatcher::new(&self.allowed_ips)),
        ]))
    }

    /// Smsbox sends the status again when the status code is not 200.
    fn create_successful_response(&self, _request: Option<&Request>) -> Result<Response> {
        Ok(Response::new(Some("OK"), 200, ResponseHeaderBag::empty())?)
    }

    fn do_parse(&self, request: &mut Request, _secret: &str) -> Result<Option<Parsed>> {
        let payload: PhpArray = request.query().all().clone();

        let isset = |key: &str| {
            payload
                .get(&Key::from(key))
                .is_some_and(|value| !value.is_null())
        };
        if !isset("numero") || !isset("reference") || !isset("accuse") || !isset("ts") {
            return Err(Exception::reject(406, "Payload is malformed.").into());
        }

        let accuse = string(payload.get(&Key::from("accuse")).unwrap_or(&Value::Null));
        // Documentation for SMSBOX dlr code https://www.smsbox.net/en/tools-development#doc-sms-accusees
        let name = match accuse.as_str() {
            "-3" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" => Some(SmsEvent::FAILED),
            "0" => Some(SmsEvent::DELIVERED),
            "-1" | "9" | "10" => None,
            _ => {
                return Err(Exception::reject(406, format!("Unknown status: {accuse}")).into());
            }
        };
        let Some(name) = name else {
            return Ok(None);
        };

        let reference = string(payload.get(&Key::from("reference")).unwrap_or(&Value::Null));
        let numero = string(payload.get(&Key::from("numero")).unwrap_or(&Value::Null));
        let mut event = SmsEvent::new(name, reference, payload);
        event.set_recipient_phone(numero);

        Ok(Some(Parsed::Event(Event::Sms(event))))
    }
}
