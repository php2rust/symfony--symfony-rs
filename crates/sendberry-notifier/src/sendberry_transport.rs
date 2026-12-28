//! Port of Symfony\Component\Notifier\Bridge\Sendberry\SendberryTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sendberry-notifier SendberryTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, preg_match, request, status_code, text,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "api.sendberry.com";

/// `final class SendberryTransport extends AbstractTransport`.
pub struct SendberryTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    username: String,
    password: String,
    auth_key: String,
    from: String,
}

impl std::fmt::Debug for SendberryTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SendberryTransport")
            .field("username", &self.username)
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl SendberryTransport {
    /// `SendberryTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Sendberry\\SendberryTransport";

    /// `new SendberryTransport($username, $password, $authKey, $from,
    /// $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        username: &str,
        password: &str,
        auth_key: &str,
        from: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            username: username.to_owned(),
            password: password.to_owned(),
            auth_key: auth_key.to_owned(),
            from: from.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("sendberry://{}?from={}", self.get_endpoint(), self.from)
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        message.downcast_ref::<SmsMessage>().is_some()
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(sms) = message.downcast_ref::<SmsMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                SmsMessage::CLASS,
                message.class(),
            ));
        };

        let given = sms.get_from();
        let from = if given.is_empty() {
            self.from.clone()
        } else {
            given
        };

        if !preg_match("/^[+]+[1-9][0-9]{9,14}$/", &from)? {
            if from.is_empty() {
                return Err(Error::incomplete_dsn("This phone number is invalid.", None));
            }

            if !preg_match("/^[a-zA-Z0-9 ]+$/", &from)? {
                return Err(Error::incomplete_dsn("The Sender ID is invalid.", None));
            }
        }

        let endpoint = format!(
            "{}://{}/SMS/SEND",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([(
                "json",
                Value::Array(array([
                    ("from", Value::from(from)),
                    (
                        "to",
                        Value::Array(PhpArray::list([Value::from(sms.get_phone())])),
                    ),
                    ("content", Value::from(sms.subject())),
                    ("key", Value::from(self.auth_key.as_str())),
                    ("name", Value::from(self.username.as_str())),
                    ("password", Value::from(self.password.as_str())),
                ])),
            )]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Sendberry server.")?;

        if 200 != status_code {
            return Err(Error::http_transport("Unable to send the SMS.", &response));
        }

        let response_arr = response
            .to_array(true)
            .map_err(|error| Error::from_throwable(Box::new(error)))?;
        let status = at(&response_arr, "status");
        if !status.is_null() && *status != Value::from("ok") {
            let messages = match at(&response_arr, "message") {
                Value::Array(messages) => messages.values().map(text).collect::<Vec<_>>(),
                _ => Vec::new(),
            };
            return Err(Error::http_transport(
                format!("Unable to send the SMS. \n{}\n.", messages.join("\n")),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        let id = at(&response_arr, "ID");
        if !id.is_null() {
            sent_message.set_message_id(&text(id));
        }

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(SendberryTransport);
