//! Port of Symfony\Component\Notifier\Bridge\PagerDuty\PagerDutyTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/pager-duty-notifier PagerDutyTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, PushMessage, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{
    array, at, get, request, status_code, text, to_array,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::PagerDutyOptions;

const HOST: &str = "events.pagerduty.com";

/// `final class PagerDutyTransport extends AbstractTransport`.
pub struct PagerDutyTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    token: String,
}

impl std::fmt::Debug for PagerDutyTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PagerDutyTransport").finish_non_exhaustive()
    }
}

impl PagerDutyTransport {
    /// `PagerDutyTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\PagerDuty\\PagerDutyTransport";

    /// `new PagerDutyTransport($token, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        token: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            token: token.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("pagerduty://{}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<PushMessage, PagerDutyOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(push) = message.downcast_ref::<PushMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                PushMessage::CLASS,
                message.class(),
            ));
        };

        let mut options = message
            .options()
            .map_or_else(PhpArray::new, |options| options.to_array());
        let mut payload = match at(&options, "payload") {
            Value::Array(payload) => payload.clone(),
            _ => PhpArray::new(),
        };
        payload.insert("summary", Value::from(push.get_content()));
        payload.insert("source", Value::from(push.subject()));
        options.insert("payload", Value::Array(payload));

        let endpoint = format!(
            "{}://{}/v2/enqueue",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "headers",
                    Value::Array(array([
                        ("Accept", Value::from("application/json")),
                        ("Authorization", Value::from(self.token.as_str())),
                    ])),
                ),
                ("json", Value::Array(options)),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote PagerDuty server.")?;

        let result = to_array(&response)?;

        if 202 != status_code {
            return Err(Error::http_transport(
                format!(
                    "Unable to post the PagerDuty message: \"{}\".",
                    text(get(at(&result, "error"), "message"))
                ),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        let message_id = match at(&result, "dedup_key") {
            Value::Null => message.recipient_id().unwrap_or_default(),
            dedup_key => text(dedup_key),
        };
        sent_message.set_message_id(&message_id);

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(PagerDutyTransport);
