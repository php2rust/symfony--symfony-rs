//! Port of Symfony\Component\Notifier\Bridge\SimpleTextin\SimpleTextinTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/simple-textin-notifier SimpleTextinTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, content, nullable, preg_match, request, status_code, text, to_array, without_empty,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "api-app2.simpletexting.com";

/// `final class SimpleTextinTransport extends AbstractTransport`.
pub struct SimpleTextinTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_key: String,
    from: Option<String>,
}

impl std::fmt::Debug for SimpleTextinTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SimpleTextinTransport")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl SimpleTextinTransport {
    /// `SimpleTextinTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\SimpleTextin\\SimpleTextinTransport";

    /// `new SimpleTextinTransport($apiKey, $from, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        api_key: &str,
        from: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_key: api_key.to_owned(),
            from: from.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "simpletextin://{}{}",
            self.get_endpoint(),
            self.from
                .as_ref()
                .map_or_else(String::new, |from| format!("?from={from}"))
        )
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

        let endpoint = format!(
            "{}://{}/v2/api/messages",
            self.base.http_scheme(),
            self.get_endpoint()
        );

        let given = sms.get_from();
        let account_phone = if given.is_empty() {
            self.from.clone()
        } else {
            Some(given)
        };
        let mut options = PhpArray::new();
        options.insert("text", Value::from(sms.subject()));
        options.insert("contactPhone", Value::from(sms.get_phone()));
        options.insert("mode", Value::from("AUTO"));
        options.insert("accountPhone", nullable(account_phone.as_deref()));

        if let Some(account_phone) = &account_phone
            && !preg_match("/^\\+?[1-9]\\d{1,14}$/", account_phone)?
        {
            return Err(Error::invalid_argument(format!(
                "The \"From\" number \"{account_phone}\" is not a valid phone number."
            )));
        }

        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("auth_bearer", Value::from(self.api_key.as_str())),
                ("json", Value::Array(without_empty(&options))),
            ]),
        )?;

        let status_code =
            status_code(&response, "Could not reach the remote SimpleTextin server.")?;

        if 201 != status_code {
            let error = content(&response)?;
            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS - \"{}\".",
                    if error.is_empty() || error == "0" {
                        "unknown failure"
                    } else {
                        &error
                    }
                ),
                &response,
            ));
        }

        let success = to_array(&response)?;
        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(at(&success, "id")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(SimpleTextinTransport);
