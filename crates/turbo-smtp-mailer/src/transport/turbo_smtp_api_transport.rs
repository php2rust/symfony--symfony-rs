//! Port of Symfony\Component\Mailer\Bridge\TurboSmtp\Transport\TurboSmtpApiTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/turbo-smtp-mailer Transport/TurboSmtpApiTransport.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::regex::{Pcre, preg_quote};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{
    add_custom_headers, at, attachment_base64, attachment_content_type, attachment_filename,
    body_value, decode_response, endpoint, is_inline, raw_content, string, text,
};
use symfony_mailer::transport::{AbstractApiTransport, AbstractTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::part::Body;
use symfony_mime::{Address, Email};

const CLASS: &str =
    "Symfony\\Component\\Mailer\\Bridge\\TurboSmtp\\Transport\\TurboSmtpApiTransport";

const HOST: &str = "api.turbo-smtp.com";

/// `final class TurboSmtpApiTransport extends AbstractApiTransport`.
pub struct TurboSmtpApiTransport {
    api: AbstractApiTransport,
    key: String,
    secret: String,
}

impl fmt::Debug for TurboSmtpApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $key, $secret
        f.debug_struct("TurboSmtpApiTransport")
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

impl TurboSmtpApiTransport {
    /// `new TurboSmtpApiTransport($key, $secret, $client, $dispatcher, $logger)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new(
        key: impl Into<String>,
        secret: impl Into<String>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            api: AbstractApiTransport::new(client, dispatcher, logger)?,
            key: key.into(),
            secret: secret.into(),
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
        headers.insert("consumerKey", Value::from(self.key.as_str()));
        headers.insert("consumerSecret", Value::from(self.secret.as_str()));
        let mut options = PhpArray::new();
        options.insert("headers", Value::Array(headers));
        options.insert("json", Value::Array(Self::get_payload(email, envelope)?));
        let url = format!("https://{}/api/v2/mail/send", self.get_endpoint());
        let response = self
            .api
            .http
            .client()
            .request("POST", url.as_bytes(), options)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;
        let (response, status_code, result) = decode_response(response, "TurboSMTP")?;

        if 200 != status_code {
            let reason = match (at(&result, "errors"), at(&result, "message")) {
                (Value::Array(errors), _) => {
                    errors.values().map(text).collect::<Vec<_>>().join(", ")
                }
                (Value::Null, Value::Null) => raw_content(&response)?,
                (Value::Null, reason) | (reason, _) => text(reason),
            };
            return Err(Error::http_transport(
                format!("Unable to send an email: {reason} (code {status_code})."),
                response,
            ));
        }

        let id = at(&result, "mid");
        if !id.is_null() {
            sent_message.set_message_id(text(id));
        }

        Ok(response)
    }

    /// `getPayload($email, $envelope)` (private; public here for upstream's
    /// `ReflectionMethod` tests).
    ///
    /// # Errors
    ///
    /// When the envelope has no sender, or a header or an attachment cannot
    /// be rendered.
    pub fn get_payload(email: &Email, envelope: &EnvelopeRef) -> Result<PhpArray> {
        let sender = envelope.lock().get_sender()?;
        let mut payload = PhpArray::new();
        payload.insert("from", string(sender.to_string()?));
        payload.insert(
            "to",
            Self::joined(&AbstractApiTransport::get_recipients(email, envelope))?,
        );
        payload.insert("subject", email.get_subject().map_or(Value::Null, string));
        let truthy = |body: Option<&Body>| body.map(body_value).filter(Value::is_truthy);
        if let Some(text) = truthy(email.get_text_body()) {
            payload.insert("content", text);
        }
        let mut html = truthy(email.get_html_body());
        if let Some(html) = &html {
            payload.insert("html_content", html.clone());
        }
        for (key, addresses) in [("cc", email.get_cc()), ("bcc", email.get_bcc())] {
            if !addresses.is_empty() {
                payload.insert(key, Self::joined(&addresses)?);
            }
        }
        let mut headers = PhpArray::new();
        let reply_to = email.get_reply_to();
        if !reply_to.is_empty() {
            headers.insert("Reply-To", Self::joined(&reply_to)?);
            // the key keeps its place before "attachments"
            payload.insert("custom_headers", Value::Null);
        }
        let (attachments, cids) = Self::get_attachments(email)?;
        if !attachments.is_empty() {
            payload.insert("attachments", Value::Array(PhpArray::list(attachments)));
            if let Some(Value::String(html)) = html.take() {
                payload.insert(
                    "html_content",
                    string(Self::qualify_inline_cids(
                        html.as_bytes().to_vec(),
                        &cids,
                        sender.get_address(),
                    )),
                );
            }
        }
        add_custom_headers(
            &mut headers,
            email.get_headers(),
            &[
                "from",
                "to",
                "cc",
                "bcc",
                "subject",
                "reply-to",
                "content-type",
                "content-transfer-encoding",
                "mime-version",
                "dkim-signature",
                "received",
                "message-id",
                "date",
            ],
        )?;
        if !headers.is_empty() {
            payload.insert("custom_headers", Value::Array(headers));
        }

        Ok(payload)
    }

    /// `implode(',', $this->stringifyAddresses($addresses))`.
    fn joined(addresses: &[Address]) -> Result<Value> {
        let addresses = addresses
            .iter()
            .map(Address::to_string)
            .collect::<symfony_mime::Result<Vec<_>>>()?;
        Ok(string(addresses.join(&b","[..])))
    }

    /// `getAttachments($email)`, and the content ids of the inline ones.
    fn get_attachments(email: &Email) -> Result<(Vec<Value>, Vec<Vec<u8>>)> {
        let mut attachments = Vec::new();
        let mut cids = Vec::new();
        for attachment in email.get_attachments() {
            let filename = attachment_filename(&attachment)?;
            let mut item = PhpArray::new();
            item.insert("name", filename.clone().map_or(Value::Null, string));
            item.insert("type", Value::from(attachment_content_type(&attachment)));
            item.insert("content", attachment_base64(&attachment)?);
            if is_inline(&attachment)? {
                let cid = if attachment.has_content_id() {
                    Some(attachment.get_content_id()?.into_bytes())
                } else {
                    filename
                };
                item.insert("content_id", cid.clone().map_or(Value::Null, string));
                cids.extend(cid);
            }
            attachments.push(Value::Array(item));
        }

        Ok((attachments, cids))
    }

    /// `qualifyInlineCids($html, $attachments, $sender)`: qualifies inline
    /// `cid:` references with the sender domain.
    ///
    /// `TurboSMTP` builds each inline part's Content-ID as
    /// `<content_id@sender-domain>`, so a bare `cid:the-id` reference in the
    /// HTML only resolves once it carries the same domain. Otherwise the
    /// image is delivered as a normal attachment instead of rendering inline.
    fn qualify_inline_cids(mut html: Vec<u8>, cids: &[Vec<u8>], sender: &[u8]) -> Vec<u8> {
        let domain = sender
            .rsplitn(2, |&byte| byte == b'@')
            .next()
            .filter(|domain| !domain.is_empty() && domain.len() < sender.len());
        let Some(domain) = domain else {
            return html;
        };

        for cid in cids {
            if cid.contains(&b'@') {
                continue;
            }
            let pattern = [
                b"/cid:",
                preg_quote(cid, Some(b'/')).as_slice(),
                br"(?![\w.@-])/",
            ]
            .concat();
            let replacement = [b"cid:", cid.as_slice(), b"@", domain].concat();
            if let Ok(pattern) = Pcre::new(&pattern)
                && let Ok(qualified) = pattern.replace(&html, &replacement)
            {
                html = qualified;
            }
        }

        html
    }

    /// `getEndpoint()`.
    fn get_endpoint(&self) -> String {
        endpoint(&self.api.http, HOST)
    }
}

/// `assertEquals()` of two transports.
impl PartialEq for TurboSmtpApiTransport {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.secret == other.secret
            && self.get_endpoint() == other.get_endpoint()
    }
}

impl fmt::Display for TurboSmtpApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "turbosmtp+api://{}", self.get_endpoint())
    }
}

impl TransportInterface for TurboSmtpApiTransport {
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
