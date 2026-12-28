//! Port of Symfony\Component\Notifier\Bridge\Engagespot\EngagespotTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/engagespot-notifier EngagespotTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, PushMessage, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{array, at, content, request, status_code, text};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::EngagespotOptions;

const HOST: &str = "api.engagespot.co/2/campaigns";

/// `final class EngagespotTransport extends AbstractTransport`.
pub struct EngagespotTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_key: String,
    campaign_name: String,
}

impl std::fmt::Debug for EngagespotTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngagespotTransport")
            .field("campaign_name", &self.campaign_name)
            .finish_non_exhaustive()
    }
}

/// `$value ?? $default` for an array entry.
fn or_default(value: &Value, default: Value) -> Value {
    match value {
        Value::Null => default,
        value => value.clone(),
    }
}

impl EngagespotTransport {
    /// `EngagespotTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Engagespot\\EngagespotTransport";

    /// `new EngagespotTransport($apiKey, $campaignName, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        api_key: &str,
        campaign_name: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_key: api_key.to_owned(),
            campaign_name: campaign_name.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "engagespot://{}?campaign_name={}",
            self.get_endpoint(),
            self.campaign_name
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<PushMessage, EngagespotOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(push) = message.downcast_ref::<PushMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                PushMessage::CLASS,
                message.class(),
            ));
        };

        let endpoint = format!("{}://{}", self.base.http_scheme(), self.get_endpoint());
        let options = message
            .options()
            .map_or_else(PhpArray::new, |options| options.to_array());
        let to = match at(&options, "to") {
            Value::Null => message.recipient_id().map(Value::from),
            to => Some(to.clone()),
        };

        let send_to_everyone = at(&options, "everyone").is_truthy();
        let identifiers = if send_to_everyone {
            Value::Null
        } else if let Some(to) = to {
            // Use either "to" or "identifiers" as recipient list.
            Value::Array(PhpArray::list([to]))
        } else if let Value::Array(identifiers) = at(&options, "identifiers") {
            Value::Array(identifiers.clone())
        } else {
            return Err(Error::invalid_argument(format!(
                "The \"{}\" transport required the \"to\" or \"identifiers\" option to be set when not sending to everyone.",
                Self::CLASS
            )));
        };

        let notification = array([
            ("title", Value::from(message.subject())),
            ("message", Value::from(push.get_content())),
            ("icon", or_default(at(&options, "icon"), Value::from(""))),
            ("url", or_default(at(&options, "url"), Value::from("#"))),
        ]);
        let json = array([
            (
                "campaign_name",
                or_default(
                    at(&options, "campaign_name"),
                    Value::from(self.campaign_name.as_str()),
                ),
            ),
            ("notification", Value::Array(notification)),
            (
                "send_to",
                Value::from(if send_to_everyone {
                    "everyone"
                } else {
                    "identifiers"
                }),
            ),
            ("identifiers", identifiers),
        ]);
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "headers",
                    Value::Array(array([("API-Key", Value::from(self.api_key.as_str()))])),
                ),
                ("json", Value::Array(json)),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Engagespot server.")?;
        if 200 != status_code {
            return Err(Error::http_transport(
                format!("Invalid status code received from Engagespot server: {status_code}"),
                &response,
            ));
        }

        let json_contents = response
            .to_array(false)
            .map_err(|error| Error::from_throwable(Box::new(error)))?;
        let status = at(&json_contents, "status");
        if !Value::from("ok").identical(status) {
            let error_message = match at(&json_contents, "message") {
                Value::Null => content(&response)?,
                message => text(message),
            };
            return Err(Error::http_transport(
                format!("Unable to post the Engagespot message: {error_message}"),
                &response,
            ));
        }

        Ok(SentMessage::new(
            message.clone(),
            self.dsn_string(),
            PhpArray::new(),
        ))
    }
}

symfony_notifier::abstract_transport!(EngagespotTransport);
