//! Port of Symfony\Component\Notifier\Bridge\LineNotify\LineNotifyTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/line-notify-notifier LineNotifyTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{ChatMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{array, at, request, text, to_array};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "notify-api.line.me";

/// `final class LineNotifyTransport extends AbstractTransport`.
pub struct LineNotifyTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    token: String,
}

impl std::fmt::Debug for LineNotifyTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LineNotifyTransport")
            .finish_non_exhaustive()
    }
}

impl LineNotifyTransport {
    /// `LineNotifyTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\LineNotify\\LineNotifyTransport";

    /// `new LineNotifyTransport($token, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        token: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            token: token.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("linenotify://{}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        message.downcast_ref::<ChatMessage>().is_some()
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(chat) = message.downcast_ref::<ChatMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        };

        let endpoint = format!(
            "{}://{}/api/notify",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("auth_bearer", Value::from(self.token.as_str())),
                (
                    "query",
                    Value::Array(array([("message", Value::from(chat.subject()))])),
                ),
            ]),
        )?;

        // Upstream catches the notifier's own `TransportException` here, so
        // the HTTP client's exception goes up as it is.
        let status_code = response
            .get_status_code()
            .map_err(|error| Error::from_throwable(Box::new(error)))?;

        if 200 != status_code {
            let result = to_array(&response)?;

            let original_content = chat.subject();
            let error_code = php2rs_compatibility_tools::value::ops::to_int(at(&result, "status"));
            let error_message = text(at(&result, "message"));
            return Err(Error::http_transport(
                format!(
                    "Unable to post the Line message: \"{original_content}\" ({error_code}: \"{}\").",
                    trim(&error_message)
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

symfony_notifier::abstract_transport!(LineNotifyTransport);
