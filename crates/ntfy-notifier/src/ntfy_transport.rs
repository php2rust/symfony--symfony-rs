//! Port of Symfony\Component\Notifier\Bridge\Ntfy\NtfyTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ntfy-notifier NtfyTransport.php

use std::any::Any;
use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{
    MessageInterface, MessageOptionsInterface, PushMessage, SentMessage, SharedMessage,
};
use symfony_notifier::transport::http_support::{
    array, at, content, request, status_code, text, to_array,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::NtfyOptions;

const HOST: &str = "ntfy.sh";

/// `final class NtfyTransport extends AbstractTransport`.
pub struct NtfyTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    topic: String,
    secure_http: bool,
    user: Option<String>,
    password: Option<String>,
}

impl std::fmt::Debug for NtfyTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NtfyTransport")
            .field("topic", &self.topic)
            .field("secure_http", &self.secure_http)
            .field("user", &self.user)
            .finish_non_exhaustive()
    }
}

impl NtfyTransport {
    /// `NtfyTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Ntfy\\NtfyTransport";

    /// `new NtfyTransport($topic, $secureHttp, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        topic: &str,
        secure_http: bool,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            topic: topic.to_owned(),
            secure_http,
            user: None,
            password: None,
        })
    }

    /// `getTopic()`.
    #[must_use]
    pub fn get_topic(&self) -> &str {
        &self.topic
    }

    /// The private `$secureHttp` (read by reflection in the tests).
    #[must_use]
    pub fn secure_http(&self) -> bool {
        self.secure_http
    }

    /// `setPassword($password)`.
    #[must_use]
    pub fn set_password(mut self, password: Option<&str>) -> Self {
        self.password = password.map(str::to_owned);
        self
    }

    /// `setUser($user)`.
    #[must_use]
    pub fn set_user(mut self, user: Option<&str>) -> Self {
        self.user = user.map(str::to_owned);
        self
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("ntfy://{}/{}", self.get_endpoint(), self.get_topic())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<PushMessage, NtfyOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(push) = message.downcast_ref::<PushMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                PushMessage::CLASS,
                message.class(),
            ));
        };

        let given = message.options();
        let opts = match &given {
            Some(options) => match (&**options as &dyn Any).downcast_ref::<NtfyOptions>() {
                Some(options) => Some(options.clone()),
                None => {
                    return Err(Error::unsupported_options(
                        Self::CLASS,
                        NtfyOptions::CLASS,
                        &options.class(),
                    ));
                }
            },
            None => push
                .get_notification()
                .map(|notification| NtfyOptions::from_notification(&notification)),
        };

        let mut options = opts.map_or_else(PhpArray::new, |opts| opts.to_array());

        options.insert("topic", Value::from(self.get_topic()));

        if options.get(&Key::from("title")).is_none_or(Value::is_null) {
            options.insert("title", Value::from(push.subject()));
        }
        if options
            .get(&Key::from("message"))
            .is_none_or(Value::is_null)
        {
            options.insert("message", Value::from(push.get_content()));
        }

        let mut headers = PhpArray::new();

        match (&self.user, &self.password) {
            (Some(user), Some(password)) => {
                let credentials =
                    php_value::base64::encode(format!("{user}:{password}").as_bytes());
                headers.insert("Authorization", Value::from(format!("Basic {credentials}")));
            }
            (None, Some(password)) => {
                headers.insert("Authorization", Value::from(format!("Bearer {password}")));
            }
            _ => {}
        }

        let scheme = if self.secure_http { "https" } else { "http" };
        let endpoint = format!("{scheme}://{}", self.get_endpoint());
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("headers", Value::Array(headers)),
                ("json", Value::Array(options)),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Ntfy server.")?;

        if 200 != status_code {
            return Err(Error::http_transport(
                format!(
                    "Unable to send the Ntfy push notification: \"{}\".",
                    content(&response)?
                ),
                &response,
            ));
        }

        let result = to_array(&response)?;

        let id = at(&result, "id");
        if !id.is_truthy() {
            return Err(Error::http_transport(
                format!(
                    "Unable to send the Ntfy push notification: \"{}\".",
                    content(&response)?
                ),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(id));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(NtfyTransport);
