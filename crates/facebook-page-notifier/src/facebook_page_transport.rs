//! Port of Symfony\Component\Notifier\Bridge\FacebookPage\FacebookPageTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/facebook-page-notifier FacebookPageTransport.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{
    ChatMessage, MessageInterface, MessageOptionsInterface, SentMessage, SharedMessage,
};
use symfony_notifier::transport::http_support::{
    array, at, content, get, request, status_code, str_or, text, to_array,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::FacebookPageOptions;

const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";

const HOST: &str = "graph.facebook.com";

/// `final class FacebookPageTransport extends AbstractTransport`.
pub struct FacebookPageTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    page_access_token: String,
    page_id: String,
    api_version: String,
}

impl std::fmt::Debug for FacebookPageTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FacebookPageTransport")
            .field("page_id", &self.page_id)
            .field("api_version", &self.api_version)
            .finish_non_exhaustive()
    }
}

impl FacebookPageTransport {
    /// `FacebookPageTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\FacebookPage\\FacebookPageTransport";

    /// `new FacebookPageTransport($pageAccessToken, $pageId, $apiVersion, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        page_access_token: &str,
        page_id: &str,
        api_version: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            page_access_token: page_access_token.to_owned(),
            page_id: page_id.to_owned(),
            api_version: api_version.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "facebook-page://{}?page_id={}&api_version={}",
            self.get_endpoint(),
            self.page_id,
            self.api_version,
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<ChatMessage, FacebookPageOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(chat) = message.downcast_ref::<ChatMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        };

        let options = match message.options() {
            Some(options) => match (&*options as &dyn Any).downcast_ref::<FacebookPageOptions>() {
                Some(options) => options.clone(),
                None => {
                    return Err(Error::unsupported_options(
                        Self::CLASS,
                        FacebookPageOptions::CLASS,
                        &options.class(),
                    ));
                }
            },
            None => FacebookPageOptions::default(),
        };

        let endpoint = format!(
            "{}://{}/{}/{}/feed",
            self.base.http_scheme(),
            self.get_endpoint(),
            self.api_version,
            self.page_id
        );
        let mut body = array([("message", Value::from(chat.subject()))]);
        for (key, value) in options.to_array().iter() {
            body.insert(key.clone(), value.clone());
        }

        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("auth_bearer", Value::from(self.page_access_token.as_str())),
                ("body", Value::Array(body)),
            ]),
        )?;

        let status_code = status_code(
            &response,
            "Could not reach the remote Facebook Graph API server.",
        )?;

        if 200 != status_code {
            let error_message = match to_array(&response) {
                Ok(data) => text(get(at(&data, "error"), "message")),
                Err(error) if error.is_a(DECODING) => content(&response)?,
                Err(error) => return Err(error),
            };
            return Err(Error::http_transport(
                format!(
                    "Unable to post the Facebook Page message: error {status_code} (\"{}\").",
                    text(&str_or(&error_message, Value::from("unknown error")))
                ),
                &response,
            ));
        }

        let result = to_array(&response).map_err(|error| {
            if error.is_a(DECODING) {
                Error::http_transport(
                    "Unable to post the Facebook Page message: malformed response from the Facebook Graph API.",
                    &response,
                )
                .with_previous(Arc::new(error))
            } else {
                error
            }
        })?;
        let post_id = match at(&result, "id") {
            Value::String(id) if !id.is_empty() => id.to_string_lossy().into_owned(),
            _ => {
                return Err(Error::http_transport(
                    "Unable to post the Facebook Page message: missing post id.",
                    &response,
                ));
            }
        };

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&post_id);

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(FacebookPageTransport);
