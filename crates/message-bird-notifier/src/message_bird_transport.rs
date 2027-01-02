//! Port of Symfony\Component\Notifier\Bridge\MessageBird\MessageBirdTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/message-bird-notifier MessageBirdTransport.php

use std::cmp::Ordering;
use std::sync::Arc;

use php2rs_compatibility_tools::value::ops::compare;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, get, request, status_code, text, to_array, without_empty,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::MessageBirdOptions;

const HOST: &str = "rest.messagebird.com";

/// `final class MessageBirdTransport extends AbstractTransport`.
pub struct MessageBirdTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    token: String,
    from: String,
}

impl std::fmt::Debug for MessageBirdTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MessageBirdTransport")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl MessageBirdTransport {
    /// `MessageBirdTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\MessageBird\\MessageBirdTransport";

    /// `new MessageBirdTransport($token, $from, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        token: &str,
        from: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            token: token.to_owned(),
            from: from.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("messagebird://{}?from={}", self.get_endpoint(), self.from)
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, MessageBirdOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(sms) = message.downcast_ref::<SmsMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                SmsMessage::CLASS,
                message.class(),
            ));
        };

        let mut options = message
            .options()
            .map_or_else(PhpArray::new, |options| options.to_array());
        let from = sms.get_from();
        let originator = if from.is_empty() {
            self.from.clone()
        } else {
            from
        };
        options.insert("originator", Value::from(originator));
        options.insert(
            "recipients",
            Value::Array(PhpArray::list([Value::from(sms.get_phone())])),
        );
        options.insert("body", Value::from(sms.subject()));

        let endpoint = format!(
            "{}://{}/messages",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "auth_basic",
                    Value::Array(PhpArray::list([
                        Value::from("AccessKey"),
                        Value::from(self.token.as_str()),
                    ])),
                ),
                ("body", Value::Array(without_empty(&options))),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote MessageBird server.")?;

        if 201 != status_code {
            let errors = at(&to_array(&response)?, "errors").clone();
            if errors.is_null() {
                return Err(Error::http_transport("Unable to send the SMS.", &response));
            }

            let description = match get(get(&errors, 0), "description") {
                Value::Null => "Unknown reason".to_owned(),
                description => text(description),
            };
            return Err(Error::http_transport(
                format!("Unable to send the SMS: {description}"),
                &response,
            ));
        }

        let success = to_array(&response)?;
        let recipients = at(&success, "recipients");
        let failed_count = get(recipients, "totalDeliveryFailedCount");
        let all_failed = match get(recipients, "totalCount") {
            Value::Null => Value::Int(1).identical(failed_count),
            total_count => total_count.identical(failed_count),
        };
        if all_failed && compare(&Value::Int(0), failed_count) == Ordering::Less {
            return Err(Error::http_transport(
                "Unable to deliver the SMS.",
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        let id = at(&success, "id");
        if !id.is_null() {
            sent_message.set_message_id(&text(id));
        }

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(MessageBirdTransport);
