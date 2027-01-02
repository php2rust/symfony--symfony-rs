//! Port of Symfony\Component\Notifier\Bridge\Mastodon\MastodonTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mastodon-notifier MastodonTransport.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_http_client::exception::Exception as HttpClientException;
use symfony_mime::part::multipart::form_data_part::{FormKey, FormValue};
use symfony_mime::part::{DataPart, MultipartPart};
use symfony_notifier::message::{ChatMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{array, at, content, pause, text, to_array};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::{MastodonOptions, MediaAttachment};

/// `final class MastodonTransport extends AbstractTransport`.
pub struct MastodonTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    access_token: String,
}

impl std::fmt::Debug for MastodonTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MastodonTransport").finish_non_exhaustive()
    }
}

/// The error of a mime part, as a `RuntimeException`.
fn mime_error(error: &symfony_mime::Error) -> Error {
    Error::runtime(error.to_string())
}

/// The prepared headers and the body of the form that uploads one file.
fn media_form(attachment: &MediaAttachment) -> std::result::Result<(Vec<Value>, Vec<u8>), Caught> {
    let mut fields: Vec<(FormKey, FormValue)> = vec![(
        "file".into(),
        DataPart::new(attachment.file.clone(), None, None, None)
            .map_err(|e| Caught::Notifier(mime_error(&e)))?
            .into(),
    )];
    if let Some(thumbnail) = &attachment.thumbnail {
        fields.push((
            "thumbnail".into(),
            DataPart::new(thumbnail.clone(), None, None, None)
                .map_err(|e| Caught::Notifier(mime_error(&e)))?
                .into(),
        ));
    }
    // `array_filter()`: an empty or "0" description or focus is
    // left out.
    for (key, value) in [
        ("description", &attachment.description),
        ("focus", &attachment.focus),
    ] {
        if let Some(value) = value.as_deref().filter(|v| Value::from(*v).is_truthy()) {
            fields.push((key.into(), value.into()));
        }
    }
    let form_data_part = MultipartPart::form_data(fields);

    let mut headers = Vec::new();
    for (_, header) in form_data_part
        .get_prepared_headers()
        .map_err(|e| Caught::Notifier(mime_error(&e)))?
        .all()
    {
        headers.push(Value::String(PhpString::from(
            header
                .to_string()
                .map_err(|e| Caught::Notifier(mime_error(&e)))?,
        )));
    }
    let body = form_data_part
        .body_to_iterable()
        .map_err(|e| Caught::Notifier(mime_error(&e)))?
        .concat();

    Ok((headers, body))
}

impl MastodonTransport {
    /// `MastodonTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Mastodon\\MastodonTransport";

    /// `new MastodonTransport($accessToken, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        access_token: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            access_token: access_token.to_owned(),
        })
    }

    /// `getEndpoint()`: the DSN's host (Mastodon has no default host).
    fn get_endpoint(&self) -> String {
        self.base.endpoint("")
    }

    fn dsn_string(&self) -> String {
        format!("mastodon://{}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<ChatMessage, MastodonOptions>(message)
    }

    /// `request($method, $url, $options)`: a request to the instance, with
    /// the access token.
    ///
    /// # Errors
    ///
    /// What the client throws.
    pub fn request(
        &self,
        method: &str,
        url: &str,
        mut options: PhpArray,
    ) -> std::result::Result<Response, HttpClientException> {
        let url = format!("{}://{}{url}", self.base.http_scheme(), self.get_endpoint());

        options.insert("auth_bearer", Value::from(self.access_token.as_str()));

        self.client.request(method, url.as_bytes(), options)
    }

    /// See <https://docs.joinmastodon.org/methods/statuses/>.
    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(chat) = message.downcast_ref::<ChatMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        };

        let given = message.options();
        let mut options = given
            .as_ref()
            .map_or_else(PhpArray::new, |options| options.to_array());
        let attachments = given
            .as_ref()
            .and_then(|options| (&**options as &dyn Any).downcast_ref::<MastodonOptions>())
            .map_or_default(|options| options.attachments().to_vec());
        options.insert("status", Value::from(chat.subject()));
        let mut response: Option<Response> = None;

        let sent = (|| {
            if !attachments.is_empty() {
                let media_ids = self.upload_media(&attachments)?;
                options.insert("media_ids", Value::Array(PhpArray::list(media_ids)));
            }

            let sent = self.request(
                "POST",
                "/api/v1/statuses",
                array([("json", Value::Array(options))]),
            );
            let sent = response.insert(sent.map_err(Caught::Http)?).clone();
            let status_code = sent.get_status_code().map_err(Caught::Http)?;
            let result = sent.to_array(false).map_err(Caught::Http)?;
            Ok((sent, status_code, result))
        })();
        let (response, status_code, result) = match sent {
            Ok(sent) => sent,
            Err(Caught::Notifier(error)) => return Err(error),
            Err(Caught::Http(error)) => {
                let message = error.to_string();
                let error = Arc::new(error);
                return Err(match &response {
                    Some(response) => Error::http_transport(message, response).with_previous(error),
                    None => Error::runtime(message).with_previous(error),
                });
            }
        };

        if 200 != status_code {
            return Err(Error::http_transport(
                format!(
                    "Unable to post the Mastodon message: {}.",
                    error_message(&response)?
                ),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(at(&result, "id")));

        Ok(sent_message)
    }

    /// `uploadMedia($media)`: posts each file to `/api/v2/media`, then reads
    /// the ids (the unread responses are cancelled on failure).
    fn upload_media(&self, media: &[MediaAttachment]) -> std::result::Result<Vec<Value>, Caught> {
        let mut responses = Vec::new();

        for attachment in media {
            let (headers, body) = media_form(attachment)?;
            responses.push(
                self.request(
                    "POST",
                    "/api/v2/media",
                    array([
                        ("headers", Value::Array(PhpArray::list(headers))),
                        ("body", Value::String(PhpString::from(body))),
                    ]),
                )
                .map_err(Caught::Http)?,
            );
        }

        let mut media_ids = Vec::new();
        let mut pending = responses.into_iter();

        let read = (|| {
            for response in pending.by_ref() {
                let mut response = response;
                let result = response.to_array(false).map_err(Caught::Http)?;

                if 300 <= response.get_status_code().map_err(Caught::Http)? {
                    return Err(Caught::Notifier(Error::http_transport(
                        format!(
                            "Unable to upload media as attachment: {}.",
                            error_message(&response)?
                        ),
                        &response,
                    )));
                }

                let mut attempt = 1;
                while matches!(response.get_status_code().map_err(Caught::Http)?, 202 | 206)
                    && at(&result, "url").is_null()
                {
                    if MAX_MEDIA_ATTEMPTS < attempt {
                        return Err(Caught::Notifier(Error::http_transport(
                            "Unable to upload media as attachment: the server is still processing it.",
                            &response,
                        )));
                    }

                    response = self
                        .request(
                            "GET",
                            &format!("/api/v1/media/{}", text(at(&result, "id"))),
                            PhpArray::new(),
                        )
                        .map_err(Caught::Http)?;
                    pause(&response, f64::from(attempt.min(5)))?;

                    if 422 == response.get_status_code().map_err(Caught::Http)? {
                        let result = response.to_array(false).map_err(Caught::Http)?;
                        return Err(Caught::Notifier(Error::http_transport(
                            format!(
                                "Unable to upload media as attachment: \"{}\".",
                                text(at(&result, "error"))
                            ),
                            &response,
                        )));
                    }
                    attempt += 1;
                }

                media_ids.push(at(&result, "id").clone());
            }
            Ok(())
        })();
        // `finally`: cancel the responses not read.
        for response in pending {
            response.cancel();
        }
        read?;

        Ok(media_ids)
    }
}

/// How many times the state of an uploaded file is read before the
/// transport gives up.
const MAX_MEDIA_ATTEMPTS: u32 = 60;

/// `getErrorMessage($response)`.
fn error_message(response: &Response) -> Result<String> {
    let result = to_array(response)?;
    let error = match at(&result, "error") {
        Value::Null => content(response)?,
        error => text(error),
    };

    Ok(match at(&result, "error_description") {
        Value::Null => format!("\"{error}\""),
        description => format!("\"{}\" ({error})", text(description)),
    })
}

/// What `doSend()`'s `try` block throws: an HTTP client exception (caught
/// there) or another exception (not caught).
enum Caught {
    Http(HttpClientException),
    Notifier(Error),
}

impl From<Error> for Caught {
    fn from(error: Error) -> Self {
        Self::Notifier(error)
    }
}

symfony_notifier::abstract_transport!(MastodonTransport);
