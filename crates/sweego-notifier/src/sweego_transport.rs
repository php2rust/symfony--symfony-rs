//! Port of Symfony\Component\Notifier\Bridge\Sweego\SweegoTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sweego-notifier SweegoTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, get, http_build_query, nullable, request, status_code, text, to_array,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::SweegoOptions;

const HOST: &str = "api.sweego.io";

/// The transport's settings beside the API key.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SweegoSettings {
    /// `$region`.
    pub region: String,
    /// `$campaignType`.
    pub campaign_type: String,
    /// `$bat`.
    pub bat: Option<bool>,
    /// `$campaignId`.
    pub campaign_id: Option<String>,
    /// `$shortenUrls`.
    pub shorten_urls: Option<bool>,
    /// `$shortenWithProtocol`.
    pub shorten_with_protocol: Option<bool>,
}

/// `final class SweegoTransport extends AbstractTransport`.
pub struct SweegoTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_key: String,
    settings: SweegoSettings,
}

impl std::fmt::Debug for SweegoTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SweegoTransport")
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

/// A `?bool` as a PHP value.
fn bool_or_null(value: Option<bool>) -> Value {
    value.map_or(Value::Null, Value::Bool)
}

/// `$options[$key] ?? $default`.
fn or(options: &PhpArray, key: &str, default: Value) -> Value {
    match at(options, key) {
        Value::Null => default,
        value => value.clone(),
    }
}

/// `$default`, or `$options[$key]` when it is a string.
fn string_or(options: &PhpArray, key: &str, default: Value) -> Value {
    match at(options, key) {
        value @ Value::String(_) => value.clone(),
        _ => default,
    }
}

impl SweegoTransport {
    /// `SweegoTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Sweego\\SweegoTransport";

    /// `new SweegoTransport($apiKey, $region, $campaignType, $bat,
    /// $campaignId, $shortenUrls, $shortenWithProtocol, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        api_key: &str,
        settings: SweegoSettings,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_key: api_key.to_owned(),
            settings,
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        let settings = &self.settings;
        let query = http_build_query(&array([
            (SweegoOptions::REGION, Value::from(settings.region.as_str())),
            (
                SweegoOptions::CAMPAIGN_TYPE,
                Value::from(settings.campaign_type.as_str()),
            ),
            (SweegoOptions::BAT, bool_or_null(settings.bat)),
            (
                SweegoOptions::CAMPAIGN_ID,
                nullable(settings.campaign_id.as_deref()),
            ),
            (
                SweegoOptions::SHORTEN_URLS,
                bool_or_null(settings.shorten_urls),
            ),
            (
                SweegoOptions::SHORTEN_WITH_PROTOCOL,
                bool_or_null(settings.shorten_with_protocol),
            ),
        ]));
        format!("sweego://{}?{query}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, SweegoOptions>(message)
    }

    /// The request body, without its `null` entries.
    fn body(&self, sms: &SmsMessage) -> PhpArray {
        let settings = &self.settings;
        let options = sms.options().map_or_else(PhpArray::new, |o| o.to_array());

        let body = array([
            (
                "recipients",
                Value::Array(PhpArray::list(vec![Value::Array(array([
                    ("num", Value::from(sms.get_phone())),
                    (
                        "region",
                        or(
                            &options,
                            SweegoOptions::REGION,
                            Value::from(settings.region.as_str()),
                        ),
                    ),
                ]))])),
            ),
            ("message-txt", Value::from(sms.subject())),
            ("channel", Value::from("sms")),
            ("provider", Value::from("sweego")),
            (
                "bat",
                or(&options, SweegoOptions::BAT, bool_or_null(settings.bat)),
            ),
            (
                "campaign-type",
                string_or(
                    &options,
                    SweegoOptions::CAMPAIGN_TYPE,
                    Value::from(settings.campaign_type.as_str()),
                ),
            ),
            (
                "campaign-id",
                string_or(
                    &options,
                    SweegoOptions::CAMPAIGN_ID,
                    nullable(settings.campaign_id.as_deref()),
                ),
            ),
            (
                "shorten_urls",
                or(
                    &options,
                    SweegoOptions::SHORTEN_URLS,
                    bool_or_null(settings.shorten_urls),
                ),
            ),
            (
                "shorten_with_protocol",
                or(
                    &options,
                    SweegoOptions::SHORTEN_WITH_PROTOCOL,
                    bool_or_null(settings.shorten_with_protocol),
                ),
            ),
        ]);

        let mut filtered = PhpArray::new();
        for (key, value) in body.iter() {
            if !value.is_null() {
                filtered.insert(key.clone(), value.clone());
            }
        }
        filtered
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(sms) = message.downcast_ref::<SmsMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                SmsMessage::CLASS,
                message.class(),
            ));
        };

        let endpoint = format!("{}://{}/send", self.base.http_scheme(), self.get_endpoint());
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "headers",
                    Value::Array(array([("Api-Key", Value::from(self.api_key.as_str()))])),
                ),
                ("json", Value::Array(self.body(sms))),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Sweego server.")?;

        if 200 != status_code {
            return Err(Error::http_transport("Unable to send the SMS.", &response));
        }

        let success = to_array(&response)?;

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        let message_id = match at(&success, "swg_uids") {
            Value::Array(uids) => uids.values().next().map_or_else(String::new, text),
            uids => text(get(uids, 0)),
        };
        sent_message.set_message_id(&message_id);

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(SweegoTransport);
