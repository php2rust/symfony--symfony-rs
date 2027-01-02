//! Port of Symfony\Component\Notifier\Bridge\AllMySms\AllMySmsTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/all-my-sms-notifier AllMySmsTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, auth_basic, nullable, request, status_code, str_or, text, to_array, without_empty,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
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

    fn dsn_string(&self) -> String {
        format!(
            "allmysms://{}{}",
            self.get_endpoint(),
            self.from
                .as_ref()
                .map_or_else(String::new, |from| format!("?from={from}"))
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, AllMySmsOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(sms) = message.downcast_ref::<SmsMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                SmsMessage::CLASS,
                message.class(),
            ));
        };

        let mut options = sms.options().map_or_else(PhpArray::new, |o| o.to_array());
        options.insert(
            "from",
            str_or(&sms.get_from(), nullable(self.from.as_deref())),
        );
        options.insert("to", Value::from(sms.get_phone()));
        options.insert("text", Value::from(sms.subject()));

        let endpoint = format!(
            "{}://{}/sms/send/",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("auth_basic", auth_basic(&self.login, &self.api_key)),
                ("json", Value::Array(without_empty(&options))),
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

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), additional_info);
        sent_message.set_message_id(&text(at(&success, "smsId")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(AllMySmsTransport);
