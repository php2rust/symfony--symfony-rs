//! Port of Symfony\Component\Mailer\Bridge\Infobip\Transport\InfobipApiTransport.php.
//!
//! Upstream sends the form body as `bodyToIterable()`; this port sends the
//! same bytes as one string (`bodyToString()`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/infobip-mailer Transport/InfobipApiTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::header::TrackingHeader;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    at, attachment_filename, get, html_body, text, text_body,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::header::HeaderBody;
use symfony_mime::part::multipart::form_data_part::{FormKey, FormValue};
use symfony_mime::part::{DataPart, MultipartPart};
use symfony_mime::{Address, Email};

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Infobip\\Transport\\InfobipApiTransport";

const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";

/// `InfobipApiTransport::API_VERSION`.
const API_VERSION: &str = "3";

/// `InfobipApiTransport::HEADER_TO_MESSAGE`.
const HEADER_TO_MESSAGE: [(&str, &str); 9] = [
    ("x-infobip-intermediatereport", "intermediateReport"),
    ("x-infobip-notifyurl", "notifyUrl"),
    ("x-infobip-notifycontenttype", "notifyContentType"),
    ("x-infobip-messageid", "messageId"),
    ("x-infobip-track", "track"),
    ("x-infobip-trackingurl", "trackingUrl"),
    ("x-infobip-trackclicks", "trackClicks"),
    ("x-infobip-trackopens", "trackOpens"),
    ("x-infobip-ippoolid", "ipPoolId"),
];

/// Upstream's `preg_match()` on the class of the bytes 0x00 to 0x20, the
/// quotes, the angle brackets and the backtick: a file name the HTML
/// cannot reference as is.
fn is_unsafe_name(name: &[u8]) -> bool {
    name.iter()
        .any(|b| *b <= 0x20 || matches!(b, b'"' | b'\'' | b'<' | b'>' | b'`'))
}

/// The form fields: PHP's `$fields` array, string keys and appended
/// (`$fields[] = [...]`) entries in order.
#[derive(Default)]
struct Fields {
    fields: Vec<(FormKey, FormValue)>,
    next_index: i64,
}

impl Fields {
    /// `$fields[$key] = $value`.
    fn set(&mut self, key: &str, value: FormValue) {
        if let Some(entry) = self
            .fields
            .iter_mut()
            .find(|(k, _)| matches!(k, FormKey::String(name) if name.as_slice() == key.as_bytes()))
        {
            entry.1 = value;
        } else {
            self.fields.push((FormKey::from(key), value));
        }
    }

    /// `$fields[] = [$name => $value]`.
    fn push(&mut self, name: &str, value: FormValue) {
        self.fields.push((
            FormKey::Int(self.next_index),
            FormValue::array([(name, value)]),
        ));
        self.next_index += 1;
    }

    /// `$fields[$key]` when it is a string.
    fn string(&self, key: &str) -> Option<&[u8]> {
        self.fields.iter().find_map(|(k, v)| match (k, v) {
            (FormKey::String(name), FormValue::String(value))
                if name.as_slice() == key.as_bytes() =>
            {
                Some(value.as_slice())
            }
            _ => None,
        })
    }
}

/// `final class InfobipApiTransport extends AbstractApiTransport`.
pub struct InfobipApiTransport {
    api: AbstractApiTransport,
    key: String,
}

impl fmt::Debug for InfobipApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $key
        f.debug_struct("InfobipApiTransport")
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

/// `strtr($string, $replacements)`: the longest key first at each
/// position, and replaced text is not searched again.
fn strtr(string: &[u8], replacements: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(string.len());
    let mut i = 0;
    while i < string.len() {
        let rest = &string[i..];
        let found = replacements
            .iter()
            .filter(|(from, _)| !from.is_empty() && rest.starts_with(from))
            .max_by_key(|(from, _)| from.len());
        if let Some((from, to)) = found {
            out.extend_from_slice(to);
            i += from.len();
        } else {
            out.push(string[i]);
            i += 1;
        }
    }
    out
}

impl InfobipApiTransport {
    /// `new InfobipApiTransport($key, $client, $dispatcher, $logger)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new(
        key: impl Into<String>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            api: AbstractApiTransport::new(client, dispatcher, logger)?,
            key: key.into(),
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
        let form_data = Self::form_data_part(email, envelope)?;

        let mut headers: Vec<Value> = form_data
            .get_prepared_headers()?
            .to_array()?
            .into_iter()
            .map(|line| Value::String(PhpString::from(line)))
            .collect();
        headers.push(Value::from(format!("Authorization: App {}", self.key)));
        headers.push(Value::from("Accept: application/json"));

        let mut options = PhpArray::new();
        options.insert("headers", Value::Array(PhpArray::list(headers)));
        options.insert(
            "body",
            Value::String(PhpString::from(form_data.body_to_string()?)),
        );
        let url = format!("https://{}/email/{API_VERSION}/send", self.get_endpoint());
        let response = self
            .api
            .http
            .client()
            .request("POST", url.as_bytes(), options)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;

        let status_code = match response.get_status_code() {
            Ok(status_code) => status_code,
            Err(e) => {
                return Err(Error::http_transport(
                    "Could not reach the remote Infobip server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        let content = || {
            response
                .get_content(false)
                .map_or_default(|c| c.to_string_lossy().into_owned())
        };
        if 200 != status_code {
            return Err(Error::http_transport(
                format!(
                    "Unable to send an email: \"{}\" (code {status_code}).",
                    content()
                ),
                response,
            ));
        }

        let result = match response.to_array(true) {
            Ok(result) => result,
            Err(e) if e.is_a(DECODING) => {
                return Err(Error::http_transport(
                    format!(
                        "Unable to send an email: \"{}\" (code {status_code}).",
                        content()
                    ),
                    response,
                )
                .with_previous(Arc::new(e)));
            }
            Err(e) => return Err(Error::from_throwable(Box::new(e))),
        };

        if let Value::Array(messages) = at(&result, "messages")
            && !messages.is_empty()
            && messages.values().all(|message| {
                matches!(get(get(message, "status"), "groupName"), Value::String(group) if group.as_bytes() == b"REJECTED")
            })
        {
            let name = get(get(get(at(&result, "messages"), 0), "status"), "name");
            let name = if name.is_null() {
                "REJECTED".to_owned()
            } else {
                text(name)
            };
            return Err(Error::http_transport(
                format!("Unable to send an email: {name}"),
                response,
            ));
        }

        let message_id = get(get(at(&result, "messages"), 0), "messageId");
        if !message_id.is_null() {
            sent_message.set_message_id(text(message_id));
        }

        Ok(response)
    }

    /// `getEndpoint()`.
    fn get_endpoint(&self) -> String {
        let host = self.api.http.host().unwrap_or_default();
        match self.api.http.port() {
            Some(port) if port != 0 => format!("{host}:{port}"),
            _ => host,
        }
    }

    /// `formDataPart($email, $envelope)`.
    fn form_data_part(email: &Email, envelope: &EnvelopeRef) -> Result<MultipartPart> {
        let sender = envelope.lock().get_sender()?;
        let mut fields = Fields::default();
        fields.set("from", FormValue::String(sender.to_string()?));
        fields.set(
            "subject",
            FormValue::String(email.get_subject().unwrap_or_default()),
        );

        Self::addresses_form_data(
            &mut fields,
            "to",
            &AbstractApiTransport::get_recipients(email, envelope),
        )?;
        Self::addresses_form_data(&mut fields, "cc", &email.get_cc())?;
        Self::addresses_form_data(&mut fields, "bcc", &email.get_bcc())?;
        Self::addresses_form_data(&mut fields, "replyto", &email.get_reply_to())?;

        if let Some(text) = text_body(email) {
            fields.set("text", FormValue::String(text));
        }
        if let Some(html) = html_body(email) {
            fields.set("HTML", FormValue::String(html));
        }

        Self::attachments_form_data(&mut fields, email)?;

        // resolve the generic header first, so a native X-Infobip-Track* header always wins regardless of iteration order
        if let Some(tracking) = TrackingHeader::from_headers(email.get_headers()) {
            for (field, flag) in [
                ("trackOpens", tracking.get_opens()),
                ("trackClicks", tracking.get_clicks()),
            ] {
                if let Some(flag) = flag {
                    fields.set(field, FormValue::String(flag.to_string().into_bytes()));
                }
            }
        }

        for (name, header) in email.get_headers().all() {
            if let Some((_, field)) = HEADER_TO_MESSAGE.iter().find(|(h, _)| *h == name) {
                fields.set(field, FormValue::String(header.get_body_as_string()?));
            }
        }

        Ok(MultipartPart::form_data(fields.fields))
    }

    /// `attachmentsFormData($message, $email)`.
    fn attachments_form_data(message: &mut Fields, email: &Email) -> Result<()> {
        let mut replacements: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for attachment in email.get_attachments() {
            let headers = attachment.get_prepared_headers()?;
            let mut filename = attachment_filename(&attachment)?;

            let inline = matches!(
                headers.get_header_body("Content-Disposition"),
                Some(HeaderBody::Text(ref d)) if d.as_slice() == b"inline"
            );
            let use_content_id = inline
                && attachment.has_content_id()
                && is_unsafe_name(filename.as_deref().unwrap_or_default());
            if use_content_id {
                // the HTML references the part by a Content-ID that such a name cannot replace as is
                filename = Some(attachment.get_content_id()?.into_bytes());
            }

            let data_part = DataPart::new(
                attachment.get_body()?,
                filename.as_deref(),
                Some(&attachment.get_content_type()),
                None,
            )?;

            if inline {
                message.push("inlineImage", FormValue::from(data_part));

                // Infobip references inline images by their file name only
                if !use_content_id && attachment.has_content_id() {
                    let mut to = b"cid:".to_vec();
                    to.extend_from_slice(filename.as_deref().unwrap_or_default());
                    replacements.push((
                        format!("cid:{}", attachment.get_content_id()?).into_bytes(),
                        to,
                    ));
                }
            } else {
                message.push("attachment", FormValue::from(data_part));
            }
        }

        if !replacements.is_empty()
            && let Some(html) = message.string("HTML")
        {
            let html = strtr(html, &replacements);
            message.set("HTML", FormValue::String(html));
        }

        Ok(())
    }

    /// `addressesFormData($message, $property, $addresses)`.
    fn addresses_form_data(
        message: &mut Fields,
        property: &str,
        addresses: &[Address],
    ) -> Result<()> {
        for address in addresses {
            message.push(property, FormValue::String(address.to_string()?));
        }
        Ok(())
    }
}

/// `assertEquals()` of two transports.
impl PartialEq for InfobipApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for InfobipApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "infobip+api://{}", self.get_endpoint())
    }
}

impl TransportInterface for InfobipApiTransport {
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
