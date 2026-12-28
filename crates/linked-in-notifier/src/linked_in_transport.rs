//! Port of Symfony\Component\Notifier\Bridge\LinkedIn\LinkedInTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/linked-in-notifier LinkedInTransport.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{
    ChatMessage, MessageInterface, MessageOptionsInterface, SentMessage, SharedMessage,
};
use symfony_notifier::transport::http_support::{
    array, array_filter, at, content, request, status_code, text, to_array,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::share::{AuthorShare, LifecycleStateShare, ShareContentShare, VisibilityShare};
use crate::{LinkedInAuthorType, LinkedInOptions};

const HOST: &str = "api.linkedin.com";

/// `final class LinkedInTransport extends AbstractTransport`.
pub struct LinkedInTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    auth_token: String,
    account_id: String,
    author_type: LinkedInAuthorType,
}

impl std::fmt::Debug for LinkedInTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LinkedInTransport")
            .field("account_id", &self.account_id)
            .field("author_type", &self.author_type)
            .finish_non_exhaustive()
    }
}

impl LinkedInTransport {
    /// `LinkedInTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\LinkedIn\\LinkedInTransport";

    /// `new LinkedInTransport($authToken, $accountId, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        auth_token: &str,
        account_id: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            auth_token: auth_token.to_owned(),
            account_id: account_id.to_owned(),
            author_type: LinkedInAuthorType::Person,
        })
    }

    /// The `$authorType` argument of the constructor.
    #[must_use]
    pub fn with_author_type(mut self, author_type: LinkedInAuthorType) -> Self {
        self.author_type = author_type;
        self
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        let query = match self.author_type {
            LinkedInAuthorType::Person => String::new(),
            author_type @ LinkedInAuthorType::Organization => {
                format!("?author={}", author_type.value())
            }
        };

        format!("linkedin://{}{query}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<ChatMessage, LinkedInOptions>(message)
    }

    /// See <https://docs.microsoft.com/en-us/linkedin/marketing/integrations/community-management/shares/ugc-post-api>.
    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(chat) = message.downcast_ref::<ChatMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        };

        let options = match message.options() {
            Some(options) => match (&*options as &dyn Any).downcast_ref::<LinkedInOptions>() {
                Some(options) => Some(options.clone()),
                None => {
                    return Err(Error::unsupported_options(
                        Self::CLASS,
                        LinkedInOptions::CLASS,
                        &options.class(),
                    ));
                }
            },
            None => chat.get_notification().map(|notification| {
                LinkedInOptions::from_notification(&notification).author(&AuthorShare::new(
                    &self.account_id,
                    self.author_type.value(),
                ))
            }),
        };

        let endpoint = format!(
            "{}://{}/v2/ugcPosts",
            self.base.http_scheme(),
            self.get_endpoint()
        );

        let body = options.map_or_else(
            || self.body_from_message_with_no_option(chat),
            |options| options.to_array(),
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("auth_bearer", Value::from(self.auth_token.as_str())),
                (
                    "headers",
                    Value::Array(array([("X-Restli-Protocol-Version", Value::from("2.0.0"))])),
                ),
                ("json", Value::Array(array_filter(&body))),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote LinkedIn server.")?;

        if 201 != status_code {
            return Err(Error::http_transport(
                format!(
                    "Unable to post the Linkedin message: \"{}\".",
                    content(&response)?
                ),
                &response,
            ));
        }

        let result = to_array(&response)?;

        let id = at(&result, "id");
        if id.is_null() || *id == Value::from("") {
            let error = match at(&result, "error") {
                Value::Null => "missing post id".to_owned(),
                error => text(error),
            };
            return Err(Error::http_transport(
                format!("Unable to post the Linkedin message: \"{error}\"."),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(id));

        Ok(sent_message)
    }

    /// `bodyFromMessageWithNoOption($message)`.
    fn body_from_message_with_no_option(&self, message: &ChatMessage) -> PhpArray {
        LinkedInOptions::default()
            .specific_content(&ShareContentShare::from_text(&message.subject()))
            .visibility(&VisibilityShare::default())
            .lifecycle_state(&LifecycleStateShare::default())
            .author(&AuthorShare::new(
                &self.account_id,
                self.author_type.value(),
            ))
            .to_array()
    }
}

symfony_notifier::abstract_transport!(LinkedInTransport);
