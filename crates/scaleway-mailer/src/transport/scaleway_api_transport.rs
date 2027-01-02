//! Port of Symfony\Component\Mailer\Bridge\Scaleway\Transport\ScalewayApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scaleway-mailer Transport/ScalewayApiTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    ResponseError, at, attachment_body, attachment_content_type, attachment_filename, get,
    html_body, message_or_content, status_and_array, string, text, text_body,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::{Address, Email};

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Scaleway\\Transport\\ScalewayApiTransport";

/// `ScalewayApiTransport::HOST`.
const HOST: &str = "api.scaleway.com";

const HEADERS_TO_BYPASS: [&str; 7] = [
    "from",
    "to",
    "cc",
    "bcc",
    "subject",
    "content-type",
    "sender",
];

/// `final class ScalewayApiTransport extends AbstractApiTransport`.
pub struct ScalewayApiTransport {
    api: AbstractApiTransport,
    project_id: String,
    token: String,
    region: Option<String>,
}

impl fmt::Debug for ScalewayApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $token
        f.debug_struct("ScalewayApiTransport")
            .field("project_id", &self.project_id)
            .field("region", &self.region)
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

/// `formatAddress($address)`.
fn format_address(address: &Address) -> Value {
    let mut array = PhpArray::new();
    array.insert("email", string(address.get_address()));
    let name = address.get_name();
    if !name.is_empty() {
        array.insert("name", string(name));
    }
    Value::Array(array)
}

/// `formatAddresses($addresses)`.
fn format_addresses(addresses: &[Address]) -> Value {
    Value::Array(PhpArray::list(addresses.iter().map(format_address)))
}

impl ScalewayApiTransport {
    /// `new ScalewayApiTransport($projectId, $token, $region, $client,
    /// $dispatcher, $logger)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new(
        project_id: impl Into<String>,
        token: impl Into<String>,
        region: Option<String>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            api: AbstractApiTransport::new(client, dispatcher, logger)?,
            project_id: project_id.into(),
            token: token.into(),
            region,
        })
    }

    /// `setHost($host)`.
    #[must_use]
    pub fn set_host(self, host: Option<&str>) -> Self {
        self.api.http.set_host(host);
        self
    }

    /// `setPort($port)`.
    #[must_use]
    pub fn set_port(self, port: Option<i64>) -> Self {
        self.api.http.set_port(port);
        self
    }

    fn do_send_api(
        &self,
        sent_message: &mut SentMessage,
        email: &Email,
        envelope: &EnvelopeRef,
    ) -> Result<Response> {
        let region = self.region.as_deref().unwrap_or("fr-par");
        let path = format!("/transactional-email/v1alpha1/regions/{region}/emails");

        let mut headers = PhpArray::new();
        headers.insert("X-Auth-Token", Value::from(self.token.as_str()));
        let mut options = PhpArray::new();
        options.insert("json", Value::Array(self.get_payload(email, envelope)?));
        options.insert("headers", Value::Array(headers));
        let url = format!("https://{}{path}", self.get_endpoint());
        let response = self
            .api
            .http
            .client()
            .request("POST", url.as_bytes(), options)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;

        let (status_code, result) = match status_and_array(&response) {
            Ok(decoded) => decoded,
            Err(ResponseError::Decoding {
                status_code,
                content,
            }) => {
                return Err(Error::http_transport(
                    format!("Unable to send an email: {content} (code {status_code})."),
                    response,
                ));
            }
            Err(ResponseError::Transport(e)) => {
                return Err(Error::http_transport(
                    "Could not reach the remote Scaleway server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        if 200 != status_code {
            let message = message_or_content(at(&result, "message"), &response)?;
            return Err(Error::http_transport(
                format!("Unable to send an email: {message} (code {status_code})."),
                response,
            ));
        }

        sent_message.set_message_id(text(get(get(at(&result, "emails"), 0), "message_id")));

        Ok(response)
    }

    fn get_payload(&self, email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let sender = envelope.lock().get_sender()?;
        let mut payload = PhpArray::new();
        payload.insert("from", format_address(&sender));
        payload.insert(
            "to",
            format_addresses(&AbstractApiTransport::get_recipients(email, envelope)),
        );
        payload.insert("subject", email.get_subject().map_or(Value::Null, string));
        payload.insert("project_id", Value::from(self.project_id.as_str()));
        let cc = email.get_cc();
        if !cc.is_empty() {
            payload.insert("cc", format_addresses(&cc));
        }
        let bcc = email.get_bcc();
        if !bcc.is_empty() {
            payload.insert("bcc", format_addresses(&bcc));
        }
        if let Some(text) = text_body(email) {
            payload.insert("text", string(text));
        }
        if let Some(html) = html_body(email) {
            payload.insert("html", string(html));
        }
        let attachments = Self::prepare_attachments(email)?;
        if !attachments.is_empty() {
            payload.insert("attachments", Value::Array(PhpArray::list(attachments)));
        }
        let headers = Self::get_custom_headers(email)?;
        if !headers.is_empty() {
            payload.insert("additional_headers", Value::Array(PhpArray::list(headers)));
        }

        Ok(payload)
    }

    fn prepare_attachments(email: &Email) -> Result<Vec<Value>> {
        let mut attachments = Vec::new();
        for attachment in email.get_attachments() {
            let mut entry = PhpArray::new();
            entry.insert(
                "name",
                attachment_filename(&attachment)?.map_or(Value::Null, string),
            );
            entry.insert("type", Value::from(attachment_content_type(&attachment)));
            entry.insert("content", string(attachment_body(&attachment)?));
            attachments.push(Value::Array(entry));
        }

        Ok(attachments)
    }

    fn get_custom_headers(email: &Email) -> Result<Vec<Value>> {
        let mut headers = Vec::new();
        for (name, header) in email.get_headers().all() {
            if HEADERS_TO_BYPASS.contains(&name) {
                continue;
            }

            let mut entry = PhpArray::new();
            entry.insert("key", Value::from(header.get_name()));
            entry.insert("value", string(header.get_body_as_string()?));
            headers.push(Value::Array(entry));
        }

        Ok(headers)
    }

    /// `getEndpoint()`.
    fn get_endpoint(&self) -> String {
        let host = self
            .api
            .http
            .host()
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| HOST.to_owned());
        match self.api.http.port() {
            Some(port) if port != 0 => format!("{host}:{port}"),
            _ => host,
        }
    }
}

/// `assertEquals()` of two transports.
impl PartialEq for ScalewayApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.project_id == other.project_id
            && self.token == other.token
            && self.region == other.region
            && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for ScalewayApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let region = self
            .region
            .as_deref()
            .filter(|r| !r.is_empty() && *r != "0")
            .map_or_default(|r| format!("?region={r}"));
        write!(
            f,
            "scaleway+api://{}@{}{region}",
            self.get_endpoint(),
            self.project_id
        )
    }
}

impl TransportInterface for ScalewayApiTransport {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        self.api.send(
            &self.to_string(),
            CLASS,
            message,
            envelope,
            |sent_message, email, envelope| self.do_send_api(sent_message, &email, &envelope),
        )
    }

    fn abstract_transport(&self) -> Option<&symfony_mailer::transport::AbstractTransport> {
        Some(&self.api.http.base)
    }
}
