//! Port of Symfony\Component\Notifier\Bridge\Iqsms\IqsmsTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/iqsms-notifier IqsmsTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, get, random_bytes, request, str_or, text,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "api.iqsms.ru";

/// `final class IqsmsTransport extends AbstractTransport`.
pub struct IqsmsTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    login: String,
    password: String,
    from: String,
}

impl std::fmt::Debug for IqsmsTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IqsmsTransport")
            .field("login", &self.login)
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl IqsmsTransport {
    /// `IqsmsTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Iqsms\\IqsmsTransport";

    /// `new IqsmsTransport($login, $password, $from, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        login: &str,
        password: &str,
        from: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            login: login.to_owned(),
            password: password.to_owned(),
            from: from.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("iqsms://{}?from={}", self.get_endpoint(), self.from)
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

        let client_id = php2rs_compatibility_tools::value::base64::encode(&random_bytes(9)?);
        let sms_message = Value::Array(array([
            ("phone", Value::from(sms.get_phone())),
            ("text", Value::from(sms.subject())),
            (
                "sender",
                str_or(&sms.get_from(), Value::from(self.from.as_str())),
            ),
            ("clientId", Value::from(client_id)),
        ]));
        let response = request(
            &self.client,
            "POST",
            &format!(
                "{}://{}/messages/v2/send.json",
                self.base.http_scheme(),
                self.get_endpoint()
            ),
            array([(
                "json",
                Value::Array(array([
                    ("messages", Value::Array(PhpArray::list([sms_message]))),
                    ("login", Value::from(self.login.as_str())),
                    ("password", Value::from(self.password.as_str())),
                ])),
            )]),
        )?;

        let result = response.to_array(false).map_err(|error| {
            if error.is_a("Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface")
            {
                Error::http_transport("Could not reach the remote Iqsms server.", &response)
                    .with_previous(Arc::new(error))
            } else {
                Error::from_throwable(Box::new(error))
            }
        })?;

        if let Value::Array(messages) = at(&result, "messages") {
            for msg in messages.values() {
                let status = get(msg, "status");
                if !status.is_null() && !Value::from("accepted").identical(status) {
                    return Err(Error::http_transport(
                        format!("Unable to send the SMS: \"{}\".", text(status)),
                        &response,
                    ));
                }
            }
        }

        let http_status = response
            .get_status_code()
            .map_err(|error| Error::from_throwable(Box::new(error)))?;
        if 300 <= http_status || get(get(at(&result, "messages"), 0), "status").is_null() {
            return Err(Error::http_transport("Unable to send the SMS.", &response));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(get(get(at(&result, "messages"), 0), "smscId")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(IqsmsTransport);
