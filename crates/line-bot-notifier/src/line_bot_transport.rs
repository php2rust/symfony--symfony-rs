//! Port of Symfony\Component\Notifier\Bridge\LineBot\LineBotTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/line-bot-notifier LineBotTransport.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{ChatMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{array, at, request, status_code, to_array};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::LineBotOptions;

const HOST: &str = "api.line.me";

/// `final class LineBotTransport extends AbstractTransport`.
pub struct LineBotTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    access_token: String,
    receiver: String,
}

impl std::fmt::Debug for LineBotTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LineBotTransport")
            .field("receiver", &self.receiver)
            .finish_non_exhaustive()
    }
}

impl LineBotTransport {
    /// `LineBotTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\LineBot\\LineBotTransport";

    /// `new LineBotTransport($accessToken, $receiver, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        access_token: &str,
        receiver: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            access_token: access_token.to_owned(),
            receiver: receiver.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "linebot://{}?receiver={}",
            self.get_endpoint(),
            self.receiver
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<ChatMessage, LineBotOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(chat) = message.downcast_ref::<ChatMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        };

        let mut options = match message.options() {
            Some(options) => {
                if !(&*options as &dyn Any).is::<LineBotOptions>() {
                    return Err(Error::unsupported_options(
                        Self::CLASS,
                        LineBotOptions::CLASS,
                        &options.class(),
                    ));
                }
                options.to_array()
            }
            None => PhpArray::new(),
        };
        if at(&options, "to").is_null() {
            let to = message
                .recipient_id()
                .filter(|id| !id.is_empty() && id != "0")
                .unwrap_or_else(|| self.receiver.clone());
            options.insert("to", Value::from(to));
        }
        options.insert(
            "messages",
            Value::Array(PhpArray::list([Value::Array(array([
                ("type", Value::from("text")),
                ("text", Value::from(chat.subject())),
            ]))])),
        );

        let response = request(
            &self.client,
            "POST",
            &format!(
                "{}://{}/v2/bot/message/push",
                self.base.http_scheme(),
                self.get_endpoint()
            ),
            array([
                ("auth_bearer", Value::from(self.access_token.as_str())),
                ("json", Value::Array(options)),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote LINE server.")?;

        if 200 != status_code {
            let original_content = chat.subject();

            // `$result['message']` when it is a string, else "".
            let result = to_array(&response)?;
            let result_message = match at(&result, "message") {
                Value::String(message) => message.to_string_lossy().into_owned(),
                _ => String::new(),
            };

            return Err(Error::http_transport(
                format!(
                    "Unable to post the LINE message: \"{original_content}\" ({status_code}: \"{}\").",
                    trim(&result_message)
                ),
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

/// PHP's `trim()`.
fn trim(s: &str) -> &str {
    s.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

symfony_notifier::abstract_transport!(LineBotTransport);
