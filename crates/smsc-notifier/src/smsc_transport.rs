//! Port of Symfony\Component\Notifier\Bridge\Smsc\SmscTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/smsc-notifier SmscTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::ops::to_int;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{array, at, request, text};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "smsc.ru";

/// `Symfony\Contracts\HttpClient\Exception\TransportExceptionInterface`.
const TRANSPORT: &str = "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// `Symfony\Contracts\HttpClient\Exception\DecodingExceptionInterface`.
const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";

/// `Symfony\Contracts\HttpClient\Exception\HttpExceptionInterface`.
const HTTP: &str = "Symfony\\Contracts\\HttpClient\\Exception\\HttpExceptionInterface";

/// `final class SmscTransport extends AbstractTransport`.
pub struct SmscTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    login: String,
    password: String,
    from: String,
}

impl std::fmt::Debug for SmscTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SmscTransport")
            .field("login", &self.login)
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl SmscTransport {
    /// `SmscTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Smsc\\SmscTransport";

    /// `new SmscTransport($login, $password, $from, $client,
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
        format!("smsc://{}?from={}", self.get_endpoint(), self.from)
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
        let body = array([
            ("login", Value::from(self.login.as_str())),
            ("psw", Value::from(self.password.as_str())),
            ("sender", Value::from(from.as_str())),
            ("phones", Value::from(sms.get_phone())),
            ("mes", Value::from(sms.subject())),
            // response as JSON
            ("fmt", Value::Int(3)),
            ("charset", Value::from("utf-8")),
            ("time", Value::from("0-24")),
        ]);

        let endpoint = format!(
            "{}://{}/sys/send.php",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([("body", Value::Array(body))]),
        )?;

        let result = match response.to_array(true) {
            Ok(result) => result,
            Err(error) => {
                let message = if error.is_a(TRANSPORT) {
                    "Could not reach the remote smsc.ru server."
                } else if error.is_a(DECODING) {
                    "Could not decode the response from remote smsc.ru server."
                } else if error.is_a(HTTP) {
                    "Unexpected response from remote smsc.ru server."
                } else {
                    return Err(Error::from_throwable(Box::new(error)));
                };
                return Err(
                    Error::http_transport(message, &response).with_previous(Arc::new(error))
                );
            }
        };

        if result.get(&"error".into()).is_some() {
            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS: code = {}, message = \"{}\".",
                    to_int(at(&result, "error_code")),
                    text(at(&result, "error"))
                ),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(at(&result, "id")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(SmscTransport);
