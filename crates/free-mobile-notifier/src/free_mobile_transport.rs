//! Port of Symfony\Component\Notifier\Bridge\FreeMobile\FreeMobileTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/free-mobile-notifier FreeMobileTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{array, request};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "smsapi.free-mobile.fr/sendmsg";

/// `final class FreeMobileTransport extends AbstractTransport`.
pub struct FreeMobileTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    login: String,
    password: String,
    phone: String,
}

impl std::fmt::Debug for FreeMobileTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FreeMobileTransport")
            .field("login", &self.login)
            .field("phone", &self.phone)
            .finish_non_exhaustive()
    }
}

impl FreeMobileTransport {
    /// `FreeMobileTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\FreeMobile\\FreeMobileTransport";

    /// `new FreeMobileTransport($login, $password, $phone, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        login: &str,
        password: &str,
        phone: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            login: login.to_owned(),
            password: password.to_owned(),
            phone: phone.replace("+33", "0"),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("freemobile://{}?phone={}", self.get_endpoint(), self.phone)
    }

    fn supports_message(&self, message: &dyn MessageInterface) -> bool {
        message
            .downcast_ref::<SmsMessage>()
            .is_some_and(|sms| self.phone == sms.get_phone().replace("+33", "0"))
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let sms = match message.downcast_ref::<SmsMessage>() {
            Some(sms) if self.supports_message(message.as_ref()) => sms,
            _ => {
                return Err(Error::unsupported_message_type(
                    Self::CLASS,
                    SmsMessage::CLASS,
                    message.class(),
                ));
            }
        };

        if !sms.get_from().is_empty() {
            return Err(Error::invalid_argument(format!(
                "The \"{}\" transport does not support \"from\" in \"{}\".",
                Self::CLASS,
                SmsMessage::CLASS
            )));
        }

        let endpoint = format!("{}://{}", self.base.http_scheme(), self.get_endpoint());
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([(
                "query",
                Value::Array(array([
                    ("user", Value::from(self.login.as_str())),
                    ("pass", Value::from(self.password.as_str())),
                    ("msg", Value::from(sms.subject())),
                ])),
            )]),
        )?;

        // The HTTP client's exception (its message has the URL, so the
        // password) is not kept as the previous exception.
        let status_code = response.get_status_code().map_err(|_| {
            Error::http_transport("Could not reach the remote FreeMobile server.", &response)
        })?;

        if 200 != status_code {
            let error = match status_code {
                400 => "Missing required parameter or wrongly formatted message.",
                402 => "Too many messages have been sent too fast.",
                403 => "Service not enabled or wrong credentials.",
                500 => "Server error, please try again later.",
                _ => "",
            };
            return Err(Error::http_transport(
                format!("Unable to send the SMS: error {status_code}: {error}"),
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

symfony_notifier::abstract_transport!(FreeMobileTransport, &self);
