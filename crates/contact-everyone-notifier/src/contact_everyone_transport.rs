//! Port of Symfony\Component\Notifier\Bridge\ContactEveryone\ContactEveryoneTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/contact-everyone-notifier ContactEveryoneTransport.php

use std::fmt::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, nullable, request, text, without_empty,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::ContactEveryoneOptions;

const HOST: &str = "contact-everyone.orange-business.com";

/// `final class ContactEveryoneTransport extends AbstractTransport`.
pub struct ContactEveryoneTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    token: String,
    diffusion_name: Option<String>,
    category: Option<String>,
}

impl std::fmt::Debug for ContactEveryoneTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContactEveryoneTransport")
            .field("diffusion_name", &self.diffusion_name)
            .field("category", &self.category)
            .finish_non_exhaustive()
    }
}

/// `(bool) $value` of a string.
fn truthy(value: &str) -> bool {
    !value.is_empty() && value != "0"
}

impl ContactEveryoneTransport {
    /// `ContactEveryoneTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\ContactEveryone\\ContactEveryoneTransport";

    /// `new ContactEveryoneTransport($token, $diffusionName, $category,
    /// $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        token: &str,
        diffusion_name: Option<&str>,
        category: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            token: token.to_owned(),
            diffusion_name: diffusion_name.map(str::to_owned),
            category: category.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        let mut dsn = format!("contact-everyone://{}", self.get_endpoint());
        if let Some(diffusion_name) = self.diffusion_name.as_ref().filter(|n| truthy(n)) {
            let _ = write!(dsn, "?diffusionname={diffusion_name}");
        }
        if let Some(category) = self.category.as_ref().filter(|c| truthy(c)) {
            let separator = if self.diffusion_name.is_none() {
                '?'
            } else {
                '&'
            };
            let _ = write!(dsn, "{separator}category={category}");
        }
        dsn
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, ContactEveryoneOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(sms) = message.downcast_ref::<SmsMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                SmsMessage::CLASS,
                message.class(),
            ));
        };

        if !sms.get_from().is_empty() {
            return Err(Error::invalid_argument(format!(
                "The \"{}\" transport does not support \"from\" in \"{}\".",
                Self::CLASS,
                SmsMessage::CLASS
            )));
        }

        let mut options = sms.options().map_or_else(PhpArray::new, |o| o.to_array());
        for (key, default) in [
            ("category", nullable(self.category.as_deref())),
            ("diffusionname", nullable(self.diffusion_name.as_deref())),
            ("xcharset", Value::from("true")),
        ] {
            if at(&options, key).is_null() {
                options.insert(key, default);
            }
        }
        options.insert("token", Value::from(self.token.as_str()));
        options.insert("to", Value::from(sms.get_phone()));
        options.insert("msg", Value::from(sms.subject()));

        let endpoint = format!(
            "{}://{}/api/light/diffusions/sms",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([("query", Value::Array(without_empty(&options)))]),
        )?;

        // Upstream throws without the previous exception: its message
        // would show the URL, and the token is in the query.
        let unreachable = || {
            Error::http_transport(
                "Could not reach the remote Contact Everyone server.",
                &response,
            )
        };
        let status_code = response.get_status_code().map_err(|_| unreachable())?;
        let result = response
            .get_content(false)
            .map_err(|_| unreachable())?
            .to_string_lossy()
            .into_owned();

        if 200 != status_code {
            let Ok(error) = response.to_array(false) else {
                return Err(Error::http_transport(
                    "Unable to send the Contact Everyone message: Invalid response.",
                    &response,
                ));
            };
            return Err(Error::http_transport(
                format!(
                    "Unable to send the Contact Everyone message with following error: \"{}\". For further details, please check this logId: \"{}\".",
                    text(at(&error, "message")),
                    text(at(&error, "logId"))
                ),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&result);

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(ContactEveryoneTransport);
