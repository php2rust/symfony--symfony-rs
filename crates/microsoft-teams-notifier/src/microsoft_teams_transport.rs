//! Port of Symfony\Component\Notifier\Bridge\MicrosoftTeams\MicrosoftTeamsTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier MicrosoftTeamsTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{
    ChatMessage, MessageInterface, MessageOptionsInterface, SentMessage, SharedMessage,
};
use symfony_notifier::transport::http_support::{array, at, get, request};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::MicrosoftTeamsOptions;

/// `AbstractTransport::HOST`: upstream's `ENDPOINT` constant is not used
/// by `getEndpoint()`.
const HOST: &str = "localhost";

const TRANSPORT: &str = "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

const UNREACHABLE: &str = "Could not reach the remote MicrosoftTeams server.";

/// `final class MicrosoftTeamsTransport extends AbstractTransport`.
pub struct MicrosoftTeamsTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    path: String,
}

impl std::fmt::Debug for MicrosoftTeamsTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MicrosoftTeamsTransport")
            .finish_non_exhaustive()
    }
}

/// A caught HTTP client exception: a `TransportExceptionInterface`
/// becomes upstream's `TransportException` (without the previous one,
/// whose message holds the URL); any other is thrown on.
fn unreachable(
    error: symfony_http_client::Exception,
    response: &symfony_http_client::Response,
) -> Error {
    if error.is_a(TRANSPORT) {
        Error::http_transport(UNREACHABLE, response)
    } else {
        Error::from_throwable(Box::new(error))
    }
}

impl MicrosoftTeamsTransport {
    /// `MicrosoftTeamsTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\MicrosoftTeams\\MicrosoftTeamsTransport";

    /// `new MicrosoftTeamsTransport($path, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        path: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            path: path.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("microsoftteams://{}{}", self.get_endpoint(), self.path)
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<ChatMessage, MicrosoftTeamsOptions>(message)
    }

    /// See <https://docs.microsoft.com/en-us/microsoftteams/platform/webhooks-and-connectors/how-to/connectors-using#post-a-message-to-the-webhook-using-curl>.
    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        if message.downcast_ref::<ChatMessage>().is_none() {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        }

        let mut options = message.options().map_or_else(
            || MicrosoftTeamsOptions::default().to_array(),
            |o| o.to_array(),
        );
        if options.get(&Key::from("text")).is_none_or(Value::is_null) {
            options.insert("text", Value::from(message.subject()));
        }

        let path = message.recipient_id().unwrap_or_else(|| self.path.clone());
        let endpoint = format!(
            "{}://{}{path}",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([("json", Value::Array(options))]),
        )?;

        let status_code = response
            .get_status_code()
            .map_err(|error| unreachable(error, &response))?;
        let content = if 202 == status_code {
            String::new()
        } else {
            response
                .get_content(false)
                .map_err(|error| unreachable(error, &response))?
                .to_string_lossy()
                .into_owned()
        };

        let headers = response
            .get_headers(false)
            .map_err(|error| Error::from_throwable(Box::new(error)))?;
        let request_id = match get(at(&headers, "x-ms-service-request-id"), 0) {
            Value::Null => get(at(&headers, "request-id"), 0).clone(),
            request_id => request_id.clone(),
        };
        let request_id = match request_id {
            Value::Null => None,
            request_id => Some(symfony_notifier::transport::http_support::text(&request_id)),
        };

        if !matches!(status_code, 200 | 202)
            || content.contains("Microsoft Teams endpoint returned HTTP error 429")
        {
            let original_content = message.subject();

            return Err(Error::http_transport(
                format!(
                    "Unable to post the Microsoft Teams message: \"{original_content}\" ({} : \"{content}\").",
                    request_id.as_deref().unwrap_or_default()
                ),
                &response,
            ));
        }

        let Some(request_id) = request_id else {
            let original_content = message.subject();

            return Err(Error::http_transport(
                format!(
                    "Unable to post the Microsoft Teams message: \"{original_content}\" (request-id not found)."
                ),
                &response,
            ));
        };

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&request_id);

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(MicrosoftTeamsTransport);
