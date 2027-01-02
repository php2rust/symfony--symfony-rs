//! Port of Symfony\Component\Mailer\Bridge\AhaSend\Transport\AhaSendApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/aha-send-mailer Transport/AhaSendApiTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, base64};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Class, Error, Result};
use symfony_mailer::header::{TagHeader, TrackingHeader};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    ResponseError, at, attachment_content_type, html_body, status_and_array, string, text,
    text_body, truthy,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::{Header, HeaderBody, Headers};
use symfony_mime::{Address, Email};

use crate::event::AhaSendDeliveryEvent;

/// `AhaSendApiTransport::HOST`.
const HOST: &str = "api.ahasend.com";

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\AhaSend\\Transport\\AhaSendApiTransport";

/// The headers `prepareHeaders()` leaves out: the API does not accept
/// them, and a `Bcc` header would show the Bcc addresses to every
/// recipient.
const HEADERS_TO_BYPASS: [&str; 5] = ["to", "from", "subject", "reply-to", "bcc"];

/// `withoutAngleBrackets($messageId)`.
pub(crate) fn without_angle_brackets(message_id: &str) -> &str {
    message_id
        .strip_prefix('<')
        .and_then(|id| id.strip_suffix('>'))
        .unwrap_or(message_id)
}

/// `final class AhaSendApiTransport extends AbstractApiTransport`.
pub struct AhaSendApiTransport {
    api: AbstractApiTransport,
    api_key: String,
    account_id: Option<String>,
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
}

impl fmt::Debug for AhaSendApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $apiKey
        f.debug_struct("AhaSendApiTransport")
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

impl AhaSendApiTransport {
    /// `new AhaSendApiTransport($apiKey, $client, $dispatcher, $logger,
    /// $accountId)`: without an account id it sends through the legacy v1
    /// API, which is deprecated.
    ///
    /// # Errors
    ///
    /// The `IncompleteDsnException` of a v2 key without an account id, and
    /// what `HttpClient::create()` throws.
    pub fn new(
        api_key: impl Into<String>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
        account_id: Option<&str>,
    ) -> Result<Self> {
        let api = AbstractApiTransport::new(client, dispatcher.clone(), logger)?;
        let api_key = api_key.into();
        let account_id = account_id
            .filter(|id| truthy(id.as_bytes()))
            .map(str::to_owned);
        if account_id.is_none() && api_key.starts_with("aha-sk-") {
            return Err(Error::new(
                Class::IncompleteDsn,
                "A v2 AhaSend API key requires an account id: use the \"ahasend+api://API_KEY:ACCOUNT_ID@default\" DSN.",
            ));
        }
        Ok(Self {
            api,
            api_key,
            account_id,
            dispatcher,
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

    /// Sends `payload` to `path`: the response, its status code and its
    /// decoded body.
    fn request(
        &self,
        path: &str,
        header: (&str, String),
        payload: PhpArray,
    ) -> Result<(Response, i64, PhpArray)> {
        let mut headers = PhpArray::new();
        headers.insert(header.0, Value::from(header.1));
        let mut options = PhpArray::new();
        options.insert("json", Value::Array(payload));
        options.insert("headers", Value::Array(headers));
        let url = format!("https://{}{path}", self.get_endpoint());
        let response = self
            .api
            .http
            .client()
            .request("POST", url.as_bytes(), options)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;

        match status_and_array(&response) {
            Ok((status_code, result)) => Ok((response, status_code, result)),
            Err(ResponseError::Decoding {
                status_code,
                content,
            }) => Err(Error::http_transport(
                format!("Unable to send an email: {content} (code {status_code})."),
                response,
            )),
            Err(ResponseError::Transport(e)) => Err(Error::http_transport(
                "Could not reach the remote AhaSend server.",
                response,
            )
            .with_previous(Arc::new(e))),
        }
    }

    /// The exception for an unexpected status code.
    fn unable_to_send(response: Response, status_code: i64) -> Error {
        let content = response.get_content(false).map_or_else(
            |_| String::new(),
            |content| content.to_string_lossy().into_owned(),
        );
        Error::http_transport(
            format!("Unable to send an email: {content} (code {status_code})."),
            response,
        )
    }

    /// `$this->dispatcher?->dispatch(new AhaSendDeliveryEvent($error))`.
    fn dispatch_error(&self, error: &Value) -> Result<()> {
        if let Some(dispatcher) = &self.dispatcher {
            let mut event = AhaSendDeliveryEvent::new(text(error));
            dispatcher
                .dispatch(&mut event, None)
                .map_err(Error::from_throwable)?;
        }
        Ok(())
    }

    fn do_send_api(
        &self,
        sent_message: &mut SentMessage,
        email: &Email,
        envelope: &EnvelopeRef,
    ) -> Result<Response> {
        let Some(account_id) = &self.account_id else {
            return self.do_send_legacy_api(email, envelope);
        };

        let (response, status_code, result) = self.request(
            &format!("/v2/accounts/{account_id}/messages"),
            ("Authorization", format!("Bearer {}", self.api_key)),
            Self::get_payload(email, envelope)?,
        )?;

        if 202 != status_code {
            return Err(Self::unable_to_send(response, status_code));
        }

        // One entry per recipient. Responses from before "message_id_header"
        // was added have the Message-ID header in "id". The angle brackets
        // are removed so that the ID matches the one of the remote events.
        let mut message_id = None;
        if let Value::Array(data) = at(&result, "data") {
            for message in data.values().filter_map(Value::as_array) {
                let header = message
                    .get(&Key::from("message_id_header"))
                    .or_else(|| message.get(&Key::from("id")))
                    .filter(|header| header.is_truthy());
                if let (None, Some(header)) = (&message_id, header) {
                    message_id = Some(without_angle_brackets(&text(header)).to_owned());
                }

                let error = at(message, "error");
                if error.is_truthy() {
                    self.dispatch_error(error)?;
                }
            }
        }

        if let Some(message_id) = message_id {
            sent_message.set_message_id(message_id);
        }

        Ok(response)
    }

    /// `doSendLegacyApi($sentMessage, $email, $envelope)`: the v1 API.
    fn do_send_legacy_api(&self, email: &Email, envelope: &EnvelopeRef) -> Result<Response> {
        symfony_deprecation_contracts::trigger_deprecation(
            b"symfony/aha-send-mailer",
            b"8.2",
            b"Sending through the legacy AhaSend v1 API is deprecated, use a v2 API key and add your account id to the DSN.",
        );

        let (response, status_code, result) = self.request(
            "/v1/email/send",
            ("X-Api-Key", self.api_key.clone()),
            Self::get_legacy_payload(email, envelope)?,
        )?;

        if 201 != status_code {
            return Err(Self::unable_to_send(response, status_code));
        }

        if php2rs_compatibility_tools::value::ops::to_int(at(&result, "fail_count")) > 0
            && let Value::Array(errors) = at(&result, "errors")
        {
            for error in errors.values() {
                self.dispatch_error(error)?;
            }
        }

        Ok(response)
    }

    /// `formatAddresses($addresses)`.
    fn format_addresses(addresses: &[Address]) -> Result<Value> {
        let mut list = Vec::new();
        for address in addresses {
            list.push(Value::Array(Self::format_address(address)?));
        }
        Ok(Value::Array(PhpArray::list(list)))
    }

    /// `getPayload($email, $envelope)` (private; public here for
    /// upstream's `ReflectionMethod` tests): the message of the v2 API.
    /// `"From"` and `"Subject"` headers are handled by the message itself.
    ///
    /// # Errors
    ///
    /// When the envelope has no sender, or an address, header or
    /// attachment cannot be rendered.
    pub fn get_payload(email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let (sender, recipients) = {
            let envelope = envelope.lock();
            (envelope.get_sender()?, envelope.get_recipients())
        };
        let mut payload = PhpArray::new();
        payload.insert("recipients", Self::format_addresses(&recipients)?);
        payload.insert("from", Value::Array(Self::format_address(&sender)?));
        payload.insert("subject", email.get_subject().map_or(Value::Null, string));

        if let Some(text) = text_body(email) {
            payload.insert("text_content", string(text));
        }
        if let Some(html) = html_body(email) {
            payload.insert("html_content", string(html));
        }
        // array_pop($replyTo): the last Reply-To
        if let Some(reply_to) = email.get_reply_to().last() {
            payload.insert("reply_to", Value::Array(Self::format_address(reply_to)?));
        }

        let (headers, tags) = Self::prepare_headers(email.get_headers())?;
        if !headers.is_empty() {
            payload.insert("headers", Value::Array(headers));
        }
        if !tags.is_empty() {
            payload.insert(
                "tags",
                Value::Array(PhpArray::list(tags.into_iter().map(string))),
            );
        }
        let mut tracking = PhpArray::new();
        if let Some(header) = TrackingHeader::from_headers(email.get_headers()) {
            if let Some(opens) = header.get_opens() {
                tracking.insert("open", Value::Bool(opens));
            }
            if let Some(clicks) = header.get_clicks() {
                tracking.insert("click", Value::Bool(clicks));
            }
        }
        if !tracking.is_empty() {
            payload.insert("tracking", Value::Array(tracking));
        }

        if !email.get_attachments().is_empty() {
            payload.insert("attachments", Value::Array(Self::get_attachments(email)?));
        }

        Ok(payload)
    }

    /// `getLegacyPayload($email, $envelope)` (private; public here for
    /// upstream's `ReflectionMethod` tests): the message of the v1 API.
    ///
    /// Upstream also adds the `AhaSend-Tags` header to the email; the
    /// email is read-only here, and the payload holds the header.
    ///
    /// # Errors
    ///
    /// When the envelope has no sender, or an address, header or
    /// attachment cannot be rendered.
    pub fn get_legacy_payload(email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let (sender, recipients) = {
            let envelope = envelope.lock();
            (envelope.get_sender()?, envelope.get_recipients())
        };
        let mut content = PhpArray::new();
        content.insert("subject", email.get_subject().map_or(Value::Null, string));

        if let Some(text) = text_body(email) {
            content.insert("text_body", string(text));
        }
        if let Some(html) = html_body(email) {
            content.insert("html_body", string(html));
        }
        if let Some(reply_to) = email.get_reply_to().last() {
            content.insert("reply_to", Value::Array(Self::format_address(reply_to)?));
        }

        let (mut headers, tags) = Self::prepare_headers(email.get_headers())?;
        if !tags.is_empty() {
            headers.insert("AhaSend-Tags", string(tags.join(&b","[..])));
        }
        // the v1 API reads tracking settings from the message headers, not
        // from a payload field
        if let Some(tracking) = TrackingHeader::from_headers(email.get_headers()) {
            for (name, flag) in [
                ("AhaSend-Track-Opens", tracking.get_opens()),
                ("AhaSend-Track-Clicks", tracking.get_clicks()),
            ] {
                if let Some(flag) = flag
                    && !email.get_headers().has(name)
                {
                    headers.insert(name, Value::from(if flag { "true" } else { "false" }));
                }
            }
        }
        if !headers.is_empty() {
            content.insert("headers", Value::Array(headers));
        }

        if !email.get_attachments().is_empty() {
            content.insert("attachments", Value::Array(Self::get_attachments(email)?));
        }

        let mut payload = PhpArray::new();
        payload.insert("recipients", Self::format_addresses(&recipients)?);
        payload.insert("from", Value::Array(Self::format_address(&sender)?));
        payload.insert("content", Value::Array(content));

        Ok(payload)
    }

    /// `prepareHeaders($headers)`: the headers, and the tags.
    fn prepare_headers(headers: &Headers) -> Result<(PhpArray, Vec<Vec<u8>>)> {
        let mut headers_prepared = PhpArray::new();
        let mut tags = Vec::new();
        for (name, header) in headers.all() {
            if HEADERS_TO_BYPASS.contains(&name) {
                continue;
            }

            if TagHeader::is(header) {
                if let Header::Unstructured(header) = header {
                    tags.push(header.get_value().to_vec());
                }
                continue;
            }

            if header.get_name().eq_ignore_ascii_case(TrackingHeader::NAME) {
                continue;
            }

            headers_prepared.insert(header.get_name(), string(header.get_body_as_string()?));
        }

        Ok((headers_prepared, tags))
    }

    /// `getAttachments($email)`.
    fn get_attachments(email: &Email) -> Result<PhpArray> {
        let mut attachments = Vec::new();
        for attachment in email.get_attachments() {
            let headers = attachment.get_prepared_headers()?;

            let content_type = attachment_content_type(&attachment);
            let body = attachment.get_body()?;
            // Without base64, AhaSend reads the data as UTF-8 text
            let base64 = "text/plain" != content_type || std::str::from_utf8(&body).is_err();
            let disposition = match headers.get_header_body("Content-Disposition") {
                Some(HeaderBody::Text(disposition)) => Some(disposition),
                _ => None,
            };

            let body = if base64 {
                base64::encode(&body).into_bytes()
            } else {
                body
            };

            let filename = attachment.get_filename().map(<[u8]>::to_vec);
            let mut att = PhpArray::new();
            att.insert("content_type", Value::from(content_type));
            att.insert("file_name", filename.clone().map_or(Value::Null, string));
            att.insert("data", string(body));
            att.insert("base64", Value::Bool(base64));

            if attachment.has_content_id() {
                att.insert("content_id", string(attachment.get_content_id()?));
            } else if disposition.as_deref() == Some(b"inline".as_slice()) {
                att.insert("content_id", filename.map_or(Value::Null, string));
            }

            attachments.push(Value::Array(att));
        }

        Ok(PhpArray::list(attachments))
    }

    /// `formatAddress($address)`.
    fn format_address(address: &Address) -> Result<PhpArray> {
        let mut formatted_address = PhpArray::new();
        formatted_address.insert("email", string(address.get_encoded_address()?));

        if !address.get_name().is_empty() {
            formatted_address.insert("name", string(address.get_name()));
        }

        Ok(formatted_address)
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
impl PartialEq for AhaSendApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.api_key == other.api_key
            && self.account_id == other.account_id
            && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for AhaSendApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ahasend+api://{}", self.get_endpoint())
    }
}

impl TransportInterface for AhaSendApiTransport {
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
