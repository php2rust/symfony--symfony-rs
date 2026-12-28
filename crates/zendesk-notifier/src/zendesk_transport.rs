//! Port of Symfony\Component\Notifier\Bridge\Zendesk\ZendeskTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/zendesk-notifier ZendeskTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{ChatMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{
    array, at, auth_basic, request, status_code, text, to_array,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::ZendeskOptions;

/// `AbstractTransport::HOST`: the transport has no host of its own.
const HOST: &str = "localhost";

/// `final class ZendeskTransport extends AbstractTransport`.
pub struct ZendeskTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    email: String,
    token: String,
}

impl std::fmt::Debug for ZendeskTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ZendeskTransport")
            .field("email", &self.email)
            .finish_non_exhaustive()
    }
}

impl ZendeskTransport {
    /// `ZendeskTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Zendesk\\ZendeskTransport";

    /// `new ZendeskTransport($email, $token, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        email: &str,
        token: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            email: email.to_owned(),
            token: token.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("zendesk://{}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<ChatMessage, ZendeskOptions>(message)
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
            "{}://{}/api/v2/tickets.json",
            self.base.http_scheme(),
            self.get_endpoint()
        );

        let content = chat
            .get_notification()
            .map_or_else(String::new, |notification| notification.get_content());
        let mut ticket = array([
            ("subject", Value::from(message.subject())),
            (
                "comment",
                Value::Array(array([("body", Value::from(content))])),
            ),
        ]);

        let options = message
            .options()
            .map_or_else(PhpArray::new, |o| o.to_array());
        if let Some(priority) = options
            .get(&Key::from("priority"))
            .filter(|priority| !priority.is_null())
        {
            ticket.insert("priority", priority.clone());
        }

        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "auth_basic",
                    auth_basic(&format!("{}/token", self.email), &self.token),
                ),
                (
                    "json",
                    Value::Array(array([("ticket", Value::Array(ticket))])),
                ),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Zendesk server.")?;

        if 201 != status_code {
            let result = to_array(&response)?;

            let error_message = match at(&result, "error") {
                Value::Array(errors) => errors.values().map(text).collect::<Vec<_>>().join(" | "),
                error => text(error),
            };

            return Err(Error::http_transport(
                format!("Unable to post the Zendesk message: \"{error_message}\"."),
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

symfony_notifier::abstract_transport!(ZendeskTransport);
