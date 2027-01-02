//! Port of Symfony\Component\Notifier\Bridge\Bandwidth\BandwidthTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/bandwidth-notifier BandwidthTransport.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, auth_basic, nullable, request, status_code, str_or, text, to_array, without_empty,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::BandwidthOptions;

const HOST: &str = "messaging.bandwidth.com";

static E164: LazyLock<std::result::Result<Pcre, String>> =
    LazyLock::new(|| Pcre::new(br"/^\+[1-9]\d{1,14}$/").map_err(|e| e.to_string()));

fn is_e164(number: &str) -> Result<bool> {
    match &*E164 {
        Ok(regex) => Ok(regex.is_match(number.as_bytes()).unwrap_or(false)),
        Err(error) => Err(Error::logic(error.clone())),
    }
}

/// `final class BandwidthTransport extends AbstractTransport`.
pub struct BandwidthTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    username: String,
    password: String,
    from: String,
    account_id: String,
    application_id: String,
    priority: Option<String>,
}

impl std::fmt::Debug for BandwidthTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BandwidthTransport")
            .field("from", &self.from)
            .field("account_id", &self.account_id)
            .finish_non_exhaustive()
    }
}

impl BandwidthTransport {
    /// `BandwidthTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Bandwidth\\BandwidthTransport";

    /// `new BandwidthTransport($username, $password, $from, $accountId,
    /// $applicationId, $priority, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    #[expect(clippy::too_many_arguments, reason = "upstream's constructor")]
    pub fn new(
        username: &str,
        password: &str,
        from: &str,
        account_id: &str,
        application_id: &str,
        priority: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            username: username.to_owned(),
            password: password.to_owned(),
            from: from.to_owned(),
            account_id: account_id.to_owned(),
            application_id: application_id.to_owned(),
            priority: priority.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "bandwidth://{}?from={}&account_id={}&application_id={}{}",
            self.get_endpoint(),
            self.from,
            self.account_id,
            self.application_id,
            self.priority
                .as_ref()
                .map_or_else(String::new, |priority| format!("&priority={priority}"))
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, BandwidthOptions>(message)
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
        options.insert("text", Value::from(sms.subject()));
        options.insert(
            "from",
            str_or(&sms.get_from(), Value::from(self.from.as_str())),
        );
        let phone = sms.get_phone();
        options.insert(
            "to",
            Value::Array(PhpArray::list(vec![Value::from(phone.as_str())])),
        );
        for (key, default) in [
            ("accountId", Value::from(self.account_id.as_str())),
            ("applicationId", Value::from(self.application_id.as_str())),
            ("priority", nullable(self.priority.as_deref())),
        ] {
            if at(&options, key).is_null() {
                options.insert(key, default);
            }
        }

        let from = text(at(&options, "from"));
        if !is_e164(&from)? {
            return Err(Error::invalid_argument(format!(
                "The \"From\" number \"{from}\" is not a valid phone number. The number must be in E.164 format."
            )));
        }
        if !is_e164(&phone)? {
            return Err(Error::invalid_argument(format!(
                "The \"To\" number \"{phone}\" is not a valid phone number. The number must be in E.164 format."
            )));
        }
        let account_id = at(&options, "accountId").clone();
        if let Value::String(id) = &account_id
            && matches!(id.as_bytes(), b"." | b"..")
        {
            return Err(Error::invalid_argument(format!(
                "\"{}\" is not a valid account id.",
                id.to_string_lossy()
            )));
        }

        let endpoint = format!(
            "{}://{}/api/v2/users/{}/messages",
            self.base.http_scheme(),
            self.get_endpoint(),
            String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::rawurlencode(
                text(&account_id).as_bytes()
            ))
        );
        options.remove(&Key::from("accountId"));

        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("auth_basic", auth_basic(&self.username, &self.password)),
                ("json", Value::Array(without_empty(&options))),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Bandwidth server.")?;

        if 202 != status_code {
            let error = to_array(&response)?;
            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS - \"{}\" - \"{}\".",
                    text(at(&error, "type")),
                    text(at(&error, "description"))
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

symfony_notifier::abstract_transport!(BandwidthTransport);
