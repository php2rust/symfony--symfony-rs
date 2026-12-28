//! Port of Symfony\Component\Mailer\Bridge\Mailgun\Transport\MailgunApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailgun-mailer Transport/MailgunApiTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, path, url};
use psr_log::LoggerInterface;
use symfony_deprecation_contracts::trigger_deprecation;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::header::{MetadataHeader, TagHeader, TrackingHeader};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::abstract_transport::stringify_addresses;
use symfony_mailer::transport::api_support::{
    ResponseError, at, attachment_filename, json_or_throw, status_and_array, string, text,
};
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{
    EnvelopeRef, RemoteTemplateEmail, RemoteTemplateEmailExt as _, SentMessage, SharedMessage,
};
use symfony_mime::header::{Header, HeaderBody};
use symfony_mime::part::multipart::form_data_part::{FormKey, FormValue};
use symfony_mime::part::{DataPart, MultipartPart};
use symfony_mime::{Address, Email};

const CLASS: &str = "Symfony\\Component\\Mailer\\Bridge\\Mailgun\\Transport\\MailgunApiTransport";

/// The fields of the `FormDataPart` that `getPayload()` builds, in PHP's
/// array order.
pub type Payload = Vec<(FormKey, FormValue)>;

/// `$payload[$key] = $value`: an existing key keeps its place.
fn set(payload: &mut Payload, key: impl Into<FormKey>, value: impl Into<FormValue>) {
    let key = key.into();
    let value = value.into();
    if let Some(entry) = payload.iter_mut().find(|(k, _)| *k == key) {
        entry.1 = value;
    } else {
        payload.push((key, value));
    }
}

/// `$payload[] = $value`.
fn push(payload: &mut Payload, value: FormValue) {
    let next = payload
        .iter()
        .filter_map(|(key, _)| match key {
            FormKey::Int(i) => Some(*i + 1),
            FormKey::String(_) => None,
        })
        .max()
        .unwrap_or(0)
        .max(0);
    payload.push((FormKey::Int(next), value));
}

/// `implode(',', $this->stringifyAddresses($addresses))`.
fn implode_addresses(addresses: &[Address]) -> Result<Vec<u8>> {
    Ok(stringify_addresses(addresses)?.join(&b","[..]))
}

/// `strtr($html, $replacements)`: the longest key first, and what was
/// replaced is never rewritten.
fn strtr(subject: &[u8], replacements: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    let mut keys: Vec<&(Vec<u8>, Vec<u8>)> = replacements
        .iter()
        .filter(|(key, _)| !key.is_empty())
        .collect();
    keys.sort_by_key(|(key, _)| std::cmp::Reverse(key.len()));
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    while i < subject.len() {
        if let Some((key, value)) = keys.iter().find(|(key, _)| subject[i..].starts_with(key)) {
            out.extend_from_slice(value);
            i += key.len();
        } else {
            out.push(subject[i]);
            i += 1;
        }
    }
    out
}

/// `$replacements[$key] = $value`: a later value for a key wins.
fn replace(replacements: &mut Vec<(Vec<u8>, Vec<u8>)>, key: Vec<u8>, value: Vec<u8>) {
    if let Some(entry) = replacements.iter_mut().find(|(k, _)| *k == key) {
        entry.1 = value;
    } else {
        replacements.push((key, value));
    }
}

/// `preg_match()` of a byte up to a space, a quote, `<`, `>` or a
/// backtick: upstream's ``/[\x00-\x20"'<>`]/``.
fn has_space_or_markup(name: &[u8]) -> bool {
    name.iter().any(|&b| b <= 0x20 || has_markup(&[b]))
}

/// `preg_match()` of a quote, `<`, `>` or a backtick: upstream's
/// ``/["'<>`]/``.
fn has_markup(name: &[u8]) -> bool {
    name.iter().any(|b| b"\"'<>`".contains(b))
}

/// What `prepareAttachments()` returns: the attachments, the inline parts
/// and the HTML.
type PreparedAttachments = (Vec<DataPart>, Vec<DataPart>, Option<Vec<u8>>);

/// `class MailgunApiTransport extends AbstractApiTransport`.
pub struct MailgunApiTransport {
    api: AbstractApiTransport,
    key: String,
    domain: String,
    region: Option<String>,
}

impl fmt::Debug for MailgunApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $key
        f.debug_struct("MailgunApiTransport")
            .field("endpoint", &self.get_endpoint())
            .field("domain", &self.domain)
            .finish_non_exhaustive()
    }
}

/// `getEndpoint()` of the Mailgun transports.
pub(crate) fn endpoint(host: Option<String>, port: Option<i64>, region: Option<&str>) -> String {
    let host = host.filter(|h| !h.is_empty()).unwrap_or_else(|| {
        // 'us' !== ($this->region ?: 'us') ? $this->region.'.' : ''
        let region = region
            .filter(|r| !r.is_empty() && *r != "0")
            .unwrap_or("us");
        if region == "us" {
            "api.mailgun.net".to_owned()
        } else {
            format!("api.{region}.mailgun.net")
        }
    });
    match port {
        Some(port) if port != 0 => format!("{host}:{port}"),
        _ => host,
    }
}

impl MailgunApiTransport {
    /// `new MailgunApiTransport($key, $domain, $region, $client,
    /// $dispatcher, $logger)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new(
        key: impl Into<String>,
        domain: impl Into<String>,
        region: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            api: AbstractApiTransport::new(client, dispatcher, logger)?.with_remote_templates(),
            key: key.into(),
            domain: domain.into(),
            region: region.map(ToOwned::to_owned),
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
        email: &mut Email,
        envelope: &EnvelopeRef,
    ) -> Result<Response> {
        let body = MultipartPart::form_data(Self::get_payload(email, envelope)?);
        let mut headers = Vec::new();
        for (_, header) in body.get_prepared_headers()?.all() {
            headers.push(string(header.to_string()?));
        }

        let endpoint = format!(
            "{}/v3/{}/messages",
            self.get_endpoint(),
            String::from_utf8_lossy(&url::urlencode(self.domain.as_bytes()))
        );
        let mut options = PhpArray::new();
        options.insert("http_version", Value::from("1.1"));
        options.insert("auth_basic", Value::from(format!("api:{}", self.key)));
        options.insert("headers", Value::Array(PhpArray::list(headers)));
        // $body->bodyToIterable(), read whole
        options.insert("body", string(body.body_to_iterable()?.concat()));
        let response = self
            .api
            .http
            .client()
            .request("POST", format!("https://{endpoint}").as_bytes(), options)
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
                    "Could not reach the remote Mailgun server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        if 200 != status_code {
            return Err(Error::http_transport(
                format!(
                    "Unable to send an email: {} (code {status_code}).",
                    text(at(&result, "message"))
                ),
                response,
            ));
        }

        sent_message.set_message_id(text(at(&result, "id")));

        Ok(response)
    }

    /// `getPayload($email, $envelope)` (private; public here for
    /// upstream's `ReflectionMethod` tests). It adds the `h:Sender` header
    /// to the email, as upstream does.
    ///
    /// # Errors
    ///
    /// When the envelope has no sender, or an address, header or
    /// attachment cannot be rendered.
    #[expect(clippy::too_many_lines, reason = "one method, as upstream")]
    pub fn get_payload(email: &mut Email, envelope: &EnvelopeRef) -> Result<Payload> {
        let sender = envelope.lock().get_sender()?;
        email
            .get_headers_mut()
            .add_mailbox_header("h:Sender", sender.clone())?;
        let html = email
            .get_html_body()
            .and_then(AbstractApiTransport::body_string);
        let (attachments, inlines, html) = Self::prepare_attachments(email, html)?;

        // PHP throws a TypeError when the form is built with a null
        // subject; it is '' here.
        let mut payload = Payload::new();
        set(&mut payload, "from", FormValue::String(sender.to_string()?));
        set(
            &mut payload,
            "to",
            FormValue::String(implode_addresses(&AbstractApiTransport::get_recipients(
                email, envelope,
            ))?),
        );
        let template = email.get_remote_template();
        if template.is_none() || email.get_subject().is_some() {
            set(
                &mut payload,
                "subject",
                FormValue::String(email.get_subject().unwrap_or_default()),
            );
        }
        set(
            &mut payload,
            "attachment",
            FormValue::list(attachments.into_iter().map(FormValue::from)),
        );
        set(
            &mut payload,
            "inline",
            FormValue::list(inlines.into_iter().map(FormValue::from)),
        );
        let cc = email.get_cc();
        if !cc.is_empty() {
            set(
                &mut payload,
                "cc",
                FormValue::String(implode_addresses(&cc)?),
            );
        }
        let bcc = email.get_bcc();
        if !bcc.is_empty() {
            set(
                &mut payload,
                "bcc",
                FormValue::String(implode_addresses(&bcc)?),
            );
        }
        if let Some(text) = email
            .get_text_body()
            .and_then(AbstractApiTransport::body_string)
            .filter(|t| php2rs_compatibility_tools::value::string::truthy(t))
        {
            set(&mut payload, "text", FormValue::String(text));
        }
        if let Some(html) = html.filter(|h| php2rs_compatibility_tools::value::string::truthy(h)) {
            set(&mut payload, "html", FormValue::String(html));
        }

        // resolve the generic header first, so a native o:/h:/t:/v: header always wins regardless of iteration order
        if let Some(tracking) = TrackingHeader::from_headers(email.get_headers()) {
            for (field, flag) in [
                ("o:tracking-opens", tracking.get_opens()),
                ("o:tracking-clicks", tracking.get_clicks()),
            ] {
                if let Some(flag) = flag {
                    let value: &[u8] = if flag { b"yes" } else { b"no" };
                    set(&mut payload, field, FormValue::String(value.to_vec()));
                }
            }
        }

        for (name, header) in email.get_headers().all() {
            if [
                "from",
                "to",
                "cc",
                "bcc",
                "subject",
                "content-type",
                "x-track",
            ]
            .contains(&name)
            {
                continue;
            }

            if TagHeader::is(header) {
                push(
                    &mut payload,
                    FormValue::array([("o:tag", FormValue::String(Self::header_value(header)))]),
                );

                continue;
            }

            if let Some(key) = MetadataHeader::get_key(header) {
                set(
                    &mut payload,
                    format!("v:{key}").as_str(),
                    FormValue::String(Self::header_value(header)),
                );

                continue;
            }

            // Check if it is a valid prefix or header name according to Mailgun API
            let prefix = name.get(..2).unwrap_or(name);
            let header_name = if ["h:", "t:", "o:", "v:"].contains(&prefix)
                || ["recipient-variables", "template", "amp-html"].contains(&name)
            {
                if "template" == name {
                    trigger_deprecation(
                        b"symfony/mailgun-mailer",
                        b"8.2",
                        format!(
                            "Using the \"template\" email header to select a Mailgun template is deprecated, use a \"{}\" instead.",
                            RemoteTemplateEmail::CLASS
                        )
.as_bytes(),
                    );
                }
                header.get_name().to_owned()
            } else {
                format!("h:{}", header.get_name())
            };

            set(
                &mut payload,
                header_name.as_str(),
                FormValue::String(header.get_body_as_string()?),
            );
        }

        if let Some(template) = template {
            set(
                &mut payload,
                "template",
                FormValue::String(template.get_reference().into()),
            );
            let variables = template.get_variables();
            if !variables.is_empty() {
                let encoded = json_or_throw(variables)?;
                set(
                    &mut payload,
                    "t:variables",
                    FormValue::String(encoded.into()),
                );
            }
        }

        Ok(payload)
    }

    /// `$header->getValue()` of an `UnstructuredHeader`.
    fn header_value(header: &Header) -> Vec<u8> {
        match header {
            Header::Unstructured(header) => header.get_value().to_vec(),
            _ => Vec::new(),
        }
    }

    /// `prepareAttachments($email, $html)`: the attachments, the inline
    /// parts (renamed to a plain file name) and the HTML with the `cid:`
    /// references to them rewritten.
    fn prepare_attachments(email: &Email, html: Option<Vec<u8>>) -> Result<PreparedAttachments> {
        let mut attachments = Vec::new();
        let mut inlines = Vec::new();
        let mut replacements = Vec::new();
        let has_html = html
            .as_deref()
            .is_some_and(php2rs_compatibility_tools::value::string::truthy);
        for mut attachment in email.get_attachments() {
            let headers = attachment.get_prepared_headers()?;
            let inline = matches!(
                headers.get_header_body("Content-Disposition"),
                Some(HeaderBody::Text(disposition)) if disposition == b"inline"
            );
            if !inline {
                attachments.push(attachment);
                continue;
            }

            // replace the cid with just a file name (the only supported way by Mailgun)
            if has_html {
                let filename = attachment_filename(&attachment)?.unwrap_or_default();
                let mut new = path::basename(&filename).to_vec();
                let use_content_id = attachment.has_content_id() && has_space_or_markup(&new);
                if use_content_id {
                    // the HTML references the part by a Content-ID that such a name cannot replace as is
                    new = attachment.get_content_id()?.into_bytes();
                } else if attachment.has_content_id() {
                    let mut key = b"cid:".to_vec();
                    key.extend_from_slice(attachment.get_content_id()?.as_bytes());
                    replace(&mut replacements, key, [b"cid:".as_slice(), &new].concat());
                }
                if !use_content_id || !has_markup(&filename) {
                    replace(
                        &mut replacements,
                        [b"cid:".as_slice(), &filename].concat(),
                        [b"cid:".as_slice(), &new].concat(),
                    );
                }
                attachment.set_filename(Some(new));
            }
            inlines.push(attachment);
        }

        // strtr() replaces the longest match first and never rewrites what it already replaced
        let html = match html {
            Some(html) if !replacements.is_empty() => Some(strtr(&html, &replacements)),
            html => html,
        };
        Ok((attachments, inlines, html))
    }

    /// `getEndpoint()`.
    fn get_endpoint(&self) -> String {
        endpoint(
            self.api.http.host(),
            self.api.http.port(),
            self.region.as_deref(),
        )
    }
}

/// `assertEquals()` of two transports.
impl PartialEq for MailgunApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.domain == other.domain
            && self.region == other.region
            && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for MailgunApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "mailgun+api://{}?domain={}",
            self.get_endpoint(),
            self.domain
        )
    }
}

impl TransportInterface for MailgunApiTransport {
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
            |sent_message, mut email, envelope| {
                self.do_send_api(sent_message, &mut email, &envelope)
            },
        )
    }

    fn abstract_transport(&self) -> Option<&symfony_mailer::transport::AbstractTransport> {
        Some(&self.api.http.base)
    }
}
