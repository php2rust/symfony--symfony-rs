//! Port of Symfony\Component\Notifier\Bridge\Pushover\PushoverTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/pushover-notifier PushoverTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, PushMessage, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{
    array, at, content, request, status_code, text, to_array,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::PushoverOptions;

const HOST: &str = "api.pushover.net";

/// `final class PushoverTransport extends AbstractTransport`.
pub struct PushoverTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    user_key: String,
    app_token: String,
}

impl std::fmt::Debug for PushoverTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PushoverTransport").finish_non_exhaustive()
    }
}

impl PushoverTransport {
    /// `PushoverTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Pushover\\PushoverTransport";

    /// `new PushoverTransport($userKey, $appToken, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        user_key: &str,
        app_token: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            user_key: user_key.to_owned(),
            app_token: app_token.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("pushover://{}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<PushMessage, PushoverOptions>(message)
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
        options.insert("message", Value::from(push.get_content()));
        if at(&options, "title").is_null() {
            options.insert("title", Value::from(push.subject()));
        }
        options.insert("token", Value::from(self.app_token.as_str()));
        options.insert("user", Value::from(self.user_key.as_str()));

        let endpoint = format!(
            "{}://{}/1/messages.json",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([("body", Value::Array(options))]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Pushover server.")?;

        if 200 != status_code {
            return Err(Error::http_transport(
                format!(
                    "Unable to send the Pushover push notification: \"{}\".",
                    content(&response)?
                ),
                &response,
            ));
        }

        let result = to_array(&response)?;

        let request_id = at(&result, "request");
        if request_id.is_null() {
            return Err(Error::http_transport(
                format!(
                    "Unable to find the message id within the Pushover response: \"{}\".",
                    content(&response)?
                ),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(request_id));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(PushoverTransport);
