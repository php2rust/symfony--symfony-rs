//! Port of Symfony\Component\Notifier\Bridge\GoogleChat\GoogleChatTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/google-chat-notifier GoogleChatTransport.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{
    ChatMessage, MessageInterface, MessageOptionsInterface, SentMessage, SharedMessage,
};
use symfony_notifier::transport::http_support::{
    array, at, content, get, request, text, without_empty,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::GoogleChatOptions;

const HOST: &str = "chat.googleapis.com";

/// `Symfony\Contracts\HttpClient\Exception\DecodingExceptionInterface`.
const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";

/// `final class GoogleChatTransport extends AbstractTransport`.
pub struct GoogleChatTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    space: String,
    access_key: String,
    access_token: String,
    thread_key: Option<String>,
}

impl std::fmt::Debug for GoogleChatTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GoogleChatTransport")
            .field("space", &self.space)
            .field("thread_key", &self.thread_key)
            .finish_non_exhaustive()
    }
}

/// `urlencode($value)`.
fn urlencode(value: &str) -> String {
    String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::urlencode(
        value.as_bytes(),
    ))
    .into_owned()
}

/// A truthy string (`'' !== $s && '0' !== $s`).
fn truthy(value: Option<&str>) -> Option<&str> {
    value.filter(|value| Value::from(*value).is_truthy())
}

impl GoogleChatTransport {
    /// `GoogleChatTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\GoogleChat\\GoogleChatTransport";

    /// `new GoogleChatTransport($space, $accessKey, $accessToken,
    /// $threadKey, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        space: &str,
        access_key: &str,
        access_token: &str,
        thread_key: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            space: space.to_owned(),
            access_key: access_key.to_owned(),
            access_token: access_token.to_owned(),
            thread_key: thread_key.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "googlechat://{}/{}{}",
            self.get_endpoint(),
            self.space,
            truthy(self.thread_key.as_deref())
                .map_or_else(String::new, |key| format!("?thread_key={}", urlencode(key)))
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<ChatMessage, GoogleChatOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(chat) = message.downcast_ref::<ChatMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        };

        let given = message.options();
        let options = match &given {
            Some(options) => match (&**options as &dyn Any).downcast_ref::<GoogleChatOptions>() {
                Some(options) => options.clone(),
                None => {
                    return Err(Error::unsupported_options(
                        Self::CLASS,
                        GoogleChatOptions::CLASS,
                        &options.class(),
                    ));
                }
            },
            None => match chat.get_notification() {
                Some(notification) => GoogleChatOptions::from_notification(&notification),
                None => GoogleChatOptions::from_message(chat),
            },
        };

        let thread_key =
            truthy(options.get_thread_key()).or_else(|| truthy(self.thread_key.as_deref()));
        let url = format!(
            "{}://{}/v1/spaces/{}/messages?key={}&token={}{}",
            self.base.http_scheme(),
            self.get_endpoint(),
            self.space,
            urlencode(&self.access_key),
            urlencode(&self.access_token),
            if thread_key.is_some() {
                "&messageReplyOption=REPLY_MESSAGE_FALLBACK_TO_NEW_THREAD"
            } else {
                ""
            }
        );

        let mut body = without_empty(&options.to_array());
        if let Some(thread_key) = thread_key {
            let mut thread = match body.get(&Key::from("thread")) {
                Some(Value::Array(thread)) => thread.clone(),
                _ => PhpArray::new(),
            };
            thread.insert("threadKey", Value::from(thread_key));
            body.insert("thread", Value::Array(thread));
        }

        let response = request(
            &self.client,
            "POST",
            &url,
            array([("json", Value::Array(body))]),
        )?;

        // The HTTP client's exceptions (their messages have the URL, so the
        // key and the token) are not kept as the previous exception.
        let unreachable =
            || Error::http_transport("Could not reach the remote GoogleChat server.", &response);
        let status_code = response.get_status_code().map_err(|_| unreachable())?;

        let result = match response.to_array(false) {
            Ok(result) => result,
            Err(error) if error.is_a(DECODING) => {
                return Err(Error::http_transport(
                    "Unable to post the Google Chat message: Invalid response.",
                    &response,
                )
                .with_code(status_code));
            }
            Err(_) => return Err(unreachable()),
        };

        if 200 != status_code {
            let error = at(&result, "error");
            let error_message = match get(error, "message") {
                Value::Null => content(&response)?,
                error_message => text(error_message),
            };
            let code = match get(error, "code") {
                Value::Null => status_code,
                code => php2rs_compatibility_tools::value::ops::to_int(code),
            };
            return Err(Error::http_transport(
                format!("Unable to post the Google Chat message: \"{error_message}\"."),
                &response,
            )
            .with_code(code));
        }

        if result.get(&Key::from("name")).is_none() {
            return Err(Error::http_transport(
                format!(
                    "Unable to post the Google Chat message: \"{}\".",
                    content(&response)?
                ),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(at(&result, "name")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(GoogleChatTransport);
