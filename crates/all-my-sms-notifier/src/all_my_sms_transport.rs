//! Port of Symfony\Component\Notifier\Bridge\AllMySms\AllMySmsTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/all-my-sms-notifier AllMySmsTransport.php

use std::any::Any;
use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, array_filter, at, request, status_code, text, to_array,
};
use symfony_notifier::transport::{
    AbstractTransport, ConfigurableTransport, SharedHttpClient, TransportInterface, http_client,
};
use symfony_notifier::{Error, Result};

use crate::AllMySmsOptions;

const HOST: &str = "api.allmysms.com";

/// `final class AllMySmsTransport extends AbstractTransport`.
pub struct AllMySmsTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    login: String,
    api_key: String,
    from: Option<String>,
}

impl std::fmt::Debug for AllMySmsTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AllMySmsTransport")
            .field("login", &self.login)
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl AllMySmsTransport {
    /// `AllMySmsTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\AllMySms\\AllMySmsTransport";

    /// `new AllMySmsTransport($login, $apiKey, $from, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        login: &str,
        api_key: &str,
        from: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            login: login.to_owned(),
            api_key: api_key.to_owned(),
            from: from.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    /// `doSend($message)`.
    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(sms) = message.downcast_ref::<SmsMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                SmsMessage::CLASS,
                message.class(),
            ));
        };

        let mut options = sms.options().map_or_else(PhpArray::new, |o| o.to_array());
        let from = sms.get_from();
        let from = if from.is_empty() || from == "0" {
            self.from.as_deref().map_or(Value::Null, Value::from)
        } else {
            Value::from(from)
        };
        options.insert("from", from);
        options.insert("to", Value::from(sms.get_phone()));
        options.insert("text", Value::from(sms.subject()));

        let endpoint = format!("https://{}/sms/send/", self.get_endpoint());
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "auth_basic",
                    Value::Array(PhpArray::list(vec![
                        Value::from(self.login.as_str()),
                        Value::from(self.api_key.as_str()),
                    ])),
                ),
                ("json", Value::Array(array_filter(&options))),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote AllMySms server.")?;

        if 201 != status_code {
            let error = to_array(&response)?;
            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS: \"{}\" ({}).",
                    text(at(&error, "description")),
                    text(at(&error, "code"))
                ),
                &response,
            ));
        }

        let success = to_array(&response)?;

        if matches!(at(&success, "smsId"), Value::Null) {
            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS: \"{}\" ({}).",
                    text(at(&success, "description")),
                    text(at(&success, "code"))
                ),
                &response,
            ));
        }

        let additional_info = array([
            ("nbSms", at(&success, "nbSms").clone()),
            ("balance", at(&success, "balance").clone()),
            ("cost", at(&success, "cost").clone()),
        ]);

        let sent_message = SentMessage::new(message.clone(), self.to_string(), additional_info);
        sent_message.set_message_id(&text(at(&success, "smsId")));

        Ok(sent_message)
    }
}

impl TransportInterface for AllMySmsTransport {
    fn send(&self, message: &SharedMessage) -> Result<Option<SentMessage>> {
        self.base
            .send(message, |message| self.do_send(message))
            .map(Some)
    }

    fn supports(&self, message: &dyn MessageInterface) -> bool {
        message.downcast_ref::<SmsMessage>().is_some()
            && message
                .options()
                .is_none_or(|options| (&*options as &dyn Any).is::<AllMySmsOptions>())
    }

    fn to_string(&self) -> String {
        format!(
            "allmysms://{}{}",
            self.get_endpoint(),
            self.from
                .as_ref()
                .map_or_else(String::new, |from| format!("?from={from}"))
        )
    }
}

impl ConfigurableTransport for AllMySmsTransport {
    fn abstract_transport(&self) -> &AbstractTransport {
        &self.base
    }
}
