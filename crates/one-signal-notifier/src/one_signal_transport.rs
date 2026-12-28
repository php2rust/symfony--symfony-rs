//! Port of Symfony\Component\Notifier\Bridge\OneSignal\OneSignalTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/one-signal-notifier OneSignalTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::url::urlencode;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{
    MessageInterface, MessageOptionsInterface, PushMessage, SentMessage, SharedMessage,
};
use symfony_notifier::transport::http_support::{
    array, at, content, request, status_code, text, to_array,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::OneSignalOptions;

const HOST: &str = "onesignal.com";

/// `final class OneSignalTransport extends AbstractTransport`.
pub struct OneSignalTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    app_id: String,
    api_key: String,
    default_recipient_id: Option<String>,
}

impl std::fmt::Debug for OneSignalTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OneSignalTransport")
            .field("app_id", &self.app_id)
            .field("default_recipient_id", &self.default_recipient_id)
            .finish_non_exhaustive()
    }
}

impl OneSignalTransport {
    /// `OneSignalTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\OneSignal\\OneSignalTransport";

    /// `new OneSignalTransport($appId, $apiKey, $defaultRecipientId,
    /// $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        app_id: &str,
        api_key: &str,
        default_recipient_id: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            app_id: app_id.to_owned(),
            api_key: api_key.to_owned(),
            default_recipient_id: default_recipient_id.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        let app_id = String::from_utf8_lossy(&urlencode(self.app_id.as_bytes())).into_owned();
        match &self.default_recipient_id {
            None => format!("onesignal://{app_id}@{}", self.get_endpoint()),
            Some(recipient_id) => format!(
                "onesignal://{app_id}@{}?recipientId={recipient_id}",
                self.get_endpoint()
            ),
        }
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<PushMessage, OneSignalOptions>(message)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method: options, request and reply checks"
    )]
    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(push) = message.downcast_ref::<PushMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                PushMessage::CLASS,
                message.class(),
            ));
        };

        // `$options` is the message's options (any class), else the
        // notification's.
        let given = message.options();
        let from_notification = match &given {
            Some(_) => None,
            None => push
                .get_notification()
                .map(|notification| OneSignalOptions::from_notification(&notification)),
        };

        let recipient_id = message
            .recipient_id()
            .or_else(|| self.default_recipient_id.clone());

        let Some(recipient_id) = recipient_id else {
            return Err(Error::logic(format!(
                "The \"{}\" transport should have configured `defaultRecipientId` via DSN or provided with message options.",
                Self::CLASS
            )));
        };

        let mut options = match (&given, &from_notification) {
            (Some(options), _) => options.to_array(),
            (None, Some(options)) => options.to_array(),
            (None, None) => PhpArray::new(),
        };
        options.insert("app_id", Value::from(self.app_id.as_str()));
        let external = options
            .get(&Key::from("is_external_user_id"))
            .is_some_and(Value::is_truthy);
        if external {
            options.insert(
                "include_aliases",
                Value::Array(array([(
                    "external_id",
                    Value::Array(PhpArray::list([Value::from(recipient_id)])),
                )])),
            );
            options.insert("target_channel", Value::from("push"));
            options.remove(&Key::from("is_external_user_id"));
        } else {
            options.insert(
                "include_subscription_ids",
                Value::Array(PhpArray::list([Value::from(recipient_id)])),
            );
        }
        if options
            .get(&Key::from("headings"))
            .is_none_or(Value::is_null)
        {
            options.insert(
                "headings",
                Value::Array(array([("en", Value::from(push.subject()))])),
            );
        }
        if options
            .get(&Key::from("contents"))
            .is_none_or(Value::is_null)
        {
            options.insert(
                "contents",
                Value::Array(array([("en", Value::from(push.get_content()))])),
            );
        }

        let endpoint = format!(
            "{}://{}/api/v1/notifications",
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
                        (
                            "Authorization",
                            Value::from(format!("Basic {}", self.api_key)),
                        ),
                    ])),
                ),
                ("json", Value::Array(options)),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote OneSignal server.")?;

        if 200 != status_code {
            return Err(Error::http_transport(
                format!(
                    "Unable to send the OneSignal push notification: \"{}\".",
                    content(&response)?
                ),
                &response,
            ));
        }

        let result = to_array(&response)?;

        let id = at(&result, "id");
        if !id.is_truthy() {
            return Err(Error::http_transport(
                format!(
                    "Unable to send the OneSignal push notification: \"{}\".",
                    content(&response)?
                ),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(id));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(OneSignalTransport);
