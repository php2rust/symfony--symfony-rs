//! Port of Symfony\Component\Mailer\Bridge\ZohoCpaas\Transport\ZohoCpaasApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/zoho-cpaas-mailer Transport/ZohoCpaasApiTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::regex::{Pcre, preg_quote};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::header::TrackingHeader;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    add_custom_headers, at, attachment_base64, attachment_content_type, attachment_filename,
    decode_response, endpoint, get, is_inline, raw_content, string, text, truthy,
};
use symfony_mailer::transport::{AbstractApiTransport, AbstractTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::part::{Body, DataPart, TextPart};
use symfony_mime::{Address, Email};

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\ZohoCpaas\\Transport\\ZohoCpaasApiTransport";

const HOST: &str = "cpaas.zoho.com";

/// Headers that the payload already contains or that Symfony generates.
/// Other headers are sent as MIME headers.
const PAYLOAD_HEADERS: [&str; 14] = [
    "from",
    "to",
    "cc",
    "bcc",
    "subject",
    "reply-to",
    "sender",
    "date",
    "message-id",
    "return-path",
    "content-type",
    "content-transfer-encoding",
    "mime-version",
    "x-track",
];

/// `final class ZohoCpaasApiTransport extends AbstractApiTransport`.
pub struct ZohoCpaasApiTransport {
    api: AbstractApiTransport,
    token: String,
}

impl fmt::Debug for ZohoCpaasApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $token
        f.debug_struct("ZohoCpaasApiTransport")
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

impl ZohoCpaasApiTransport {
    /// `new ZohoCpaasApiTransport($token, $client, $dispatcher, $logger)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new(
        token: impl Into<String>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            api: AbstractApiTransport::new(client, dispatcher, logger)?,
            token: token.into(),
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
        let mut headers = PhpArray::new();
        headers.insert("Accept", Value::from("application/json"));
        headers.insert(
            "Authorization",
            Value::from(format!("Zoho-enczapikey {}", self.token)),
        );
        let mut options = PhpArray::new();
        options.insert("headers", Value::Array(headers));
        options.insert("json", Value::Array(Self::get_payload(email, envelope)?));
        let url = format!("https://{}/v1.1/email", self.get_endpoint());
        let response = self
            .api
            .http
            .client()
            .request("POST", url.as_bytes(), options)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;
        let (response, status_code, result) = decode_response(response, "Zoho CPaaS")?;

        if 200 != status_code && 201 != status_code {
            let error = Self::get_error_message(&result, &response)?;
            return Err(Error::http_transport(
                format!("Unable to send an email: {error} (code {status_code})."),
                response,
            ));
        }

        let id = at(&result, "request_id");
        if !id.is_null() {
            sent_message.set_message_id(text(id));
        }

        Ok(response)
    }

    /// `getPayload($email, $envelope)`.
    fn get_payload(email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let sender = envelope.lock().get_sender()?;
        let recipients = AbstractApiTransport::get_recipients(email, envelope);
        let mut payload = PhpArray::new();
        payload.insert("from", Self::format_address(&sender));
        payload.insert("to", Self::format_recipients(&recipients));
        for (key, addresses) in [("cc", email.get_cc()), ("bcc", email.get_bcc())] {
            if !addresses.is_empty() {
                payload.insert(key, Self::format_recipients(&addresses));
            }
        }
        let reply_to = email.get_reply_to();
        if !reply_to.is_empty() {
            payload.insert(
                "reply_to",
                Value::Array(PhpArray::list(reply_to.iter().map(Self::format_address))),
            );
        }
        if let Some(subject) = email.get_subject() {
            payload.insert("subject", string(subject));
        }
        let html = email
            .get_html_body()
            .map(Self::body_to_string)
            .transpose()?;
        if let Some(html) = &html {
            payload.insert("htmlbody", string(html.clone()));
        }
        if let Some(text) = email.get_text_body() {
            payload.insert("textbody", string(Self::body_to_string(text)?));
        }

        // $payload['inline_images'][] and $payload['attachments'][], each key at
        // its first part
        let mut parts: Vec<(&str, Vec<Value>)> = Vec::new();
        for attachment in email.get_attachments() {
            let (key, part) = Self::format_part(&attachment, html.as_deref())?;
            match parts.iter_mut().find(|(known, _)| *known == key) {
                Some((_, list)) => list.push(part),
                None => parts.push((key, vec![part])),
            }
        }
        for (key, list) in parts {
            payload.insert(key, Value::Array(PhpArray::list(list)));
        }

        if let Some(tracking) = TrackingHeader::from_headers(email.get_headers()) {
            if let Some(opens) = tracking.get_opens() {
                payload.insert("track_opens", Value::from(opens));
            }
            if let Some(clicks) = tracking.get_clicks() {
                payload.insert("track_clicks", Value::from(clicks));
            }
        }

        let mut headers = PhpArray::new();
        add_custom_headers(&mut headers, email.get_headers(), &PAYLOAD_HEADERS)?;
        if !headers.is_empty() {
            payload.insert("mime_headers", Value::Array(headers));
        }

        Ok(payload)
    }

    /// One part of the payload, and the key of its list.
    fn format_part(attachment: &DataPart, html: Option<&[u8]>) -> Result<(&'static str, Value)> {
        let filename = attachment_filename(attachment)?;
        let mut part = PhpArray::new();
        part.insert("content", attachment_base64(attachment)?);
        part.insert(
            "mime_type",
            Value::from(attachment_content_type(attachment)),
        );
        part.insert("name", filename.clone().map_or(Value::Null, string));

        // A part that the HTML refers to is inline. Symfony marks it as inline
        // only when it builds the MIME body.
        let referenced = match html {
            Some(html) => Self::get_referenced_cid(attachment, html)?,
            None => None,
        };
        if referenced.is_none() && !is_inline(attachment)? {
            return Ok(("attachments", Value::Array(part)));
        }
        let cid = match referenced {
            Some(cid) => Some(cid),
            None if attachment.has_content_id() => Some(attachment.get_content_id()?.into_bytes()),
            None => filename,
        };
        part.insert("cid", cid.map_or(Value::Null, string));
        Ok(("inline_images", Value::Array(part)))
    }

    /// `bodyToString($body)`: mail bodies may be streams, which the JSON
    /// encoding cannot take.
    fn body_to_string(body: &Body) -> Result<Vec<u8>> {
        Ok(match body {
            Body::String(body) => body.clone(),
            Body::Stream(stream) => stream.read_all().unwrap_or_default(),
            Body::File(_) => {
                TextPart::new(body.clone(), Some("utf-8"), "plain", None)?.get_body()?
            }
        })
    }

    /// `getReferencedCid($part, $html)`: the reference the HTML uses for the
    /// part, its name or its content id.
    ///
    /// The HTML is sent as is, so the API must get the same reference. A
    /// content id generated by Symfony would break it, because Symfony only
    /// rewrites the HTML of the MIME body. As in Symfony, "cid:" is matched in
    /// any case and the reference exactly.
    fn get_referenced_cid(part: &DataPart, html: &[u8]) -> Result<Option<Vec<u8>>> {
        let content_id = if part.has_content_id() {
            Some(part.get_content_id()?.into_bytes())
        } else {
            None
        };
        Ok([part.get_name().map(<[u8]>::to_vec), content_id]
            .into_iter()
            .flatten()
            .find(|reference| {
                let pattern = [
                    br"/\b(?i:cid:)".as_slice(),
                    &preg_quote(reference, Some(b'/')),
                    br#"(?=[\s"'>]|$)/"#,
                ]
                .concat();
                Pcre::new(&pattern).is_ok_and(|pattern| pattern.is_match(html).unwrap_or(false))
            }))
    }

    /// `formatRecipients($addresses)`.
    fn format_recipients(addresses: &[Address]) -> Value {
        Value::Array(PhpArray::list(addresses.iter().map(|address| {
            let mut recipient = PhpArray::new();
            recipient.insert("email_address", Self::format_address(address));
            Value::Array(recipient)
        })))
    }

    /// `formatAddress($address)`.
    fn format_address(address: &Address) -> Value {
        let mut formatted = PhpArray::new();
        formatted.insert("address", string(address.get_address()));
        if !address.get_name().is_empty() {
            formatted.insert("name", string(address.get_name()));
        }
        Value::Array(formatted)
    }

    /// `getErrorMessage($result, $response)`: the error message of the API
    /// with its codes.
    ///
    /// The codes show, for example, whether the sender domain is not verified
    /// or the credits are exhausted. Failures come as an "error" object with
    /// "details", as documented for `ZeptoMail`. The current reference of Zoho
    /// `CPaaS` shows a "data" object with an "`error_code`" instead.
    fn get_error_message(result: &PhpArray, response: &Response) -> Result<String> {
        let error = at(result, "error");
        let message = get(error, "message");
        if !message.is_null() {
            let mut codes = vec![text(get(error, "code"))];
            if let Value::Array(details) = get(error, "details") {
                for detail in details.values() {
                    if matches!(detail, Value::Array(_)) {
                        codes.push(
                            format!(
                                "{} {}",
                                text(get(detail, "code")),
                                text(get(detail, "message"))
                            )
                            .trim_matches([' ', '\n', '\r', '\t', '\u{b}', '\0'])
                            .to_owned(),
                        );
                    }
                }
            }
            return Ok(Self::with_codes(&text(message), &codes));
        }

        let data = at(result, "data");
        let message = get(data, "message");
        if !message.is_null() {
            return Ok(Self::with_codes(
                &text(message),
                &[text(get(data, "error_code"))],
            ));
        }

        raw_content(response)
    }

    /// `withCodes($message, $codes)`.
    fn with_codes(message: &str, codes: &[String]) -> String {
        let codes: Vec<&str> = codes
            .iter()
            .map(String::as_str)
            .filter(|code| truthy(code.as_bytes()))
            .collect();
        if codes.is_empty() {
            message.to_owned()
        } else {
            format!("{message} [{}]", codes.join("; "))
        }
    }

    /// `getEndpoint()`.
    fn get_endpoint(&self) -> String {
        endpoint(&self.api.http, HOST)
    }
}

/// `assertEquals()` of two transports.
impl PartialEq for ZohoCpaasApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.token == other.token && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for ZohoCpaasApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "zohocpaas+api://{}", self.get_endpoint())
    }
}

impl TransportInterface for ZohoCpaasApiTransport {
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

    fn abstract_transport(&self) -> Option<&AbstractTransport> {
        Some(&self.api.http.base)
    }
}
