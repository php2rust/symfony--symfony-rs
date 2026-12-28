//! Port of Symfony\Component\Notifier\Bridge\Threads\ThreadsTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/threads-notifier ThreadsTransport.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_notifier::message::{
    ChatMessage, MessageInterface, MessageOptionsInterface, SentMessage, SharedMessage,
};
use symfony_notifier::transport::http_support::{
    array, at, content, pause, request, status_code, text, to_array,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::ThreadsOptions;

const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";

/// What `getContainerStatus()` reads from the reply.
struct ContainerStatus {
    status: String,
    error_message: Option<String>,
    response: Response,
}

/// `trim($string)`.
fn trimmed(string: &str) -> String {
    String::from_utf8_lossy(php2rs_compatibility_tools::value::string::trim(
        string.as_bytes(),
    ))
    .into_owned()
}

/// `$data[$key]` when it is a string.
fn string(data: &PhpArray, key: &str) -> Option<String> {
    match at(data, key) {
        Value::String(string) => Some(string.to_string_lossy().into_owned()),
        _ => None,
    }
}

/// `assertHttpsUrl($url, $field)`.
fn assert_https_url(body: &PhpArray, field: &str) -> Result<()> {
    let url = string(body, field).unwrap_or_default();
    if !url.to_ascii_lowercase().starts_with("https://") {
        return Err(Error::invalid_argument(format!(
            "Threads \"{field}\" must be a public HTTPS URL."
        )));
    }

    Ok(())
}

/// `decodeSuccessfulResponse($response, $failurePrefix)`.
fn decode_successful_response(response: &Response, failure_prefix: &str) -> Result<PhpArray> {
    let status_code = status_code(
        response,
        "Could not reach the remote Threads Graph API server.",
    )?;

    if !(200..300).contains(&status_code) {
        return Err(Error::http_transport(
            format!(
                "{failure_prefix}: {}",
                format_graph_error(response, status_code)?
            ),
            response,
        ));
    }

    to_array(response).map_err(|error| {
        if error.is_a(DECODING) {
            Error::http_transport(
                format!("{failure_prefix}: malformed response from the Threads Graph API."),
                response,
            )
            .with_previous(Arc::new(error))
        } else {
            error
        }
    })
}

/// `formatGraphError($response, $statusCode)`.
fn format_graph_error(response: &Response, status_code: i64) -> Result<String> {
    match to_array(response) {
        Ok(data) => {
            if let Value::Array(error) = at(&data, "error") {
                let or_none = |key| match at(error, key) {
                    Value::Null => "n/a".to_owned(),
                    value => text(value),
                };
                return Ok(format!(
                    "HTTP {status_code}, code {}, subcode {}, fbtrace_id {} (\"{}\")",
                    or_none("code"),
                    or_none("error_subcode"),
                    string(error, "fbtrace_id").unwrap_or_else(|| "n/a".to_owned()),
                    string(error, "message").unwrap_or_else(|| "unknown error".to_owned()),
                ));
            }
        }
        Err(error) if error.is_a(DECODING) => {}
        Err(error) => return Err(error),
    }

    let raw = content(response).unwrap_or_default();
    let raw = if raw.is_empty() {
        "unknown error"
    } else {
        &raw
    };
    Ok(format!("HTTP {status_code} (\"{raw}\")"))
}

const HOST: &str = "graph.threads.net";

/// `final class ThreadsTransport extends AbstractTransport`.
pub struct ThreadsTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    access_token: String,
    user_id: String,
    api_version: String,
    poll_attempts: i64,
    poll_delay: f64,
}

impl std::fmt::Debug for ThreadsTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ThreadsTransport")
            .field("user_id", &self.user_id)
            .field("api_version", &self.api_version)
            .finish_non_exhaustive()
    }
}

impl ThreadsTransport {
    /// `ThreadsTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Threads\\ThreadsTransport";

    pub const MAX_TEXT_LENGTH: usize = 500;
    /// How many times a media container is checked before giving up.
    pub const POLL_ATTEMPTS: i64 = 30;
    /// The seconds between two checks.
    pub const POLL_DELAY_SECONDS: f64 = 2.0;

    /// `new ThreadsTransport($accessToken, $userId, $apiVersion, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        access_token: &str,
        user_id: &str,
        api_version: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            access_token: access_token.to_owned(),
            user_id: user_id.to_owned(),
            api_version: api_version.to_owned(),
            poll_attempts: Self::POLL_ATTEMPTS,
            poll_delay: Self::POLL_DELAY_SECONDS,
        })
    }

    /// The `$pollAttempts` and `$pollDelay` arguments of the constructor.
    #[must_use]
    pub fn with_polling(mut self, attempts: i64, delay: f64) -> Self {
        self.poll_attempts = attempts;
        self.poll_delay = delay;
        self
    }

    /// `$this->pollAttempts`.
    #[must_use]
    pub fn poll_attempts(&self) -> i64 {
        self.poll_attempts
    }

    /// `$this->pollDelay`.
    #[must_use]
    pub fn poll_delay(&self) -> f64 {
        self.poll_delay
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "threads://{}?user_id={}&api_version={}",
            self.get_endpoint(),
            self.user_id,
            self.api_version,
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<ChatMessage, ThreadsOptions>(message)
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
            Some(options) => match (&*options as &dyn Any).downcast_ref::<ThreadsOptions>() {
                Some(options) => options.clone(),
                None => {
                    return Err(Error::unsupported_options(
                        Self::CLASS,
                        ThreadsOptions::CLASS,
                        &options.class(),
                    ));
                }
            },
            None => ThreadsOptions::default(),
        };

        let subject = trimmed(&chat.subject());
        let media_type = options.get_media_type();

        if media_type == ThreadsOptions::MEDIA_TYPE_TEXT && subject.is_empty() {
            return Err(Error::invalid_argument(
                "Threads text posts require a non-empty message subject.",
            ));
        }
        if subject.chars().count() > Self::MAX_TEXT_LENGTH {
            return Err(Error::invalid_argument(format!(
                "Threads text exceeds the {} character limit.",
                Self::MAX_TEXT_LENGTH
            )));
        }

        let mut create_body = options.to_array();
        if !subject.is_empty() {
            create_body.insert("text", Value::from(subject));
        }
        if media_type == ThreadsOptions::MEDIA_TYPE_IMAGE {
            assert_https_url(&create_body, "image_url")?;
        }
        if media_type == ThreadsOptions::MEDIA_TYPE_VIDEO {
            assert_https_url(&create_body, "video_url")?;
        }

        let (created, response) = self.post(
            "threads",
            create_body,
            "Unable to create the Threads media container",
        )?;
        let Some(container_id) = string(&created, "id").filter(|id| !id.is_empty()) else {
            return Err(Error::http_transport(
                "Unable to create the Threads media container: missing container id.",
                &response,
            ));
        };

        if media_type != ThreadsOptions::MEDIA_TYPE_TEXT {
            self.wait_until_container_ready(&container_id)?;
        }

        let (published, response) = self.post(
            "threads_publish",
            array([("creation_id", Value::from(container_id))]),
            "Unable to publish the Threads container",
        )?;
        let Some(message_id) = string(&published, "id").filter(|id| !id.is_empty()) else {
            return Err(Error::http_transport(
                "Unable to publish the Threads container: missing post id.",
                &response,
            ));
        };

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&message_id);

        Ok(sent_message)
    }

    /// `getContainerStatus($containerId)`.
    fn get_container_status(&self, container_id: &str) -> Result<ContainerStatus> {
        let container_id = trimmed(container_id);
        if container_id.is_empty() {
            return Err(Error::invalid_argument("Threads container id is empty."));
        }

        let response = request(
            &self.client,
            "GET",
            &self.graph_url(&container_id),
            array([
                ("auth_bearer", Value::from(self.access_token.as_str())),
                (
                    "query",
                    Value::Array(array([("fields", Value::from("id,status,error_message"))])),
                ),
            ]),
        )?;
        let data =
            decode_successful_response(&response, "Unable to fetch the Threads container status")?;

        Ok(ContainerStatus {
            status: string(&data, "status").map_or_else(
                || "UNKNOWN".to_owned(),
                |status| status.to_ascii_uppercase(),
            ),
            error_message: string(&data, "error_message"),
            response,
        })
    }

    /// `waitUntilContainerReady($containerId)`.
    fn wait_until_container_ready(&self, container_id: &str) -> Result<()> {
        let mut last = None;
        for _ in 0..self.poll_attempts {
            let status = self.get_container_status(container_id)?;
            match status.status.as_str() {
                "FINISHED" | "PUBLISHED" => return Ok(()),
                code @ ("ERROR" | "EXPIRED") => {
                    return Err(Error::http_transport(
                        format!(
                            "Threads container processing failed (status \"{code}\"): \"{}\"",
                            status.error_message.as_deref().unwrap_or("unknown error")
                        ),
                        &status.response,
                    ));
                }
                _ => {}
            }

            pause(&status.response, self.poll_delay)?;
            last = Some(status);
        }

        let status = match last {
            Some(status) => status,
            None => self.get_container_status(container_id)?,
        };
        Err(Error::http_transport(
            format!("Threads container \"{container_id}\" did not finish processing in time."),
            &status.response,
        ))
    }

    /// A `POST` of a form body, with its decoded reply.
    fn post(
        &self,
        path: &str,
        body: PhpArray,
        failure_prefix: &str,
    ) -> Result<(PhpArray, Response)> {
        let response = request(
            &self.client,
            "POST",
            &self.graph_url(&format!("{}/{path}", self.user_id)),
            array([
                ("auth_bearer", Value::from(self.access_token.as_str())),
                ("body", Value::Array(body)),
            ]),
        )?;
        let data = decode_successful_response(&response, failure_prefix)?;

        Ok((data, response))
    }

    /// `graphUrl($path)`.
    fn graph_url(&self, path: &str) -> String {
        format!(
            "{}://{}/{}/{}",
            self.base.http_scheme(),
            self.get_endpoint(),
            self.api_version,
            path.trim_start_matches('/')
        )
    }
}

symfony_notifier::abstract_transport!(ThreadsTransport);
